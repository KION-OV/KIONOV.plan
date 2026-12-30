//! HEI-03 · Fußbodenheizung mit belegter Fläche, Heizkreisen und Rohrführung.
//!
//! Gespeichert werden je Raum Verlegeabstand, Randzone, Fugen, Verteiler und
//! belegte Kennwerte. Belegbare Fläche, Kreise, Rohrlängen und Leistung folgen
//! in [`stand`] und [`leistung`] aus dem Modell. Eine verschobene Wand führt
//! die Kreise deshalb nach. Wer ein Rohr von Hand verschiebt, hält die Kreise
//! des Raums fest. Ändert sich danach der Raum, gelten sie als veraltet.
//!
//! Höchste Kreislänge, Bodentemperatur und Estrichfelder sind Vorgaben des
//! Projekts mit Quelle. Das Modul schlägt dafür nichts vor. Die Wärmeleistung
//! rechnet HEI-02, die Heizlast HEI-01. Hydraulischer Abgleich und Rohrnetz
//! gehören zu HEI-05 und HEI-06.
//!
//! „Heizkreis“ ist wie in HEI-02 die Gruppe mit Vorlauf und Rücklauf. Der
//! einzelne Rohrkreis am Verteiler heißt hier „Kreis“.
use crate::dacheinbau::Beleg;
use crate::detail::Book;
use crate::keller::auswahl;
use crate::kern::{Doc, Pt};
use crate::werkbereich::maske::{beleg, komma, mass, satz};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

mod ansicht;
mod bereich;
mod bogen;
mod fachauftrag;
mod flaeche;
pub(crate) mod leistung;
mod raster;
pub(crate) mod stand;
#[cfg(test)]
pub(crate) mod tests;

pub(crate) use ansicht::{feldkoerper, flaechen, formen, freigelegt, tabelle};
pub(crate) use bereich::Bereich;
pub(crate) use fachauftrag::FACHAUFTRAG;
pub(crate) use leistung::Einsatz;
pub(crate) use stand::{verlegung, Verlegung};

type R<T> = Result<T, String>;

auswahl! {
    /// Nutzung des Raums. Sie entscheidet, welche Bodentemperatur zulässig ist.
    Nutzung {
        Aufenthalt = "aufenthalt", "Aufenthaltsraum";
        Bad = "bad", "Bad";
    }
}
auswahl! {
    /// Zone eines Kreises.
    Zone {
        Aufenthalt = "aufenthalt", "Aufenthaltszone";
        Rand = "rand", "Randzone";
    }
}
auswahl! {
    /// Teil eines Kreises, dessen Punkte sich bearbeiten lassen.
    Leitungsteil {
        Feld = "feld", "Rohr im Raum";
        Anbindung = "anbindung", "Anbindung zum Verteiler";
    }
}
auswahl! {
    Handgriff {
        Verschieben = "verschieben", "Punkt verschieben";
        Einfuegen = "einfuegen", "Punkt danach einfügen";
        Entfernen = "entfernen", "Punkt entfernen";
    }
}
auswahl! {
    /// Woher die Rohrführung eines Raums kommt.
    Fuehrungsart {
        Automatisch = "automatisch", "Automatisch verlegen";
        Festhalten = "festhalten", "So festhalten";
    }
}

/// Wert mit Quelle.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Wert {
    pub wert: f64,
    pub beleg: Beleg,
}
impl Wert {
    fn pruefe(&self, min: f64, max: f64, name: &str) -> R<()> {
        if !(min..=max).contains(&self.wert) {
            return Err(format!("{name}: einen Wert von {} bis {} eingeben.", komma(min), komma(max)));
        }
        beleg(&self.beleg, name)
    }
}
fn wahlwert(w: Option<&Wert>, min: f64, max: f64, name: &str) -> R<()> {
    w.map_or(Ok(()), |w| w.pruefe(min, max, name))
}

/// Heizkreisverteiler. Die Rohre kommen an der Mitte der Vorderseite an.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Verteiler {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    pub ebene: usize,
    /// Mitte des Schranks.
    pub ort: Pt,
    /// Ohne Drehung zeigt die Vorderseite im Plan nach unten.
    #[serde(default)]
    pub drehung: f64,
    pub breite: f64,
    pub tiefe: f64,
    pub hoehe: f64,
}

/// Dichter belegter Streifen vor Außenwänden.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Randzone {
    pub breite: f64,
    pub abstand: f64,
    /// Nur vor diesen Wänden. Leer: vor allen Außenwänden.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub waende: Vec<u32>,
}

/// Fußbodenheizung eines Raums.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Raumheizung {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    pub ebene: usize,
    /// Beliebige Stelle im Raum.
    pub punkt: Pt,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verteiler: Option<u32>,
    /// Vorlauf und Rücklauf: Nummer des Heizkreises aus HEI-02.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heizkreis: Option<u32>,
    pub nutzung: Nutzung,
    /// Verlegeabstand in m.
    pub abstand: f64,
    /// Freier Streifen vor Wänden und festen Einbauten in m.
    pub randabstand: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub randzone: Option<Randzone>,
    /// Eigene Bewegungsfugen. Leer: Teilung nach den Vorgaben.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fugen: Vec<[Pt; 2]>,
    /// Möbel, die zusätzlich als fester Einbau zählen.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fest: Vec<String>,
    /// Einbauten, unter denen trotzdem geheizt wird.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub frei: Vec<String>,
    /// K_H des Herstellers in W/(m²K). Ohne Angabe rechnet PLAN mit dem Aufbau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kennwert: Option<Wert>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kennwert_rand: Option<Wert>,
    /// Grenzwärmestromdichte des Herstellers in W/m².
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grenzstrom: Option<Wert>,
    /// Von Hand geänderte Rohrführung. Sie gehört dem Programm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hand: Option<Handstand>,
}

/// Festgehaltene Kreise eines Raums.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Handstand {
    /// Prüfsumme über Raum, Einbauten, Abstände und Verteiler.
    pub stempel: String,
    pub kreise: Vec<Handkreis>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Handkreis {
    pub zone: Zone,
    pub abstand: f64,
    /// Beginnt und endet am Anschlusspunkt des Kreises.
    pub rohr: Vec<Pt>,
    /// Vom Verteiler bis zum Anschlusspunkt.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub anbindung: Vec<Pt>,
}

/// Heizrohr mit Maßen in m und Wärmeleitfähigkeit in W/(mK).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Rohr {
    pub bezeichnung: String,
    /// Mindestbiegeradius der Rohrachse in mm laut Rohrdatenblatt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radius_mm: Option<f64>,
    pub aussen: f64,
    pub wand: f64,
    pub lambda: f64,
    pub beleg: Beleg,
}
/// Wärmeleitfähigkeit eines Baustoffs aus dem Bodenaufbau in W/(mK).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Leitwert {
    pub stoff: String,
    pub wert: f64,
    pub beleg: Beleg,
}

/// Vorgaben für das ganze Projekt. Jede ist offen, bis sie jemand einträgt.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Vorgaben {
    /// Höchste Länge eines Kreises samt Vor- und Rücklauf zum Verteiler in m.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kreislaenge: Option<Wert>,
    /// Zulässige mittlere Bodentemperatur in °C.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub boden_aufenthalt: Option<Wert>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub boden_bad: Option<Wert>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub boden_rand: Option<Wert>,
    /// Größtes Estrichfeld ohne Bewegungsfuge: Seitenlänge in m.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub feldlaenge: Option<Wert>,
    /// Größtes Estrichfeld ohne Bewegungsfuge: Fläche in m².
    #[serde(skip_serializing_if = "Option::is_none")]
    pub feldflaeche: Option<Wert>,
    /// Abstand der Rohre zu Schornstein und Feuerstätte in m.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub schornstein: Option<Wert>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rohr: Option<Rohr>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub stoffe: Vec<Leitwert>,
    /// 3D zeigt beheizte Böden ohne Estrich und Belag, damit die Rohre
    /// sichtbar sind. Am Bodenaufbau ändert sich nichts.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub rohre_in_3d: bool,
}

/// Alle Fußbodenheizungen im Projekt.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Fussbodenheizungen {
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub verteiler: BTreeMap<u32, Verteiler>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub raeume: BTreeMap<u32, Raumheizung>,
    pub vorgaben: Vorgaben,
    /// Zuletzt vergebene Nummer. Kennungen werden nicht wiederverwendet.
    pub zaehler: u32,
}

pub(crate) fn raumkennung(id: u32) -> String {
    format!("BH-{id:02}")
}
pub(crate) fn verteilerkennung(id: u32) -> String {
    format!("HV-{id:02}")
}

fn name_pruefen(t: &str) -> R<()> {
    if t.is_empty() {
        Ok(())
    } else {
        satz(t, 60, "Der Name")
    }
}
fn ort_pruefen(p: Pt) -> R<()> {
    if p.x.abs() < 1e5 && p.y.abs() < 1e5 {
        Ok(())
    } else {
        Err("Die Lage im Grundriss prüfen.".into())
    }
}
fn ebene_pruefen(i: usize, n: usize) -> R<()> {
    if i < n {
        Ok(())
    } else {
        Err("Das gewählte Geschoss gibt es nicht.".into())
    }
}
fn abstand_pruefen(v: f64) -> R<()> {
    mass(v, 0.05, 0.5, "Den Verlegeabstand")
}

impl Verteiler {
    pub fn titel(&self, id: u32) -> String {
        match self.name.trim() {
            "" => format!("{} · Verteiler", verteilerkennung(id)),
            n => format!("{} · {n}", verteilerkennung(id)),
        }
    }
    pub fn umriss(&self) -> Vec<Pt> {
        crate::schornstein::rechteck(self.ort, self.drehung, self.breite * 0.5, self.tiefe * 0.5)
    }
    /// Richtung der Vorderseite.
    pub fn vorn(&self) -> Pt {
        let (s, c) = self.drehung.to_radians().sin_cos();
        Pt::new(-s, c)
    }
    /// Mitte der Vorderseite.
    pub fn anschluss(&self) -> Pt {
        self.ort + self.vorn() * (self.tiefe * 0.5)
    }
    fn pruefe(&self, n: usize) -> R<()> {
        name_pruefen(&self.name)?;
        ebene_pruefen(self.ebene, n)?;
        ort_pruefen(self.ort)?;
        if !(-360. ..=360.).contains(&self.drehung) {
            return Err("Die Drehung von −360 bis 360° eingeben.".into());
        }
        mass(self.breite, 0.1, 3., "Die Breite des Verteilers")?;
        mass(self.tiefe, 0.03, 1., "Die Tiefe des Verteilers")?;
        mass(self.hoehe, 0.1, 3., "Die Höhe des Verteilers")
    }
}

impl Raumheizung {
    pub fn titel(&self, id: u32) -> String {
        match self.name.trim() {
            "" => format!("{} · Fußbodenheizung", raumkennung(id)),
            n => format!("{} · {n}", raumkennung(id)),
        }
    }
    fn pruefe(&self, n: usize) -> R<()> {
        name_pruefen(&self.name)?;
        ebene_pruefen(self.ebene, n)?;
        ort_pruefen(self.punkt)?;
        abstand_pruefen(self.abstand)?;
        mass(self.randabstand, 0., 1., "Den Randabstand")?;
        if let Some(z) = &self.randzone {
            mass(z.breite, 0.2, 3., "Die Breite der Randzone")?;
            abstand_pruefen(z.abstand)?;
        }
        if self.fugen.len() > 32 || self.fest.len() + self.frei.len() > 256 {
            return Err("Zu viele Fugen oder Einbauten in einem Raum.".into());
        }
        for [a, b] in &self.fugen {
            ort_pruefen(*a)?;
            ort_pruefen(*b)?;
            if a.dist(*b) < 0.1 {
                return Err("Eine Bewegungsfuge ist kürzer als 10 cm.".into());
            }
        }
        wahlwert(self.kennwert.as_ref(), 0.01, 50., "Kennwert K_H")?;
        wahlwert(self.kennwert_rand.as_ref(), 0.01, 50., "Kennwert K_H der Randzone")?;
        wahlwert(self.grenzstrom.as_ref(), 1., 1000., "Grenzwärmestromdichte")?;
        let Some(h) = &self.hand else { return Ok(()) };
        if h.stempel.len() > 64 || h.kreise.len() > 64 {
            return Err("Die festgehaltene Rohrführung ist unlesbar.".into());
        }
        for k in &h.kreise {
            abstand_pruefen(k.abstand)?;
            if !(4..=20_000).contains(&k.rohr.len()) || k.anbindung.len() == 1 || k.anbindung.len() > 2_000 {
                return Err("Ein Kreis braucht mindestens drei verschiedene Punkte.".into());
            }
            k.rohr.iter().chain(&k.anbindung).try_for_each(|p| ort_pruefen(*p))?;
            let ende = k.rohr[k.rohr.len() - 1];
            if k.rohr[0].dist(ende) > 1e-6 || k.anbindung.last().is_some_and(|p| p.dist(ende) > 1e-6) {
                return Err("Ein Kreis muss an seinem Anschluss beginnen und enden.".into());
            }
        }
        Ok(())
    }
}

impl Vorgaben {
    fn pruefe(&self) -> R<()> {
        wahlwert(self.kreislaenge.as_ref(), 10., 500., "Höchste Kreislänge in m")?;
        for (w, name) in [
            (&self.boden_aufenthalt, "Bodentemperatur im Aufenthaltsraum in °C"),
            (&self.boden_bad, "Bodentemperatur im Bad in °C"),
            (&self.boden_rand, "Bodentemperatur in der Randzone in °C"),
        ] {
            wahlwert(w.as_ref(), 15., 60., name)?;
        }
        wahlwert(self.feldlaenge.as_ref(), 1., 100., "Seitenlänge eines Estrichfelds in m")?;
        wahlwert(self.feldflaeche.as_ref(), 1., 1000., "Fläche eines Estrichfelds in m²")?;
        wahlwert(self.schornstein.as_ref(), 0., 2., "Abstand zum Schornstein in m")?;
        if let Some(r) = &self.rohr {
            satz(&r.bezeichnung, 60, "Die Bezeichnung des Rohrs")?;
            mass(r.aussen, 0.005, 0.05, "Den Außendurchmesser des Rohrs")?;
            mass(r.wand, 0.0005, 0.01, "Die Wanddicke des Rohrs")?;
            if 2. * r.wand >= r.aussen {
                return Err("Die Wanddicke passt nicht zum Rohrdurchmesser.".into());
            }
            if let Some(mm) = r.radius_mm {
                if !mm.is_finite() || mm <= r.aussen * 500. {
                    return Err("Der Biegeradius der Achse muss größer als der halbe Außendurchmesser sein.".into());
                }
            }
            leitwert(r.lambda, "Rohr")?;
            beleg(&r.beleg, "Heizrohr")?;
        }
        if self.stoffe.len() > 100 {
            return Err("Mehr als 100 Baustoffe mit Wärmeleitfähigkeit.".into());
        }
        for (i, s) in self.stoffe.iter().enumerate() {
            satz(&s.stoff, 120, "Der Baustoff")?;
            leitwert(s.wert, &s.stoff)?;
            beleg(&s.beleg, &s.stoff)?;
            if self.stoffe[..i].iter().any(|a| a.stoff.trim() == s.stoff.trim()) {
                return Err(format!("„{}“ steht zweimal in den Baustoffen.", s.stoff.trim()));
            }
        }
        Ok(())
    }
    /// Wärmeleitfähigkeit eines Baustoffs aus dem Bodenaufbau.
    pub fn lambda(&self, stoff: &str) -> Option<f64> {
        self.stoffe.iter().find(|s| s.stoff.trim() == stoff.trim()).map(|s| s.wert)
    }
}
fn leitwert(v: f64, name: &str) -> R<()> {
    if (0.005..=500.).contains(&v) {
        Ok(())
    } else {
        Err(format!("Wärmeleitfähigkeit von {name} von 0,005 bis 500 W/(mK) eingeben."))
    }
}

impl Fussbodenheizungen {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
    /// Prüfung beim Öffnen und nach jeder Änderung. Ob Raum, Verteiler und
    /// Heizkreis noch passen, sagen die Befunde.
    pub fn pruefe(&self, geschosse: usize) -> R<()> {
        if self.verteiler.len() + self.raeume.len() > 2000 {
            return Err("Mehr als 2000 beheizte Räume und Verteiler im Projekt.".into());
        }
        let mut ids = self.verteiler.keys().chain(self.raeume.keys());
        if ids.any(|id| *id == 0 || *id > self.zaehler) {
            return Err("Kennung einer Fußbodenheizung passt nicht.".into());
        }
        self.vorgaben.pruefe()?;
        for (id, v) in &self.verteiler {
            v.pruefe(geschosse).map_err(|e| format!("{}: {e}", v.titel(*id)))?;
        }
        for (id, r) in &self.raeume {
            r.pruefe(geschosse).map_err(|e| format!("{}: {e}", r.titel(*id)))?;
            if let Some(v) = r.verteiler.filter(|v| !self.verteiler.contains_key(v)) {
                return Err(format!("{}: {} gibt es nicht.", r.titel(*id), verteilerkennung(v)));
            }
        }
        Ok(())
    }
    fn neu(&mut self) -> u32 {
        self.zaehler += 1;
        self.zaehler
    }
    /// Neue Geschossordnung. `positionen` nennt je bisherigem Geschoss die
    /// neue Stelle.
    fn umordnen(&mut self, positionen: &[Option<usize>]) -> R<()> {
        let ort = |i: usize, titel: String| {
            let da = positionen.get(i).copied().flatten();
            da.ok_or_else(|| format!("{titel} liegt im gelöschten Geschoss. Zuerst die Fußbodenheizung dort entfernen."))
        };
        for (id, v) in &mut self.verteiler {
            v.ebene = ort(v.ebene, v.titel(*id))?;
        }
        for (id, r) in &mut self.raeume {
            r.ebene = ort(r.ebene, r.titel(*id))?;
        }
        Ok(())
    }
}

/// Neue Geschossordnung im Projekt.
pub(crate) fn umordnen(b: &mut Book, positionen: &[Option<usize>]) -> R<()> {
    let mut neu = b.fussbodenheizung.clone();
    neu.umordnen(positionen)?;
    b.fussbodenheizung = neu;
    Ok(())
}

/// Eine Änderung an der Fußbodenheizung, von Hand und durch den KI-Agenten.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "vorgang", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Vorgang {
    Raum {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bauteil: Option<String>,
        angabe: Raumheizung,
    },
    Verteiler {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bauteil: Option<String>,
        angabe: Verteiler,
    },
    Vorgaben {
        angabe: Vorgaben,
    },
    /// Einen Punkt der Rohrführung ändern. `kreis` ist etwa „BH-01.2“.
    Punkt {
        kreis: String,
        teil: Leitungsteil,
        griff: Handgriff,
        nr: usize,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ort: Option<Pt>,
    },
    /// Kreise eines Raums neu verlegen oder im jetzigen Stand festhalten.
    Fuehrung {
        bauteil: String,
        art: Fuehrungsart,
    },
    Entfernen {
        bauteil: String,
    },
}

/// Nummer eines vorhandenen Bauteils aus seiner Kennung.
fn finde<T>(liste: &BTreeMap<u32, T>, bauteil: &str, kennung: fn(u32) -> String) -> R<u32> {
    let id = liste.keys().copied().find(|id| kennung(*id) == bauteil.trim());
    id.ok_or_else(|| format!("{} gibt es nicht.", bauteil.trim()))
}

impl Vorgang {
    /// Neuer Projektstand und Text der Änderung. Am Projekt ändert sich nichts.
    pub fn anwenden(&self, doc: &Doc, book: &Book) -> R<(Book, String)> {
        let mut b = book.clone();
        let f = &mut *b.fussbodenheizung;
        let was = |alt: bool| if alt { "geändert" } else { "eingesetzt" };
        let text = match self {
            Self::Raum { bauteil, angabe } => {
                let alt = bauteil.as_ref().map(|t| finde(&f.raeume, t, raumkennung)).transpose()?;
                flaeche::frei(doc, book, alt, angabe)?;
                let id = alt.unwrap_or_else(|| f.neu());
                let mut r = angabe.clone();
                // Die festgehaltene Führung ändern nur „punkt“ und „fuehrung“.
                r.hand = f.raeume.get(&id).and_then(|r| r.hand.clone());
                let text = format!("{} {}", r.titel(id), was(alt.is_some()));
                f.raeume.insert(id, r);
                text
            }
            Self::Verteiler { bauteil, angabe } => {
                let alt = bauteil.as_ref().map(|t| finde(&f.verteiler, t, verteilerkennung)).transpose()?;
                let id = alt.unwrap_or_else(|| f.neu());
                f.verteiler.insert(id, angabe.clone());
                format!("{} {}", angabe.titel(id), was(alt.is_some()))
            }
            Self::Vorgaben { angabe } => {
                f.vorgaben = angabe.clone();
                "Vorgaben der Fußbodenheizung geändert".into()
            }
            Self::Punkt { kreis, teil, griff, nr, ort } => {
                let (raum, k) = kreis_finden(f, kreis)?;
                let mut hand = festhalten(doc, book, raum)?;
                let anzahl = hand.kreise.len();
                let fehlt = || format!("{} hat nur {anzahl} Kreise.", raumkennung(raum));
                bewegen(hand.kreise.get_mut(k).ok_or_else(fehlt)?, *teil, *griff, *nr, *ort)?;
                f.raeume.get_mut(&raum).ok_or("Der Raum fehlt.")?.hand = Some(hand);
                format!("{}: {}", kreis.trim(), griff.titel())
            }
            Self::Fuehrung { bauteil, art } => {
                let raum = finde(&f.raeume, bauteil, raumkennung)?;
                let (hand, text) = match art {
                    Fuehrungsart::Automatisch => (None, "neu verlegt"),
                    Fuehrungsart::Festhalten => (Some(festhalten(doc, book, raum)?), "festgehalten"),
                };
                let r = f.raeume.get_mut(&raum).ok_or("Der Raum fehlt.")?;
                r.hand = hand;
                format!("{}: Rohrführung {text}", r.titel(raum))
            }
            Self::Entfernen { bauteil } => {
                if let Ok(id) = finde(&f.raeume, bauteil, raumkennung) {
                    f.raeume.remove(&id);
                } else {
                    let id = finde(&f.verteiler, bauteil, verteilerkennung)?;
                    f.verteiler.remove(&id);
                    for r in f.raeume.values_mut().filter(|r| r.verteiler == Some(id)) {
                        r.verteiler = None;
                    }
                }
                format!("{} entfernt", bauteil.trim())
            }
        };
        b.fussbodenheizung.pruefe(geschosse(&b))?;
        Ok((b, text))
    }
}
/// Ohne Gebäude hat der Plan genau eine Ebene.
fn geschosse(b: &Book) -> usize {
    b.house.as_ref().map_or(1, |h| h.levels.len())
}

/// Raum und Stelle eines Kreises aus „BH-01.2“.
fn kreis_finden(f: &Fussbodenheizungen, kreis: &str) -> R<(u32, usize)> {
    let fehlt = || format!("Den Kreis {} gibt es nicht.", kreis.trim());
    let (raum, nr) = kreis.trim().split_once('.').ok_or_else(fehlt)?;
    let nr: usize = nr.parse().map_err(|_| fehlt())?;
    Ok((finde(&f.raeume, raum, raumkennung)?, nr.checked_sub(1).ok_or_else(fehlt)?))
}

/// Der jetzige Stand aller Kreise eines Raums mit frischem Stempel. Eine schon
/// festgehaltene Führung bleibt Punkt für Punkt erhalten.
fn festhalten(doc: &Doc, book: &Book, id: u32) -> R<Handstand> {
    let (v, stempel) = stand::raum_verlegen(doc, book, id)?;
    if v.kreise.is_empty() {
        return Err(format!("{} hat noch keine Kreise zum Festhalten.", raumkennung(id)));
    }
    let kreise = v.kreise.into_iter().map(|k| Handkreis {
        zone: k.zone,
        abstand: k.abstand,
        rohr: k.rohr,
        anbindung: k.anbindung.unwrap_or_default(),
    });
    Ok(Handstand { stempel, kreise: kreise.collect() })
}

/// Ändert einen Punkt. Der Anschluss gehört zu Rohr und Anbindung zugleich.
fn bewegen(k: &mut Handkreis, teil: Leitungsteil, griff: Handgriff, nr: usize, ort: Option<Pt>) -> R<()> {
    let ziel = || ort.ok_or_else(|| "Die neue Lage des Punkts fehlt.".to_string());
    let feld = teil == Leitungsteil::Feld;
    if !feld && k.anbindung.is_empty() {
        return Err("Der Kreis hat noch keine Anbindung zum Verteiler.".into());
    }
    let n = if feld { k.rohr.len() } else { k.anbindung.len() };
    if nr >= n {
        return Err(format!("Der Punkt {nr} fehlt. Die Leitung hat die Punkte 0 bis {}.", n - 1));
    }
    let anschluss = nr == n - 1 || feld && nr == 0;
    if griff == Handgriff::Verschieben && anschluss {
        let p = ziel()?;
        let letzter = k.rohr.len() - 1;
        k.rohr[0] = p;
        k.rohr[letzter] = p;
        if let Some(q) = k.anbindung.last_mut() {
            *q = p;
        }
        return Ok(());
    }
    let punkte = if feld { &mut k.rohr } else { &mut k.anbindung };
    match griff {
        Handgriff::Verschieben if !feld && nr == 0 => {
            return Err("Der erste Punkt liegt am Verteiler. Dafür den Verteiler versetzen.".into());
        }
        Handgriff::Verschieben => punkte[nr] = ziel()?,
        Handgriff::Einfuegen if nr == n - 1 => {
            return Err("Hinter dem letzten Punkt endet die Leitung.".into());
        }
        Handgriff::Einfuegen => punkte.insert(nr + 1, ziel()?),
        Handgriff::Entfernen if anschluss || nr == 0 => {
            return Err("Anfang und Ende der Leitung bleiben. Den Punkt stattdessen verschieben.".into());
        }
        Handgriff::Entfernen if feld && n <= 4 => {
            return Err("Ein Kreis braucht mindestens drei verschiedene Punkte.".into());
        }
        Handgriff::Entfernen => {
            punkte.remove(nr);
        }
    }
    Ok(())
}
