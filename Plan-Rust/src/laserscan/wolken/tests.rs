use super::*;
use aufmasskern::kacheln::haus;
use std::io::{Seek, SeekFrom, Write};
fn rect() -> Rect {
    Rect::from_min_size(egui::pos2(11., 5.), vec2(920., 570.))
}
#[test]
fn messung_verwendet_quellwerte_und_beruecksichtigt_die_vorderseite() {
    let s = haus::source();
    let cam = Camera::new(
        View {
            yaw: 0.,
            pitch: 0.,
            zoom: 62.,
            ..View::default()
        },
        s.bounds,
        rect(),
    );
    let [a, b] = haus::TEST_ROWS.map(haus::point);
    let far = Point {
        xyz: [a.xyz[0], s.bounds.max[1], a.xyz[2]],
        row: 70000000,
        ..a
    };
    for values in [[a, b, far], [far, b, a]] {
        assert_eq!(
            dialog::pick(&cam, values.iter(), cam.map(a.xyz), 2.),
            Some(a)
        );
        assert_eq!(
            dialog::pick(&cam, values.iter(), cam.map(b.xyz), 2.),
            Some(b)
        );
        assert!(dialog::pick(&cam, values.iter(), rect().left_bottom(), 2.).is_none());
    }
    let d = Distance { a, b };
    assert_eq!((d.metres(), d.flat(), d.height()), (0.5, 0.5, 0.));
    let target = Point {
        xyz: [a.xyz[0] + 3., a.xyz[1] + 4., a.xyz[2] + 12.],
        ..b
    };
    let d = Distance { a, b: target };
    assert_eq!((d.metres(), d.flat(), d.height()), (13., 5., 12.));
    let csv = String::from_utf8(dialog::coords(&s, d)).unwrap();
    assert!(csv.contains(s.hash.as_str()) && csv.contains(";13;5;12"));
    let mut v = Viewer::default();
    v.select(Some(a));
    v.select(Some(a));
    assert!(v.b.is_none());
    v.select(Some(b));
    assert_eq!(v.b, Some(b));
    v.select(Some(far));
    assert_eq!((v.a, v.b), (Some(far), None));
}
#[test]
fn sichtbereich_ordnet_mittige_nahe_bloecke_hintergrund_zuletzt() {
    let s = haus::source();
    let v = View {
        pitch: 0.,
        yaw: 0.,
        zoom: 8.,
        ..View::default()
    };
    let c = Camera::new(v, s.bounds, rect());
    let [x, y, z] = s.bounds.center();
    let b = |a, t| Bounds {
        min: [a, t, z - 0.8],
        max: [a + 0.1, t + 0.5, z + 0.8],
    };
    let a = c.rank(b(x, y - 38.)).unwrap();
    assert!(a < c.rank(b(x, y + 38.)).unwrap());
    assert!(c.rank(b(x + 30., y)).is_none());
    assert_eq!(c.map([x, y, z]), rect().center());
}
#[test]
fn unterbrochener_aufbau_aendert_die_vorherige_datei_nicht() {
    let pr = Progress::default();
    let room = Scene::sample(&pr).unwrap();
    let s = room.base.as_ref().unwrap();
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join(format!("Decktest-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let prep = cache::prepare(s, &dir, &pr, true).unwrap();
    assert!(!prep.cached);
    let path = dir.join(prep.source.name().unwrap());
    let bytes = std::fs::read(&path).unwrap();
    let error = cache::write_to(&path, &prep.source, &pr, |w| {
        w.push(s.points[0])?;
        Err("Stopp".into())
    })
    .unwrap_err();
    assert_eq!(error, "Stopp");
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    assert!(cache::prepare(s, &dir, &pr, false).unwrap().cached);
    assert_eq!(prep.source.points as usize, prep.low.points.len());
    drop(prep);
    {
        let mut f = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
        f.seek(SeekFrom::Start(0)).unwrap();
        f.write_all(b"FEHLER").unwrap();
    }
    assert!(cache::prepare(s, &dir, &pr, false).is_err());
    let prep = cache::prepare(s, &dir, &pr, true).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    assert!(prep.reader.pages().len() >= 3);
    assert_eq!(std::fs::read_dir(dir).unwrap().count(), 1);
}
#[test]
fn feste_punktzahl_des_hauses_und_bekannte_fassaden() {
    for r in [
        1,
        25_000_000,
        25_000_001,
        50_000_000,
        50_000_001,
        75_000_000,
        75_000_001,
        100_000_000,
    ] {
        let p = haus::point(r);
        assert!(haus::source().bounds.contains(p.xyz) && p.row == r)
    }
}
