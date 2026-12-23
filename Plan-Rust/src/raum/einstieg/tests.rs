use super::*;
use std::fs;
struct Area(PathBuf);
impl Area {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("CAD-Ansicht-{}", crate::ausgabe::uid()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Area {
    fn drop(&mut self) {
        for child in ["3D", ""] {
            let dir = self.0.join(child);
            if let Ok(files) = dir.read_dir() {
                for entry in files.flatten() {
                    if entry.file_type().is_ok_and(|t| t.is_file()) {
                        let _ = fs::remove_file(entry.path());
                    }
                }
            }
            let _ = fs::remove_dir(dir);
        }
    }
}
fn revision() -> Revision {
    Revision {
        number: 17,
        digest: "a".repeat(64),
    }
}
#[test]
fn sichtbarkeit_und_blickrichtung_ueberstehen_darstellungsformat() {
    let (doc, book) = crate::messung::campus::example().unwrap();
    let v = View {
        pitch: 1.04,
        yaw: 1.12,
        zoom: 1.54,
        pan: [-0.09, 0.07],
        ..Default::default()
    };
    let raw = make(&doc, &book, v).unwrap();
    let rev = revision();
    let bytes = raw.encode(&rev).unwrap();
    let stand = Ready::decode(&bytes, &rev).unwrap();
    assert_eq!(v, stand.view);
    assert_eq!(bytes, stand.encode(&rev).unwrap());
    assert_eq!(raw.frame.markers.len(), stand.frame.markers.len());
    for i in 0..12 {
        let angle = i as f32 * 0.52;
        let a = Camera::new(&raw.frame, angle, v.pitch, 1024, 640);
        let b = Camera::new(&stand.frame, angle, v.pitch, 1024, 640);
        for (pt, _, _) in &raw.frame.markers {
            let d = a.project(*pt) - b.project(*pt);
            assert!(d.len() < 1e-5)
        }
    }
}
#[test]
fn fremde_revision_kaputte_groessen_und_manipulierte_werte_sind_unbrauchbar() {
    let (d, b) = crate::wohnhaus::project().unwrap();
    let v = View::default();
    let r = revision();
    let bytes = make(&d, &b, v).unwrap().encode(&r).unwrap();
    for i in 0..40 {
        assert!(Ready::decode(&bytes[..i], &r).is_none())
    }
    let mut other = r.clone();
    other.number += 1;
    assert!(Ready::decode(&bytes, &other).is_none());
    other.number -= 1;
    other.digest = "e".repeat(64);
    assert!(Ready::decode(&bytes, &other).is_none());
    for i in [0, 5, 8, 16, bytes.len() / 2, bytes.len() - 1] {
        let mut data = bytes.clone();
        data[i] ^= 7;
        assert!(Ready::decode(&data, &r).is_none())
    }
    let mut body = bytes[..bytes.len() - 32].to_vec();
    body[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
    let hash = Sha256::digest(&body);
    body.extend_from_slice(&hash);
    assert!(Ready::decode(&body, &r).is_none());
    assert!(!View {
        zoom: f32::NAN,
        ..v
    }
    .valid());
    assert!(!View { pitch: 1.99, ..v }.valid());
}
#[test]
fn kamera_nur_mit_passender_ebene_und_passendem_dateistand_laden() {
    let area = Area::new();
    let path = area.0.join("Quelle.kplan");
    fs::write(&path, [0]).unwrap();
    let a = Address::new(&area.0, &path).unwrap();
    let r = revision();
    let (d, b) = crate::wohnhaus::project().unwrap();
    let v = View::default();
    let bytes = make(&d, &b, v).unwrap().encode(&r).unwrap();
    a.ensure().unwrap();
    fs::write(&a.file, &bytes).unwrap();
    assert_eq!(a.load(&r).unwrap().view, v);
    let next = View {
        yaw: 1.12,
        zoom: 0.97,
        ..v
    };
    a.update(&r, next).unwrap();
    assert_eq!(a.load(&r).unwrap().view, next);
    a.update(&r, View { level: 4, ..next }).unwrap();
    assert_eq!(a.load(&r).unwrap().view, v);
    fs::write(&a.pose, b"kurz").unwrap();
    assert_eq!(a.load(&r).unwrap().view, v);
    let mut wrong = r.clone();
    wrong.number = 8;
    assert!(a.load(&wrong).is_none());
    fs::write(&a.file, &bytes[..bytes.len() - 1]).unwrap();
    assert!(a.load(&r).is_none());
}
#[test]
fn gespeicherte_ansicht_enthaelt_den_luftraum() {
    use crate::{
        kern::Pt,
        teilgeschoss::{Art, Auftrag},
    };
    let area = Area::new();
    let path = area.0.join("Luftraum.kplan");
    // Nur die Dateigröße entscheidet hier über den schnellen Einstieg.
    fs::File::create(&path).unwrap().set_len(THRESHOLD).unwrap();
    let mut p = crate::teilgeschoss::plattentest::haus_ohne_decken();
    let kontur = [(0.5, 0.5), (4., 0.5), (4., 2.5), (0.5, 2.5)];
    Auftrag::Bereich {
        art: Art::Luftraum,
        ebene: 0,
        bis: None,
        kontur: kontur.map(|(x, y)| Pt::new(x, y)).to_vec(),
    }
    .ausfuehren(&mut p)
    .unwrap();
    let r = revision();
    let mut composer = Composer::default();
    composer.queue(&p, &area.0, &path, &r);
    let result = composer.write.as_ref().unwrap().rx.recv().unwrap();
    assert!(result.unwrap() > 0);
    let stored = Address::new(&area.0, &path).unwrap().load(&r).unwrap();
    assert!(!stored.outdated);
    let file = stored.encode(&r).unwrap();
    let v = stored.view;
    assert_eq!(file, make(&p.doc, &p.book, v).unwrap().encode(&r).unwrap());
    p.book.teilebenen = Default::default();
    assert_ne!(file, make(&p.doc, &p.book, v).unwrap().encode(&r).unwrap());
}
#[test]
fn schneller_einstieg_holt_getrennte_daten_und_schuetzt_vor_ersatz() {
    let area = Area::new();
    let path = area.0.join("Plan.kplan");
    let (d, b) = crate::wohnhaus::project().unwrap();
    let rev = modellkern::save(&path, &d, &b, None).unwrap().revision;
    let stop = AtomicBool::new(false);
    let mut called = false;
    let (loaded, book, r, session) = modellkern::load_open(&path, &stop, |db, early, n| {
        assert_eq!(&rev, early);
        assert_eq!(n, 116);
        let (first, b) = modellkern::initial_floors(db, &stop).unwrap();
        assert!(b.house.is_some());
        assert!(!first.items.is_empty());
        called = true;
    })
    .unwrap();
    drop(session);
    assert!(called);
    assert_eq!(d, loaded);
    assert_eq!(b, book);
    assert_eq!(r, rev);
    let v = modellkern::load_open(&path, &stop, |_, _, _| stop.store(true, Ordering::Relaxed));
    assert!(matches!(v,Err(s) if s.contains("abgebrochen")));
    stop.store(false, Ordering::Relaxed);
    let db = rusqlite::Connection::open(&path).unwrap();
    db.execute(
        "UPDATE objects SET body=X'7B7D' WHERE token=(SELECT min(token) FROM objects)",
        [],
    )
    .unwrap();
    drop(db);
    let mut visited = false;
    let v = modellkern::load_open(&path, &stop, |_, _, _| visited = true);
    assert!(visited);
    assert!(v.is_err())
}
#[test]
fn hintergrund_ohne_gpu_ignoriert_cache_und_haelt_den_altstand_bei_fehlern() {
    let area = Area::new();
    let path = area.0.join("Defekt.kplan");
    fs::write(&path, b"keine Datenbank").unwrap();
    let c = Context::default();
    let mut p = Plan::new(&c);
    p.sample_house();
    let prior = (p.doc.clone(), p.book.clone(), p.back.len());
    let mut job = Open::begin(&area.0, &path, false, false).unwrap();
    let start = Instant::now();
    loop {
        let mut done = None;
        let _ = c.run(Default::default(), |c| done = job.poll(c, &p));
        if let Some(result) = done {
            assert!(result.is_err());
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(10));
        std::thread::sleep(Duration::from_millis(2))
    }
    assert_eq!((p.doc, p.book, p.back.len()), prior)
}
