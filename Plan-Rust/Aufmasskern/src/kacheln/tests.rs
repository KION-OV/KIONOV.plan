use super::*;
use std::io::Cursor;
fn setup(n: usize) -> (Vec<Point>, Source) {
    let mut bounds = None::<Bounds>;
    let mut v = vec![];
    for i in 0..n {
        let xyz = [
            38_640_000.07 + (i % 500) as f64 / 300.,
            -0.0071 * (i / 500) as f64,
            if i % 3 == 0 {
                -0.0
            } else {
                (i as f64 * 1.117).cos()
            },
        ];
        if let Some(b) = bounds.as_mut() {
            b.add(xyz)
        } else {
            bounds = Some(Bounds::point(xyz))
        }
        v.push(Point {
            xyz,
            scan: (i / 1000) as u16,
            rgb: (i % 4 != 3).then_some([i as u8, 17, 255]),
            row: 2 * i as u64 + 1,
        });
    }
    (
        v,
        Source {
            hash: "37".repeat(32),
            unit: Unit::Metre,
            bounds: bounds.unwrap(),
            points: n as u64,
            records: 2 * n as u64,
        },
    )
}
fn store(v: &[Point], s: &Source) -> Vec<u8> {
    let mut w = Writer::new(Vec::new(), s.clone()).unwrap();
    for p in v {
        w.push(*p).unwrap()
    }
    w.finish().unwrap()
}
#[test]
fn kacheln_und_uebersicht_behalten_originale() {
    let (v, s) = setup(121000);
    let file = store(&v, &s);
    let mut reader = Reader::new(Cursor::new(file), &s).unwrap();
    let preview = reader.overview().unwrap();
    assert_eq!(preview.len(), OVERVIEW);
    for p in preview {
        assert_eq!(p, v[p.row as usize / 2])
    }
    let mut result = vec![];
    assert!(reader.pages().len() > 10);
    for i in (0..reader.pages().len()).rev() {
        let p = reader.load(i).unwrap();
        assert!(p.len() <= TILE);
        result.extend(p)
    }
    result.sort_unstable_by_key(|p| p.row);
    assert_eq!(v, result);
    for (a, b) in v.iter().zip(result) {
        assert_eq!(a.xyz.map(f64::to_bits), b.xyz.map(f64::to_bits))
    }
    assert!(reader.load(usize::MAX).is_err());
}
#[test]
fn fremde_standorte_kaputte_kacheln_und_verzeichnisse() {
    let (v, s) = setup(27001);
    let file = store(&v, &s);
    let mut other = s.clone();
    other.hash = "f1".repeat(32);
    assert!(Reader::new(Cursor::new(file.as_slice()), &other).is_err());
    other = s.clone();
    other.unit = Unit::Millimetre;
    assert!(Reader::new(Cursor::new(file.as_slice()), &other).is_err());
    for i in [0, file.len() - FOOTER - 1, file.len() - 1] {
        let mut bad = file.clone();
        bad[i] ^= 7;
        assert!(Reader::new(Cursor::new(bad), &s).is_err());
    }
    let mut bad = file.clone();
    bad[10] ^= 3;
    let mut reader = Reader::new(Cursor::new(bad), &s).unwrap();
    assert!(reader.load(0).is_err());
    assert!(reader.load(1).is_ok());
    let mut bad = file.clone();
    let idx = reader.index.first.start as usize;
    bad[idx] ^= 5;
    let mut reader = Reader::new(Cursor::new(bad), &s).unwrap();
    assert!(reader.overview().is_err());
    for n in [0, 4, 43, file.len() - 1] {
        assert!(Reader::new(Cursor::new(&file[..n]), &s).is_err())
    }
}
#[test]
fn keine_doppelten_quellnummern_unvollstaendigen_scans_oder_unendlichen_werte() {
    let (v, s) = setup(12);
    let mut w = Writer::new(Vec::new(), s.clone()).unwrap();
    w.push(v[0]).unwrap();
    assert!(w.push(v[0]).is_err());
    let mut bad = v[3];
    bad.xyz[0] = f64::NAN;
    assert!(w.push(bad).is_err());
    assert!(w.finish().is_err());
    let mut bad = s;
    bad.hash = "../".repeat(21) + "f";
    assert!(bad.name().is_err());
}
#[test]
fn flaechen_und_einzelpunkte_ohne_mindestdicke() {
    let (v, s) = setup(1);
    let raw = store(&v, &s);
    let mut r = Reader::new(Cursor::new(raw), &s).unwrap();
    assert_eq!(r.load(0).unwrap(), v);
    let mut s = s;
    s.bounds.max[0] += 1.;
    s.points = 100_000_000;
    s.records = s.points;
    let g = Grid::new(&s);
    assert_eq!(g.bins, [128, 1, 1]);
    assert_eq!(g.key(s.bounds.max), 127);
}
