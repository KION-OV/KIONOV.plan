//! ENE-01, KUE-01 · Raumhülle für thermische Zonen.
//!
//! Dieselben Flächen wie in Heizlast und Überschlag, dazu drei Angaben, die
//! nur die Zonen brauchen: der Ort jeder offenen Stelle, der erdberührte Teil
//! der Außenwände und offene Treppen zwischen zwei Räumen. Gelände und
//! Geländehöhe kommen aus denselben Quellen wie bei der Kellerabdichtung.
use super::super::huelle::Model;
use super::*;
use crate::keller::stand::{felder, gelaendehoehen, summe, Feldloch};
use std::collections::BTreeSet;

/// Offene Stelle im Modell mit ihrem Ort.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Luecke {
    pub ix: usize,
    pub wand: Option<u32>,
    /// `None`, wenn die Meldung das ganze Modell betrifft.
    pub ort: Option<Pt>,
    pub grund: String,
    /// Kommt beim Zeichnen ständig vor. Der Überschlag rechnet darüber hinweg.
    pub vorlaeufig: bool,
}
/// Offene Treppe zwischen zwei Räumen übereinander. Dort liegt kein Bauteil.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Treppenauge {
    pub unten: usize,
    pub oben: usize,
    pub flaeche: f64,
}
pub(crate) struct Zonenbasis {
    pub huelle: Raumhuelle,
    /// Name ohne Geschoss und Nutzung je Raumschlüssel.
    pub raeume: BTreeMap<String, (String, String)>,
    /// Fußboden je Raum über Projekt-Null.
    pub fussboden: Vec<f64>,
    /// In der Analyse als unbeheizt gewählte Räume.
    pub unbeheizt: BTreeSet<String>,
    /// Außenwände, die in der Analyse als erdberührt gewählt sind.
    pub erdwaende: BTreeSet<String>,
    /// Woher die Geländehöhe stammt. `None`, wenn sie fehlt.
    pub gelaende: Option<String>,
    /// Warum ein vorhandenes Gelände nicht reicht.
    pub gelaende_fehler: Option<String>,
    /// Erdberührte Fläche ohne Öffnungen je Raum und Wandschlüssel.
    pub erde: BTreeMap<(usize, String), f64>,
    pub luecken: Vec<Luecke>,
    pub treppen: Vec<Treppenauge>,
}

impl Raumhuelle {
    pub(crate) fn fuer_zonen(doc: &Doc, book: &Book) -> Zonenbasis {
        let m = Model::from_plan(doc, book);
        let huelle = Self::aus(&m, (doc, book), &mut Some(vec![]));
        let raeume = (m.zones.iter())
            .map(|z| {
                let ebene = format!("{} · ", book.level_name(z.floor));
                let name = z.name.strip_prefix(&ebene).unwrap_or(&z.name);
                (z.id.clone(), (name.to_owned(), z.usage.clone()))
            })
            .collect();
        let rand = &m.shell.boundary;
        let erdwaende = (m.faces.iter())
            .filter(|f| f.to.is_none() && rand.buried.contains(&f.wall))
            .map(|f| wall(f.wall, true))
            .collect();
        let luecken = (m.gaps.iter())
            .map(|g| Luecke {
                ix: g.floor,
                wand: g.wall,
                ort: (g.position != Pt::default()).then_some(g.position),
                grund: g.reason.clone(),
                vorlaeufig: g.vorlaeufig(),
            })
            .collect();
        let mut out = Zonenbasis {
            raeume,
            fussboden: m.zones.iter().map(|z| z.z).collect(),
            unbeheizt: rand.unheated.iter().cloned().collect(),
            erdwaende,
            gelaende: None,
            gelaende_fehler: None,
            erde: BTreeMap::new(),
            luecken,
            treppen: treppen(&m, book),
            huelle,
        };
        out.gelaende_lesen(&m, book);
        out
    }
}
impl Zonenbasis {
    fn gelaende_lesen(&mut self, m: &Model, book: &Book) {
        let aussen: Vec<_> = m.faces.iter().filter(|f| f.to.is_none() && f.a.dist(f.b) > KLEIN).collect();
        // Das Gelände liegt an der Außenseite der Wand an.
        let kanten: Vec<(Pt, Pt)> = (aussen.iter())
            .map(|f| (f.a + f.outward * (f.thickness * 0.5), f.b + f.outward * (f.thickness * 0.5)))
            .collect();
        let mut befunde = Vec::new();
        let (herkunft, profile) = gelaendehoehen(book, &kanten, &mut befunde);
        self.gelaende = herkunft;
        self.gelaende_fehler = befunde.first().map(|b| b.text.clone());
        for (f, profil) in aussen.iter().zip(profile.unwrap_or_default()) {
            let laenge = f.a.dist(f.b);
            let u = (f.b - f.a) * (1. / laenge);
            let weg = |p: Pt| (p.x - f.a.x) * u.x + (p.y - f.a.y) * u.y;
            let unten = m.zones[f.from].z;
            let loecher: Vec<Feldloch> = (f.openings.iter())
                .map(|o| {
                    let (s, t) = (weg(o.a), weg(o.b));
                    let z = unten + o.sill;
                    Feldloch { s: [s.min(t), s.max(t)], z: [z, z + o.height] }
                })
                .collect();
            let flaeche = summe(&felder(&profil, unten, unten + f.gross / laenge, &loecher)).min(f.opaque);
            if flaeche > KLEIN {
                *self.erde.entry((f.from, wall(f.wall, true))).or_default() += flaeche;
            }
        }
    }
}

fn treppen(m: &Model, book: &Book) -> Vec<Treppenauge> {
    let mut out: Vec<Treppenauge> = Vec::new();
    let Some(h) = &book.house else { return out };
    for ix in 1..h.levels.len() {
        for loch in h.loecher(ix) {
            for (unten, u) in m.zones.iter().enumerate().filter(|(_, z)| z.floor + 1 == ix) {
                for (oben, o) in m.zones.iter().enumerate().filter(|(_, z)| z.floor == ix) {
                    let flaeche = room_cut(&u.contour, loch).min(room_cut(&o.contour, loch));
                    if flaeche <= KLEIN {
                        continue;
                    }
                    match out.iter_mut().find(|t| t.unten == unten && t.oben == oben) {
                        Some(t) => t.flaeche += flaeche,
                        None => out.push(Treppenauge { unten, oben, flaeche }),
                    }
                }
            }
        }
    }
    out
}
