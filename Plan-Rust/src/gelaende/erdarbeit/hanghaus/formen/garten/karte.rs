//! REG-04 · Freianlagen aus LAND-09 als einfache Linien für die Karte im
//! Bereich „Grundstück“. Formen und Zustände wie im Lageplan des Geländes.
use super::*;

/// Ein Linienzug in Plankoordinaten.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Kartenzug {
    pub punkte: Vec<Pt>,
    /// Rasen, Pflanzung und Bäume.
    pub gruen: bool,
    pub breite: f32,
    /// Bestand und Entfall sind gestrichelt.
    pub gestrichelt: bool,
}

fn kreis(m: Pt, r: f64) -> Vec<Pt> {
    (0..=48)
        .map(|i| {
            let (s, c) = (f64::from(i) * std::f64::consts::TAU / 48.).sin_cos();
            m + Pt::new(c, s) * r
        })
        .collect()
}
fn geschlossen(ring: &[Pt]) -> Vec<Pt> {
    ring.iter().chain(ring.first()).copied().collect()
}

impl Site {
    /// Alle Freianlagen. Leer, solange keine geplant sind.
    pub(crate) fn freianlagen(&self) -> Vec<Kartenzug> {
        let Some(g) = self.forms().garten else {
            return vec![];
        };
        let mut out = vec![];
        let mut zug = |punkte: Vec<Pt>, gruen: bool, breite: f32, z: Zustand| {
            let gestrichelt = z != Zustand::Planung;
            out.push(Kartenzug { punkte, gruen, breite, gestrichelt });
        };
        for f in &g.flaechen {
            let gruen = !matches!(f.art, Flaechenart::Terrasse | Flaechenart::Belag);
            zug(geschlossen(&f.ring), gruen, 1.7, f.zustand);
        }
        for l in &g.linien {
            let breite = if l.art == Linienart::Mauer { 3.4 } else { 2. };
            let (voll, tore) = l.zerlegt();
            for (a, b) in voll {
                zug(vec![a, b], false, breite, l.zustand);
            }
            // Der Torflügel steht offen.
            for (a, b) in tore {
                zug(vec![a, a + verkehr::rechts(b - a)], false, 1.2, l.zustand);
            }
        }
        for b in &g.baeume {
            zug(kreis(b.ort, 0.15), true, 2.5, Zustand::Planung);
            if let Some(k) = b.krone.as_ref().filter(|_| b.zustand != Zustand::Entfall) {
                zug(kreis(b.ort, k.wert / 2.), true, 1.4, b.zustand);
            }
        }
        for d in &g.dinge {
            zug(geschlossen(&d.ecken()), false, 1.8, d.zustand);
        }
        out
    }
}
