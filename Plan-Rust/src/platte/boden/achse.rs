//! Schnitt der Wandfüße ohne Triangulierung des gesamten Bodenbelags.
//! Der Plattenumriss und das Treppenloch begrenzen die Ausgabe in plate_section.
use super::*;

type Key = (bool, u8, &'static str);
struct Piece {
    polygon: [Pt; 4],
    key: Key,
    lo: Pt,
    hi: Pt,
}

#[derive(Default)]
pub(crate) struct FootprintIndex {
    pieces: Vec<Piece>,
}

impl FootprintIndex {
    pub fn new(doc: &Doc, book: &Book, plate: &Plate) -> Self {
        let mut pieces = Vec::new();
        if plate.finish > EPS && plate.outline.len() >= 3 {
            footprints(doc, book, |polygon, raised, rank, name| {
                let mut lo = polygon[0];
                let mut hi = lo;
                for p in &polygon[1..] {
                    lo.x = lo.x.min(p.x);
                    lo.y = lo.y.min(p.y);
                    hi.x = hi.x.max(p.x);
                    hi.y = hi.y.max(p.y);
                }
                pieces.push(Piece {
                    polygon,
                    key: (raised, rank, name),
                    lo,
                    hi,
                });
            });
        }
        Self { pieces }
    }

    pub fn spans(&self, a: Pt, b: Pt) -> Vec<(f64, f64, bool, u8)> {
        let mut events = Vec::new();
        let lo = Pt::new(a.x.min(b.x) - EPS, a.y.min(b.y) - EPS);
        let hi = Pt::new(a.x.max(b.x) + EPS, a.y.max(b.y) + EPS);
        let length = a.dist(b);
        if length <= EPS || !length.is_finite() {
            return vec![];
        }
        let n = Pt::new(a.y - b.y, b.x - a.x) * length.recip();
        let distance = |p: Pt| dot(p - a, n);
        for piece in &self.pieces {
            if piece.hi.x < lo.x || piece.hi.y < lo.y || piece.lo.x > hi.x || piece.lo.y > hi.y {
                continue;
            }
            if piece.polygon.iter().all(|&p| distance(p) > EPS)
                || piece.polygon.iter().all(|&p| distance(p) < -EPS)
            {
                continue;
            }
            // An der Gehrung kann eine Schicht direkt neben einem Durchgang
            // dreieckig auslaufen. Keine Nullkante an die Konturprüfung geben.
            let p = &piece.polygon;
            let contour = if p[0].dist(p[1]) <= EPS {
                &p[1..]
            } else if p[2].dist(p[3]) <= EPS {
                &p[..3]
            } else {
                &p[..]
            };
            for (l, r) in strecken(contour, a, b) {
                events.push((l, piece.key, true));
                events.push((r, piece.key, false));
            }
        }
        events.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        resolve(events)
    }
}

// Derselbe Vorrang wie beim Flächenverschnitt. Gleiche Lagen werden auch an
// einem Stoß mit mehreren überlappenden Teilstücken nur einmal gezeichnet.
fn resolve(events: Vec<(f64, Key, bool)>) -> Vec<(f64, f64, bool, u8)> {
    let mut active = std::collections::BTreeMap::<Key, usize>::new();
    let mut cursor = 0.;
    let mut spans: Vec<(f64, f64, bool, u8)> = Vec::new();
    let mut last = None;
    for (x, key, enter) in events {
        if x - cursor > EPS {
            let mut keys = active.keys();
            if let Some(&(raised, rank, material)) = keys.next() {
                let conflict = keys.next().is_some_and(|k| (k.0, k.1) == (raised, rank));
                let winner = (raised, rank, if conflict { "Ungeklärt" } else { material });
                if last == Some(winner) {
                    spans.last_mut().unwrap().1 = x;
                } else {
                    spans.push((cursor, x, raised, rank));
                    last = Some(winner);
                }
            } else {
                last = None;
            }
        }
        if enter {
            *active.entry(key).or_default() += 1;
        } else if let Some(n) = active.get_mut(&key) {
            *n -= 1;
            if *n == 0 {
                active.remove(&key);
            }
        }
        cursor = x;
    }
    spans
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gehrung_am_durchgang_und_richtung() {
        let p = Pt::new;
        let tip = p(2., 0.);
        let left = p(1., 0.2);
        let right = p(3., 0.2);
        for polygon in [[tip, tip, right, left], [left, right, tip, tip]] {
            let index = FootprintIndex {
                pieces: vec![Piece {
                    polygon,
                    key: (false, 0, "Mauerwerk"),
                    lo: p(1., 0.),
                    hi: p(3., 0.2),
                }],
            };
            for (a, b) in [(p(0., 0.1), p(4., 0.1)), (p(4., 0.1), p(0., 0.1))] {
                assert_eq!(index.spans(a, b), [(1.5, 2.5, false, 0)]);
            }
        }
    }

    #[test]
    fn kreuzung_vorrang_und_materialwechsel() {
        let mut events = vec![];
        for (start, end, key) in [
            (0., 6., (true, 0, "Mauerwerk")),
            (1., 4., (false, 2, "Innenputz")),
            (2., 3., (false, 0, "Mauerwerk")),
            (2.5, 3.5, (false, 0, "Beton")),
            (3., 5., (false, 2, "Innenputz")),
        ] {
            events.push((start, key, true));
            events.push((end, key, false));
        }
        events.sort_unstable_by(|a, b| f64::total_cmp(&a.0, &b.0));
        assert_eq!(
            resolve(events),
            [
                (0., 1., true, 0),
                (1., 2., false, 2),
                (2., 2.5, false, 0),
                (2.5, 3., false, 0),
                (3., 3.5, false, 0),
                (3.5, 5., false, 2),
                (5., 6., true, 0)
            ]
        );
    }
}
