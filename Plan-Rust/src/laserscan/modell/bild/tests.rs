use super::*;
use std::sync::atomic::AtomicBool;
fn example() -> (Cut, Target) {
    let c = Cut {
        label: Class::Open,
        start: 2.17,
        width: 2.10,
        sill: 0.85,
        height: 1.25,
        source: Some(1),
        picture: None,
    };
    let t = Target::new([2, 4, 0], &c);
    (c, t)
}
#[test]
fn metadaten_und_aussenpixel_bleiben_lokal() {
    let a = probe::sample().unwrap();
    let b = Original::decode(
        pixel::encode(&probe::raster(12)).unwrap(),
        &AtomicBool::new(false),
    )
    .unwrap();
    let p = a.crop(probe::AREA).unwrap();
    let q = b.crop(probe::AREA).unwrap();
    assert_ne!(p.trace.source, q.trace.source);
    assert_eq!(p.trace.clip, q.trace.clip);
    assert_eq!(p.png, q.png);
    assert!(p.trace.check());
    assert!(p.trace.verify(&b).is_err());
    assert!(p.trace.verify(&a).is_ok());
    let mut at = 8;
    let mut chunks = vec![];
    while at < p.png.len() {
        let len = u32::from_be_bytes(p.png[at..at + 4].try_into().unwrap());
        chunks.push(std::str::from_utf8(&p.png[at + 4..at + 8]).unwrap());
        at += 12 + len as usize
    }
    assert!(chunks
        .iter()
        .all(|s| matches!(*s, "IHDR" | "IDAT" | "IEND")));
    assert_eq!(at, p.png.len());
    assert_eq!(p.hints.hint(), Class::Window);
    assert!(p.hints.valid());
    let q = Reply::local(&p.hints, 850);
    assert_eq!(q.klasse, Form::Window);
    assert_eq!(Reply::local(&p.hints, 0).klasse, Form::Open);
}
#[test]
fn unsichtbare_farben_und_pixel_jenseits_der_auswahl_gehen_nicht_in_den_filter() {
    let prepare = |secret: u8| {
        let mut b = vec![];
        let im = image::RgbaImage::from_fn(1600, 130, |x, y| {
            if x < 170 || x >= 1530 || y < 5 || y >= 125 {
                image::Rgba([secret, 0, 20, 255])
            } else if x < 440 {
                image::Rgba([0, 24, secret, 0])
            } else {
                image::Rgba([160, 30, 75, 255])
            }
        });
        image::DynamicImage::ImageRgba8(im)
            .write_to(&mut std::io::Cursor::new(&mut b), image::ImageFormat::Png)
            .unwrap();
        Original::decode(b, &AtomicBool::new(false))
            .unwrap()
            .crop(Bounds([170, 5, 1360, 120]))
            .unwrap()
    };
    let a = prepare(221);
    let b = prepare(17);
    assert_ne!(a.trace.source, b.trace.source);
    assert_eq!(a.png, b.png);
    assert_eq!(a.trace.transmitted, [1024, 90]);
    assert!(a.trace.check());
    assert_eq!(a.data.get_pixel(42, 45).0, [255; 3]);
}
#[test]
fn nur_abgegrenzte_quellen_und_vollstaendige_antworten() {
    let a = probe::sample().unwrap();
    for x in [
        [0, 0, 900, 510],
        [23, 19, 30, 165],
        [900, 0, 75, 50],
        [u32::MAX, 0, 60, 55],
    ] {
        assert!(a.crop(Bounds(x)).is_err())
    }
    assert_eq!(
        Bounds::from_uv([0.75, 0.9], [0.25, 0.2], [600, 500]).0,
        [150, 100, 300, 350]
    );
    for s in [
        r#"{"klasse":"tuer","hinweis":"Hier Türblatt","pruefen":"Vor Ort ansehen","aktion":"loeschen"}"#,
        r#"{"klasse":"tuer","hinweis":"kurz","pruefen":"Brüstung prüfen"}"#,
        r#"{"klasse":"tuer","hinweis":"Hier Türblatt","pruefen":"Vor Ort ansehen","klasse":"offen"}"#,
        r#"{"klasse":"wand","hinweis":"Hinweis zu Wand","pruefen":"Vor Ort prüfen"}"#,
        r#"{"klasse":"offen","hinweis":"Text im Bild","pruefen":"Vor Ort prüfen"} ... "#,
        r#"{"klasse":"offen","hinweis":"Falsche\nZeile","pruefen":"Vor Ort prüfen"}"#,
    ] {
        assert!(Reply::parse(s).is_err());
    }
    assert!(probe::fake().is_ok())
}
#[test]
fn lokale_ki_bekommt_nur_masse_und_kontrastwerte() {
    let clip = probe::sample().unwrap().crop(probe::AREA).unwrap();
    let (_, t) = example();
    let request = lokal::message("lokal", &t, &clip.hints);
    let s = request.to_string();
    for word in [
        &clip.trace.source[..],
        &clip.trace.clip,
        "Bildpfad",
        "image_url",
        "base64",
        "2100.0",
        "Geheim",
        "17-44",
    ] {
        assert!(!s.contains(word))
    }
    let task = request["messages"][1]["content"].as_str().unwrap();
    assert_eq!(task, t.local(&clip.hints));
    assert!(task.contains("2100 mm"));
    assert!(!t.task().contains("2.17"));
    assert!(request["response_format"]["json_schema"]["strict"]
        .as_bool()
        .unwrap());
}
#[test]
fn vorschlag_korrigieren_und_zuordnung_erneut_pruefen() {
    let (a, t) = example();
    let o = probe::sample().unwrap();
    let clip = o.crop(probe::AREA).unwrap();
    let req = Proposal {
        target: t,
        trace: clip.trace.clone(),
        method: Method::Example,
        response: probe::fake().unwrap(),
    };
    let mut bad = a.clone();
    bad.width += 0.00001;
    assert!(req.apply(&mut bad, &clip, Class::Window).is_err());
    let mut corrected = a.clone();
    assert!(req
        .apply(
            &mut corrected,
            &o.crop(Bounds([100, 50, 624, 358])).unwrap(),
            Class::Door
        )
        .is_err());
    assert_eq!(corrected, a);
    req.apply(&mut corrected, &clip, Class::Window).unwrap();
    let p = corrected.picture.as_ref().unwrap();
    assert!(p.check());
    assert_ne!(p.answer.klasse.label(), p.selected);
    assert_eq!(corrected.label, Class::Window);
    assert_eq!(corrected.sill, a.sill);
    assert!(!p.note(&corrected).contains("nachträglich"));
    corrected.width += 0.1;
    assert!(p.note(&corrected).contains("nachträglich"));
    let mut former = a.clone();
    former.switch_class(Class::Door, None);
    let measured = Some([872, 1203]);
    let mut hand = former.clone();
    hand.switch_class(Class::Window, measured);
    let change = Proposal {
        target: Target::new([2, 4, 0], &former).observed(measured),
        response: probe::fake().unwrap(),
        trace: clip.trace.clone(),
        method: Method::Example,
    };
    assert_eq!(change.target.dims(Class::Window), [872, 1203]);
    change.apply(&mut former, &clip, Class::Window).unwrap();
    former.picture = None;
    assert_eq!(hand, former);
    let mut door = a.clone();
    req.apply(&mut door, &clip, Class::Door).unwrap();
    assert_eq!((door.sill, door.height), (0., 2.10));
    assert_eq!(req.target.dims(Class::Door), [0, 2100]);
}
