//! BIM-48 · Abnahmeraum mit einer gebogenen und einer geneigten Wand. Alle
//! Sollwerte stehen in Plan-Rust/Test/BIM-48/Handrechnung.md und wurden vor dem
//! ersten Lauf festgelegt. Danach kam nur das gerade Stück am Ende des Bogens
//! dazu.
use super::auftrag::Bereich;
use super::*;
use crate::app::Plan;
use crate::fensterprobe::wandformbild::{self as probe, raum, raum_geformt, RAUM_BOGEN, RAUM_NEIGUNG};
use crate::listen::{zeilen, Art, Spalte, Zeile};
use crate::mitrechnung::mengenliste::{self, Posten, Speicher};
use crate::mitrechnung::Modellstand;
use crate::raeume::{erkennen, im_modell};
use crate::schichten::{mengen, Menge};
use crate::werkbereich::Fach;
use eframe::egui::Context;
use serde_json::json;

/// Zulässige Abweichung je Schicht aus der Stirnfläche der Bogenwand.
const SCHICHTEN: [(f64, f64); 4] = [(0.806980, 1e-5), (5.277532, 2e-4), (8.563299, 6e-4), (0.730876, 1e-5)];

#[track_caller]
fn nah(a: f64, b: f64, e: f64) {
    assert!((a - b).abs() <= e, "Soll {b}, ist {a}");
}
fn plan((doc, book): (Doc, Book)) -> Box<Plan> {
    let mut p = Box::new(Plan::new(&Context::default()));
    p.load_project(doc, book, "BIM-48");
    p
}
/// Volumen von Außenputz, Dämmung, Tragschicht und Innenputz über alle Wände.
fn schichtsummen(doc: &Doc, book: &Book) -> [f64; 4] {
    let mut out = [0.; 4];
    for wand in 1..=4 {
        let l: Vec<Menge> = mengen(doc, book).into_iter().filter(|m| m.wall == wand && !m.edge_band).collect();
        assert_eq!(l.iter().map(|m| m.mm.round()).collect::<Vec<_>>(), [15., 100., 170., 15.]);
        l.iter().zip(&mut out).for_each(|(m, s)| *s += m.volume);
    }
    out
}
fn raumzeile(doc: &Doc, book: &Book) -> Zeile {
    let mut z = zeilen(doc, book, Art::Raum);
    assert_eq!(z.len(), 1);
    z.remove(0)
}
#[track_caller]
fn zeile_ist(z: &Zeile, soll: [f64; 4]) {
    for (s, soll) in [Spalte::Flaeche, Spalte::Umfang, Spalte::Volumen, Spalte::Wandflaeche].into_iter().zip(soll) {
        let m = &z.mengen[&s];
        nah(m.wert.unwrap_or_else(|| panic!("{s:?} ist offen: {:?}", m.offen)), soll, 1e-5);
    }
}
fn posten(doc: &Doc, book: &Book) -> Vec<Posten> {
    mengenliste::liste(&Modellstand { doc: doc.clone(), book: book.clone(), revision: [1, 0] })
}

#[test]
fn raum_mit_bogen_und_neigung_wie_von_hand() {
    let (doc, book) = raum_geformt();
    let r = &im_modell(&doc, &book)[0];
    assert!(r.innen);
    nah(r.flaeche, 30.804284, 1e-6);
    nah(r.umfang(), 21.341382, 1e-6);
    nah(r.inhalt(r.flaeche, 0., 2.5).unwrap(), 75.229459, 1e-6);
    nah(crate::platte::flaeche(r.achszug()), 34.087528, 1e-6);
    // Dieselben Werte im Raumbuch, die Türen auf der Wandseite gemessen.
    zeile_ist(&raumzeile(&doc, &book), [30.804284, 21.341382, 75.229459, 48.652053]);
}

#[test]
fn jede_schicht_wie_von_hand() {
    let (doc, book) = raum_geformt();
    let ist = schichtsummen(&doc, &book);
    for (v, (soll, e)) in ist.into_iter().zip(SCHICHTEN) {
        nah(v, soll, e);
    }
    nah(ist.iter().sum(), 15.378687, 8e-4);
}

/// Mitlaufende Kosten lesen dieselben Volumen wie der Mengenauszug.
#[test]
fn kosten_rechnen_mit_denselben_schichtmengen() {
    for (doc, book) in [raum(), raum_geformt()] {
        let liste = posten(&doc, &book);
        let mut gesehen = BTreeMap::new();
        for m in mengen(&doc, &book) {
            let key = crate::kosten::schichtschluessel(&book, &m, &mut gesehen);
            let e = liste.iter().filter_map(|p| p.einzel.as_ref()).find(|e| e.schluessel == key).expect(m.material);
            assert_eq!(e.basis, m.volume, "Wand {} · {}", m.wall, m.material);
        }
    }
}

#[test]
fn huelle_und_platte_wie_von_hand() {
    let (doc, book) = raum_geformt();
    let h = book.house.as_ref().unwrap();
    nah(crate::platte::flaeche(&h.levels[0].plate.outline), 34.087528, 1e-6);
    nah(crate::platte::flaeche(&h.roof.outline), 34.087528, 1e-6);
    let e = crate::einheiten::rechnen(&doc, &book);
    nah(e.geschosse[0].bgf.unwrap(), 37.534758, 1e-5);
    nah(e.geschosse[0].nrf, 30.804284, 1e-5);
    // Randkörper liegen am Bogen vor der Plattenkante.
    let rand: Vec<_> = mengen(&doc, &book).into_iter().filter(|m| m.wall == RAUM_BOGEN && m.edge_band).collect();
    assert!(!rand.is_empty() && rand.iter().all(|m| m.volume > 0. && m.edge == Some(true)));
}

#[test]
fn gerader_raum_wie_von_hand() {
    let (doc, book) = raum();
    let soll = [0.80475, 5.25, 8.466, 0.71925];
    schichtsummen(&doc, &book).into_iter().zip(soll).for_each(|(v, s)| nah(v, s, 1e-9));
    zeile_ist(&raumzeile(&doc, &book), [26.79, 20.8, 66.975, 47.8]);
    let e = crate::einheiten::rechnen(&doc, &book);
    nah(e.geschosse[0].bgf.unwrap(), 33.39, 1e-9);
}

/// Eine Form an einer entfernten Wand ändert am geraden Raum kein Bit.
#[test]
fn gerade_waende_behalten_exakt_ihre_werte() {
    let (mut doc, mut ohne) = raum();
    // Ohne Haus, denn eine zweite Hülle hätte keine gemeinsame Platte.
    ohne.house = None;
    let fern = Item { id: 90, a: Pt::new(20., 0.), b: Pt::new(26., 0.), ..doc.items[0].clone() };
    doc.items.push(fern);
    let mut mit = ohne.clone();
    mit.volumes.forms.0.insert(90, Profile { bow: 0.5, lean: 0.05, ..Default::default() });
    let schichten = |b: &Book| -> Vec<String> {
        mengen(&doc, b).iter().filter(|m| m.wall != 90).map(|m| format!("{m:?}")).collect()
    };
    assert_eq!(schichten(&ohne).len(), 16);
    assert_eq!(schichten(&ohne), schichten(&mit));
    let raeume = |l: Vec<crate::raeume::Raum>| -> Vec<String> {
        l.iter().map(|r| format!("{r:?} {} {:?}", r.umfang(), r.inhalt(r.flaeche, 0., 2.5))).collect()
    };
    assert_eq!(raeume(erkennen(&doc)), raeume(im_modell(&doc, &mit)));
    let zeile = |b: &Book| format!("{:?}", raumzeile(&doc, b).mengen);
    assert_eq!(zeile(&ohne), zeile(&mit));
    let liste = |b: &Book| -> Vec<Posten> {
        posten(&doc, b).into_iter().filter(|p| p.objekt.is_some_and(|id| id != 90)).collect()
    };
    assert!(!liste(&ohne).is_empty());
    assert_eq!(liste(&ohne), liste(&mit));
}

/// Wandform und Plattenkante sind eine Änderung und ein Rücknahmeschritt.
#[test]
fn platte_folgt_in_einem_schritt_und_bleibt_gespeichert() {
    let mut p = plan(raum());
    let vorher = p.book.clone();
    let kante = |p: &Plan| p.book.house.as_ref().unwrap().levels[0].plate.outline.clone();
    probe::tu(&mut p, &probe::raum_biegen());
    nah(crate::platte::flaeche(&kante(&p)), 34.087528, 1e-6);
    p.history(false);
    assert!(p.book == vorher);
    p.history(true);
    let text = crate::detail::encode(&p.doc, &p.book);
    let (_, book) = crate::detail::decode(text.as_bytes()).unwrap();
    assert!(book.house == p.book.house && book.volumes.forms == p.book.volumes.forms);
    probe::tu(&mut p, &json!({"vorgang": "gerade", "wand": RAUM_BOGEN}));
    assert_eq!(kante(&p), vorher.house.as_ref().unwrap().levels[0].plate.outline);
}

/// Ein Projekt von vor BIM-48 hat am Bogen noch eine gerade Plattenkante.
#[test]
fn alte_plattenkante_wird_auf_wunsch_nachgezogen() {
    let (doc, mut book) = raum_geformt();
    book.house = raum().1.house;
    let hinweise = |b: &Book| {
        Bereich::bericht(&doc, b).befunde.iter().filter(|b| b.text.contains("Plattenkante")).count()
    };
    assert_eq!(hinweise(&book), 1);
    let (neu, text) = probe::auftrag(&probe::raum_biegen()).anwenden(&doc, &book).unwrap();
    assert!(text.contains("Plattenkante"), "{text}");
    assert_eq!(hinweise(&neu), 0);
    assert!(neu.volumes.forms == book.volumes.forms);
    nah(crate::platte::flaeche(&neu.house.unwrap().levels[0].plate.outline), 34.087528, 1e-6);
}

/// Der Speicher der mitlaufenden Mengen bemerkt eine Wandform.
#[test]
fn mitlaufende_mengen_folgen_der_aenderung() {
    let (doc, gerade) = raum();
    let mut speicher = Speicher::default();
    let abbruch = Default::default();
    speicher.liste(&doc, &gerade, &abbruch).unwrap();
    let (_, geformt) = raum_geformt();
    assert_eq!(speicher.liste(&doc, &geformt, &abbruch).unwrap(), posten(&doc, &geformt));
}

#[test]
fn ecken_an_der_geneigten_wand_gelten_als_verschnitten() {
    let (doc, book) = raum_geformt();
    let b = Bereich::bericht(&doc, &book).befunde;
    assert!(b.iter().all(|b| b.bauteil != RAUM_NEIGUNG.to_string()), "{b:?}");
}
