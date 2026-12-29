//! Mengen aus den Fachmodulen gegen die Handrechnungen in deren Prüfblättern.
//! Die Sollwerte stehen gesammelt in `Plan-Rust/Test/KOS-02/Pruefblatt.md`.
use super::*;
use crate::{
    app::Plan,
    ausbau,
    fensterprobe::{balkonbild, hallenbild},
    glaswand, hausgruppe,
    kern::Pt,
    vorbau,
};
use eframe::egui::Context;

fn mengen(doc: &Doc, book: &Book) -> Vec<Posten> {
    Speicher::default().liste(doc, book, &Abbruch::default()).unwrap()
}
/// Summe aller Posten einer Bauteilart in der gewünschten Einheit.
#[track_caller]
fn ist(l: &[Posten], art: &str, e: Einheit, soll: f64) {
    let hier: Vec<_> = l.iter().filter(|p| p.art == art).collect();
    assert!(!hier.is_empty(), "{art} fehlt");
    let summe: f64 = hier.iter().map(|p| p.menge_in(e).unwrap_or_else(|| panic!("{art} ohne {}", e.kurz()))).sum();
    assert!((summe - soll).abs() < 1e-6, "{art}: {summe} statt {soll}");
}
fn ohne(l: &[Posten], art: &str) {
    assert!(l.iter().all(|p| p.art != art), "{art} zählt doppelt");
}
/// Zwei gleiche Posten an Balkon oder Halle hätten denselben Preis zweimal.
fn eindeutig(l: &[Posten]) {
    let mut gesehen = std::collections::BTreeSet::new();
    for p in l.iter().filter(|p| matches!(p.gruppe(), "balkon" | "halle")) {
        assert!(gesehen.insert((&p.kennung, &p.art, &p.bezeichnung)), "{p:?}");
    }
}

#[test]
fn glastrennwand_mit_tuer_und_sockelleiste() {
    let (mut p, _) = glaswand::tests::buero_plan();
    let ort = ausbau::Ort::Raum { punkt: Pt::new(3., 2.5) };
    ausbau::Auftrag::Anlegen { ebene: 0, typ: "SL-01".into(), ort, waende: vec![] }.ausfuehren(&mut p).unwrap();
    let l = mengen(&p.doc, &p.book);
    ist(&l, "wand/glastrennwand", Einheit::Quadratmeter, 14.285);
    // 21,00 m Pfosten und 11,30 m Riegel.
    ist(&l, "wand/glasprofil", Einheit::Meter, 32.3);
    ist(&l, "oeffnung/glastuer", Einheit::Stueck, 1.);
    ohne(&l, "oeffnung/innentuer");
    ist(&l, "ausbau/sockelleiste", Einheit::Meter, 21.);
    ist(&l, "ausbau/sockelleiste", Einheit::Quadratmeter, 1.26);
}

#[test]
fn balkon_mit_anschluss() {
    let mut p = Box::new(Plan::new(&Context::default()));
    balkonbild::laden(&mut p);
    balkonbild::auftrag(&balkonbild::sued()).ausfuehren(&mut p).unwrap();
    let l = mengen(&p.doc, &p.book);
    // Platte 1,3104 m³ und Anschluss 0,0231 m³.
    ist(&l, "balkon/platte", Einheit::Kubikmeter, 1.3335);
    ist(&l, "balkon/platte", Einheit::Meter, 11.6);
    ist(&l, "balkon/belag", Einheit::Quadratmeter, 7.2);
    ist(&l, "balkon/abdichtung", Einheit::Quadratmeter, 7.2);
    ist(&l, "balkon/gelaender", Einheit::Meter, 7.6);
    ist(&l, "balkon/trennung", Einheit::Meter, 4.);
    eindeutig(&l);
}

/// BIM-47: Sollwerte in `Test/BIM-47/Handrechnung.md`, Abschnitt 8.
#[test]
fn balkone_haben_eine_umbaustufe() {
    let mut p = Box::new(Plan::new(&Context::default()));
    balkonbild::laden(&mut p);
    let mut sued = balkonbild::sued();
    for v in [&sued, &balkonbild::knapp()] {
        balkonbild::auftrag(v).ausfuehren(&mut p).unwrap();
    }
    p.umbau_bestand("Aufnahme").unwrap();
    let stufen = |l: &[Posten], k: &str| -> Vec<Zustand> {
        l.iter().filter(|p| p.kennung == k).map(|p| p.zustand).collect()
    };
    let l = mengen(&p.doc, &p.book);
    for k in ["balkon/1", "balkon/2"] {
        assert!(stufen(&l, k).len() > 0 && stufen(&l, k).iter().all(|z| *z == Zustand::Bestand));
    }
    ohne(&l, "rueckbau/balkon");

    sued["bauteil"] = serde_json::json!("BK-01");
    sued["angabe"]["dicke"] = serde_json::json!(0.25);
    balkonbild::auftrag(&sued).ausfuehren(&mut p).unwrap();
    let weg = serde_json::json!({"auftrag": "entfernen", "bauteil": "BK-02"});
    balkonbild::auftrag(&weg).ausfuehren(&mut p).unwrap();
    let l = mengen(&p.doc, &p.book);
    assert!(stufen(&l, "balkon/1").iter().all(|z| *z == Zustand::Neubau));
    assert!(stufen(&l, "balkon/2").is_empty());
    ist(&l, "rueckbau/balkon", Einheit::Kubikmeter, 2.7504);
    ist(&l, "rueckbau/balkon", Einheit::Quadratmeter, 14.4);
    eindeutig(&l);
}

#[test]
fn halle_und_tiefgarage() {
    let mut p = Box::new(Plan::new(&Context::default()));
    let (doc, book) = hallenbild::modell();
    p.load_project(doc, book, "KOS-02");
    let vorher = mengen(&p.doc, &p.book).iter().filter(|p| p.gruppe() == "tragwerk").count();
    for v in [hallenbild::garage(false), hallenbild::halle(1, 0., 22.)] {
        hallenbild::auftrag(&v).ausfuehren(&mut p).unwrap();
    }
    let l = mengen(&p.doc, &p.book);
    ist(&l, "halle/wand", Einheit::Quadratmeter, 617.352);
    ist(&l, "halle/stellplatz", Einheit::Stueck, 20.);
    // Stützen und Binder stehen nur im Tragwerk.
    assert!(l.iter().filter(|p| p.gruppe() == "tragwerk").count() > vorher);
    let wand = l.iter().find(|p| p.art == "halle/wand").unwrap();
    assert_eq!((wand.geschoss, wand.baustoff.as_deref(), wand.dicke), (1, Some("Sandwichpaneel"), Some(0.12)));
    // Blech und Kern haben beide eine Masse. Daraus wird keine Preismenge.
    assert_eq!(wand.menge_in(Einheit::Kilogramm), None);
    eindeutig(&l);
}

#[test]
fn vordach_zaehlt_als_eine_flaeche() {
    let mut p = Box::new(Plan::new(&Context::default()));
    let (doc, book) = hallenbild::modell();
    p.load_project(doc, book, "KOS-02");
    vorbau::tests::vordach_ansetzen(&mut p);
    let l = mengen(&p.doc, &p.book);
    ist(&l, "vorbau/dach", Einheit::Quadratmeter, 0.6 * 0.5 / 3f64.to_radians().cos());
    assert_eq!(l.iter().filter(|p| p.gruppe() == "vorbau").count(), 1);
}

/// Die gemeinsame Wand zweier Häuser zählt nur beim ersten.
#[test]
fn haustrennwand_zaehlt_einmal() {
    let mut p = Box::new(Plan::new(&Context::default()));
    let (doc, book) = hausgruppe::beispiel::haus().unwrap();
    p.load_project(doc, book, "KOS-02");
    assert_eq!(crate::mitrechnung::kosten::nur_dieses_haus(&p.book), None);
    let hausgruppe::Vorgang::Reihe { muster, .. } = hausgruppe::beispiel::reihe() else { unreachable!() };
    let v = hausgruppe::Vorgang::Reihe {
        anzahl: 2,
        muster,
        art: hausgruppe::Art::Einschalig,
        fuge: 0.,
        schale: Some(0.24),
        hoehen: vec![],
        stoff: String::new(),
    };
    p.hausgruppe_setzen(&v).unwrap();
    let mut fremde = 0;
    for (_, d, b) in hausgruppe::sichten(&p.doc, &p.book) {
        let fremd = hausgruppe::fremde_waende(&d, &b);
        let l = mengen(&d, &b);
        assert!(l.iter().all(|p| p.objekt.is_none_or(|id| !fremd.contains(&id))));
        assert!(crate::mitrechnung::kosten::nur_dieses_haus(&b).is_some());
        fremde += fremd.len();
    }
    // Je Geschoss eine Wand, und nur aus der Sicht des zweiten Hauses.
    assert_eq!(fremde, 2);
}
