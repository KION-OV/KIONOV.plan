//! BIM-37 · Schornstein als durchgehender Zug von der Feuerstätte bis über
//! Dach, dazu Ofen und Kamin mit Anschluss.
//!
//! Gespeichert werden Querschnitt, Schalen, Lage, Fuß und Höhe über Dach.
//! Länge, Öffnungen in Decken und Dach und die Oberkante folgen in
//! [`stand`] aus Geschossen und Dachmodell. Eine Dachdurchdringung „Kamin“
//! aus BIM-24 kann der Zug übernehmen. Sie steht dann im Zug und kehrt beim
//! Entfernen unverändert zurück. Abstände zu Holz sind Angaben mit Quelle.
//! Eine Heizrechnung oder ein Nachweis der Abgasanlage gehört nicht hierher.
use crate::baukoerper::dach::{daecher, neu_erzeugen};
use crate::dacheinbau::{Art as Einbauart, Einbau, Mindestabstand};
use crate::detail::Book;
use crate::kern::{Doc, Pt};
use crate::keller::auswahl;
use crate::werkbereich::maske::{belegtes, mass, satz, wahlsatz};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

mod ansicht;
mod bereich;
mod fachauftrag;
pub(crate) mod oeffnung;
pub(crate) mod stand;
#[cfg(test)]
pub(crate) mod tests;

pub(crate) use ansicht::{drucken, flaechen, schnitt, tabelle};
pub(crate) use bereich::Bereich;
pub(crate) use fachauftrag::FACHAUFTRAG;
pub(crate) use oeffnung::{durchfuehrungen, oeffnungen};
pub(crate) use stand::{auswerten, Stand};

type R<T> = Result<T, String>;

auswahl! {
    /// Schale von innen nach außen.
    Schalenart {
        Innenrohr = "innenrohr", "Innenrohr";
        Daemmung = "daemmung", "Wärmedämmung";
        Luftspalt = "luftspalt", "Luftspalt";
        Mantel = "mantel", "Mantelstein";
    }
}
auswahl! {
    Ofenart {
        Ofen = "ofen", "Ofen";
        Kamin = "kamin", "Offener Kamin";
        Kamineinsatz = "kamineinsatz", "Kamineinsatz";
        Herd = "herd", "Holzherd";
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Schale {
    pub art: Schalenart,
    pub dicke: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub baustoff: Option<String>,
}
/// Reinigungsöffnung an einer Seite des Zugs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Reinigung {
    pub ebene: usize,
    /// Unterkante über dem Fußboden.
    pub hoehe: f64,
    pub breite: f64,
    pub hoch: f64,
    /// 0 zeigt im ungedrehten Plan nach unten, dann gegen den Uhrzeigersinn
    /// nach rechts, oben und links.
    #[serde(default, skip_serializing_if = "null")]
    pub seite: usize,
}
fn null(v: &usize) -> bool {
    *v == 0
}
fn ungedreht(v: &f64) -> bool {
    *v == 0.
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Zug {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Geschoss, in dem der Zug steht.
    pub von: usize,
    /// Fuß über dem Fußboden dieses Geschosses.
    pub fuss: f64,
    /// Mitte im Grundriss.
    pub ort: Pt,
    /// Drehung im Grundriss in Grad.
    #[serde(default, skip_serializing_if = "ungedreht")]
    pub drehung: f64,
    /// Lichter Querschnitt, bei runden Zügen der Durchmesser.
    pub breite: f64,
    pub tiefe: f64,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub rund: bool,
    /// Von innen nach außen.
    pub schalen: Vec<Schale>,
    /// Spalt zu Decken aus Beton.
    pub fuge: f64,
    /// Verlangter Abstand zu Holz. Er weitet die Öffnung in Dach und
    /// Holzdecken.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub abstand: Option<Mindestabstand>,
    /// Oberkante lotrecht über der Dachfläche an der Mitte.
    pub ueber_dach: f64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reinigung: Vec<Reinigung>,
    /// Übernommene Dachdurchdringung aus BIM-24, unverändert aufbewahrt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kamin: Option<Einbau>,
}
/// Anschluss einer Feuerstätte an einen Zug.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Anschluss {
    /// Nummer des Zugs.
    pub zug: u32,
    /// Rohrachse am Zug über dem Fußboden der Feuerstätte.
    pub hoehe: f64,
    pub durchmesser: f64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Feuerstaette {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    pub art: Ofenart,
    pub ebene: usize,
    pub ort: Pt,
    #[serde(default, skip_serializing_if = "ungedreht")]
    pub drehung: f64,
    pub breite: f64,
    pub tiefe: f64,
    pub hoehe: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub baustoff: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anschluss: Option<Anschluss>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Schornsteine {
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub zuege: BTreeMap<u32, Zug>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub feuerstaetten: BTreeMap<u32, Feuerstaette>,
    /// Zuletzt vergebene Nummer. Kennungen werden nicht wiederverwendet.
    pub zaehler: u32,
}

pub(crate) fn zugkennung(id: u32) -> String {
    format!("ZU-{id:02}")
}
pub(crate) fn ofenkennung(id: u32) -> String {
    format!("FS-{id:02}")
}

fn drehung_pruefen(v: f64) -> R<()> {
    if (-360. ..=360.).contains(&v) {
        Ok(())
    } else {
        Err("Die Drehung von −360 bis 360° eingeben.".into())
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

impl Zug {
    pub fn titel(&self, id: u32) -> String {
        match self.name.trim() {
            "" => format!("{} · Schornstein", zugkennung(id)),
            n => format!("{} · {n}", zugkennung(id)),
        }
    }
    /// Dicke aller Schalen.
    pub fn wandung(&self) -> f64 {
        self.schalen.iter().map(|s| s.dicke).sum()
    }
    /// Außenmaß.
    pub fn aussen(&self) -> (f64, f64) {
        let d = 2. * self.wandung();
        (self.breite + d, self.tiefe + d)
    }
    /// Lichter Querschnitt in m².
    pub fn querschnitt(&self) -> f64 {
        self.flaeche(0.)
    }
    /// Querschnitt innerhalb des Umrisses, der `zugabe` vor der lichten Kante
    /// liegt.
    pub fn flaeche(&self, zugabe: f64) -> f64 {
        let (b, t) = (self.breite + 2. * zugabe, self.tiefe + 2. * zugabe);
        if self.rund { b * b * std::f64::consts::FRAC_PI_4 } else { b * t }
    }
    /// Umriss im Grundriss, gegen den Uhrzeigersinn im Koordinatenkreuz.
    pub fn umriss(&self, zugabe: f64) -> Vec<Pt> {
        let (b, t) = (self.breite * 0.5 + zugabe, self.tiefe * 0.5 + zugabe);
        if self.rund {
            // 24-Eck mit der Fläche des Kreises, wie bei runden Dacheinbauten.
            const N: usize = 24;
            let schritt = std::f64::consts::TAU / N as f64;
            let r = b * (schritt / schritt.sin()).sqrt();
            let w0 = self.drehung.to_radians();
            return (0..N)
                .map(|i| (w0 + (i as f64 + 0.5) * schritt).sin_cos())
                .map(|(s, c)| self.ort + Pt::new(r * c, r * s))
                .collect();
        }
        rechteck(self.ort, self.drehung, b, t)
    }
    fn pruefe(&self, n: usize) -> R<()> {
        if !self.name.is_empty() {
            satz(&self.name, 60, "Der Name")?;
        }
        ebene_pruefen(self.von, n)?;
        ort_pruefen(self.ort)?;
        drehung_pruefen(self.drehung)?;
        mass(self.fuss, 0., 10., "Den Fuß über dem Fußboden")?;
        mass(self.breite, 0.05, 2., if self.rund { "Den lichten Durchmesser" } else { "Die lichte Breite" })?;
        mass(self.tiefe, 0.05, 2., "Die lichte Tiefe")?;
        if self.rund && self.breite != self.tiefe {
            return Err("Ein runder Zug hat nur einen Durchmesser.".into());
        }
        if self.schalen.is_empty() || self.schalen.len() > 8 {
            return Err("Eine bis acht Schalen eintragen.".into());
        }
        for s in &self.schalen {
            mass(s.dicke, 0.0005, 0.5, "Die Dicke der Schale")?;
            wahlsatz(s.baustoff.as_ref(), 80, "Der Baustoff der Schale")?;
        }
        mass(self.fuge, 0., 0.5, "Den Spalt zur Decke")?;
        belegtes(self.abstand.as_ref(), 0., 2., "Den Abstand zu Holz")?;
        mass(self.ueber_dach, 0.05, 15., "Die Höhe über der Dachfläche")?;
        if self.reinigung.len() > 8 {
            return Err("Bis zu acht Reinigungsöffnungen eintragen.".into());
        }
        for r in &self.reinigung {
            ebene_pruefen(r.ebene, n)?;
            mass(r.hoehe, 0., 20., "Die Höhe der Reinigungsöffnung")?;
            mass(r.breite, 0.05, 1., "Die Breite der Reinigungsöffnung")?;
            mass(r.hoch, 0.05, 1., "Das Höhenmaß der Reinigungsöffnung")?;
            if r.seite > 3 {
                return Err("Die Seite der Reinigungsöffnung von 0 bis 3 wählen.".into());
            }
        }
        if let Some(k) = &self.kamin {
            k.pruefe()?;
            if k.art != Einbauart::Kamin {
                return Err("Der Zug kann nur einen Kamin am Dach übernehmen.".into());
            }
        }
        Ok(())
    }
    /// Richtung der Seite einer Reinigungsöffnung in Grad und Abstand der
    /// Außenseite von der Mitte. Im ungedrehten Plan zeigt Seite 0 nach unten,
    /// also zu größerem y.
    fn seite(&self, r: &Reinigung) -> (f64, f64) {
        let (b, t) = self.aussen();
        (self.drehung + 90. - 90. * r.seite as f64, if r.seite % 2 == 0 { t } else { b } * 0.5)
    }
    /// Reinigungsöffnung im Grundriss an der Außenseite.
    fn seitenlinie(&self, r: &Reinigung) -> [Pt; 2] {
        let (w, ab) = self.seite(r);
        let (s, c) = w.to_radians().sin_cos();
        let (m, u) = (self.ort + Pt::new(c, s) * ab, Pt::new(-s, c) * (r.breite * 0.5));
        [m - u, m + u]
    }
}
/// Gedrehtes Rechteck mit halben Seitenlängen.
pub(crate) fn rechteck(ort: Pt, drehung: f64, b: f64, t: f64) -> Vec<Pt> {
    let (s, c) = drehung.to_radians().sin_cos();
    let ecke = |x: f64, y: f64| ort + Pt::new(x * c - y * s, x * s + y * c);
    vec![ecke(-b, -t), ecke(b, -t), ecke(b, t), ecke(-b, t)]
}

impl Feuerstaette {
    pub fn titel(&self, id: u32) -> String {
        match self.name.trim() {
            "" => format!("{} · {}", ofenkennung(id), self.art.titel()),
            n => format!("{} · {n}", ofenkennung(id)),
        }
    }
    pub fn umriss(&self) -> Vec<Pt> {
        rechteck(self.ort, self.drehung, self.breite * 0.5, self.tiefe * 0.5)
    }
    fn pruefe(&self, n: usize) -> R<()> {
        if !self.name.is_empty() {
            satz(&self.name, 60, "Der Name")?;
        }
        ebene_pruefen(self.ebene, n)?;
        ort_pruefen(self.ort)?;
        drehung_pruefen(self.drehung)?;
        mass(self.breite, 0.1, 5., "Die Breite der Feuerstätte")?;
        mass(self.tiefe, 0.1, 5., "Die Tiefe der Feuerstätte")?;
        mass(self.hoehe, 0.1, 5., "Die Höhe der Feuerstätte")?;
        wahlsatz(self.baustoff.as_ref(), 80, "Der Baustoff der Feuerstätte")?;
        if let Some(a) = &self.anschluss {
            mass(a.hoehe, 0.05, 10., "Die Höhe des Anschlusses")?;
            mass(a.durchmesser, 0.05, 1., "Den Durchmesser des Rauchrohrs")?;
        }
        Ok(())
    }
}

impl Schornsteine {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
    /// Prüfung beim Öffnen und nach jeder Änderung. `geschosse` ist null ohne
    /// Gebäude. Ob Dach und Decken noch passen, sagen die Befunde.
    pub fn pruefe(&self, geschosse: usize) -> R<()> {
        if self.zuege.is_empty() && self.feuerstaetten.is_empty() {
            return Ok(());
        }
        if geschosse == 0 {
            return Err("Für Schornstein und Feuerstätte fehlt das Gebäude.".into());
        }
        if self.zuege.len() + self.feuerstaetten.len() > 128 {
            return Err("Mehr als 128 Züge und Feuerstätten im Projekt.".into());
        }
        let mut ids = self.zuege.keys().chain(self.feuerstaetten.keys());
        if ids.any(|id| *id == 0 || *id > self.zaehler) {
            return Err("Kennung eines Schornsteins passt nicht.".into());
        }
        for (id, z) in &self.zuege {
            z.pruefe(geschosse).map_err(|e| format!("{}: {e}", z.titel(*id)))?;
        }
        for (id, f) in &self.feuerstaetten {
            f.pruefe(geschosse).map_err(|e| format!("{}: {e}", f.titel(*id)))?;
            if let Some(a) = f.anschluss.as_ref().filter(|a| !self.zuege.contains_key(&a.zug)) {
                return Err(format!("{}: {} gibt es nicht.", f.titel(*id), zugkennung(a.zug)));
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
    pub fn umordnen(&mut self, positionen: &[Option<usize>]) -> R<()> {
        let ort = |i: usize, titel: String| {
            let da = positionen.get(i).copied().flatten();
            da.ok_or_else(|| format!("{titel} steht im gelöschten Geschoss. Zuerst das Bauteil versetzen oder entfernen."))
        };
        for (id, z) in &mut self.zuege {
            z.von = ort(z.von, z.titel(*id))?;
            // Eine Reinigungsöffnung im gelöschten Geschoss entfällt.
            z.reinigung.retain_mut(|r| {
                let neu = positionen.get(r.ebene).copied().flatten();
                r.ebene = neu.unwrap_or(0);
                neu.is_some()
            });
        }
        for (id, f) in &mut self.feuerstaetten {
            f.ebene = ort(f.ebene, f.titel(*id))?;
        }
        Ok(())
    }
}

/// Eine Änderung an Schornstein oder Feuerstätte, von Hand und durch den
/// KI-Agenten.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "vorgang", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Vorgang {
    Zug {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bauteil: Option<String>,
        angabe: Zug,
    },
    Feuerstaette {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bauteil: Option<String>,
        angabe: Feuerstaette,
    },
    Entfernen { bauteil: String },
}

/// Nummer eines vorhandenen Bauteils aus seiner Kennung.
fn finde<T>(liste: &BTreeMap<u32, T>, bauteil: &str, kennung: fn(u32) -> String) -> R<u32> {
    let id = liste.keys().copied().find(|id| kennung(*id) == bauteil.trim());
    id.ok_or_else(|| format!("{} gibt es nicht.", bauteil.trim()))
}

impl Vorgang {
    /// Neuer Projektstand und Text der Änderung. Am Projekt ändert sich
    /// nichts. Dachkörper und mehrschichtige Decken sind schon nachgeführt.
    pub fn anwenden(&self, doc: &Doc, book: &Book) -> R<(Book, String)> {
        let mut b = book.clone();
        let text = match self {
            Self::Zug { bauteil, angabe } => {
                let alt = match bauteil {
                    Some(t) => Some(finde(&b.schornsteine.zuege, t, zugkennung)?),
                    None => None,
                };
                let id = alt.unwrap_or_else(|| b.schornsteine.neu());
                let mut z = angabe.clone();
                // Die übernommene Durchdringung gehört dem Programm.
                z.kamin = alt.and_then(|id| b.schornsteine.zuege[&id].kamin.clone());
                let mut text = format!("{} {}", z.titel(id), if alt.is_none() { "eingesetzt" } else { "geändert" });
                if let Some(k) = oeffnung::freier_kamin(&b, &z).filter(|_| z.kamin.is_none()) {
                    b.dacheinbauten.liste.retain(|e| e.id != k.id);
                    text += &format!(", führt jetzt „{}“ am Dach", k.name.trim());
                    z.kamin = Some(k);
                }
                b.schornsteine.zuege.insert(id, z);
                text
            }
            Self::Feuerstaette { bauteil, angabe } => {
                let id = match bauteil {
                    Some(t) => finde(&b.schornsteine.feuerstaetten, t, ofenkennung)?,
                    None => b.schornsteine.neu(),
                };
                b.schornsteine.feuerstaetten.insert(id, angabe.clone());
                format!("{} {}", angabe.titel(id), if bauteil.is_none() { "eingesetzt" } else { "geändert" })
            }
            Self::Entfernen { bauteil } => {
                let s = &mut b.schornsteine;
                if let Ok(id) = finde(&s.zuege, bauteil, zugkennung) {
                    let z = s.zuege.remove(&id).ok_or("Der Zug fehlt.")?;
                    for f in s.feuerstaetten.values_mut() {
                        f.anschluss = f.anschluss.take().filter(|a| a.zug != id);
                    }
                    // Eine übernommene Durchdringung steht wieder für sich.
                    let dach_da = |k: &Einbau| daecher(book).iter().any(|d| d.id == k.dach);
                    b.dacheinbauten.liste.extend(z.kamin.filter(dach_da));
                } else {
                    let id = finde(&s.feuerstaetten, bauteil, ofenkennung)?;
                    s.feuerstaetten.remove(&id);
                }
                format!("{} entfernt", bauteil.trim())
            }
        };
        let geschosse = b.house.as_ref().map_or(0, |h| h.levels.len());
        b.schornsteine.pruefe(geschosse)?;
        b.dacheinbauten.pruefe()?;
        nachfuehren(doc, book, &mut b)?;
        Ok((b, text))
    }
}

/// Zug, dem diese Dachdurchführung gehört.
pub(crate) fn fuehrt(b: &Book, id: &str) -> Option<String> {
    let uebernommen = b.schornsteine.zuege.iter().find(|(_, z)| z.kamin.as_ref().is_some_and(|k| k.id == id));
    let gerechnet = || durchfuehrungen(b).into_iter().find(|e| e.id == id).map(|e| e.name);
    uebernommen.map(|(n, z)| z.titel(*n)).or_else(gerechnet)
}

/// Neue Geschossordnung samt Öffnungen in mehrschichtigen Decken.
pub(crate) fn umordnen(b: &mut Book, positionen: &[Option<usize>]) -> R<Vec<String>> {
    if b.schornsteine.is_empty() {
        return Ok(Vec::new());
    }
    let mut neu = b.schornsteine.clone();
    neu.umordnen(positionen)?;
    let zahl = |s: &Schornsteine| s.zuege.values().map(|z| z.reinigung.len()).sum::<usize>();
    let weg = zahl(&b.schornsteine) - zahl(&neu);
    b.schornsteine = neu;
    let mut decken = b.decken.clone();
    oeffnung::decken_oeffnen(b, &mut decken);
    b.decken = decken;
    Ok((weg > 0).then(|| format!("Entfallende Reinigungsöffnungen · {weg}")).into_iter().collect())
}

/// Erzeugt die betroffenen Dachkörper neu und öffnet mehrschichtige Decken.
fn nachfuehren(doc: &Doc, alt: &Book, b: &mut Book) -> R<()> {
    let (vorher, jetzt) = (durchfuehrungen(alt), durchfuehrungen(b));
    if vorher != jetzt || alt.dacheinbauten != b.dacheinbauten {
        let ids: BTreeSet<String> = vorher.iter().chain(&jetzt).map(|e| e.dach.clone()).collect();
        for id in ids {
            neu_erzeugen(b, &id)?;
        }
        // Innenwände mit Dachanschluss dürfen nicht unter einer Öffnung enden.
        b.volumes.forms.verify(doc, b)?;
    }
    let mut decken = b.decken.clone();
    oeffnung::decken_oeffnen(b, &mut decken);
    b.decken = decken;
    Ok(())
}
