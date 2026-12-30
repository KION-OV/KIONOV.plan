//! STR-02 · Stabmodell aus Stützen und Trägern mit Lagern, Gelenken und Lasten.
//! STR-05 · Schnittgrößen, Verformung und Auflagerkräfte daraus.
//! Berichte: Plan-Rust/Test/STR-02 und Plan-Rust/Test/STR-05
//!
//! Hier entsteht nur das Modell. Gerechnet wird mit dem vorhandenen Löser aus
//! [`crate::fem`], bemessen mit den Fachmodulen des Überschlags. Die Lasten der
//! Decken und Dächer kommen aus dem Überschlag. Er enthält auch, was von den
//! Geschossen darüber auf die Decke kommt, deshalb steht jedes Geschoss für
//! sich. Das Ergebnis beruht auf Startannahmen und ist kein Nachweis.
use crate::{
    fem::Punkt,
    plan::Plan,
    ueberschlag::{Bauteilwert, Ergebnis, Stoff},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    sync::atomic::{AtomicBool, Ordering},
};

mod ableitung;
mod beweglich;
mod nachweis;
mod rechnung;
#[cfg(test)]
mod tests;

pub use beweglich::Beweglich;
pub use rechnung::{Schnitt, Station, Verlauf, Werte};

type P2 = [f64; 2];

/// Reihenfolge aller Ergebnisse.
pub const FAELLE: [&str; 4] = ["G", "Q", "G + Q", "1,35 G + 1,5 Q"];
/// Anteile von G und Q je Fall.
pub const FAKTOREN: [P2; 4] = [[1., 0.], [0., 1.], [1., 1.], crate::ueberschlag::GAMMA];
/// Fall ohne Teilsicherheit für Verformung und Auflagerkräfte.
pub const GEBRAUCH: usize = 2;
/// Fall mit Teilsicherheit für die Nachweise.
pub const TRAGFAEHIGKEIT: usize = 3;

/// Angaben des Projekts, die sich aus der Geometrie nicht ablesen lassen.
/// Kennungen sind die der Bauteile im Tragwerk, etwa `stuetze/1`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Angaben {
    /// Biegesteife Enden, sonst gelenkig. Beim Träger Anfang und Ende, bei der
    /// Stütze Fuß und Kopf.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub enden: BTreeMap<String, [bool; 2]>,
    /// Geschosse, deren Decke die Stützenköpfe in X oder Y nicht hält.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub frei: BTreeMap<usize, [bool; 2]>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub lasten: Vec<Zusatzlast>,
}
impl Angaben {
    pub fn is_empty(&self) -> bool {
        self.enden.is_empty() && self.frei.is_empty() && self.lasten.is_empty()
    }
}
/// Einzellast, die der Überschlag nicht kennt.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Zusatzlast {
    pub name: String,
    /// Stütze oder Träger.
    pub bauteil: String,
    /// Abstand vom Anfang des Trägers oder vom Fuß der Stütze in m.
    pub stelle: f64,
    /// Kraft in X, in Y und nach unten in kN.
    pub kraft: Punkt,
    pub veraenderlich: bool,
    pub quelle: String,
}

/// Gerader Stab zwischen zwei Knoten. Maße in m.
#[derive(Clone, Debug)]
pub struct Stab {
    pub id: String,
    /// Kennung und Name des Bauteils in PLAN.
    pub bauteil: String,
    pub titel: String,
    pub stuetze: bool,
    pub von: Punkt,
    pub bis: Punkt,
    /// Abstand des Stabanfangs vom Anfang des Bauteils.
    pub ab: f64,
    pub gelenke: [bool; 2],
    /// Breite und Höhe des gerechneten Querschnitts.
    pub masse: P2,
    pub stoff: Stoff,
    pub e_gpa: f64,
    g_gpa: Option<f64>,
    profil: Option<crate::stahlbau::Profil>,
    drehung: f64,
}
impl Stab {
    pub fn laenge(&self) -> f64 {
        crate::fem::norm(std::array::from_fn(|i| self.bis[i] - self.von[i]))
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lagerart {
    Fuss,
    Wand,
    /// Die Decke hält nur waagrecht.
    Decke,
    /// Verhindert nur das Verdrehen um die eigene Achse. Kräfte nimmt es
    /// nicht auf.
    Hilfe,
}
#[derive(Clone, Debug)]
pub struct Auflager {
    pub name: String,
    pub art: Lagerart,
    /// Wand, Stütze oder Decke, aus der das Auflager entsteht.
    pub bauteil: String,
    pub ort: Punkt,
    /// Gehaltene Wege in X, Y, Z und Drehungen um X, Y, Z.
    pub fix: [bool; 6],
    /// Federn in kN/m und kNm/rad.
    pub feder: [f64; 6],
}
/// Last auf einem Stab, global gerichtet, Z nach oben.
#[derive(Clone, Debug, PartialEq)]
pub struct Einwirkung {
    pub stab: String,
    pub veraenderlich: bool,
    /// Einzellast in kN an `punkt`, ohne Punkt Streckenlast in kN/m.
    pub wert: Punkt,
    pub punkt: Option<Punkt>,
    pub quelle: String,
}
#[derive(Clone, Debug)]
pub enum Zustand {
    Gerechnet(Box<Werte>),
    Beweglich(Beweglich),
    /// Warum es keine Rechnung gibt.
    Offen(String),
}
/// Bemessung mit den Schnittgrößen des Stabmodells.
#[derive(Clone, Debug)]
pub struct Nachweis {
    pub wert: Bauteilwert,
    /// Was darin nicht enthalten ist.
    pub hinweise: Vec<String>,
}
/// Zusammenhängende Stützen und Träger eines Geschosses.
#[derive(Clone, Debug)]
pub struct Modell {
    pub geschoss: usize,
    pub staebe: Vec<Stab>,
    pub lager: Vec<Auflager>,
    pub lasten: Vec<Einwirkung>,
    /// Auflager je Träger als Abstand vom Anfang in m.
    pub auflagerstellen: BTreeMap<String, Vec<f64>>,
    pub annahmen: Vec<String>,
    pub offen: Vec<String>,
    /// Prüfwert über Stäbe, Lager und Lasten. Gleicher Wert heißt gleiches
    /// Ergebnis, auch wenn sich das Projekt an anderer Stelle geändert hat.
    pub pruefwert: String,
    pub zustand: Zustand,
    /// Lasten von oben fehlen, weil eine Decke nicht gerechnet ist.
    last_fehlt: bool,
    /// Die Decke hält das Geschoss nicht in jeder Richtung.
    verschieblich: bool,
}
impl Modell {
    pub fn werte(&self) -> Option<&Werte> {
        match &self.zustand {
            Zustand::Gerechnet(w) => Some(w),
            _ => None,
        }
    }
    /// Kennungen der Bauteile, Stützen zuerst.
    pub fn bauteile(&self) -> Vec<&str> {
        let mut v: Vec<&str> = vec![];
        for s in self.staebe.iter().filter(|s| s.stuetze).chain(self.staebe.iter().filter(|s| !s.stuetze)) {
            if !v.contains(&s.bauteil.as_str()) {
                v.push(&s.bauteil);
            }
        }
        v
    }
    pub fn titel<'a>(&'a self, bauteil: &'a str) -> &'a str {
        self.staebe.iter().find(|s| s.bauteil == bauteil).map_or(bauteil, |s| &s.titel)
    }
}

/// Bildet und rechnet alle Stabmodelle, Geschoss für Geschoss von unten nach
/// oben. `u` ist der Überschlag desselben Stands. `Ok(None)` heißt abgebrochen.
pub fn rechnen(p: &Plan, u: &Ergebnis, a: &Angaben, stop: &AtomicBool) -> Result<Option<Vec<Modell>>, String> {
    let mut alle = vec![];
    for g in 0..p.geschosse.len().max(1) {
        for mut m in ableitung::bilden(p, u, a, g) {
            if stop.load(Ordering::Relaxed) {
                return Ok(None);
            }
            if !m.staebe.is_empty() {
                let zustand = rechnung::rechnen(&mut m, stop);
                if stop.load(Ordering::Relaxed) {
                    return Ok(None);
                }
                m.zustand = zustand;
                nachweis::ergaenzen(&mut m, p, u);
            }
            alle.push(m);
        }
    }
    Ok(Some(alle))
}
