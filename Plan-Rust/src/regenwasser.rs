//! REG-01 · Dachentwässerung im Entwurf.
//!
//! Dachflächen, Neigungen und Abläufe kommen aus dem Dachmodell (BIM-13).
//! Hier stehen nur die ergänzenden Angaben: belegte Regenspende und
//! Abflussbeiwerte, Rinnen mit ihren Traufen und Fallrohre mit Ziel. Daraus
//! entstehen der Weg jeder Teilfläche bis zum Fallrohr und die Summen im
//! gemeinsamen Rechenstand (RECH-01).
//!
//! Nicht enthalten sind Rohr- und Rinnenbemessung, Notentwässerung und ein
//! Nachweis nach Norm. Werte ohne Quelle nimmt das Modul nicht an. Geändert
//! werden die Angaben nur über [`Vorgang`].
// Der Bericht ist noch nicht angebunden.
#![cfg_attr(not(test), allow(dead_code))]
use crate::kern::Pt;
use crate::trinkwasser::block::Block;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) mod begruenung; // BIM-23
mod fachauftrag; // KI-10
mod fenster;
mod flaechen;
mod netz;
mod oberflaeche; // LAND-11
mod rechenstand;
pub(crate) mod speicher; // REG-02
#[cfg(test)]
mod tests;
pub(crate) mod verbund; // REG-04
mod versickerung; // REG-03
mod vorgang;

pub(crate) use fachauftrag::FACHAUFTRAG;
pub(crate) use fenster::Editor;
#[allow(unused_imports)]
pub(crate) use netz::{Befund, Netz, Stufe};
#[allow(unused_imports)]
pub(crate) use rechenstand::{auswerten, Auswertung};
pub(crate) use speicher::dateien_mit as dateien; // REG-02, REG-04
pub(crate) use speicher::FACHAUFTRAG as ANLAGENAUFTRAG; // KI-10
pub(crate) use verbund::FACHAUFTRAG as VERBUNDAUFTRAG; // REG-04
pub(crate) use vorgang::{Vorgang, Wechsel};

type R<T> = Result<T, String>;

/// Herkunft einer Eingabe. Beide Angaben sind Pflicht.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Beleg {
    /// Regelwerk, Datensatz, Produktblatt oder Festlegung.
    pub quelle: String,
    /// Ausgabe, Datum oder Version der Quelle.
    pub stand: String,
}
impl Beleg {
    fn pruefe(&self) -> R<()> {
        text(&self.quelle, 120, "Quelle")?;
        text(&self.stand, 60, "Stand der Quelle")
    }
}

/// Regenspende mit Dauerstufe.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Regen {
    /// l/(s·ha)
    pub spende: f64,
    /// Regendauer in Minuten.
    pub dauer: f64,
    pub beleg: Beleg,
}
impl Regen {
    fn pruefe(&self) -> R<()> {
        if !(self.spende > 0. && self.spende <= 5000.) {
            return Err("Die Regenspende muss über 0 und höchstens 5000 l/(s·ha) sein.".into());
        }
        if !(self.dauer > 0. && self.dauer <= 1440.) {
            return Err("Die Regendauer muss über 0 und höchstens 1440 min sein.".into());
        }
        self.beleg
            .pruefe()
            .map_err(|e| format!("Regenspende · {e}"))
    }
}

/// Abflussbeiwert der Dachdeckung eines Dachs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Beiwert {
    pub wert: f64,
    /// Dachtyp, für den der Wert eingetragen wurde.
    pub typ: String,
    pub beleg: Beleg,
}
impl Beiwert {
    fn pruefe(&self) -> R<()> {
        if !(self.wert > 0. && self.wert <= 1.) {
            return Err("Der Abflussbeiwert muss über 0 und höchstens 1 sein.".into());
        }
        text(&self.typ, 60, "Dachtyp")?;
        self.beleg
            .pruefe()
            .map_err(|e| format!("Abflussbeiwert · {e}"))
    }
}

/// Traufe einer Dachteilfläche, gezählt ab 0 wie im Dachmodell.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Traufe {
    pub teil: usize,
    pub kante: usize,
}

/// Rinne vor einer oder mehreren Traufen desselben Dachs. Sie läuft zu ihren
/// Abläufen, jede Stelle zum nächstgelegenen.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Rinne {
    pub id: String,
    pub name: String,
    pub dach: String,
    pub traufen: Vec<Traufe>,
    /// Kennungen der Abläufe aus dem Dachmodell.
    pub ablaeufe: Vec<String>,
    /// BIM-13: Maße an der Traufe. Die Rechnung liest sie nicht.
    #[serde(default, skip_serializing_if = "Rinnenmass::is_empty")]
    pub masse: Rinnenmass,
}

/// BIM-13: Querschnitt einer vorgehängten Rinne.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Bauform {
    Halbrund,
    Kasten,
}
impl Bauform {
    pub const ALLE: [Self; 2] = [Self::Halbrund, Self::Kasten];
    pub fn titel(self) -> &'static str {
        match self {
            Self::Halbrund => "Halbrundrinne",
            Self::Kasten => "Kastenrinne",
        }
    }
}

/// BIM-13: Maße der vorgehängten Rinne. Was fehlt, bleibt offen. Aus dem
/// Zuschnitt folgt keine Breite, dafür fehlt eine belegte Zuordnung.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Rinnenmass {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bauform: Option<Bauform>,
    /// Zuschnitt oder Nennmaß in mm.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub zuschnitt: Option<f64>,
    /// Obere Breite außen in mm.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub breite: Option<f64>,
    /// Tiefe der Kastenrinne in mm. Halbrund ist die Tiefe die halbe Breite.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tiefe: Option<f64>,
    /// Längsgefälle in mm/m. Die Richtung folgt aus den Abläufen.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gefaelle: Option<f64>,
    /// Oberkante am Hochpunkt unter OK Dachhaut der Traufe in mm.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub absenkung: Option<f64>,
}
impl Rinnenmass {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
    /// Bauform, Breite und Tiefe in Metern, sobald der Querschnitt feststeht.
    pub fn querschnitt(&self) -> Option<(Bauform, f64, f64)> {
        let (form, b) = (self.bauform?, self.breite? / 1000.);
        let t = match form {
            Bauform::Halbrund => b * 0.5,
            Bauform::Kasten => self.tiefe? / 1000.,
        };
        Some((form, b, t))
    }
    fn pruefe(&self, name: &str) -> R<()> {
        grenzen(self.zuschnitt, 100., 2000., name, "Zuschnitt", "mm")?;
        grenzen(self.breite, 40., 800., name, "Breite", "mm")?;
        grenzen(self.tiefe, 20., 800., name, "Tiefe", "mm")?;
        grenzen(self.gefaelle, 0., 100., name, "Gefälle", "mm/m")?;
        grenzen(self.absenkung, 0., 500., name, "Absenkung", "mm")
    }
}

/// BIM-13: Maße und Lage eines Fallrohrs. Was fehlt, bleibt offen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Rohrmass {
    /// Außendurchmesser in mm.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub durchmesser: Option<f64>,
    /// Achse im Grundriss. Ohne Angabe steht das Rohr unter dem Ablauf.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ort: Option<Pt>,
    /// Unteres Ende über Projekt-Null in m.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unten: Option<f64>,
}
impl Rohrmass {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
    fn pruefe(&self, name: &str) -> R<()> {
        grenzen(self.durchmesser, 30., 400., name, "Durchmesser", "mm")?;
        grenzen(self.unten, -100., 1000., name, "Unteres Ende", "m")?;
        for v in self.ort.iter().flat_map(|p| [p.x, p.y]) {
            grenzen(Some(v), -1e5, 1e5, name, "Lage", "m")?;
        }
        Ok(())
    }
}
fn grenzen(v: Option<f64>, von: f64, bis: f64, name: &str, was: &str, einheit: &str) -> R<()> {
    match v {
        Some(v) if !(von..=bis).contains(&v) => {
            Err(format!("{name} · {was} zwischen {von} und {bis} {einheit} eingeben."))
        }
        _ => Ok(()),
    }
}

/// Wohin ein Fallrohr entwässert.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "art", deny_unknown_fields)]
pub(crate) enum Ziel {
    /// Kanal, Versickerung, Zisterne oder eine andere benannte Stelle.
    Einleitung { name: String },
    /// Auslauf auf ein tieferes Dach an einem Punkt im Grundriss.
    Dach { dach: String, ort: Pt },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Fallrohr {
    pub id: String,
    pub name: String,
    pub ablaeufe: Vec<String>,
    /// Ohne Angabe bleibt die Einleitstelle erkennbar offen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ziel: Option<Ziel>,
    /// BIM-13: Maße und Lage am Gebäude. Die Rechnung liest sie nicht.
    #[serde(default, skip_serializing_if = "Rohrmass::is_empty")]
    pub masse: Rohrmass,
}

/// Gespeicherte Angaben zur Dachentwässerung.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Entwaesserung {
    /// Zählt jede übernommene Änderung der Angaben.
    pub revision: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub regen: Option<Regen>,
    /// Abflussbeiwert je Dachkennung.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub beiwerte: BTreeMap<String, Beiwert>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub rinnen: Vec<Rinne>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub fallrohre: Vec<Fallrohr>,
    /// REG-02: Speicher, Drosselabfluss, Regenreihe und Fallrohre dazu.
    #[serde(skip_serializing_if = "Block::is_empty")]
    pub rueckhaltung: Block,
    /// REG-03: Boden, Grundwasser, Mulde oder Rigole, Regenreihe und Fallrohre.
    #[serde(skip_serializing_if = "Block::is_empty")]
    pub versickerung: Block,
    /// REG-04: Ziele der Leitungen und Beiwerte von Vorbauten und Balkonen.
    #[serde(skip_serializing_if = "verbund::Verbund::is_empty")]
    pub verbund: verbund::Verbund,
}
impl Entwaesserung {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
    /// Prüft die Angaben für sich. Bezüge auf fehlende Dächer oder Abläufe
    /// blockieren das Projekt nicht, sie erscheinen als Befund der Auswertung.
    pub fn pruefe(&self) -> R<()> {
        if self.beiwerte.len() > 64 || self.rinnen.len() > 512 || self.fallrohre.len() > 512 {
            return Err("Zu viele Angaben zur Dachentwässerung.".into());
        }
        if let Some(r) = &self.regen {
            r.pruefe()?;
        }
        for (dach, b) in &self.beiwerte {
            kennung(dach, "Abflussbeiwert")?;
            b.pruefe()?;
        }
        self.rueckhaltung
            .pruefe(&speicher::RUECKHALTUNG, "Rückhaltung")?;
        versickerung::pruefe(&self.versickerung)?;
        self.verbund.pruefe()?;
        let mut ids = BTreeSet::new();
        let mut traufen = BTreeSet::new();
        for r in &self.rinnen {
            kennung(&r.id, "Rinne")?;
            text(&r.name, 60, "Name der Rinne")?;
            kennung(&r.dach, &r.name)?;
            if !ids.insert(&r.id) {
                return Err(format!("{} · Die Kennung ist doppelt.", r.name));
            }
            if r.traufen.is_empty() || r.traufen.len() > 64 {
                return Err(format!("{} · 1 bis 64 Traufen wählen.", r.name));
            }
            for t in &r.traufen {
                if !traufen.insert((&r.dach, *t)) {
                    return Err(format!(
                        "{} · {} gehört schon zu einer Rinne.",
                        r.name,
                        traufname(*t)
                    ));
                }
            }
            liste(&r.ablaeufe, &r.name)?;
            r.masse.pruefe(&r.name)?;
        }
        let mut vergeben = BTreeSet::new();
        for f in &self.fallrohre {
            kennung(&f.id, "Fallrohr")?;
            text(&f.name, 60, "Name des Fallrohrs")?;
            if !ids.insert(&f.id) {
                return Err(format!("{} · Die Kennung ist doppelt.", f.name));
            }
            liste(&f.ablaeufe, &f.name)?;
            f.masse.pruefe(&f.name)?;
            for a in &f.ablaeufe {
                if !vergeben.insert(a) {
                    return Err(format!(
                        "{} · Ein Ablauf gehört schon zu einem anderen Fallrohr.",
                        f.name
                    ));
                }
            }
            match &f.ziel {
                Some(Ziel::Einleitung { name }) => text(name, 60, "Einleitstelle")?,
                Some(Ziel::Dach { dach, ort }) => {
                    kennung(dach, &f.name)?;
                    if ![ort.x, ort.y]
                        .iter()
                        .all(|v| v.is_finite() && v.abs() < 1e5)
                    {
                        return Err(format!("{} · Der Auslaufpunkt ist ungültig.", f.name));
                    }
                }
                None => {}
            }
        }
        Ok(())
    }
}

fn text(t: &str, max: usize, was: &str) -> R<()> {
    if t.trim().is_empty() {
        return Err(format!("{was} fehlt."));
    }
    if t.chars().count() > max || t.chars().any(char::is_control) {
        return Err(format!("{was} ist zu lang oder enthält Steuerzeichen."));
    }
    Ok(())
}
fn kennung(id: &str, was: &str) -> R<()> {
    let gut =
        (1..=72).contains(&id.len()) && id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-');
    if gut {
        Ok(())
    } else {
        Err(format!("{was} · Die Kennung ist ungültig."))
    }
}
fn liste(ids: &[String], was: &str) -> R<()> {
    if ids.len() > 64 || ids.iter().collect::<BTreeSet<_>>().len() != ids.len() {
        return Err(format!("{was} · Abläufe sind doppelt oder zu zahlreich."));
    }
    ids.iter().try_for_each(|a| kennung(a, was))
}
fn traufname(t: Traufe) -> String {
    format!("Teil {} · Traufe {}", t.teil + 1, t.kante + 1)
}
/// Zahl in deutscher Schreibweise.
fn zahl(v: f64, stellen: usize) -> String {
    format!("{v:.stellen$}").replace('.', ",")
}
