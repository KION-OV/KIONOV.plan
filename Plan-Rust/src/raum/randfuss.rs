//! BIM-04 Nachgang: Im 3D-Körper endet der Randbeton an OK Rohdecke.
//! Darüber steht der Wandfuß in der Farbe des Wandkerns.
use super::*;

#[test]
fn randbeton_im_3d_bis_ok_rohdecke() {
    let d = crate::beispiel::haus();
    let mut h = crate::gebaeude::House::new(&d).unwrap();
    h.add(&d, true).unwrap();
    let mut b = crate::detail::Book { house: Some(h), ..Default::default() };
    let h = b.house.as_ref().unwrap();
    let walls: Vec<_> = (0..h.levels.len())
        .flat_map(|i| h.doc(&d, i).items.clone())
        .filter(|w| w.kind == crate::kern::Kind::Wall && w.thick > 0.3)
        .map(|w| (w.id, w.thick))
        .collect();
    for (id, thick) in walls {
        b.walls.insert(id, crate::detail::Spec::for_wall(thick as f32 * 1000.));
    }
    let h = b.house.as_ref().unwrap();
    let wand = h
        .doc(&d, 1)
        .items
        .iter()
        .find(|w| w.kind == crate::kern::Kind::Wall && w.a.x.abs() < 1e-6 && w.b.x.abs() < 1e-6)
        .unwrap()
        .id;
    let plate = &h.levels[1].plate;
    let ffb = h.z(1);
    let rohdecke = ffb - plate.finish;
    let scene = prepare(&d, &b, None, 0., true);
    let eigen = || scene.bricks.iter().filter(|v| v.owner == wand);
    let close = |a: f32, b: f64| (a as f64 - b).abs() < 1e-4;
    // Der Dachrand (BIM-21) über der Wand zählt hier nicht.
    let beton: Vec<_> = eigen().filter(|v| v.color == [155, 166, 175] && (v.top as f64) < ffb + 1e-4).collect();
    assert_eq!(beton.len(), 1, "ein Randbetonkörper");
    assert!(close(beton[0].top, rohdecke), "Randbeton bis {} statt {rohdecke}", beton[0].top);
    assert!(close(beton[0].floor[0].2, ffb - plate.depth()));
    // Wandfuß: Kernfarbe zwischen OK Rohdecke und OK FFB über dem Randbeton.
    let fuss: Vec<_> = eigen()
        .filter(|v| v.color == [164, 180, 189] && close(v.floor[0].2, rohdecke))
        .collect();
    assert_eq!(fuss.len(), 1, "ein Wandfuß vor der Plattenkante");
    assert!(close(fuss[0].top, ffb));
    for (p, q) in fuss[0].floor.iter().zip(&beton[0].floor) {
        assert!((p.0 - q.0).abs() < 1e-5 && (p.1 - q.1).abs() < 1e-5);
    }
}
