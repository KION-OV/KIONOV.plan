//! BIM-27 · Innenwände aus Stahlbeton und Brettsperrholz. Die Sollwerte sind
//! von Hand gerechnet: 220 mm Kern mit 2 × 10 mm Putz, Wand 4,00 × 2,50 m.
use super::material::System;
use super::{decode, encode, Book, Spec};
use crate::app::Plan;
use crate::kern::{Doc, Item, Kind, Pt};

fn aufbau(kern: System) -> Spec {
    let mut s = Spec::default();
    s.set_partition(true);
    (s.outside, s.inside, s.core) = (10., 10., 220.);
    s.assign_material(kern);
    s
}
/// Eine freistehende Wand als geladenes Projekt.
fn projekt(kern: System) -> (Doc, Book) {
    let wand = Item {
        id: 1,
        kind: Kind::Wall,
        a: Pt::new(0., 0.),
        b: Pt::new(4., 0.),
        thick: 0.24,
        height: 2.5,
        ..Item::default()
    };
    let d = Doc { items: vec![wand] };
    let mut b = Book::default();
    b.walls.insert(1, aufbau(kern));
    let mut p = Box::new(Plan::new(&Default::default()));
    p.load_project(d, b, "Innenwand");
    (p.doc.clone(), p.book.clone())
}
fn nah(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} statt {b}");
}

#[test]
fn beton_und_holz_sind_gueltige_innenwaende() {
    for (kern, gemauert) in [(System::Masonry, true), (System::Reinforced, false), (System::Clt, false)] {
        let s = aufbau(kern);
        s.range().unwrap();
        assert!(s.partition(), "{kern:?}");
        assert_eq!(s.gemauerte_innenwand(), gemauert, "{kern:?}");
        assert_eq!((s.material(), s.total()), (kern, 240.));
    }
    // Ständer und Verbund brauchen weiter ihre Dämmschicht.
    for kern in [System::SteelFrame, System::TimberComposite] {
        let s = aufbau(kern);
        assert!(!s.partition() && s.range().unwrap_err().contains("Dämmung"), "{kern:?}");
    }
    // Ungleicher Putz ist keine Innenwand.
    let mut s = aufbau(System::Reinforced);
    s.outside = 15.;
    assert!(!s.partition() && s.range().is_err());
}

#[test]
fn der_wechsel_zur_innenwand_behaelt_den_kern() {
    for (vorher, nachher) in [
        (System::Masonry, System::Masonry),
        (System::Reinforced, System::Reinforced),
        (System::Clt, System::Clt),
        (System::SteelFrame, System::Masonry),
    ] {
        let mut s = Spec::default();
        s.assign_material(vorher);
        s.set_partition(true);
        assert!(s.partition());
        assert_eq!(s.material(), nachher);
        s.range().unwrap();
        s.set_partition(false);
        assert!(!s.partition() && s.insulation > 0.);
        assert_eq!(s.material(), nachher);
    }
}

#[test]
fn mengen_nach_handrechnung() {
    // Kern 0,22 × 4,00 × 2,50 = 2,2 m³, Putz je Seite 0,01 × 10 = 0,1 m³.
    for (kern, name) in [(System::Reinforced, "Stahlbeton"), (System::Clt, "Brettsperrholz"), (System::Masonry, "Mauerwerk")] {
        let (d, b) = projekt(kern);
        let m = crate::schichten::mengen(&d, &b);
        let zeilen: Vec<_> = m.iter().map(|z| (z.material, z.mm)).collect();
        assert_eq!(zeilen.len(), 3, "{zeilen:?}");
        let summe = |n: &str| m.iter().filter(|z| z.material == n).map(|z| z.volume).fold(0., |a, b| a + b);
        nah(summe(name), 2.2);
        nah(summe("Innenputz"), 0.2);
        nah(m.iter().map(|z| z.volume).fold(0., |a, b| a + b), 0.24 * 10.);
    }
}

#[test]
fn schnitt_und_ifc_zeigen_den_beton() {
    let (d, b) = projekt(System::Reinforced);
    let p = crate::schnitt::berechne(&d, Pt::new(2., 1.), Pt::new(2., -1.));
    let (bild, _) = crate::schnittbild::zeichne(&d, &b, &p, Some(1));
    let svg = bild.svg_body();
    for text in ["Stahlbeton", "Innenputz", "220 mm", "Seite A"] {
        assert!(svg.contains(text), "{text} fehlt im Schnitt");
    }
    assert!(!svg.contains("Außenputz") && !svg.contains("Mineralwolle") && !svg.contains("Mauerwerk"));

    let ifc = crate::ifc::write(&d, &b, &b.meta).unwrap();
    let lagen: Vec<_> = ifc.lines().filter(|z| z.contains("IFCMATERIALLAYER(")).collect();
    assert_eq!(lagen.len(), 3, "{lagen:?}");
    assert_eq!(lagen.iter().filter(|z| z.contains("INTERIOR_PLASTER") && z.contains(",0.01,")).count(), 2);
    assert_eq!(lagen.iter().filter(|z| z.contains("REINFORCED_CONCRETE") && z.contains(",0.22,")).count(), 1);
    for fremd in ["EXTERIOR_RENDER", "MINERAL_WOOL", "'MASONRY'"] {
        assert!(!ifc.contains(fremd), "{fremd}");
    }
}

#[test]
fn das_dach_fuehrt_betoninnenwaende_nicht() {
    use crate::baukoerper::dach::wand::fuehrbar;
    for kern in System::INNEN {
        let (d, b) = projekt(kern);
        assert!(!fuehrbar(&b, &d.items[0]), "{kern:?}");
    }
    let (d, mut b) = projekt(System::Reinforced);
    let mut aussen = Spec::for_wall(240.);
    aussen.assign_material(System::Reinforced);
    b.walls.insert(1, aussen);
    assert!(fuehrbar(&b, &d.items[0]));
}

#[test]
fn datei_bleibt_gleich_und_kommt_ohne_neues_feld_aus() {
    for kern in System::INNEN {
        let (d, b) = projekt(kern);
        let text = encode(&d, &b);
        let (d2, b2) = decode(text.as_bytes()).unwrap();
        assert_eq!(d, d2);
        assert_eq!(b.walls, b2.walls);
        assert_eq!(text, encode(&d2, &b2));
    }
    // Der Beton steht wie bei Außenwänden im bisherigen Merker.
    let v = serde_json::to_value(aufbau(System::Reinforced)).unwrap();
    assert_eq!(v["concrete"], true);
    assert!(v.get("system").is_none() && v.get("interior").is_none());
}
