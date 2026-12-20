//! Maßfelder am Zeiger, anklickbare Maßzahlen und Rechtsklickmenüs.
use super::*;
use crate::{
    kern::Item,
    kontext::Ziel,
    masszahl::{wert, Mass},
};
use eframe::egui::Id;

impl TestUi {
    fn tippen(&mut self, s: &str) {
        self.frame(vec![Event::Text(s.into())], Modifiers::NONE);
    }
    fn maus(&mut self, pos: Pos2, button: PointerButton) {
        self.frame(vec![Event::PointerMoved(pos)], Modifiers::NONE);
        for pressed in [true, false] {
            let e = Event::PointerButton {
                pos,
                button,
                pressed,
                modifiers: Modifiers::NONE,
            };
            self.frame(vec![e], Modifiers::NONE);
        }
    }
    fn rechts(&mut self, x: f64, y: f64) {
        let pos = self.hover(x, y);
        self.maus(pos, PointerButton::Secondary);
        self.frame(vec![], Modifiers::NONE);
    }
    fn eintrag(&mut self, label: &str) {
        let r: Rect = self
            .ctx
            .data(|d| d.get_temp(Id::new(("Kontext", label))))
            .unwrap_or_else(|| panic!("Menüpunkt fehlt: {label}"));
        self.maus(r.center(), PointerButton::Primary);
        self.frame(vec![], Modifiers::NONE);
    }
    fn raum() -> Self {
        let mut ui = Self::blank();
        ui.key(Key::R, false);
        ui.click(2., 2.);
        ui.hover(5., 4.);
        ui.tippen("6");
        ui.key(Key::Tab, false);
        ui.tippen("4");
        ui.key(Key::Enter, false);
        ui.key(Key::V, false);
        ui
    }
}

fn pruefe_wiedereroeffnen(ui: &TestUi) {
    let path = std::env::temp_dir().join(format!("{}.kplan", crate::ausgabe::uid()));
    crate::modellkern::save(&path, &ui.plan.doc, &ui.plan.book, None).unwrap();
    let geladen = crate::modellkern::load(&path);
    std::fs::remove_file(path).unwrap();
    let (doc, book, _) = geladen.unwrap();
    assert_eq!(doc, ui.plan.doc);
    assert_eq!(book, ui.plan.book);
}

#[test]
fn zug_im_inspektor_schliessen_und_letzte_wand_zuruecknehmen() {
    let mut ui = TestUi::blank();
    ui.plan.workspace.inspector = Some(true);
    ui.key(Key::W, false);
    ui.click(2., 2.);
    ui.click(6., 2.);
    let schliessen = |ui: &mut TestUi| {
        ui.frame(vec![], Modifiers::NONE);
        let r: Rect = ui
            .ctx
            .data(|d| d.get_temp(Id::new("Zug schließen")))
            .unwrap();
        ui.maus(r.center(), PointerButton::Primary);
    };
    schliessen(&mut ui);
    assert_eq!(ui.plan.doc.items.len(), 1);
    ui.click(8., 2.);
    schliessen(&mut ui);
    assert_eq!(ui.plan.doc.items.len(), 2, "keine doppelte Kante");
    assert!(ui.plan.anchor.is_some());
    ui.click(8., 5.);
    let offen = ui.plan.doc.clone();
    schliessen(&mut ui);
    assert_eq!(ui.plan.doc.items.len(), 4);
    assert_eq!(ui.plan.doc.items[3].b, ui.plan.doc.items[0].a);
    assert!(ui.plan.anchor.is_none());
    validate(&ui.plan.doc).unwrap();
    ui.key(Key::Z, true);
    assert_eq!(ui.plan.doc, offen);
}

#[test]
fn mittig_einsetzen_prueft_belegte_wandmitte_und_undo() {
    let mut ui = TestUi::raum();
    let vorher = ui.plan.doc.clone();
    ui.rechts(3., 2.);
    let id = ui.plan.sel.unwrap();
    ui.plan.door = 0.90;
    ui.eintrag("Tür mittig");
    let t = find(&ui.plan.doc, ui.plan.sel.unwrap()).unwrap();
    assert_eq!(t.host, id);
    assert!((t.a.dist(t.b) - 0.90).abs() < 1e-6);
    assert!((t.opening_center(find(&ui.plan.doc, id).unwrap()) - 3.).abs() < 1e-6);
    let mit_tuer = ui.plan.doc.clone();
    pruefe_wiedereroeffnen(&ui);
    ui.rechts(3., 2.);
    ui.eintrag("Fenster mittig");
    assert_eq!(ui.plan.doc, mit_tuer);
    ui.key(Key::Z, true);
    assert_eq!(ui.plan.doc, vorher);
    ui.rechts(8., 3.);
    ui.eintrag("Fenster mittig");
    let f = find(&ui.plan.doc, ui.plan.sel.unwrap()).unwrap();
    assert_eq!(f.kind, Kind::Window);
    assert!(((f.a + f.b) * 0.5).dist(Pt::new(8., 4.)) < 1e-6);
}

#[test]
fn hanghaus_mittige_tuer_bleibt_nach_geschosswechsel() {
    let mut ui = TestUi::blank();
    let (doc, book) = crate::gelaende::erdarbeit::hanghaus::project().unwrap();
    ui.plan.load_project(doc, book, "Wohnhaus am Hang");
    assert!(ui.plan.switch_floor(1));
    ui.plan.tool(Tool::Draw(Kind::Wall));
    ui.plan.place(Pt::new(1., 1.5));
    ui.plan.place(Pt::new(5., 1.5));
    let wand = ui.plan.doc.items.last().unwrap().id;
    ui.plan.tool(Tool::Select);
    ui.plan.door = 0.90;
    ui.frame(vec![], Modifiers::NONE);
    ui.frame(vec![], Modifiers::NONE);
    ui.rechts(2., 1.5);
    assert_eq!(ui.plan.sel, Some(wand));
    ui.eintrag("Tür mittig");
    let id = ui.plan.sel.unwrap();
    assert!(ui.plan.switch_floor(2));
    assert!(find(&ui.plan.doc, id).is_none());
    assert!(ui.plan.switch_floor(1));
    let tuer = find(&ui.plan.doc, id).unwrap();
    assert_eq!(tuer.host, wand);
    assert!(((tuer.a + tuer.b) * 0.5).dist(Pt::new(3., 1.5)) < 1e-6);
    pruefe_wiedereroeffnen(&ui);
}

#[test]
fn tuer_ausrichten_behaelt_band_und_oeffnungsseite() {
    let mut ui = TestUi::raum();
    ui.rechts(4., 2.);
    ui.eintrag("Tür hier einsetzen");
    let id = ui.plan.sel.unwrap();
    ui.rechts(4., 2.);
    ui.eintrag("Band wechseln");
    ui.rechts(4., 2.);
    ui.eintrag("Öffnungsseite wechseln");
    let vorher = ui.plan.doc.clone();
    let alt = find(&vorher, id).unwrap();
    ui.rechts(4., 2.);
    ui.eintrag("Mittig ausrichten");
    let neu = find(&ui.plan.doc, id).unwrap();
    assert_eq!(neu.host, alt.host);
    assert_eq!(neu.back_swing, alt.back_swing);
    assert!((neu.a - neu.b).dist(alt.a - alt.b) < 1e-6);
    assert!(((neu.a + neu.b) * 0.5).dist(Pt::new(5., 2.)) < 1e-6);
    ui.key(Key::Z, true);
    assert_eq!(ui.plan.doc, vorher);
}

#[test]
fn laenge_und_winkel_getrennt_eingeben() {
    let mut ui = TestUi::blank();
    ui.key(Key::W, false);
    ui.click(2., 2.);
    ui.hover(4., 2.5);
    ui.tippen("3,25");
    ui.key(Key::Tab, false);
    assert!(ui.plan.masse.feld && ui.ctx.memory(|m| m.focused()).is_none());
    ui.tippen("90");
    ui.key(Key::Enter, false);
    let w = &ui.plan.doc.items[0];
    assert!(w.a.dist(Pt::new(2., 2.)) < 1e-6 && w.b.dist(Pt::new(2., 5.25)) < 1e-6);
    assert!(!ui.plan.eingabe_aktiv() && !ui.plan.masse.feld);
    // Nur der Winkel ist fest. Die Länge folgt der Maus.
    ui.hover(5., 5.3);
    ui.key(Key::Tab, false);
    ui.tippen("0");
    let pos = ui.hover(5., 5.6);
    ui.button(pos, true);
    ui.button(pos, false);
    let w = &ui.plan.doc.items[1];
    assert!((w.b.y - 5.25).abs() < 1e-6 && (w.b.x - 5.).abs() < 0.06);
}

#[test]
fn raum_mit_breite_und_tiefe() {
    let ui = TestUi::raum();
    assert_eq!(ui.plan.doc.items.len(), 4);
    let (lo, hi) =
        ui.plan
            .doc
            .items
            .iter()
            .fold((Pt::new(99., 99.), Pt::new(-99., -99.)), |(a, b), i| {
                (
                    Pt::new(a.x.min(i.a.x), a.y.min(i.a.y)),
                    Pt::new(b.x.max(i.a.x), b.y.max(i.a.y)),
                )
            });
    assert!((hi.x - lo.x - 6.).abs() < 1e-6 && (hi.y - lo.y - 4.).abs() < 1e-6);
}

#[test]
fn tuer_mit_breite_und_abstand_setzen() {
    let mut ui = TestUi::raum();
    ui.key(Key::T, false);
    ui.hover(4., 2.);
    ui.tippen("0,9");
    ui.key(Key::Tab, false);
    ui.tippen("1,5");
    ui.key(Key::Enter, false);
    let d = &ui.plan.doc;
    let t = d.items.iter().find(|i| i.kind == Kind::Door).unwrap();
    let w = find(d, t.host).unwrap();
    assert!((t.a.dist(t.b) - 0.9).abs() < 1e-6 && (t.opening_center(w) - 1.5).abs() < 1e-6);
    let n = d.items.len();
    ui.hover(4., 2.);
    ui.key(Key::Tab, false);
    ui.tippen("9");
    ui.key(Key::Enter, false);
    assert_eq!(ui.plan.doc.items.len(), n, "außerhalb der Wand");
}

#[test]
fn masszahl_anklicken_aendert_den_raum_und_bleibt_umkehrbar() {
    let mut ui = TestUi::raum();
    ui.click(4., 2.);
    let id = ui.plan.sel.unwrap();
    ui.frame(vec![], Modifiers::NONE);
    let (r, m) = ui.plan.masse.ziele[0];
    assert_eq!(m, Mass::Laenge(id));
    let vorher = ui.plan.doc.clone();
    ui.maus(r.center(), PointerButton::Primary);
    ui.frame(vec![], Modifiers::NONE);
    assert!(ui.plan.masse.offen.is_some());
    ui.tippen("7,5");
    assert_eq!(ui.plan.masse.offen.as_ref().unwrap().text, "7,5");
    ui.key(Key::Enter, false);
    assert!(ui.plan.masse.offen.is_none());
    validate(&ui.plan.doc).unwrap();
    assert!((wert(&ui.plan.doc, m).unwrap() - 7.5).abs() < 1e-6);
    pruefe_wiedereroeffnen(&ui);
    assert!(ui.plan.doc.items.iter().all(|i| {
        let d = i.b - i.a;
        d.x.abs().min(d.y.abs()) < 1e-6
    }));
    ui.key(Key::Z, true);
    assert_eq!(ui.plan.doc, vorher);
    // Esc verwirft nur die Eingabe. Die Auswahl bleibt.
    ui.click(4., 2.);
    ui.frame(vec![], Modifiers::NONE);
    let (r, _) = ui.plan.masse.ziele[0];
    ui.maus(r.center(), PointerButton::Primary);
    ui.tippen("3");
    ui.key(Key::Escape, false);
    assert!(ui.plan.masse.offen.is_none() && ui.plan.sel.is_some());
    assert_eq!(ui.plan.doc, vorher);
}

#[test]
fn rechtsklick_auf_wand_tuer_und_leere_flaeche() {
    let mut ui = TestUi::raum();
    ui.rechts(4., 2.);
    let wand = ui.plan.sel.unwrap();
    assert_eq!(ui.plan.masse.menue.unwrap().ziel, Ziel::Bauteil(wand));
    ui.eintrag("Tür hier einsetzen");
    let tuer = ui.plan.sel.unwrap();
    assert_eq!(find(&ui.plan.doc, tuer).unwrap().host, wand);
    assert!(ui.plan.masse.menue.is_none());
    let vorher = find(&ui.plan.doc, tuer).unwrap().back_swing;
    ui.rechts(4., 2.);
    ui.eintrag("Öffnungsseite wechseln");
    assert_ne!(find(&ui.plan.doc, tuer).unwrap().back_swing, vorher);
    ui.rechts(4., 2.);
    ui.key(Key::Escape, false);
    assert!(ui.plan.masse.menue.is_none());
    assert_eq!(ui.plan.sel, Some(tuer), "Esc schließt nur das Menü");
    ui.rechts(4., 2.);
    ui.eintrag("Löschen");
    assert!(find(&ui.plan.doc, tuer).is_none());
    ui.rechts(5., 4.);
    assert_eq!(ui.plan.masse.menue.unwrap().ziel, Ziel::Leer);
    ui.eintrag("Wand hier beginnen");
    assert!(ui.plan.tool == Tool::Draw(Kind::Wall));
    assert!(ui.plan.anchor.unwrap().dist(Pt::new(5., 4.)) < 0.1);
    // Beim Zeichnen beendet der Rechtsklick wie bisher den Zug.
    ui.rechts(6., 4.);
    assert!(ui.plan.anchor.is_none() && ui.plan.masse.menue.is_none());
}

#[test]
fn rechtsklick_auf_die_mehrfachauswahl() {
    let mut ui = TestUi::raum();
    let n = ui.plan.doc.items.len();
    ui.key(Key::A, true);
    ui.rechts(4., 2.);
    assert_eq!(ui.plan.masse.menue.unwrap().ziel, Ziel::Auswahl);
    ui.eintrag("Löschen");
    assert!(ui.plan.doc.items.is_empty());
    ui.key(Key::Z, true);
    assert_eq!(ui.plan.doc.items.len(), n);
}

#[test]
fn eingetragenes_mass_ist_direkt_aenderbar() {
    let mut ui = TestUi::raum();
    let (a, b) = {
        let w = find(&ui.plan.doc, 1).unwrap();
        (w.a, w.b)
    };
    let o = Pt::new(0., 1.5);
    let item = Item {
        kind: Kind::Dim,
        a: a + o,
        b: b + o,
        ..Item::default()
    };
    assert!(ui.plan.execute(&[crate::kern::Op::Add { item }]));
    ui.plan.select(None);
    ui.frame(vec![], Modifiers::NONE);
    let (r, m) = ui.plan.masse.ziele[0];
    assert!(matches!(m, Mass::Kette(_)));
    ui.maus(r.center(), PointerButton::Primary);
    ui.frame(vec![], Modifiers::NONE);
    ui.tippen("5");
    ui.key(Key::Enter, false);
    let w = find(&ui.plan.doc, 1).unwrap();
    assert!((w.a.dist(w.b) - 5.).abs() < 1e-6);
    assert!((wert(&ui.plan.doc, m).unwrap() - 5.).abs() < 1e-6);
}
