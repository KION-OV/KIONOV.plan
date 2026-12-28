//! BIM-39, Fall B aus `Test/BIM-39/Pruefblatt.md`. Alle Sollwerte sind dort
//! von Hand gerechnet.
use super::*;
use crate::app::Plan;
use crate::kern::Pt;
use crate::oeffnung;

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} != {b}");
}

fn wand(id: u32, a: (f64, f64), b: (f64, f64), thick: f64) -> Item {
    Item { id, kind: Kind::Wall, a: Pt::new(a.0, a.1), b: Pt::new(b.0, b.1), thick, height: 3., ..Item::default() }
}

/// Büroraum, innen 6,00 × 5,00 m. Wand 1 schließt die Seite y = 0.
pub(crate) fn buero() -> Doc {
    let d = Doc {
        items: vec![
            wand(1, (-0.1, -0.04), (6.1, -0.04), 0.08),
            wand(2, (6.1, -0.04), (6.1, 5.1), 0.2),
            wand(3, (6.1, 5.1), (-0.1, 5.1), 0.2),
            wand(4, (-0.1, 5.1), (-0.1, -0.04), 0.2),
        ],
        ..Doc::default()
    };
    crate::kern::validate(&d).unwrap();
    d
}

/// Büroraum mit Glastrennwand und Glastür. Liefert die Nummer der Tür.
pub(crate) fn buero_plan() -> (Plan, u32) {
    let mut p = Plan::new(&eframe::egui::Context::default());
    p.load_project(buero(), Book::default(), "Büro");
    setze(1).ausfuehren(&mut p).unwrap();
    oeffnung::Auftrag::Setzen {
        wand: 1,
        // Die Raumecke liegt 0,10 m hinter dem Wandanfang.
        mitte: 1.6,
        bauart: "tuer_glas".into(),
        breite: None,
        hoehe: None,
        bruestung: None,
        band: None,
        richtung: None,
        verschattung: None,
    }
    .ausfuehren(&mut p)
    .unwrap();
    let id = p.doc.items.iter().find(|i| i.kind == Kind::Door).unwrap().id;
    (p, id)
}

fn setze(wand: u32) -> Auftrag {
    Auftrag::alles(wand, &Glaswand::default())
}

/// Für die Probe der 3D-Szene: erste Wand ohne eigenen Aufbau, sonst wird der
/// Aufbau einer Innenwand vorher entfernt.
pub(crate) fn trennwand(p: &mut Plan) {
    let frei_ = |p: &Plan, w: &Item| {
        super::frei(&p.book, w.id).is_ok() && p.book.fassaden.liste.values().all(|f| f.wand != w.id)
    };
    let id = p.doc.items.iter().find(|w| w.kind == Kind::Wall && frei_(p, w)).expect("freie Wand").id;
    setze(id).ausfuehren(p).unwrap();
}

fn stand(p: &Plan) -> Raster {
    let w = p.doc.items.iter().find(|w| w.id == 1).unwrap();
    raster(&p.doc, &p.book, w).unwrap()
}

fn tabellenwerte(m: Mengen) {
    assert_eq!(m.felder, 6);
    near(m.glas, 14.285);
    near(m.pfosten, 21.);
    near(m.riegel, 11.3);
    near(m.profil, 1.615);
    near(m.glas + m.profil, 15.9);
}

#[test]
fn raster_folgt_der_handrechnung_und_der_tuerbreite() {
    let (mut p, tuer) = buero_plan();
    let r = stand(&p);
    near(r.x[1] - r.x[0], 6.);
    tabellenwerte(r.mengen());
    let glas: Vec<f64> = r.teile.iter().filter(|t| t.art == Teilart::Glas).map(|t| t.x[1] - t.x[0]).collect();
    near(glas[0], 0.9);
    near(glas[1], 1.);
    glas[2..].iter().for_each(|b| near(*b, 0.9375));

    // Tür verbreitern, die Mitte bleibt.
    oeffnung::Auftrag::Masse { id: tuer, breite: Some(1.2), hoehe: None, bruestung: None, bezug: oeffnung::Bezug::Rohbau }
        .ausfuehren(&mut p)
        .unwrap();
    near(stand(&p).mengen().glas, 13.865);
    p.history(false);
    tabellenwerte(stand(&p).mengen());
}

#[test]
fn speichern_oeffnen_und_ruecknahme() {
    let (mut p, _) = buero_plan();
    let text = serde_json::to_string(&p.book).unwrap();
    let book: Book = serde_json::from_str(&text).unwrap();
    assert_eq!(book.glaswaende, p.book.glaswaende);
    let doc: Doc = serde_json::from_str(&serde_json::to_string(&p.doc).unwrap()).unwrap();
    let w = doc.items.iter().find(|w| w.id == 1).unwrap();
    tabellenwerte(raster(&doc, &book, w).unwrap().mengen());
    // Ohne Glastrennwand bleibt die Projektdatei unverändert.
    assert!(!serde_json::to_string(&Book::default()).unwrap().contains("glaswaende"));

    Auftrag::Entfernen { wand: 1 }.ausfuehren(&mut p).unwrap();
    assert!(p.book.glaswaende.is_empty());
    p.history(false);
    tabellenwerte(stand(&p).mengen());
}

#[test]
fn entfernen_bringt_die_fruehere_dicke_zurueck() {
    let mut d = buero();
    d.items[0].thick = 0.2;
    let mut p = Plan::new(&eframe::egui::Context::default());
    p.load_project(d, Book::default(), "Büro");
    setze(1).ausfuehren(&mut p).unwrap();
    near(p.doc.items[0].thick, 0.08);
    Auftrag::Entfernen { wand: 1 }.ausfuehren(&mut p).unwrap();
    near(p.doc.items[0].thick, 0.2);
}

#[test]
fn ungeeignete_waende_und_masse_werden_erklaert() {
    let d = buero();
    let mut b = Book::default();
    b.feet.insert(1, crate::platte::boden::Foot::Tragabsicht);
    assert!(setze(1).anwenden(&d, &b).unwrap_err().contains("tragend"));
    b.feet.clear();
    b.walls.insert(1, crate::detail::Spec::for_wall(80.));
    assert!(setze(1).anwenden(&d, &b).unwrap_err().contains("Schichtaufbau"));
    let schmal = Glaswand { raster: 0.1, ..Glaswand::default() };
    assert!(Auftrag::alles(1, &schmal).anwenden(&d, &Book::default()).unwrap_err().contains("Pfostenabstand"));
}

#[test]
fn zusatzriegel_teilt_die_felder() {
    let g = Glaswand { riegel: vec![1.], ..Glaswand::default() };
    let m = Raster::neu(&g, [0., 1.], 3., 0.08, &[]).mengen();
    // Ein Feld 0,90 m breit: 0,925 m unter und 1,925 m über dem Riegel.
    assert_eq!(m.felder, 2);
    near(m.glas, 0.9 * (0.925 + 1.925));
    near(m.riegel, 2.7);
}

#[test]
fn schnitt_mengen_und_ifc_zeigen_dieselbe_wand() {
    let (p, _) = buero_plan();
    // Schnittlinie quer durch ein Glasfeld rechts der Tür.
    let teile = ansicht::schnitt(&p.doc, &p.book, Pt::new(2.6, -1.), Pt::new(2.6, 4.));
    let glas: Vec<_> = teile.iter().filter(|t| t.1 == ansicht::GLAS).collect();
    assert_eq!((teile.len(), glas.len()), (3, 1));
    near(glas[0].0[2][1] - glas[0].0[0][1], 2.9);
    near(glas[0].0[1][0] - glas[0].0[0][0], 0.01);
    let t = ansicht::tabelle(&p.doc, &p.book, &Default::default()).unwrap();
    assert_eq!(t.rows.len(), 1);
    assert!(t.rows[0][2].starts_with("6,000"), "{:?}", t.rows[0]);
    assert!(t.rows[0][3].ends_with("14,285"), "{:?}", t.rows[0]);
}

#[test]
fn agent_und_hand_nutzen_dieselbe_operation() {
    let mut p = Plan::new(&eframe::egui::Context::default());
    p.load_project(buero(), Book::default(), "Büro");
    let text = r#"{"auftrag":"setzen","wand":1,"raster":1.0}"#;
    let v = (FACHAUFTRAG.vorschau)(&p, text).unwrap();
    assert_eq!(v.aenderungen.len(), 1);
    assert!(p.book.glaswaende.is_empty(), "Die Vorschau ändert nichts");
    (FACHAUFTRAG.ausfuehren)(&mut p, text).unwrap();
    assert_eq!(p.book.glaswaende.zu(1).unwrap(), &Glaswand { vorher: Some(0.08), ..Glaswand::default() });
    p.history(false);
    assert!(p.book.glaswaende.is_empty());
}
