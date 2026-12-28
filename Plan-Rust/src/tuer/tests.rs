//! BIM-39, Fälle A, C und D aus `Test/BIM-39/Pruefblatt.md`. Alle Sollwerte
//! sind dort von Hand gerechnet.
use super::liste::zeilen;
use super::pruefung::{laenge, pruefe};
use super::*;
use crate::app::Plan;
use crate::detail::Book;
use crate::kern::{Doc, Pt};
use crate::oeffnung::{Auftrag, Bezug, Seite};

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} != {b}");
}
fn plan(ecken: [(f64, f64); 4], thick: f64, height: f64) -> Plan {
    let items = (0..4)
        .map(|i| {
            let (a, b) = (ecken[i], ecken[(i + 1) % 4]);
            let (a, b) = (Pt::new(a.0, a.1), Pt::new(b.0, b.1));
            Item { id: i as u32 + 1, kind: Kind::Wall, a, b, thick, height, ..Item::default() }
        })
        .collect();
    let mut p = Plan::new(&eframe::egui::Context::default());
    p.load_project(Doc { items, ..Doc::default() }, Book::default(), "Prüfung");
    p
}
/// Garage, innen 3,50 × 6,00 m. Wand 1 ist die Torseite, 3,80 m auf der Achse.
pub(crate) fn garage() -> Plan {
    plan([(0., 0.), (3.8, 0.), (3.8, 6.3), (0., 6.3)], 0.3, 2.5)
}
pub(crate) fn setzen(p: &mut Plan, wand: u32, mitte: f64, bauart: &str, masse: [f64; 2]) -> u32 {
    let vorher: Vec<u32> = p.doc.items.iter().map(|i| i.id).collect();
    Auftrag::Setzen {
        wand,
        mitte,
        bauart: bauart.into(),
        breite: Some(masse[0]),
        hoehe: Some(masse[1]),
        bruestung: None,
        band: None,
        richtung: Some(Richtung::Innen),
        verschattung: None,
    }
    .ausfuehren(p)
    .unwrap();
    p.doc.items.iter().find(|i| !vorher.contains(&i.id)).unwrap().id
}

#[test]
fn sektionaltor_mit_zu_niedrigem_sturz_wird_erklaert() {
    let mut p = garage();
    let id = setzen(&mut p, 1, 1.9, "tor_sektional", [2.5, 2.38]);
    let b = pruefe(&p.doc, &p.book, id).unwrap();
    let sturz = b.mass("Über dem Sturz");
    near(sturz.vorhanden.unwrap(), 0.12);
    near(sturz.fehlt().unwrap(), 0.08);
    near(b.mass("Links").vorhanden.unwrap(), 0.5);
    near(b.mass("Rechts").vorhanden.unwrap(), 0.5);
    near(b.mass("Tiefe").vorhanden.unwrap(), 6.);
    near(b.mass("Tiefe").gebraucht, 2.88);
    assert_eq!(b.hinweise.len(), 1);
    for teil in ["fehlen 8 cm", "Vorhanden sind 12 cm", "gebraucht werden 20 cm", "höchstens 2,30 m"] {
        assert!(b.hinweise[0].contains(teil), "{teil}: {}", b.hinweise[0]);
    }
    // Der Hinweis steht sofort in der Meldung und in der Liste.
    let (text, warnung) = p.notice.clone().map(|n| (n.0.to_string(), n.1)).unwrap();
    assert!(warnung && text.contains("fehlen 8 cm"), "{text}");
    assert_eq!(zeilen(&p.doc, &p.book)[0].hinweise, b.hinweise);

    // Niedriger, dann passt das Tor.
    Auftrag::Masse { id, breite: None, hoehe: Some(2.3), bruestung: None, bezug: Bezug::Rohbau }.ausfuehren(&mut p).unwrap();
    let b = pruefe(&p.doc, &p.book, id).unwrap();
    assert!(b.hinweise.is_empty(), "{:?}", b.hinweise);
    near(b.mass("Über dem Sturz").vorhanden.unwrap(), 0.2);
    p.history(false);
    assert_eq!(pruefe(&p.doc, &p.book, id).unwrap().hinweise.len(), 1);
}

#[test]
fn breites_tor_braucht_seitenraum() {
    let mut p = garage();
    let id = setzen(&mut p, 1, 1.9, "tor_sektional", [3.4, 2.3]);
    let b = pruefe(&p.doc, &p.book, id).unwrap();
    near(b.mass("Links").vorhanden.unwrap(), 0.05);
    near(b.mass("Rechts").fehlt().unwrap(), 0.05);
    assert_eq!(b.hinweise.len(), 1);
    assert!(b.hinweise[0].contains("Links und rechts") && b.hinweise[0].contains("fehlen 5 cm"), "{}", b.hinweise[0]);
}

#[test]
fn abgehaengte_decke_zaehlt_als_sturzraum() {
    let mut p = garage();
    let id = setzen(&mut p, 1, 1.9, "tor_sektional", [2.5, 2.3]);
    let typ = crate::ausbau::typen().iter().find(|t| t.art == crate::ausbau::Art::Decke).unwrap();
    crate::ausbau::Auftrag::Anlegen {
        ebene: 0,
        typ: typ.id.clone(),
        ort: crate::ausbau::Ort::Raum { punkt: Pt::new(1.9, 3.) },
        waende: vec![],
    }
    .ausfuehren(&mut p)
    .unwrap();
    let dicke = typ.schichten.iter().map(|s| s.dicke).sum::<f64>();
    let b = pruefe(&p.doc, &p.book, id).unwrap();
    near(b.mass("Über dem Sturz").vorhanden.unwrap(), 0.2 - dicke);
    assert_eq!(b.hinweise.len(), 1);
}

#[test]
fn tasche_prueft_wandlaenge_auf_der_laufseite() {
    let mut p = plan([(0., 0.), (6., 0.), (6., 4.), (0., 4.)], 0.36, 2.75);
    let id = setzen(&mut p, 1, 5.2, "tuer_tasche", [0.885, 2.01]);
    let wand = p.doc.items.iter().find(|w| w.id == 1).unwrap().clone();
    let mut frei = Vec::new();
    for band in [Seite::Links, Seite::Rechts] {
        Auftrag::Anschlag { id, band: Some(band), richtung: None }.ausfuehren(&mut p).unwrap();
        let b = pruefe(&p.doc, &p.book, id).unwrap();
        let m = b.mass("Tasche").clone();
        near(m.gebraucht, 0.855);
        frei.push((m.vorhanden.unwrap(), b.hinweise.len()));
        let item = p.doc.items.iter().find(|i| i.id == id).unwrap();
        assert!(anschlagtext(item, &wand, p.book.oeffnungen.zu(id).unwrap()).contains(band.titel()));
    }
    frei.sort_by(|a, b| a.0.total_cmp(&b.0));
    near(frei[0].0, 0.3575);
    near(frei[1].0, 4.7575);
    assert_eq!((frei[0].1, frei[1].1), (1, 0));
}

#[test]
fn glastuer_masse_liste_und_verbreitern() {
    let (mut p, id) = crate::glaswand::tests::buero_plan();
    let zeile = |p: &Plan| zeilen(&p.doc, &p.book).into_iter().find(|z| z.id == id).unwrap();
    let z = zeile(&p);
    assert_eq!(z.bauart, "Glastür Drehflügel");
    near(z.licht.unwrap()[0], 0.92);
    near(z.licht.unwrap()[1], 2.06);
    Auftrag::Masse { id, breite: Some(1.2), hoehe: None, bruestung: None, bezug: Bezug::Rohbau }.ausfuehren(&mut p).unwrap();
    near(zeile(&p).licht.unwrap()[0], 1.12);
    p.history(false);
    assert_eq!(zeile(&p), z);
}

#[test]
fn angaben_brauchen_eine_quelle_und_bleiben_beim_wechsel() {
    let mut p = garage();
    let id = setzen(&mut p, 1, 1.9, "tuer_innen", [1.01, 2.135]);
    let ohne = Angabe { wert: "EI2 30-C5".into(), quelle: " ".into() };
    let e = Auftrag::Angabe { id, art: Angabenart::Feuerschutz, angabe: Some(ohne) }.ausfuehren(&mut p).unwrap_err();
    assert!(e.contains("Quelle"), "{e}");
    let mit = Angabe { wert: "EI2 30-C5".into(), quelle: "Synthetische Festlegung".into() };
    Auftrag::Angabe { id, art: Angabenart::Feuerschutz, angabe: Some(mit.clone()) }.ausfuehren(&mut p).unwrap();
    Auftrag::Bauart { id, bauart: "tuer_pendel".into() }.ausfuehren(&mut p).unwrap();
    assert_eq!(p.book.oeffnungen.zu(id).unwrap().tuer.angaben[&Angabenart::Feuerschutz], mit);
    let z = &zeilen(&p.doc, &p.book)[0];
    assert_eq!((z.angabe(Angabenart::Feuerschutz), z.angabe(Angabenart::Beschlag)), ("EI2 30-C5", "offen"));
    assert_eq!(z.anschlag, "schlägt nach beiden Seiten");
    // Speichern und erneut öffnen.
    let book: Book = serde_json::from_str(&serde_json::to_string(&p.book).unwrap()).unwrap();
    assert_eq!(book.oeffnungen, p.book.oeffnungen);
}

#[test]
fn tore_stehen_nur_allein_und_nur_in_tueren() {
    let mut p = garage();
    let id = setzen(&mut p, 1, 1.9, "tor_roll", [2.5, 2.1]);
    let f = crate::oeffnung::Fluegel::neu(Fluegelart::Roll, Seite::Links);
    let e = Auftrag::Teilung { id, fluegel: vec![f, f] }.ausfuehren(&mut p).unwrap_err();
    assert!(e.contains("allein"), "{e}");
    // Ohne Raumbedarf bleibt die Prüfung offen statt etwas anzunehmen.
    Auftrag::Raumbedarf { id, raumbedarf: None }.ausfuehren(&mut p).unwrap();
    let b = pruefe(&p.doc, &p.book, id).unwrap();
    assert!(b.masse.is_empty() && b.offen.is_some());
    assert!(ansicht::teile(p.doc.items.last().unwrap(), p.book.oeffnungen.zu(id).unwrap(), 0.3).is_empty());
}

#[test]
fn agent_setzt_ein_tor_und_meldet_den_sturz() {
    let mut p = garage();
    let text = r#"{"auftrag":"setzen","wand":1,"mitte":1.9,"bauart":"tor_sektional","breite":2.5,"hoehe":2.38}"#;
    let v = (FACHAUFTRAG.vorschau)(&p, text).unwrap();
    assert!(v.unsicher.iter().any(|t| t.contains("fehlen 8 cm")), "{:?}", v.unsicher);
    (FACHAUFTRAG.ausfuehren)(&mut p, text).unwrap();
    assert_eq!(p.doc.items.len(), 5);
    p.history(false);
    assert_eq!(p.doc.items.len(), 4);
    let fenster = r#"{"auftrag":"setzen","wand":1,"mitte":1.9,"bauart":"fenster_kipp"}"#;
    assert!((FACHAUFTRAG.vorschau)(&p, fenster).is_err());
}

#[test]
fn laengen_lesen_sich_wie_auf_der_baustelle() {
    assert_eq!(laenge(0.08), "8 cm");
    assert_eq!(laenge(0.4975), "49,8 cm");
    assert_eq!(laenge(2.3), "2,30 m");
}
