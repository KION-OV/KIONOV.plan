//! BIM-24 · Lichtkuppel, Dachausstieg, Lüfter und Kamin unterbrechen die
//! Gefälledämmung mit allen Schichten darunter und darüber. Der Gefälleplan
//! selbst bleibt gleich, Hoch- und Kehllinien hängen nur an den Abläufen.
use super::keil::inhalt;
use super::*;
use crate::baukoerper::dach::wand::und;
use crate::baukoerper::Face;
use crate::teilgeschoss::platte as tp;

/// Öffnungen in diesem Dach. Jede ist konvex und läuft gegen den Uhrzeigersinn.
pub(super) fn ringe(b: &Book, d: &Dach) -> Vec<Vec<Pt>> {
    crate::dacheinbau::platte::im_dach(b, &d.id)
}

/// Mengen der Gefälledämmung ohne die Öffnungen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Netto {
    /// Grundfläche in m².
    pub grund: f64,
    /// Volumen der Dämmung in m³.
    pub volumen: f64,
    /// Geneigte Fläche der Schichten über der Dämmung in m².
    pub geneigt: f64,
}
impl Netto {
    pub fn mittlere(&self) -> f64 {
        self.volumen / self.grund.max(1e-9)
    }
}
pub(super) fn netto(k: &Keil, luecken: &[Vec<Pt>]) -> Netto {
    let geneigt = k.flaechen.iter().map(|f| f.dachflaeche()).sum();
    let mut n = Netto { grund: k.grund, volumen: k.volumen, geneigt };
    for l in luecken {
        for f in &k.flaechen {
            let teil = und(l.clone(), &f.ring);
            if teil.len() < 3 {
                continue;
            }
            let (flaeche, volumen) = inhalt(&teil, f.ebene);
            n.grund -= flaeche;
            n.volumen -= volumen;
            n.geneigt -= flaeche * f.dachflaeche() / f.grundflaeche();
        }
    }
    n
}

/// Dreiecke einer Gefällefläche ohne die Öffnungen.
pub(super) fn dreiecke(ring: &[Pt], luecken: &[Vec<Pt>]) -> Vec<[Pt; 3]> {
    if luecken.is_empty() {
        return (2..ring.len()).map(|i| [ring[0], ring[i - 1], ring[i]]).collect();
    }
    tp::dreiecke(&tp::ringe(ring, &[], luecken))
}

/// Laibungen der Öffnungen durch den ganzen Aufbau. Je Kante und Gefällefläche
/// entsteht ein Streifen, damit die Oberkante dem Gefälle folgt. Farben von
/// unten nach oben: Schichten unter der Dämmung, Dämmung, Schichten darüber.
pub(super) fn laibungen(k: &Keil, luecken: &[Vec<Pt>], z: f64, farben: [[u8; 3]; 3]) -> Vec<Face> {
    let (sohle, unten, deckung) = (z + k.sohle, z + k.unten(), k.deckung());
    let mut out = Vec::new();
    for l in luecken {
        for (a, e) in l.iter().copied().zip(l.iter().copied().cycle().skip(1)) {
            let laenge = a.dist(e);
            if laenge < 1e-6 {
                continue;
            }
            let u = (e - a) * (1. / laenge);
            for f in &k.flaechen {
                for (x0, x1) in crate::platte::strecken(&f.ring, a, e) {
                    // Gegen den Umlauf, die Laibung zeigt in die Öffnung.
                    let (p, q) = (a + u * x1, a + u * x0);
                    let (hp, hq) = (unten + f.ebene.at(p), unten + f.ebene.at(q));
                    for (lo, hi, color) in [
                        ([sohle; 2], [unten; 2], farben[0]),
                        ([unten; 2], [hp, hq], farben[1]),
                        ([hp, hq], [hp + deckung, hq + deckung], farben[2]),
                    ] {
                        let v = [(p, lo[0]), (q, lo[1]), (q, hi[1]), (p, hi[0])];
                        for i in [[0, 1, 2], [0, 2, 3]] {
                            out.push(Face { points: i.map(|i| v[i]), color });
                        }
                    }
                }
            }
        }
    }
    out
}
