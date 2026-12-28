//! BIM-42 · Abnahme mit einer Halle 30 × 15 m und einer Tiefgarage mit 20
//! Stellplätzen. Die Sollwerte sind von Hand gerechnet, siehe
//! Plan-Rust/Test/BIM-42/Hallen-und-Tiefgaragen.md. Alle Maße sind frei
//! gewählt, Quellen in den Aufträgen sind Prüftexte.
use super::befund::{offene_vorgaben, Befund, Thema};
use super::huelle::Form;
use super::mengen::{positionen, stueckliste, Art};
use super::*;
use crate::app::Plan;
use crate::fensterprobe::hallenbild as probe;
use crate::ifc_schema::Schema;
use crate::kern::Doc;
use crate::stuetze::Traeger;
use eframe::egui::Context;
use serde_json::{json, Value};

mod agent;
mod bedienung;

fn nah(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} != {b}");
}
/// Projekt ohne Geschossmodell.
fn leer() -> Box<Plan> {
    let mut p = Box::new(Plan::new(&Context::default()));
    p.load_project(Doc::default(), Book::default(), "BIM-42");
    p
}
/// Prüfhaus mit Untergeschoss für die Garage.
fn haus() -> Box<Plan> {
    let mut p = Box::new(Plan::new(&Context::default()));
    let (doc, book) = probe::modell();
    p.load_project(doc, book, "BIM-42");
    p
}
/// Garage im Untergeschoss, Halle im Erdgeschoss neben dem Gebäude.
fn voll() -> Box<Plan> {
    let mut p = haus();
    tu(&mut p, &probe::garage(false));
    tu(&mut p, &probe::halle(1, 0., 22.));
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
fn offen(p: &Plan) -> Vec<Befund> {
    befunde(&p.doc, &p.book)
}
fn flaechen_von(p: &Plan) -> Vec<Bauflaeche> {
    p.book.hallenbau.hallen[&1].flaechen().unwrap().to_vec()
}
fn waende(p: &Plan) -> Vec<Bauflaeche> {
    flaechen_von(p).into_iter().filter(|f| !f.dach()).collect()
}
fn dach(p: &Plan) -> Bauflaeche {
    flaechen_von(p).into_iter().find(Bauflaeche::dach).unwrap()
}
fn zaehlen<'a>(f: impl IntoIterator<Item = &'a Bauflaeche>) -> [usize; 3] {
    let mut n = [0; 3];
    for s in f.into_iter().flat_map(|f| &f.stuecke) {
        n[match s.form {
            Form::Regel => 0,
            Form::Passstueck => 1,
            Form::Ausschnitt => 2,
        }] += 1;
    }
    n
}
fn summe(f: &[Bauflaeche], w: impl Fn(&Bauflaeche) -> f64) -> f64 {
    f.iter().map(w).sum()
}

/// Kleine Halle abseits des Gebäudes, auch für die Prüfung der 3D-Ansicht.
pub(crate) fn halle_setzen(p: &mut Plan) {
    let mut v = probe::halle(0, 60., 0.);
    v["angabe"]["achsen"]["anzahl"] = json!(2);
    // Mit nur einem Feld reicht die Platte von Außenkante zu Außenkante.
    v["angabe"]["wand"]["laenge"] = json!(7.0);
    probe::auftrag(&v).ausfuehren(p).unwrap();
}

/// Außen 30,64 × 15,64 m, Wandhöhe 6,00 + 0,90 m.
#[test]
fn halle_von_hand_gerechnet() {
    let mut p = leer();
    let text = tu(&mut p, &probe::halle(0, 0., 0.));
    assert_eq!(text, "Halle HA-01 · Lager angelegt · 30,00 × 15,00 m · 6 Rahmen im Abstand von 6,00 m");
    let w = waende(&p);
    let [l1, l2, g1, g2] = &w[..] else { panic!("Vier Wände") };
    for l in [l1, l2] {
        nah(l.laenge, 30.64);
        nah(l.hoehe, 6.9);
        nah(l.flaeche(), 211.416);
        assert_eq!(l.stuecke.len(), 35);
        nah(l.laengsfugen, 183.84);
        nah(l.stoesse, 27.6);
    }
    nah(g1.laenge, 15.4);
    nah(g1.flaeche(), 106.26);
    // Das Tor nimmt 4,00 × 4,50 m aus Giebel 2.
    nah(g2.flaeche(), 88.26);
    assert_eq!((g1.stuecke.len(), g2.stuecke.len()), (21, 25));
    nah(summe(&w, Bauflaeche::flaeche), 617.352);
    assert_eq!(zaehlen(&w), [91, 24, 1]);
    nah(summe(&w, |f| f.laengsfugen), 536.48);
    nah(summe(&w, |f| f.stoesse), 82.8);
    let ausschnitt = g2.stuecke.iter().find(|s| s.form == Form::Ausschnitt).unwrap();
    nah(ausschnitt.flaeche, 3.);
    assert_eq!(g2.kennung(ausschnitt), "G2-5-2");
    // Neben dem Tor bleiben 0,50 m links und rechts des mittleren Felds.
    let rest = g2.stuecke.iter().find(|s| (s.reihe, s.feld, s.teil) == (1, 2, 2)).unwrap();
    nah(rest.laenge, 0.5);
    assert_eq!(g2.kennung(rest), "G2-1-2-2");

    let d = dach(&p);
    nah(d.flaeche(), 479.2096);
    assert_eq!(zaehlen([&d]), [45, 3, 0]);
    nah(d.flaeche() + d.ueberdeckt(), 485.4656);
    nah(d.laengsfugen, 459.6);
    nah(d.stoesse, 31.28);

    // Stahl 617,352 · 0,0011 · 7,85 und Dämmung 617,352 · 0,1189 · 0,065.
    let m: f64 = w.iter().flat_map(Bauflaeche::stoffe).map(|s| s.masse.unwrap()).sum();
    nah(m, 5.33083452 + 4.771204932);
    // Ohne Herstellerangabe bleibt die Masse des Dachs offen.
    assert_eq!(d.stoffe()[0].masse, None);
    let v = offene_vorgaben(&p.book, Bauteil::Halle(1));
    assert_eq!(v, ["Dach: Flächengewicht des Trapezblechs nach Hersteller, die Masse fehlt"]);

    let t = &p.book.tragwerk;
    let h = Hoehen::aus(&p.book);
    assert_eq!((t.stuetzen.len(), t.traeger.len()), (16, 6));
    nah(t.stuetzen.values().map(|s| s.volumen(&h)).sum(), 15.36);
    nah(t.traeger.values().map(Traeger::volumen).sum(), 24.3);
    for b in t.traeger.values() {
        let (u, o) = b.z(&h);
        nah(u, 6.);
        nah(o, 6.9);
        let von = &t.stuetzen[&b.von.unwrap()];
        nah(von.fuss.dist(b.a), 0.);
        nah(von.z(&h).1, 6.);
    }
    assert!(offen(&p).is_empty(), "{:?}", offen(&p));
}

/// 6,00 auf 5,00 m: außen 25,64 m, die Plattenzahl bleibt.
#[test]
fn rahmenabstand_aendern_zuruecknehmen_und_erneut_oeffnen() {
    use crate::detail::{decode, encode};
    let mut p = leer();
    tu(&mut p, &probe::halle(0, 0., 0.));
    let vorher = p.book.clone();
    let mut v = probe::halle(0, 0., 0.);
    v["bauteil"] = json!("HA-01");
    v["angabe"]["achsen"]["abstand"] = json!(5.0);
    tu(&mut p, &v);
    let pruefen = |b: &Book| {
        let f = b.hallenbau.hallen[&1].flaechen().unwrap().to_vec();
        let (d, w): (Vec<_>, Vec<_>) = f.into_iter().partition(Bauflaeche::dach);
        nah(summe(&w, Bauflaeche::flaeche), 548.352);
        nah(d[0].flaeche(), 401.0096);
        assert_eq!((w.iter().map(|f| f.stuecke.len()).sum::<usize>(), d[0].stuecke.len()), (116, 48));
        // Dieselben Stützen und Binder, nur verschoben.
        assert_eq!(b.hallenbau.hallen[&1].teile, vorher.hallenbau.hallen[&1].teile);
        let letzter = &b.tragwerk.traeger[&b.hallenbau.hallen[&1].teile["B6"]];
        nah(letzter.a.x, 25.);
    };
    pruefen(&p.book);
    assert!(offen(&p).is_empty());
    let danach = p.book.clone();
    p.history(false);
    assert!(p.book == vorher, "Ein Schritt nimmt alles zurück");
    nah(summe(&waende(&p), Bauflaeche::flaeche), 617.352);
    p.history(true);
    assert!(p.book == danach);
    let datei = encode(&p.doc, &p.book);
    let (d, b) = decode(datei.as_bytes()).unwrap();
    assert!(encode(&d, &b) == datei);
    pruefen(&b);
}

/// Wandtafeln 20 cm im Raster 2,50 m, Hohldielen 20 cm im Raster 1,20 m.
#[test]
fn stahlbetonfertigteile_von_hand_gerechnet() {
    let mut p = leer();
    let mut v = probe::halle(0, 0., 0.);
    let a = &mut v["angabe"];
    a["oeffnungen"] = json!([]);
    a["wand"] = json!({"aufbau": {"art": "wandtafel", "dicke": 0.2}, "breite": 2.5, "laenge": 8.0, "fuge": 0.02,
        "verlegung": "stehend"});
    a["dach"] = json!({"aufbau": {"art": "hohldiele", "dicke": 0.2}, "breite": 1.2, "laenge": 6.5, "fuge": 0.02});
    tu(&mut p, &v);
    let w = waende(&p);
    assert_eq!(w.iter().map(|f| f.stuecke.len()).collect::<Vec<_>>(), [13, 13, 7, 7]);
    nah(summe(&w, Bauflaeche::flaeche), 632.592);
    let beton = |f: &[Bauflaeche]| -> Option<f64> { f.iter().flat_map(Bauflaeche::stoffe).map(|s| s.volumen).sum() };
    nah(beton(&w).unwrap(), 126.5184);
    let d = dach(&p);
    assert_eq!(zaehlen([&d]), [65, 5, 0]);
    nah(d.flaeche(), 477.3888);
    nah(d.laengsfugen, 400.4);
    nah(d.stoesse, 63.2);
    assert_eq!(beton(&[d]), None, "Ohne Hohlraumanteil bleibt die Menge offen");
    v["bauteil"] = json!("HA-01");
    v["angabe"]["dach"]["aufbau"]["hohlanteil"] = json!({"wert": 45.0, "quelle": "Prüfwert", "stand": "2026-12-28"});
    tu(&mut p, &v);
    nah(beton(&[dach(&p)]).unwrap(), 52.512768);
}

fn unterzug(p: &mut Plan) {
    let mut book = p.book.clone();
    let t = &mut book.tragwerk;
    let id = t.naechster_traeger();
    let traeger = Traeger {
        id,
        ebene: 0,
        a: Pt::new(12.65, 2.5),
        b: Pt::new(12.65, 13.5),
        querschnitt: Querschnitt::Rechteck { breite: 0.3, tiefe: 0.4 },
        unter_decke: 0.,
        stoff: "B".into(),
        typ: "T-Probe".into(),
        von: None,
        bis: None,
    };
    t.traeger.insert(id, traeger);
    p.try_commit_all(p.doc.clone(), book, false).unwrap();
}

/// Die dritte Stütze steht 0,30 m tief in Stellplatz 3.
#[test]
fn tiefgarage_nennt_den_zu_schmalen_stellplatz() {
    let mut p = haus();
    tu(&mut p, &probe::garage(false));
    let a = p.book.hallenbau.garagen[&1].angabe.clone();
    let plaetze = a.plaetze();
    assert_eq!((plaetze.len(), plaetze[19].nummer), (20, 20));
    nah(plaetze.iter().map(|p| p.feld.flaeche()).sum(), 250.);
    nah(a.gassen[0].feld().flaeche(), 151.8);
    assert!(offen(&p).is_empty(), "{:?}", offen(&p));

    let mut v = probe::garage(true);
    v["bauteil"] = json!("TG-01");
    tu(&mut p, &v);
    let b = offen(&p);
    assert_eq!(b.len(), 1, "{b:?}");
    assert_eq!((b[0].thema, b[0].nachfuehrbar), (Thema::Stellplatz, false));
    assert_eq!(
        b[0].text,
        "Stellplatz 3 wird durch S-03 zu schmal, es bleiben 2,20 m. Geplant sind 2,50 m, die Mindestbreite ist noch offen. Hindernis um 0,30 m versetzen oder den Stellplatz verschieben"
    );
    // Mit einer Projektvorgabe zählt nur sie.
    for (wert, soll) in [(2.1, 0), (2.3, 1)] {
        v["angabe"]["vorgaben"] = json!({"platzbreite": {"wert": wert, "quelle": "Prüfwert", "stand": "2026-12-28"}});
        tu(&mut p, &v);
        let b = offen(&p);
        assert_eq!(b.len(), soll, "{b:?}");
        assert!(b.iter().all(|b| b.text.contains("Gefordert sind 2,30 m (Prüfwert · 2026-12-28)")), "{b:?}");
    }
    let v = offene_vorgaben(&p.book, Bauteil::Garage(1));
    let soll = ["Mindestlänge der Stellplätze", "Mindestbreite der Fahrgassen", "Geforderte lichte Höhe", "Rampe oder andere Zufahrt"];
    assert_eq!(v, soll);
}

#[test]
fn stuetze_in_der_fahrgasse_und_ueberschneidungen() {
    let mut p = haus();
    let mut v = probe::garage(false);
    v["angabe"]["stuetzen"].as_array_mut().unwrap().push(probe::reihe(20., 5.4, 0., 1, 5.));
    tu(&mut p, &v);
    // Von 5,00 bis 5,55 m verstellt, bis zur anderen Seite bleiben 5,45 m.
    let b = offen(&p);
    assert_eq!(b.len(), 1, "{b:?}");
    assert!(b[0].text.starts_with("Fahrgasse 1 wird durch S-03 zu schmal, es bleiben 5,45 m."), "{b:?}");
    assert!(b[0].text.ends_with("oder die Fahrgasse verlegen"), "{b:?}");

    // Zwei Reihen übereinander und eine Fläche außerhalb des Gebäudes.
    let mut v = probe::garage(false);
    v["bauteil"] = json!("TG-01");
    v["angabe"]["reihen"][1]["anfang"]["x"] = json!(11.);
    v["angabe"]["reihen"][3]["anfang"]["x"] = json!(14.);
    v["angabe"]["stuetzen"] = json!([]);
    tu(&mut p, &v);
    // Stellplatz 20 steht in der Außenwand und ragt darüber hinaus.
    let themen: Vec<Thema> = offen(&p).iter().map(|b| b.thema).collect();
    assert_eq!(themen, [Thema::Stellplatz, Thema::Ueberschneidung, Thema::Rand]);
    let texte: Vec<String> = offen(&p).into_iter().map(|b| b.text).collect();
    assert!(texte.iter().any(|t| t.starts_with("Stellplatz 5 überschneidet Stellplatz 6")), "{texte:?}");
    assert!(texte.iter().any(|t| t.starts_with("Stellplatz 20 ragt über den Rand")), "{texte:?}");
    // Zurück in das geprüfte Projekt.
    p.history(false);
    assert_eq!(offen(&p).len(), 1);
}

/// 2,60 m unter der Decke, 2,20 m unter dem Unterzug, 2,10 m mit Leitungen.
#[test]
fn lichte_hoehe_von_hand_gerechnet() {
    let mut p = haus();
    let mut v = probe::garage(false);
    tu(&mut p, &v);
    let licht = |p: &Plan| lichte_hoehe(&p.book, &p.book.hallenbau.garagen[&1].angabe);
    nah(licht(&p).licht, 2.6);
    assert_eq!(licht(&p).ort, "unter der Decke");
    unterzug(&mut p);
    nah(licht(&p).licht, 2.2);
    assert_eq!(licht(&p).ort, "unter T-01");
    v["bauteil"] = json!("TG-01");
    v["angabe"]["abhaengung"] = json!(0.1);
    v["angabe"]["vorgaben"] = json!({"lichte_hoehe": {"wert": 2.15, "quelle": "Prüfwert", "stand": "2026-12-28"}});
    tu(&mut p, &v);
    nah(licht(&p).licht, 2.1);
    let b = offen(&p);
    assert_eq!(b.len(), 1, "{b:?}");
    assert_eq!(b[0].thema, Thema::Hoehe);
    assert!(b[0].text.starts_with("Die lichte Höhe unter T-01 beträgt 2,10 m. Gefordert sind 2,15 m"), "{b:?}");
}

#[test]
fn eingriffe_von_hand_nachfuehren_und_entfernen() {
    let mut p = voll();
    // Eine fremde Stütze bleibt beim Entfernen stehen.
    let mut book = p.book.clone();
    let mut fremd = book.tragwerk.stuetzen[&1].clone();
    (fremd.id, fremd.typ, fremd.fuss) = (book.tragwerk.naechste_stuetze(), "Eigen".into(), Pt::new(50., 50.));
    let (fremd_id, stelle) = (fremd.id, book.hallenbau.hallen[&1].teile["S2-1"]);
    book.tragwerk.stuetzen.insert(fremd.id, fremd);
    let ohne_eingriff = book.clone();
    book.tragwerk.stuetzen.get_mut(&stelle).unwrap().fuss.x += 0.25;
    let binder = book.hallenbau.hallen[&1].teile["B4"];
    book.tragwerk.traeger.remove(&binder);
    p.try_commit_all(p.doc.clone(), book, false).unwrap();
    let b = offen(&p);
    assert_eq!(b.len(), 2, "{b:?}");
    assert!(b.iter().all(|b| b.nachfuehrbar && b.thema == Thema::Tragwerk));
    assert_eq!(b[0].text, "Eine Stütze oder ein Binder fehlt im Tragwerk");
    assert!(b[1].text.starts_with(&format!("S-{stelle:02} weicht von den Angaben ab")), "{b:?}");
    let text = tu(&mut p, &json!({"auftrag": "nachfuehren"}));
    assert_eq!(text, "HA-01 · Lager, TG-01 · Untergeschoss nachgeführt");
    assert!(offen(&p).is_empty());
    assert!(p.book.tragwerk.stuetzen == ohne_eingriff.tragwerk.stuetzen);
    assert!(nein(&mut p, &json!({"auftrag": "nachfuehren"})).contains("stimmen bereits"));

    tu(&mut p, &json!({"auftrag": "entfernen", "bauteil": "HA-01"}));
    tu(&mut p, &json!({"auftrag": "entfernen", "bauteil": "TG-01"}));
    assert!(p.book.hallenbau.is_empty() && p.book.tragwerk.traeger.is_empty());
    assert_eq!(p.book.tragwerk.stuetzen.keys().copied().collect::<Vec<_>>(), [fremd_id]);
}

#[test]
fn halle_unter_einer_decke_wird_genannt() {
    let mut p = haus();
    tu(&mut p, &probe::halle(0, 0., 0.));
    assert!(offen(&p).iter().any(|b| b.thema == Thema::Decke && b.text.contains("stößt durch die Decke")), "{:?}", offen(&p));
}

#[test]
fn ablehnungen_lassen_das_projekt_unveraendert() {
    let mut p = voll();
    let halle = |pfad: &str, wert: Value| {
        let mut v = probe::halle(1, 0., 60.);
        *v.pointer_mut(&format!("/angabe{pfad}")).unwrap() = wert;
        v
    };
    let garage = |pfad: &str, wert: Value| {
        let mut v = probe::garage(false);
        *v.pointer_mut(&format!("/angabe{pfad}")).unwrap() = wert;
        v
    };
    let faelle = [
        (halle("/achsen/anzahl", json!(1)), "2 bis 60 Rahmen"),
        (halle("/achsen/abstand", json!(0.2)), "Rahmenabstand"),
        (halle("/ebene", json!(7)), "Geschoss 8 gibt es nicht"),
        (halle("/wand/laenge", json!(5.0)), "Längswand 1: Zwischen zwei Auflagern liegen 6,32 m"),
        (halle("/stuetze/stoff", json!("ZZ")), "Baustoff „ZZ“"),
        (halle("/binder/querschnitt", json!({"form": "rund", "durchmesser": 0.4})), "Binder ist rechteckig"),
        (halle("/dach/aufbau", json!({"art": "wandtafel", "dicke": 0.2})), "gehört in die Wand"),
        (halle("/wand/aufbau", json!({"art": "hohldiele", "dicke": 0.2})), "gehört ins Dach"),
        (halle("/oeffnungen/0/von", json!(13.)), "liegt außerhalb der Wand"),
        (halle("/wand", Value::Null), "Öffnungen brauchen eine Wand"),
        (garage("/reihen", json!([])), "Mindestens eine Reihe"),
        (garage("/reihen/0/anzahl", json!(0)), "1 bis 500 Stellplätze"),
        (garage("/gassen/0/breite", json!(0.5)), "Breite einer Fahrgasse"),
        (json!({"auftrag": "entfernen", "bauteil": "HA-07"}), "HA-07 gibt es nicht"),
        (json!({"auftrag": "entfernen", "bauteil": "XX-01"}), "keine Kennung"),
    ];
    for (v, soll) in faelle {
        let e = nein(&mut p, &v);
        assert!(e.contains(soll), "{soll}: {e}");
    }
    let mut v = probe::garage(false);
    v["angabe"]["rampe"] = json!("RA-04");
    assert!(nein(&mut p, &v).contains("RA-04 gibt es nicht"));
    v["angabe"]["rampe"] = json!("SC-01");
    assert!(nein(&mut p, &v).contains("eine Rampe angeben"));
    let mut v = probe::garage(false);
    v["angabe"]["vorgaben"] = json!({"platzbreite": {"wert": 2.5, "quelle": "", "stand": "2026"}});
    assert!(nein(&mut p, &v).contains("Quelle"));
    let mut v = probe::halle(1, 0., 22.);
    v["bauteil"] = json!("HA-01");
    assert!(nein(&mut p, &v).contains("unverändert"));
}

/// Von Hand bleibt der Träger unter der Decke, nur die Halle legt ihn höher.
#[test]
fn traeger_von_hand_bleiben_unter_der_decke() {
    let p = haus();
    let h = Hoehen::aus(&p.book);
    let auftrag = json!({"auftrag": "traeger_hoehe", "traeger": 1, "unter_decke": -1.0}).to_string();
    let e = crate::stuetze::Auftrag::aus_json(&auftrag).unwrap().anwenden(&p.book.tragwerk, &h).unwrap_err();
    assert!(e.contains("zwischen 0 und 3 m"), "{e}");
}

#[test]
fn speichern_oeffnen_und_alte_datei() {
    use crate::detail::{decode, encode};
    let ohne = haus();
    let alt = encode(&ohne.doc, &ohne.book);
    assert!(!alt.contains("hallenbau"), "Ohne Bauteile steht das Feld nicht in der Datei");
    let (d, b) = decode(alt.as_bytes()).unwrap();
    assert!(encode(&d, &b) == alt);
    let p = voll();
    let neu = encode(&p.doc, &p.book);
    let (d, b) = decode(neu.as_bytes()).unwrap();
    assert!(b.hallenbau == p.book.hallenbau && b.tragwerk == p.book.tragwerk);
    assert!(encode(&d, &b) == neu);
    assert!(befunde(&d, &b).is_empty());
}

#[test]
fn neue_geschossordnung_nimmt_die_bauteile_mit() {
    use crate::stapel::{prepare, Mode, Request};
    let mut p = voll();
    let vorher = p.book.clone();
    let r = Request { mode: Mode::Insert, source: 0, destination: 0, name: "Neu".into(), clear: 2.6 };
    let neu = prepare(p.doc.clone(), p.book.clone(), &r).map_err(|e| e.to_string()).unwrap();
    p.commit_stack(neu).unwrap();
    let b = &p.book.hallenbau;
    assert_eq!((b.garagen[&1].angabe.ebene, b.hallen[&1].angabe.ebene), (1, 2));
    assert!(b.hallen[&1].teile == vorher.hallenbau.hallen[&1].teile);
    let stuetze = &p.book.tragwerk.stuetzen[&b.garagen[&1].teile["S1-1"]];
    assert_eq!(stuetze.ebene, 1);
    assert!(!offen(&p).iter().any(|b| b.thema == Thema::Tragwerk), "{:?}", offen(&p));
    p.history(false);
    assert!(p.book == vorher);
    let e = Hallenbau::umordnen(&mut p.book.clone(), &[None, Some(0)]).unwrap_err();
    assert!(e.contains("TG-01 · Untergeschoss steht im gelöschten Geschoss"), "{e}");
}

#[test]
fn mengen_und_stueckliste_in_vier_sprachen() {
    let mut p = voll();
    assert!(tabellen(&haus().book, &p.book.meta).is_empty());
    for lang in 0..4 {
        p.book.meta.lang = lang;
        let t = tabellen(&p.book, &p.book.meta);
        assert_eq!(t.len(), 2);
        // Halle, vier Wände, Dach, vier Fugenzeilen. Garage, vier Reihen,
        // Fahrgasse.
        assert_eq!(t[0].rows.len(), 10 + 6);
        assert!(t.iter().all(|t| t.columns.len() == 8 && t.rows.iter().all(|r| r.len() == 8)));
        let soll = |s: &str| if lang == 2 { s.replace(',', ".") } else { s.to_owned() };
        assert_eq!(t[0].rows[1][3..6], ["35".to_owned(), String::new(), soll("211,42")]);
        assert_eq!(t[0].rows[5][5], soll("479,21"));
        let offen = ["offen", "da definire", "open", "à définir"][lang as usize];
        assert_eq!(t[0].rows[5][7], offen);
    }
    p.book.meta.lang = 0;
    let t = tabellen(&p.book, &p.book.meta);
    assert_eq!(t[0].rows[6][1..5], ["Wand · Längsfugen", "HA-01", "", "536,48"].map(String::from));
    assert_eq!(t[0].rows[10][2], "Lichte Höhe 2,60 m");
    let alle = crate::mengen::tables(&p.doc, &p.book, &p.book.meta);
    assert!(t.iter().all(|t| alle.iter().any(|x| x.title == t.title)));

    let l = stueckliste(&p.book, Bauteil::Halle(1));
    let stueck = |f: &dyn Fn(Art) -> bool| l.iter().filter(|t| f(t.art)).map(|t| t.stueck).sum::<usize>();
    assert_eq!(stueck(&|a| a == Art::Stuetze), 12);
    assert_eq!(stueck(&|a| a == Art::Giebelstuetze), 4);
    assert_eq!(stueck(&|a| a == Art::Binder), 6);
    assert_eq!(stueck(&|a| matches!(a, Art::Wand(_))), 116);
    assert_eq!(stueck(&|a| matches!(a, Art::Dach(_))), 48);
    let stuetzen = l.iter().find(|t| t.art == Art::Stuetze).unwrap();
    nah(stuetzen.volumen.unwrap().unwrap(), 11.52);
    nah(stuetzen.masse.unwrap(), 27.648);
    let dachflaeche: f64 = l.iter().filter(|t| matches!(t.art, Art::Dach(_))).filter_map(|t| t.flaeche).sum();
    nah(dachflaeche, 485.4656);
    // Lieferlänge des mittleren Blechs: 12,00 m und 0,20 m Überdeckung.
    assert!(l.iter().any(|t| t.art == Art::Dach(Form::Regel) && (t.laenge - 12.2).abs() < 1e-6 && t.stueck == 15), "{l:?}");
    assert_eq!(stueckliste(&p.book, Bauteil::Garage(1)).iter().map(|t| t.stueck).sum::<usize>(), 2);

    // Mengenpositionen haben eindeutige, dauerhafte Kennungen.
    let m = positionen(&p.book);
    let menge = |k: &str| m.iter().find(|x| x.kennung == k).unwrap_or_else(|| panic!("{k}: {m:?}"));
    nah(menge("HA-01/wand/flaeche").menge.unwrap(), 617.352);
    assert_eq!((menge("HA-01/dach/stoff-ST").einheit, menge("HA-01/dach/stoff-ST").menge), ("t", None));
    nah(menge("TG-01/stellplaetze").menge.unwrap(), 20.);
    let kennungen: std::collections::BTreeSet<&str> = m.iter().map(|x| x.kennung.as_str()).collect();
    assert_eq!(kennungen.len(), m.len());
}

/// Grundriss, Schnitt, Ansicht und 3D zeigen dieselben Platten.
#[test]
fn darstellung_stimmt_mit_den_mengen_ueberein() {
    let mut p = leer();
    tu(&mut p, &probe::halle(0, 0., 0.));
    // Quer zwischen zwei Rahmen: sieben Platten je Längswand, 16 Dachbahnen.
    let s = schnitt(&p.book, Pt::new(9., -2.), Pt::new(9., 18.));
    assert_eq!(s.len(), 14 + 16);
    let (u, o) = crate::erschliessung::spanne(&s).unwrap();
    nah(u, 0.);
    nah(o, 7.035);
    // Von Längswand 2 aus gesehen: ihre Platten und der Dachrand.
    let a = ansicht(&p.book, |p| (p.x, p.y));
    assert_eq!(a.len(), 35 + 1);
    let inhalt = |t: &[[f64; 2]; 3]| {
        ((t[1][0] - t[0][0]) * (t[2][1] - t[0][1]) - (t[2][0] - t[0][0]) * (t[1][1] - t[0][1])).abs() / 2.
    };
    let sichtbar: f64 = a.iter().flat_map(|t| &t.dreiecke).map(inhalt).sum();
    nah(sichtbar, 211.416 + 30.64 * 0.135);
    let mut dreiecke = 0;
    flaechen(&p.book, 0., Some(0), |_, _| dreiecke += 1);
    // Zwölf Dreiecke je Rechteck. Die Platte mit Ausschnitt hat drei davon.
    let rechtecke: usize = flaechen_von(&p).iter().flat_map(|f| &f.stuecke).map(|s| s.teile.len()).sum();
    assert_eq!(dreiecke, 12 * rechtecke);
    assert!(rechtecke > 164);
    // Im Grundriss stehen Fahrgasse, 20 Plätze und die enge Stelle in Rot.
    let mut p = haus();
    tu(&mut p, &probe::garage(true));
    let plan = super::ansicht::zeichnung(&p.doc, &p.book, 0);
    let texte: Vec<String> = plan[0]
        .1
        .iter()
        .filter_map(|f| match f {
            crate::erschliessung::Form::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(texte.len(), 1 + 20 + 1);
    assert!(texte.contains(&"2,20 m".to_owned()) && texte.contains(&"Fahrgasse 1 · 6,00 m".to_owned()), "{texte:?}");
    assert!(super::ansicht::zeichnung(&p.doc, &p.book, 1).is_empty());
}

#[test]
fn ifc_mit_platten_und_stellplaetzen() {
    let (p, ohne) = (voll(), haus());
    for schema in Schema::ALLE {
        let zaehlen = |p: &Plan| {
            let (t, _) = crate::ifc_check::checked_schema(&p.doc, &p.book, &p.book.meta, schema).unwrap();
            ["WALL", "ROOF", "PLATE", "COLUMN", "BEAM", "SPACE"].map(|k| t.matches(&format!("=IFC{k}(")).count())
        };
        let (mit, vorher) = (zaehlen(&p), zaehlen(&ohne));
        let dazu: Vec<usize> = mit.iter().zip(vorher).map(|(a, b)| a - b).collect();
        // Vier Wandseiten, ein Dach, 116 + 48 Platten, 16 + 2 Stützen, sechs
        // Binder, 20 Stellplätze und eine Fahrgasse.
        assert_eq!(dazu, [4, 1, 164, 18, 6, 21], "{schema:?}");
    }
}
