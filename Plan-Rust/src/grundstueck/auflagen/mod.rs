//! LAND-04 · Baufenster und Grundstücksauflagen.
//!
//! PLAN liefert keine Rechtswerte. Jede Zahl trägt eine Person oder der Agent
//! mit Fundstelle ein, gebunden an ein gewähltes Regelprofil. Fehlt der Wert,
//! der Verlauf oder die Quelle, bleibt die Auflage offen und sperrt die
//! Freigabe. Eine Ausnahme wirkt nur mit Begründung, Beleg und Wert.
//!
//! LAND-14 ergänzt Dachanteil, Giebel, Eckbögen, Dachüberstand und
//! Untergeschosse. Auch diese Ansätze kommen aus dem gewählten Regelprofil.
//!
//! EUR-08 führt Bauordnung, Bebauungsplan, Grenzen, Auflagen und Bescheid als
//! gemeinsame Grundlagen. Eine Ausnahme ist eine Entscheidung und gilt nur für
//! die genannten Flurstücke.
use super::*;
use crate::regelwerk;
use crate::regelwerk::grundlage::Bindung; // EUR-08
use crate::wegsuche::grenzwert::Grenzwert;
use ansatz::{Ansatz, Giebelform, Posten};
use grundlagen::{Entscheidung, Ergebnis, Grenzbezug};
use std::collections::BTreeMap;

pub(crate) mod ansatz; // LAND-14
pub(crate) mod feld; // LAND-14
pub(crate) mod freigabe;
pub(crate) mod gemeinde; // EUR-08
pub(crate) mod grundlagen; // EUR-08
pub(crate) mod haus;
pub(crate) mod musterhaus; // LAND-14
pub(crate) mod pruefung;
pub(crate) mod schnitt;
mod wandkopf; // LAND-14
#[cfg(test)]
mod dachtests; // LAND-14
#[cfg(test)]
mod gemeindetests; // EUR-08
#[cfg(test)]
pub(crate) mod tests;

const MAX_AUFLAGEN: usize = 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Art {
    Baulinie,
    Baugrenze,
    Grenzabstand,
    Abstandsflaeche,
    Hoehe,
    Wegerecht,
    Schutzstreifen,
    Grundflaechenzahl,
    Geschossflaechenzahl,
}
/// Was eine Auflage an eigener Geometrie braucht.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Verlauf {
    Keiner,
    Linie,
    Flaeche,
    LinieOderFlaeche,
}
impl Art {
    pub(crate) const ALLE: [Self; 9] = [
        Self::Baulinie,
        Self::Baugrenze,
        Self::Grenzabstand,
        Self::Abstandsflaeche,
        Self::Hoehe,
        Self::Wegerecht,
        Self::Schutzstreifen,
        Self::Grundflaechenzahl,
        Self::Geschossflaechenzahl,
    ];
    pub(crate) fn titel(self) -> &'static str {
        match self {
            Self::Baulinie => "Baulinie",
            Self::Baugrenze => "Baugrenze",
            Self::Grenzabstand => "Grenzabstand",
            Self::Abstandsflaeche => "Abstandsfläche",
            Self::Hoehe => "Höhenbegrenzung",
            Self::Wegerecht => "Wegerecht",
            Self::Schutzstreifen => "Schutzstreifen",
            Self::Grundflaechenzahl => "Grundflächenzahl",
            Self::Geschossflaechenzahl => "Geschossflächenzahl",
        }
    }
    /// Bedeutung des eingetragenen Werts, leer ohne Wert.
    pub(crate) fn wert(self) -> &'static str {
        match self {
            Self::Baulinie => "größte Abweichung in m",
            Self::Baugrenze => "",
            Self::Grenzabstand => "Mindestabstand in m",
            Self::Abstandsflaeche => "Faktor zur Wandhöhe",
            Self::Hoehe => "größte Höhe in m",
            Self::Wegerecht => "ganze Breite in m",
            Self::Schutzstreifen => "Breite je Seite in m",
            Self::Grundflaechenzahl | Self::Geschossflaechenzahl => "größte Zahl",
        }
    }
    pub(crate) fn verlauf(self) -> Verlauf {
        match self {
            Self::Baulinie | Self::Wegerecht => Verlauf::Linie,
            Self::Baugrenze => Verlauf::Flaeche,
            Self::Schutzstreifen => Verlauf::LinieOderFlaeche,
            _ => Verlauf::Keiner,
        }
    }
    /// Braucht die Auflage einen Höhenbezug?
    pub(crate) fn mit_bezug(self) -> bool {
        matches!(self, Self::Abstandsflaeche | Self::Hoehe)
    }
    /// Einheit des Prüfergebnisses und einer Ausnahme.
    pub(crate) fn einheit(self) -> &'static str {
        match self {
            Self::Baugrenze | Self::Abstandsflaeche => "m²",
            Self::Grundflaechenzahl | Self::Geschossflaechenzahl => "",
            _ => "m",
        }
    }
    /// Das Ergebnis darf die Grenze nicht unterschreiten, sonst nicht
    /// überschreiten.
    pub(crate) fn mindestens(self) -> bool {
        matches!(self, Self::Grenzabstand | Self::Wegerecht | Self::Schutzstreifen)
    }
    pub(crate) fn mass(self, v: f64) -> String {
        match self.einheit() {
            "" => de(v, 4),
            e => format!("{} {e}", de(v, 2)),
        }
    }
}

/// Worauf sich eine Höhe bezieht, immer am Bestandsgelände.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Gelaendebezug {
    /// Tiefster Punkt an der Wand oder am Haus.
    TiefsterPunkt,
    /// Mittel der Geländehöhen an den Enden der Wand oder den Hausecken.
    Eckenmittel,
    /// Festgelegte absolute Höhe.
    Fest(f64),
}
impl Gelaendebezug {
    pub(crate) fn titel(self) -> String {
        match self {
            Self::TiefsterPunkt => "über dem tiefsten Gelände".into(),
            Self::Eckenmittel => "über dem Mittel der Ecken".into(),
            Self::Fest(h) => format!("über {} m", de(h, 2)),
        }
    }
}

/// Dokument, aus dem Verlauf oder Vorgabe stammen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Herkunft {
    pub dokument: String,
    pub stand: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Auflage {
    pub name: String,
    pub art: Art,
    /// Verlauf in Gitterkoordinaten.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub verlauf: Vec<XY>,
    #[serde(default)]
    pub geschlossen: bool,
    /// Quelle des Verlaufs.
    #[serde(default)]
    pub herkunft: Option<Herkunft>,
    /// EUR-08: Grundlage des Projekts, zu der das Dokument gehört.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grundlage: Option<Bindung>,
    #[serde(default)]
    pub wert: Option<Grenzwert>,
    /// Mindesttiefe einer Abstandsfläche.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mindest: Option<Grenzwert>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bezug: Option<Gelaendebezug>,
    /// LAND-14: Wie Dach, Ecken, Überstand und Untergeschosse zählen.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ansaetze: BTreeMap<Posten, Ansatz>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub giebelform: Option<Giebelform>,
    /// Warum die Auflage ungeklärt ist. Leer, wenn sie geklärt ist.
    #[serde(default)]
    pub unsicher: String,
}
impl Auflage {
    pub(crate) fn neu(name: &str, art: Art) -> Self {
        Self { name: name.into(), art, verlauf: vec![], geschlossen: false, herkunft: None, grundlage: None, wert: None, mindest: None, bezug: None, ansaetze: BTreeMap::new(), giebelform: None, unsicher: String::new() }
    }
    pub(crate) fn werte(&self) -> impl Iterator<Item = &Grenzwert> {
        self.wert.iter().chain(&self.mindest)
    }
    /// Alle Zahlen der Auflage mit Bedeutung und Quelle.
    pub(crate) fn angaben(&self) -> impl Iterator<Item = (&'static str, &Grenzwert)> {
        let art = self.art;
        let wert = self.wert.iter().map(move |w| (art.wert(), w));
        let mindest = self.mindest.iter().map(|w| ("Mindesttiefe in m", w));
        wert.chain(mindest).chain(self.ansaetze.iter().map(move |(p, x)| (p.titel(art), x.quelle())))
    }
    /// Form der Eingabe. Fehlende Angaben sind erlaubt und bleiben offen.
    fn pruefen(&self, bezug: Bezug) -> R<()> {
        text(&self.name, 80, "Name der Auflage")?;
        let wo = |t: String| format!("{}: {t}", self.name);
        if self.unsicher.chars().count() > 240 || self.unsicher.chars().any(char::is_control) {
            return Err(wo("Der offene Punkt darf höchstens 240 Zeichen haben.".into()));
        }
        if let Some(h) = &self.herkunft {
            text(&h.dokument, 160, "Dokument").map_err(wo)?;
            stand_pruefen(&h.stand, "Stand des Dokuments").map_err(wo)?;
        }
        if let Some(b) = &self.grundlage {
            b.pruefe().map_err(wo)?;
        }
        for w in self.werte() {
            w.pruefe().map_err(wo)?;
        }
        if self.wert.is_some() && self.art.wert().is_empty() {
            return Err(wo("Eine Baugrenze braucht nur ihren Verlauf, keinen Wert.".into()));
        }
        if self.mindest.is_some() && self.art != Art::Abstandsflaeche {
            return Err(wo("Eine Mindesttiefe gibt es nur bei Abstandsflächen.".into()));
        }
        for (p, x) in &self.ansaetze {
            x.pruefen(*p, self.art).map_err(wo)?;
        }
        if self.giebelform.is_some() && self.art != Art::Abstandsflaeche {
            return Err(wo("Eine Form der Giebelfläche gibt es nur bei Abstandsflächen.".into()));
        }
        if self.bezug.is_some() && !self.art.mit_bezug() {
            return Err(wo("Diese Auflage hat keinen Höhenbezug.".into()));
        }
        if let Some(Gelaendebezug::Fest(h)) = self.bezug {
            if !(-500.0..=9000.).contains(&h) {
                return Err(wo("Höhenbezug als absolute Höhe in Metern angeben.".into()));
            }
        }
        if self.verlauf.is_empty() {
            return Ok(());
        }
        if self.verlauf.len() > 500 || !self.verlauf.iter().all(|&p| endlich(p) && bezug.plausibel(p)) {
            return Err(wo(format!("Verlauf mit höchstens 500 Punkten in {} angeben.", bezug.text())));
        }
        let passt = match self.art.verlauf() {
            Verlauf::Keiner => return Err(wo("Diese Auflage gilt für das ganze Grundstück und hat keinen eigenen Verlauf.".into())),
            Verlauf::Linie => !self.geschlossen,
            Verlauf::Flaeche => self.geschlossen,
            Verlauf::LinieOderFlaeche => true,
        };
        if !passt {
            return Err(wo(format!("Eine {} ist eine {}.", self.art.titel(), if self.geschlossen { "Linie" } else { "geschlossene Fläche" })));
        }
        if self.geschlossen {
            ring_pruefen(&self.verlauf, &self.name)
        } else if self.verlauf.len() < 2 || self.verlauf.windows(2).any(|w| flurstuecke::weg(w[0], w[1]) < 0.01) {
            Err(wo("Der Verlauf braucht mindestens zwei verschiedene Punkte.".into()))
        } else {
            Ok(())
        }
    }
}

/// Abweichung für eine Hauslage auf genannten Flurstücken und die Entscheidung
/// darüber.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Ausnahme {
    pub auflage: String,
    pub hauslage: String,
    /// LAND-14: Die Ausnahme gilt für die Untergeschosse.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unten: bool,
    /// Zugelassenes Ergebnis in der Einheit der Auflage.
    #[serde(default)]
    pub wert: Option<f64>,
    pub angaben: regelwerk::Ausnahme,
    /// EUR-08: Kennungen der Flurstücke, für die entschieden wurde.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub flurstuecke: Vec<String>,
    /// EUR-08: Fehlt sie, ist die Ausnahme nur vorgemerkt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entscheidung: Option<Entscheidung>,
}
impl Ausnahme {
    /// Was für den Beleg fehlt. Leer heißt belegt.
    pub(crate) fn fehlt(&self) -> Vec<&'static str> {
        let mut out = Vec::new();
        let abgelehnt = self.entscheidung.as_ref().is_some_and(|e| e.ergebnis == Ergebnis::Abgelehnt);
        if self.wert.is_none() && !abgelehnt {
            out.push("zugelassener Wert");
        }
        if self.angaben.begruendung.trim().is_empty() {
            out.push("Begründung");
        }
        if self.angaben.beleg.trim().is_empty() {
            out.push("Beleg");
        }
        if self.flurstuecke.is_empty() {
            out.push("Flurstück");
        }
        if self.entscheidung.is_none() {
            out.push("Entscheidung");
        }
        out
    }
    pub(crate) fn belegt(&self) -> bool {
        self.fehlt().is_empty()
    }
    /// Auflage, Hauslage und Flurstücke in Worten.
    pub(crate) fn wofuer(&self) -> String {
        let wo = if self.flurstuecke.is_empty() { String::new() } else { format!(" auf {}", self.flurstuecke.join(", ")) };
        format!("{} für {}{}{wo}", self.auflage, self.hauslage, if self.unten { ", Untergeschosse" } else { "" })
    }
    pub(crate) fn gleiche(&self, auflage: &str, hauslage: &str, unten: bool) -> bool {
        self.auflage == auflage && self.hauslage == hauslage && self.unten == unten
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Auflagen {
    /// Kennungen des Baugrundstücks. Leer steht für die gewählten Flurstücke.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub baugrundstueck: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub liste: Vec<Auflage>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ausnahmen: Vec<Ausnahme>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub freigaben: Vec<freigabe::Freigabe>,
    /// EUR-08: Grundlage der Grundstücksgrenzen.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grenzen: Option<Grenzbezug>,
}

/// Fachoperationen für Hand und Agent. Die Freigabe gehört nicht dazu, sie
/// ist einer Person vorbehalten.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Vorgang {
    Baugrundstueck(Vec<String>),
    /// Legt eine Auflage an oder ersetzt die gleichnamige.
    Auflage(Auflage),
    Entfernen { name: String },
    Ausnahme(Ausnahme),
    AusnahmeEntfernen { auflage: String, hauslage: String, unten: bool, flurstuecke: Vec<String> },
    /// EUR-08: Grundlage der Grenzen, gebunden an das eingelesene Kataster.
    Grenzen(Option<Bindung>),
}

fn text(t: &str, max: usize, was: &str) -> R<()> {
    if t.trim().is_empty() || t.chars().count() > max || t.chars().any(char::is_control) {
        return Err(format!("{was} mit höchstens {max} Zeichen angeben."));
    }
    Ok(())
}

impl Auflagen {
    pub(crate) fn ist_leer(&self) -> bool {
        self == &Self::default()
    }
    pub(crate) fn finden(&self, name: &str) -> Option<&Auflage> {
        self.liste.iter().find(|a| a.name == name)
    }
    pub(super) fn validate(&self, bezug: Bezug) -> R<()> {
        if self.liste.len() > MAX_AUFLAGEN || self.ausnahmen.len() > 200 || self.freigaben.len() > 200 || self.baugrundstueck.len() > MAX_AUSWAHL {
            return Err(format!("Höchstens {MAX_AUFLAGEN} Auflagen und 200 Ausnahmen je Grundstück."));
        }
        let mut namen = BTreeSet::new();
        for a in &self.liste {
            a.pruefen(bezug)?;
            if !namen.insert(a.name.as_str()) {
                return Err(format!("Auflage {} ist doppelt vorhanden.", a.name));
            }
        }
        for a in &self.ausnahmen {
            if self.finden(&a.auflage).is_none() {
                return Err(format!("Ausnahme ohne Auflage: {}.", a.auflage));
            }
            text(&a.hauslage, 80, "Hauslage der Ausnahme")?;
            if a.wert.is_some_and(|w| !(0.0..=1e6).contains(&w)) {
                return Err(format!("Ausnahme zu {}: Der Wert muss mindestens 0 sein.", a.auflage));
            }
            for t in [&a.angaben.gegenstand, &a.angaben.begruendung, &a.angaben.beleg] {
                if t.chars().count() > 220 || t.chars().any(char::is_control) {
                    return Err(format!("Ausnahme zu {}: höchstens 220 Zeichen je Angabe.", a.auflage));
                }
            }
            if a.flurstuecke.len() > MAX_AUSWAHL {
                return Err(format!("Ausnahme zu {}: höchstens {MAX_AUSWAHL} Flurstücke.", a.auflage));
            }
            a.flurstuecke.iter().try_for_each(|f| text(f, 80, "Flurstück der Ausnahme"))?;
            if let Some(e) = &a.entscheidung {
                e.pruefen().map_err(|t| format!("Ausnahme zu {}: {t}", a.auflage))?;
            }
        }
        if let Some(x) = &self.grenzen {
            x.grundlage.pruefe()?;
            if x.kataster.len() != 64 {
                return Err("Die Grundlage der Grenzen braucht die Prüfsumme des Katasters.".into());
            }
        }
        self.freigaben.iter().try_for_each(|f| f.pruefen())
    }
}

impl Grundstueck {
    /// Kennungen des Baugrundstücks, ohne eigene Angabe die Auswahl.
    pub(crate) fn baugrundstueck(&self) -> &[String] {
        if self.auflagen.baugrundstueck.is_empty() {
            &self.auswahl
        } else {
            &self.auflagen.baugrundstueck
        }
    }
}

pub(super) fn anwenden(g: &mut Grundstueck, v: Vorgang) -> R<String> {
    let stand = g.parzellen()?;
    let eigene = g.baugrundstueck().to_vec();
    let kataster = g.kataster.as_ref().map(|k| (k.quelle.datei.clone(), k.quelle.pruefsumme.clone()));
    let a = &mut g.auflagen;
    Ok(match v {
        Vorgang::Baugrundstueck(namen) => {
            if let Some(n) = namen.iter().find(|n| flurstuecke::finden(&stand, n).is_none()) {
                return Err(format!("Flurstück {n} ist im aktuellen Stand nicht vorhanden."));
            }
            a.baugrundstueck = namen;
            if a.baugrundstueck.is_empty() { "Das Baugrundstück folgt der Auswahl.".into() } else { format!("Baugrundstück: {}.", a.baugrundstueck.join(", ")) }
        }
        Vorgang::Auflage(neu) => {
            let t = neu.name.clone();
            match a.liste.iter_mut().find(|x| x.name == t) {
                Some(alt) => {
                    *alt = neu;
                    format!("Auflage {t} geändert.")
                }
                None => {
                    a.liste.push(neu);
                    format!("Auflage {t} eingetragen.")
                }
            }
        }
        Vorgang::Entfernen { name } => {
            if a.finden(&name).is_none() {
                return Err(format!("Auflage {name} ist nicht vorhanden."));
            }
            a.liste.retain(|x| x.name != name);
            let n = a.ausnahmen.len();
            a.ausnahmen.retain(|x| x.auflage != name);
            format!("Auflage {name} entfernt{}.", if a.ausnahmen.len() < n { ", auch ihre Ausnahmen" } else { "" })
        }
        Vorgang::Ausnahme(mut neu) => {
            if a.finden(&neu.auflage).is_none() {
                return Err(format!("Auflage {} ist nicht vorhanden.", neu.auflage));
            }
            // EUR-08: Ohne eigene Angabe gilt sie für das Baugrundstück von
            // heute, nie für ein später gewähltes.
            if neu.flurstuecke.is_empty() {
                neu.flurstuecke = eigene;
            }
            neu.flurstuecke.sort();
            neu.flurstuecke.dedup();
            if let Some(n) = neu.flurstuecke.iter().find(|n| flurstuecke::finden(&stand, n).is_none()) {
                return Err(format!("Flurstück {n} ist im aktuellen Stand nicht vorhanden."));
            }
            let fehlt = neu.fehlt();
            let t = format!(
                "Ausnahme von {} eingetragen{}.",
                neu.wofuer(),
                if fehlt.is_empty() { String::new() } else { format!(", noch ohne {}. Sie wirkt nicht und sperrt die Freigabe", fehlt.join(" und ")) }
            );
            // Ein Eintrag aus älteren Projekten ohne Flurstück wird ersetzt.
            a.ausnahmen.retain(|x| !(x.gleiche(&neu.auflage, &neu.hauslage, neu.unten) && (x.flurstuecke == neu.flurstuecke || x.flurstuecke.is_empty())));
            a.ausnahmen.push(neu);
            t
        }
        Vorgang::Grenzen(None) => {
            a.grenzen.take().ok_or("Für die Grenzen ist keine Grundlage eingetragen.")?;
            "Grundlage der Grundstücksgrenzen entfernt.".into()
        }
        Vorgang::Grenzen(Some(grundlage)) => {
            let (datei, summe) = kataster.ok_or("Zuerst ein Kataster einlesen.")?;
            let t = format!("Grundstücksgrenzen aus {datei} mit {}, Ausgabe {} belegt.", grundlage.profil, grundlage.fassung);
            a.grenzen = Some(Grenzbezug { grundlage, kataster: summe });
            t
        }
        Vorgang::AusnahmeEntfernen { auflage, hauslage, unten, flurstuecke } => {
            let n = a.ausnahmen.len();
            a.ausnahmen.retain(|x| !(x.gleiche(&auflage, &hauslage, unten) && x.flurstuecke == flurstuecke));
            if n == a.ausnahmen.len() {
                return Err(format!("Für {hauslage} gibt es keine Ausnahme von {auflage}."));
            }
            format!("Ausnahme von {auflage} für {hauslage} entfernt.")
        }
    })
}
