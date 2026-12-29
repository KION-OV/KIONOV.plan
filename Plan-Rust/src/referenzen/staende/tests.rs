//! KOD-04 · Sollwerte stehen in `Test/KOD-04/Modellvergleich.md` und sind vor
//! dem ersten Lauf von Hand gerechnet.
use super::*;
use crate::{
    app::Plan,
    detail::material::System,
    platte::boden::Foot,
    referenzgebaeude::{alle, bauen, geschoss as gehe_zu, innenwand},
};
use eframe::egui::Context;
use std::time::Duration;

fn plan() -> Box<Plan> {
    let mut p = Box::new(Plan::new(&Context::default()));
    p.entry.open = false;
    p
}
fn jetzt(p: &Plan) -> (Doc, Book) {
    (p.doc.clone(), p.book.clone())
}
fn quelle(titel: &str, stand: &(Doc, Book)) -> Quelle {
    Quelle::Projekt { titel: titel.into(), inhalt: Box::new(stand.clone()) }
}
fn vergleich(a: &(Doc, Book), b: &(Doc, Book)) -> Ergebnis {
    let q = [quelle("A", a), quelle("B", b)];
    vergleichen(&q, &References::default(), TOLERANZ_MM, &AtomicBool::new(false)).unwrap()
}
fn waende(e: &Ergebnis) -> Vec<&Befund> {
    e.befunde.iter().filter(|b| b.bauteil == "Wand").collect()
}
fn eine<'a>(e: &'a Ergebnis, name: &str) -> &'a Befund {
    let w = waende(e);
    let treffer: Vec<&&Befund> = w.iter().filter(|b| b.name == name).collect();
    assert_eq!(treffer.len(), 1, "{name}: {w:?}");
    treffer[0]
}

/// Verschiebung, Löschung und gleichnamiger Ersatz sind drei Befunde.
#[test]
fn verschoben_entfallen_und_ersetzt_sind_verschieden() {
    let mut p = plan();
    let vorher = p.staende_beispiel();
    let e = vergleich(&vorher, &jetzt(&p));
    assert_eq!(waende(&e).len(), 3, "{:?}", e.befunde);

    // Wand 1 rückt im Plan 350 mm nach unten, das ist Süden.
    let b = eine(&e, "Wand 01");
    assert_eq!(b.art, Art::Geaendert);
    assert_eq!(b.kurz(), "Verschoben");
    let [ost, nord, hoch] = b.versatz.unwrap();
    assert!(ost.abs() < 1e-6 && (nord + 0.35).abs() < 1e-6 && hoch.abs() < 1e-6, "{:?}", b.versatz);
    assert_eq!(b.geometrie, ["Lage: Osten 0 mm · Norden −350 mm · Höhe 0 mm"]);
    assert!(b.typ.is_empty() && b.eigenschaften.is_empty(), "{b:?}");
    assert_eq!(b.guid[0], b.guid[1]);

    let b = eine(&e, "Wand 02");
    assert_eq!(b.art, Art::Entfallen);
    assert!(b.guid[0].is_some() && b.guid[1].is_none());

    // Wand 3: 6,00 m werden 5,00 m. Fläche 6,00 · 2,80 = 16,80 m² und
    // 5,00 · 2,80 = 14,00 m², Rauminhalt mal 0,24 m.
    let b = eine(&e, "Wand 03");
    assert_eq!(b.art, Art::Ersetzt);
    assert_ne!(b.guid[0], b.guid[1]);
    assert!(b.versatz.is_none() && b.form);
    for soll in [
        "Form: 6000,0 × 240,0 × 2800,0 mm → 5000,0 × 240,0 × 2800,0 mm",
        "Körper: 4,032 → 3,360 m³",
        "Länge: 6000 mm → 5000 mm",
        "Wandfläche: 16,80 m² → 14,00 m²",
        "Rauminhalt: 4,032 m³ → 3,360 m³",
    ] {
        assert!(b.geometrie.iter().any(|z| z == soll), "{soll}: {:?}", b.geometrie);
    }
    assert!(b.typ.is_empty() && b.eigenschaften.is_empty(), "{b:?}");
}

/// Löschen und gleich neu zeichnen: alle Werte gleich, trotzdem ein Ersatz.
#[test]
fn unveraendert_neu_gezeichnet_bleibt_ein_ersatz() {
    let mut p = plan();
    p.staende_beispiel();
    let vorher = jetzt(&p);
    let mut ohne = p.doc.clone();
    ohne.items.retain(|i| i.id != 4);
    p.try_commit_all(ohne, p.book.clone(), false).unwrap();
    p.try_commit_all(vorher.0.clone(), p.book.clone(), false).unwrap();
    let e = vergleich(&vorher, &jetzt(&p));
    let b = eine(&e, "Wand 04");
    assert_eq!(b.art, Art::Ersetzt);
    assert!(b.leer(), "{b:?}");
    assert!(b.hinweise.iter().any(|h| h.contains("sind gleich")));
}

#[test]
fn typ_und_eigenschaft_stehen_getrennt_von_der_geometrie() {
    let mut p = plan();
    p.staende_beispiel();
    let mut a = jetzt(&p);
    // 10 + 220 + 10 = 240 mm wie die gezeichnete Wand.
    let mut aufbau = innenwand(10., 220.);
    a.1.walls.insert(4, aufbau.clone());
    a.1.feet.insert(4, Foot::Rohdecke);

    let mut b = a.clone();
    aufbau.assign_material(System::Reinforced);
    b.1.walls.insert(4, aufbau);
    let e = vergleich(&a, &b);
    let f = eine(&e, "Wand 04");
    assert_eq!(f.kurz(), "Typ");
    assert!(f.typ.iter().any(|z| z.starts_with("Kernbaustoff: ") && z.ends_with("→ „Stahlbeton“")), "{:?}", f.typ);
    assert!(f.geometrie.is_empty() && f.eigenschaften.is_empty(), "{f:?}");

    // 15 + 210 + 15 = 240 mm. Außen bleibt alles gleich.
    let mut b = a.clone();
    b.1.walls.insert(4, innenwand(15., 210.));
    let e = vergleich(&a, &b);
    let f = eine(&e, "Wand 04");
    assert_eq!(f.kurz(), "Typ", "{f:?}");
    assert!(f.typ.contains(&"Kern: 220 mm → 210 mm".to_owned()), "{:?}", f.typ);

    let mut b = a.clone();
    b.1.feet.insert(4, Foot::Tragabsicht);
    let e = vergleich(&a, &b);
    let f = eine(&e, "Wand 04");
    assert_eq!(f.kurz(), "Eigenschaften");
    assert_eq!(f.eigenschaften, ["Tragabsicht: ohne Angabe → „geplant, nicht nachgewiesen“"]);
    assert!(f.geometrie.is_empty() && f.typ.is_empty(), "{f:?}");
    // Dieselbe Angabe steht zusätzlich bei den Projektdaten.
    assert_eq!(e.zahl(Art::Projektdaten), 1);
}

/// Mehrdeutige Namen ergeben keinen geratenen Ersatz.
#[test]
fn mehrfach_vergebene_namen_bleiben_getrennt() {
    let mut p = plan();
    let vorher = p.staende_beispiel();
    let lesen = |s: &(Doc, Book)| Stand {
        titel: String::new(),
        modell: aus_projekt(&s.0, &s.1, &s.1.meta.uid, &AtomicBool::new(false)).unwrap(),
        projekt: None,
        lage: Alignment::default(),
    };
    let (mut a, b) = (lesen(&vorher), lesen(&jetzt(&p)));
    for e in a.modell.records.values_mut().filter(|e| e.name == "Wand 02") {
        e.name = "Wand 03".into();
    }
    let e = befunde(&a, &b, TOLERANZ_MM);
    assert_eq!([e.zahl(Art::Ersetzt), e.zahl(Art::Entfallen), e.zahl(Art::Neu)], [0, 2, 1], "{:?}", e.befunde);
    assert!(e.befunde.iter().any(|b| b.hinweise.iter().any(|h| h.contains("bleibt offen"))));
}

/// Projektdatei und IFC-Datei ergeben dieselben Bauteilbefunde.
#[test]
fn dateien_werden_wie_der_plan_verglichen() {
    let mut p = plan();
    let vorher = p.staende_beispiel();
    let nachher = jetzt(&p);
    let soll = vergleich(&vorher, &nachher);
    let ordner = std::env::temp_dir().join(format!("kionov-kod04-{}", std::process::id()));
    std::fs::create_dir_all(&ordner).unwrap();
    let ifc = ordner.join("vorabzug.ifc");
    std::fs::write(&ifc, crate::ifc::write(&vorher.0, &vorher.1, &vorher.1.meta).unwrap()).unwrap();
    let datei = Quelle::Datei { titel: "Vorabzug".into(), pfad: ifc };
    let q = [datei, quelle("B", &nachher)];
    let e = vergleichen(&q, &References::default(), TOLERANZ_MM, &AtomicBool::new(false)).unwrap();
    std::fs::remove_dir_all(&ordner).unwrap();
    assert_eq!(waende(&e), waende(&soll));
    assert_eq!(e.zahl(Art::Projektdaten), 0, "Eine IFC-Datei hat keine Projektdaten");
    assert!(e.hinweise.iter().any(|h| h.contains("keine Lage hinterlegt")));

    let fremd = Quelle::Datei { titel: "Netz".into(), pfad: "\\\\server\\stand.ifc".into() };
    let q = [fremd, quelle("B", &nachher)];
    assert!(vergleichen(&q, &References::default(), TOLERANZ_MM, &AtomicBool::new(false)).is_err());
    let q = [quelle("A", &vorher), quelle("B", &nachher)];
    let stop = AtomicBool::new(true);
    assert_eq!(vergleichen(&q, &References::default(), TOLERANZ_MM, &stop).unwrap_err(), ABGEBROCHEN);
}

#[test]
fn leerer_stand_ist_zulaessig() {
    let mut p = plan();
    p.staende_beispiel();
    let voll = jetzt(&p);
    let leer = (Doc::default(), Book::default());
    let e = vergleich(&leer, &voll);
    assert_eq!(waende(&e).iter().filter(|b| b.art == Art::Neu).count(), 3);
    assert_eq!(e.gemeinsam, 0);
}

/// Referenzhotel: Das gezeigte Geschoss ändert am Ergebnis nichts, eine
/// Änderung im ausgeblendeten Geschoss wird gemeldet.
#[test]
fn referenzhotel_unabhaengig_von_der_anzeige() {
    let mut p = bauen(&crate::referenzhotel::GEBAEUDE).unwrap();
    gehe_zu(&mut p, 0).unwrap();
    let unten = jetzt(&p);
    gehe_zu(&mut p, 2).unwrap();
    let e = vergleich(&unten, &jetzt(&p));
    assert!(e.befunde.is_empty(), "{:?}", e.befunde.first());
    assert!(e.gemeinsam > 300, "{}", e.gemeinsam);
    assert_eq!(e.gemeinsam, e.gleich);

    // Rückwand des Bads im ersten Zimmer der Nordseite, 2,00 m lang, ohne
    // Tür. Sie steht im 1. Obergeschoss, gezeigt wird das Erdgeschoss.
    gehe_zu(&mut p, 1).unwrap();
    let achse = (crate::kern::Pt::new(3., 3.8), crate::kern::Pt::new(5., 3.8));
    let id = alle(&p, &[achse]).unwrap()[0];
    let geschossname = p.book.house.as_ref().unwrap().levels[1].name.clone();
    let mut d = p.doc.clone();
    d.items.retain(|i| i.id != id && i.host != id);
    p.try_commit_all(d, p.book.clone(), false).unwrap();
    let mut ergebnisse = Vec::new();
    for ix in [0, 3] {
        gehe_zu(&mut p, ix).unwrap();
        let e = vergleich(&unten, &jetzt(&p));
        let weg: Vec<&Befund> = waende(&e).into_iter().filter(|b| b.art == Art::Entfallen).collect();
        assert_eq!(weg.len(), 1);
        assert_eq!(weg[0].name, format!("Wand {id:02}"));
        assert_eq!(weg[0].geschoss, geschossname);
        ergebnisse.push(e.befunde);
    }
    assert_eq!(ergebnisse[0], ergebnisse[1]);
}

#[test]
fn der_vergleich_laeuft_im_hintergrund_und_aendert_nichts() {
    let mut p = plan();
    let vorher = p.staende_beispiel();
    assert!(p.staende_starten().unwrap_err().contains("nicht gespeichert"));
    p.staende.wahl = [fenster::Wahl::Aktuell, fenster::Wahl::Aktuell];
    assert!(p.staende_starten().unwrap_err().contains("verschiedene"));

    let ordner = std::env::temp_dir().join(format!("kionov-kod04-lauf-{}", std::process::id()));
    std::fs::create_dir_all(&ordner).unwrap();
    let ifc = ordner.join("vorabzug.ifc");
    std::fs::write(&ifc, crate::ifc::write(&vorher.0, &vorher.1, &vorher.1.meta).unwrap()).unwrap();
    p.staende.wahl[0] = fenster::Wahl::Datei(ifc);
    let (stand, schritte) = (jetzt(&p), p.back.len());
    p.staende_starten().unwrap();
    assert!(p.staende.ergebnis.is_none(), "Der Start wartet nicht auf das Ergebnis");
    p.staende_abwarten(Duration::from_secs(30));
    std::fs::remove_dir_all(&ordner).unwrap();
    let e = p.staende.ergebnis.as_ref().unwrap_or_else(|| panic!("{}", p.staende.fehler));
    assert_eq!(waende(e).len(), 3);
    assert_eq!(stand, jetzt(&p));
    assert_eq!(p.back.len(), schritte);
}

#[test]
fn agent_erhaelt_nur_eine_auskunft() {
    use crate::agent::fachauftraege::{pruefen, probe, Antwort};
    use serde_json::json;
    let mut p = plan();
    assert!((FACHAUFTRAG.auszug)(&p).unwrap_err().contains("Stände vergleichen"));
    p.staende_zeigen(0);
    let text = probe::antwort(&FACHAUFTRAG, &json!({"auskunft": "befunde", "art": "ersetzt"}));
    let Antwort::Vorschlag(v) = pruefen(&p, &FACHAUFTRAG, &text).unwrap() else {
        panic!("Auskunft erwartet");
    };
    assert!(v.vorschau.auskunft);
    assert_eq!(v.vorschau.betroffen, ["Wand 03"]);
    assert!((FACHAUFTRAG.ausfuehren)(&mut p, &v.json).is_err());
    let falsch = json!({"auskunft": "befunde", "art": "verschoben"}).to_string();
    assert!((FACHAUFTRAG.vorschau)(&p, &falsch).is_err());
    // Weiterzeichnen macht den Vergleich nicht falsch, aber älter.
    let mut d = p.doc.clone();
    d.items[0].height = 2.6;
    p.try_commit_all(d, p.book.clone(), false).unwrap();
    assert_eq!((FACHAUFTRAG.auszug)(&p).unwrap()["veraltet"], true);
}
