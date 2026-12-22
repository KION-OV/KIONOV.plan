//! BIM-04: Holzbalkendecke im 3D-Modell. Die Balken liegen als Körper in der
//! Rohdecke und enden an der Plattenkante in der Wandachse oder an einem
//! Wechsel vor Treppenloch und Luftraum. Die Stirn der
//! Platte zeigt Untersicht, Balkenlage und Beplankung in eigenen Farben.
use super::*;

pub(super) const HOLZ: Rgb = [196, 150, 96];
pub(super) const BEPLANKUNG: Rgb = [214, 182, 128];
pub(super) const UNTERSICHT: Rgb = [226, 224, 216];

/// Balken- und Wechselkörper relativ zu OK FFB des Geschosses. `add_level` hebt sie an.
pub(super) fn balken(sc: &mut Scene, plate: &crate::gebaeude::Plate, origin: Pt, loecher: &[Vec<Pt>]) {
    let Some(b) = &plate.holz else { return };
    let [_, (_, unten, oben), ..] = b.hoehen(plate.finish);
    let half = (b.breite * 0.5) as f32;
    for &(a, z) in b.verlegen(&plate.outline, loecher).alle() {
        let len = a.dist(z);
        if len <= 1e-9 {
            continue;
        }
        let d = (z - a) * len.recip();
        let ax = Axis { origin: V::from(a - origin), u: V::from(d), v: V::from(Pt::new(-d.y, d.x)) };
        ax.brick(sc, [0., a.dist(z) as f32], [-half, half], [unten as f32, oben as f32], HOLZ);
    }
}

/// Stirnbänder der Platte von unten nach oben: Untersicht, Balkenlage, Beplankung.
pub(super) fn stirn(plate: &crate::gebaeude::Plate, joint: f32) -> Option<[(f32, f32, Rgb); 3]> {
    let b = plate.holz.as_ref()?;
    let ok = joint - b.beplankung as f32;
    let uk = ok - b.hoehe as f32;
    let low = uk - b.untersicht as f32;
    Some([(low, uk, UNTERSICHT), (uk, ok, HOLZ), (ok, joint, BEPLANKUNG)])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn balken_liegen_im_3d_zwischen_untersicht_und_beplankung() {
        let d = crate::beispiel::haus();
        let mut h = crate::gebaeude::House::new(&d).unwrap();
        h.add(&d, true).unwrap();
        // Mit Treppe: Die Balken enden am Treppenloch an Wechseln.
        h.stairs.push(crate::treppe::Stair::sample());
        h.levels[1].plate.holzbalken(Some(crate::platte::balken::Balkenlage::default()));
        let plate = h.levels[1].plate.clone();
        let b = plate.holz.unwrap();
        let ffb = h.z(1);
        let book = crate::detail::Book { house: Some(h), ..Default::default() };
        let verlegung = b.verlegen(&plate.outline, &crate::platte::balken::im_geschoss(book.house.as_ref().unwrap(), &book, 1));
        assert!(!verlegung.wechsel.is_empty(), "Wechsel am Treppenloch");
        let scene = prepare(&d, &book, None, 0., true);
        let close = |a: f32, b: f64| (a as f64 - b).abs() < 1e-4;
        let uk = ffb + b.uk_balken(plate.finish);
        // Randbohlen vor der Plattenkante reichen bis OK Rohdecke, die Balken
        // enden unter der Beplankung.
        let (holz, rand): (Vec<&Brick>, Vec<&Brick>) = scene
            .bricks
            .iter()
            .filter(|v| v.color == HOLZ)
            .partition(|v| close(v.top, uk + b.hoehe));
        assert!(!rand.is_empty());
        for v in &rand {
            assert!(close(v.floor[0].2, uk) && close(v.top, ffb - plate.finish), "Randbohle {}–{}", v.floor[0].2, v.top);
        }
        assert_eq!(holz.len(), verlegung.alle().count(), "ein Körper je Balken- und Wechselstück");
        for v in &holz {
            assert!(close(v.floor[0].2, uk), "UK Balken {} statt {uk}", v.floor[0].2);
            assert!(close(v.top, uk + b.hoehe));
        }
        // Volumen der Körper = Holzvolumen der Mengen.
        let volumen: f64 = holz
            .iter()
            .map(|v| {
                let [p, q, _, s] = v.floor;
                let (u, w) = (q - p, s - p);
                ((u.0 * w.1 - u.1 * w.0).abs() * (v.top - p.2)) as f64
            })
            .sum();
        let soll = verlegung.laufmeter() * b.breite * b.hoehe;
        assert!((volumen - soll).abs() < 1e-3, "{volumen} statt {soll}");
        // Am Treppenloch sind die Balken kürzer, die Wechsel kommen hinzu.
        let balken: f64 = verlegung.balken.iter().map(|(p, q)| p.dist(*q)).sum();
        assert!(balken < b.laufmeter(&plate.outline) - 1., "Das Treppenloch spart Balken aus.");
        // Die Plattenstirn zeigt die Schichten bis OK Rohdecke.
        let deck = &scene.decks[1];
        let [u, m, o] = deck.holz.unwrap();
        assert!(close(u.0, ffb - plate.depth()) && close(o.1, ffb - plate.finish));
        assert!(close(m.0, uk) && (u.1 - m.0).abs() < 1e-6 && (m.1 - o.0).abs() < 1e-6);
        // Ohne Balkenlage keine Holzkörper.
        assert!(scene.decks[0].holz.is_none());
    }
}
