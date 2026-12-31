//! BIM-16 · Abnahme vom Keller bis ins Dachgeschoss mit Treppe, Rampe und
//! Aufzug, Prüfung nach einer Deckenänderung, Rücknahme, Speichern und
//! abgelehnte Eingaben. Die Sollwerte sind von Hand gerechnet, siehe
//! Plan-Rust/Test/BIM-16/Erschliessung.md. Alle Maße sind frei gewählt.
use super::befund::{luecken, Befund, Thema};
use super::*;
use crate::app::Plan;
use crate::fensterprobe::erschliessungsbild as probe;
use crate::ifc_schema::Schema;
use crate::teilgeschoss::platte::abzug;
use eframe::egui::Context;
use serde_json::{json, Value};

mod agent;
pub(crate) mod bedienung;
mod grube;

fn pt(x: f64, y: f64) -> Pt {
    Pt::new(x, y)
}
fn nah(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} != {b}");
}
fn leer() -> Box<Plan> {
    let mut p = Box::new(Plan::new(&Context::default()));
    let (doc, book) = probe::modell();
    p.load_project(doc, book, "BIM-16");
    p
}
fn tu(p: &mut Plan, v: &Value) -> String {
    probe::auftrag(v).ausfuehren(p).unwrap()
}
fn nein(p: &mut Plan, v: &Value) -> String {
    let vorher = p.book.clone();
    let e = match Auftrag::aus_json(&v.to_string()) {
        Ok(a) => a.ausfuehren(p).unwrap_err(),
        Err(e) => return e,
    };
    assert!(e.ends_with("Keine Änderung."), "{e}");
    assert!(p.book == vorher, "Eine Ablehnung ändert nichts");
    e
}
fn voll() -> Box<Plan> {
    let mut p = leer();
    for v in [probe::rampe(), probe::aufzug(), probe::schacht()] {
        tu(&mut p, &v);
    }
    p
}
fn offen(p: &Plan) -> Vec<Befund> {
    befunde(&p.doc, &p.book)
}
fn themen(p: &Plan) -> Vec<Thema> {
    offen(p).iter().map(|b| b.thema).collect()
}
fn verlauf(p: &Plan) -> Verlauf {
    p.book.erschliessung.rampen[&1].angabe.verlauf(&Hoehen::aus(&p.book)).unwrap()
}
fn oeffnung(p: &Plan, b: Bauteil) -> f64 {
    p.book.teilebenen.bereiche[&p.book.erschliessung.bereich(b).unwrap()].flaeche()
}

/// Installationsschacht vom untersten ins nächste Geschoss, auch für die
/// Prüfung der 3D-Ansicht.
pub(crate) fn schacht_setzen(p: &mut Plan, lo: Pt, hi: Pt) {
    let angabe = Schachtangabe {
        name: String::new(),
        von: 0,
        bis: 1,
        kontur: vec![lo, pt(hi.x, lo.y), hi, pt(lo.x, hi.y)],
        wand: 0.1,
        aufzug: None,
    };
    Auftrag::Schacht { bauteil: None, angabe }.ausfuehren(p).unwrap();
}

/// Höhe 3,00 m. Die langen Abschnitte haben 17,25 m neben dem Eckpodest,
/// davon zwei Podeste mit 1,50 m: drei Läufe mit 4,75 m. Der Querlauf misst
/// 1,50 m. Zusammen 2 · 14,25 + 1,50 = 30,00 m und 10 %.
#[test]
fn rampe_mit_podesten_von_hand_gerechnet() {
    let mut p = leer();
    let h = Hoehen::aus(&p.book);
    for i in 0..4 {
        nah(h.z(i), 3. * (i as f64 - 1.));
        nah(h.decke_unten(i) - h.z(i), 2.7);
    }
    let text = tu(&mut p, &probe::rampe());
    let soll = "RA-01 · Kellerrampe angelegt · 10,00 % · Lauflänge 30,00 m · Podeste 6";
    assert!(text.contains(soll), "{text}");
    let v = verlauf(&p);
    nah(v.lauflaenge, 30.);
    nah(v.steigung, 0.1);
    assert_eq!((v.laeufe, v.podeste), (7, 6));
    nah(v.podestlaenge(), 9.);
    // (30 + 9) · 1,50 m. In der Neigung ist die Lauffläche √1,01-mal so groß.
    nah(v.grundflaeche(), 58.5);
    let schraeg = 1.01_f64.sqrt();
    nah(v.belag(), 45. * schraeg + 13.5);
    // Ganze Dicke 58,5 · 0,20. Am Antritt fehlt ein Keil von 2,00 m Länge.
    let volumen: f64 = v.koerper(0.2).iter().map(|k| k.volumen()).sum();
    nah(volumen, 11.4);
    // Zwei Seiten je Lauf und Zwischenpodest, zwei Seiten je Eckpodest.
    nah(v.seitenlaenge(), 60. * schraeg + 12. + 6.);
    // Unter 2,10 m ab z = 0,60 m, also nach 6,00 m Lauflänge bei x = 10,50 m.
    // 11,25 · 1,5 + 1,5 · 1,5 + 18,75 · 1,5
    nah(oeffnung(&p, Bauteil::Rampe(1)), 47.25);
    assert!(offen(&p).is_empty(), "{:?}", offen(&p));
}

/// Die Lauflinie knickt in der Mitte der Eckpodeste ab. Im oberen Geschoss
/// beginnt die Rampe am Rand der Öffnung bei x = 10,50 m.
#[test]
fn grundriss_zeigt_lauflinie_und_sichtbaren_teil() {
    use super::ansicht::{zeichnung, Form};
    let mut p = leer();
    tu(&mut p, &probe::rampe());
    let linien = |ebene: usize| -> Vec<Vec<Pt>> {
        let doc = p.book.house.as_ref().map_or(&p.doc, |h| h.doc(&p.doc, ebene));
        let plan = zeichnung(doc, &p.book, ebene);
        assert_eq!(plan.len(), 1);
        let formen = plan.into_iter().flat_map(|(_, f)| f);
        formen
            .filter_map(|f| match f {
                Form::Linie { punkte, .. } => Some(punkte),
                _ => None,
            })
            .collect()
    };
    for (ebene, beginn) in [(0, 3.), (1, 10.5)] {
        let alle = linien(ebene);
        let weg = alle.last().unwrap();
        assert!(weg[0].dist(pt(beginn, 2.)) < 1e-6, "{weg:?}");
        assert!(weg.last().unwrap().dist(pt(3., 5.)) < 1e-6, "{weg:?}");
        for ecke in [pt(21., 2.), pt(21., 5.)] {
            assert!(weg.iter().any(|p| p.dist(ecke) < 1e-6), "{ecke:?}: {weg:?}");
        }
        assert!(weg.windows(2).all(|w| (w[0].x - w[1].x).abs() < 1e-6 || (w[0].y - w[1].y).abs() < 1e-6), "{weg:?}");
        // Alles in der unteren Reihe beginnt am Antritt oder am Rand der Öffnung.
        let links = alle.iter().flatten().filter(|p| p.y < 3.).map(|p| p.x).fold(f64::MAX, f64::min);
        nah(links, beginn);
    }
}

/// Eine Rampe im selben Geschoss braucht keine Öffnung.
#[test]
fn rampe_im_selben_geschoss() {
    let mut p = leer();
    let gerade = json!({"auftrag": "rampe", "angabe": {"von": 1, "hoehe": 0.3,
        "punkte": [{"x": 3.0, "y": 2.0}, {"x": 8.0, "y": 2.0}], "breite": 1.2, "lauf": 6.0, "podest": 1.5, "dicke": 0.15,
        "grenze": {"steigung": 5.0, "quelle": "Synthetische Festlegung", "stand": "Fassung A"}}});
    tu(&mut p, &gerade);
    let v = verlauf(&p);
    nah(v.steigung, 0.06);
    assert_eq!((v.laeufe, v.podeste), (1, 0));
    assert!(p.book.teilebenen.is_empty());
    let b = offen(&p);
    assert_eq!(b.len(), 1, "{b:?}");
    assert_eq!(b[0].thema, Thema::Grenzwert);
    let soll = "6,00 %, höchstens 5,00 % (Synthetische Festlegung · Fassung A)";
    assert!(b[0].text.contains(soll), "{}", b[0].text);
    // Sie zählt nicht als Verbindung zwischen Geschossen.
    assert!(anlagen(&p.book).is_empty());
    assert!(uebersicht(&p.book)[1].hinauf.iter().all(|t| !t.contains("RA-01")));
}

/// Licht 1,60 × 1,80 m, Wände 0,20 m: Wandfläche 2,00 · 2,20 − 2,88 = 1,52 m².
/// Höhen 3,90 + 3 · 2,70 = 12,00 m, vier Türen mit 0,90 · 2,10 · 0,20 m³.
#[test]
fn schacht_und_aufzug_von_hand_gerechnet() {
    let mut p = leer();
    let text = tu(&mut p, &probe::aufzug());
    assert!(text.starts_with("Aufzug SC-01 angelegt"), "{text}");
    tu(&mut p, &probe::schacht());
    let h = Hoehen::aus(&p.book);
    let volumen = |id: u32| -> f64 {
        let a = &p.book.erschliessung.schaechte[&id].angabe;
        (0..4).map(|i| a.wandvolumen(i, &h)).sum()
    };
    // Unter dem Keller stehen Grubenwände, siehe tests/grube.rs.
    nah(volumen(1), 1.52 * 10.8 - 4. * 0.378);
    // 1,00 · 0,80 − 0,80 · 0,60 = 0,32 m² auf 4 · 2,70 m.
    nah(volumen(2), 0.32 * 10.8);
    nah(oeffnung(&p, Bauteil::Schacht(1)), 2.88);
    nah(oeffnung(&p, Bauteil::Schacht(2)), 0.48);
    let a = &p.book.erschliessung.schaechte[&1].angabe;
    assert_eq!(a.seitenname(a.aufzug.as_ref().unwrap().tuerseite), "unten");
    // Mitte der Tür (9,80 | 8,80), 0,20 m Wand und 0,75 m halbe Tiefe.
    nah(a.anschluss().unwrap().dist(pt(9.8, 9.75)), 0.);
    // Kabine mittig: x 9,25 bis 10,35 und y 7,20 bis 8,60.
    let k = a.kabine().unwrap().unwrap();
    let kleinst = |f: fn(&Pt) -> f64| k.iter().map(f).fold(f64::MAX, f64::min);
    nah(kleinst(|p| p.x), 9.25);
    nah(-kleinst(|p| -p.x), 10.35);
    nah(kleinst(|p| p.y), 7.2);
    nah(-kleinst(|p| -p.y), 8.6);
    assert!(offen(&p).is_empty(), "{:?}", offen(&p));
}

/// Abnahme der Roadmap: vom Keller zum Dach jede Ebene erschließen.
#[test]
fn abnahme_vom_keller_bis_ins_dachgeschoss() {
    let mut p = leer();
    let stand = |p: &Plan| {
        let s = uebersicht(&p.book);
        let erreichbar: Vec<bool> = s.iter().map(|s| s.erreichbar).collect();
        let stufenlos: Vec<bool> = s.iter().map(|s| s.stufenlos).collect();
        (erreichbar, stufenlos, luecken(&p.book, &s))
    };
    // Ohne Kellertreppe bleibt der Keller eine Lücke.
    let (erreichbar, stufenlos, text) = stand(&p);
    assert_eq!(erreichbar, [false, true, true, true]);
    assert_eq!(stufenlos, [false, true, false, false]);
    assert_eq!(text, format!("Ohne Verbindung: {}.", befund::geschoss(&p.book, 0)));
    tu(&mut p, &probe::rampe());
    let (erreichbar, stufenlos, text) = stand(&p);
    assert_eq!(erreichbar, [true; 4]);
    assert_eq!(stufenlos, [true, true, false, false]);
    assert!(text.starts_with("Alle Ebenen sind erreichbar, nur über Treppen: "), "{text}");
    tu(&mut p, &probe::aufzug());
    assert_eq!(stand(&p).1, [true; 4]);
    assert_eq!(stand(&p).2, "Alle Ebenen sind stufenlos erreichbar.");
    tu(&mut p, &probe::schacht());
    assert!(offen(&p).is_empty(), "{:?}", offen(&p));

    // Alle Decken sind an derselben Stelle offen.
    let h = p.book.house.as_ref().unwrap();
    let weg = |i: usize| abzug(&p.book, i, &h.levels[i].plate.outline);
    nah(weg(0), 2.88);
    nah(weg(1), 47.25 + 2.88 + 0.48);
    nah(weg(2), 3.36);
    nah(weg(3), 3.36);

    // Der Schnitt reicht von der Grubensohle bis zum Schachtkopf.
    let teile = schnitt(&p.book, pt(9.8, -1.), pt(9.8, 13.));
    let (u, o) = spanne(&teile).unwrap();
    nah(u, -3. - 1.2 - 0.25);
    nah(o, 6. + 2.7);
    let mut dreiecke = 0;
    flaechen(&p.book, 0., Some(0), |_, _| dreiecke += 1);
    assert!(dreiecke > 100, "{dreiecke}");
}

/// Abnahme der Roadmap: Öffnung und Kopfhöhe nach einer Änderung der Decke
/// erneut prüfen. Mit 2,40 m lichter Höhe steigt die Rampe 2,70 m auf 30 m.
#[test]
fn deckenaenderung_meldet_und_nachfuehren_behebt() {
    let mut p = voll();
    let vorher = p.book.clone();
    probe::lichte_hoehe(&mut p, 0, 2.4);
    let b = offen(&p);
    assert_eq!(themen(&p), [Thema::Steigung, Thema::Oeffnung, Thema::Kopfhoehe], "{b:?}");
    assert!(b.iter().all(|b| b.nachfuehrbar && b.bauteil == Bauteil::Rampe(1)));
    assert_eq!(b[0].text, "Die Steigung beträgt jetzt 9,00 % statt 10,00 %");
    // Offen ab 0,30 m Höhe: 3,333 m Lauflänge, x = 6,333 m.
    // (21,75 − 6,333) · 1,5 + 2,25 + 28,125 = 53,50 m².
    assert_eq!(b[1].text, "Die Deckenöffnung passt nicht mehr: 47,25 m² vorhanden, 53,50 m² nötig");
    // Am alten Rand liegt die Rampe 6,00 · 9 % = 0,54 m hoch.
    assert_eq!(b[2].text, "Kopfhöhe 1,86 m unter 2,10 m");
    let text = tu(&mut p, &json!({"auftrag": "nachfuehren"}));
    assert!(text.contains("RA-01") && text.contains("nachgeführt"), "{text}");
    assert!(offen(&p).is_empty(), "{:?}", offen(&p));
    assert!((oeffnung(&p, Bauteil::Rampe(1)) - 53.5).abs() < 1e-4);
    nah(p.book.erschliessung.rampen[&1].steigung, 0.09);
    assert!(nein(&mut p, &json!({"auftrag": "nachfuehren"})).contains("stimmen bereits"));

    // Zwei Schritte zurück, zwei wieder vor.
    let danach = p.book.clone();
    p.history(false);
    assert_eq!(themen(&p).len(), 3);
    p.history(false);
    assert!(p.book == vorher);
    p.history(true);
    p.history(true);
    assert!(p.book == danach);

    // Unter 2,10 m passt die Aufzugtür nicht mehr. Das ist nicht ableitbar.
    probe::lichte_hoehe(&mut p, 0, 2.05);
    let tuer = offen(&p).into_iter().find(|b| b.bauteil == Bauteil::Schacht(1)).unwrap();
    assert_eq!((tuer.thema, tuer.nachfuehrbar), (Thema::Hoehe, false));
    assert!(tuer.text.contains("Türhöhe 2,10 m"), "{}", tuer.text);
}

/// Mehrschichtige Decken erhalten dieselben Öffnungen und verlieren sie mit
/// dem Bauteil.
#[test]
fn mehrschichtige_decken_folgen() {
    use crate::platte::decke::{self, werkzeug};
    let mut p = leer();
    let typ = decke::deckentyp(werkzeug::STANDARDTYP).unwrap();
    for ebene in 1..4 {
        let h = p.book.house.as_ref().unwrap();
        decke::Auftrag::Anlegen {
            ebene,
            typ: typ.id.clone(),
            kontur: werkzeug::ausrichten(h.levels[ebene].plate.outline.clone()),
            unterkante: h.z(ebene) - typ.dicke(),
        }
        .ausfuehren(&mut p)
        .unwrap();
    }
    let ohne = p.book.decken.clone();
    let text = tu(&mut p, &probe::aufzug());
    assert!(text.ends_with("3 Decken nachgeführt"), "{text}");
    for d in p.book.decken.liste.values() {
        assert_eq!(d.oeffnungen.len(), 1);
        nah(crate::platte::flaeche(&d.oeffnungen[0].kontur), 2.88);
    }
    // Eine gelöschte Öffnung fällt auf und kommt mit dem Nachführen zurück.
    let mut book = p.book.clone();
    let erste = *book.decken.liste.keys().next().unwrap();
    book.decken.liste.get_mut(&erste).unwrap().oeffnungen.clear();
    let b = befunde(&p.doc, &book);
    assert_eq!((b.len(), b[0].thema, b[0].nachfuehrbar), (1, Thema::Oeffnung, true), "{b:?}");
    assert_eq!(b[0].text, format!("Die Öffnung fehlt in D-{erste:02}"));
    let neu = Auftrag::Nachfuehren { bauteil: Some(Bauteil::Schacht(1)) }.anwenden(&book).unwrap();
    assert!(neu.decken == p.book.decken);
    tu(&mut p, &json!({"auftrag": "entfernen", "bauteil": "SC-01"}));
    assert!(p.book.decken == ohne);
    assert!(p.book.erschliessung.is_empty() && p.book.teilebenen.is_empty());
}

fn rechteckschacht(x0: f64, y0: f64, x1: f64, y1: f64) -> Value {
    json!({"auftrag": "schacht", "angabe": {"von": 0, "bis": 3, "wand": 0.1, "kontur": [
        {"x": x0, "y": y0}, {"x": x1, "y": y0}, {"x": x1, "y": y1}, {"x": x0, "y": y1}]}})
}

#[test]
fn ueberschneidungen_werden_genannt() {
    let schacht = rechteckschacht;
    let da = |p: &Plan, t: Thema, text: &str| {
        let b = offen(p);
        assert!(b.iter().any(|b| b.thema == t && b.text.contains(text)), "{text}: {b:?}");
    };
    let ug = befund::geschoss(&leer().book, 0);
    // Unter dem Lauf ohne Öffnung stört der Schacht nur die Rampe selbst.
    let mut p = leer();
    tu(&mut p, &probe::rampe());
    tu(&mut p, &schacht(6., 1.6, 7., 2.4));
    da(&p, Thema::Bauteil, &format!("Überschneidet SC-01 in {ug}"));
    // Zwei Öffnungen an derselben Stelle zählten doppelt.
    assert!(nein(&mut p, &schacht(14., 1.6, 15., 2.4)).contains("überdeckt"));

    let mut p = leer();
    tu(&mut p, &schacht(-1., 6., 0.6, 7.));
    da(&p, Thema::Wand, "Überschneidet eine Wand");
    da(&p, Thema::Rand, "Ragt über den Plattenrand");
    let mut p = leer();
    tu(&mut p, &schacht(4., 9.2, 5., 9.9));
    da(&p, Thema::Treppe, "Überschneidet eine Treppe in EG");
    tu(&mut p, &schacht(4.5, 8.7, 5.5, 9.15));
    da(&p, Thema::Bauteil, "Überschneidet SC-02");

    // Tür zur Rampe und ein Schachtkopf über der Decke.
    let mut p = leer();
    tu(&mut p, &probe::rampe());
    let mut v = probe::aufzug();
    v["angabe"]["aufzug"]["tuerseite"] = json!(0);
    v["angabe"]["aufzug"]["kopf"] = json!(3.4);
    tu(&mut p, &v);
    da(&p, Thema::Halt, &format!("{ug}: Eine Rampe liegt vor der Aufzugtür"));
    da(&p, Thema::Halt, "EG: Der Boden fehlt vor der Aufzugtür");
    da(&p, Thema::Kopf, "Der Schachtkopf braucht 3,40 m");
    assert_eq!(offen(&p).len(), 3, "{:?}", offen(&p));
    // Ab dem Erdgeschoss liegt die Grube im Keller.
    v = probe::aufzug();
    v["angabe"]["von"] = json!(1);
    v["angabe"]["aufzug"]["halte"] = json!([1, 2, 3]);
    v["bauteil"] = json!("SC-01");
    tu(&mut p, &v);
    da(&p, Thema::Grube, &format!("Die Schachtgrube ragt 1,20 m nach {ug}"));
}

#[test]
fn ablehnungen_lassen_das_projekt_unveraendert() {
    let mut p = voll();
    let mit = |mut v: Value, pfad: &str, wert: Value| {
        *v.pointer_mut(pfad).unwrap() = wert;
        v
    };
    let linie = |k: &[(f64, f64)]| -> Value { k.iter().map(|(x, y)| json!({"x": x, "y": y})).collect() };
    let quer = linie(&[(3., 2.), (9., 4.)]);
    let kurz = linie(&[(3., 2.), (5., 2.)]);
    let eng = linie(&[(3., 2.), (9., 2.), (9., 3.), (3., 3.)]);
    let mut anders = probe::rampe();
    anders["bauteil"] = json!("SC-01");
    let mut gleich = probe::aufzug();
    gleich["bauteil"] = json!("SC-01");
    for (v, text) in [
        (mit(probe::rampe(), "/angabe/punkte", quer), "nur waagrecht und senkrecht"),
        (mit(probe::rampe(), "/angabe/punkte", kurz), "% steil"),
        (mit(probe::rampe(), "/angabe/punkte", eng), "Zwischen zwei Richtungswechseln"),
        (mit(probe::rampe(), "/angabe/von", json!(3)), "liegt keines"),
        (mit(probe::rampe(), "/angabe/breite", json!(0.1)), "Die Breite liegt zwischen 0,3 und 20 m"),
        (mit(probe::aufzug(), "/angabe/aufzug/kabine_breite", json!(1.8)), "passt nicht in den Schacht"),
        (mit(probe::aufzug(), "/angabe/aufzug/tuer_breite", json!(1.7)), "passt nicht in die Schachtseite"),
        (mit(probe::aufzug(), "/angabe/aufzug/tuer_hoehe", json!(2.8)), "überschreitet die lichte Höhe"),
        (mit(probe::aufzug(), "/angabe/aufzug/halte", json!([0, 1, 2])), "am obersten Halt"),
        (mit(probe::schacht(), "/angabe/bis", json!(0)), "mindestens zwei"),
        (anders, "SC-01 ist keine Rampe"),
        (gleich, "unverändert"),
        (json!({"auftrag": "entfernen", "bauteil": "RA-07"}), "RA-07 gibt es nicht"),
        (json!({"auftrag": "entfernen", "bauteil": "X"}), "keine Kennung"),
        (json!({"auftrag": "schleuse"}), "unlesbar"),
    ] {
        let e = nein(&mut p, &v);
        assert!(e.contains(text), "{text}: {e}");
    }
    // Die geführte Öffnung ist kein Luftraum von Hand.
    let id = p.book.teilebenen.bereiche.values().find(|b| b.art == Art::Schacht).unwrap().id;
    let e = crate::teilgeschoss::Auftrag::Bis { bereich: id, bis: 1 }.ausfuehren(&mut p).unwrap_err();
    assert!(e.contains("folgt ihrem Schacht"), "{e}");
    // Eine Datei ohne die zugehörige Öffnung ist unbrauchbar.
    let mut book = p.book.clone();
    book.teilebenen.bereiche.clear();
    let e = crate::detail::decode(crate::detail::encode(&p.doc, &book).as_bytes()).err().expect("abgelehnt");
    assert!(e.contains("Die zugehörige Deckenöffnung fehlt"), "{e}");
}

#[test]
fn speichern_oeffnen_und_alte_datei() {
    use crate::detail::{decode, encode};
    let ohne = leer();
    let alt = encode(&ohne.doc, &ohne.book);
    assert!(!alt.contains("erschliessung"), "Ohne Bauteile steht das Feld nicht in der Datei");
    let (d, b) = decode(alt.as_bytes()).unwrap();
    assert!(encode(&d, &b) == alt);
    let p = voll();
    let neu = encode(&p.doc, &p.book);
    let (d, b) = decode(neu.as_bytes()).unwrap();
    assert_eq!(b.erschliessung, p.book.erschliessung);
    assert!(b.teilebenen == p.book.teilebenen);
    assert!(encode(&d, &b) == neu);
    assert!(befunde(&d, &b).is_empty());
}

#[test]
fn neue_geschossordnung_nimmt_die_bauteile_mit() {
    use crate::stapel::{prepare, Mode, Request};
    let mut p = voll();
    let vorher = p.book.clone();
    let einfuegen = |destination: usize| Request {
        mode: Mode::Insert,
        source: 1,
        destination,
        name: "Neu".into(),
        clear: 2.7,
    };
    let neu = prepare(p.doc.clone(), p.book.clone(), &einfuegen(0)).map_err(|e| e.to_string()).unwrap();
    p.commit_stack(neu).unwrap();
    let e = &p.book.erschliessung;
    assert_eq!(e.rampen[&1].angabe.von, 1);
    let a = &e.schaechte[&1].angabe;
    assert_eq!((a.von, a.bis, a.aufzug.as_ref().unwrap().halte.clone()), (1, 4, vec![1, 2, 3, 4]));
    let b = &p.book.teilebenen.bereiche[&e.schaechte[&1].bereich];
    assert_eq!((b.ebene, b.bis), (1, 4));
    // Unter der Schachtgrube liegt jetzt ein Geschoss.
    assert_eq!(themen(&p), [Thema::Grube], "{:?}", offen(&p));
    p.history(false);
    assert!(p.book == vorher);
    // Zwischen den Enden der Rampe geht es nicht.
    let e = prepare(p.doc.clone(), p.book.clone(), &einfuegen(1)).map(|_| ()).unwrap_err();
    assert!(e.contains("keine benachbarten Geschosse"), "{e}");
    let e = Erschliessung::umordnen(&mut p.book.clone(), &[Some(0), Some(1), Some(2), None]).unwrap_err();
    assert!(e.contains("gelöschten Geschoss"), "{e}");
}

#[test]
fn mengen_in_vier_sprachen() {
    let mut p = voll();
    assert!(tabelle(&leer().book, &p.book.meta).is_none());
    for lang in 0..4 {
        p.book.meta.lang = lang;
        let t = tabelle(&p.book, &p.book.meta).unwrap();
        // Rampe und Handlauf, zweimal Schacht mit vier Wandzeilen, drei Zeilen
        // der Schachtgrube, sieben Öffnungen.
        assert_eq!(t.rows.len(), 2 + 2 * 5 + 3 + 7);
        assert!(t.rows.iter().all(|r| r.len() == t.columns.len()));
        let soll = [
            ["30,00", "58,72", "11,400"],
            ["78,30", "", ""],
            ["9,00", "", ""],
            ["", "", "3,726"],
            ["", "", "3,726"],
        ];
        for (r, s) in t.rows.iter().zip(soll) {
            let s = s.map(|s| if lang == 2 { s.replace(',', ".") } else { s.to_owned() });
            assert_eq!(r[4..7], s);
        }
    }
    p.book.meta.lang = 0;
    let t = tabelle(&p.book, &p.book.meta).unwrap();
    assert_eq!(t.rows[0][2], "Breite 1,50 m · 10,00 % · 6 Podeste");
    assert_eq!(t.rows[1][3], "26");
    // Die Tabelle steht in der gemeinsamen Ausgabe.
    let alle = crate::mengen::tables(&p.doc, &p.book, &p.book.meta);
    assert!(alle.iter().any(|x| x.title == t.title));
}

#[test]
fn ifc_mit_rampe_aufzug_und_oeffnungen() {
    let (p, ohne) = (voll(), leer());
    for schema in Schema::ALLE {
        let zaehlen = |p: &Plan| {
            let (t, _) = crate::ifc_check::checked_schema(&p.doc, &p.book, &p.book.meta, schema).unwrap();
            ["RAMP", "RAMPFLIGHT", "TRANSPORTELEMENT", "RAILING", "WALL", "OPENINGELEMENT", "SLAB"]
                .map(|k| t.matches(&format!("=IFC{k}(")).count())
        };
        let (mit, vorher) = (zaehlen(&p), zaehlen(&ohne));
        let dazu: Vec<usize> = mit.iter().zip(vorher).map(|(a, b)| a - b).collect();
        // Zwei Schächte mit Wänden in vier Geschossen, dazu die Grubenwände.
        // Sieben Öffnungen und der Ausschnitt der Grube, je in Rohplatte und
        // Bodenaufbau. Sechs Podeste und die Grubensohle.
        assert_eq!(dazu, [1, 7, 1, 1, 9, 16, 7], "{schema:?}");
    }
}

/// BAA-03: Breite, Lauflänge und Halte kommen aus dem Bauteil.
#[test]
fn anlagen_fuer_die_barrierefreiheit() {
    use crate::barrierefrei::wege::Anlagenart;
    let p = voll();
    let a = anlagen(&p.book);
    assert_eq!(a.len(), 2, "Der Installationsschacht zählt nicht");
    let (id, rampe) = a.iter().find(|(_, a)| a.art == Anlagenart::Rampe).unwrap();
    assert_eq!(bauteil(*id), Some(Bauteil::Rampe(1)));
    nah(rampe.breite, 1.5);
    nah(rampe.lauf.unwrap(), 30.);
    let orte = rampe.lagen(&p.book);
    assert_eq!((orte[0].0, orte[1].0), (0, 1));
    nah(orte[0].1.dist(pt(2.15, 2.)), 0.);
    nah(orte[1].1.dist(pt(2.15, 5.)), 0.);
    // Läufe schräg, dazu 9,00 m Podeste und zweimal 0,85 m Zugang.
    nah(laufweg(&p.book, *id).unwrap().0, 30_f64.hypot(3.) + 9. + 1.7);
    let aufzug = a.values().find(|a| a.art == Anlagenart::Aufzug).unwrap();
    assert_eq!(aufzug.lagen(&p.book).len(), 4);
    nah(aufzug.breite, 0.9);
}
