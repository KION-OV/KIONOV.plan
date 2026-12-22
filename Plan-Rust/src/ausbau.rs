//! BIM-17 · Innenausbau. Fußbodenaufbauten sowie Wand- und Deckenbekleidungen
//! als eigene Bauteile mit Schichten, je Raum oder freiem Bereich.
//!
//! Lage und Grenzen folgen dem Rohbau:
//! - Der Fußbodenaufbau liegt auf der Rohdecke (OK Geschossplatte ohne
//!   Fußbodenzone) und endet an der Wandinnenseite bzw. an der Bekleidung.
//! - Eine Wandbekleidung steht auf der Rohdecke und reicht bis zur
//!   Unterseite der Rohdecke darüber. Sie wird als Band entlang der
//!   Rauminnenkante gebildet, Türen schneiden sie aus.
//! - Eine Deckenbekleidung hängt unter der Rohdecke des nächsten Geschosses.
//!
//! Ein Raum wird über einen Punkt im Raum gefunden. Ändert sich der
//! Raumzuschnitt, folgen Belagsgrenze, Bänder und Mengen dem neuen Raum. Liegt
//! der Punkt in keinem Raum mehr, bleibt das Bauteil erhalten und wird als
//! „Zuordnung prüfen“ gemeldet. Ein freier Bereich wird als Polygon
//! gezeichnet und endet an Wänden und Bekleidungen. Änderungen laufen nur über [`Auftrag`], damit
//! Dialog und Agent denselben geprüften und zurücknehmbaren Weg nehmen.
use crate::kern::Pt;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::OnceLock;

pub(crate) mod ansicht;
pub(crate) mod auftrag;
pub(crate) mod bereich;
pub(crate) mod dialog;
pub(crate) mod geometrie;
#[cfg(test)]
mod tests;

pub(crate) use auftrag::Auftrag;

type R<T> = Result<T, String>;

/// Bauteilart des Innenausbaus.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Art {
    Boden,
    Wand,
    Decke,
}
impl Art {
    pub const ALLE: [Self; 3] = [Self::Boden, Self::Wand, Self::Decke];
    pub fn label(self) -> &'static str {
        match self {
            Self::Boden => "Fußbodenaufbau",
            Self::Wand => "Wandbekleidung",
            Self::Decke => "Deckenbekleidung",
        }
    }
    /// Reihenfolge der Schichten im Typ.
    pub fn richtung(self) -> &'static str {
        match self {
            Self::Boden => "von der Rohdecke nach oben",
            Self::Wand => "von der Wandfläche in den Raum",
            Self::Decke => "von der Rohdecke nach unten",
        }
    }
}

/// Baustoffgruppe einer Schicht. Sie bestimmt Farbe, Schnittsignatur und
/// zulässige Dicke. Hohlraum zählt zur Höhe, aber nicht zum Volumen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stoff {
    Belag,
    Estrich,
    Trittschall,
    Schuettung,
    Daemmung,
    Putz,
    Platte,
    Hohlraum,
}
impl Stoff {
    pub fn label(self) -> &'static str {
        match self {
            Self::Belag => "Belag",
            Self::Estrich => "Estrich",
            Self::Trittschall => "Trittschalldämmung",
            Self::Schuettung => "Schüttung",
            Self::Daemmung => "Dämmung",
            Self::Putz => "Putz",
            Self::Platte => "Platte",
            Self::Hohlraum => "Hohlraum",
        }
    }
    pub fn bereich(self) -> (f64, f64) {
        match self {
            Self::Belag => (0.002, 0.05),
            Self::Estrich => (0.02, 0.12),
            Self::Trittschall => (0.005, 0.10),
            Self::Schuettung => (0.01, 0.20),
            Self::Daemmung => (0.01, 0.20),
            Self::Putz => (0.003, 0.05),
            Self::Platte => (0.006, 0.06),
            Self::Hohlraum => (0.01, 1.50),
        }
    }
    pub fn hohl(self) -> bool {
        self == Self::Hohlraum
    }
    /// Farbe in Grundriss, Schnitt und 3D.
    pub fn rgb(self) -> [u8; 3] {
        match self {
            Self::Belag => [193, 148, 96],
            Self::Estrich => [214, 214, 206],
            Self::Trittschall => [236, 214, 156],
            Self::Schuettung => [205, 190, 160],
            Self::Daemmung => [236, 214, 156],
            Self::Putz => [246, 242, 236],
            Self::Platte => [229, 225, 232],
            Self::Hohlraum => [255, 255, 255],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Schicht {
    pub stoff: Stoff,
    pub name: String,
    pub dicke: f64,
}

/// Ausbautyp. Die Schichten laufen vom Rohbau weg, siehe [`Art::richtung`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Typ {
    pub id: String,
    pub name: String,
    pub art: Art,
    pub schichten: Vec<Schicht>,
}
impl Typ {
    pub fn dicke(&self) -> f64 {
        self.schichten.iter().map(|s| s.dicke).sum()
    }
    pub fn titel(&self) -> String {
        format!("{} · {} · {:.0} mm", self.id, self.name, self.dicke() * 1000.)
    }
    /// Lesbare Schichtfolge in Typrichtung.
    pub fn aufbau(&self) -> String {
        self.schichten
            .iter()
            .map(|s| format!("{} {:.1} mm", s.name, s.dicke * 1000.).replace(".0 mm", " mm").replace('.', ","))
            .collect::<Vec<_>>()
            .join(" · ")
    }
    pub fn pruefe(&self) -> R<()> {
        if self.schichten.is_empty() || self.schichten.len() > 8 {
            return Err(format!("{}: 1 bis 8 Schichten angeben.", self.id));
        }
        if self.schichten.iter().all(|s| s.stoff.hohl()) {
            return Err(format!("{}: Mindestens eine Schicht braucht einen Baustoff.", self.id));
        }
        for s in &self.schichten {
            let (lo, hi) = s.stoff.bereich();
            if !s.dicke.is_finite() || s.dicke < lo - 1e-9 || s.dicke > hi + 1e-9 {
                return Err(format!(
                    "{}: {} braucht {:.0} bis {:.0} mm.",
                    self.id,
                    s.name,
                    lo * 1000.,
                    hi * 1000.
                ));
            }
            if s.name.trim().is_empty() || s.name.chars().count() > 48 {
                return Err(format!("{}: Schichtname mit 1 bis 48 Zeichen angeben.", self.id));
            }
        }
        if self.art != Art::Decke && self.schichten.last().is_some_and(|s| s.stoff.hohl()) {
            return Err(format!("{}: Die raumseitige Schicht darf kein Hohlraum sein.", self.id));
        }
        Ok(())
    }
}

fn s(stoff: Stoff, name: &str, mm: f64) -> Schicht {
    Schicht { stoff, name: name.into(), dicke: mm / 1000. }
}

/// Bürotypen des Innenausbaus. Die Fußbodenaufbauten mit 110 mm passen in die
/// Standardzone der Geschossplatte. FB-04 ist bewusst höher und zeigt den
/// Höhenversatz.
pub fn typen() -> &'static [Typ] {
    static T: OnceLock<Vec<Typ>> = OnceLock::new();
    T.get_or_init(|| {
        use Stoff::*;
        let t = |id: &str, name: &str, art: Art, schichten: Vec<Schicht>| Typ {
            id: id.into(),
            name: name.into(),
            art,
            schichten,
        };
        vec![
            t("FB-01", "Parkett auf Zementestrich", Art::Boden, vec![
                s(Trittschall, "Mineralwolle-Trittschall", 35.),
                s(Estrich, "Zementestrich CT-C25-F4", 60.),
                s(Belag, "Eichenparkett", 15.),
            ]),
            t("FB-02", "Fliesen auf Zementestrich", Art::Boden, vec![
                s(Trittschall, "EPS-Trittschall", 30.),
                s(Estrich, "Zementestrich CT-C25-F4", 65.),
                s(Belag, "Feinsteinzeug im Dünnbett", 15.),
            ]),
            t("FB-03", "Trockenestrich auf Schüttung", Art::Boden, vec![
                s(Schuettung, "Ausgleichsschüttung", 55.),
                s(Trittschall, "Holzfaser-Trittschall", 20.),
                s(Platte, "Gipsfaser-Estrichelement", 25.),
                s(Belag, "Linoleum", 10.),
            ]),
            t("FB-04", "Heizestrich mit Parkett", Art::Boden, vec![
                s(Daemmung, "EPS-Dämmung", 40.),
                s(Trittschall, "Noppen-Systemplatte", 30.),
                s(Estrich, "Heizestrich CT-C30-F5", 70.),
                s(Belag, "Eichenparkett", 15.),
            ]),
            t("WB-01", "Innenputz", Art::Wand, vec![s(Putz, "Kalkgipsputz", 15.)]),
            t("WB-02", "Vorsatzschale", Art::Wand, vec![
                s(Daemmung, "CW 50 mit Mineralwolle", 50.),
                s(Platte, "Gipskarton 2 × 12,5 mm", 25.),
            ]),
            t("WB-03", "Installationsvorwand", Art::Wand, vec![
                s(Hohlraum, "Installationsebene UW/CW 100", 125.),
                s(Platte, "Gipskarton-Feuchtraumplatte 2 × 12,5 mm", 25.),
            ]),
            t("DB-01", "Deckenputz", Art::Decke, vec![s(Putz, "Kalkgipsputz", 10.)]),
            t("DB-02", "Abgehängte Gipskartondecke", Art::Decke, vec![
                s(Hohlraum, "Abhängung mit CD-Profilen", 200.),
                s(Platte, "Gipskarton 12,5 mm", 12.5),
            ]),
            t("DB-03", "Akustikdecke", Art::Decke, vec![
                s(Hohlraum, "Abhängung", 260.),
                s(Daemmung, "Mineralwolle-Auflage", 40.),
                s(Platte, "Gipskarton-Lochplatte", 12.5),
            ]),
        ]
    })
}

pub fn typ(id: &str) -> Option<&'static Typ> {
    typen().iter().find(|t| t.id == id)
}

pub fn typen_fuer(art: Art) -> impl Iterator<Item = &'static Typ> {
    typen().iter().filter(move |t| t.art == art)
}

/// Lage im Grundriss. Ein Raum folgt seinen Wänden, ein Bereich ist fest.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ort {
    Raum { punkt: Pt },
    Bereich { kontur: Vec<Pt> },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ausbau {
    pub id: u32,
    pub ebene: usize,
    /// Kopie des Typs beim Anlegen. Spätere Katalogänderungen ändern das
    /// Bauteil nicht still.
    pub typ: Typ,
    pub ort: Ort,
    /// Nur Wandbekleidung: diese Wände. Leer bedeutet alle Raumwände.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub waende: Vec<u32>,
}
impl Ausbau {
    pub fn art(&self) -> Art {
        self.typ.art
    }
    /// Bauteilnummer, unabhängig vom Typ (FB, WB, DB).
    pub fn name(&self) -> String {
        format!("A-{:02}", self.id)
    }
    pub fn pruefe(&self) -> R<()> {
        self.typ.pruefe()?;
        if let Ort::Bereich { kontur } = &self.ort {
            crate::platte::pruefe(kontur)?;
            if self.art() == Art::Wand {
                return Err("Eine Wandbekleidung gehört zu einem Raum.".into());
            }
        }
        if !self.waende.is_empty() && self.art() != Art::Wand {
            return Err("Wände lassen sich nur bei einer Wandbekleidung wählen.".into());
        }
        Ok(())
    }
}

/// Alle Innenausbauteile des Projekts.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Innenausbau {
    pub liste: BTreeMap<u32, Ausbau>,
}
impl Innenausbau {
    pub fn is_empty(&self) -> bool {
        self.liste.is_empty()
    }
    pub fn get(&self, id: u32) -> Option<&Ausbau> {
        self.liste.get(&id)
    }
    pub fn naechste_id(&self) -> u32 {
        self.liste.keys().next_back().map_or(1, |k| k + 1)
    }
    pub fn auf_ebene(&self, ebene: usize) -> impl Iterator<Item = &Ausbau> {
        self.liste.values().filter(move |a| a.ebene == ebene)
    }
    /// Dateiprüfung beim Laden. Die Raumzuordnung prüft erst die Ansicht.
    pub fn pruefe(&self, ebenen: usize) -> R<()> {
        for (id, a) in &self.liste {
            if *id != a.id || a.ebene >= ebenen.max(1) {
                return Err(format!("Innenausbau {} passt nicht zum Projekt.", a.name()));
            }
            a.pruefe().map_err(|e| format!("{}: {e}", a.name()))?;
        }
        Ok(())
    }
}

/// Zustand der Bedienung im Grundriss.
#[derive(Default)]
pub(crate) struct Werkzeug {
    pub fenster: bool,
    /// Raumpunkt, für den das Fenster gilt.
    pub punkt: Option<Pt>,
    /// Freier Bereich in Arbeit: Typ des neuen Bauteils.
    pub bereich: Option<String>,
    /// Ecken des freien Bereichs. Gleiche Eingabe wie das Deckenwerkzeug.
    pub zeichnen: crate::platte::decke::werkzeug::Werkzeug,
}
