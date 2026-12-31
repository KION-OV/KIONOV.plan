//! Bewegungsfläche aus der Breite des tatsächlichen Türflügels.
//! Während der Aufteilung prüfen wir konservativ das umschließende
//! Rechteck des Viertelkreises. Bei neuen Innentüren bleibt es auf
//! beiden Seiten frei. Das ist keine Prüfung der Barrierefreiheit.
use super::*;

#[derive(Clone, Copy)]
pub(super) struct Feld {
    m: Pt,
    x: Pt,
    y: Pt,
}
fn quer(p: Pt) -> Pt {
    Pt::new(-p.y, p.x)
}
fn skalar(p: Pt, q: Pt) -> f64 {
    p.x * q.x + p.y * q.y
}

impl Feld {
    pub(super) fn beide(m: Pt, halbe: Pt) -> Self {
        Self {
            m,
            x: halbe,
            y: quer(halbe) * 2.,
        }
    }
    pub(super) fn bestand(o: &crate::kern::Item) -> Self {
        let x = (o.b - o.a) * 0.5;
        let y = (o.leaf() - o.a) * 0.5;
        Self {
            m: o.a + x + y,
            x,
            y,
        }
    }
    fn wand(o: &crate::kern::Item) -> Self {
        let achse = o.b - o.a;
        let x = achse * 0.5;
        // Auch die Wandenden am T-Stoß berücksichtigen.
        let y = quer(achse) * (0.5 * o.thick / o.a.dist(o.b).max(1e-8));
        Self {
            m: (o.a + o.b) * 0.5,
            x,
            y,
        }
    }
    pub(super) fn getrennt(self, q: Self) -> bool {
        // Trennachsen der beiden gedrehten Rechtecke.
        [self.x, self.y, q.x, q.y].into_iter().any(|e| {
            let achse = skalar(e, e).sqrt();
            if achse < 1e-10 {
                return false;
            }
            let radius = |a: Self| skalar(a.x, e).abs() + skalar(a.y, e).abs();
            skalar(self.m - q.m, e).abs() >= radius(self) + radius(q) + 0.01 * achse
        })
    }
    pub(super) fn frei(self, d: &Doc, ausser: u32) -> bool {
        d.items
            .iter()
            .filter(|o| o.kind == Kind::Wall && o.id != ausser)
            .all(|o| self.getrennt(Self::wand(o)))
    }
}
