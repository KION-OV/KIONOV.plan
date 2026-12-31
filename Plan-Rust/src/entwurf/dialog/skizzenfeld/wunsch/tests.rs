//! Synthetische Antworten auf natürliche Texte. Kein Modellaufruf.
use super::*;

#[test]
fn skizze_wunsch_nur_am_geprueften_stand() {
    let mut p = Plan::new(&Default::default());
    p.replace(Doc::default(), "Handskizze");
    let (s, grund) = crate::entwurf::skizze::grundstueck_l();
    let e = raumplan::Eingabe {
        auftrag: "Küche 11, Bad 6, Wohnen".into(),
        ersetzen: true,
        ..Default::default()
    };
    let text="Die Küche bitte auf vierzehn, das Bad auf acht Quadratmeter. Bitte alle Räume mit 85 Zentimeter breiten Türen verbinden.";
    let roh = r#"{"aendern":[{"name":"Küche","m2":14},{"name":"Bad","m2":8}],"verbinden":true,"tuerbreite_m":0.85}"#;
    let lauf = Lauf::neu(&p, &s, &e, text.to_owned(), SchrittAgent::Text(roh.into()));
    assert!(lauf.passt(&p, &s, &e, text));
    let mut andere = s.clone();
    andere.length += 0.1;
    assert!(!lauf.passt(&p, &andere, &e, text));
    assert!(!lauf.passt(&p, &s, &e, "Andere Anweisung"));
    let lies = |text: &str| Vorgabe::lesen(text, &s, &e, &p, Some(&grund));
    let Ergebnis::Eingabe(v) = lies(roh).unwrap() else {
        panic!()
    };
    assert_eq!(v.s, s);
    assert_eq!(v.e.innentuer, Some(0.85));
    assert!(!v.e.ersetzen && v.aufteilen);
    assert_eq!(
        raumliste::lesen(&v.e.auftrag).unwrap(),
        vec![
            ("Küche".into(), Some(14.)),
            ("Bad".into(), Some(8.)),
            ("Wohnen".into(), None)
        ]
    );
    assert!(matches!(
        lies(r#"{"frage":"Welches Zimmer soll größer werden?"}"#),
        Ok(Ergebnis::Frage(_))
    ));
    for bad in [
        r#"{"frage":"Welches?","haus":{"keller":true}}"#,
        r#"{"aendern":[{"name":"Küche","m2":-2}]}"#,
        r#"{"aendern":[{"name":"Bad","m2":6},{"name":"Bad","m2":8}]}"#,
        r#"{"aendern":[{"name":"Kind","m2":6}]}"#,
        r#"{"raeume":[{"name":"Bad"},{"name":"Kind"}],"ersetzen":true}"#,
        r#"{"oeffnung":{"art":"fenster","nummer":1,"hoehe_m":0.70}}"#,
        r#"{"haus":{"keller":false,"hoehe_ug_m":3.0}}"#,
        r#"{"haus":{"obergeschosse":600}}"#,
        r#"{"haus":{"dach":"flach","neigung_grad":30}}"#,
        r#"{"wände":[]}"#,
    ] {
        assert!(lies(bad).is_err(), "{bad}");
    }
    assert!(p.doc.items.is_empty() && p.book.site.is_empty());
    let mut raum = s.clone();
    raum.room = true;
    raum.locked = false;
    let single = |t: &str| Vorgabe::lesen(t, &raum, &Default::default(), &p, None);
    assert!(single(r#"{"oeffnung":{"art":"fenster","bruestung_m":0.75}}"#).is_err());
    let Ergebnis::Eingabe(z) =
        single(r#"{"oeffnung":{"art":"fenster","nummer":1,"bruestung_m":0.75}}"#).unwrap()
    else {
        panic!()
    };
    assert_eq!(z.s.profile[&0].bruestung, 0.75);
    assert!(raum.profile.is_empty());
    let Ergebnis::Eingabe(z) = single(r#"{"raeume":[{"name":"Arbeitszimmer","m2":30}]}"#).unwrap()
    else {
        panic!()
    };
    let b = z.s.prepare(&p, None, None).unwrap();
    assert_eq!(z.s.labels[0].1, "Büro");
    assert_eq!(z.s.soll, vec![30.]);
    let mob = |s: &str| Vorgabe::lesen(s, &z.s, &z.e, &p, None);
    for text in [
        r#"{"einrichten":[{"raum":"Büro","moebel":["Hochregal"]}]}"#,
        r#"{"einrichten":[{"raum":"Bad"}]}"#,
        r#"{"einrichten":[]}"#,
    ] {
        assert!(mob(text).is_err());
    }
    let Ergebnis::Eingabe(f) =
        mob(r#"{"einrichten":[{"raum":"Büro","moebel":["Regal"]}]}"#).unwrap()
    else {
        panic!()
    };
    let punkte = f.e.moebel.auftrag(&z.s).unwrap();
    assert_eq!(punkte.len(), 1);
    let stopp = std::sync::atomic::AtomicBool::new(false);
    let (mit, _) = Plan::skizze_einrichten(&b.doc, &b.book, 0, &punkte, &stopp).unwrap();
    assert!(b.book.volumes.furniture.is_empty());
    assert_eq!(mit.volumes.furniture.len(), 1);
    let (nochmals, _) = Plan::skizze_einrichten(&b.doc, &mit, 0, &punkte, &stopp).unwrap();
    assert_eq!(mit.volumes.furniture, nochmals.volumes.furniture);
    let mut neu = z.s.clone();
    neu.labels[0].1 = "Schlafen".into();
    assert!(f.e.moebel.auftrag(&neu).is_err());
    p.commit_identified(b.doc, mit, false).unwrap();
    assert!(!lauf.passt(&p, &s, &e, text));
    assert!(p.apply_step(false).unwrap());
    assert!(p.doc.items.is_empty() && !lauf.passt(&p, &s, &e, text));
}
