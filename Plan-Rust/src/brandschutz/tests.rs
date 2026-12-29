//! BRA-01 · Abnahme Brandabschnitte. Nur synthetische Werte.
//! Bericht: Plan-Rust/Test/BRA-01/Brandabschnitte.md
//!
//! Prüfhaus, Achsmaße in m, Wände 0,20 m dick, lichte Höhe 3,00 m, zwei
//! gleiche Geschosse:
//!
//! ```text
//!   0        4    6        10
//! 0 +--------+----+--------+
//!   |        | S  |        |
//! 2 |   A    +-2--+   B    |   Tür 11: Wand 5, y 3 bis 4
//!   |        11            |   Tür 12: Wand 6, x 4,6 bis 5,4
//! 6 +--------+-------------+
//! ```
use super::ansicht::{grundrisslinien, schnitt};
use super::grenze::{Grenzen, Paar, Seite};
use super::luecken::{durchdringungen, Lueckenart, Strecke};
use super::rechenstand::{paarschluessel, VERFAHREN};
use super::*;
use crate::app::Plan;
use crate::detail::Book;
use crate::gebaeude::House;
use crate::kern::{Doc, Item, Kind, Pt};
use crate::platte::decke;
use crate::rechnung::reproduziere;
use eframe::egui::Context;

mod ablauf;
mod abschottung;
mod dach;
mod eigenschaften;
mod fluchtwege;

const HOEHE: f64 = 3.;
const BA1: Seite = Seite::Abschnitt(1);
const BA2: Seite = Seite::Abschnitt(2);
const BA3: Seite = Seite::Abschnitt(3);

fn nah(ist: f64, soll: f64, was: &str) {
    assert!(
        (ist - soll).abs() < 1e-6,
        "{was}: Soll {soll:.6}, ist {ist:.6}"
    );
}
fn wand(id: u32, a: (f64, f64), b: (f64, f64)) -> Item {
    Item {
        id,
        kind: Kind::Wall,
        a: Pt::new(a.0, a.1),
        b: Pt::new(b.0, b.1),
        thick: 0.2,
        height: HOEHE,
        sill: 0.,
        host: 0,
        back_swing: false,
    }
}
fn tuer(id: u32, host: u32, a: (f64, f64), b: (f64, f64)) -> Item {
    Item {
        kind: Kind::Door,
        thick: 0.08,
        height: 2.,
        host,
        ..wand(id, a, b)
    }
}
fn zeichnung() -> Doc {
    Doc {
        items: vec![
            wand(1, (0., 0.), (10., 0.)),
            wand(2, (10., 0.), (10., 6.)),
            wand(3, (10., 6.), (0., 6.)),
            wand(4, (0., 6.), (0., 0.)),
            wand(5, (4., 0.), (4., 6.)),
            wand(6, (4., 2.), (6., 2.)),
            wand(7, (6., 2.), (6., 0.)),
            tuer(11, 5, (4., 3.), (4., 4.)),
            tuer(12, 6, (4.6, 2.), (5.4, 2.)),
        ],
    }
}
fn rechteck(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<Pt> {
    vec![
        Pt::new(x0, y0),
        Pt::new(x1, y0),
        Pt::new(x1, y1),
        Pt::new(x0, y1),
    ]
}
fn haus() -> Box<Plan> {
    let doc = zeichnung();
    let mut h = House::new(&doc).unwrap();
    h.add(&doc, true).unwrap();
    let book = Book {
        house: Some(h),
        ..Default::default()
    };
    let mut p = Box::new(Plan::new(&Context::default()));
    p.load_project(doc, book, "BRA-01 Prüfhaus");
    p
}
fn luftraum(p: &mut Plan, kontur: Vec<Pt>) {
    crate::teilgeschoss::Auftrag::Bereich {
        art: crate::teilgeschoss::Art::Luftraum,
        ebene: 0,
        bis: Some(1),
        kontur,
    }
    .ausfuehren(p)
    .unwrap();
}
/// Raumschlüssel über einen Punkt im Raum.
fn raum(p: &Plan, ebene: usize, x: f64, y: f64) -> String {
    raeume(&p.doc, &p.book)
        .into_iter()
        .find(|r| r.ebene == ebene && crate::teilgeschoss::innen(&r.punkte, Pt::new(x, y)))
        .unwrap()
        .key
}
const A: (f64, f64) = (2., 3.);
const B: (f64, f64) = (8., 3.);
const S: (f64, f64) = (5., 1.);
fn anlegen(p: &mut Plan, name: &str, orte: &[(usize, (f64, f64))]) {
    let raeume = orte.iter().map(|(e, (x, y))| raum(p, *e, *x, *y)).collect();
    Auftrag::Anlegen {
        name: name.into(),
        raeume,
    }
    .ausfuehren(p)
    .unwrap();
}
/// BA 1: A in beiden Geschossen und B oben. BA 2: B unten. BA 3: Schacht.
fn abnahme() -> Box<Plan> {
    let mut p = haus();
    luftraum(&mut p, rechteck(4.1, 0.1, 5.9, 1.9));
    anlegen(&mut p, "West und oben", &[(0, A), (1, A), (1, B)]);
    anlegen(&mut p, "Ost unten", &[(0, B)]);
    anlegen(&mut p, "Schacht", &[(0, S), (1, S)]);
    p
}
fn stand(p: &Plan) -> Auswertung {
    auswerten(&p.doc, &p.book, None).unwrap()
}
fn wert(a: &Auswertung, paar: Paar, name: &str) -> f64 {
    a.rechenstand
        .wert(&format!("grenze_{}.{name}", paarschluessel(paar)))
        .unwrap()
}

/// Unabhängige Gegenrechnung: Das Prüfhaus als Raster aus Zellen von 0,5 m.
/// Jede Zelle kennt nur ihren Abschnitt aus den Rohmaßen oben. Wandlänge ist
/// die Zahl der Zellkanten zwischen verschiedenen Abschnitten, Deckenfläche
/// die Zahl der Zellen mit verschiedenem Abschnitt darüber.
fn raster() -> BTreeMap<Paar, (f64, f64)> {
    const N: (i32, i32) = (20, 12);
    let zelle = |e: i32, i: i32, j: i32| -> Seite {
        if !(0..2).contains(&e) || !(0..N.0).contains(&i) || !(0..N.1).contains(&j) {
            Seite::Aussen
        } else if i < 8 {
            BA1
        } else if i < 12 && j < 4 {
            BA3
        } else if e == 0 {
            BA2
        } else {
            BA1
        }
    };
    let mut out: BTreeMap<Paar, (f64, f64)> = BTreeMap::new();
    for e in -1..2 {
        for i in -1..N.0 {
            for j in -1..N.1 {
                let hier = zelle(e, i, j);
                for (nachbar, laenge, flaeche) in [
                    (zelle(e, i + 1, j), 0.5, 0.),
                    (zelle(e, i, j + 1), 0.5, 0.),
                    (zelle(e + 1, i, j), 0., 0.25),
                ] {
                    if nachbar != hier {
                        let paar = [hier.min(nachbar), hier.max(nachbar)];
                        let s = out.entry(paar).or_default();
                        s.0 += laenge;
                        s.1 += flaeche;
                    }
                }
            }
        }
    }
    out
}

/// Abnahme 1: Grenze über zwei Geschosse mit durchgehendem Schacht, von Hand
/// nachgerechnet.
#[test]
fn abnahme_1_grenze_ueber_zwei_geschosse_mit_schacht() {
    let p = abnahme();
    let a = stand(&p);
    let g = &a.grenzen;
    assert_eq!(g.raeume.len(), 6);
    // Lichte Flächen: A 3,8 × 5,8; B 5,8 × 5,8 − 2,0 × 2,0; Schacht 1,8 × 1,8
    // und oben kein Boden.
    let (fa, fb, fs) = (3.8 * 5.8, 5.8 * 5.8 - 4., 1.8 * 1.8);
    nah(a.wert("abschnitt_1.grundflaeche"), 2. * fa + fb, "BA 1");
    nah(a.wert("abschnitt_2.grundflaeche"), fb, "BA 2");
    nah(a.wert("abschnitt_3.grundflaeche"), fs, "BA 3");
    nah(a.wert("abschnitt_1.geschosse"), 2., "Geschosse BA 1");
    // BA 1 | BA 2: Wand 5 von y 2 bis 6 mit Tür 11, Decke über B.
    let ab = [BA1, BA2];
    nah(wert(&a, ab, "wand_laenge"), 4., "Länge 1|2");
    nah(wert(&a, ab, "wand_brutto"), 12., "Wand 1|2");
    nah(wert(&a, ab, "wand_oeffnungen"), 2., "Türen 1|2");
    nah(wert(&a, ab, "wand_netto"), 10., "Wand netto 1|2");
    nah(wert(&a, ab, "decke_netto"), 32., "Decke 1|2");
    // BA 1 | BA 3: unten Wand 5 (2 m), oben Wand 5, 6 und 7 (6 m) mit Tür 12.
    let ac = [BA1, BA3];
    nah(wert(&a, ac, "wand_brutto"), 24., "Wand 1|3");
    nah(wert(&a, ac, "wand_netto"), 24. - 1.6, "Wand netto 1|3");
    nah(wert(&a, ac, "decke_brutto"), 0., "Decke 1|3");
    // BA 2 | BA 3: Wand 6 und 7 unten.
    let bc = [BA2, BA3];
    nah(wert(&a, bc, "wand_netto"), 12. - 1.6, "Wand netto 2|3");
    // Der Schacht läuft durch: Schachtwände in beiden Geschossen, keine
    // Grenze quer im Schacht und damit keine offene Stelle.
    for ebene in 0..2 {
        assert!(g
            .waende
            .iter()
            .any(|w| w.ebene == ebene && w.paar.contains(&BA3)));
    }
    assert!(g
        .decken
        .iter()
        .all(|d| d.paar[1] == Seite::Aussen || !d.paar.contains(&BA3)));
    assert!(g.luecken.is_empty(), "{:?}", g.luecken);
    nah(a.wert("gesamt.offen"), 0., "offene Fläche");
    nah(
        a.wert("gesamt.netto_innen"),
        10. + 32. + 22.4 + 10.4,
        "Summe innen",
    );
}

/// Abnahme 2: Alle Bruttoflächen gegen das unabhängige Raster.
#[test]
fn abnahme_2_unabhaengige_gegenrechnung_der_flaechen() {
    let a = stand(&abnahme());
    let soll = raster();
    let paare: BTreeSet<Paar> = soll.keys().copied().collect();
    assert_eq!(a.grenzen.paare(), paare);
    for (paar, (laenge, flaeche)) in soll {
        let name = paarschluessel(paar);
        nah(wert(&a, paar, "wand_laenge"), laenge, &name);
        nah(wert(&a, paar, "wand_brutto"), laenge * HOEHE, &name);
        nah(wert(&a, paar, "decke_brutto"), flaeche, &name);
    }
}

/// Abnahme 3: dieselbe Grenze im Grundriss und im Schnitt.
#[test]
fn abnahme_3_darstellung_in_grundriss_und_schnitt() {
    let p = abnahme();
    let g = ableiten(&p.doc, &p.book);
    let ab: Vec<_> = grundrisslinien(&g, 0)
        .into_iter()
        .filter(|l| l.paar == [BA1, BA2])
        .map(|l| (l.von.y, l.bis.y, l.oeffnung))
        .collect();
    assert_eq!(ab.len(), 3);
    for (ist, soll) in ab
        .iter()
        .zip([(2., 3., false), (3., 4., true), (4., 6., false)])
    {
        nah(ist.0, soll.0, "Anfang");
        nah(ist.1, soll.1, "Ende");
        assert_eq!(ist.2, soll.2);
    }
    assert!(grundrisslinien(&g, 1).iter().all(|l| l.paar != [BA1, BA2]));

    // Schnitt durch den Schacht. Station = x + 1.
    let z1 = p.book.house.as_ref().unwrap().z(1);
    let s = schnitt(&g, Pt::new(-1., 1.), Pt::new(11., 1.));
    for (x, z, paar) in [
        (5_f64, 0_f64, [BA1, BA3]),
        (7., 0., [BA2, BA3]),
        (5., z1, [BA1, BA3]),
        (7., z1, [BA1, BA3]),
    ] {
        let l = s
            .linien
            .iter()
            .find(|l| (l.von[0] - x).abs() < 1e-6 && (l.bis[0] - x).abs() < 1e-6 && l.von[1] == z)
            .unwrap_or_else(|| panic!("Schachtwand bei {x} auf {z} fehlt"));
        assert_eq!(l.paar, paar);
        assert!(!l.offen);
        nah(l.bis[1] - l.von[1], HOEHE, "Schachtwand");
    }
    // Zwischendecke nur zwischen BA 2 und BA 1, im Schacht unterbrochen.
    let zm = (HOEHE + z1) * 0.5;
    let decke: Vec<_> = s
        .linien
        .iter()
        .filter(|l| (l.von[1] - zm).abs() < 1e-6 && (l.bis[1] - zm).abs() < 1e-6)
        .collect();
    assert_eq!(decke.len(), 1);
    nah(decke[0].von[0], 7., "Decke ab Schachtwand");
    nah(decke[0].bis[0], 11., "Decke bis Außenwand");
    assert!(s.marken.iter().any(|m| m.2 == 3));

    // Schnitt durch Tür 11: unten offen, darüber der Sturz.
    let s = schnitt(&g, Pt::new(-1., 3.5), Pt::new(11., 3.5));
    let tuer: Vec<_> = s
        .linien
        .iter()
        .filter(|l| l.paar == [BA1, BA2] && (l.von[0] - 5.).abs() < 1e-6 && l.bis[1] < 3.1)
        .map(|l| (l.von[1], l.bis[1], l.offen))
        .collect();
    assert_eq!(tuer, vec![(0., 2., true), (2., 3., false)]);
}

/// Grenzfall Luftraum: Innerhalb eines Abschnitts ist er keine Lücke. Liegen
/// die Geschosse in verschiedenen Abschnitten, steht die offene Stelle mit
/// Ort und Fläche im Ergebnis.
#[test]
fn grenzfall_luftraum() {
    let mut p = haus();
    luftraum(&mut p, rechteck(1., 1., 3., 3.));
    anlegen(&mut p, "Halle", &[(0, A), (1, A)]);
    let a = stand(&p);
    assert!(a.grenzen.luecken.is_empty());
    nah(
        a.wert("abschnitt_1.grundflaeche"),
        2. * 3.8 * 5.8 - 4.,
        "Halle ohne Luftraum oben",
    );
    // Der obere Raum wechselt in einen eigenen Abschnitt.
    let oben = raum(&p, 1, A.0, A.1);
    let trennen = Auftrag::Anlegen {
        name: "Oben".into(),
        raeume: vec![oben],
    };
    let vorher = p.book.clone();
    let v = trennen.vorschau(&p.doc, &p.book).unwrap();
    assert_eq!(p.book, vorher, "die Vorschau ändert nichts");
    let luecken =
        |k: &[super::auftrag::Kennzahl]| k.iter().find(|k| k.titel == "Lücken").unwrap().wert;
    assert_eq!((luecken(&v.vorher), luecken(&v.nachher)), (0., 1.));
    trennen.ausfuehren(&mut p).unwrap();
    let a = stand(&p);
    let l = &a.grenzen.luecken[0];
    assert_eq!(a.grenzen.luecken.len(), 1);
    assert_eq!((l.art, l.ebene), (Lueckenart::Deckenoeffnung, 1));
    assert_eq!(l.paar, [BA1, BA2]);
    nah(l.flaeche, 4., "Luftraum");
    nah(l.ort.x, 2., "Ort x");
    nah(l.ort.y, 2., "Ort y");
    let z1 = p.book.house.as_ref().unwrap().z(1);
    nah(l.z, (HOEHE + z1) * 0.5, "Ort z");
    nah(wert(&a, [BA1, BA2], "decke_brutto"), 24., "Decke brutto");
    nah(wert(&a, [BA1, BA2], "decke_netto"), 20., "Decke netto");
    // Im Schnitt ist die Decke zwischen x 1 und 3 offen gezeichnet.
    let s = schnitt(&a.grenzen, Pt::new(0., 2.), Pt::new(10., 2.));
    let offen: Vec<_> = s.linien.iter().filter(|l| l.offen).collect();
    assert_eq!(offen.len(), 1);
    nah(offen[0].von[0], 1., "offen von");
    nah(offen[0].bis[0], 3., "offen bis");
}

/// Grenzfall Schacht, der am Geschoss den Abschnitt wechselt, mit einer
/// Öffnung in einer mehrschichtigen Decke. Eine Öffnung nur im Belag zählt
/// nicht als Durchgang.
#[test]
fn schacht_mit_abschnittswechsel_und_oeffnung_nur_im_belag() {
    let mut p = haus();
    let h = p.book.house.as_ref().unwrap();
    let typ = decke::deckentyp(decke::werkzeug::STANDARDTYP).unwrap();
    decke::Auftrag::Anlegen {
        ebene: 1,
        typ: typ.id.clone(),
        kontur: decke::werkzeug::ausrichten(h.levels[1].plate.outline.clone()),
        unterkante: h.z(1) - typ.dicke(),
    }
    .ausfuehren(&mut p)
    .unwrap();
    let id = *p.book.decken.liste.keys().next().unwrap();
    let oberste = p.book.decken.get(id).unwrap().schichten() - 1;
    for (name, kontur, schichten) in [
        ("Schacht", rechteck(4.2, 0.2, 5.8, 1.8), None),
        ("Matte", rechteck(8., 4., 9., 5.), Some(vec![oberste])),
    ] {
        decke::Auftrag::Oeffnung {
            decke: id,
            oeffnung: decke::Oeffnung {
                id: 0,
                name: name.into(),
                kontur,
                schichten,
            },
        }
        .ausfuehren(&mut p)
        .unwrap();
    }
    anlegen(&mut p, "Unten", &[(0, S), (0, B)]);
    anlegen(&mut p, "Oben", &[(1, S), (1, B)]);
    let g = ableiten(&p.doc, &p.book);
    assert_eq!(g.luecken.len(), 1, "{:?}", g.luecken);
    nah(g.luecken[0].flaeche, 1.6 * 1.6, "Schachtöffnung");
    nah(g.luecken[0].ort.x, 5., "Ort x");
    assert!(g.hinweise.iter().any(|h| h.contains("Matte")));
}

/// Oben gehören zwei Räume zu BA 1. Der volle Name steht nur im größeren.
#[test]
fn voller_name_steht_einmal_je_geschoss() {
    let p = abnahme();
    let a = stand(&p);
    let oben = super::ansicht::namen(&p.book, &a.grenzen, 1);
    let titel: Vec<_> = oben.iter().map(|n| n.2.as_str()).collect();
    assert_eq!(titel.iter().filter(|t| **t == "BA 1").count(), 1, "{titel:?}");
    assert_eq!(titel.iter().filter(|t| t.contains("West und oben")).count(), 1, "{titel:?}");
    // Unten hat jeder Abschnitt einen Raum und damit seinen vollen Namen.
    let unten = super::ansicht::namen(&p.book, &a.grenzen, 0);
    assert!(unten.iter().all(|n| n.2 != format!("BA {}", n.1)), "{unten:?}");
}
