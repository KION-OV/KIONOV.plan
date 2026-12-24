//! Fachliche Zuordnung bleibt vom sichtbaren Geschoss unabhängig.
use crate::fem::Punkt;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Rolle {
    Tragend,
    Nichttragend,
    #[default]
    Offen,
    Ersetzt,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Quelle {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bim: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bezugsdach: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bim_faktor: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub oeffnungs_id: Option<u32>,
    pub linie: Option<[Punkt; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bogen: Option<crate::kurve::Bogen>,
    pub bereich: Option<[f64; 2]>,
    pub kontur: Vec<Punkt>,
    pub aussparungen: Vec<Vec<Punkt>>,
    pub material: Option<String>,
    pub e_gpa: Option<f64>,
    pub nu: Option<f64>,
    pub wichte: Option<f64>,
    pub bruestung_m: Option<f64>,
    pub exzentrizitaet_m: Option<Punkt>,
    pub anschluss: Option<String>,
    pub rolle: Rolle,
    pub annahmen: Vec<String>,
    pub lasten: Vec<Einwirkung>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Einwirkung {
    pub fall: String,
    pub richtung: Punkt,
    pub achsen: Achsen,
    pub betrag: Lastwert,
    pub eigengewicht: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Achsen {
    Global,
    Lokal,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Lastwert {
    PunktKn(f64),
    LinieKnM(f64),
    FlaecheKnM2(f64),
}
impl Quelle {
    pub fn meter(mut self, f: f64) -> Self {
        if let Some(b) = &mut self.bogen {
            b.kontrolle = b.kontrolle.map(|x| x * f);
        }
        for v in self
            .linie
            .iter_mut()
            .flatten()
            .chain(&mut self.kontur)
            .chain(self.aussparungen.iter_mut().flatten())
            .flatten()
            .chain(self.bereich.iter_mut().flatten())
        {
            *v *= f;
        }
        self
    }
}
