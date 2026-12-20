//! Schnittkanten der geschlossenen Möbel in Modellmetern, einschließlich der Innenaufteilung.
use super::*;
const EDGE: u32 = 0x785138;
const EPS: f64 = 1e-8;

pub(super) fn cut(tri: [(Pt, f64); 3], origin: Pt, u: Pt, len: f64) -> Option<[[f64; 2]; 2]> {
    let vertices = tri.map(|(p, z)| {
        let r = p - origin;
        ([r.x * u.x + r.y * u.y, z], r.y * u.x - r.x * u.y)
    });
    // Bei einer flächig getroffenen Seite liefern die Nachbarflächen die Außenkanten.
    if vertices.iter().all(|(_, d)| d.abs() < EPS) {
        return None;
    }
    let mut pts = [[0.; 2]; 2];
    let mut n = 0;
    for i in 0..3 {
        let (a, d) = vertices[i];
        let (b, e) = vertices[(i + 1) % 3];
        if d.abs() < EPS {
            pts[n] = a;
        } else if e.abs() >= EPS && d.signum() != e.signum() {
            let t = d / (d - e);
            pts[n] = [a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])];
        } else {
            continue;
        }
        n += 1;
        if n == 2 {
            break;
        }
    }
    if n != 2 {
        return None;
    }
    if pts[0][0] > pts[1][0] {
        pts.swap(0, 1);
    }
    let [a, b] = pts;
    if b[0] < 0. || a[0] > len {
        return None;
    }
    let at = |s: f64| [s, a[1] + (s - a[0]) / (b[0] - a[0]) * (b[1] - a[1])];
    if a[0] < 0. {
        pts[0] = at(0.);
    }
    if b[0] > len {
        pts[1] = at(len);
    }
    Some(pts)
}

pub(super) fn draw(image: &mut Bild, b: &Book, p: &Profil, v: &Page) {
    if p.len < EPS {
        return;
    }
    let u = (p.b - p.a) * (1. / p.len);
    for piece in &b.volumes.furniture {
        if !piece.near_section(p.a, p.b) {
            continue;
        }
        let Some(ix) = piece.ix(b) else { continue };
        let z = b.house.as_ref().map_or(0., |h| h.z(ix));
        for face in piece.mesh(z) {
            if let Some(pair) = cut(face.points, p.a, u, p.len) {
                let [a, c] = pair.map(|[x, y]| [v.x(x), v.y(y)]);
                if a != c {
                    image.line(a, c, 0.82, EDGE);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn moebel_schnittkante_schraeg_und_begrenzt() {
        let a = Pt::new(0., 0.);
        let u = Pt::new(1., 0.);
        let tri = [
            (Pt::new(-2., -1.), 0.),
            (Pt::new(6., -1.), 4.),
            (Pt::new(0., 1.), 0.),
        ];
        assert_eq!(cut(tri, a, u, 2.), Some([[0., 0.5], [2., 1.5]]));
        assert_eq!(cut(tri, Pt::new(0., 2.), u, 2.), None);
        assert_eq!(cut([(a, 0.), (a, 1.), (u, 1.)], a, u, 2.), None);
    }
    #[test]
    fn hanghaus_moebelschnitt_aus_modell() -> Result<(), String> {
        let mut p = crate::app::Plan::new(&eframe::egui::Context::default());
        p.kitchen_wall_case()?;
        let profile = p.shared_profile();
        let count = |p: &crate::app::Plan| {
            zeichne(&p.doc, &p.book, &profile, None)
                .0
                .marks
                .iter()
                .filter(|m| matches!(m, crate::papier::Mark::Line(_, _, _, EDGE)))
                .count()
        };
        assert!(count(&p) > 0);
        p.book.volumes.furniture.clear();
        assert_eq!(count(&p), 0);
        Ok(())
    }
}
