use super::*;
use crate::aufnahme::depot;
use eframe::egui::Context;
use std::{fs, path::PathBuf};
fn folder(tag: &str) -> PathBuf {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join("Scan-Pruefung")
        .join(format!(
            "{}-{}-{tag}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
    fs::create_dir_all(&p).unwrap();
    p
}
#[test]
fn drei_stufen_pass_kontrolle_und_wiederherstellung() {
    let mut p = Plan::new(&Context::default());
    let (d, b) = crate::wohnhaus::project().unwrap();
    p.show_residence(d, b);
    let home = folder("basis");
    let path = home.join("Wohnhaus.kplan");
    p.save_to(&path, "kplan").unwrap();
    let before = p.book.clone();
    let pr = Progress::default();
    let mut scene = Scene::sample(&pr).unwrap();
    scene.fit(&pr).unwrap();
    assert!(scene.record().unwrap().issue().is_none());
    let prep = lokal::prepare(&path, &p.book.media, &scene.originals(), "Eingang", &pr).unwrap();
    p.commit_scans(&Register::default(), scene.record().unwrap(), prep)
        .unwrap();
    let after = p.book.clone();
    p.history(false);
    assert_eq!(p.book, before);
    p.history(true);
    assert_eq!(p.book, after);
    p.save_to(&path, "kplan").unwrap();
    let (_, b, _) = crate::modellkern::load(&path).unwrap();
    assert_eq!(b, after);
    let r = &b.scans.0[0];
    let replay = Scene::reopen(&path, &b.media, r, &pr).unwrap();
    assert_eq!(&replay.record().unwrap(), r);
    let wrong = depot::path(&path, &r.reference.hash).unwrap();
    let mut bytes = fs::read(&wrong).unwrap();
    let i = bytes.len() - 1;
    bytes[i] ^= 7;
    fs::write(&wrong, bytes).unwrap();
    assert!(Scene::reopen(&path, &b.media, r, &pr).is_err());
    assert!(!depot::audit(&path, &b.media, &pr).unwrap().clear());
}
#[test]
fn zwei_verschiedene_originale_vor_ablage_erneut_pruefen() {
    let p = folder("Wechsel");
    let path = p.join("Alt.xyz");
    fs::write(&path, "12 34 56\n").unwrap();
    let pr = Progress::default();
    let original = Input::file(path.clone())
        .unwrap()
        .inspect(&pr, 1024)
        .unwrap();
    fs::write(path, "12 34 57\n").unwrap();
    let project = p.join("Alt.kplan");
    assert!(lokal::prepare(&project, &Library::default(), &[original], "Vor Ort", &pr).is_err());
    assert!(fs::read_dir(depot::folder(&project))
        .unwrap()
        .next()
        .is_none());
}
#[test]
fn csv_und_nachweis_mit_ungleichem_ist_soll() {
    let t = passung::example();
    let csv = punktliste::csv(&t);
    let q = punktliste::parse(&csv.replace('.', ",")).unwrap();
    assert!(passung::initial(&q).is_ok());
    assert!(punktliste::parse(&csv.replace("P2", "=Sum()")).is_err());
    assert!(punktliste::parse(&csv.replace("Pass", "unbekannt")).is_err());
    let mut sc = Scene::sample(&Progress::default()).unwrap();
    sc.fit(&Progress::default()).unwrap();
    sc.ties[0].source[1] += 0.01;
    assert!(sc.record().is_err());
}
#[test]
fn koordinaten_nicht_stillschweigend_umhaengen() {
    let mut p = Plan::new(&Context::default());
    assert!(Frame::Station.plan([1.; 3]).is_none());
    let f = Frame::Local {
        at: [3., 6., -2.88],
        angle: 90.,
    };
    let n = f.plan([1., 2., 3.]).unwrap();
    assert!(passung::distance(n, [1., 5., 0.12]) < 1e-8);
    let g = crate::vermessung::System::example();
    let grid = Frame::Grid {
        code: g.crs.clone(),
        height: g.height.clone(),
        placement: g.placement,
    };
    p.book.coordinates = Some(g.clone());
    assert!(grid.current(&p));
    assert!(passung::distance(n, grid.plan(g.placement.map(n)).unwrap()) < 1e-6);
    p.book.coordinates.as_mut().unwrap().placement.grid[1] += 1.;
    assert!(!grid.current(&p));
}
