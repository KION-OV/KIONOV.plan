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
mod fachauftrag;
pub(crate) mod felder;
pub(crate) mod geometrie;
pub(crate) mod verlegung; // PLN-17
#[cfg(test)]
mod tests;

pub(crate) use auftrag::Auftrag;
pub(crate) use fachauftrag::FACHAUFTRAG;
pub use verlegung::Verlegung;

type R<T> = Result<T, String>;

/// Bauteilart des Innenausbaus.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Art {
    Boden,
    Wand,
    Decke,
    /// BIM-41: Sockelleiste entlang der Raumwände, Türen ausgespart.
    Sockel,
}
impl Art {
    pub const ALLE: [Self; 4] = [Self::Boden, Self::Wand, Self::Decke, Self::Sockel];
    /// Bauteile entlang der Wände statt in der Fläche.
    pub fn an_wand(self) -> bool {
        matches!(self, Self::Wand | Self::Sockel)
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Boden => "Fußbodenaufbau",
            Self::Wand => "Wandbekleidung",
            Self::Decke => "Deckenbekleidung",
            Self::Sockel => "Sockelleiste",
        }
    }
    /// Reihenfolge der Schichten im Typ.
    pub fn richtung(self) -> &'static str {
        match self {
            Self::Boden => "von der Rohdecke nach oben",
            Self::Wand => "von der Wandfläche in den Raum",
            Self::Decke => "von der Rohdecke nach unten",
            Self::Sockel => "von der Wand in den Raum",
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
    /// BIM-41: Aufbauten mit Hohlraum lassen sich auf eine Höhe einstellen.
    pub fn einstellbar(&self) -> bool {
        self.schichten.iter().any(|s| s.stoff.hohl())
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
        if self.art == Art::Sockel && self.schichten.iter().any(|s| s.stoff.hohl()) {
            return Err(format!("{}: Eine Sockelleiste hat keinen Hohlraum.", self.id));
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
            // BIM-41: Doppel- und Hohlboden, Wandfliesen, Rasterdecke und Sockel.
            // Beispielaufbauten ohne Herstellerbezug.
            t("FB-05", "Doppelboden mit Platten 600 × 600", Art::Boden, vec![
                s(Hohlraum, "Installationsraum mit Stützen", 107.),
                s(Platte, "Doppelbodenplatte Calciumsulfat", 36.),
                s(Belag, "Teppichfliesen", 7.),
            ]),
            t("FB-06", "Hohlboden mit Fließestrich", Art::Boden, vec![
                s(Hohlraum, "Installationsraum mit Stützfüßen", 100.),
                s(Platte, "Gipsfaser-Schalungsplatte", 18.),
                s(Estrich, "Calciumsulfat-Fließestrich", 35.),
                s(Belag, "Teppichbelag", 7.),
            ]),
            t("WB-04", "Wandfliesen im Dünnbett", Art::Wand, vec![s(Belag, "Steinzeugfliese im Dünnbett", 12.)]),
            t("DB-04", "Rasterdecke mit Feldern 625 × 625", Art::Decke, vec![
                s(Hohlraum, "Abhängung mit Tragschienen", 200.),
                s(Platte, "Mineralfaserplatte", 15.),
            ]),
            t("SL-01", "Sockelleiste Holz", Art::Sockel, vec![s(Belag, "Eichenleiste", 15.)]),
            t("SL-02", "Fliesensockel", Art::Sockel, vec![s(Belag, "Steinzeugsockel im Dünnbett", 12.)]),
        ]
    })
}

pub fn typ(id: &str) -> Option<&'static Typ> {
    typen().iter().find(|t| t.id == id)
}

/// BIM-41: Höhe und Feldmaß, mit denen ein Typ angelegt wird.
pub fn vorgabe(typ: &str) -> (Option<f64>, Option<[f64; 2]>) {
    match typ {
        "FB-05" => (None, Some([0.6, 0.6])),
        "DB-04" => (None, Some([0.625, 0.625])),
        "WB-04" => (Some(2.), None),
        "SL-01" | "SL-02" => (Some(0.06), None),
        _ => (None, None),
    }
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

/// BIM-41: Revisionsöffnung mit Deckel in einem Hohl- oder Doppelboden oder
/// einer abgehängten Decke. Bei einem Feldraster gilt das Feld am Punkt.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Revision {
    pub punkt: Pt,
    pub mass: [f64; 2],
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
    /// Nur Wandbekleidung und Sockel: diese Wände. Leer bedeutet alle Raumwände.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub waende: Vec<u32>,
    /// BIM-41: Boden: Aufbauhöhe ab OK Rohdecke. Decke: Unterkante über OK FFB
    /// des Geschosses. Wand: Höhe über dem Fertigfußboden. Sockel: Höhe der
    /// Leiste. Ohne Angabe gelten die Dicke des Typs und die volle Wandhöhe.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hoehe: Option<f64>,
    /// BIM-41: Feldmaß von Rasterdecke oder Doppelboden, das erste Maß entlang
    /// der längsten Raumkante.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feld: Option<[f64; 2]>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub revision: Vec<Revision>,
    /// PLN-17: Verlegung des Fußbodens für den Bodenplan.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verlegung: Option<Verlegung>,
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
            if self.art().an_wand() {
                return Err(format!("Eine {} gehört zu einem Raum.", self.art().label()));
            }
        }
        if !self.waende.is_empty() && !self.art().an_wand() {
            return Err("Wände lassen sich nur bei Wandbekleidung und Sockelleiste wählen.".into());
        }
        // BIM-41
        let (name, von, bis) = match self.art() {
            Art::Boden => ("Die Aufbauhöhe", 0.02, 1.6),
            Art::Decke => ("Die Unterkante der Decke", 1.5, 20.),
            Art::Wand => ("Die Höhe der Bekleidung", 0.05, 20.),
            Art::Sockel => ("Die Höhe der Sockelleiste", 0.02, 0.5),
        };
        if let Some(h) = self.hoehe {
            if !h.is_finite() || !(von - 1e-9..=bis + 1e-9).contains(&h) {
                return Err(format!("{name} liegt zwischen {} und {} m.", ansicht::komma(von, 2), ansicht::komma(bis, 2)));
            }
            if !self.art().an_wand() && !self.typ.einstellbar() {
                return Err(format!("{} hat keinen Hohlraum und damit eine feste Höhe.", self.typ.id));
            }
        } else if self.art() == Art::Sockel {
            return Err("Die Höhe der Sockelleiste fehlt.".into());
        }
        if self.feld.is_some() && self.art().an_wand() {
            return Err("Felder gibt es nur bei Böden und Decken.".into());
        }
        if self.feld.is_some_and(|f| f.iter().any(|v| !v.is_finite() || !(0.2..=3.).contains(v))) {
            return Err("Ein Feld ist zwischen 0,20 und 3,00 m lang und breit.".into());
        }
        if !self.revision.is_empty() && (self.art().an_wand() || !self.typ.einstellbar()) {
            return Err("Eine Revisionsöffnung braucht einen Hohlraum in Boden oder Decke.".into());
        }
        if self.revision.len() > 64
            || self.revision.iter().any(|r| {
                !r.punkt.x.is_finite() || !r.punkt.y.is_finite() || r.mass.iter().any(|v| !v.is_finite() || !(0.1..=2.).contains(v))
            })
        {
            return Err("Höchstens 64 Revisionsöffnungen mit 0,10 bis 2,00 m Kantenlänge möglich.".into());
        }
        // PLN-17
        if let Some(v) = &self.verlegung {
            if self.art() != Art::Boden {
                return Err("Eine Verlegung gibt es nur beim Fußboden.".into());
            }
            v.pruefe()?;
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
    /// BIM-41: Höhe in Eingabe, gilt für das Bauteil mit dieser Nummer.
    pub hoehe: Option<(u32, f64)>,
    /// PLN-17: Verlegung in Eingabe, gilt für das Bauteil mit dieser Nummer.
    pub verlegung: Option<(u32, Verlegung)>,
    /// Ecken des freien Bereichs. Gleiche Eingabe wie das Deckenwerkzeug.
    pub zeichnen: crate::platte::decke::werkzeug::Werkzeug,
}
