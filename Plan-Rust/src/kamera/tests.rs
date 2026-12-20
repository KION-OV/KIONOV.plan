use super::*;
use crate::app::Plan;
use eframe::egui::Context;
use std::sync::atomic::AtomicBool;
fn truth() -> (Lens, Vec<Photo>) {
    let data: serde_json::Value =
        serde_json::from_str(include_str!("../../Test/AUF-05/Sollwerte.json")).unwrap();
    let l: Lens = serde_json::from_value(data["camera"].clone()).unwrap();
    let images = data["views"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| Photo {
            name: s["file"].as_str().unwrap().to_string(),
            digest: s["sha256"].as_str().unwrap().into(),
            size: l.size,
            centers: serde_json::from_value(s["centers"].clone()).unwrap(),
        })
        .collect();
    (l, images)
}
fn compare(a: Lens, b: Lens, intrinsic: f64, relative: f64) {
    for (i, (a, b)) in a.parameters().into_iter().zip(b.parameters()).enumerate() {
        let limit = if i < 4 { intrinsic / 1280. } else { relative };
        assert!(
            (a - b).abs() < limit,
            "Parameter {i} · {a} / {b}, Grenze {limit}"
        )
    }
}
#[test]
fn zehn_geneigte_felder_rekonstruieren_brennweite_hauptpunkt_und_verzeichnung() {
    let (lens, photos) = truth();
    let (l, v) = ausgleich::fit(&photos, &AtomicBool::new(false)).unwrap();
    compare(lens, l, 0.001, 0.00001);
    let q = quality(l, &v).unwrap();
    assert_eq!((q.train, q.hold), (370, 110));
    assert!(q.worst < 0.0001, "{q:?}");
    assert!(lens.project([0., 0., 0.]).is_none());
    assert!(lens.project([0., 0., -1.]).is_none());
    for x in 0..=32 {
        for y in 0..=24 {
            let u = [x as f64 * 40., y as f64 * 40.];
            let ray = l.ray(u).unwrap();
            assert!(distance(l.pixel(ray), u) < 1e-7);
            assert!(distance(lens.pixel(ray), u) < 0.001)
        }
    }
}
#[test]
fn rueckgehaltene_marken_veraendern_die_schaetzung_nicht() {
    let (_, mut p) = truth();
    let stop = AtomicBool::new(false);
    let (l, _) = ausgleich::fit(&p, &stop).unwrap();
    for photo in &mut p {
        for (i, v) in photo.centers.iter_mut().enumerate() {
            if control(i) {
                v[1] += 1.2;
            }
        }
    }
    let (m, samples) = ausgleich::fit(&p, &stop).unwrap();
    assert_eq!(l, m);
    let q = quality(m, &samples).unwrap();
    assert!((q.p95 - 1.2).abs() < 1e-4);
    p[3].centers[6][1] += 6.;
    assert!(ausgleich::fit(&p, &stop)
        .unwrap_err()
        .contains("Bildprüfung"));
}
#[test]
fn fehlende_perspektive_beschaedigte_aufnahme_und_abbruch() {
    let (_, mut p) = truth();
    assert!(ausgleich::fit(&p, &AtomicBool::new(true)).is_err());
    let stop = AtomicBool::new(false);
    assert!(ausgleich::fit(&p[..4], &stop).is_err());
    let mut k = p.clone();
    k[1].size = [1440, 1080];
    assert!(ausgleich::fit(&k, &stop).is_err());
    k = p.clone();
    k[2].digest = p[1].digest.clone();
    assert!(ausgleich::fit(&k, &stop).is_err());
    for i in 1..p.len() {
        p[i].centers = p[0].centers.clone()
    }
    assert!(ausgleich::fit(&p, &stop).is_err());
    assert!(bilder::decode(vec![], &stop).is_err());
    assert!(bilder::decode(b"kein Foto".to_vec(), &stop).is_err());
    let mut l = Lens::default();
    l.k1 = -2.;
    assert!(l.validate().is_err());
    l.k1 = f64::NAN;
    assert!(l.validate().is_err());
}
#[test]
fn unabhaengige_png_und_jpeg_aus_rasterdateien_werden_ohne_messpunktdatei_gelesen() {
    let stop = AtomicBool::new(false);
    let (l, _) = truth();
    let mut photos = bilder::examples(&stop).unwrap();
    let raw = include_bytes!("../../Test/AUF-05/Messfeld/Feld-09.jpg");
    photos.push(bilder::Source::from_bytes("Feld-09.jpg", raw.to_vec(), &stop).unwrap());
    for f in &photos {
        assert!(f.active, "{} · {}", f.photo.name, f.error)
    }
    let p = photos.iter().map(|s| s.photo.clone()).collect::<Vec<_>>();
    let (result, samples) = ausgleich::fit(&p, &stop).unwrap();
    compare(l, result, 2.0, 0.02);
    assert!(quality(result, &samples).unwrap().p95 < 0.3);
    let a = &photos[0];
    let corners = [0, 7, 47, 40].map(|i| a.photo.centers[i]);
    let manual = messfeld::assign(corners, &a.marks).unwrap();
    assert_eq!(manual, a.photo.centers);
    let bad = [corners[0]; 4];
    assert!(messfeld::assign(bad, &a.marks).is_err());
}
#[test]
fn jpeg_orientierung_wird_vor_der_projektion_beruecksichtigt() {
    let raw = include_bytes!("../../Test/AUF-05/Messfeld/Feld-09.jpg");
    let mut v = raw[..2].to_vec();
    v.extend_from_slice(&[0xff, 0xe1, 0, 34]);
    v.extend_from_slice(b"Exif\0\0II");
    v.extend_from_slice(&[
        42, 0, 8, 0, 0, 0, 1, 0, 18, 1, 3, 0, 1, 0, 0, 0, 6, 0, 0, 0, 0, 0, 0, 0,
    ]);
    v.extend_from_slice(&raw[2..]);
    let photo = bilder::decode(v, &AtomicBool::new(false)).unwrap();
    assert_eq!([photo.width(), photo.height()], [960, 1280]);
}
#[test]
fn profil_wechseln_eingabe_pruefen_und_wiederherstellen() {
    let (l, photos) = truth();
    let stop = AtomicBool::new(false);
    let profile = Profile::fit("Test", 25., Origin::Example, &photos, &stop).unwrap();
    assert!(profile.usable(l.size).is_err());
    let manual = Profile {
        label: "Linse B".into(),
        lens: l,
        samples: vec![],
        spacing_mm: None,
        origin: Origin::Manual,
    };
    assert!(manual.usable([960, 1280]).is_err());
    assert_eq!(manual.usable(l.size).unwrap(), l);
    let mut p = Plan::new(&Context::default());
    p.sample_house();
    let before = p.book.clone();
    p.apply_camera(&before.cameras, profile.clone()).unwrap();
    assert!(p.apply_camera(&before.cameras, manual.clone()).is_err());
    let one = p.book.cameras.clone();
    p.apply_camera(&one, manual.clone()).unwrap();
    assert_eq!(p.book.cameras.items.len(), 2);
    assert_eq!(p.book.cameras.current(), Some(&manual));
    let bytes = crate::detail::encode(&p.doc, &p.book);
    let (_, book) = crate::detail::decode(bytes.as_bytes()).unwrap();
    assert_eq!(book, p.book);
    p.history(false);
    assert_eq!(p.book.cameras, one);
    p.history(false);
    assert_eq!(p.book, before);
    let mut bad = profile;
    bad.samples[0].photo.centers[1][0] += 8.;
    assert!(bad.validate().is_err());
    assert!(p.apply_camera(&before.cameras, bad).is_err());
    assert_eq!(p.book, before);
}
