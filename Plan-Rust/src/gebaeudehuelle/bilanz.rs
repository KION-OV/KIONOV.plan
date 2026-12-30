//! ENE-03 · Welche Wärmebrücken zählen.
//!
//! Ein Kennwert rechnet nur, wenn er belegt ist und zu den Flächenmaßen von
//! PLAN passt. Solange auch nur ein Anschluss keinen nutzbaren Kennwert hat,
//! gilt für die ganze Hülle der pauschale Zuschlag. Belegte Werte stehen dann
//! daneben und werden nicht addiert, sonst zählten sie doppelt. Sind alle
//! belegt, ersetzt ihre Summe den Zuschlag.
use super::anschluesse::Typ;
use super::{Bezug, Psi, Waermebruecken, ZUSCHLAG};

/// Zustand des Kennwerts eines Anschlusstyps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Kennwert<'a> {
    Nutzbar(&'a Psi),
    /// Belegt, aber für andere Flächenmaße. Bleibt offen.
    AndererBezug(&'a Psi),
    Offen,
}
impl<'a> Kennwert<'a> {
    pub fn von(t: &Typ, w: &'a Waermebruecken) -> Self {
        match w.kennwerte.get(&t.kennung) {
            Some(k) if k.bezug == Bezug::Plan || t.art.nur_oeffnung() => Self::Nutzbar(k),
            Some(k) => Self::AndererBezug(k),
            None => Self::Offen,
        }
    }
    pub fn psi(self) -> Option<f64> {
        match self {
            Self::Nutzbar(k) => Some(k.wert),
            _ => None,
        }
    }
}

/// Pauschaler Zuschlag mit Herkunft.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Zuschlag {
    pub wert: f64,
    pub quelle: String,
    /// Startannahme von PLAN und keine Angabe im Projekt.
    pub annahme: bool,
}
impl Zuschlag {
    pub fn von(w: &Waermebruecken) -> Self {
        match &w.pauschale {
            Some(p) => {
                Self { wert: p.wert, quelle: format!("{} · Eingabe {}", p.quelle.text(), p.eingabe), annahme: false }
            }
            None => Self { wert: ZUSCHLAG.0, quelle: ZUSCHLAG.1.into(), annahme: true },
        }
    }
}

/// Entscheidung für das ganze Gebäude.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Ansatz {
    /// Alle Anschlüsse sind belegt, der Zuschlag entfällt.
    pub einzeln: bool,
    /// Typen ohne nutzbaren Kennwert.
    pub offen: usize,
    pub typen: usize,
    pub zuschlag: Zuschlag,
}
impl Ansatz {
    /// `luecken`: Der Geometriekern konnte nicht jede Stelle zuordnen. Dann
    /// fehlt womöglich eine Länge, und der Zuschlag bleibt.
    pub fn neu(typen: &[Typ], w: &Waermebruecken, luecken: bool) -> Self {
        let offen = typen.iter().filter(|t| Kennwert::von(t, w).psi().is_none()).count();
        Self { einzeln: offen == 0 && !typen.is_empty() && !luecken, offen, typen: typen.len(), zuschlag: Zuschlag::von(w) }
    }
}
