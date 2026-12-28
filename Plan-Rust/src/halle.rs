//! BIM-42 · Hallen und Tiefgaragen als Bauteile.
//!
//! - Eine **Halle** ist eine Reihe gleicher Rahmen aus zwei Stützen und einem
//!   Binder. Außen liegen Wand- und Dachplatten aus Sandwichpaneelen,
//!   Trapezblech oder Stahlbetonfertigteilen, geteilt nach Baubreite und
//!   Auflagern.
//! - Eine **Tiefgarage** ordnet Stellplätze, Fahrgassen und Stützenreihen auf
//!   einem Geschoss an und nennt die lichte Höhe. Die Rampe kommt aus der
//!   Erschließung.
//!
//! Stützen und Binder stehen als gewöhnliche Bauteile im
//! [`Tragwerk`](crate::stuetze::Tragwerk). Grundriss, Schnitt, 3D, Mengen, IFC
//! und die Übergabe an die Statik folgen damit ohne Sonderwege. Weicht das
//! Modell von den Angaben ab, nennen es die [`befund`]e, „Nachführen“ leitet
//! die Teile neu ab. Maße in Metern. Das Modul bemisst nichts und enthält
//! keine Normwerte.
use crate::detail::Book;
use crate::kern::Pt;
use crate::stellplatz::{lage_pruefen, mass, Fahrgasse, Stellplatz, Stellplatzreihe, Vorgabe, Vorgaben};
use crate::stuetze::{Hoehen, Querschnitt};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

mod ansicht;
mod auftrag;
mod befund;
mod fachauftrag;
mod fenster;
mod garage;
mod huelle;
pub(crate) mod mengen; // KOS-02
mod tragwerk;
#[cfg(test)]
pub(crate) mod tests;

pub(crate) use ansicht::{ansicht, belegt, drucken, flaechen, rechtecke, schnitt};
pub(crate) use auftrag::Auftrag;
pub(crate) use befund::befunde;
pub(crate) use fachauftrag::{GARAGENAUFTRAG, HALLENAUFTRAG};
pub(crate) use fenster::{Editor, Einstieg};
pub(crate) use garage::lichte_hoehe;
pub(crate) use huelle::{Bauflaeche, Flaeche};
pub(crate) use mengen::tabellen;

type R<T> = Result<T, String>;

/// Rechengenauigkeit für Längen.
const EPS: f64 = 1e-9;

pub(crate) use crate::erschliessung::zahl;

/// Halle oder Tiefgarage. In Aufträgen steht die Kennung, etwa „HA-01“.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub enum Bauteil {
    Halle(u32),
    Garage(u32),
}
impl Bauteil {
    pub fn ist_halle(self) -> bool {
        matches!(self, Self::Halle(_))
    }
    pub fn kennung(self) -> String {
        match self {
            Self::Halle(id) => format!("HA-{id:02}"),
            Self::Garage(id) => format!("TG-{id:02}"),
        }
    }
}
impl From<Bauteil> for String {
    fn from(b: Bauteil) -> Self {
        b.kennung()
    }
}
impl TryFrom<String> for Bauteil {
    type Error = String;
    fn try_from(t: String) -> R<Self> {
        let nummer = |x: &str| x.parse::<u32>().ok().filter(|n| *n > 0);
        t.strip_prefix("HA-")
            .and_then(nummer)
            .map(Self::Halle)
            .or_else(|| t.strip_prefix("TG-").and_then(nummer).map(Self::Garage))
            .ok_or_else(|| format!("„{t}“ ist keine Kennung einer Halle (HA-01) oder Tiefgarage (TG-01)."))
    }
}

/// Lage der Rahmen längs der Halle, gemessen ab dem ersten Rahmen. Der
/// Achsabstand ist die erste Möglichkeit. Eine Bindung an Gebäudeachsen kann
/// als weitere Variante dazukommen, der Rest liest nur [`Achsfolge::lagen`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "art", deny_unknown_fields)]
pub enum Achsfolge {
    Abstand { anzahl: usize, abstand: f64 },
}
impl Achsfolge {
    pub fn lagen(&self) -> Vec<f64> {
        match self {
            Self::Abstand { anzahl, abstand } => (0..*anzahl).map(|i| i as f64 * abstand).collect(),
        }
    }
    pub fn laenge(&self) -> f64 {
        self.lagen().last().copied().unwrap_or(0.)
    }
    pub fn text(&self) -> String {
        match self {
            Self::Abstand { anzahl, abstand } => format!("{anzahl} Rahmen im Abstand von {} m", zahl(*abstand, 2)),
        }
    }
    fn pruefe(&self) -> R<()> {
        match self {
            Self::Abstand { anzahl, abstand } => {
                if !(2..=60).contains(anzahl) {
                    return Err("Eine Halle hat 2 bis 60 Rahmen.".into());
                }
                mass(*abstand, 1., 20., "Der Rahmenabstand")
            }
        }
    }
}

/// Querschnitt und Baustoff einer Stütze oder eines Binders.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stab {
    pub querschnitt: Querschnitt,
    /// Schlüssel der Bauteildatenbank, „ST“ für Baustahl.
    pub stoff: String,
}
impl Stab {
    pub fn text(&self) -> String {
        format!("{} · {}", self.querschnitt.text(), stoffname(&self.stoff))
    }
    fn pruefe(&self, was: &str) -> R<()> {
        self.querschnitt.pruefe().map_err(|e| format!("{was}: {e}"))?;
        stoff_pruefen(&self.stoff)
    }
}
fn stoffname(k: &str) -> String {
    crate::stuetze::stoff(k).map_or_else(|| k.to_owned(), |s| s.name)
}
fn stoff_pruefen(k: &str) -> R<()> {
    match crate::stuetze::stoff(k) {
        Some(_) => Ok(()),
        None => Err(format!("Baustoff „{k}“ fehlt in der Bauteilbibliothek.")),
    }
}

/// Woraus eine Platte besteht. Blechdicken in Millimetern.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "art", deny_unknown_fields)]
pub enum Aufbau {
    /// Zwei Stahldeckschalen mit Dämmkern. `dicke` ist die ganze Dicke.
    Sandwich { dicke: f64, blech_aussen_mm: f64, blech_innen_mm: f64, kern: String },
    /// Profilblech aus Stahl. Das Flächengewicht in kg/m² nennt der
    /// Hersteller, ohne Angabe bleibt die Masse offen.
    Trapezblech {
        profilhoehe: f64,
        blech_mm: f64,
        /// Länge, um die sich zwei Bleche am Stoß überdecken.
        #[serde(default)]
        ueberdeckung: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        gewicht: Option<Vorgabe>,
    },
    /// Wandtafel aus Stahlbeton.
    Wandtafel { dicke: f64 },
    /// Hohldiele aus Stahlbeton. Der Hohlraumanteil in Prozent kommt vom
    /// Hersteller, ohne Angabe bleibt die Betonmenge offen.
    Hohldiele {
        dicke: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        hohlanteil: Option<Vorgabe>,
    },
}
impl Aufbau {
    pub fn dicke(&self) -> f64 {
        match self {
            Self::Sandwich { dicke, .. } | Self::Wandtafel { dicke } | Self::Hohldiele { dicke, .. } => *dicke,
            Self::Trapezblech { profilhoehe, .. } => *profilhoehe,
        }
    }
    pub fn name(&self) -> &'static str {
        match self {
            Self::Sandwich { .. } => "Sandwichpaneel",
            Self::Trapezblech { .. } => "Trapezblech",
            Self::Wandtafel { .. } => "Wandtafel",
            Self::Hohldiele { .. } => "Hohldiele",
        }
    }
    pub fn beton(&self) -> bool {
        matches!(self, Self::Wandtafel { .. } | Self::Hohldiele { .. })
    }
    pub fn ueberdeckung(&self) -> f64 {
        match self {
            Self::Trapezblech { ueberdeckung, .. } => *ueberdeckung,
            _ => 0.,
        }
    }
    fn pruefe(&self) -> R<()> {
        let mm = |v: f64, was: &str| {
            if v.is_finite() && (0.2..=6.).contains(&v) {
                return Ok(());
            }
            Err(format!("{was} liegt zwischen 0,2 und 6 mm."))
        };
        match self {
            Self::Sandwich { dicke, blech_aussen_mm, blech_innen_mm, kern } => {
                mass(*dicke, 0.03, 0.5, "Die Dicke des Sandwichpaneels")?;
                mm(*blech_aussen_mm, "Die äußere Deckschale")?;
                mm(*blech_innen_mm, "Die innere Deckschale")?;
                stoff_pruefen(kern)
            }
            Self::Trapezblech { profilhoehe, blech_mm, ueberdeckung, gewicht } => {
                mass(*profilhoehe, 0.01, 0.4, "Die Profilhöhe")?;
                mm(*blech_mm, "Die Blechdicke")?;
                mass(*ueberdeckung, 0., 1., "Die Überdeckung am Stoß")?;
                gewicht.as_ref().map_or(Ok(()), |g| g.pruefe(1., 100., "Flächengewicht in kg/m²"))
            }
            Self::Wandtafel { dicke } => mass(*dicke, 0.05, 1., "Die Dicke der Wandtafel"),
            Self::Hohldiele { dicke, hohlanteil } => {
                mass(*dicke, 0.08, 1., "Die Dicke der Hohldiele")?;
                hohlanteil.as_ref().map_or(Ok(()), |g| g.pruefe(1., 80., "Hohlraumanteil in Prozent"))
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verlegung {
    /// Lange Seite waagrecht, von Stütze zu Stütze oder Binder zu Binder.
    #[default]
    Liegend,
    /// Lange Seite lotrecht, nur in der Wand.
    Stehend,
}

/// Aufbau und Teilung einer Wand oder des Dachs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Huelle {
    pub aufbau: Aufbau,
    /// Baubreite von Fuge zu Fuge.
    pub breite: f64,
    /// Größte Länge einer Platte. Gestoßen wird nur auf einem Auflager.
    pub laenge: f64,
    /// Offene Fuge zwischen zwei Platten. 0 bei Paneelen mit Nut und Feder
    /// und bei überdeckten Blechen.
    #[serde(default)]
    pub fuge: f64,
    #[serde(default)]
    pub verlegung: Verlegung,
}
impl Huelle {
    fn pruefe(&self, dach: bool) -> R<()> {
        self.aufbau.pruefe()?;
        mass(self.breite, 0.2, 6., "Die Baubreite")?;
        mass(self.laenge, 0.5, 40., "Die größte Plattenlänge")?;
        mass(self.fuge, 0., 0.1, "Die Fuge")?;
        if dach && self.verlegung == Verlegung::Stehend {
            return Err("Dachplatten liegen von Binder zu Binder, also längs zur Halle.".into());
        }
        if dach && matches!(self.aufbau, Aufbau::Wandtafel { .. }) {
            return Err("Eine Wandtafel gehört in die Wand. Für das Dach Hohldielen, Trapezblech oder Sandwichpaneele wählen.".into());
        }
        if !dach && matches!(self.aufbau, Aufbau::Hohldiele { .. }) {
            return Err("Eine Hohldiele gehört ins Dach. Für die Wand Wandtafeln, Trapezblech oder Sandwichpaneele wählen.".into());
        }
        Ok(())
    }
}

/// Wandseite der Halle. Längswand 1 steht am Ursprung, Giebel 1 am ersten
/// Rahmen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Seite {
    Laengs1,
    Laengs2,
    Giebel1,
    Giebel2,
}
impl Seite {
    pub const ALLE: [Self; 4] = [Self::Laengs1, Self::Laengs2, Self::Giebel1, Self::Giebel2];
    pub fn name(self) -> &'static str {
        match self {
            Self::Laengs1 => "Längswand 1",
            Self::Laengs2 => "Längswand 2",
            Self::Giebel1 => "Giebel 1",
            Self::Giebel2 => "Giebel 2",
        }
    }
    pub fn laengs(self) -> bool {
        matches!(self, Self::Laengs1 | Self::Laengs2)
    }
}

/// Rechteckige Öffnung in der Hallenwand, etwa ein Tor.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Oeffnung {
    pub seite: Seite,
    /// Abstand vom Anfang der Wandseite, außen gemessen.
    pub von: f64,
    /// Unterkante über dem Fußboden.
    #[serde(default)]
    pub unten: f64,
    pub breite: f64,
    pub hoehe: f64,
}

/// Alles, was Hand oder Agent zu einer Halle eingibt.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hallenangabe {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    pub ebene: usize,
    /// Achspunkt der ersten Stütze im ersten Rahmen.
    pub ursprung: Pt,
    /// Richtung der Halle in Grad.
    #[serde(default)]
    pub drehung: f64,
    pub achsen: Achsfolge,
    /// Spannweite zwischen den Stützenachsen.
    pub breite: f64,
    /// Höhe der Stützen bis zur Unterkante der Binder.
    pub hoehe: f64,
    pub stuetze: Stab,
    pub binder: Stab,
    /// Gleiche Felder je Giebel. Dazwischen stehen Giebelstützen.
    #[serde(default = "eins", skip_serializing_if = "ist_eins")]
    pub giebelfelder: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wand: Option<Huelle>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dach: Option<Huelle>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub oeffnungen: Vec<Oeffnung>,
}
fn eins() -> usize {
    1
}
fn ist_eins(n: &usize) -> bool {
    *n == 1
}

impl Hallenangabe {
    /// Länge zwischen erster und letzter Rahmenachse.
    pub fn laenge(&self) -> f64 {
        self.achsen.laenge()
    }
    /// Oberkante der Binder über dem Fußboden.
    pub fn oberkante(&self) -> f64 {
        self.hoehe + self.binder.querschnitt.tiefe()
    }
    fn pruefe(&self, geschosse: usize) -> R<()> {
        name_pruefen(&self.name)?;
        ebene_pruefen(self.ebene, geschosse)?;
        lage_pruefen(self.ursprung, self.drehung)?;
        self.achsen.pruefe()?;
        mass(self.breite, 2., 40., "Die Spannweite")?;
        mass(self.hoehe, 1., 18., "Die Stützenhöhe")?;
        self.stuetze.pruefe("Stütze")?;
        self.binder.pruefe("Binder")?;
        if matches!(self.binder.querschnitt, Querschnitt::Rund { .. }) {
            return Err("Ein Binder ist rechteckig oder ein Stahlprofil.".into());
        }
        if !(1..=20).contains(&self.giebelfelder) {
            return Err("Ein Giebel hat 1 bis 20 Felder.".into());
        }
        if self.breite / self.giebelfelder as f64 <= self.stuetze.querschnitt.tiefe() {
            return Err("Die Giebelstützen stehen zu dicht. Weniger Giebelfelder eingeben.".into());
        }
        for (h, dach) in [(&self.wand, false), (&self.dach, true)] {
            let was = if dach { "Dach" } else { "Wand" };
            h.as_ref().map_or(Ok(()), |h| h.pruefe(dach)).map_err(|e| format!("{was}: {e}"))?;
        }
        if self.wand.is_none() && !self.oeffnungen.is_empty() {
            return Err("Öffnungen brauchen eine Wand. Zuerst den Wandaufbau wählen.".into());
        }
        if self.oeffnungen.len() > 100 {
            return Err("Eine Halle hat höchstens 100 Öffnungen.".into());
        }
        huelle::flaechen(self).map(|_| ())
    }
}

/// Gleiche Stützen in einer Reihe.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stuetzenreihe {
    /// Mitte der ersten Stütze.
    pub anfang: Pt,
    #[serde(default)]
    pub richtung: f64,
    pub anzahl: usize,
    /// Abstand der Stützenachsen.
    pub abstand: f64,
    pub stab: Stab,
}

/// Alles, was Hand oder Agent zu einer Tiefgarage eingibt.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Garagenangabe {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    pub ebene: usize,
    pub reihen: Vec<Stellplatzreihe>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gassen: Vec<Fahrgasse>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stuetzen: Vec<Stuetzenreihe>,
    /// Rampe der Erschließung, die in die Garage führt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rampe: Option<crate::erschliessung::Bauteil>,
    /// Höhe für Leitungen, Lüftung und Schilder unter Decke und Unterzug.
    #[serde(default, skip_serializing_if = "ist_null")]
    pub abhaengung: f64,
    #[serde(default, skip_serializing_if = "Vorgaben::is_empty")]
    pub vorgaben: Vorgaben,
}
fn ist_null(v: &f64) -> bool {
    *v == 0.
}
impl Garagenangabe {
    pub(crate) fn plaetze(&self) -> Vec<Stellplatz> {
        let mut out: Vec<Stellplatz> = Vec::new();
        for r in &self.reihen {
            let ab = out.len() + 1;
            out.extend(r.plaetze(ab));
        }
        out
    }
    fn pruefe(&self, geschosse: usize) -> R<()> {
        name_pruefen(&self.name)?;
        ebene_pruefen(self.ebene, geschosse)?;
        if self.reihen.is_empty() {
            return Err("Mindestens eine Reihe mit Stellplätzen eingeben.".into());
        }
        if self.reihen.len() > 100 || self.gassen.len() > 100 || self.stuetzen.len() > 100 {
            return Err("Je Tiefgarage sind höchstens 100 Reihen und 100 Fahrgassen möglich.".into());
        }
        for (i, r) in self.reihen.iter().enumerate() {
            r.pruefe().map_err(|e| format!("Stellplatzreihe {}: {e}", i + 1))?;
        }
        if self.reihen.iter().map(|r| r.anzahl).sum::<usize>() > 2000 {
            return Err("Je Tiefgarage sind höchstens 2000 Stellplätze möglich.".into());
        }
        for (i, g) in self.gassen.iter().enumerate() {
            g.pruefe().map_err(|e| format!("Fahrgasse {}: {e}", i + 1))?;
        }
        for (i, s) in self.stuetzen.iter().enumerate() {
            let name = |e: String| format!("Stützenreihe {}: {e}", i + 1);
            lage_pruefen(s.anfang, s.richtung).map_err(name)?;
            s.stab.pruefe("Stütze").map_err(name)?;
            if !(1..=100).contains(&s.anzahl) {
                return Err(name("Eine Reihe hat 1 bis 100 Stützen.".into()));
            }
            mass(s.abstand, 0.5, 30., "Der Stützenabstand").map_err(name)?;
        }
        if matches!(self.rampe, Some(crate::erschliessung::Bauteil::Schacht(_))) {
            return Err("Als Zufahrt eine Rampe angeben, etwa RA-01.".into());
        }
        mass(self.abhaengung, 0., 2., "Die Höhe für Leitungen")?;
        self.vorgaben.pruefe()
    }
}

/// Halle mit den Stützen und Bindern, die sie im Tragwerk führt. `teile`
/// ordnet jeder Stelle, etwa „S3-1“ oder „B3“, ihre Nummer im Tragwerk zu.
/// Eine Stelle behält ihre Nummer, wenn sich der Achsabstand ändert.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Halle {
    pub id: u32,
    pub angabe: Hallenangabe,
    pub teile: BTreeMap<String, u32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Garage {
    pub id: u32,
    pub angabe: Garagenangabe,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub teile: BTreeMap<String, u32>,
}

fn betitelt(kennung: String, name: &str) -> String {
    match name.trim() {
        "" => kennung,
        n => format!("{kennung} · {n}"),
    }
}
fn name_pruefen(n: &str) -> R<()> {
    if n.chars().count() > 60 || n.chars().any(char::is_control) {
        return Err("Der Name hat höchstens 60 Zeichen.".into());
    }
    Ok(())
}
fn ebene_pruefen(ebene: usize, geschosse: usize) -> R<()> {
    if ebene >= geschosse {
        return Err(format!("Geschoss {} gibt es nicht.", ebene + 1));
    }
    Ok(())
}
impl Halle {
    pub fn bauteil(&self) -> Bauteil {
        Bauteil::Halle(self.id)
    }
    pub fn titel(&self) -> String {
        betitelt(self.bauteil().kennung(), &self.angabe.name)
    }
    pub(crate) fn flaechen(&self) -> R<std::rc::Rc<Vec<Bauflaeche>>> {
        huelle::flaechen(&self.angabe)
    }
}
impl Garage {
    pub fn bauteil(&self) -> Bauteil {
        Bauteil::Garage(self.id)
    }
    pub fn titel(&self) -> String {
        betitelt(self.bauteil().kennung(), &self.angabe.name)
    }
}

/// Alle Hallen und Tiefgaragen des Projekts.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Hallenbau {
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub hallen: BTreeMap<u32, Halle>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub garagen: BTreeMap<u32, Garage>,
}
impl Hallenbau {
    pub fn is_empty(&self) -> bool {
        self.hallen.is_empty() && self.garagen.is_empty()
    }
    /// Kennung und Titel in fester Reihenfolge.
    pub fn liste(&self) -> Vec<(Bauteil, String)> {
        let hallen = self.hallen.values().map(|h| (h.bauteil(), h.titel()));
        hallen.chain(self.garagen.values().map(|g| (g.bauteil(), g.titel()))).collect()
    }
    pub fn gibt_es(&self, b: Bauteil) -> bool {
        match b {
            Bauteil::Halle(id) => self.hallen.contains_key(&id),
            Bauteil::Garage(id) => self.garagen.contains_key(&id),
        }
    }
    pub fn ebene(&self, b: Bauteil) -> Option<usize> {
        match b {
            Bauteil::Halle(id) => self.hallen.get(&id).map(|h| h.angabe.ebene),
            Bauteil::Garage(id) => self.garagen.get(&id).map(|g| g.angabe.ebene),
        }
    }
    /// Prüft beim Öffnen und nach jeder Änderung. Fehlende geführte Teile sind
    /// ein Befund, kein Fehler.
    pub fn pruefe(&self, geschosse: usize) -> R<()> {
        for (k, h) in &self.hallen {
            if *k != h.id || h.id == 0 {
                return Err(format!("{}: Die Kennung stimmt nicht.", h.titel()));
            }
            h.angabe.pruefe(geschosse).map_err(|e| format!("{}: {e}", h.titel()))?;
        }
        for (k, g) in &self.garagen {
            if *k != g.id || g.id == 0 {
                return Err(format!("{}: Die Kennung stimmt nicht.", g.titel()));
            }
            g.angabe.pruefe(geschosse).map_err(|e| format!("{}: {e}", g.titel()))?;
        }
        Ok(())
    }

    /// Folgt einer neuen Geschossordnung. `positionen` nennt je bisherigem
    /// Geschoss das neue, `None` für ein gelöschtes.
    pub(crate) fn umordnen(book: &mut Book, positionen: &[Option<usize>]) -> R<Vec<String>> {
        if book.hallenbau.is_empty() {
            return Ok(Vec::new());
        }
        let mut neu = book.hallenbau.clone();
        let ort = |i: usize, titel: &str| {
            positionen.get(i).copied().flatten().ok_or_else(|| {
                format!("{titel} steht im gelöschten Geschoss. Zuerst das Bauteil ändern oder entfernen.")
            })
        };
        for h in neu.hallen.values_mut() {
            h.angabe.ebene = ort(h.angabe.ebene, &h.titel())?;
        }
        for g in neu.garagen.values_mut() {
            g.angabe.ebene = ort(g.angabe.ebene, &g.titel())?;
        }
        let h = Hoehen::aus(book);
        let mut stand = book.tragwerk.clone();
        let mut hinweise = Vec::new();
        for (b, titel) in neu.liste() {
            neu.ableiten(b, &mut stand, &h);
            hinweise.push(format!("{titel} · Stützen und Binder in der neuen Geschossordnung abgeleitet"));
        }
        (book.hallenbau, book.tragwerk) = (neu, stand);
        Ok(hinweise)
    }
}
