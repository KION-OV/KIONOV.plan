use super::*;
fn read(points: &[Point]) -> (Vec<Face>, Floorplan) {
    let faces = crate::flaechen::detect(points, 0.006, 24, || Ok(())).unwrap();
    let m = derive(points, &faces, &BTreeSet::new()).unwrap();
    eprintln!(
        "{} Punkte, {} Flächen, {} Bereiche, offen {:?}",
        points.len(),
        faces.len(),
        m.rooms.len(),
        m.left_out
    );
    for r in &m.rooms {
        eprintln!(
            "{} Wände, Boden {:?}, Decke {:?}, h {:.4} und {:?} m²",
            r.walls.len(),
            r.base.as_ref().map(|q| q.face),
            r.ceiling.as_ref().map(|q| q.face),
            r.height,
            r.area()
        );
        for w in &r.walls {
            eprintln!(
                "  {:2}  ({:.3},{:.3}) -> ({:.3},{:.3})  {:?}",
                w.plane.face,
                w.a[0],
                w.a[1],
                w.b[0],
                w.b[1],
                w.gaps
                    .iter()
                    .map(|q| (q.width(), q.sill, q.height()))
                    .collect::<Vec<_>>()
            );
        }
    }
    (faces, m)
}
#[test]
fn zwei_raumhoehen_nische_luecken_gehrungen_und_spiegelprobe() {
    use beispiel::*;
    let p = rooms();
    let (faces, m) = read(&p);
    assert_eq!(m.rooms.len(), 2);
    for (r, ring, h) in [
        (&m.rooms[0], &STUDIO[..], 2.85),
        (&m.rooms[1], &HALL[..], 2.55),
    ] {
        assert_eq!(r.walls.len(), ring.len());
        assert!(r.closed);
        assert!(r.base.is_some() && r.ceiling.is_some());
        assert!((r.floor - DATUM).abs() < 0.001 && (r.height - h).abs() < 0.001);
        assert!((r.area().unwrap() - area(ring).abs()).abs() < 0.01);
        let thick = (0..ring.len())
            .map(|i| if i % 2 == 0 { 0.20 } else { 0.31 })
            .collect::<Vec<_>>();
        let shifted = r.axes(&thick).unwrap();
        for (i, w) in r.walls.iter().enumerate() {
            assert!(ring.iter().any(|&v| len(minus(v, w.a)) < 0.003));
            assert_eq!(shifted[i][1], shifted[(i + 1) % ring.len()][0]);
            assert!((dot(minus(shifted[i][0], w.a), w.outer()) - thick[i] * 0.5).abs() < 1e-8);
            for g in &w.gaps {
                assert!(
                    g.evidence[0].is_some() && g.evidence[1].is_some() && g.evidence[3].is_some()
                );
                for x in g.evidence.iter().flatten() {
                    assert_eq!(x.xyz, p[x.row as usize - 1].xyz);
                }
            }
        }
        let mut bad = thick;
        bad[0] = f64::NAN;
        assert!(r.axes(&bad).is_err());
    }
    let gaps = m.rooms[0]
        .walls
        .iter()
        .flat_map(|w| &w.gaps)
        .collect::<Vec<_>>();
    assert_eq!(gaps.len(), 3);
    for (width, h, sill) in [(2.1, 1.25, 0.85), (0.95, 2.15, 0.), (1.12, 1.48, 0.2)] {
        assert!(gaps.iter().any(|g| (g.width() - width).abs() < 0.075
            && (g.height() - h).abs() < 0.075
            && (g.sill - sill).abs() < 0.06
            && g.door() == (sill == 0.)));
    }
    let g = derive(
        &p,
        &faces,
        &BTreeSet::from([m.rooms[0].walls[0].plane.face - 1]),
    )
    .unwrap();
    assert_eq!(g.rooms.iter().filter(|r| r.closed).count(), 1);
    let mut broken = p.clone();
    broken[0].row = broken[1].row;
    assert!(derive(&broken, &faces, &BTreeSet::new()).is_err());
    let mut altered = p.clone();
    altered[faces[0].rows[0] as usize - 1].xyz = [90., 90., 90.];
    assert!(derive(&altered, &faces, &BTreeSet::new()).is_err());
    let pose = |[x, y, z]: Xyz| {
        [
            38_400_000. + 0.6 * x - 0.8 * y,
            5_720_000. + 0.8 * x + 0.6 * y,
            z + 651.,
        ]
    };
    let rotate = |[x, y, z]: Xyz| [0.6 * x - 0.8 * y, 0.8 * x + 0.6 * y, z];
    let moved = p
        .iter()
        .map(|p| Point {
            xyz: pose(p.xyz),
            ..*p
        })
        .collect::<Vec<_>>();
    let mut alternate = faces.clone();
    for f in &mut alternate {
        f.origin = pose(f.origin);
        f.u = rotate(f.u);
        f.v = rotate(f.v);
        f.normal = rotate(f.normal);
    }
    alternate.reverse();
    let v = derive(&moved, &alternate, &BTreeSet::new()).unwrap();
    assert_eq!(v.rooms.len(), 2);
    for (a, b) in m.rooms.iter().zip(v.rooms) {
        assert!((a.area().unwrap() - b.area().unwrap()).abs() < 1e-5);
    }
}
#[test]
fn offenes_wandpaar_nicht_zu_einem_zimmer_schliessen() {
    let p = crate::flaechen::beispiel::room();
    let (f, m) = read(&p);
    assert_eq!(m.rooms.len(), 1);
    let r = &m.rooms[0];
    assert!(!r.closed);
    assert!(r.area().is_none());
    assert_eq!(r.walls.len(), 2);
    assert!(r.ceiling.is_none());
    assert!(r.base.is_some());
    let tilted = r.walls.iter().find(|q| q.tilt().abs() > 0.01).unwrap();
    assert!((tilted.tilt().abs() - 0.024).abs() < 1e-4);
    assert_eq!(tilted.gaps.len(), 1);
    let hole = &tilted.gaps[0];
    assert!((hole.width() - 1.6).abs() < 0.06);
    assert!((hole.sill - 0.9).abs() < 0.05);
    assert!(derive(&p, &f, &BTreeSet::from([tilted.plane.face - 1])).is_err());
}
