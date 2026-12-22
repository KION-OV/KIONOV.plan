//! Modellkoordinaten relativ zu OK Fertigfußboden, identisch zum 3D-Aufbau.
use super::*;
use crate::schichten::{randkoerper, Lage};

#[derive(Debug, PartialEq)]
pub(super) struct Band {
    pub start: f64,
    pub end: f64,
    bottom: f64,
    top: f64,
    layer: Lage,
}

pub(super) fn cut(doc: &Doc, book: &Book, plate: &Plate, base: bool, p: &Profil) -> Vec<Band> {
    intersect(&randkoerper(doc, book, plate, base), p)
}

pub(super) fn intersect(pieces: &[crate::schichten::Stueck], p: &Profil) -> Vec<Band> {
    let mut bands = Vec::new();
    for piece in pieces {
        for (start, end) in crate::platte::strecken(&piece.polygon, p.a, p.b) {
            bands.push(Band {
                start,
                end,
                bottom: piece.unten,
                top: piece.oben,
                layer: piece.lage,
            });
        }
    }
    bands
}

/// BIM-04: Wandfuß vor der Plattenkante zwischen OK Rohdecke und OK FFB.
/// Er wird mit dem Wandfuß aus dem Bodenaufbau gezeichnet, nicht als Randkörper.
/// Das Auflager unter einer Holzbalkendecke reicht nicht bis OK FFB.
pub(super) fn fuesse(bands: &[Band]) -> impl Iterator<Item = (f64, f64)> + '_ {
    bands
        .iter()
        .filter(|s| s.layer == Lage::Randfuss && s.top > -1e-6)
        .map(|s| (s.start, s.end))
}

/// BIM-21: Randkörper als Zellen. Die Randdämmung trägt dieselbe Signatur
/// wie die Wanddämmung und läuft bei gleicher Lage ohne Fuge durch.
pub(super) fn draw(
    b: &mut Bild,
    z: &mut super::Zellen,
    v: &Page,
    bands: &[Band],
    wood: impl Fn(f64) -> bool,
) {
    use super::Art;
    for s in bands {
        let art = match s.layer {
            Lage::Randbeton => Art::Beton,
            Lage::Randdaemmung if wood((s.start + s.end) * 0.5) => Art::Holzfaser,
            Lage::Randdaemmung => Art::Daemmung,
            Lage::Randputz => Art::Putz,
            Lage::Randholz => Art::Holz,
            // Auflager der Holzbalkendecke: Schicht der Wand darunter.
            Lage::Randfuss if s.top < -1e-6 => {
                let (l, r, t) = (v.x(s.start), v.x(s.end), v.y(s.bottom));
                let (art, wand) = z
                    .liste
                    .iter()
                    .find(|q| q.wand.is_some() && (q.t - t).abs() < 0.1 && q.l < r && q.r > l)
                    .map_or((Art::Kern(0), None), |q| (q.art, q.wand));
                z.add(b, l, r, v.y(s.top), t, art, wand);
                continue;
            }
            _ => continue,
        };
        z.add(b, v.x(s.start), v.x(s.end), v.y(s.top), v.y(s.bottom), art, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deckenkante_bleibt_bei_zwischenpunkten_und_umkehr_gleich() {
        let d = crate::beispiel::haus();
        let mut h = crate::gebaeude::House::new(&d).unwrap();
        h.add(&d, true).unwrap();
        let mut b = Book {
            house: Some(h),
            ..Default::default()
        };
        let w = d.items.iter().find(|i| i.id == 1).unwrap();
        let center = (w.a + w.b) * 0.5;
        let u = (w.b - w.a) * w.a.dist(w.b).recip();
        let n = Pt::new(-u.y, u.x);
        let section = |b: &Book, direction: Pt| {
            let h = b.house.as_ref().unwrap();
            let og = h.doc(&d, 1);
            let p = crate::schnitt::berechne(og, center - direction, center + direction);
            cut(og, b, &h.levels[1].plate, false, &p)
        };
        let reference = section(&b, n);
        assert!(reference.iter().any(|s| s.layer == Lage::Randputz));
        // Der Wandfuß über dem Randbeton liegt in derselben Breite wie dieser.
        let width = |bands: &[Band]| {
            bands.iter().filter(|s| s.layer != Lage::Randfuss).map(|s| s.end - s.start).sum::<f64>()
        };
        assert!((width(&reference) - w.thick / 2.).abs() < 1e-6);
        assert!((width(&section(&b, n + u)) - width(&reference) * 2f64.sqrt()).abs() < 1e-6);
        assert!((width(&section(&b, n * -1.)) - width(&reference)).abs() < 1e-6);
        let volume = |b: &Book| {
            let og = b.house.as_ref().unwrap().doc(&d, 1);
            crate::schichten::mengen(og, b)
                .iter()
                .filter(|m| m.edge_band)
                .map(|m| m.volume)
                .sum::<f64>()
        };
        let before = volume(&b);
        let ring = &mut b.house.as_mut().unwrap().levels[1].plate.outline;
        let ix = (0..ring.len())
            .find(|&i| {
                let a = ring[i];
                let z = ring[(i + 1) % ring.len()];
                (a.dist(center) + center.dist(z) - a.dist(z)).abs() < 1e-7
            })
            .unwrap();
        ring.insert(ix + 1, center);
        ring.rotate_left(ix + 1);
        ring.reverse();
        assert_eq!(section(&b, n), reference);
        assert!((volume(&b) - before).abs() < 1e-8);
        let ring = &mut b.house.as_mut().unwrap().levels[1].plate.outline;
        let point = ring.iter_mut().find(|p| **p == center).unwrap();
        *point = center + n * 0.08;
        assert!(section(&b, n).is_empty());
    }

    #[test]
    fn hanghaus_schnitt_trifft_reale_randkoerper() {
        let (d, b) = crate::gelaende::erdarbeit::hanghaus::project().unwrap();
        let h = b.house.as_ref().unwrap();
        let axis = b.section.unwrap();
        let mut count = 0;
        for (i, level) in h.levels.iter().enumerate() {
            let doc = h.doc(&d, i);
            let p = crate::schnitt::berechne(doc, axis.a, axis.b);
            let bands = cut(doc, &b, &level.plate, i == 0, &p);
            let solids = crate::schichten::modell(doc, &b);
            let mut expected = Vec::new();
            for piece in solids
                .values()
                .flat_map(|w| &w.teile)
                .filter(|s| s.unten < 0.)
            {
                for (start, end) in crate::platte::strecken(&piece.polygon, axis.a, axis.b) {
                    expected.push(Band {
                        start,
                        end,
                        bottom: piece.unten,
                        top: piece.oben,
                        layer: piece.lage,
                    });
                }
            }
            assert_eq!(bands.len(), expected.len());
            assert!(bands.iter().all(|s| expected.contains(s)));
            count += bands.len();
        }
        assert!(count > 0);
    }
}
