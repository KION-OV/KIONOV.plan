//! Schachtgrube und gezeichnete Schachtwände. Sollwerte von Hand gerechnet,
//! siehe Plan-Rust/Test/BIM-16/Erschliessung.md.
use super::super::grube::Grube;
use super::*;
use crate::kern::{Item, Kind};

/// Der Fachauftrag nennt nur, was sich ändert.
fn aendern(p: &mut Plan, felder: Value) -> String {
    let v = json!({"auftrag": "schacht", "bauteil": "SC-01", "angabe": {"aufzug": felder}});
    (FACHAUFTRAG.ausfuehren)(p, &v.to_string()).unwrap()
}
fn grube(p: &Plan) -> Grube {
    p.book.erschliessung.schaechte[&1].angabe.grube(&p.book, &Hoehen::aus(&p.book)).unwrap()
}
fn abzug_unten(p: &Plan) -> f64 {
    abzug(&p.book, 0, &p.book.house.as_ref().unwrap().levels[0].plate.outline)
}
/// Aufzug ohne eigene Wände, wie zwischen gezeichneten Schachtwänden.
fn ohne_waende() -> Value {
    let mut v = probe::aufzug();
    v["angabe"]["wand"] = json!(0.);
    v["angabe"]["aufzug"].as_object_mut().unwrap().remove("sohle");
    v
}

/// Boden −3,00, Platte und Aufbau 0,30, Grube 1,20: Wände von −4,20 bis −3,30.
#[test]
fn grube_unter_der_platte_von_hand_gerechnet() {
    let mut p = leer();
    nah(abzug_unten(&p), 0.);
    tu(&mut p, &probe::aufzug());
    let g = grube(&p);
    nah(abzug_unten(&p), 1.6 * 1.8);
    assert_eq!((g.wand, g.dicke), (Some(0.2), Some(0.25)));
    // 2,00 · 2,20 − 1,60 · 1,80 = 1,52 m² auf 0,90 m.
    nah(Grube::volumen(&g.waende), 1.368);
    nah(Grube::volumen(&g.sohle), 2. * 2.2 * 0.25);
    nah(g.sohlflaeche(), 4.4);
    for k in &g.waende {
        nah(k.unten[0], -4.2);
        nah(k.oben[0], -3.3);
    }
    nah(g.sohle[0].unten[0], -4.45);
    nah(g.sohle[0].oben[0], -4.2);
    // Dickere Grubenwände: 2,20 · 2,40 = 5,28 m² Außenmaß.
    aendern(&mut p, json!({"grubenwand": 0.3}));
    let g = grube(&p);
    nah(Grube::volumen(&g.waende), (5.28 - 2.88) * 0.9);
    nah(Grube::volumen(&g.sohle), 5.28 * 0.25);
    // Der Aufzug und die Öffnungen darüber bleiben.
    nah(oeffnung(&p, Bauteil::Schacht(1)), 2.88);
    assert!(offen(&p).is_empty(), "{:?}", offen(&p));
    p.history(false);
    assert_eq!(grube(&p).wand, Some(0.2));
    p.history(false);
    nah(abzug_unten(&p), 0.);
}

/// Grube 0,20 in 0,30 Plattenpaket: 0,10 m bleiben als Sohle stehen.
#[test]
fn flache_grube_endet_in_der_platte() {
    let mut p = leer();
    let mut v = ohne_waende();
    v["angabe"]["aufzug"]["grube"] = json!(0.2);
    tu(&mut p, &v);
    let g = grube(&p);
    assert!(g.waende.is_empty() && g.offen().is_empty(), "{g:?}");
    nah(g.dicke.unwrap(), 0.1);
    nah(Grube::volumen(&g.sohle), 0.288);
    nah(g.sohle[0].unten[0], -3.3);
    nah(abzug_unten(&p), 2.88);
    // Eine 0,25 m dicke Sohle reicht 0,15 m unter die Platte.
    aendern(&mut p, json!({"sohle": 0.25}));
    nah(Grube::volumen(&grube(&p).sohle), 2.88 * 0.25);
    // Ohne Grube bleibt die Platte geschlossen.
    aendern(&mut p, json!({"grube": 0.}));
    nah(abzug_unten(&p), 0.);
}

/// Fehlende Dicken bleiben offen und erscheinen als offene Punkte.
#[test]
fn fehlende_dicken_bleiben_offen() {
    let mut p = leer();
    tu(&mut p, &ohne_waende());
    let texte = |p: &Plan| -> Vec<String> {
        offen(p).into_iter().filter(|b| b.thema == Thema::Grube).map(|b| b.text).collect()
    };
    assert_eq!(texte(&p), ["Die Dicke der Grubenwände ist offen", "Die Dicke der Grubensohle ist offen"]);
    assert!(grube(&p).waende.is_empty() && grube(&p).sohle.is_empty());
    let t = tabelle(&p.book, &p.book.meta).unwrap();
    let zeile = t.rows.iter().find(|r| r[1] == "Grubensohle SC-01").unwrap();
    assert_eq!((zeile[2].as_str(), zeile[6].as_str()), ("Dicke offen", ""));
    aendern(&mut p, json!({"sohle": 0.25, "grubenwand": 0.2}));
    assert!(texte(&p).is_empty(), "{:?}", offen(&p));
    for (feld, wert) in [("sohle", 0.01), ("grubenwand", 5.)] {
        let v = json!({"auftrag": "schacht", "bauteil": "SC-01", "angabe": {"aufzug": {feld: wert}}});
        let e = abgelehnt(&mut p, &v);
        assert!(e.contains("Die Dicke der Gruben"), "{e}");
    }
}
/// Ablehnung eines Auftrags, der nur die Änderung nennt.
fn abgelehnt(p: &mut Plan, v: &Value) -> String {
    let vorher = p.book.clone();
    let e = (FACHAUFTRAG.ausfuehren)(p, &v.to_string()).unwrap_err();
    assert!(p.book == vorher, "Eine Ablehnung ändert nichts");
    e
}

/// Dateien ohne die neuen Angaben bleiben unverändert lesbar.
#[test]
fn alte_und_neue_datei() {
    use crate::detail::{decode, encode};
    let mut p = leer();
    tu(&mut p, &ohne_waende());
    let alt = encode(&p.doc, &p.book);
    assert!(!alt.contains("\"sohle\"") && !alt.contains("\"grubenwand\"") && !alt.contains("\"vorplatzhoehe\""));
    let (d, b) = decode(alt.as_bytes()).unwrap();
    assert!(encode(&d, &b) == alt);
    aendern(&mut p, json!({"sohle": 0.25, "grubenwand": 0.3}));
    let (_, b) = decode(encode(&p.doc, &p.book).as_bytes()).unwrap();
    assert_eq!(b.erschliessung, p.book.erschliessung);
}

/// Der Agent nennt nur die neuen Dicken. Alles andere bleibt.
#[test]
fn grube_im_fachauftrag() {
    let mut p = leer();
    tu(&mut p, &ohne_waende());
    let vorher = p.book.erschliessung.schaechte[&1].angabe.clone();
    let auftrag = json!({"auftrag": "schacht", "bauteil": "SC-01",
        "angabe": {"aufzug": {"sohle": 0.25, "grubenwand": 0.3}}});
    (FACHAUFTRAG.ausfuehren)(&mut p, &auftrag.to_string()).unwrap();
    let mut soll = vorher.clone();
    let x = soll.aufzug.as_mut().unwrap();
    (x.sohle, x.grubenwand) = (Some(0.25), Some(0.3));
    assert_eq!(p.book.erschliessung.schaechte[&1].angabe, soll);
    p.history(false);
    assert_eq!(p.book.erschliessung.schaechte[&1].angabe, vorher);

    // Höhe und Quelle sind eine Angabe. Eine Teiländerung erbt keinen Beleg.
    let mut neu = json!({"auftrag": "schacht", "bauteil": "SC-01",
        "angabe": {"aufzug": {"vorplatzhoehe": {"hoehe": 2.2, "quelle": "", "stand": "Revision B"}}}});
    let e = abgelehnt(&mut p, &neu);
    assert!(e.contains("Quelle"), "{e}");
    neu["angabe"]["aufzug"]["vorplatzhoehe"]["quelle"] = json!("Prüfprotokoll Vorplatz");
    let v = (FACHAUFTRAG.vorschau)(&p, &neu.to_string()).unwrap();
    assert!(v.unsicher.iter().any(|t| t.contains("Prüfprotokoll Vorplatz") && t.contains("Revision B")));
    (FACHAUFTRAG.ausfuehren)(&mut p, &neu.to_string()).unwrap();
    let auszug = (FACHAUFTRAG.auszug)(&p).unwrap().to_string();
    assert!(auszug.contains("vorplatzhoehe") && !auszug.contains("Prüfprotokoll Vorplatz") && !auszug.contains("Revision B"));
    let stand = p.book.erschliessung.schaechte[&1].angabe.clone();
    neu["angabe"]["aufzug"]["vorplatzhoehe"] = json!({"hoehe": 2.5});
    abgelehnt(&mut p, &neu);
    aendern(&mut p, json!({"sohle": 0.25}));
    let wert = |p: &Plan| p.book.erschliessung.schaechte[&1].angabe.aufzug.as_ref().unwrap().vorplatzhoehe.clone();
    assert_eq!(wert(&p), stand.aufzug.unwrap().vorplatzhoehe);
    aendern(&mut p, json!({"vorplatzhoehe": null}));
    assert!(wert(&p).is_none());
    p.history(false);
    assert_eq!(wert(&p).unwrap().hoehe, 2.2);
}

/// Meldungen vor der Aufzugtür mit einer Wand auf `y` und einer Tür darin.
fn meldungen(y: f64, tuer: Option<(f64, f64, f64)>) -> usize {
    let mut p = leer();
    p.switch_floor(0);
    tu(&mut p, &ohne_waende());
    let teil = |id, kind, x0, x1, height, host| Item {
        id,
        kind,
        a: pt(x0, y),
        b: pt(x1, y),
        thick: 0.2,
        height,
        sill: 0.,
        host,
        ..Item::default()
    };
    p.doc.items.push(teil(900, Kind::Wall, 8.5, 11.1, 2.7, 0));
    if let Some((x0, x1, height)) = tuer {
        p.doc.items.push(teil(901, Kind::Door, x0, x1, height, 900));
    }
    offen(&p).iter().filter(|b| b.text.contains("vor der Aufzugtür")).count()
}

/// Gezeichnete Wand an der Türseite y = 8,80, mit und ohne Türöffnung. Der
/// Plan des Kellers ist aktiv, also betrifft es genau dessen Halt.
#[test]
fn gezeichnete_schachtwand_vor_der_tuer() {
    // Türmitte 9,80, lichte Breite 0,90, Höhe 2,10. Wandfläche an der Kontur.
    assert_eq!(meldungen(8.9, Some((9.35, 10.25, 2.1))), 0);
    assert_eq!(meldungen(8.9, None), 1, "Ohne Öffnung versperrt die Wand die Tür");
    assert_eq!(meldungen(8.9, Some((9.75, 10.65, 2.1))), 1, "Die Öffnung liegt daneben");
    assert_eq!(meldungen(8.9, Some((9.35, 10.25, 1.8))), 1, "Die Öffnung ist zu niedrig");
    assert_eq!(meldungen(9.6, Some((9.35, 10.25, 2.1))), 1, "Eine Wand im Vorplatz ist keine Schachtwand");
}
