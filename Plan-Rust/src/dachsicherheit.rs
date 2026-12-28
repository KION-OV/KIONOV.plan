//! BIM-26 · Absturzsicherung und Schneefang.
//!
//! Anschlagpunkte, Seilsysteme, Geländer, Wartungswege und Schneefänge liegen
//! auf einem Dach des Dachmodells (BIM-13). Gespeichert wird die Lage im
//! Grundriss mit der Dachfläche, zu der sie gehört. Ändert sich das Dach,
//! ordnet [`nachfuehren`] jedes Bauteil der Fläche an derselben Stelle zu.
//!
//! [`auswerten`] prüft die Lage jedes Mal neu am aktuellen Dach. Grenzwerte
//! wie Randabstand und Seillänge sind Eingaben mit Quelle, Fehlendes bleibt
//! als offen erkennbar. Das Ergebnis beschreibt nur die Geometrie. Es ist kein
//! Nachweis der Absturzsicherung und keine Bemessung. Geändert werden die
//! Angaben nur über [`Vorgang`].
use crate::kern::Pt;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

mod ansicht;
mod fachauftrag;
mod fenster;
mod flaeche;
mod kontrolle;
mod koerper;
#[cfg(test)]
pub(crate) mod tests;
mod vorgang;
mod vorschlag;

pub(crate) use ansicht::{belegte_flaechen, tabelle};
pub(crate) use fachauftrag::FACHAUFTRAG;
pub(crate) use fenster::Editor;
pub(crate) use koerper::{flaechen, hoechster_punkt, schnitt, Schnittzeichen};
pub(crate) use kontrolle::{auswerten, Auswertung, Dachstand, Stufe};
pub(crate) use vorgang::{nachfuehren, Vorgang, Wechsel};

type R<T> = Result<T, String>;

/// Bis zu dieser Neigung gilt eine Dachfläche als flach, wie im Dachmodell.
pub(crate) const FLACH_BIS: f64 = 5.;
/// Steht in der Oberfläche und in jeder Vorschau.
pub(crate) const KEIN_NACHWEIS: &str = "Nur geometrische Kontrolle, kein Nachweis der Absturzsicherung und keine Bemessung.";
/// Mehr Bauteile nimmt ein Projekt nicht auf.
const BAUTEILE_MAX: usize = 400;

/// Herkunft einer Angabe. Beide Teile sind Pflicht.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Beleg {
    /// Regelwerk, Datenblatt oder Festlegung.
    pub quelle: String,
    /// Ausgabe, Datum oder Version der Quelle.
    pub stand: String,
}
impl Beleg {
    fn pruefe(&self, was: &str) -> R<()> {
        text(&self.quelle, 120, &format!("{was} · Quelle"))?;
        text(&self.stand, 60, &format!("{was} · Stand der Quelle"))
    }
    pub fn text(&self) -> String {
        format!("{} · {}", self.quelle.trim(), self.stand.trim())
    }
}

/// Belegter Einzelwert in Metern.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Wert {
    pub wert: f64,
    pub beleg: Beleg,
}

/// Welcher Grenzwert gemeint ist.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Grenze {
    Randabstand,
    Seillaenge,
    Umwehrung,
    Freiraum,
}
impl Grenze {
    pub const ALLE: [Self; 4] = [Self::Randabstand, Self::Seillaenge, Self::Umwehrung, Self::Freiraum];
    pub fn titel(self) -> &'static str {
        match self {
            Self::Randabstand => "Randabstand der Anschlagpunkte",
            Self::Seillaenge => "Seillänge",
            Self::Umwehrung => "Mindesthöhe der Umwehrung",
            Self::Freiraum => "Freiraum um Anschlagpunkte",
        }
    }
    /// Schlüssel im Auftrag.
    pub fn key(self) -> &'static str {
        match self {
            Self::Randabstand => "randabstand",
            Self::Seillaenge => "seillaenge",
            Self::Umwehrung => "umwehrung",
            Self::Freiraum => "freiraum",
        }
    }
    fn bis(self) -> f64 {
        match self {
            Self::Seillaenge => 100.,
            Self::Umwehrung => 5.,
            _ => 20.,
        }
    }
}

/// Grenzwerte für ein Dach. Jeder Wert hat seine eigene Quelle.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Vorgabe {
    pub dach: String,
    /// Kleinster Abstand eines Anschlagpunkts zum Dachrand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub randabstand: Option<Wert>,
    /// Länge, bis zu der eine Person vom Anschlagpunkt aus gesichert arbeitet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seillaenge: Option<Wert>,
    /// Ab dieser Höhe zählen Geländer und Attika als Umwehrung.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub umwehrung: Option<Wert>,
    /// Um Anschlagpunkte freizuhalten, etwa für Solarmodule oder Substrat.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub freiraum: Option<Wert>,
}
impl Vorgabe {
    pub fn wert(&self, g: Grenze) -> Option<&Wert> {
        match g {
            Grenze::Randabstand => self.randabstand.as_ref(),
            Grenze::Seillaenge => self.seillaenge.as_ref(),
            Grenze::Umwehrung => self.umwehrung.as_ref(),
            Grenze::Freiraum => self.freiraum.as_ref(),
        }
    }
    pub fn setzen(&mut self, g: Grenze, w: Option<Wert>) {
        *match g {
            Grenze::Randabstand => &mut self.randabstand,
            Grenze::Seillaenge => &mut self.seillaenge,
            Grenze::Umwehrung => &mut self.umwehrung,
            Grenze::Freiraum => &mut self.freiraum,
        } = w;
    }
    fn pruefe(&self) -> R<()> {
        kennung(&self.dach, "Grenzwerte")?;
        for g in Grenze::ALLE {
            if let Some(w) = self.wert(g) {
                bereich(w.wert, 0.01, g.bis(), "Grenzwerte", g.titel(), "m")?;
                w.beleg.pruefe(g.titel())?;
            }
        }
        Ok(())
    }
}

/// Stelle auf einer Dachfläche. Maßgebend ist die Lage im Grundriss. Dachteil
/// und Traufkante benennen die Fläche und folgen der Lage.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Ort {
    pub teil: usize,
    pub kante: usize,
    pub ort: Pt,
}
impl Ort {
    pub fn neu((teil, kante): (usize, usize), ort: Pt) -> Self {
        Self { teil, kante, ort }
    }
}

/// Gerades Stück am Dachrand.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Strecke {
    pub von: Pt,
    pub bis: Pt,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "art", deny_unknown_fields)]
pub(crate) enum Lage {
    Anschlagpunkt { ort: Ort },
    /// Seil über mindestens zwei Anschlagpunkte, genannt mit ihren Kennungen.
    Seilsystem { punkte: Vec<String> },
    /// Geländer auf dem Dachrand.
    Gelaender {
        /// Höhe über der Dachhaut in Metern.
        hoehe: f64,
        strecken: Vec<Strecke>,
    },
    Wartungsweg {
        /// Breite quer zur Achse in Metern, in der Dachfläche gemessen.
        breite: f64,
        punkte: Vec<Ort>,
    },
    /// Linie parallel zur Traufe auf einer geneigten Dachfläche.
    Schneefang { von: Ort, bis: Ort },
}
impl Lage {
    pub fn titel(&self) -> &'static str {
        match self {
            Self::Anschlagpunkt { .. } => "Anschlagpunkt",
            Self::Seilsystem { .. } => "Seilsystem",
            Self::Gelaender { .. } => "Geländer",
            Self::Wartungsweg { .. } => "Wartungsweg",
            Self::Schneefang { .. } => "Schneefang",
        }
    }
    /// Gehört zur Sicherung gegen Absturz.
    fn sichert(&self) -> bool {
        matches!(self, Self::Anschlagpunkt { .. } | Self::Seilsystem { .. } | Self::Gelaender { .. })
    }
    /// Alle Stellen mit Bezug auf eine Dachfläche.
    fn orte_mut(&mut self) -> Vec<&mut Ort> {
        match self {
            Self::Anschlagpunkt { ort } => vec![ort],
            Self::Wartungsweg { punkte, .. } => punkte.iter_mut().collect(),
            Self::Schneefang { von, bis } => vec![von, bis],
            Self::Seilsystem { .. } | Self::Gelaender { .. } => Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Bauteil {
    pub id: String,
    pub name: String,
    pub dach: String,
    pub lage: Lage,
}
impl Bauteil {
    fn pruefe(&self) -> R<()> {
        kennung(&self.id, "Bauteil")?;
        text(&self.name, 60, "Name des Bauteils")?;
        let was = self.name.trim();
        kennung(&self.dach, was)?;
        let punkt = |p: &Pt| {
            if p.x.is_finite() && p.y.is_finite() && p.x.abs() < 1e5 && p.y.abs() < 1e5 {
                Ok(())
            } else {
                Err(format!("{was} · Die Lage ist ungültig."))
            }
        };
        match &self.lage {
            Lage::Anschlagpunkt { ort } => punkt(&ort.ort),
            Lage::Seilsystem { punkte } => {
                if !(2..=60).contains(&punkte.len()) {
                    return Err(format!("{was} · Ein Seilsystem braucht 2 bis 60 Anschlagpunkte."));
                }
                if punkte.windows(2).any(|p| p[0] == p[1]) {
                    return Err(format!("{was} · Derselbe Anschlagpunkt steht zweimal hintereinander."));
                }
                Ok(())
            }
            Lage::Gelaender { hoehe, strecken } => {
                bereich(*hoehe, 0.1, 5., was, "Höhe", "m")?;
                if !(1..=64).contains(&strecken.len()) {
                    return Err(format!("{was} · Mindestens einen Dachrand wählen."));
                }
                for s in strecken {
                    punkt(&s.von)?;
                    punkt(&s.bis)?;
                    if s.von.dist(s.bis) < 0.05 {
                        return Err(format!("{was} · Ein Abschnitt ist kürzer als 5 cm."));
                    }
                }
                Ok(())
            }
            Lage::Wartungsweg { breite, punkte } => {
                bereich(*breite, 0.1, 5., was, "Breite", "m")?;
                if !(2..=60).contains(&punkte.len()) {
                    return Err(format!("{was} · Ein Wartungsweg braucht 2 bis 60 Punkte."));
                }
                punkte.iter().try_for_each(|p| punkt(&p.ort))?;
                if punkte.windows(2).any(|p| p[0].ort.dist(p[1].ort) < 0.05) {
                    return Err(format!("{was} · Zwei Wegpunkte liegen näher als 5 cm beieinander."));
                }
                Ok(())
            }
            Lage::Schneefang { von, bis } => {
                punkt(&von.ort)?;
                punkt(&bis.ort)?;
                if von.ort.dist(bis.ort) < 0.1 {
                    return Err(format!("{was} · Der Schneefang ist kürzer als 10 cm."));
                }
                Ok(())
            }
        }
    }
}

/// Gespeicherte Angaben zu Absturzsicherung und Schneefang.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Dachsicherheit {
    /// Zählt jede übernommene Änderung der Angaben.
    pub revision: u32,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub vorgaben: Vec<Vorgabe>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub bauteile: Vec<Bauteil>,
}
impl Dachsicherheit {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
    pub fn vorgabe(&self, dach: &str) -> Option<&Vorgabe> {
        self.vorgaben.iter().find(|v| v.dach == dach)
    }
    pub fn bauteil(&self, id: &str) -> Option<&Bauteil> {
        self.bauteile.iter().find(|b| b.id == id)
    }
    fn grenze(&self, dach: &str, g: Grenze) -> Option<f64> {
        self.vorgabe(dach)?.wert(g).map(|w| w.wert)
    }
    /// Lage eines Anschlagpunkts mit dieser Kennung.
    fn punkt(&self, id: &str) -> Option<Pt> {
        match &self.bauteil(id)?.lage {
            Lage::Anschlagpunkt { ort } => Some(ort.ort),
            _ => None,
        }
    }
    /// Prüft die Angaben für sich. Passt ein Bauteil nicht mehr zum Dach,
    /// blockiert das kein Projekt. Es erscheint als Befund der Auswertung.
    pub fn pruefe(&self) -> R<()> {
        if self.vorgaben.len() > 32 || self.bauteile.len() > BAUTEILE_MAX {
            return Err(format!("Höchstens {BAUTEILE_MAX} Bauteile zur Dachsicherheit je Projekt."));
        }
        let mut daecher = BTreeSet::new();
        for v in &self.vorgaben {
            v.pruefe()?;
            if !daecher.insert(&v.dach) {
                return Err("Grenzwerte sind für ein Dach doppelt vorhanden.".into());
            }
        }
        let mut ids = BTreeSet::new();
        for b in &self.bauteile {
            b.pruefe()?;
            if !ids.insert(&b.id) {
                return Err(format!("{} · Die Kennung ist doppelt.", b.name));
            }
            if let Lage::Seilsystem { punkte } = &b.lage {
                for p in punkte {
                    let ok = self
                        .bauteil(p)
                        .is_some_and(|x| x.dach == b.dach && matches!(x.lage, Lage::Anschlagpunkt { .. }));
                    if !ok {
                        return Err(format!("{} · Ein Anschlagpunkt des Seilsystems fehlt auf diesem Dach.", b.name));
                    }
                }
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
    let gut = (1..=80).contains(&id.len()) && id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-');
    if gut {
        Ok(())
    } else {
        Err(format!("{was} · Die Kennung ist ungültig."))
    }
}
fn bereich(v: f64, min: f64, max: f64, was: &str, name: &str, einheit: &str) -> R<()> {
    if (min..=max).contains(&v) {
        Ok(())
    } else {
        Err(format!("{was} · {name} von {} bis {} {einheit} eingeben.", komma(min), komma(max)))
    }
}
/// Zahl in deutscher Schreibweise mit fester Stellenzahl.
fn zahl(v: f64, stellen: usize) -> String {
    let t = format!("{v:.stellen$}").replace('.', ",");
    // Gerundet null bleibt ohne Vorzeichen.
    match t.strip_prefix('-') {
        Some(r) if r.chars().all(|c| c == '0' || c == ',') => r.to_owned(),
        _ => t,
    }
}
/// Zahl ohne überflüssige Nachkommastellen.
fn komma(v: f64) -> String {
    v.to_string().replace('.', ",")
}
