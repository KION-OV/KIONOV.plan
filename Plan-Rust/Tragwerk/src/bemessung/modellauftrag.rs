//! STR-18 · Änderungsauftrag in der Form, die PLAN ausführen kann. Alle Längen
//! in Metern, Lage und Höhe im Koordinatensystem des PLAN-Modells.
use super::annahme::{Aenderung, Aenderungsauftrag, Fundament};
use crate::system::System;

#[derive(Clone, Debug, PartialEq)]
pub struct Modellauftrag {
    pub kennung: String,
    pub person: String,
    pub masse: Vec<Modellmass>,
    pub fundamente: Vec<Modellfundament>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Modellmass {
    /// Kennung des Bauteils, in PLAN und im Tragwerk dieselbe.
    pub bauteil: String,
    pub text: String,
    /// `None`, wenn sich der Wert nicht eindeutig lesen lässt.
    pub wert: Option<Modellwert>,
}
/// Jeweils der alte und der neue Wert.
#[derive(Clone, Debug, PartialEq)]
pub enum Modellwert {
    /// Dicke einer Fläche.
    Dicke([f64; 2]),
    /// Querschnittsmaß eines Stabs quer zur Höhe.
    Breite([f64; 2]),
    Hoehe([f64; 2]),
    Profil([String; 2]),
}
#[derive(Clone, Debug, PartialEq)]
pub struct Modellfundament {
    pub bauteil: String,
    pub kennung: String,
    pub text: String,
    /// „Einzelfundament“ oder „Streifenfundament“.
    pub art: String,
    /// Länge, Breite und Dicke in den Achsen des Fundaments.
    pub masse_m: [f64; 3],
    pub sohlenmitte_m: [f64; 3],
    pub winkel_grad: f64,
    pub bisher_m: Option<[f64; 3]>,
}
impl Aenderung {
    fn fuer_plan(&self, s: &System) -> Modellmass {
        Modellmass {
            bauteil: self.bauteil.clone(),
            text: self.text(),
            wert: self.wert(s),
        }
    }
}
impl Fundament {
    fn fuer_plan(&self) -> Modellfundament {
        Modellfundament {
            bauteil: self.bauteil.clone(),
            kennung: self.kennung.clone(),
            text: self.text(),
            art: self.art.clone(),
            masse_m: self.masse_m,
            sohlenmitte_m: self.sohlenmitte_m,
            winkel_grad: self.winkel_grad,
            bisher_m: self.bisher_m,
        }
    }
}
impl Aenderungsauftrag {
    pub(crate) fn fuer_plan(&self, s: &System) -> Modellauftrag {
        Modellauftrag {
            kennung: self.kennung.clone(),
            person: self.person.clone(),
            masse: self.aenderungen.iter().map(|x| x.fuer_plan(s)).collect(),
            fundamente: self.fundamente.iter().map(Fundament::fuer_plan).collect(),
        }
    }
}
