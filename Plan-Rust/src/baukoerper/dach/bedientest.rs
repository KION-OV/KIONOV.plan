//! Bedientest des Dachwerkzeugs mit echten Zeiger- und Tastaturereignissen
//! durch das komplette egui-Bild.
use super::*;
use crate::app::{Plan, Tool};
use crate::kontext::Ziel;
use super::werkzeug::Feld;
use eframe::egui::{vec2, Context, Event, Id, Key, Modifiers, PointerButton, Pos2, RawInput, Rect};

pub(super) struct TestUi {
    pub ctx: Context,
    pub plan: Plan,
    time: f64,
}
impl TestUi {
    pub fn haus() -> Self {
        let ctx = Context::default();
        let mut plan = Plan::new(&ctx);
        plan.replace(crate::beispiel::haus(), "Haus");
        let mut ui = Self { ctx, plan, time: 0. };
        ui.plan.fit = true;
        for _ in 0..3 {
            ui.frame(vec![], Modifiers::NONE);
        }
        assert!(ui.plan.area.is_positive() && ui.plan.scale > 0.);
        ui
    }
    pub fn frame(&mut self, events: Vec<Event>, modifiers: Modifiers) {
        self.time += 1. / 30.;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1440., 900.))),
            time: Some(self.time),
            focused: true,
            modifiers,
            events,
            ..Default::default()
        };
        let _ = self.ctx.run(input, |ctx| self.plan.ui(ctx));
    }
    pub fn hover(&mut self, x: f64, y: f64) -> Pos2 {
        let p = &self.plan;
        let pos = p.area.center() + vec2((x - p.center.x) as f32, (y - p.center.y) as f32) * p.scale;
        assert!(p.area.contains(pos), "außerhalb der Zeichenfläche bei {x}, {y}");
        self.frame(vec![Event::PointerMoved(pos)], Modifiers::NONE);
        pos
    }
    pub fn maus(&mut self, pos: Pos2, button: PointerButton) {
        for pressed in [true, false] {
            let e = Event::PointerButton { pos, button, pressed, modifiers: Modifiers::NONE };
            self.frame(vec![e], Modifiers::NONE);
        }
    }
    pub fn click(&mut self, x: f64, y: f64) {
        let pos = self.hover(x, y);
        self.maus(pos, PointerButton::Primary);
    }
    pub fn key(&mut self, key: Key, ctrl: bool) {
        let modifiers = Modifiers { ctrl, command: ctrl, ..Default::default() };
        for pressed in [true, false] {
            let e = Event::Key { key, physical_key: Some(key), pressed, repeat: false, modifiers };
            self.frame(vec![e], modifiers);
        }
    }
    pub fn tippen(&mut self, s: &str) {
        self.frame(vec![Event::Text(s.into())], Modifiers::NONE);
    }
    pub fn daecher(&self) -> &[Dach] {
        daecher(&self.plan.book)
    }
}

#[test]
fn u_klick_ins_gebaeude_neigung_tippen_und_zuruecknehmen() {
    let mut ui = TestUi::haus();
    let leer = ui.plan.book.clone();
    ui.key(Key::U, false);
    assert!(ui.plan.dach_aktiv());
    assert!(ui.plan.werkzeug_aktiv(crate::rahmen::Werkzeug::Dach));
    // Ein Klick ins Gebäude übernimmt den Umriss der Außenwände.
    ui.click(4., 4.);
    assert_eq!(ui.daecher().len(), 1, "{:?}", ui.plan.notice);
    let d = ui.daecher()[0].clone();
    assert_eq!(d.form, Form::Sattel);
    assert_eq!(d.teile.len(), 2, "L-Haus mit Anbau");
    assert_eq!(d.neigung(), 35.);
    // Neigung am Zeiger eintippen, Enter ändert das eben gezeichnete Dach.
    ui.hover(5., 5.);
    ui.tippen("4");
    ui.tippen("2");
    assert_eq!(ui.plan.rahmen.dach.eingabe, "42");
    ui.key(Key::Enter, false);
    assert_eq!(ui.daecher()[0].neigung(), 42.);
    // Das Dach liegt auf und bleibt es. Steiler misst sein Aufbau in der
    // Wandflucht mehr, die Traufe steigt im selben Schritt mit.
    let traufe = ui.daecher()[0].traufe;
    let mehr = 0.415 / 42f64.to_radians().cos() - 0.415 / 35f64.to_radians().cos();
    assert!((traufe - d.traufe - mehr).abs() < 1.1e-3, "{traufe} nach {}", d.traufe);
    assert!(ui.plan.dach_aktiv(), "Das Werkzeug bleibt aktiv");
    // Tab wechselt zur Traufhöhe.
    ui.key(Key::Tab, false);
    assert_eq!(ui.plan.rahmen.dach.feld, Feld::Traufe, "Tab wechselt das Feld");
    ui.tippen("3,4");
    assert_eq!(ui.plan.rahmen.dach.eingabe, "3,4");
    ui.key(Key::Enter, false);
    assert_eq!(ui.daecher()[0].traufe, 3.4);
    // Strg+Z nimmt Schritt für Schritt zurück.
    ui.key(Key::Z, true);
    assert_eq!(ui.daecher()[0].traufe, traufe);
    ui.key(Key::Z, true);
    assert_eq!(ui.daecher()[0].neigung(), 35.);
    assert_eq!(ui.daecher()[0].traufe, d.traufe);
    ui.key(Key::Z, true);
    assert!(ui.daecher().is_empty());
    assert_eq!(ui.plan.book, leer);
    // Esc beendet das Werkzeug.
    ui.key(Key::Escape, false);
    assert!(!ui.plan.dach_aktiv());
}

/// Rechtsklick auf den Giebel, Maße ändern, übernehmen und zurücknehmen.
#[test]
fn fenster_im_giebel_ueber_das_rechtsklickmenue() {
    let mut ui = TestUi::haus();
    ui.key(Key::U, false);
    ui.click(4., 4.);
    assert_eq!(ui.daecher().len(), 1, "{:?}", ui.plan.notice);
    ui.key(Key::V, false);
    let ohne = ui.plan.book.clone();
    // Südgiebel zwischen den beiden Fenstern darunter, neben dem First.
    let pos = ui.hover(4.05, 8.);
    ui.maus(pos, PointerButton::Secondary);
    ui.frame(vec![], Modifiers::NONE);
    assert_eq!(ui.plan.masse.menue.map(|m| m.ziel), Some(Ziel::Bauteil(5)));
    let eintrag = "Fenster im Giebel einsetzen";
    let r: Rect = ui.ctx.data(|d| d.get_temp(Id::new(("Kontext", eintrag)))).expect("Menüpunkt fehlt");
    ui.maus(r.center(), PointerButton::Primary);
    for _ in 0..3 {
        ui.frame(vec![], Modifiers::NONE);
    }
    let gesetzt = giebel::alle(&ui.plan.book).to_vec();
    assert_eq!(gesetzt.len(), 1, "{:?}", ui.plan.notice);
    assert_eq!((gesetzt[0].wand, gesetzt[0].name.as_str()), (5, "Giebelfenster 1"));
    let knopf = |ui: &TestUi, name: &'static str| -> Rect {
        ui.ctx.data(|d| d.get_temp(Id::new(("Giebel", name)))).expect("Knopf fehlt")
    };
    // Ein zu hohes Fenster meldet das Fenster und lässt sich nicht übernehmen.
    let eingeben = |ui: &mut TestUi, breite: f64, hoehe: f64| {
        let g = ui.plan.rahmen.dach.giebel.as_mut().expect("Fenster offen");
        (g.entwurf.breite, g.entwurf.hoehe) = (breite, hoehe);
        ui.frame(vec![], Modifiers::NONE);
    };
    eingeben(&mut ui, 0.8, 4.);
    let r = knopf(&ui, "Übernehmen");
    ui.maus(r.center(), PointerButton::Primary);
    assert_eq!(giebel::alle(&ui.plan.book), gesetzt);
    eingeben(&mut ui, 0.8, 0.7);
    let r = knopf(&ui, "Übernehmen");
    ui.maus(r.center(), PointerButton::Primary);
    ui.frame(vec![], Modifiers::NONE);
    let neu = giebel::alle(&ui.plan.book)[0].clone();
    assert_eq!((neu.breite, neu.hoehe), (0.8, 0.7), "{:?}", ui.plan.notice);
    // Zwei Schritte zurück. Das Fenster folgt und schließt mit der Öffnung.
    ui.key(Key::Z, true);
    assert_eq!(giebel::alle(&ui.plan.book), gesetzt);
    assert_eq!(ui.plan.rahmen.dach.giebel.as_ref().map(|g| g.entwurf.breite), Some(gesetzt[0].breite));
    ui.key(Key::Z, true);
    assert_eq!(ui.plan.book, ohne);
    assert!(ui.plan.rahmen.dach.giebel.is_none());
}

#[test]
fn umriss_als_polygon_und_rechtsklick_am_dach() {
    let mut ui = TestUi::haus();
    // Weiter herauszoomen, damit der Carport neben dem Haus sichtbar ist.
    ui.plan.scale *= 0.5;
    ui.plan.center = Pt::new(9., 3.);
    ui.frame(vec![], Modifiers::NONE);
    ui.key(Key::U, false);
    // Walm als Form vorgeben, dann ein freistehendes Carportdach zeichnen.
    ui.plan.rahmen.dach.vorgabe.form = Form::Walm;
    for (x, y) in [(14., 0.), (18., 0.), (18., 5.), (14., 5.)] {
        ui.click(x, y);
    }
    assert!(ui.daecher().is_empty());
    ui.click(14., 0.);
    assert_eq!(ui.daecher().len(), 1, "{:?}", ui.plan.notice);
    let d = ui.daecher()[0].clone();
    assert_eq!(d.form, Form::Walm);
    assert_eq!(d.teile.len(), 1);
    let id = d.id.clone();
    // Im Auswahlwerkzeug öffnet ein Rechtsklick auf den Überstand das Dachmenü.
    ui.key(Key::V, false);
    assert_eq!(ui.plan.tool, Tool::Select);
    let pos = ui.hover(16., -0.3);
    ui.maus(pos, PointerButton::Secondary);
    ui.frame(vec![], Modifiers::NONE);
    assert_eq!(ui.plan.masse.menue.map(|m| m.ziel), Some(Ziel::Dach(0)));
    let r: Rect = ui
        .ctx
        .data(|d| d.get_temp(Id::new(("Kontext", "Ablauf hier setzen"))))
        .expect("Menüpunkt fehlt");
    ui.maus(r.center(), PointerButton::Primary);
    ui.frame(vec![], Modifiers::NONE);
    let d = ui.daecher().iter().find(|d| d.id == id).unwrap();
    assert_eq!(d.ablaeufe.len(), 1);
    assert!(d.ablaeufe[0].ort.dist(Pt::new(16., -0.3)) < 0.05);
    // Einziger Ablauf: er erhält das ganze Walmdach, 4 × 5 m mit 0,5 m
    // Überstand, also 5 × 6 m Grundfläche.
    let m = d.mengen().unwrap();
    assert!((m.einzuege[0].grund - 30.).abs() < 1e-6, "{:?}", m.einzuege);
    ui.key(Key::Z, true);
    assert!(ui.daecher()[0].ablaeufe.is_empty());
}

/// BIM-36: Form in der Infoleiste wählen, Dach setzen, Sparrenlage im
/// Rechtsklickmenü festlegen und beides zurücknehmen.
#[test]
fn mansarddach_und_sparrenlage_mit_der_maus() {
    let mut ui = TestUi::haus();
    let leer = ui.plan.book.clone();
    let element = |ui: &TestUi, name: &str| -> Rect {
        ui.ctx.data(|d| d.get_temp(Id::new(("Dachform", name)))).unwrap_or_else(|| panic!("{name} fehlt"))
    };
    let klick = |ui: &mut TestUi, name: &str| {
        let r = element(ui, name);
        assert!(Rect::from_min_size(Pos2::ZERO, vec2(1440., 900.)).contains_rect(r), "{name} liegt außerhalb: {r:?}");
        ui.frame(vec![Event::PointerMoved(r.center())], Modifiers::NONE);
        ui.maus(r.center(), PointerButton::Primary);
        for _ in 0..3 {
            ui.frame(vec![], Modifiers::NONE);
        }
    };
    ui.key(Key::U, false);
    ui.frame(vec![], Modifiers::NONE);
    klick(&mut ui, "Liste");
    klick(&mut ui, "Mansarddach");
    let v = &ui.plan.rahmen.dach.vorgabe;
    assert_eq!((v.form, v.neigung, v.ueberstand), (Form::Mansard, 70., 0.15));
    assert_eq!(v.masse, Formmasse::default(), "Offene Maße bleiben Vorschläge");
    ui.plan.rahmen.dach.vorgabe.ueberstand = 0.5;
    ui.click(4., 4.);
    assert_eq!(ui.daecher().len(), 1, "{:?}", ui.plan.notice);
    let d = ui.daecher()[0].clone();
    assert_eq!((d.form, d.teile.len()), (Form::Mansard, 2), "L-Haus mit Anbau");
    assert!(ui.plan.dach_luft(&d).unwrap().abs() < 1e-3);

    ui.key(Key::V, false);
    let ohne = ui.plan.book.clone();
    // Im Überstand vor einer Außenwand liegt nur das Dach.
    let (p, u, m) = d.teile[0].umrisskante(0);
    let ort = p + u * 1. + m * -0.35;
    let pos = ui.hover(ort.x, ort.y);
    ui.maus(pos, PointerButton::Secondary);
    ui.frame(vec![], Modifiers::NONE);
    assert_eq!(ui.plan.masse.menue.map(|m| m.ziel), Some(Ziel::Dach(0)));
    klick(&mut ui, "Sparrenlage");
    klick(&mut ui, "70 cm");
    assert_eq!(sparren::lage(&ui.plan.book, &d.id).map(|s| s.abstand), Some(0.7), "{:?}", ui.plan.notice);
    ui.key(Key::Z, true);
    assert_eq!(ui.plan.book, ohne);
    ui.key(Key::Z, true);
    assert_eq!(ui.plan.book, leer);
}
