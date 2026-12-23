//! CAD-12 · Freiformteile an Blender abgeben und als Variante zurücknehmen.
//!
//! Austauschformat ist OBJ, wie es GEO-02 mit Blender erprobt hat. Blender
//! verwirft Kommentare, deshalb stehen die Kennungen in den Objektnamen und
//! zusätzlich in den Materialnamen. Ein Bezugskörper bekannter Größe weist
//! Einheit und Achsen nach. Was abgegeben wurde, hält das Projekt fest.
//! Eine Rückgabe legt nur Varianten an. Originale ändert dieses Modul nie.
use crate::{baukoerper::Face, detail::Book, kern::Pt};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

mod abgabe;
mod bild;
mod fachauftrag; // KI-10
mod fenster;
mod lage;
mod netz;
mod obj;
mod rueckgabe;
#[cfg(test)]
mod tests;
mod vergleich;
mod vorgang;
pub(crate) use fachauftrag::FACHAUFTRAG;
pub(crate) use fenster::Editor;
use netz::Netz;

type R<T> = Result<T, String>;
type V = [f64; 3];

const MAX_TEIL: usize = 60_000;
const MAX_ABGABE: usize = 120_000;
const MAX_PROJEKT: usize = 480_000;
const MAX_ABGABEN: usize = 24;
const MAX_VARIANTEN: usize = 256;
const MAX_BYTES: usize = 32 * 1024 * 1024;
/// Farbe der Varianten im 3D-Modell, abgesetzt von den Bauteilfarben.
const FARBE: [u8; 3] = [146, 110, 172];

/// Woher ein Teil stammt. Die Kennungen sind die dauerhaften des Projekts.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Quelle {
    /// Profilkörper aus CAD-08.
    Koerper(String),
    /// Nettoform eines Zielkörpers nach der Verschneidung aus CAD-09.
    Verschneidung(String),
    /// Freiformreferenz des Standorts aus GEO-02.
    Freiform,
}
impl Quelle {
    fn titel(&self) -> &'static str {
        match self {
            Self::Koerper(_) => "Profilkörper",
            Self::Verschneidung(_) => "Verschneidung",
            Self::Freiform => "Freiformreferenz",
        }
    }
    fn gueltig(&self) -> bool {
        match self {
            Self::Koerper(k) | Self::Verschneidung(k) => kennung_gueltig(k),
            Self::Freiform => true,
        }
    }
}

/// Ein abgegebenes Teil genau so, wie es abgegeben wurde, in Projektmetern.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Teil {
    pub nr: u32,
    pub quelle: Quelle,
    pub name: String,
    /// Dauerhafte Geschosskennung. Die Variante folgt dessen Höhe.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ebene: Option<String>,
    /// Geschosshöhe zum Zeitpunkt der Abgabe.
    pub hoehe: f64,
    pub netz: Netz,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Abgabe {
    /// Acht Hexziffern, Teil jedes Objektnamens in Blender.
    pub id: String,
    pub datum: String,
    /// Änderungsstand der Sitzung bei der Abgabe.
    pub stand: u64,
    /// Projektpunkt, der in Blender im Ursprung liegt.
    pub ursprung: V,
    pub teile: Vec<Teil>,
}
impl Abgabe {
    fn teil(&self, nr: u32) -> Option<&Teil> {
        self.teile.iter().find(|t| t.nr == nr)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Variante {
    pub id: String,
    pub name: String,
    pub abgabe: String,
    pub teil: u32,
    pub quelle: Quelle,
    pub datum: String,
    /// Nur der Dateiname, nie der Pfad.
    pub datei: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ebene: Option<String>,
    pub hoehe: f64,
    pub netz: Netz,
    pub sichtbar: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Austausch {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub abgaben: Vec<Abgabe>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub varianten: Vec<Variante>,
}

fn kennung_gueltig(k: &str) -> bool {
    (3..=72).contains(&k.len()) && k.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
}
fn name_gueltig(t: &str, max: usize) -> bool {
    !t.trim().is_empty() && t.chars().count() <= max && !t.chars().any(char::is_control)
}
fn zahl(v: f64, stellen: usize) -> String {
    let t = format!("{v:.stellen$}");
    let null = t.bytes().all(|c| matches!(c, b'-' | b'0' | b'.'));
    let t = if null {
        t.trim_start_matches('-')
    } else {
        t.as_str()
    };
    t.replace('.', ",")
}
fn ebene(b: &Book, kennung: Option<&String>) -> Option<usize> {
    let k = kennung?;
    (0..b.house.as_ref().map_or(1, |h| h.levels.len())).find(|i| b.identity.part("storey", i) == *k)
}
fn geschosshoehe(b: &Book, ix: usize) -> f64 {
    b.house.as_ref().map_or(0., |h| h.z(ix))
}

impl Austausch {
    pub(crate) fn is_empty(&self) -> bool {
        self.abgaben.is_empty() && self.varianten.is_empty()
    }
    fn abgabe(&self, id: &str) -> Option<&Abgabe> {
        self.abgaben.iter().find(|a| a.id == id)
    }
    fn dreiecke(&self) -> usize {
        self.abgaben
            .iter()
            .flat_map(|a| &a.teile)
            .map(|t| t.netz.flaechen.len())
            .chain(self.varianten.iter().map(|v| v.netz.flaechen.len()))
            .sum()
    }
    pub(crate) fn pruefe(&self) -> R<()> {
        if self.abgaben.len() > MAX_ABGABEN || self.varianten.len() > MAX_VARIANTEN {
            return Err(format!(
                "Höchstens {MAX_ABGABEN} Blender-Abgaben und {MAX_VARIANTEN} Varianten je Projekt. Nicht mehr benötigte entfernen."
            ));
        }
        if self.dreiecke() > MAX_PROJEKT {
            return Err("Blender-Abgaben und Varianten enthalten zu viele Dreiecke. Nicht mehr benötigte entfernen.".into());
        }
        let mut ids = BTreeSet::new();
        for a in &self.abgaben {
            let fehler = |was: &str| format!("Blender-Abgabe {} · {was}", a.id);
            if a.id.len() != 8 || !a.id.bytes().all(obj::hexziffer) || !ids.insert(a.id.as_str()) {
                return Err(fehler("Kennung ungültig oder doppelt."));
            }
            crate::bestand::datum(&a.datum).map_err(|e| fehler(&e))?;
            if !a.ursprung.iter().all(|v| v.abs() <= 1e6) || a.teile.is_empty() {
                return Err(fehler("Ursprung oder Teile fehlen."));
            }
            let mut nummern = BTreeSet::new();
            let mut quellen = BTreeSet::new();
            for t in &a.teile {
                if !(1..=999).contains(&t.nr)
                    || !nummern.insert(t.nr)
                    || !t.quelle.gueltig()
                    || !quellen.insert(&t.quelle)
                    || !name_gueltig(&t.name, 256)
                    || !t.hoehe.is_finite()
                {
                    return Err(fehler("Nummer, Name oder Herkunft eines Teils prüfen."));
                }
                t.netz.pruefe().map_err(|e| fehler(&e))?;
            }
        }
        let mut ids = BTreeSet::new();
        for v in &self.varianten {
            let fehler = |was: &str| format!("Variante „{}“ · {was}", v.name);
            if !kennung_gueltig(&v.id) || !ids.insert(v.id.as_str()) {
                return Err(fehler("Kennung ungültig oder doppelt."));
            }
            if !name_gueltig(&v.name, 300) || !name_gueltig(&v.datei, 256) || !v.hoehe.is_finite() {
                return Err(fehler("Name, Datei oder Höhe prüfen."));
            }
            crate::bestand::datum(&v.datum).map_err(|e| fehler(&e))?;
            if self
                .abgabe(&v.abgabe)
                .and_then(|a| a.teil(v.teil))
                .is_none_or(|t| t.quelle != v.quelle)
            {
                return Err(fehler("Die zugehörige Abgabe fehlt."));
            }
            v.netz.pruefe().map_err(|e| fehler(&e))?;
        }
        Ok(())
    }
    /// Für den Aufbau der 3D-Ansicht genügen die eingeblendeten Varianten.
    pub(crate) fn sichtbare(&self) -> Self {
        Self {
            abgaben: Vec::new(),
            varianten: self
                .varianten
                .iter()
                .filter(|v| v.sichtbar)
                .cloned()
                .collect(),
        }
    }
    pub(crate) fn gleiche_ansicht(&self, b: &Self) -> bool {
        self.varianten
            .iter()
            .filter(|v| v.sichtbar)
            .eq(b.varianten.iter().filter(|v| v.sichtbar))
    }
    /// Eingeblendete Varianten als Zusatz zum Modell. Mengen, IFC und
    /// Schnitte rechnen weiter mit dem Original.
    pub(crate) fn flaechen(&self, b: &Book, luecke: f64, nur: Option<usize>) -> Vec<Face> {
        let mut out = Vec::new();
        for v in self.varianten.iter().filter(|v| v.sichtbar) {
            let ix = ebene(b, v.ebene.as_ref());
            if nur.is_some() && ix != nur {
                continue;
            }
            let dz = ix.map_or(0., |i| geschosshoehe(b, i) - v.hoehe + luecke * i as f64);
            out.extend(v.netz.flaechen.iter().map(|&f| Face {
                points: v.netz.dreieck(f).map(|[x, y, z]| (Pt::new(x, y), z + dz)),
                color: FARBE,
            }));
        }
        out
    }
}
