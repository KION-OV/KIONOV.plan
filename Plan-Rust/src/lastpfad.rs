//! STR-01 · Tragachsen und Lastpfade.
//!
//! Das Modul leitet aus Dach, Decken, Balkenlagen, Trägern, Stützen, Wänden
//! und Gründung ab, welches Bauteil worauf aufliegt. Es verfolgt jeden Pfad
//! bis zur Gründung und nennt fehlende oder versetzte Auflager mit ihrem Ort.
//!
//! Ob eine Wand trägt, ist eine Eingabe mit Quelle und Stand. Ohne Angabe
//! bleibt die Wand ungeklärt und zählt nicht als Auflager. Das Modul prüft
//! nur Lage und Höhe. Es rechnet keine Lasten, bemisst nichts und ist kein
//! Standsicherheitsnachweis. Änderungen laufen ausschließlich über
//! [`Auftrag`].
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

mod achsen;
pub(crate) mod ansicht;
mod auflager;
mod auftrag;
mod bauteile;
mod dialog;
mod geometrie;
mod kontakt;
mod rechenstand;
#[cfg(test)]
mod tests;

pub(crate) use auftrag::Auftrag;
pub(crate) use dialog::Werkzeug;
pub(crate) use rechenstand::{auswerten, Auswertung};

type R<T> = Result<T, String>;

const MAX_ANGABEN: usize = 200_000;
/// Vorgabe des Programms, wie weit seitlich nach einem versetzten Auflager
/// gesucht wird. Sie entscheidet nur, ob ein Befund „versetzt“ oder „fehlt“
/// heißt. Aufliegen tut ein Bauteil auch innerhalb dieser Weite nicht.
pub(crate) const SUCHWEITE: f64 = 1.;
/// Steht in Fenster, Bericht und Laufprotokoll.
pub(crate) const VORBEHALT: &str =
    "Keine Bemessung und kein Standsicherheitsnachweis. Geprüft werden nur Lage und Höhe der Auflager.";

/// Belegte Aussage, ob eine Wand trägt.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Angabe {
    pub tragend: bool,
    /// Plan, Statik oder Untersuchung, aus der die Aussage stammt.
    pub quelle: String,
    /// Ausgabe, Revision oder Datum der Quelle.
    pub stand: String,
    /// Wandnummer beim Eintragen, falls es die Wand nicht mehr gibt.
    pub nummer: u32,
}
impl Angabe {
    fn pruefe(&self) -> R<()> {
        text(&self.quelle, 96, "Quelle")?;
        text(&self.stand, 64, "Stand der Quelle")
    }
    pub fn herkunft(&self) -> String {
        format!("{} · {}", self.quelle.trim(), self.stand.trim())
    }
    pub fn titel(&self) -> &'static str {
        if self.tragend {
            "tragend"
        } else {
            "nicht tragend"
        }
    }
}

/// Projektdaten zu den Lastpfaden. Auflager und Befunde stehen nicht hier,
/// sie werden aus dem Modell abgeleitet.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Lastpfade {
    /// Angaben nach dauerhaftem Wandschlüssel. Eine kopierte oder neue Wand
    /// hat einen eigenen Schlüssel und beginnt deshalb ungeklärt.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) angaben: BTreeMap<String, Angabe>,
    /// Suchweite in Metern, falls sie von [`SUCHWEITE`] abweicht.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) suchweite: Option<f64>,
    /// Pfade im Grundriss auch bei geschlossenem Fenster zeigen.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) sichtbar: bool,
}
impl Lastpfade {
    pub fn is_empty(&self) -> bool {
        self.angaben.is_empty() && self.suchweite.is_none() && !self.sichtbar
    }
    pub(crate) fn weite(&self) -> f64 {
        self.suchweite.unwrap_or(SUCHWEITE)
    }
    /// Prüfung beim Öffnen und nach jedem Auftrag.
    pub(crate) fn pruefe(&self) -> R<()> {
        if self.angaben.len() > MAX_ANGABEN {
            return Err("Zu viele Angaben zu tragenden Wänden im Projekt.".into());
        }
        for (k, a) in &self.angaben {
            if !k.starts_with("wand/") || k.len() > 96 {
                return Err("Eine Angabe zur Tragfunktion ohne gültige Wand.".into());
            }
            a.pruefe().map_err(|e| format!("Wand {}: {e}", a.nummer))?;
        }
        match self.suchweite {
            Some(w) if !w.is_finite() || !(0.05..=5.).contains(&w) => {
                Err("Die Suchweite liegt zwischen 0,05 und 5 m.".into())
            }
            _ => Ok(()),
        }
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

/// Dauerhafter Schlüssel einer Wand. Er überlebt Verschieben und Umordnen,
/// eine später gezeichnete Wand mit derselben Nummer bekommt einen anderen.
pub(crate) fn wandschluessel(book: &crate::detail::Book, id: u32) -> String {
    format!("wand/{}", book.identity.part("item", id))
}

/// Kurzer, stabiler Schlüssel für das Rechenmodell.
fn kurz(schluessel: &str) -> String {
    crate::rechnung::pruefsumme(&schluessel)[..16].to_string()
}

pub(crate) fn zahl(v: f64, stellen: usize) -> String {
    let t = format!("{v:.stellen$}").replace('.', ",");
    // Gerundete Null ohne Vorzeichen.
    match t.strip_prefix('-') {
        Some(rest) if rest.chars().all(|c| c == '0' || c == ',') => rest.into(),
        _ => t,
    }
}
