//! PLN-16 · Werkblätter im Planbuch: anlegen, veralten, nachführen, speichern.
use super::layout;
use super::*;
use crate::ausfuehrung::werkblatt::{beispiel, Auswahl};
use crate::kern::{Kind, Pt};
use crate::oeffnung::{Auftrag as Oeffnung, Bezug};
use crate::referenzgebaeude::{bauen, geschoss};
use crate::{referenzhotel, referenzwohnhaus};
use eframe::egui::Context;

fn haus() -> Box<Plan> {
    let _ = Plan::new(&Context::default());
    bauen(&referenzwohnhaus::GEBAEUDE).unwrap()
}
fn anlegen(p: &mut Plan, auswahl: Auswahl, gegenstand: Option<&str>) -> Result<String, String> {
    Auftrag::Werkblaetter { auswahl, gegenstand: gegenstand.map(Into::into) }.ausfuehren(p)
}
fn blaetter(p: &Plan, name: &str) -> Vec<usize> {
    let ist = |s: &Source| matches!(s, Source::Fach(n, _) if n == name);
    let s = &p.book.sheets.pages;
    (0..s.len()).filter(|i| s[*i].views.iter().any(|v| ist(&v.source))).collect()
}
fn veraltet(p: &Plan) -> Vec<String> {
    let s = &p.book.sheets;
    let alt = |i: &usize| !layout::compose(&p.doc, &p.book, s, *i).unwrap().veraltet.is_empty();
    (0..s.pages.len()).filter(alt).map(|i| s.pages[i].nr.clone()).collect()
}
fn fenster(p: &Plan) -> u32 {
    let d = p.book.house.as_ref().unwrap().doc(&p.doc, 1);
    let hier = |i: &&crate::kern::Item| i.kind == Kind::Window && ((i.a + i.b) * 0.5).dist(Pt::new(1.8, 0.)) < 0.01;
    d.items.iter().find(hier).unwrap().id
}

#[test]
fn jeder_typ_erhaelt_ein_blatt_und_passt_darauf() {
    let mut p = haus();
    let vorher = p.book.sheets.clone();
    anlegen(&mut p, Auswahl::Fenster, None).unwrap();
    // Zweiflügelig, Dreh-Kipp, dreiteilig, Hebeschiebe und Fenstertür.
    assert_eq!(blaetter(&p, "fensterblatt").len(), 5);
    let s = &p.book.sheets;
    for i in blaetter(&p, "fensterblatt") {
        let l = layout::compose(&p.doc, &p.book, s, i).unwrap();
        assert!(l.errors.is_empty(), "{}: {:?}", s.pages[i].nr, l.errors);
        assert!(s.pages[i].nr.starts_with("FE-"), "{}", s.pages[i].nr);
        assert_eq!(s.pages[i].views[0].scale, 20);
    }
    // Ein Schritt zurück entfernt alle Blätter auf einmal.
    assert!(p.apply_step(false).unwrap());
    assert_eq!(p.book.sheets, vorher);
    // Beim zweiten Mal fehlt nichts mehr.
    assert!(p.apply_step(true).unwrap());
    let nochmal = anlegen(&mut p, Auswahl::Fenster, None);
    assert_eq!(blaetter(&p, "fensterblatt").len(), 5, "{nochmal:?}");
}

#[test]
fn tueren_treppen_und_baeder_passen_auf_ihre_blaetter() {
    let mut p = haus();
    for a in [Auswahl::Tueren, Auswahl::Treppen] {
        anlegen(&mut p, a, None).unwrap();
    }
    let mut h = bauen(&referenzhotel::GEBAEUDE).unwrap();
    let bad = beispiel::raum(&h).unwrap();
    beispiel::einrichten(&mut h).unwrap();
    anlegen(&mut h, Auswahl::Baeder, Some(&bad)).unwrap();
    assert_eq!(blaetter(&h, "badplan").len(), 1);
    for p in [p, h] {
        let s = &p.book.sheets;
        for i in ["tuerblatt", "treppenplan", "badplan"].iter().flat_map(|n| blaetter(&p, n)) {
            let l = layout::compose(&p.doc, &p.book, s, i).unwrap();
            assert!(l.errors.is_empty(), "{} {}: {:?}", s.pages[i].nr, s.pages[i].name, l.errors);
        }
    }
}

#[test]
fn geaendertes_fenster_macht_sein_blatt_veraltet() {
    let mut p = haus();
    let id = fenster(&p);
    anlegen(&mut p, Auswahl::Fenster, Some(&format!("F-{id:02}"))).unwrap();
    assert_eq!(blaetter(&p, "fensterblatt").len(), 1);
    assert!(veraltet(&p).is_empty());
    geschoss(&mut p, 1).unwrap();
    Oeffnung::Masse { id, bezug: Bezug::Rohbau, breite: Some(1.76), hoehe: None, bruestung: None }.ausfuehren(&mut p).unwrap();
    assert_eq!(veraltet(&p), ["FE-01"]);
    Auftrag::Nachfuehren { blaetter: vec![] }.ausfuehren(&mut p).unwrap();
    assert!(veraltet(&p).is_empty());
    // Der abgespaltene Typ bekommt auf Wunsch sein eigenes Blatt.
    anlegen(&mut p, Auswahl::Fenster, None).unwrap();
    assert_eq!(blaetter(&p, "fensterblatt").len(), 6);
}

#[test]
fn hand_und_ki_agent_senden_denselben_auftrag() {
    for a in Auswahl::ALLE {
        let t = format!(r#"{{"auftrag":"werkblaetter","auswahl":"{}"}}"#, a.schluessel());
        assert_eq!(Auftrag::aus_json(&t).unwrap(), Auftrag::Werkblaetter { auswahl: a, gegenstand: None });
    }
    assert!(Auftrag::aus_json(r#"{"auftrag":"werkblaetter","auswahl":"dach"}"#).is_err());
}

#[test]
fn werkblaetter_ueberstehen_speichern_und_alte_dateien_bleiben_lesbar() {
    let mut p = haus();
    anlegen(&mut p, Auswahl::Treppen, None).unwrap();
    let (doc, book) = crate::detail::decode(crate::detail::encode(&p.doc, &p.book).as_bytes()).unwrap();
    assert_eq!(book.sheets, p.book.sheets);
    for i in 0..book.sheets.pages.len() {
        let l = layout::compose(&doc, &book, &book.sheets, i).unwrap();
        assert!(l.veraltet.is_empty() && !l.ohne_stand, "{:?}", l.veraltet);
    }
    // Ein Planbuch ohne Werkblätter wird unverändert geschrieben und gelesen.
    let s = Sheets::first(&p.book);
    let text = serde_json::to_string(&s).unwrap();
    assert!(!text.contains("fensterblatt") && !text.contains("badplan"));
    assert_eq!(serde_json::from_str::<Sheets>(&text).unwrap(), s);
}
