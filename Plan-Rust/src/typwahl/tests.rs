//! UX-04 · Typ wählen, zeichnen, wechseln, zurücknehmen, speichern, öffnen.
use super::*;
use crate::{
    app::find,
    kern::{Doc, Item, Pt},
};
use eframe::egui::Context;

fn leer() -> (Plan, u32, u32) {
    let mut p = Plan::new(&Context::default());
    p.replace(Doc::default(), "Leer");
    p.book.types.sample_stack();
    let ziegel = p
        .book
        .types
        .eintraege(Kind::Wall)
        .iter()
        .find(|e| e.name.contains("Ziegel 25"))
        .unwrap()
        .id;
    let leicht = p.book.types.wandtyp_mit_aufbau("Leichtbau 30", 300.);
    (p, ziegel, leicht)
}
fn waende(p: &Plan) -> Vec<Item> {
    p.doc.items.iter().filter(|i| i.kind == Kind::Wall).cloned().collect()
}
fn nah(a: Pt, b: Pt) -> bool {
    a.dist(b) < 1e-6
}
fn wiedereroeffnen(p: &Plan) -> (Doc, crate::detail::Book) {
    let path = std::env::temp_dir().join(format!("{}.kplan", crate::ausgabe::uid()));
    crate::modellkern::save(&path, &p.doc, &p.book, None).unwrap();
    let geladen = crate::modellkern::load(&path);
    std::fs::remove_file(path).unwrap();
    let (doc, book, _) = geladen.unwrap();
    (doc, book)
}

#[test]
fn typliste_zeigt_schichten_dicke_und_sucht() {
    let (p, ziegel, leicht) = leer();
    let l = p.book.types.eintraege(Kind::Wall);
    assert_eq!(l.len(), 2);
    let z = l.iter().find(|e| e.id == ziegel).unwrap();
    assert!((z.gesamt() - 280.).abs() < 1e-6);
    assert!(z.schichten.len() >= 2);
    let summe: f64 = z.schichten.iter().map(|s| s.1).sum();
    assert!((summe - z.gesamt()).abs() < 0.5, "Schichten ergeben die Gesamtdicke");
    assert!(z.passt("ziegel 280"));
    assert!(!z.passt("beton"));
    let b = l.iter().find(|e| e.id == leicht).unwrap();
    assert!(b.passt("leicht") && b.passt(&format!("{}", b.gesamt().round())));
    assert!((b.gesamt() - 280.).abs() > 1., "zweiter Typ hat eine andere Dicke");
    assert!(p.book.types.eintraege(Kind::Door).is_empty());
}

#[test]
fn wand_mit_typ_zeichnen_wechseln_zuruecknehmen_speichern_oeffnen() {
    let (mut p, ziegel, leicht) = leer();
    p.tool(Tool::Draw(Kind::Wall));
    p.typ_waehlen(Kind::Wall, Some(ziegel));
    assert!((p.thick - 0.28).abs() < 1e-9, "Typdicke geht an das Werkzeug");
    p.place(Pt::new(0., 0.));
    p.place(Pt::new(5., 0.));
    let w = waende(&p).pop().unwrap();
    assert!((w.thick - 0.28).abs() < 1e-9);
    assert_eq!(p.book.types.quelle(w.id), Some(ziegel));
    assert!((p.book.walls[&w.id].total() - 280.).abs() < 1e-3, "Aufbau übernommen");
    // Geschosshöhe 3,0 m statt Typhöhe 2,8 m wird eine lokale Ausnahme.
    assert_eq!(p.book.types.label(w.id).unwrap(), "Ziegel 25 · lokal Höhe");
    p.book.types.validate(&p.doc, None).unwrap();
    // Der Typ bleibt je Werkzeug gespeichert.
    assert_eq!(p.book.types.vorgaben()[0].typ, Some(ziegel));

    let gezeichnet = (p.doc.clone(), p.book.clone());
    let schritte = p.back.len();
    p.typ_wechseln(w.id, Some(leicht)).unwrap();
    assert_eq!(p.back.len(), schritte + 1, "ein einzelner Schritt");
    let dicke = p.book.types.eintrag(leicht).unwrap().gesamt() / 1000.;
    let neu = find(&p.doc, w.id).unwrap();
    assert!((neu.thick - dicke).abs() < 1e-9);
    assert!((p.book.walls[&w.id].total() as f64 / 1000. - dicke).abs() < 1e-6);
    assert!(nah(neu.a, w.a) && nah(neu.b, w.b), "Achse bleibt fest");
    assert_eq!(p.book.types.quelle(w.id), Some(leicht));
    let gewechselt = (p.doc.clone(), p.book.clone());

    p.history(false);
    assert_eq!((p.doc.clone(), p.book.clone()), gezeichnet);
    p.history(true);
    assert_eq!((p.doc.clone(), p.book.clone()), gewechselt);

    // Typ lösen behält die Maße.
    p.typ_wechseln(w.id, None).unwrap();
    assert_eq!(p.book.types.quelle(w.id), None);
    assert!((find(&p.doc, w.id).unwrap().thick - dicke).abs() < 1e-9);
    p.history(false);

    let (doc, book) = wiedereroeffnen(&p);
    assert_eq!(doc, p.doc);
    assert_eq!(book, p.book);
    let mut q = Plan::new(&Context::default());
    q.load_project(doc, book, "Wieder geöffnet");
    assert_eq!(q.zeichenvorgabe(Kind::Wall).typ, Some(ziegel));
    q.tool(Tool::Draw(Kind::Wall));
    q.typmasse_uebernehmen(Kind::Wall);
    assert!((q.thick - 0.28).abs() < 1e-9);
}

#[test]
fn ohne_vorgabe_zeichnet_wie_bisher() {
    let mut p = Plan::new(&Context::default());
    p.replace(Doc::default(), "Leer");
    p.tool(Tool::Draw(Kind::Wall));
    p.place(Pt::new(0., 0.));
    p.place(Pt::new(4., 0.));
    let w = waende(&p).pop().unwrap();
    assert!(nah(w.a, Pt::new(0., 0.)) && nah(w.b, Pt::new(4., 0.)));
    assert!(p.book.types.is_empty());
}

#[test]
fn aussenkante_versetzt_den_zug_und_schliesst_die_ecke() {
    let (mut p, ziegel, _) = leer();
    p.tool(Tool::Draw(Kind::Wall));
    let mut v = p.zeichenvorgabe(Kind::Wall);
    v.typ = Some(ziegel);
    v.bezug = Bezug::Aussen;
    p.vorgabe_aendern(v);
    for (x, y) in [(0., 0.), (6., 0.), (6., 4.)] {
        p.place(Pt::new(x, y));
    }
    let w = waende(&p);
    assert_eq!(w.len(), 2);
    assert!(nah(w[0].a, Pt::new(0., 0.14)), "{:?}", w[0]);
    assert!(nah(w[0].b, Pt::new(5.86, 0.14)), "Ecke {:?}", w[0]);
    assert!(nah(w[1].a, Pt::new(5.86, 0.14)), "Ecke {:?}", w[1]);
    assert!(nah(w[1].b, Pt::new(5.86, 4.)));
    // Rücknahme stellt auch die angepasste erste Wand wieder her.
    p.history(false);
    let w = waende(&p);
    assert_eq!(w.len(), 1);
    assert!(nah(w[0].b, Pt::new(6., 0.14)));
}

#[test]
fn raum_mit_innenkante_in_beiden_ziehrichtungen() {
    for (a, b) in [((0., 0.), (6., 4.)), ((0., 4.), (6., 0.))] {
        let (mut p, ziegel, _) = leer();
        p.tool(Tool::Box);
        let mut v = p.zeichenvorgabe(Kind::Wall);
        v.typ = Some(ziegel);
        v.bezug = Bezug::Innen;
        p.vorgabe_aendern(v);
        p.place(Pt::new(a.0, a.1));
        p.place(Pt::new(b.0, b.1));
        let w = waende(&p);
        assert_eq!(w.len(), 4);
        for i in &w {
            for q in [i.a, i.b] {
                let x = (q.x + 0.14).abs() < 1e-6 || (q.x - 6.14).abs() < 1e-6;
                let y = (q.y + 0.14).abs() < 1e-6 || (q.y - 4.14).abs() < 1e-6;
                assert!(x && y, "Innenkante liegt auf dem Rechteck: {q:?}");
            }
        }
        p.book.types.validate(&p.doc, None).unwrap();
    }
}

#[test]
fn feste_hoehe_wird_lokale_ausnahme() {
    let (mut p, ziegel, _) = leer();
    p.tool(Tool::Draw(Kind::Wall));
    let mut v = p.zeichenvorgabe(Kind::Wall);
    v.typ = Some(ziegel);
    v.hoehe = Hoehe::Fest { mm: 2500. };
    p.vorgabe_aendern(v);
    p.place(Pt::new(0., 0.));
    p.place(Pt::new(3., 0.));
    let w = waende(&p).pop().unwrap();
    assert!((w.height - 2.5).abs() < 1e-9);
    assert_eq!(p.book.types.label(w.id).unwrap(), "Ziegel 25 · lokal Höhe");
    let mut v = p.zeichenvorgabe(Kind::Wall);
    v.hoehe = Hoehe::Typ;
    p.vorgabe_aendern(v);
    p.place(Pt::new(3., 3.));
    let w = waende(&p).pop().unwrap();
    assert!((w.height - 2.8).abs() < 1e-9);
    assert_eq!(p.book.types.label(w.id).unwrap(), "Typ · Ziegel 25");
    let mut v = p.zeichenvorgabe(Kind::Wall);
    v.hoehe = Hoehe::Fest { mm: 0. };
    assert!(v.pruefen().is_err());
}

#[test]
fn tuer_und_fenster_mit_typ() {
    let (mut p, _, _) = leer();
    let tuer = p.book.types.typ_anlegen(Kind::Door, "Innentür 90", [900., 2100., 0.]);
    let fenster = p
        .book
        .types
        .typ_anlegen(Kind::Window, "Fenster 120", [1200., 1400., 900.]);
    p.tool(Tool::Draw(Kind::Wall));
    p.place(Pt::new(0., 0.));
    p.place(Pt::new(8., 0.));
    p.tool(Tool::Draw(Kind::Door));
    p.typ_waehlen(Kind::Door, Some(tuer));
    assert!((p.door - 0.9).abs() < 1e-9);
    p.place(Pt::new(2., 0.));
    p.tool(Tool::Draw(Kind::Window));
    p.typ_waehlen(Kind::Window, Some(fenster));
    p.place(Pt::new(6., 0.));
    let t = p.doc.items.iter().find(|i| i.kind == Kind::Door).unwrap();
    assert!((t.a.dist(t.b) - 0.9).abs() < 1e-6 && (t.height - 2.1).abs() < 1e-9);
    assert_eq!(p.book.types.quelle(t.id), Some(tuer));
    let f = p.doc.items.iter().find(|i| i.kind == Kind::Window).unwrap();
    assert!((f.a.dist(f.b) - 1.2).abs() < 1e-6);
    assert!((f.height - 1.4).abs() < 1e-9 && (f.sill - 0.9).abs() < 1e-9);
    assert_eq!(p.book.types.quelle(f.id), Some(fenster));
    assert_eq!(p.book.types.vorgaben().len(), 2);
    p.book.types.validate(&p.doc, None).unwrap();
}
