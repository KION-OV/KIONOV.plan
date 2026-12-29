//! BAA-01 · Bewegungsflächen für die Barrierefreiheit.
//!
//! Eine Bewegungsfläche ist ein Rechteck oder ein Kreis mit eingegebenem Maß.
//! Sie liegt an einer Tür, an einem Einrichtungsgegenstand oder frei im Raum.
//! Berechnet und verortet wird die Überschneidung mit Wänden, Türflügeln,
//! Möbeln, Sanitärobjekten und Stützen. Das geforderte Maß ist eine Eingabe
//! mit Quelle. Das Modul enthält keine Normwerte und trifft keine Aussage zur
//! Normerfüllung.
//!
//! Hand und Agent ändern den Plan ausschließlich über [`Auftrag`]. Gerechnet
//! wird im gemeinsamen Rechenstand (RECH-01).
use crate::kern::Pt;
use crate::oeffnung::Wandseite;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

mod ansicht;
mod auftrag;
#[cfg(test)]
mod bedientest;
mod bedienung;
mod breiten; // BAA-02
mod dialog;
mod fachauftrag; // KI-10
mod geometrie;
mod lage;
mod menue;
mod rechnung;
mod stufenlos; // BAA-03
#[cfg(test)]
mod stufentests;
#[cfg(test)]
mod tests;
mod umgebung;
pub(crate) mod wege; // BAA-02
mod wegedialog;
#[cfg(test)]
mod wegetests;

pub(crate) use auftrag::Auftrag;
pub(crate) use bedienung::Werkzeug;
pub(crate) use fachauftrag::FACHAUFTRAG;
// Hindernisse am Boden und Türöffnungen für die gemeinsame Wegsuche.
pub(crate) use geometrie::Art as Hindernisart;
// LAND-08 · Bewegungsflächen im Freien.
pub(crate) use geometrie::{auswerten, Hindernis, Koerper as Bewegungskoerper, Teil as Hindernisteil};
pub(crate) use umgebung::{durchgang, hindernisse};

type R<T> = Result<T, String>;

/// PLN-16: Geschoss und Lage einer Bewegungsfläche für den Badplan.
pub(crate) fn lage_von(doc: &crate::kern::Doc, book: &crate::detail::Book, f: &Bewegungsflaeche) -> R<(usize, Bewegungskoerper)> {
    lage::lage(doc, book, f)
}

/// Technische Eingabegrenzen in Metern. Sie fangen Tippfehler ab und sind
/// keine Anforderung.
pub(crate) const MASS: [f64; 2] = [0.05, 20.];
/// Größter Abstand zum Bezug in Metern.
const VERSATZ: f64 = 100.;
/// Größter Betrag einer Koordinate in Metern.
const LAGE: f64 = 1e6;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "art", deny_unknown_fields)]
pub enum Form {
    /// Breite quer, Tiefe in Richtung des Bezugs.
    Rechteck { breite: f64, tiefe: f64 },
    Kreis { durchmesser: f64 },
}
impl Form {
    /// Halbe Ausdehnung in Richtung des Bezugs.
    pub fn halbe_tiefe(self) -> f64 {
        match self {
            Self::Rechteck { tiefe, .. } => tiefe / 2.,
            Self::Kreis { durchmesser } => durchmesser / 2.,
        }
    }
    pub fn inhalt(self) -> f64 {
        match self {
            Self::Rechteck { breite, tiefe } => breite * tiefe,
            Self::Kreis { durchmesser } => std::f64::consts::PI * durchmesser * durchmesser / 4.,
        }
    }
    pub fn text(self) -> String {
        match self {
            Self::Rechteck { breite, tiefe } => {
                format!("{} × {} m", komma(breite, 2), komma(tiefe, 2))
            }
            Self::Kreis { durchmesser } => format!("Ø {} m", komma(durchmesser, 2)),
        }
    }
    fn pruefe(self) -> R<()> {
        let gut = |v: f64| v >= MASS[0] && v <= MASS[1];
        let ok = match self {
            Self::Rechteck { breite, tiefe } => gut(breite) && gut(tiefe),
            Self::Kreis { durchmesser } => gut(durchmesser),
        };
        if ok {
            Ok(())
        } else {
            Err(format!(
                "Das Maß der Bewegungsfläche zwischen {} m und {} m eingeben.",
                komma(MASS[0], 2),
                komma(MASS[1], 2)
            ))
        }
    }
}

/// Woher das geforderte Maß stammt, etwa Dokument und Ausgabe.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Quelle {
    pub beleg: String,
    pub stand: String,
}
impl Quelle {
    /// Beleg und Stand sind eingetragen. Ob sie zutreffen, prüft ein Mensch.
    pub fn belegt(&self) -> bool {
        !self.beleg.trim().is_empty() && !self.stand.trim().is_empty()
    }
}

/// Lage der Bewegungsfläche. `quer` läuft entlang der Bezugskante, `vor` ist
/// der Abstand zwischen Bezugskante und der ungedrehten Fläche.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "an", deny_unknown_fields)]
pub enum Bezug {
    Frei {
        mitte: Pt,
    },
    /// An der Wandfläche vor einer Tür. Die Seite gehört zur Wand. Wechselt
    /// die Öffnungsrichtung der Tür, bleibt die Bewegungsfläche liegen.
    Tuer {
        tuer: u32,
        seite: Wandseite,
        #[serde(default)]
        quer: f64,
        #[serde(default)]
        vor: f64,
    },
    /// An der Vorderkante eines Möbels oder Sanitärobjekts.
    Objekt {
        objekt: String,
        #[serde(default)]
        quer: f64,
        #[serde(default)]
        vor: f64,
    },
}

/// Alles, was Hand oder Agent eingeben.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Angaben {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    pub form: Form,
    pub bezug: Bezug,
    /// Drehung um die eigene Mitte in Grad gegenüber dem Bezug.
    #[serde(default)]
    pub drehung: f64,
    #[serde(default)]
    pub quelle: Quelle,
}
fn text_ok(t: &str, max: usize) -> bool {
    t.chars().count() <= max && !t.chars().any(char::is_control)
}
fn lage_ok(p: Pt) -> bool {
    [p.x, p.y].iter().all(|v| v.is_finite() && v.abs() <= LAGE)
}
impl Angaben {
    pub(crate) fn pruefe(&self) -> R<()> {
        self.form.pruefe()?;
        if !text_ok(&self.name, 80)
            || !text_ok(&self.quelle.beleg, 120)
            || !text_ok(&self.quelle.stand, 40)
        {
            return Err(
                "Name bis 80, Quelle bis 120 und Stand bis 40 Zeichen, jeweils einzeilig.".into(),
            );
        }
        if !self.drehung.is_finite() || self.drehung.abs() > 360. {
            return Err("Drehung zwischen −360° und 360° eingeben.".into());
        }
        match &self.bezug {
            Bezug::Frei { mitte } => {
                if !lage_ok(*mitte) {
                    return Err("Die Lage der Bewegungsfläche ist ungültig.".into());
                }
            }
            Bezug::Tuer { quer, vor, .. } | Bezug::Objekt { quer, vor, .. } => {
                if ![*quer, *vor]
                    .iter()
                    .all(|v| v.is_finite() && v.abs() <= VERSATZ)
                {
                    return Err(format!(
                        "Der Abstand zum Bezug darf höchstens {VERSATZ:.0} m betragen."
                    ));
                }
            }
        }
        if let Bezug::Objekt { objekt, .. } = &self.bezug {
            if objekt.trim().is_empty() || !text_ok(objekt, 96) {
                return Err("Kennung des Einrichtungsgegenstands prüfen.".into());
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bewegungsflaeche {
    pub id: u32,
    /// Beständige Geschosskennung wie bei Möbeln.
    pub geschoss: String,
    /// Eingaberevision. Jede Änderung an den Angaben zählt eins weiter.
    pub revision: u32,
    /// Mitte bei der letzten Bearbeitung. Fehlt der Bezug, bleibt die Fläche
    /// dort sichtbar.
    pub zuletzt: Pt,
    pub angaben: Angaben,
}
impl Bewegungsflaeche {
    pub fn kennung(&self) -> String {
        format!("BF-{:02}", self.id)
    }
    pub fn titel(&self) -> String {
        match self.angaben.name.trim() {
            "" => self.kennung(),
            n => format!("{} · {n}", self.kennung()),
        }
    }
    /// Geschossindex. `None`, wenn es das Geschoss nicht mehr gibt.
    pub(crate) fn ix(&self, book: &crate::detail::Book) -> Option<usize> {
        (0..umgebung::ebenen(book)).find(|i| book.identity.part("storey", i) == self.geschoss)
    }
}

/// Alle Bewegungsflächen des Projekts.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bewegungsflaechen {
    pub(crate) liste: BTreeMap<u32, Bewegungsflaeche>,
    /// BAA-02, BAA-03 · Grenzwerte, Eingänge, Räume, Rampen und Aufzüge.
    #[serde(default, skip_serializing_if = "wege::Wege::is_empty")]
    pub(crate) wege: wege::Wege,
}
impl Bewegungsflaechen {
    pub fn is_empty(&self) -> bool {
        self.liste.is_empty() && self.wege.is_empty()
    }
    pub(crate) fn naechste_id(&self) -> u32 {
        self.liste.keys().next_back().map_or(1, |k| k + 1)
    }
    /// Prüfung beim Laden. Ein fehlender Bezug ist zulässig und wird in der
    /// Ansicht als offen gezeigt, damit sich der Plan immer öffnen lässt.
    pub(crate) fn pruefe(&self) -> R<()> {
        if self.liste.len() > 2000 {
            return Err("Höchstens 2000 Bewegungsflächen je Projekt.".into());
        }
        for (id, f) in &self.liste {
            if *id != f.id || *id == 0 || *id > 999_999 || f.revision == 0 {
                return Err(format!(
                    "Bewegungsfläche {id}: Kennung oder Eingaberevision prüfen."
                ));
            }
            if f.geschoss.trim().is_empty() || !text_ok(&f.geschoss, 128) || !lage_ok(f.zuletzt) {
                return Err(format!("{}: Geschoss oder Lage prüfen.", f.kennung()));
            }
            f.angaben
                .pruefe()
                .map_err(|e| format!("{}: {e}", f.kennung()))?;
        }
        self.wege.pruefe()
    }
}

/// Zahl mit Dezimalkomma, ohne „−0,00“ aus Rundung.
pub(crate) fn komma(v: f64, stellen: usize) -> String {
    let t = format!("{v:.stellen$}").replace('.', ",");
    match t.strip_prefix('-') {
        Some(rest) if rest.chars().all(|c| matches!(c, '0' | ',')) => rest.to_string(),
        _ => t,
    }
}
