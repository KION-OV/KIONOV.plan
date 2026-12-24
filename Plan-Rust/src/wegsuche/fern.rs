//! Entferntester Punkt eines Raums.
//!
//! Zuerst zählen alle freien Ecken des Raums, dort liegt das Maximum bei
//! einem einzigen Weg. Führen zwei gleich lange Wege um ein Hindernis oder zu
//! zwei Ausgängen, kann es dazwischen liegen. Deshalb folgt ein festes Raster
//! über den ganzen Raum und vom besten Punkt aus eine Suche mit halbierter
//! Schrittweite. Jede Wiederholung liefert denselben Punkt.
use super::suche::Feld;
use super::Netz;
use crate::kern::Pt;

/// Rasterweite in m. Große Räume bekommen ein gröberes Raster.
const RASTER: f64 = 0.5;
const MAX_JE_RICHTUNG: f64 = 60.;
/// Ende der Nachsuche in m.
const FEIN: f64 = 1e-4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Fernpunkt {
    pub ort: Pt,
    pub laenge: f64,
}

impl Netz {
    /// Entferntester Punkt mit Weg und, falls vorhanden, eine freie Stelle
    /// des Raums ohne Weg.
    pub fn fernpunkt(&self, f: &Feld, raum: usize) -> (Option<Fernpunkt>, Option<Pt>) {
        let r = &self.raeume[raum];
        let g = &self.gebiete[r.ebene];
        let drin = |p: Pt| r.form.enthaelt(p) && g.frei(p);
        let mut best: Option<Fernpunkt> = None;
        let mut pruefe = |p: Pt| -> bool {
            let Some(laenge) = self.laenge(f, r.ebene, p) else {
                return false;
            };
            if best.is_none_or(|b| laenge > b.laenge + 1e-9) {
                best = Some(Fernpunkt { ort: p, laenge });
            }
            true
        };
        for e in g.ecken.iter().filter(|e| r.form.enthaelt(e.ort)) {
            pruefe(e.ort);
        }
        let (lo, hi) = r.form.rahmen();
        let weite = (hi.x - lo.x).max(hi.y - lo.y);
        let schritt = RASTER.max(weite / MAX_JE_RICHTUNG);
        let mut ohne = None;
        let (nx, ny) = (
            ((hi.x - lo.x) / schritt).ceil() as usize,
            ((hi.y - lo.y) / schritt).ceil() as usize,
        );
        for i in 0..nx {
            for j in 0..ny {
                let p = lo + Pt::new((i as f64 + 0.5) * schritt, (j as f64 + 0.5) * schritt);
                if drin(p) && !pruefe(p) && ohne.is_none() {
                    ohne = Some(p);
                }
            }
        }
        let mut d = schritt / 2.;
        while let Some(b) = best.filter(|_| d > FEIN) {
            let mut besser = b;
            for (x, y) in [
                (1., 0.),
                (-1., 0.),
                (0., 1.),
                (0., -1.),
                (1., 1.),
                (1., -1.),
                (-1., 1.),
                (-1., -1.),
            ] {
                let p = b.ort + Pt::new(x * d, y * d);
                if !drin(p) {
                    continue;
                }
                if let Some(laenge) = self.laenge(f, r.ebene, p) {
                    if laenge > besser.laenge + 1e-9 {
                        besser = Fernpunkt { ort: p, laenge };
                    }
                }
            }
            if besser == b {
                d *= 0.5;
            }
            best = Some(besser);
        }
        (best, ohne)
    }
}
