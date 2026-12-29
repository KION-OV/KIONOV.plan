//! ENE-02, ENE-03 · Hüllflächen und Wärmebrücken.
//!
//! ENE-02 bildet aus den thermischen Zonen jede Hüllfläche genau einmal, mit
//! Richtung, Neigung, Aufbau, U-Wert und angrenzendem Bereich. ENE-03 erkennt
//! die Anschlüsse dazwischen mit ihrer Länge und rechnet belegte Kennwerte ψ
//! ein. Flächen, Aufbauten und Anschlusslinien kommen unverändert aus der
//! Raumhülle und dem Geometriekern der Bibliothek. Eine Energiebilanz entsteht
//! hier nicht, dafür ist der gemeinsame Kern mit ENERGY und BUILDINGPHYSICS
//! vorgesehen.
//!
//! Gespeichert werden nur Kennwerte ψ je Anschlusstyp und ein eigener
//! pauschaler Zuschlag. Änderungen laufen ausschließlich über [`Auftrag`].
use crate::heizlast::Quelle;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub(crate) mod anschluesse;
mod auftrag;
pub(crate) mod bilanz;
mod fachauftrag;
mod fenster;
mod flaechen;
mod hintergrund;
mod rechnen;
pub(crate) mod stand;
mod uebergabe;
#[cfg(test)]
mod bedientest;
#[cfg(test)]
mod tests;

pub(crate) use auftrag::Auftrag;
pub(crate) use fachauftrag::FACHAUFTRAG;
pub(crate) use fenster::Werkzeug;

type R<T> = Result<T, String>;

const MAX_TYPEN: usize = 5000;
/// Steht unter jeder Darstellung.
pub(crate) const HINWEIS: &str = "Entwurf aus dem Modell, kein Energie- oder Wärmebrückennachweis. Wände zählen im Achsmaß mit lichter Höhe, Decken und Böden mit lichter Raumfläche.";
/// Zuschlag je m² Hüllfläche, solange Kennwerte fehlen. Bis zu einer eigenen
/// Angabe ist er eine Annahme und steht überall als solche da.
pub(crate) const ZUSCHLAG: (f64, &str) =
    (0.10, "Startannahme nach EnEV, Anlage 1 Nr. 2.5, für Gebäude ohne Nachweis. Die EnEV ist seit 2020 außer Kraft");

/// Auf welche Maße der Flächen sich ein Kennwert ψ bezieht. Ein Wert gilt nur
/// zusammen mit Flächen in denselben Maßen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Bezug {
    /// Wände im Achsmaß mit lichter Höhe, Decken und Böden licht, wie in PLAN
    /// und BUILDINGPHYSICS.
    Plan,
    Innenmass,
    Aussenmass,
}
impl Bezug {
    pub const ALLE: &'static [Self] = &[Self::Plan, Self::Innenmass, Self::Aussenmass];
    pub fn titel(self) -> &'static str {
        match self {
            Self::Plan => "Flächenmaße von PLAN",
            Self::Innenmass => "Innenmaß",
            Self::Aussenmass => "Außenmaß",
        }
    }
}

/// Kennwert ψ eines Anschlusstyps in W/(m·K).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Psi {
    /// Bezeichnung des Anschlusses bei der Eingabe.
    pub titel: String,
    pub wert: f64,
    pub bezug: Bezug,
    pub quelle: Quelle,
    pub eingabe: u32,
}
impl Psi {
    pub fn stand(&self) -> String {
        format!("{} · {} · Eingabe {}", self.quelle.text(), self.bezug.titel(), self.eingabe)
    }
}
/// Eigener pauschaler Zuschlag in W/(m²K).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Pauschale {
    pub wert: f64,
    pub quelle: Quelle,
    pub eingabe: u32,
}

fn null(v: &u32) -> bool {
    *v == 0
}

/// Eingaben zu Wärmebrücken im Projekt.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Waermebruecken {
    /// Fortlaufende Eingaberevision.
    #[serde(skip_serializing_if = "null")]
    pub(crate) eingabe: u32,
    /// Kennwerte je Anschlusstyp. Der Schlüssel ändert sich mit dem Aufbau der
    /// beteiligten Bauteile. Ein Wert gilt so nie für einen anderen Anschluss.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) kennwerte: BTreeMap<String, Psi>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) pauschale: Option<Pauschale>,
}
impl Waermebruecken {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
    fn naechste(&mut self) -> R<u32> {
        self.eingabe = self.eingabe.checked_add(1).ok_or("Keine freie Eingaberevision mehr.")?;
        Ok(self.eingabe)
    }
    /// Prüfung beim Öffnen und nach jedem Auftrag, unabhängig vom Grundriss.
    pub(crate) fn pruefe(&self) -> R<()> {
        let ort = |e: String| format!("Wärmebrücken · {e}");
        if self.kennwerte.len() > MAX_TYPEN {
            return Err(ort("Zu viele Kennwerte.".into()));
        }
        let revision = |n: u32| {
            if n == 0 || n > self.eingabe {
                Err(ort("Die Eingaberevision ist ungültig.".into()))
            } else {
                Ok(())
            }
        };
        for (typ, k) in &self.kennwerte {
            let titel = k.titel.chars().count();
            if typ.is_empty() || typ.len() > 40 || !typ.chars().all(|c| c.is_ascii_alphanumeric()) {
                return Err(ort("Der Bezug eines Kennwerts ist ungültig.".into()));
            }
            if !(1..=300).contains(&titel) || k.titel.chars().any(char::is_control) {
                return Err(ort("Die Bezeichnung eines Anschlusses fehlt.".into()));
            }
            psi_ok(k.wert).map_err(ort)?;
            k.quelle.pruefe().map_err(ort)?;
            revision(k.eingabe)?;
        }
        if let Some(p) = &self.pauschale {
            zuschlag_ok(p.wert).map_err(ort)?;
            p.quelle.pruefe().map_err(ort)?;
            revision(p.eingabe)?;
        }
        Ok(())
    }
}

/// Die Grenzen fangen nur Tippfehler ab. An Außenecken ist ψ oft negativ.
fn psi_ok(wert: f64) -> R<()> {
    if (-2. ..=5.).contains(&wert) {
        Ok(())
    } else {
        Err("Den Kennwert ψ von −2 bis 5 W/(m·K) eingeben.".into())
    }
}
fn zuschlag_ok(wert: f64) -> R<()> {
    if (0. ..=1.).contains(&wert) {
        Ok(())
    } else {
        Err("Den pauschalen Zuschlag von 0 bis 1 W/(m²K) eingeben.".into())
    }
}
