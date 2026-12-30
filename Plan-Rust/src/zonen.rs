//! ENE-01, KUE-01 · Thermische Zonen für Energie, Heizung und Kühlung.
//!
//! Eine Zone fasst Räume mit gleicher Konditionierung zusammen. Es gibt genau
//! ein Zonenmodell. Räume bleiben im Raumbuch, Flächen und Aufbauten in der
//! Raumhülle, Heizsollwerte und die Angabe „unbeheizt“ je Raum in der Heizlast,
//! Luftmengen in der Lüftung. Hier stehen nur die Zuordnung, die
//! Konditionierung, Kühlsollwerte und innere Lasten.
//!
//! Ohne gespeicherte Zonen zeigt PLAN einen Vorschlag aus Räumen, Nutzung und
//! Sollwerten. Er ändert nichts, bis ihn jemand übernimmt. Änderungen laufen
//! ausschließlich über [`Auftrag`]. Ausgewertet wird in [`stand`], die Übergabe
//! an einen Energiekern steht in [`uebergabe`]. Gerechnet werden nur Summen,
//! kein Wärmestrom und kein Bedarf.
use crate::heizlast::{Groesse, Kennwert, Quelle};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

mod ansicht;
mod auftrag;
mod fachauftrag;
mod fenster;
mod hintergrund;
mod nachfuehren;
pub(crate) mod pruefhaus;
mod rechnen;
pub(crate) mod stand;
pub(crate) mod uebergabe;
mod vorschlag;
#[cfg(test)]
mod bedientest;
#[cfg(test)]
mod tests;

pub(crate) use auftrag::Auftrag;
pub(crate) use fachauftrag::FACHAUFTRAG;
pub(crate) use fenster::{Werkzeug, Wertfeld};
pub(crate) use nachfuehren::nachfuehren;

type R<T> = Result<T, String>;

const MAX_ZONEN: usize = 5000;
const MAX_RAEUME: usize = 20_000;
/// Obergrenze einer inneren Last in W gegen Tippfehler.
const MAX_LAST: f64 = 1.0e7;
/// Steht unter jeder Darstellung der Zonen.
pub(crate) const HINWEIS: &str = "Entwurf aus dem Modell. Flächen, Lasten und Luftmengen sind Summen, kein Energie- oder Kühllastnachweis.";

/// Zahl mit Dezimalkomma, ohne „−0,00“.
pub(crate) fn zahl(v: f64, stellen: usize) -> String {
    let v = if v.abs() < 0.5 * 10_f64.powi(-(stellen as i32)) { 0. } else { v };
    format!("{v:.stellen$}").replace('.', ",").replace('-', "−")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Konditionierung {
    Unbeheizt,
    Beheizt,
    BeheiztGekuehlt,
    Gekuehlt,
}
impl Konditionierung {
    pub const ALLE: &'static [Self] = &[Self::Beheizt, Self::BeheiztGekuehlt, Self::Gekuehlt, Self::Unbeheizt];
    pub fn titel(self) -> &'static str {
        match self {
            Self::Unbeheizt => "Unbeheizt",
            Self::Beheizt => "Beheizt",
            Self::BeheiztGekuehlt => "Beheizt und gekühlt",
            Self::Gekuehlt => "Nur gekühlt",
        }
    }
    pub fn beheizt(self) -> bool {
        matches!(self, Self::Beheizt|Self::BeheiztGekuehlt)
    }
    pub fn gekuehlt(self) -> bool {
        matches!(self, Self::Gekuehlt|Self::BeheiztGekuehlt)
    }
}

/// Gespeicherte Zone.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Zone {
    pub id: u32,
    pub name: String,
    pub konditionierung: Konditionierung,
    /// Raumtemperatur bei Kühlung in °C. Ohne Angabe offen. Den Heizsollwert
    /// führt die Heizlast je Raum.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kuehlsoll: Option<Kennwert>,
    /// Raumschlüssel und letzte bekannte Bezeichnung. Fehlt der Raum später,
    /// bleibt der Eintrag stehen und wird genannt.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub raeume: BTreeMap<String, String>,
}
impl Zone {
    /// Dauerhafte Kennung. Eine gelöschte Kennung kommt nicht wieder.
    pub fn kennung(&self) -> String {
        kennung(self.id)
    }
}
pub(crate) fn kennung(id: u32) -> String {
    format!("TZ-{id:02}")
}

/// Innere Last eines Raums in W. Sie gehört zum Raum und nicht zur Zone. Ein
/// Raum behält sie deshalb beim Wechsel der Zone, doppelt zählt sie nie.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Innenlast {
    /// Bezeichnung des Raums bei der Eingabe.
    pub name: String,
    pub last: Kennwert,
}

fn null(v: &u32) -> bool {
    *v == 0
}

/// Alle thermischen Zonen des Projekts.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Zonen {
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) liste: BTreeMap<u32, Zone>,
    /// Höchste je vergebene Kennung.
    #[serde(skip_serializing_if = "null")]
    pub(crate) vergeben: u32,
    /// Fortlaufende Eingaberevision der belegten Werte.
    #[serde(skip_serializing_if = "null")]
    pub(crate) eingabe: u32,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) lasten: BTreeMap<String, Innenlast>,
    /// Farben im Plan auch ohne offenes Fenster.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) sichtbar: bool,
}
impl Zonen {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
    pub(crate) fn zone_von(&self, raum: &str) -> Option<&Zone> {
        self.liste.values().find(|z| z.raeume.contains_key(raum))
    }
    /// Räume, die ausdrücklich in einer beheizten Zone liegen. Das geht im
    /// Überschlag der Vermutung aus dem Raumnamen vor.
    pub(crate) fn beheizte_raeume(&self) -> BTreeSet<&str> {
        let beheizt = self.liste.values().filter(|z| z.konditionierung.beheizt());
        beheizt.flat_map(|z| z.raeume.keys()).map(String::as_str).collect()
    }
    /// Neue Eingaberevision für einen belegten Wert.
    fn kennwert(&mut self, g: Option<Groesse>, wert: f64, quelle: &Quelle) -> R<Kennwert> {
        match g {
            Some(g) => g.pruefe(wert)?,
            None => last_ok(wert)?,
        }
        quelle.pruefe()?;
        self.eingabe = self.eingabe.checked_add(1).ok_or("Keine freie Eingaberevision mehr.")?;
        Ok(Kennwert { wert, quelle: quelle.clone(), eingabe: self.eingabe })
    }
    /// Prüfung beim Öffnen und nach jedem Auftrag. Unabhängig vom Grundriss:
    /// Eine Wandänderung löscht keine Zone.
    pub(crate) fn pruefe(&self) -> R<()> {
        if self.liste.len() > MAX_ZONEN || self.lasten.len() > MAX_RAEUME {
            return Err("Thermische Zonen · Zu viele Zonen oder innere Lasten.".into());
        }
        let (mut raeume, mut namen) = (BTreeSet::new(), BTreeSet::new());
        for (id, z) in &self.liste {
            if *id == 0 || z.id != *id || *id > self.vergeben {
                return Err("Kennung einer thermischen Zone passt nicht.".into());
            }
            let wo = z.kennung();
            text_ok(&z.name, 60, "Der Name der Zone").map_err(|e| format!("{wo}: {e}"))?;
            if !namen.insert(z.name.to_lowercase()) {
                return Err(format!("Eine Zone „{}“ gibt es schon.", z.name));
            }
            for (key, name) in &z.raeume {
                if !schluessel_ok(key) || name.chars().count() > 200 {
                    return Err(format!("{wo}: Der Raumbezug ist ungültig."));
                }
                if !raeume.insert(key) {
                    return Err(format!("{wo}: Ein Raum gehört zu genau einer thermischen Zone."));
                }
            }
            if let Some(k) = &z.kuehlsoll {
                if !z.konditionierung.gekuehlt() {
                    return Err(format!("{wo}: Einen Kühlsollwert gibt es nur in einer gekühlten Zone."));
                }
                Groesse::Raumtemperatur.pruefe(k.wert).map_err(|e| format!("{wo}: {e}"))?;
                self.beleg(k).map_err(|e| format!("{wo}: {e}"))?;
            }
        }
        for (key, l) in &self.lasten {
            if !schluessel_ok(key) {
                return Err("Raumbezug einer inneren Last ist ungültig.".into());
            }
            let wo = |e: String| format!("Innere Last · {} · {e}", l.name);
            text_ok(&l.name, 200, "Raumname").map_err(wo)?;
            last_ok(l.last.wert).map_err(wo)?;
            self.beleg(&l.last).map_err(wo)?;
        }
        Ok(())
    }
    fn beleg(&self, k: &Kennwert) -> R<()> {
        if k.eingabe == 0 || k.eingabe > self.eingabe {
            return Err("Die Eingaberevision ist ungültig.".into());
        }
        k.quelle.pruefe()
    }
}

fn last_ok(wert: f64) -> R<()> {
    if (0. ..=MAX_LAST).contains(&wert) {
        Ok(())
    } else {
        Err("Innere Last ab 0 W als Zahl eingeben.".into())
    }
}
fn text_ok(t: &str, max: usize, was: &str) -> R<()> {
    if t.trim().is_empty() {
        return Err(format!("{was} fehlt."));
    }
    if t.trim() != t || t.chars().count() > max || t.chars().any(char::is_control) {
        return Err(format!("{was} hat höchstens {max} Zeichen ohne äußere Leerzeichen."));
    }
    Ok(())
}
fn schluessel_ok(k: &str) -> bool {
    !k.is_empty() && k.len() <= 32_768 && !k.chars().any(char::is_control)
}
