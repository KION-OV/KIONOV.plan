//! BIM-13 · Wände über der Wandkrone in der Ansicht des Planbuchs.
//!
//! Jeder Wandkörper ist konvex, seine Projektion also auch. Gezeichnet werden
//! nur die Kanten am Rand der Wand. Wo zwei Körper aneinanderstoßen, etwa
//! unter dem First, bleibt keine Linie stehen.
use super::*;
use crate::kern::Doc;

type P = [f64; 2];

/// Wand in der Ansicht: Abstand entlang des Blatts und absolute Höhe in m.
pub(crate) struct Ansichtsteil {
    /// Geschoss und Wand.
    pub wand: (usize, u32),
    pub flaechen: Vec<Vec<P>>,
    pub kanten: Vec<[P; 2]>,
    /// Gegenüberliegende Ecken, `true` beim Fenster.
    pub oeffnungen: Vec<([P; 2], bool)>,
}

impl Ansichtsteil {
    /// Linkes und rechtes Ende bis zur Außenkante und Beginn über der Krone.
    pub fn umfang(&self) -> [f64; 3] {
        self.flaechen.iter().flatten().fold([f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY], |[l, r, z], p| {
            [l.min(p[0]), r.max(p[0]), z.min(p[1])]
        })
    }
}

/// Konvexe Hülle gegen den Uhrzeigersinn.
fn huelle(mut p: Vec<P>) -> Vec<P> {
    p.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    p.dedup_by(|a, b| (a[0] - b[0]).abs() < 1e-7 && (a[1] - b[1]).abs() < 1e-7);
    let dreh = |a: P, b: P, c: P| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    let halb = |v: &mut dyn Iterator<Item = P>| {
        let mut h: Vec<P> = Vec::new();
        for q in v {
            while h.len() > 1 && dreh(h[h.len() - 2], h[h.len() - 1], q) <= 1e-9 {
                h.pop();
            }
            h.push(q);
        }
        h.pop();
        h
    };
    let mut out = halb(&mut p.iter().copied());
    out.extend(halb(&mut p.iter().rev().copied()));
    out
}
/// Teil der Strecke a → b im Inneren einer Hülle, als Anteile 0 bis 1.
fn im_innern(h: &[P], a: P, b: P) -> Option<(f64, f64)> {
    let (mut t0, mut t1) = (0f64, 1f64);
    for i in 0..h.len() {
        let (p, q) = (h[i], h[(i + 1) % h.len()]);
        let (ex, ey) = (q[0] - p[0], q[1] - p[1]);
        let seite = |x: P| ex * (x[1] - p[1]) - ey * (x[0] - p[0]);
        let (sa, sb) = (seite(a), seite(b));
        if sa <= 0. && sb <= 0. {
            return None;
        }
        if sa < 0. {
            t0 = t0.max(sa / (sa - sb));
        } else if sb < 0. {
            t1 = t1.min(sa / (sa - sb));
        }
    }
    (t1 - t0 > 1e-6).then_some((t0, t1))
}
/// Außenkanten aller Hüllen: Kurz vor einer Kante darf keine andere liegen.
fn rand(h: &[Vec<P>]) -> Vec<[P; 2]> {
    let mut out = Vec::new();
    for (i, r) in h.iter().enumerate() {
        for k in 0..r.len() {
            let (a, b) = (r[k], r[(k + 1) % r.len()]);
            let l = (b[0] - a[0]).hypot(b[1] - a[1]);
            if l < 1e-6 {
                continue;
            }
            let n = [(b[1] - a[1]) / l * 1e-4, -(b[0] - a[0]) / l * 1e-4];
            let (va, vb) = ([a[0] + n[0], a[1] + n[1]], [b[0] + n[0], b[1] + n[1]]);
            let mut innen: Vec<(f64, f64)> =
                h.iter().enumerate().filter(|(j, _)| *j != i).filter_map(|(_, o)| im_innern(o, va, vb)).collect();
            innen.sort_by(|x, y| x.0.total_cmp(&y.0));
            innen.push((1., 1.));
            let punkt = |t: f64| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
            let mut t = 0.;
            for (von, bis) in innen {
                // Der Versatz oben verkürzt die Strecke um Bruchteile eines mm.
                if (von - t) * l > 1e-3 {
                    out.push([punkt(t), punkt(von)]);
                }
                t = t.max(bis);
            }
        }
    }
    out
}

/// Außenwände, die ein Dach über die Wandkrone führt, von hinten nach vorn.
/// `ax` liefert die Lage entlang des Blatts und die Tiefe.
pub(crate) fn giebel_ansicht(doc: &Doc, book: &Book, ax: impl Fn(Pt) -> (f64, f64)) -> Vec<Ansichtsteil> {
    let mut v: Vec<_> = wand::koepfe(doc, book)
        .into_iter()
        .filter(|k| !k.innen && (ax(k.achse.1).0 - ax(Pt::default()).0).abs() > 0.01)
        .collect();
    v.sort_by(|a, b| a.ix.cmp(&b.ix).then(ax(a.achse.0).1.total_cmp(&ax(b.achse.0).1)));
    v.iter()
        .map(|k| {
            let z = wand::hoehe_von(book, k.ix);
            let flaechen: Vec<Vec<P>> = k
                .ganz()
                .iter()
                .map(|t| huelle(t.ring.iter().flat_map(|&p| [[ax(p).0, z + t.unten], [ax(p).0, z + t.oben.at(p)]]).collect()))
                .filter(|h| h.len() > 2)
                .collect();
            let (a, u) = k.achse;
            let oeffnungen = k
                .fenster
                .iter()
                .map(|e| {
                    let o = &e.oeffnung;
                    let (s0, s1) = o.seiten();
                    let ecken = [[ax(a + u * s0).0, z + o.unten], [ax(a + u * s1).0, z + o.oben()]];
                    (ecken, o.art == giebel::Giebelart::Fenster)
                })
                .collect();
            Ansichtsteil { wand: (k.ix, k.wand), kanten: rand(&flaechen), flaechen, oeffnungen }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Zwei Dachhälften ergeben den Umriss des Giebels ohne Linie am First.
    #[test]
    fn umriss_ohne_innere_kanten() {
        let links = huelle(vec![[0., 3.], [5., 3.], [0., 3.2], [5., 6.]]);
        let rechts = huelle(vec![[5., 3.], [10., 3.], [5., 6.], [10., 3.2]]);
        let k = rand(&[links, rechts]);
        let laenge: f64 = k.iter().map(|[a, b]| (b[0] - a[0]).hypot(b[1] - a[1])).sum();
        // Unten 10 m, außen je 20 cm, oben zweimal √(5² + 2,8²) m.
        let soll = 10. + 0.4 + 2. * 5f64.hypot(2.8);
        assert!((laenge - soll).abs() < 5e-3, "{laenge} statt {soll}");
        assert!(!k.iter().any(|[a, b]| (a[0] - 5.).abs() < 1e-9 && (b[0] - 5.).abs() < 1e-9));
    }
}
