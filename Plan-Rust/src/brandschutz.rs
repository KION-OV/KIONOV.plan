//! BRA-01 · Brandabschnitte.
//!
//! Ein Abschnitt ist eine Gruppe von Räumen über beliebig viele Geschosse. Die
//! Grenze wird nicht gezeichnet, sondern aus dem Modell abgeleitet: Wände und
//! Decken zwischen Räumen verschiedener Abschnitte, Türen und Fenster darin,
//! offene Stellen und Leitungen, die hindurchlaufen.
//!
//! Anforderung und vorhandener Feuerwiderstand sind Eingaben mit Quelle und
//! Stand. Ohne Beleg bleibt ein Bauteil ungeklärt. Das Modul vergleicht
//! Zahlen und nennt offene Stellen. Es trifft keine Aussage zur Zulässigkeit
//! und kennt keine Tabellenwerte. Änderungen laufen ausschließlich über
//! [`Auftrag`].
//!
//! BRA-02 ergänzt Baustoffverhalten, Rauchschutz und Selbstschluss, siehe
//! [`eigenschaften`], BRA-03 die Fluchtwege, siehe [`fluchtwege`], und BRA-04
//! die Abschottungen der Leitungsdurchgänge, siehe [`abschottung`].
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

mod abschottung;
mod abschottungsdialog;
pub(crate) mod ansicht;
mod auftrag;
mod dach; // BIM-47
mod dialog;
mod eigenschaften;
mod eigenschaftsdialog;
mod fluchtdialog;
mod fluchtrechnung;
pub(crate) mod fluchtwege;
pub(crate) mod formen; // BIM-34 rechnet mit denselben Flächen
mod grenze;
mod luecken;
mod rechenstand;
mod teile;
#[cfg(test)]
mod tests;
#[cfg(test)]
pub(crate) mod tisch;

pub(crate) use auftrag::{Auftrag, Belegart};
pub(crate) use dialog::Werkzeug;
pub(crate) use grenze::{ableiten, raeume, Raumteil};
pub(crate) use rechenstand::{auswerten, Auswertung};

type R<T> = Result<T, String>;

const MAX_ABSCHNITTE: usize = 512;
const MAX_ANGABEN: usize = 20_000;

/// Belegter Zahlenwert in Minuten. Die Klasse ist Freitext aus dem Beleg und
/// wird nicht ausgewertet.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Wert {
    pub minuten: f64,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub klasse: String,
    /// Dokument, Prüfzeugnis oder Konzept, aus dem der Wert stammt.
    pub quelle: String,
    /// Ausgabe, Revision oder Datum der Quelle.
    pub stand: String,
}
impl Wert {
    fn pruefe(&self) -> R<()> {
        if !self.minuten.is_finite() || self.minuten <= 0. || self.minuten > 1440. {
            return Err("Dauer in Minuten größer als 0 und höchstens 1440 angeben.".into());
        }
        text(&self.quelle, 96, "Quelle")?;
        text(&self.stand, 64, "Stand der Quelle")?;
        if self.klasse.chars().count() > 40 || self.klasse.chars().any(char::is_control) {
            return Err("Die Klasse hat höchstens 40 Zeichen.".into());
        }
        Ok(())
    }
    /// Quelle und Stand als Herkunft für das Laufprotokoll.
    pub fn herkunft(&self) -> String {
        format!("{} · {}", self.quelle.trim(), self.stand.trim())
    }
    pub fn anzeige(&self) -> String {
        let klasse = if self.klasse.trim().is_empty() {
            String::new()
        } else {
            format!("{} · ", self.klasse.trim())
        };
        format!("{klasse}{} min", ansicht::zahl(self.minuten, 0))
    }
}

/// Belege zu einem Bauteil der Abschnittsgrenze.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Angabe {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub anforderung: Option<Wert>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vorhanden: Option<Wert>,
}
impl Angabe {
    pub fn belegt(&self) -> bool {
        self.anforderung.is_some() && self.vorhanden.is_some()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Abschnitt {
    pub id: u32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Raumschlüssel und letzte bekannte Bezeichnung. Fehlt der Raum später,
    /// bleibt der Eintrag stehen und wird als Hinweis genannt.
    #[serde(default)]
    pub raeume: BTreeMap<String, String>,
}
impl Abschnitt {
    pub fn kennung(&self) -> String {
        format!("BA {}", self.id)
    }
    pub fn titel(&self) -> String {
        if self.name.trim().is_empty() {
            self.kennung()
        } else {
            format!("{} · {}", self.kennung(), self.name.trim())
        }
    }
}

/// Alle Brandabschnitte des Projekts samt Belegen.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Brandschutz {
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) abschnitte: BTreeMap<u32, Abschnitt>,
    /// Belege nach Bauteilschlüssel, etwa `wand/…` oder `oeffnung/…`.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) angaben: BTreeMap<String, Angabe>,
    /// BRA-02 · Baustoffverhalten, Rauchschutz und Selbstschluss je Bauteil.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) eigenschaften: eigenschaften::Merkmale,
    /// BRA-03 · Ausgänge, gesicherte Bereiche, Sperren und Grenzwerte.
    #[serde(skip_serializing_if = "fluchtwege::Fluchtwege::is_empty")]
    pub(crate) fluchtwege: fluchtwege::Fluchtwege,
    /// BRA-04 · Abschottungen mit Nachweis und Fachprüfung.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) schotts: abschottung::Schotts,
    /// Darstellung in Grundriss und Schnitt ausgeschaltet.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) verborgen: bool,
}
impl Brandschutz {
    pub fn is_empty(&self) -> bool {
        self.abschnitte.is_empty()
            && self.angaben.is_empty()
            && self.eigenschaften.is_empty()
            && self.fluchtwege.is_empty()
            && self.schotts.is_empty()
            && !self.verborgen
    }
    pub(crate) fn sichtbar(&self) -> bool {
        !self.verborgen && !self.abschnitte.is_empty()
    }
    pub(crate) fn naechste_id(&self) -> u32 {
        self.abschnitte.keys().next_back().map_or(1, |k| k + 1)
    }
    pub(crate) fn abschnitt_von(&self, raum: &str) -> Option<u32> {
        self.abschnitte
            .values()
            .find(|a| a.raeume.contains_key(raum))
            .map(|a| a.id)
    }
    /// Prüfung beim Öffnen und nach jedem Auftrag.
    pub(crate) fn pruefe(&self) -> R<()> {
        if self.abschnitte.len() > MAX_ABSCHNITTE
            || self.angaben.len() > MAX_ANGABEN
            || self.eigenschaften.len() > MAX_ANGABEN
        {
            return Err("Zu viele Brandabschnitte oder Belege im Projekt.".into());
        }
        let mut vergeben = BTreeSet::new();
        for (id, a) in &self.abschnitte {
            if *id == 0 || a.id != *id {
                return Err("Kennung eines Brandabschnitts passt nicht.".into());
            }
            if a.name.chars().count() > 60 || a.name.chars().any(char::is_control) {
                return Err(format!(
                    "{}: Der Name hat höchstens 60 Zeichen.",
                    a.kennung()
                ));
            }
            for raum in a.raeume.keys() {
                if raum.is_empty() || !vergeben.insert(raum) {
                    return Err(format!(
                        "{}: Ein Raum gehört zu genau einem Brandabschnitt.",
                        a.kennung()
                    ));
                }
            }
        }
        for (k, a) in &self.angaben {
            if k.trim().is_empty() || (a.anforderung.is_none() && a.vorhanden.is_none()) {
                return Err("Ein Beleg ohne Bauteil oder ohne Wert.".into());
            }
            for w in a.anforderung.iter().chain(&a.vorhanden) {
                w.pruefe().map_err(|e| format!("Beleg zu {k}: {e}"))?;
            }
        }
        for (k, angaben) in &self.eigenschaften {
            if k.trim().is_empty() || angaben.is_empty() || angaben.values().any(|a| a.is_empty()) {
                return Err("Eine Eigenschaft ohne Bauteil oder ohne Wert.".into());
            }
            for (m, a) in angaben {
                a.pruefe(*m)
                    .map_err(|e| format!("{} zu {k}: {e}", m.titel()))?;
            }
        }
        abschottung::pruefe(&self.schotts)?;
        self.fluchtwege.pruefe()
    }
}

fn text(t: &str, max: usize, was: &str) -> R<()> {
    if t.trim().is_empty() {
        return Err(format!("{was} angeben."));
    }
    if t.chars().count() > max || t.chars().any(char::is_control) {
        return Err(format!(
            "{was}: höchstens {max} Zeichen ohne Steuerzeichen."
        ));
    }
    Ok(())
}

/// Kurzer, stabiler Schlüssel für das Rechenmodell. Raumschlüssel können
/// länger sein als die dort zulässigen 192 Zeichen.
fn kurz(schluessel: &str) -> String {
    crate::rechnung::pruefsumme(&schluessel)[..16].to_string()
}
