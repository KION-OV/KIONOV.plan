//! Raumflächen der Suche: Boden und Decke, die zum selben Raum gehören.
use super::*;

/// Ab dieser Ausdehnung in beiden Richtungen gilt eine Fläche als Raumfläche.
const RAUMFLAECHE: f64 = 1.3;
/// Kleinster Abstand zwischen Boden und Decke eines Raums.
const RAUMHOEHE: f64 = 1.8;
/// Anteil der Punkte, der je Rand nicht zur Größe einer Fläche zählt.
const RANDANTEIL: f64 = 0.02;

/// Breite, auf der die Punkte einer Messfläche tatsächlich liegen, quer zu ihrer
/// längsten Richtung. Das umschließende Rechteck der Fläche taugt dafür nicht:
/// Es folgt den Achsen des Scans. In einem schräg stehenden Raum wäre ein
/// schmaler Balken fast so breit wie das Zimmer, und schon wenige Streupunkte
/// machten aus zwei Rohren eine Wand.
fn schmale_seite(f: &Face, punkte: &[V]) -> f64 {
    let (u, v) = (V::from(f.u), V::from(f.v));
    let q = punkte
        .iter()
        .map(|p| [p.dot(&u), p.dot(&v)])
        .collect::<Vec<_>>();
    let n = q.len().max(1) as f64;
    let m = [0, 1].map(|k| q.iter().map(|p| p[k]).sum::<f64>() / n);
    let summe = |i: usize, j: usize| q.iter().map(|p| (p[i] - m[i]) * (p[j] - m[j])).sum::<f64>();
    let winkel = (2. * summe(0, 1)).atan2(summe(0, 0) - summe(1, 1)) / 2.;
    let (s, c) = winkel.sin_cos();
    let breite = |x: f64, y: f64| {
        let mut l = q
            .iter()
            .map(|p| (p[0] - m[0]) * x + (p[1] - m[1]) * y)
            .collect::<Vec<_>>();
        l.sort_unstable_by(f64::total_cmp);
        let k = (l.len() as f64 * RANDANTEIL) as usize;
        let (Some(a), Some(b)) = (l.get(k), l.len().checked_sub(k + 1).and_then(|i| l.get(i)))
        else {
            return 0.;
        };
        (b - a) / (1. - 2. * RANDANTEIL)
    };
    breite(c, s).min(breite(-s, c))
}
/// Messfläche in Koordinaten relativ zum Rechenursprung.
#[derive(Clone)]
pub(super) struct Ebene {
    pub(super) o: V,
    pub(super) n: V,
    pub(super) u: V,
    pub(super) v: V,
    min: [f64; 2],
    max: [f64; 2],
    pub(super) rms: f64,
    /// Belegte Breite quer zur längsten Richtung.
    pub(super) schmal: f64,
    pub(super) gross: bool,
    pub(super) flach: bool,
    pub(super) stehend: bool,
}
type Rahmen = [[f64; 2]; 2];
impl Ebene {
    /// `punkte` sind die Messpunkte der Fläche relativ zum Rechenursprung.
    pub(super) fn neu(f: &Face, ursprung: V, punkte: &[V]) -> Self {
        let schmal = schmale_seite(f, punkte);
        Self {
            o: V::from(f.origin) - ursprung,
            n: V::from(f.normal),
            u: V::from(f.u),
            v: V::from(f.v),
            min: f.min,
            max: f.max,
            rms: f.rms,
            schmal,
            gross: schmal >= RAUMFLAECHE,
            flach: f.slope() <= 5.,
            stehend: f.slope() >= 80.,
        }
    }
    pub(super) fn nahe(&self, p: &V, abstand: f64) -> bool {
        let d = p - self.o;
        let [a, b] = [d.dot(&self.u), d.dot(&self.v)];
        d.dot(&self.n).abs() <= abstand
            && a >= self.min[0] - 0.05
            && a <= self.max[0] + 0.05
            && b >= self.min[1] - 0.05
            && b <= self.max[1] + 0.05
    }
    /// Höhe einer annähernd waagrechten Ebene an dieser Stelle.
    pub(super) fn z(&self, x: f64, y: f64) -> f64 {
        self.o.z - (self.n.x * (x - self.o.x) + self.n.y * (y - self.o.y)) / self.n.z
    }
    pub(super) fn rahmen(&self) -> Rahmen {
        let mut r = [[f64::INFINITY; 2], [f64::NEG_INFINITY; 2]];
        for a in [self.min[0], self.max[0]] {
            for b in [self.min[1], self.max[1]] {
                let p = self.o + self.u * a + self.v * b;
                for k in 0..2 {
                    r[0][k] = r[0][k].min(p[k]);
                    r[1][k] = r[1][k].max(p[k]);
                }
            }
        }
        r
    }
}
fn schnitt(a: &Rahmen, b: &Rahmen) -> Option<Rahmen> {
    let r = [
        [a[0][0].max(b[0][0]), a[0][1].max(b[0][1])],
        [a[1][0].min(b[1][0]), a[1][1].min(b[1][1])],
    ];
    (r[1][0] - r[0][0] > 0.5 && r[1][1] - r[0][1] > 0.5).then_some(r)
}
fn inhalt(r: &Rahmen) -> f64 {
    (r[1][0] - r[0][0]) * (r[1][1] - r[0][1])
}
pub(super) struct Raum {
    pub(super) boden: Ebene,
    pub(super) decke: Ebene,
    pub(super) bereich: Rahmen,
}
impl Raum {
    /// Höhe von Boden und Decke an dieser Stelle.
    pub(super) fn hoehen(&self, x: f64, y: f64) -> [f64; 2] {
        [self.boden.z(x, y), self.decke.z(x, y)]
    }
    pub(super) fn enthaelt(&self, p: &V) -> bool {
        (0..2).all(|k| p[k] >= self.bereich[0][k] - 0.1 && p[k] <= self.bereich[1][k] + 0.1)
    }
}
/// Zu jeder Deckenfläche gehört der höchste Boden darunter. Liegt dazwischen
/// eine weitere Decke, sind es zwei Geschosse und kein gemeinsamer Raum.
pub(super) fn raeume(ebenen: &[Ebene]) -> Vec<Raum> {
    let flach = ebenen
        .iter()
        .filter(|e| e.gross && e.flach)
        .map(|e| (e, e.rahmen()))
        .collect::<Vec<_>>();
    let mut out = Vec::new();
    for (i, (decke, rd)) in flach.iter().enumerate() {
        let boden = flach
            .iter()
            .enumerate()
            .filter(|(j, (b, rb))| {
                *j != i && decke.o.z - b.o.z >= RAUMHOEHE && schnitt(rb, rd).is_some()
            })
            .max_by(|a, b| a.1 .0.o.z.total_cmp(&b.1 .0.o.z));
        let Some((j, (boden, rb))) = boden else {
            continue;
        };
        let dazwischen = flach.iter().enumerate().any(|(k, (e, r))| {
            k != i
                && k != j
                && e.o.z - boden.o.z >= RAUMHOEHE
                && e.o.z < decke.o.z - 0.02
                && schnitt(r, rd).is_some_and(|s| inhalt(&s) > 0.5 * inhalt(rd))
        });
        let Some(bereich) = schnitt(rb, rd).filter(|_| !dazwischen) else {
            continue;
        };
        out.push(Raum {
            boden: (*boden).clone(),
            decke: (*decke).clone(),
            bereich,
        });
    }
    out
}
