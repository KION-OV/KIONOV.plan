//! BIM-13: Rinnen, Fallrohre und Attikaabdeckung im Gebäudeschnitt. Die
//! Vielecke entstehen aus denselben Körpern wie in 3D.
use super::*;
use crate::baukoerper::dach::rand;

/// Schnittfläche entlang der Schnittlinie, Höhen über Projekt-Null.
pub(super) struct Teil {
    ecken: Vec<(f64, f64)>,
    farbe: [u8; 3],
}

pub(super) fn schneiden(doc: &Doc, book: &Book, a: Pt, e: Pt) -> Vec<Teil> {
    let koerper = rand::koerper(doc, book);
    let teile = koerper.iter().flat_map(|(_, k)| rand::schnitt(k, a, e).into_iter().map(|ecken| Teil { ecken, farbe: k.farbe }));
    teile.collect()
}
/// Kleinste und größte Lage und Höhe: (x0, x1, z0, z1).
pub(super) fn grenzen(t: &[Teil]) -> Option<(f64, f64, f64, f64)> {
    t.iter().flat_map(|t| &t.ecken).fold(None, |g, &(x, z)| {
        let (a, b, c, d) = g.unwrap_or((x, x, z, z));
        Some((a.min(x), b.max(x), c.min(z), d.max(z)))
    })
}
pub(super) fn zeichnen(b: &mut Bild, v: &Page, teile: &[Teil]) {
    for t in teile {
        let p: Vec<[f32; 2]> = t.ecken.iter().map(|&(x, z)| [v.x(x), v.y(z)]).collect();
        let [r, g, blau] = t.farbe.map(u32::from);
        b.poly(&p, r << 16 | g << 8 | blau, INK, 0.7);
    }
}
