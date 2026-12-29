//! Bedientest mit echten Zeiger- und Tastatureingaben über `Plan::ui`:
//! Rechtsklick am Fenster, Eingabe, Vorschau, Übernahme und Strg+Z.
use super::tests::{plan, vollstaendig, Q};
use super::*;
use crate::{app::Plan, kern::Pt};
use eframe::egui::{vec2, Context, Event, Id, Key, Modifiers, PointerButton, Pos2, RawInput, Rect};

pub(super) struct Ui {
    pub ctx: Context,
    pub plan: Box<Plan>,
    time: f64,
    groesse: eframe::egui::Vec2,
}
impl Ui {
    pub fn neu() -> Self {
        Self::in_groesse(vec2(1440., 900.))
    }
    fn in_groesse(groesse: eframe::egui::Vec2) -> Self {
        let ctx = Context::default();
        let vorlage = plan();
        let mut plan = Box::new(Plan::new(&ctx));
        plan.load_project(vorlage.doc.clone(), vorlage.book.clone(), "Anschluss Bedientest");
        let mut ui = Self { ctx, plan, time: 0., groesse };
        ui.plan.ng.auto = false;
        ui.plan.notice = None;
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
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.groesse)),
            time: Some(self.time),
            focused: true,
            modifiers,
            events,
            ..Default::default()
        };
        let _ = self.ctx.run(input, |c| self.plan.ui(c));
    }
    fn pos(&self, p: Pt) -> Pos2 {
        let (c, s) = (self.plan.center, self.plan.scale);
        let pos = self.plan.area.center() + vec2((p.x - c.x) as f32, (p.y - c.y) as f32) * s;
        assert!(self.plan.area.contains(pos), "Außerhalb der Zeichenfläche");
        pos
    }
    pub fn klick(&mut self, pos: Pos2, button: PointerButton) {
        self.frame(vec![Event::PointerMoved(pos)], Modifiers::NONE);
        // Ein Hinweistext misst sich im ersten Bild noch aus und liegt dabei
        // über der Schaltfläche. Danach steht er daneben.
        for _ in 0..2 {
            self.frame(vec![], Modifiers::NONE);
        }
        for pressed in [true, false] {
            let e = Event::PointerButton { pos, button, pressed, modifiers: Modifiers::NONE };
            self.frame(vec![e], Modifiers::NONE);
        }
        self.frame(vec![], Modifiers::NONE);
    }
    pub fn taste(&mut self, key: Key, ctrl: bool) {
        let modifiers = Modifiers { ctrl, command: ctrl, ..Default::default() };
        for pressed in [true, false] {
            let e = Event::Key { key, physical_key: Some(key), pressed, repeat: false, modifiers };
            self.frame(vec![e], modifiers);
        }
    }
    pub fn lage(&self, art: &'static str, name: &str) -> Pos2 {
        let r: Option<Rect> = self.ctx.data(|d| d.get_temp(Id::new((art, name))));
        r.unwrap_or_else(|| panic!("{name} fehlt")).center()
    }
    /// Öffnet das Fenster über das Kontextmenü der Öffnung.
    pub fn oeffnen(&mut self) {
        let mitte = self.pos(Pt::new(3., 0.));
        self.klick(mitte, PointerButton::Secondary);
        let eintrag = self.lage("Kontext", "Anschluss ausarbeiten …");
        self.klick(eintrag, PointerButton::Primary);
        self.plan.notice = None;
        self.frame(vec![], Modifiers::NONE);
        assert_eq!(self.plan.anschlussdetail.offen(), Some(10));
    }
    /// Nach dem Öffnen und nach Eingaben wächst das Fenster und rückt noch
    /// einige Bilder lang nach.
    pub fn ruhe(&mut self) {
        for _ in 0..6 {
            self.frame(vec![], Modifiers::NONE);
        }
    }
    pub fn druecke(&mut self, name: &str) {
        self.ruhe();
        let pos = self.lage("Anschluss ausarbeiten", name);
        self.klick(pos, PointerButton::Primary);
    }
    pub fn tippe(&mut self, name: &str, text: &str) {
        self.druecke(name);
        self.frame(vec![Event::Text(text.into())], Modifiers::NONE);
        self.frame(vec![], Modifiers::NONE);
    }
    /// Strg+Z außerhalb der Textfelder.
    pub fn zurueck(&mut self) {
        self.ctx.memory_mut(|m| {
            if let Some(id) = m.focused() {
                m.surrender_focus(id)
            }
        });
        self.plan.notice = None;
        self.frame(vec![], Modifiers::NONE);
        self.taste(Key::Z, true);
        self.frame(vec![], Modifiers::NONE);
    }
}

#[test]
fn rechtsklick_eingabe_vorschau_und_uebernahme() {
    let mut ui = Ui::neu();
    ui.oeffnen();
    ui.tippe("Innere Abdichtung", "Probeband");
    ui.tippe("Innere Abdichtung Breite", "92,5");
    let e = ui.plan.anschlussdetail.entwurf.as_ref().unwrap();
    let b = &e.abdichtung.innen[&Anschluss::Laibung];
    assert_eq!((b.bezeichnung.as_str(), b.breite), ("Probeband", Some(92.5)));
    // Bis zur Übernahme bleibt das Projekt gleich.
    assert!(ui.plan.book.anschlussdetails.is_empty());
    ui.druecke("Übernehmen");
    let d = ui.plan.book.anschlussdetails.zu(10).expect("übernommen");
    assert_eq!(d.abdichtung.innen[&Anschluss::Laibung].breite, Some(92.5));
    assert!(d.abdichtung.aussen.is_empty(), "Leere Felder werden nicht gespeichert");
    ui.zurueck();
    assert!(ui.plan.book.anschlussdetails.is_empty());
    let e = ui.plan.anschlussdetail.entwurf.as_ref().unwrap();
    assert!(e.abdichtung.bereinigt().leer(), "Der unberührte Entwurf folgt der Rücknahme");
}

#[test]
fn verwerfen_und_ungueltige_zahl_lassen_das_projekt_unveraendert() {
    let mut ui = Ui::neu();
    ui.oeffnen();
    ui.tippe("Innere Abdichtung Breite", "breit");
    let e = ui.plan.anschlussdetail.entwurf.as_ref().unwrap();
    assert_eq!(e.abdichtung.innen[&Anschluss::Laibung].breite, None, "Keine Zahl wird nicht geraten");
    ui.tippe("Äußere Abdichtung", "Probeband");
    ui.druecke("Verwerfen");
    let e = ui.plan.anschlussdetail.entwurf.as_ref().unwrap();
    assert!(e.abdichtung.bereinigt().leer());
    assert!(ui.plan.book.anschlussdetails.is_empty());
}

#[test]
fn freigabe_braucht_einen_namen_und_verfaellt_mit_dem_modell() {
    let mut ui = Ui::neu();
    let stand = Grundlage::neu(&ui.plan.doc, &ui.plan.book, 10).unwrap().stand();
    let b = Befehl::Abdichtung { teil: 10, stand, abdichtung: vollstaendig() };
    ui.plan.anschlussdetail(&b).unwrap();
    ui.oeffnen();
    ui.druecke("Freigeben");
    let frei = |ui: &Ui| ui.plan.book.anschlussdetails.zu(10).unwrap().freigabe_abdichtung.len();
    assert_eq!(frei(&ui), 0, "Ohne Namen keine Freigabe");
    ui.tippe("Name", Q);
    ui.druecke("Freigeben");
    assert_eq!(frei(&ui), 1);

    // Der Wandaufbau ändert sich, während das Fenster offen ist.
    let mut book = ui.plan.book.clone();
    let s = book.walls.get_mut(&1).unwrap();
    s.insulation += 20.;
    s.core -= 20.;
    ui.plan.try_commit_all(ui.plan.doc.clone(), book, false).unwrap();
    // Mit der Warnung wächst das Fenster und rückt im nächsten Bild nach oben.
    for _ in 0..3 {
        ui.frame(vec![], Modifiers::NONE);
    }
    ui.tippe("Innere Abdichtung", " neu");
    let e = ui.plan.anschlussdetail.entwurf.as_ref().unwrap();
    assert_ne!(e.abdichtung, vollstaendig(), "Die Eingabe steht im Entwurf");
    ui.druecke("Übernehmen");
    let d = ui.plan.book.anschlussdetails.zu(10).unwrap();
    assert_eq!(d.abdichtung, vollstaendig(), "Ein alter Entwurf wird nicht übernommen");
    ui.druecke("Am neuen Stand prüfen");
    ui.druecke("Übernehmen");
    assert_ne!(ui.plan.book.anschlussdetails.zu(10).unwrap().abdichtung, vollstaendig());
}

/// Schaltflächen und Eingaben bleiben auch in kleinen Programmfenstern im Bild.
#[test]
fn schaltflaechen_bleiben_im_kleinen_fenster_sichtbar() {
    for groesse in [vec2(720., 640.), vec2(1024., 720.), vec2(1440., 900.)] {
        let mut ui = Ui::in_groesse(groesse);
        ui.plan.anschlussdetail_oeffnen(10);
        for _ in 0..4 {
            ui.frame(vec![], Modifiers::NONE);
        }
        let feld = crate::bereich::feld(&ui.ctx);
        for name in ["Übernehmen", "Verwerfen", "Angaben entfernen", "Innere Abdichtung"] {
            let r: Rect = ui.ctx.data(|d| d.get_temp(Id::new(("Anschluss ausarbeiten", name)))).expect(name);
            assert!(feld.contains_rect(r), "{groesse:?} · {name} {r:?} außerhalb von {feld:?}");
        }
        ui.tippe("Innere Abdichtung", "Probeband");
        ui.druecke("Übernehmen");
        assert!(!ui.plan.book.anschlussdetails.is_empty(), "{groesse:?}");
    }
}
