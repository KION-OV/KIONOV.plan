//! Findet heraus, was sich bewegt, wenn ein Stabmodell kein Gleichgewicht hat.
//!
//! Derselbe Löser rechnet das Modell noch einmal mit sehr weichen Federn an
//! allen Knoten. Was sich dabei weit verschiebt, hält sonst niemand.
use super::{rechnung::abstand, Modell};
use crate::{
    fem,
    plan::Plan,
    system::{Lager, Last, System},
};
use std::{collections::BTreeSet, sync::atomic::AtomicBool};

/// Weg in mm unter 1 kN gegen eine Feder von 1 kN/m. Ein freier Knoten kommt
/// auf rund 1000 mm, ein gehaltener auf Bruchteile davon.
const FREI: f64 = 50.;
const RICHTUNG: [&str; 3] = ["X", "Y", "Z"];

#[derive(Clone, Debug, PartialEq)]
pub struct Beweglich {
    /// Kennungen der Bauteile, die sich bewegen.
    pub bauteile: Vec<String>,
    /// Bewegung in X, Y und Z.
    pub richtung: [bool; 3],
    pub text: String,
    pub rat: String,
}

pub(super) fn suchen(m: &Modell, s: &System, stop: &AtomicBool) -> Option<Beweglich> {
    let mut s = s.clone();
    s.kombinationen.clear();
    s.lasten.clear();
    let mut orte: Vec<(fem::Punkt, String)> = vec![];
    for t in &m.staebe {
        for ort in [t.von, t.bis] {
            if orte.iter().all(|(o, _)| abstand(*o, ort) > 1e-6) {
                orte.push((ort, t.id.clone()));
            }
        }
    }
    for (ort, id) in &orte {
        let nr = s.lager.iter().position(|l| abstand(l.ort, *ort) < 1e-6).unwrap_or_else(|| {
            s.lager.push(Lager { ort: *ort, ..Default::default() });
            s.lager.len() - 1
        });
        let l = &mut s.lager[nr];
        for j in 0..6 {
            if !l.fix[j] {
                l.feder[j] = l.feder[j].max(1.);
            }
        }
        for (j, fall) in RICHTUNG.iter().enumerate() {
            s.lasten.push(Last {
                fall: (*fall).into(),
                id: id.clone(),
                v: std::array::from_fn(|i| if i == j { 1. } else { 0. }),
                punkt: Some(*ort),
                ..Default::default()
            });
        }
    }
    let netz = s.netz(&Plan::neu()).ok()?;
    let lauf = fem::mit_abbruch(&netz, false, stop).ok()?;
    let weg = |ort: fem::Punkt, j: usize| {
        let k = netz.punkte.iter().position(|p| abstand(*p, ort) < 1e-6);
        let f = netz.faelle.iter().position(|f| f == RICHTUNG[j]);
        k.zip(f).map_or(0., |(k, f)| lauf.faelle[f].u[k][j].abs())
    };
    let (mut richtung, mut seitlich) = ([false; 3], [false; 3]);
    let (mut kippt, mut weicht) = (BTreeSet::new(), BTreeSet::new());
    for t in &m.staebe {
        let r: [bool; 3] = std::array::from_fn(|j| [t.von, t.bis].iter().any(|o| weg(*o, j) > FREI));
        (0..3).for_each(|j| richtung[j] |= r[j]);
        if r[2] {
            kippt.insert(t.bauteil.clone());
        } else if r[0] || r[1] {
            (0..2).for_each(|j| seitlich[j] |= r[j]);
            weicht.insert(t.bauteil.clone());
        }
    }
    weicht.retain(|t| !kippt.contains(t));
    let (mut text, mut rat) = (vec![], vec![]);
    if !kippt.is_empty() {
        let kann = if kippt.len() == 1 { "ist nicht ausreichend gelagert und kippt" } else { "sind nicht ausreichend gelagert und kippen" };
        text.push(format!("{} {kann}.", namen(m, &kippt)));
        rat.push("Ein zweites Auflager setzen oder das vorhandene biegesteif anschließen.");
    }
    if !weicht.is_empty() {
        let kann = if weicht.len() == 1 { "kann" } else { "können" };
        let wohin = match seitlich {
            [true, false, _] => "in X-Richtung",
            [false, true, _] => "in Y-Richtung",
            _ => "in X- und Y-Richtung",
        };
        text.push(format!("{} {kann} waagrecht {wohin} ausweichen.", namen(m, &weicht)));
        rat.push("Stützenfüße einspannen, Ecken biegesteif anschließen oder die Decke als Halterung angeben.");
    }
    let bauteile: Vec<String> = kippt.into_iter().chain(weicht).collect();
    (!bauteile.is_empty()).then(|| Beweglich {
        bauteile,
        richtung,
        text: text.join(" "),
        rat: rat.join(" "),
    })
}
/// Höchstens vier Namen, danach die Anzahl der übrigen.
fn namen(m: &Modell, tokens: &BTreeSet<String>) -> String {
    let mut n: Vec<String> = tokens.iter().take(4).map(|t| m.titel(t).to_owned()).collect();
    if tokens.len() > 4 {
        n.push(format!("{} weitere", tokens.len() - 4));
    }
    match n.pop() {
        Some(letzter) if !n.is_empty() => format!("{} und {letzter}", n.join(", ")),
        Some(einer) => einer,
        None => String::new(),
    }
}
