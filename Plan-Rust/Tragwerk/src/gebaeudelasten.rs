//! EC1-Gebäudehülle mit Laststellungen, revisionsgebundenen Einwirkungen und FEM-Transfer.
use crate::{
    bilanz::Rolle,
    fem::Punkt,
    lastmodelle::{Profil, Schnee, Verwehung},
    plan::Plan,
    system::{kreuz, minus, Körper, System, R},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

mod geometrie;
mod schnee;
mod sicht;
mod uebergabe;
mod wind;
use geometrie::{Dach, Haus, Kanal, Schnitt, Typ, XY};
pub(crate) use wind::dach::Dachwind; // LIVE-06

const EPS: f64 = 1e-7;
const LATTE: &str = "Gebäudeklima EN 1991";
const DE_S: &str = "DIN EN 1991-1-3:2010-12 + A1:2015-12 + DIN EN 1991-1-3/NA:2019-04";
const DE_W: &str = "DIN EN 1991-1-4:2010-12 + DIN EN 1991-1-4/NA:2024-08";
const AT_S: &str = "ÖNORM EN 1991-1-3:2023-04-01 + ÖNORM B 1991-1-3:2022-05-15";
const AT_W: &str = "ÖNORM EN 1991-1-4:2011-05-15 + ÖNORM B 1991-1-4:2023-04-01";
fn quelle(land: &str, wind: bool) -> R<&'static str> {
    match (land, wind) {
        ("DE", false) => Ok(DE_S),
        ("DE", true) => Ok(DE_W),
        ("AT", false) => Ok(AT_S),
        ("AT", true) => Ok(AT_W),
        _ => Err("Nur DE oder AT in der ersten Eurocode-Generation.".into()),
    }
}
fn fordern(ok: bool, text: impl Into<String>) -> R<()> {
    if ok {
        Ok(())
    } else {
        Err(text.into())
    }
}
fn zahl(x: Option<f64>, was: &str, a: f64, b: f64) -> R<f64> {
    x.filter(|x| (a..=b).contains(x))
        .ok_or_else(|| format!("{was} im Bereich {a} bis {b} angeben."))
}
fn positiv(x: Option<f64>, was: &str) -> R<f64> {
    zahl(x, was, 1e-8, 1e4)
}
fn beleg(s: &str, land: &str, name: &str) -> R<()> {
    let t = s.to_uppercase();
    fordern(
        s.trim().chars().count() >= 5
            && s.len() <= 1500
            && !s.chars().any(char::is_control)
            && !t.contains(if land == "DE" { "ÖNORM" } else { "DIN EN" })
            && !t.contains(" · EW1="),
        format!("{name} für {land} mit Abschnitt oder nachvollziehbarer Fundstelle angeben."),
    )
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Faktoren {
    pub gamma: Option<f64>,
    pub equ: Option<f64>,
    pub psi: [Option<f64>; 3],
    pub abschnitt: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Eingabe {
    land: String,
    region: String,
    ort: String,
    standort: String,
    hoehe: Option<f64>,
    boden: Option<f64>,
    datum: String,
    rc: u8,
    geltung: String,
    quelle_plan: String,
    kraftweg: String,
    grenzen: String,
    kontrolliert: bool,
    daecher: Vec<Dach>,
    schnee: Option<schnee::Daten>,
    wind: Option<wind::Daten>,
}
impl Eingabe {
    /// LIVE-02 · Schnee auf einem flachen Dach in kN/m² mit seinem Beleg.
    /// Formbeiwert 0,8 bis 30° nach EN 1991-1-3 Tabelle 5.2, ohne Verwehung.
    pub(crate) fn flachdachschnee(&self) -> Option<(f64, String)> {
        let w = self.schnee.as_ref()?;
        let (sk, ce, ct) = schnee::standort(self, w).ok()?;
        Some((0.8 * ce * ct * sk, w.beleg.clone()))
    }
    /// LIVE-06 · Belegter Winddruck mit seiner Quelle. Es gilt die ungünstigste
    /// Richtung, Profile vergleicht der Wert in 10 m Höhe.
    pub(crate) fn staudruck(&self) -> Option<(crate::ueberschlag::standort::Windansatz, String)> {
        use crate::ueberschlag::standort::Windansatz;
        let w = self.wind.as_ref()?;
        beleg(&w.beleg, &self.land, "Windstandort und Windprofil").ok()?;
        w.richtung
            .iter()
            .filter_map(|r| match (&r.profil, r.qp) {
                (Some(p), _) => Some(Windansatz::Profil(p.clone())),
                (None, q) => q.map(Windansatz::Wert),
            })
            .filter_map(|a| Some((a.druck(10.).ok()?, a)))
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, a)| (a, w.beleg.clone()))
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Paket {
    eingabe: Eingabe,
    aktiv: String,
    // Die Einwirkung bleibt im gemeinsamen Normansatz. Hier liegt nur ihr Prüfwert.
    erzeugt: BTreeMap<String, String>,
    bindung: String,
}

#[derive(Clone, Debug, Serialize)]
struct Bild {
    name: String,
    titel: String,
    ist_wind: bool,
    druck_max: f64,
    zonen: Vec<Feld>,
    /// Fassadenfläche je Dach ohne tragende Wand in m².
    luecken: BTreeMap<String, f64>,
    rechenweg: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
struct Feld {
    dach: String,
    bereich: String,
    bezug: String,
    // Quad in Umlaufrichtung. Druckwerte links/rechts linear in Richtung 0→1.
    ecken: [Punkt; 4],
    werte: [f64; 2],
    richtung: Punkt,
    transfer: Kanal,
    aussen: Option<wind::Druck>,
    // Tatsächliche Dachfläche für Wind, horizontale Projektionsfläche für Schnee.
    flaeche: f64,
}
impl Bild {
    fn neu(name: String, titel: String, ist_wind: bool) -> Self {
        Self {
            name,
            titel,
            ist_wind,
            druck_max: 0.,
            zonen: vec![],
            luecken: BTreeMap::new(),
            rechenweg: vec![],
        }
    }
    fn ergaenzen(&mut self, mut feld: Feld) -> R<()> {
        let [a, b, c, d] = feld.ecken;
        let fl = |p: Punkt| {
            if self.ist_wind {
                crate::fem::norm(p)
            } else {
                p[2].abs()
            }
        };
        feld.flaeche =
            (fl(kreuz(minus(b, a), minus(c, a))) + fl(kreuz(minus(c, a), minus(d, a)))) / 2.;
        fordern(
            feld.flaeche.is_finite()
                && feld.flaeche > 1e-10
                && feld.werte.iter().all(|v| v.is_finite() && v.abs() <= 1e5)
                && self.zonen.len() < 12000,
            "Lastfläche, Druck oder Zahl der Zonen außerhalb der Rechengrenzen.",
        )?;
        for q in feld.werte {
            self.druck_max = self.druck_max.max(q.abs())
        }
        self.zonen.push(feld);
        Ok(())
    }
}
