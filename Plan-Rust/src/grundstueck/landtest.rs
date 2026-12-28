//! LAND-03 · Abnahme nach `Test/LAND-03/Handrechnung.md`. Die Sollwerte stehen
//! dort und wurden vor der Umsetzung festgelegt.
use super::beispiel::{grundstueck, teilen, verbinden, xy, GEOJSON};
use super::flurstuecke::{finden, grenzpunkte, kanten, weg, Eingriff, Flaechenangabe, Vorgang as Flur};
use super::umgebung::{Ebene, Ebenenart, Form, Hoehen, Objekt, Vorgang as Umfeld};
use super::*;
use crate::agent::fachauftraege::probe;
use crate::app::Plan;
use eframe::egui::Context;
use serde_json::{json, Value};

fn near(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol, "{a} ≠ {b} (±{tol})");
}
fn flur(g: &mut Grundstueck, v: Flur) -> R<String> {
    g.anwenden(Schritt::Flurstuecke(v))
}
fn stueck(g: &Grundstueck, k: &str) -> Flurstueck {
    let s = g.parzellen().unwrap();
    finden(&s, k).unwrap_or_else(|| panic!("{k} fehlt")).flurstueck.clone()
}
fn flaeche(g: &Grundstueck, k: &str) -> f64 {
    stueck(g, k).flaeche()
}
fn plan() -> Box<Plan> {
    let mut p = Box::new(Plan::new(&Context::default()));
    p.entry.open = false;
    p.konto.ohne_ki();
    p.doc = Default::default();
    p.book = Default::default();
    p.grundstueck_beispiel().unwrap();
    p
}
fn stand(p: &Plan) -> Option<Grundstueck> {
    p.book.site.grundstueck.as_deref().cloned()
}

#[test]
fn kataster_entspricht_der_handrechnung() {
    let g = grundstueck().unwrap();
    for (k, m2) in [("201/1", 672.), ("201/2", 924.), ("201/3", 36.), ("202", 1608.), ("200", 520.), ("203", 432.)] {
        near(flaeche(&g, k), m2, 1e-6);
    }
    assert!(g.parzellen().unwrap().iter().all(|p| !p.entwurf));
}

/// Abnahme: zwei Parzellen mit Innenring verbinden, weitergeben, wieder
/// einlesen und trennen.
#[test]
fn verbinden_austauschen_und_trennen_ohne_verlust() {
    let mut g = grundstueck().unwrap();
    let vorher = g.clone();
    g.anwenden(verbinden()).unwrap();
    assert_eq!(g.auswahl, ["V1"]);
    let v = stueck(&g, "V1");
    near(v.flaeche(), 1596., 1e-6);
    assert_eq!((v.innen.len(), v.innen[0].len()), (1, 4));
    near(einlesen::flaeche_signiert(&v.innen[0]).abs(), 36., 1e-6);
    // Der Grenzpunkt (24, 0) bleibt auf der geraden Strecke erhalten.
    assert_eq!(v.aussen.len(), 6);
    for p in [xy(0., 0.), xy(24., 0.), xy(54., 0.), xy(54., 34.), xy(24., 30.), xy(0., 26.)] {
        assert!(v.aussen.contains(&p), "{p:?}");
    }
    near(kanten(&v.aussen).map(|(a, b)| weg(a, b)).sum(), 168.597, 5e-4);
    let s = g.parzellen().unwrap();
    let p = finden(&s, "V1").unwrap();
    assert!(p.entwurf);
    assert_eq!(p.herkunft, ["201/1", "201/2"]);
    // Der amtliche Bestand ist unberührt.
    assert_eq!(g.kataster, vorher.kataster);
    assert!(g.pruefen(&[], None).iter().any(|m| m.thema == Thema::Entwurf && m.text.contains("kein amtliches Flurstück")));

    let datei = g.schreiben().unwrap();
    let mut neu = austausch::lesen(datei.as_bytes()).unwrap();
    assert_eq!(neu, g);
    flur(&mut neu, Flur::Trennen { kennung: "V1".into() }).unwrap();
    // Grenzverlauf, Fläche, Quelle mit Prüfsumme und Nachbarhöhen sind gleich.
    assert_eq!(neu, vorher);
    assert_eq!(neu.kataster.as_ref().unwrap().quelle, vorher.kataster.as_ref().unwrap().quelle);
    let nachbarn = neu.ebenen.iter().find(|e| e.art == Ebenenart::Nachbar).unwrap();
    assert_eq!((nachbarn.hoehensystem.as_str(), nachbarn.stand.as_str()), ("Musterhöhe", "2026-11-03"));
    let h = |i: usize| nachbarn.objekte[i].hoehen;
    assert_eq!(h(0), Hoehen { gelaende: Some(100.4), traufe: Some(106.4), oben: Some(109.) });
    assert_eq!(h(1), Hoehen { gelaende: Some(101.2), traufe: Some(107.4), oben: Some(110.15) });
}

#[test]
fn andere_programme_lesen_entwuerfe_gekennzeichnet() {
    let mut g = grundstueck().unwrap();
    g.anwenden(verbinden()).unwrap();
    let datei = g.schreiben().unwrap();
    let v: Value = serde_json::from_str(&datei).unwrap();
    let mit = |k: &str| v["features"].as_array().unwrap().iter().find(|f| f["properties"]["kennung"] == k).unwrap().clone();
    assert_eq!(mit("V1")["properties"]["status"], "entwurf");
    assert_eq!(mit("201/1")["properties"]["status"], "amtlich");
    let ring = mit("V1")["geometry"]["coordinates"][0].clone();
    assert_eq!(ring.as_array().unwrap().len(), 7);
    assert_eq!(ring[0], ring[6]);
    // Als Kataster eingelesen würde der Entwurf amtlich aussehen.
    assert!(kataster_lesen("Austausch.geojson", datei.as_bytes(), None, None).unwrap_err().contains("Entwürfe"));
    // Eine veränderte Fläche oder ein fehlender Entwurf fällt auf.
    let mut falsch = v.clone();
    for f in falsch["features"].as_array_mut().unwrap() {
        if f["properties"]["kennung"] == "201/1" {
            f["properties"]["flaeche_m2"] = json!(675.);
        }
    }
    assert!(austausch::lesen(falsch.to_string().as_bytes()).unwrap_err().contains("201/1"));
    let mut ohne = v;
    ohne["features"].as_array_mut().unwrap().retain(|f| f["properties"]["kennung"] != "V1");
    assert!(austausch::lesen(ohne.to_string().as_bytes()).is_err());
    assert!(austausch::lesen(GEOJSON.as_bytes()).is_err());
}

#[test]
fn teilung_bleibt_entwurf() {
    let mut g = grundstueck().unwrap();
    g.anwenden(verbinden()).unwrap();
    let verbunden = g.clone();
    g.anwenden(teilen()).unwrap();
    near(flaeche(&g, "V1 West"), 854.4, 1e-3);
    near(flaeche(&g, "V1 Ost"), 741.6, 1e-3);
    let nord = stueck(&g, "V1 West").aussen.into_iter().filter(|p| (p[0] - xy(30., 0.)[0]).abs() < 1e-4).map(|p| p[1]).fold(0., f64::max);
    near(nord, xy(0., 30.8)[1], 1e-4);
    assert!(g.parzellen().unwrap().iter().filter(|p| p.flurstueck.kennung.starts_with("V1")).all(|p| p.entwurf));
    assert_eq!(g.auswahl, ["V1 West", "V1 Ost"]);
    // Die Verbindung trägt die Teilung und lässt sich nicht allein lösen.
    assert!(flur(&mut g, Flur::Trennen { kennung: "V1".into() }).unwrap_err().contains("Spätere Entwurfsschritte"));
    flur(&mut g, Flur::Aufheben { nummer: 2 }).unwrap();
    assert_eq!(g, verbunden);

    let mut teile = |linie: Vec<XY>, k: [&str; 2]| flur(&mut g, Flur::Eingriff(Eingriff::Teilen { parzelle: "V1".into(), linie, kennungen: k.map(Into::into) }));
    assert!(teile(vec![xy(30., 5.), xy(30., 10.)], ["a", "b"]).unwrap_err().contains("genau zwei Teile"));
    assert!(teile(vec![xy(30., -1.), xy(30., 40.)], ["202", "b"]).unwrap_err().contains("bereits vergeben"));
    assert!(teile(vec![xy(30., -1.), xy(30., 40.)], ["a", "a"]).is_err());
}

#[test]
fn grenzpunkt_versetzen_erhaelt_die_gesamtflaeche() {
    let mut g = grundstueck().unwrap();
    let e = Eingriff::Grenzpunkt { von: xy(24., 30.), nach: xy(24., 31.) };
    flur(&mut g, Flur::Eingriff(e)).unwrap();
    for (k, m2) in [("201/1", 684.), ("201/2", 939.), ("202", 1581.)] {
        near(flaeche(&g, k), m2, 1e-6);
    }
    let s = g.parzellen().unwrap();
    assert!(["201/1", "201/2", "202"].iter().all(|k| finden(&s, k).unwrap().entwurf));
    assert!(!finden(&s, "203").unwrap().entwurf);
    let daneben = Eingriff::Grenzpunkt { von: xy(10., 10.), nach: xy(11., 10.) };
    assert!(flur(&mut g, Flur::Eingriff(daneben)).unwrap_err().contains("kein Grenzpunkt"));
}

#[test]
fn fehlende_und_klaffende_grenzpunkte_werden_gefunden() {
    let g = grundstueck().unwrap();
    let mut s = g.parzellen().unwrap();
    let ix = |s: &[flurstuecke::Parzelle], k: &str| s.iter().position(|p| p.flurstueck.kennung == k).unwrap();
    let eigene = [ix(&s, "201/1"), ix(&s, "201/2")];
    let a = grenzpunkte(&s, &eigene);
    assert!(!a.is_empty());
    assert!(a.iter().all(|x| x.ort == xy(24., 0.) && x.bei == "203" && x.klafft == 0.), "{a:?}");
    // Derselbe Punkt bei 202 um 3 cm versetzt.
    let n = ix(&s, "202");
    for p in &mut s[n].flurstueck.aussen {
        if *p == xy(24., 30.) {
            *p = xy(24.03, 30.);
        }
    }
    let a = grenzpunkte(&s, &eigene);
    let max = a.iter().map(|x| x.klafft).fold(0., f64::max);
    near(max, 0.03, 1e-6);
}

#[test]
fn buchflaeche_wird_mit_der_oertlichkeit_verglichen() {
    let mut g = grundstueck().unwrap();
    let flaeche = |g: &Grundstueck| g.pruefen(&[], None).into_iter().find(|m| m.thema == Thema::Flaeche).unwrap();
    assert_eq!(flaeche(&g).stufe, Stufe::Ok);
    let mut angabe = Flaechenangabe { flurstueck: "201/1".into(), m2: 675., quelle: "Erfundener Auszug".into(), stand: String::new(), toleranz_m2: Some(1.) };
    flur(&mut g, Flur::Flaeche(angabe.clone())).unwrap();
    let m = flaeche(&g);
    assert_eq!(m.stufe, Stufe::Fehler);
    assert!(m.text.contains("-3,00 m²"), "{}", m.text);
    // Ohne belegte Toleranz gibt es kein Urteil.
    angabe.toleranz_m2 = None;
    flur(&mut g, Flur::Flaeche(angabe.clone())).unwrap();
    assert_eq!(flaeche(&g).stufe, Stufe::Hinweis);
    angabe.quelle.clear();
    assert!(flur(&mut g, Flur::Flaeche(angabe)).is_err());
}

#[test]
fn unzulaessige_verbindungen_werden_abgelehnt() {
    let mut g = grundstueck().unwrap();
    let vorher = g.clone();
    let mut v = |teile: &[&str], k: &str| {
        flur(&mut g, Flur::Eingriff(Eingriff::Verbinden { parzellen: teile.iter().map(|t| (*t).into()).collect(), kennung: k.into() }))
    };
    assert!(v(&["200", "201/2"], "V").unwrap_err().contains("keine gemeinsame Grenze"));
    assert!(v(&["201/1"], "V").is_err());
    assert!(v(&["201/1", "201/1"], "V").is_err());
    assert!(v(&["201/1", "999"], "V").unwrap_err().contains("999"));
    assert!(v(&["201/1", "201/2"], "202").unwrap_err().contains("bereits vergeben"));
    assert_eq!(g, vorher);
    // Mit der Enklave verschwindet der Innenring.
    flur(&mut g, Flur::Eingriff(Eingriff::Verbinden { parzellen: vec!["201/2".into(), "201/3".into()], kennung: "V".into() })).unwrap();
    let f = stueck(&g, "V");
    near(f.flaeche(), 960., 1e-6);
    assert!(f.innen.is_empty());
}

#[test]
fn entwurf_schuetzt_das_kataster() {
    let mut g = grundstueck().unwrap();
    g.anwenden(verbinden()).unwrap();
    assert!(g.anwenden(Schritt::KatasterEntfernen).unwrap_err().contains("zuerst aufheben"));
    // Dieselbe Datei noch einmal: Der Entwurf geht weiterhin auf.
    let k = kataster_lesen("Flurstuecke.geojson", GEOJSON.as_bytes(), None, None).unwrap();
    g.anwenden(Schritt::Kataster(k.clone())).unwrap();
    assert_eq!(g.auswahl, ["V1"]);
    let mut ohne = k;
    ohne.flurstuecke.retain(|f| f.kennung != "201/2");
    assert!(g.anwenden(Schritt::Kataster(ohne)).unwrap_err().contains("Entwürfe"));
}

#[test]
fn ebenen_brauchen_quelle_und_nennen_offene_angaben() {
    let mut g = grundstueck().unwrap();
    let e = Ebene {
        name: "Weitere Nachbarn".into(),
        art: Ebenenart::Nachbar,
        quelle: "Erfundene Begehung".into(),
        stand: String::new(),
        hoehensystem: String::new(),
        datei: None,
        objekte: vec![],
        bild: None,
        sichtbar: true,
    };
    let mut anlegen = |e: Ebene| g.anwenden(Schritt::Umgebung(Umfeld::Ebene(e)));
    assert!(anlegen(Ebene { quelle: String::new(), ..e.clone() }).unwrap_err().contains("Quelle"));
    assert!(anlegen(Ebene { stand: "3.11.26".into(), ..e.clone() }).unwrap_err().contains("JJJJ-MM-TT"));
    anlegen(e.clone()).unwrap();
    assert!(anlegen(e).unwrap_err().contains("doppelt"));
    let mut haus = Objekt {
        name: "Schuppen".into(),
        form: Form::Flaeche,
        punkte: vec![xy(60., 0.), xy(64., 0.), xy(64., 4.), xy(60., 4.)],
        hoehen: Hoehen { oben: Some(104.), ..Default::default() },
    };
    let ebene = || "Weitere Nachbarn".to_owned();
    assert!(g.anwenden(Schritt::Umgebung(Umfeld::Objekt { ebene: ebene(), objekt: haus.clone() })).unwrap_err().contains("Höhensystem"));
    haus.hoehen.oben = None;
    g.anwenden(Schritt::Umgebung(Umfeld::Objekt { ebene: ebene(), objekt: haus })).unwrap();
    let m = g.pruefen(&[], None).into_iter().find(|m| m.text.starts_with("Weitere Nachbarn")).unwrap();
    assert!(m.stufe == Stufe::Hinweis && m.text.contains("Stand unbekannt") && m.text.contains("1 ohne Höhe"), "{}", m.text);
    g.anwenden(Schritt::Umgebung(Umfeld::ObjektEntfernen { ebene: ebene(), nummer: 1 })).unwrap();
    g.anwenden(Schritt::Umgebung(Umfeld::Entfernen { ebene: ebene() })).unwrap();
    assert_eq!(g, grundstueck().unwrap());
}

#[test]
fn osm_auszug_wird_auf_ebenen_verteilt() {
    let osm = include_str!("../../Test/ENT-02/Umgebung.osm");
    let mut g = Grundstueck::neu(Bezug::Utm32).unwrap();
    let k = kontext_lesen("Umgebung.osm", osm.as_bytes(), None, Some(Bezug::Utm32), "Synthetische Testdaten").unwrap();
    let linien = k.linien.len();
    g.anwenden(Schritt::Kontext(k)).unwrap();
    g.anwenden(Schritt::Umgebung(Umfeld::AusKontext { kontext: 0, stand: String::new() })).unwrap();
    let objekte: usize = g.ebenen.iter().map(|e| e.objekte.len()).sum();
    let rest: usize = g.kontext.iter().map(|c| c.linien.len()).sum();
    // Jede Linie genau einmal, Quelle und Prüfsumme gehen mit.
    assert_eq!(objekte + rest, linien);
    assert!(g.ebenen.iter().all(|e| e.stand.is_empty() && e.datei.is_some()));
}

#[test]
fn speichern_ruecknahme_und_alte_projekte() {
    let mut p = plan();
    let vorher = stand(&p);
    let schritte = p.back.len();
    p.grundstueck_anwenden(None, vec![verbinden(), teilen()]).unwrap();
    assert_eq!(p.back.len(), schritte + 1);
    let nachher = stand(&p);
    let text = serde_json::to_string(&p.book).unwrap();
    let book: crate::detail::Book = serde_json::from_str(&text).unwrap();
    assert_eq!(book.site.grundstueck.as_deref().cloned(), nachher);
    book.site.validate().unwrap();
    p.history(false);
    assert_eq!(stand(&p), vorher);

    // Ein Grundstück ohne die neuen Teile speichert wie bisher.
    let mut g = Grundstueck::neu(Bezug::Utm32).unwrap();
    g.anwenden(Schritt::Kataster(kataster_lesen("Flurstuecke.geojson", GEOJSON.as_bytes(), None, None).unwrap())).unwrap();
    let v = serde_json::to_value(&g).unwrap();
    for k in ["entwurf", "flaechen", "ebenen", "auflagen"] {
        assert!(v.get(k).is_none(), "{k}");
    }
    assert_eq!(serde_json::from_value::<Grundstueck>(v).unwrap(), g);
}

#[test]
fn agent_und_hand_verbinden_gleich() {
    let fach = &fachauftrag::FLURSTUECKE;
    let auftrag = json!({"vorgang": "verbinden", "parzellen": ["201/1", "201/2"], "kennung": "V1"});
    let mut p = plan();
    let fall = probe::Fall {
        fach,
        gut: auftrag.clone(),
        unbekannt: json!({"vorgang": "verbinden", "parzellen": ["201/1", "999"], "kennung": "V1"}),
        stand,
    };
    let v = probe::ablauf(&mut p, &fall);
    assert!(v.aenderungen.iter().any(|z| z.nachher.as_deref() == Some("1596,00 m²")), "{v:?}");
    assert!(v.unsicher.iter().any(|t| t.contains("Entwurf")), "{v:?}");

    let (mut agent, mut hand) = (plan(), plan());
    (fach.ausfuehren)(&mut agent, &auftrag.to_string()).unwrap();
    hand.grundstueck_anwenden(None, vec![verbinden()]).unwrap();
    assert_eq!(stand(&agent), stand(&hand));

    // Der Auszug nennt lokale Meter und keine Gitterkoordinaten.
    let auszug = (fach.auszug)(&agent).unwrap().to_string();
    assert!(!auszug.contains("5150") && !auszug.contains("6800"), "{auszug}");
    // Gerundete lokale Werte treffen trotzdem den genauen Grenzpunkt.
    let g = stand(&agent).unwrap();
    let l = g.lage.unwrap();
    let (von, nach) = (l.lokal(xy(24., 30.)), l.lokal(xy(24., 31.)));
    let rund = |v: f64| (v * 1000.).round() / 1000.;
    let versetzen = json!({"vorgang": "grenzpunkt_versetzen", "von": [rund(von.x), rund(von.y)], "nach": [rund(nach.x), rund(nach.y)]});
    (fach.ausfuehren)(&mut agent, &versetzen.to_string()).unwrap();
    near(flaeche(&stand(&agent).unwrap(), "V1"), 1623., 1e-3);

    // Die Auskunft ändert nichts und lässt sich nicht übernehmen.
    let frage = json!({"vorgang": "pruefen"}).to_string();
    let v = (fach.vorschau)(&agent, &frage).unwrap();
    assert!(v.auskunft && !v.aenderungen.is_empty());
    assert!((fach.ausfuehren)(&mut agent, &frage).is_err());
}

#[test]
fn agent_ergaenzt_die_umgebung() {
    let mut p = plan();
    let gut = json!({"vorgang": "objekt_eintragen", "ebene": "Bäume", "name": "Ahorn", "form": "punkt", "punkte": [[30.0, -20.0]], "oben": 112.0});
    let falsch = json!({"vorgang": "objekt_eintragen", "ebene": "Wald", "name": "Ahorn", "form": "punkt", "punkte": [[30.0, -20.0]]});
    probe::operation(&mut p, &fachauftrag::FLURSTUECKE, &gut, Some((falsch, "Wald")), stand);
}
