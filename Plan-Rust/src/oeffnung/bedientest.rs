//! BIM-14 · Bedientest mit echten Zeiger- und Tastatureingaben über
//! `Plan::ui`: Fenster mit getippter Breite und Höhe setzen, Bauart,
//! Anschlag und Verschattung über das Rechtsklickmenü, Leertaste am
//! Türwerkzeug, Strg+Z und Strg+Y.
use super::{Fluegelart, Seite, Verschattungsart};
use crate::{
    app::{Plan, Tool},
    kern::{Item, Kind},
};
use eframe::egui::{pos2, vec2, Context, Event, Id, Key, Modifiers, MouseWheelUnit, PointerButton, Pos2, RawInput, Rect};

struct Ui {
    ctx: Context,
    plan: Plan,
    time: f64,
}
impl Ui {
    fn raum() -> Self {
        let ctx = Context::default();
        let mut plan = Plan::new(&ctx);
        plan.replace(super::tests::raum(), "Raum");
        plan.fit = true;
        let mut ui = Self { ctx, plan, time: 0. };
        for _ in 0..3 {
            ui.frame(vec![], Modifiers::NONE);
        }
        assert!(ui.plan.area.is_positive() && ui.plan.scale > 0.);
        ui.hover(3., 2.);
        ui
    }
    fn frame(&mut self, events: Vec<Event>, modifiers: Modifiers) {
        self.time += 1. / 30.;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1440., 900.))),
            time: Some(self.time),
            focused: true,
            modifiers,
            events,
            ..Default::default()
        };
        let _ = self.ctx.run(input, |c| self.plan.ui(c));
    }
    fn hover(&mut self, x: f64, y: f64) -> Pos2 {
        let p = &self.plan;
        let pos = p.area.center() + vec2((x - p.center.x) as f32, (y - p.center.y) as f32) * p.scale;
        assert!(p.area.contains(pos), "Außerhalb der Zeichenfläche: {x}, {y}");
        self.frame(vec![Event::PointerMoved(pos)], Modifiers::NONE);
        pos
    }
    fn maus(&mut self, pos: Pos2, button: PointerButton) {
        self.frame(vec![Event::PointerMoved(pos)], Modifiers::NONE);
        for pressed in [true, false] {
            let e = Event::PointerButton { pos, button, pressed, modifiers: Modifiers::NONE };
            self.frame(vec![e], Modifiers::NONE);
        }
        self.frame(vec![], Modifiers::NONE);
    }
    fn klick(&mut self, x: f64, y: f64) {
        let pos = self.hover(x, y);
        self.maus(pos, PointerButton::Primary);
    }
    fn rechts(&mut self, x: f64, y: f64) {
        let pos = self.hover(x, y);
        self.maus(pos, PointerButton::Secondary);
    }
    fn eintrag(&mut self, label: &str) {
        let r: Rect = self
            .ctx
            .data(|d| d.get_temp(Id::new(("Kontext", label))))
            .unwrap_or_else(|| panic!("Menüpunkt fehlt: {label}"));
        self.maus(r.center(), PointerButton::Primary);
    }
    fn lage(&self, name: &str) -> Rect {
        self.ctx
            .data(|d| d.get_temp(Id::new(("Öffnung", name.to_owned()))))
            .unwrap_or_else(|| panic!("Bedienelement fehlt: {name}"))
    }
    /// Klickt ein Bedienelement aus Infoleiste oder Eigenschaften. Liegt es
    /// unter den Leisten am unteren Rand (LIVE-01, LIVE-04), blättert das
    /// Mausrad die Eigenschaften vorher weiter.
    fn element(&mut self, name: &str) {
        self.frame(vec![], Modifiers::NONE);
        let mut r = self.lage(name);
        // Die Zeichenfläche endet auf derselben Höhe wie die Eigenschaften.
        let unten = self.plan.area.bottom() - 16.;
        if r.bottom() > unten {
            let pos = pos2(r.center().x, self.plan.area.center().y);
            let delta = vec2(0., unten - r.bottom() - 40.);
            let rad = Event::MouseWheel { unit: MouseWheelUnit::Point, delta, modifiers: Modifiers::NONE };
            self.frame(vec![Event::PointerMoved(pos), rad], Modifiers::NONE);
            for _ in 0..30 {
                self.frame(vec![], Modifiers::NONE);
            }
            r = self.lage(name);
        }
        assert!(self.ctx.screen_rect().contains(r.center()), "{name} liegt außerhalb des Fensters: {r:?}");
        assert!(r.bottom() <= unten, "{name} bleibt nach dem Blättern verdeckt: {r:?}, sichtbar bis {unten}");
        self.maus(r.center(), PointerButton::Primary);
    }
    fn taste(&mut self, key: Key, modifiers: Modifiers) {
        for pressed in [true, false] {
            let e = Event::Key { key, physical_key: Some(key), pressed, repeat: false, modifiers };
            self.frame(vec![e], modifiers);
        }
    }
    fn tippen(&mut self, s: &str) {
        self.frame(vec![Event::Text(s.into())], Modifiers::NONE);
    }
    fn letzte(&self, kind: Kind) -> Item {
        self.plan.doc.items.iter().rev().find(|i| i.kind == kind).cloned().expect("Öffnung fehlt")
    }
}

const STRG: Modifiers = Modifiers { alt: false, ctrl: true, shift: false, mac_cmd: false, command: true };

#[test]
fn fenster_tippen_setzen_und_ueber_das_rechtsklickmenue_ausstatten() {
    let mut ui = Ui::raum();
    ui.taste(Key::F, Modifiers::NONE);
    assert_eq!(ui.plan.tool, Tool::Draw(Kind::Window));
    ui.hover(3., 0.);
    // Breite und Höhe in einem Zug am Zeiger: 1,2 × 1,4 m.
    ui.tippen("1,2");
    ui.tippen("x");
    ui.tippen("1,4");
    // Enter übernimmt Breite und Höhe, der Klick setzt die Mitte.
    ui.taste(Key::Enter, Modifiers::NONE);
    assert!((ui.plan.window - 1.2).abs() < 1e-9 && ui.plan.oeffnung.hoehe(Kind::Window) == Some(1.4));
    ui.klick(3., 0.);
    let f = ui.letzte(Kind::Window);
    assert!((f.a.dist(f.b) - 1.2).abs() < 1e-6, "Breite {}", f.a.dist(f.b));
    assert!((f.height - 1.4).abs() < 1e-9, "Höhe {}", f.height);
    assert_eq!(f.host, 1);
    // Ohne gewählte Bauart bleibt die Öffnung einfach wie bisher.
    assert!(ui.plan.book.oeffnungen.is_empty());

    // Rechtsklick auf das Fenster: Bauart wählen.
    ui.taste(Key::Escape, Modifiers::NONE);
    ui.taste(Key::V, Modifiers::NONE);
    let mitte = (f.a + f.b) * 0.5;
    ui.rechts(mitte.x, mitte.y);
    ui.eintrag("Bauart");
    ui.eintrag("Fenster zweiflügelig");
    let a = ui.plan.book.oeffnungen.zu(f.id).cloned().expect("Bauart nicht übernommen");
    assert_eq!(a.vorlage, "fenster_2");
    assert_eq!(a.fluegel[0].art, Fluegelart::Dreh);
    assert_eq!(ui.letzte(Kind::Window), f, "Die Bauart ändert die Rohbauöffnung nicht");

    // Anschlag drehen spiegelt die Teilung.
    ui.rechts(mitte.x, mitte.y);
    ui.eintrag("Anschlag drehen");
    let a = ui.plan.book.oeffnungen.zu(f.id).cloned().unwrap();
    assert_eq!(a.fluegel[0].art, Fluegelart::DrehKipp);
    assert_eq!(a.fluegel[0].band, Seite::Links);

    // Verschattung: Rollladen mit Aufsatzkasten.
    ui.rechts(mitte.x, mitte.y);
    ui.eintrag("Verschattung");
    ui.eintrag("Rollladen");
    let v = ui.plan.book.oeffnungen.zu(f.id).unwrap().verschattung.expect("Rollladen fehlt");
    assert_eq!(v.art, Verschattungsart::Rollladen);
    let zeile = &super::ansicht::zeilen(&ui.plan.doc, &ui.plan.book)[0];
    assert!((zeile.masse.kasten.unwrap()[0] - 1.17).abs() < 1e-9);

    // Strg+Z nimmt Schritt für Schritt zurück, Strg+Y stellt wieder her.
    ui.taste(Key::Z, STRG);
    assert!(ui.plan.book.oeffnungen.zu(f.id).unwrap().verschattung.is_none());
    ui.taste(Key::Z, STRG);
    assert_eq!(ui.plan.book.oeffnungen.zu(f.id).unwrap().fluegel[0].art, Fluegelart::Dreh);
    ui.taste(Key::Z, STRG);
    assert!(ui.plan.book.oeffnungen.is_empty());
    assert_eq!(ui.letzte(Kind::Window), f);
    for _ in 0..3 {
        ui.taste(Key::Y, STRG);
    }
    assert_eq!(ui.plan.book.oeffnungen.zu(f.id).unwrap().verschattung, Some(v));
}

fn tuer(leertaste: bool) -> (Item, bool) {
    let mut ui = Ui::raum();
    ui.taste(Key::T, Modifiers::NONE);
    assert_eq!(ui.plan.tool, Tool::Draw(Kind::Door));
    ui.hover(3., 4.);
    if leertaste {
        ui.taste(Key::Space, Modifiers::NONE);
        assert!(ui.plan.oeffnung.gespiegelt, "Leertaste spiegelt den Anschlag");
        assert!(!ui.plan.types.wahl.offen(), "Die Typliste bleibt zu");
    }
    ui.klick(3., 4.);
    (ui.letzte(Kind::Door), ui.plan.book.oeffnungen.is_empty())
}

#[test]
fn leertaste_spiegelt_den_anschlag_der_tuer_vor_dem_setzen() {
    let (normal, einfach) = tuer(false);
    let (gespiegelt, _) = tuer(true);
    assert!(einfach);
    assert!(normal.a.dist(gespiegelt.b) < 1e-6 && normal.b.dist(gespiegelt.a) < 1e-6, "Band am anderen Ende");
    assert!(normal.a.dist(gespiegelt.a) > 0.5);
}

#[test]
fn gewaehlte_bauart_stattet_das_gesetzte_fenster_aus() {
    let mut ui = Ui::raum();
    ui.taste(Key::F, Modifiers::NONE);
    // Die Bauart kommt aus der Auswahl in der Infoleiste.
    ui.plan.bauart_waehlen(Kind::Window, "fenster_dk");
    ui.plan.oeffnung.verschattung = Some(Verschattungsart::Raffstore);
    ui.hover(3., 0.);
    ui.taste(Key::Space, Modifiers::NONE);
    ui.klick(3., 0.);
    let f = ui.letzte(Kind::Window);
    assert!((f.a.dist(f.b) - 1.01).abs() < 1e-6 && (f.height - 1.385).abs() < 1e-9 && (f.sill - 0.9).abs() < 1e-9);
    let a = ui.plan.book.oeffnungen.zu(f.id).cloned().expect("Ausstattung fehlt");
    assert_eq!(a.vorlage, "fenster_dk");
    assert_eq!(a.fluegel[0].band, Seite::Rechts, "Leertaste spiegelt die Bandseite");
    assert_eq!(a.verschattung.unwrap().art, Verschattungsart::Raffstore);
    // Ein Schritt im Verlauf: Strg+Z entfernt Fenster und Ausstattung zusammen.
    ui.taste(Key::Z, STRG);
    assert!(ui.plan.doc.items.iter().all(|i| i.kind == Kind::Wall));
    assert!(ui.plan.book.oeffnungen.is_empty());
}

#[test]
fn bauart_in_der_infoleiste_und_felder_in_den_eigenschaften() {
    let mut ui = Ui::raum();
    ui.plan.workspace.inspector = Some(true);
    ui.taste(Key::F, Modifiers::NONE);
    // Infoleiste: Liste „Bauart“ öffnen und die zweiflügelige Bauart wählen.
    ui.element("Bauart wählen");
    ui.element("Fenster zweiflügelig");
    assert_eq!(ui.plan.oeffnung.bauart(Kind::Window), "fenster_2");
    assert!((ui.plan.window - 1.51).abs() < 1e-9, "Die Bauart bringt ihre Breite mit");
    ui.klick(3., 0.);
    let f = ui.letzte(Kind::Window);
    let a = ui.plan.book.oeffnungen.zu(f.id).cloned().expect("Ausstattung fehlt");
    assert_eq!(a.vorlage, "fenster_2");
    assert!((f.a.dist(f.b) - 1.51).abs() < 1e-6);

    // Fenster wählen: Der Abschnitt „Öffnung und Verschattung“ liegt rechts.
    ui.taste(Key::Escape, Modifiers::NONE);
    ui.taste(Key::V, Modifiers::NONE);
    ui.klick(3., 0.);
    assert_eq!(ui.plan.sel, Some(f.id));
    for _ in 0..3 {
        ui.frame(vec![], Modifiers::NONE);
    }
    // Anschlag: Der Gehflügel (Dreh-Kipp) schlägt rechts an. „Band links“
    // spiegelt die Teilung.
    assert_eq!(super::anschlag(&f, &ui.plan.doc.items[0], &a).0, Seite::Rechts);
    ui.element("Band links");
    let a = ui.plan.book.oeffnungen.zu(f.id).cloned().unwrap();
    assert_eq!((a.fluegel[0].art, a.fluegel[0].band), (Fluegelart::DrehKipp, Seite::Links));
    assert_eq!(super::anschlag(&f, &ui.plan.doc.items[0], &a).0, Seite::Links);
    // Breite als Stockmaß tippen: Die Rohbauöffnung folgt.
    ui.element("Stock");
    ui.element("Breite");
    ui.taste(Key::A, STRG);
    ui.tippen("1800");
    ui.taste(Key::Enter, Modifiers::NONE);
    for _ in 0..3 {
        ui.frame(vec![], Modifiers::NONE);
    }
    let g = ui.letzte(Kind::Window);
    assert!((g.a.dist(g.b) - 1.83).abs() < 1e-6, "Rohbau {} nach Stock 1800", g.a.dist(g.b));
    let zeile = &super::ansicht::zeilen(&ui.plan.doc, &ui.plan.book)[0];
    assert!((zeile.masse.stock[0] - 1.8).abs() < 1e-9);
    // Ein Schritt im Verlauf.
    ui.taste(Key::Escape, Modifiers::NONE);
    ui.hover(3., 2.);
    ui.taste(Key::Z, STRG);
    let g = ui.letzte(Kind::Window);
    assert!((g.a.dist(g.b) - 1.51).abs() < 1e-6, "Strg+Z nimmt die Breite zurück");
}

#[test]
fn tuer_im_wandmenue_beachtet_leertaste_und_bauart() {
    let setze = |leertaste: bool| {
        let mut ui = Ui::raum();
        ui.taste(Key::T, Modifiers::NONE);
        ui.plan.bauart_waehlen(Kind::Door, "tuer_haus");
        ui.hover(3., 2.);
        if leertaste {
            ui.taste(Key::Space, Modifiers::NONE);
        }
        ui.taste(Key::Escape, Modifiers::NONE);
        ui.taste(Key::V, Modifiers::NONE);
        ui.rechts(3., 4.);
        ui.eintrag("Tür mittig");
        let t = ui.letzte(Kind::Door);
        (t.clone(), ui.plan.book.oeffnungen.zu(t.id).map(|a| a.vorlage.clone()))
    };
    let (normal, bauart) = setze(false);
    let (gespiegelt, _) = setze(true);
    assert_eq!(bauart.as_deref(), Some("tuer_haus"), "Die Bauart des Werkzeugs gilt auch im Wandmenü");
    assert!(normal.height > 2., "Höhe {}", normal.height);
    assert!(normal.a.dist(gespiegelt.b) < 1e-6 && normal.b.dist(gespiegelt.a) < 1e-6, "Band am anderen Ende");
}

#[test]
fn gruppenkopie_mit_strg_d_uebernimmt_die_ausstattung() {
    let mut ui = Ui::raum();
    ui.taste(Key::F, Modifiers::NONE);
    ui.plan.bauart_waehlen(Kind::Window, "fenster_dk");
    ui.plan.oeffnung.verschattung = Some(Verschattungsart::Rollladen);
    ui.klick(3., 0.);
    let f = ui.letzte(Kind::Window);
    let a = ui.plan.book.oeffnungen.zu(f.id).cloned().expect("Ausstattung fehlt");
    let schritte = ui.plan.back.len();

    // Wand wählen, Strg+D, Basispunkt und Ziel klicken, Enter.
    ui.taste(Key::Escape, Modifiers::NONE);
    ui.taste(Key::V, Modifiers::NONE);
    ui.klick(1., 0.);
    assert_eq!(ui.plan.sel, Some(1), "Wand nicht gewählt");
    ui.taste(Key::D, STRG);
    ui.klick(1., 0.);
    ui.klick(1., 2.);
    ui.taste(Key::Enter, Modifiers::NONE);

    let fenster: Vec<Item> = ui.plan.doc.items.iter().filter(|i| i.kind == Kind::Window).cloned().collect();
    assert_eq!(fenster.len(), 2, "Die Fenster der Wand werden mitkopiert");
    let kopie = fenster.iter().find(|i| i.id != f.id).unwrap();
    assert!((kopie.a.y - f.a.y - 2.).abs() < 1e-6, "Versatz {}", kopie.a.y - f.a.y);
    assert_eq!(ui.plan.book.oeffnungen.zu(kopie.id), Some(&a), "Die Kopie trägt dieselbe Ausstattung");
    assert_eq!(super::ansicht::zeilen(&ui.plan.doc, &ui.plan.book).len(), 2, "Zwei Zeilen in der Bestellliste");
    assert_eq!(ui.plan.back.len(), schritte + 1, "Kopie in einem Schritt");

    // Strg+Z nimmt Kopie und Ausstattung zusammen zurück.
    ui.taste(Key::Z, STRG);
    assert_eq!(ui.plan.doc.items.iter().filter(|i| i.kind == Kind::Window).count(), 1);
    assert!(ui.plan.book.oeffnungen.zu(kopie.id).is_none());
    assert_eq!(ui.plan.book.oeffnungen.zu(f.id), Some(&a));
}

/// BIM-27: Reihe aus den Eigenschaften, ein Schritt für alle Öffnungen.
#[test]
fn reihe_aus_den_eigenschaften_ist_ein_schritt() {
    let mut ui = Ui::raum();
    let a = super::Auftrag::Setzen {
        wand: 1,
        mitte: 1.,
        bauart: "fenster_dk".into(),
        breite: Some(0.8),
        hoehe: None,
        bruestung: None,
        band: None,
        richtung: None,
        verschattung: None,
    };
    assert!(ui.plan.oeffnung_auftrag(a));
    ui.taste(Key::V, Modifiers::NONE);
    ui.klick(1., 0.);
    let schritte = ui.plan.back.len();
    // Vorschlag: doppelte Breite als Achsabstand, 1,60 m, zwei passen noch.
    ui.element("Reihe …");
    ui.element("Zum Wandende");
    let fenster = |p: &Plan| p.doc.items.iter().filter(|i| i.kind == Kind::Window).count();
    assert_eq!(fenster(&ui.plan), 3);
    assert_eq!(ui.plan.back.len(), schritte + 1);
    assert!((ui.letzte(Kind::Window).a.x.min(ui.letzte(Kind::Window).b.x) - 3.8).abs() < 1e-6);
    ui.taste(Key::Z, STRG);
    assert_eq!(fenster(&ui.plan), 1);
}
