//! BAA-01 · Aufträge, Verlauf und Datei sowie ein Bedientest mit echten
//! Zeiger- und Tastatureingaben über `Plan::ui`: Rechtsklick an der Tür,
//! direktes Verschieben mit Fang, Esc, Entf und Strg+Z.
use super::tests::{an_der_tuer, doc, mit, nah, rechnen, tuer, wert, QUADRAT, TUER};
use super::*;
use crate::app::Plan;
use crate::detail::Book;
use crate::kern::{Doc, Item, Op};
use eframe::egui::{vec2, Context, Event, Id, Key, Modifiers, PointerButton, Pos2, RawInput, Rect};

#[test]
fn auftraege_revision_und_eingabepruefung() {
    let d = doc(false);
    let text = r#"{"auftrag":"anlegen","ebene":0,"angaben":{
        "name":" Bad ","form":{"art":"rechteck","breite":1.5,"tiefe":1.5},
        "bezug":{"an":"tuer","tuer":2,"seite":"plus"},
        "quelle":{"beleg":"Testvorgabe Blatt 1","stand":"Fassung A"}}}"#;
    let a = Auftrag::aus_json(text).unwrap();
    let wieder = Auftrag::aus_json(&serde_json::to_string(&a).unwrap()).unwrap();
    assert_eq!(wieder, a);
    let mut b = Book::default();
    let vorschau = a.vorschau(&d, &b).unwrap().unwrap();
    assert!(b.barrierefrei.is_empty(), "Die Vorschau ändert nichts");
    b.barrierefrei = a.anwenden(&d, &b).unwrap().0;
    let f = &b.barrierefrei.liste[&1];
    assert_eq!((f.revision, f.titel().as_str()), (1, "BF-01 · Bad"));
    nah(
        vorschau.gesamt,
        wert(&rechnen(&d, &b), 1, "ueberschneidung"),
        1e-9,
    );

    // Verschieben rechnet auf den Bezug zurück und zählt die Revision weiter.
    let ziel = Pt::new(2.2, 1.35);
    let v = Auftrag::Verschieben {
        flaeche: 1,
        mitte: ziel,
    };
    b.barrierefrei = v.anwenden(&d, &b).unwrap().0;
    let f = b.barrierefrei.liste[&1].clone();
    assert_eq!(f.revision, 2);
    let Bezug::Tuer { quer, vor, .. } = f.angaben.bezug else {
        panic!("Der Bezug bleibt")
    };
    // Auf der Plusseite läuft „quer“ gegen die x-Achse.
    nah(quer, 0.3, 1e-6);
    nah(vor, 0.5, 1e-6);
    nah(f.zuletzt.dist(ziel), 0., 1e-6);
    assert!(v.anwenden(&d, &b).unwrap_err().contains("Keine Änderung"));

    let fehler = |angaben: Angaben| -> String {
        let a = Auftrag::Aendern {
            flaeche: 1,
            angaben,
        };
        a.anwenden(&d, &b).unwrap_err()
    };
    let null = Form::Rechteck {
        breite: 0.,
        tiefe: 1.,
    };
    assert!(fehler(an_der_tuer(null)).contains("Maß"));
    let nan = Form::Kreis {
        durchmesser: f64::NAN,
    };
    assert!(fehler(an_der_tuer(nan)).contains("Maß"));
    let mut weg = an_der_tuer(QUADRAT);
    if let Bezug::Tuer { tuer, .. } = &mut weg.bezug {
        *tuer = 99;
    }
    assert!(fehler(weg).contains("99"));
    let fremd = Auftrag::Entfernen { flaeche: 7 };
    assert!(fremd.anwenden(&d, &b).is_err());
    assert!(Auftrag::aus_json(r#"{"auftrag":"entfernen","flaeche":1,"x":1}"#).is_err());
}

#[test]
fn fehlender_bezug_bleibt_sichtbar_und_ungerechnet() {
    let d = doc(false);
    let mut b = mit(&d, Book::default(), &[an_der_tuer(QUADRAT)]);
    let ohne = Doc {
        items: vec![d.items[0].clone()],
    };
    let (faelle, offen) = umgebung::faelle(&ohne, &b);
    assert!(faelle.is_empty());
    assert!(offen[&1].contains("Tür 2"));
    b.barrierefrei.pruefe().unwrap();
    let zuletzt = b.barrierefrei.liste[&1].zuletzt;
    nah(zuletzt.dist(Pt::new(2.5, 0.85)), 0., 1e-9);
    let weg = Auftrag::Entfernen { flaeche: 1 };
    b.barrierefrei = weg.anwenden(&ohne, &b).unwrap().0;
    assert!(b.barrierefrei.is_empty());
}

#[test]
fn verlauf_mit_ruecknahme_im_plan() {
    let ctx = Context::default();
    let mut p = Box::new(Plan::new(&ctx));
    p.load_project(doc(false), Book::default(), "BAA-01 Test");
    let anlegen = Auftrag::Anlegen {
        ebene: 0,
        angaben: an_der_tuer(QUADRAT),
    };
    assert_eq!(anlegen.ausfuehren(&mut p).unwrap(), 1);
    p.bewegung_nachfuehren();
    let vorher = wert(&p.barrierefrei.stand, 1, "tuer");
    assert!(vorher > 0.68);

    // Öffnungsrichtung der Tür wechseln, danach zurück und wieder vor.
    assert!(p.execute(&[Op::Set { item: tuer(true) }]));
    p.bewegung_nachfuehren();
    nah(wert(&p.barrierefrei.stand, 1, "tuer"), 0., 0.);
    assert_eq!(p.book.barrierefrei.liste[&1].revision, 1);
    p.history(false);
    p.bewegung_nachfuehren();
    nah(wert(&p.barrierefrei.stand, 1, "tuer"), vorher, 0.);
    p.history(false);
    p.bewegung_nachfuehren();
    assert!(p.book.barrierefrei.is_empty() && p.barrierefrei.befunde.is_empty());
    p.history(true);
    p.bewegung_nachfuehren();
    nah(wert(&p.barrierefrei.stand, 1, "tuer"), vorher, 0.);
}

#[test]
fn speichern_laden_und_alter_bestand() {
    let d = doc(false);
    let b = mit(&d, Book::default(), &[an_der_tuer(QUADRAT)]);
    let path = std::env::temp_dir().join(format!("{}.kplan", crate::ausgabe::uid()));
    crate::modellkern::save(&path, &d, &b, None).unwrap();
    let geladen = crate::modellkern::load(&path);
    std::fs::remove_file(path).unwrap();
    let (_, b2, _) = geladen.unwrap();
    assert_eq!(b2.barrierefrei, b.barrierefrei);
    // Ein altes Projekt kennt das Feld nicht und schreibt es auch nicht.
    let alt = serde_json::to_value(Book::default()).unwrap();
    assert!(alt.get("barrierefrei").is_none());
    let leer: Book = serde_json::from_value(alt).unwrap();
    assert!(leer.barrierefrei.is_empty());
}

struct Ui {
    ctx: Context,
    plan: Box<Plan>,
    time: f64,
}
impl Ui {
    fn neu() -> Self {
        let ctx = Context::default();
        let mut plan = Box::new(Plan::new(&ctx));
        let mut d = doc(false);
        // Zweite Wand, damit der Raum vor der Tür im Bild liegt.
        d.items.push(Item {
            id: 3,
            a: Pt::new(0., 4.),
            b: Pt::new(5., 4.),
            ..d.items[0].clone()
        });
        plan.load_project(d, Book::default(), "BAA-01 Bedientest");
        let mut ui = Self {
            ctx,
            plan,
            time: 0.,
        };
        ui.plan.notice = None;
        ui.plan.fit = true;
        for _ in 0..3 {
            ui.frame(vec![], Modifiers::NONE);
        }
        assert!(ui.plan.area.is_positive() && ui.plan.scale > 0.);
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
    fn pos(&self, p: Pt) -> Pos2 {
        let (c, s) = (self.plan.center, self.plan.scale);
        let pos = self.plan.area.center() + vec2((p.x - c.x) as f32, (p.y - c.y) as f32) * s;
        assert!(self.plan.area.contains(pos), "Außerhalb der Zeichenfläche");
        pos
    }
    fn zeiger(&mut self, pos: Pos2) {
        self.frame(vec![Event::PointerMoved(pos)], Modifiers::NONE);
    }
    fn knopf(&mut self, pos: Pos2, button: PointerButton, pressed: bool) {
        let e = Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: Modifiers::NONE,
        };
        self.frame(vec![e], Modifiers::NONE);
    }
    fn klick(&mut self, pos: Pos2, button: PointerButton) {
        self.zeiger(pos);
        self.knopf(pos, button, true);
        self.knopf(pos, button, false);
        self.frame(vec![], Modifiers::NONE);
    }
    fn taste(&mut self, key: Key, ctrl: bool) {
        let modifiers = Modifiers {
            ctrl,
            command: ctrl,
            ..Default::default()
        };
        for pressed in [true, false] {
            let e = Event::Key {
                key,
                physical_key: Some(key),
                pressed,
                repeat: false,
                modifiers,
            };
            self.frame(vec![e], modifiers);
        }
    }
    fn mitte(&self) -> Pt {
        self.plan.book.barrierefrei.liste[&1].zuletzt
    }
}

#[test]
fn rechtsklick_an_der_tuer_oeffnet_leeren_entwurf() {
    let mut ui = Ui::neu();
    let tuer = ui.pos(Pt::new(2.5, 0.02));
    ui.klick(tuer, PointerButton::Secondary);
    let eintrag: Rect = ui
        .ctx
        .data(|d| d.get_temp(Id::new(("Kontext", "Bewegungsfläche an der Tür …"))))
        .expect("Menüeintrag an der Tür");
    ui.klick(eintrag.center(), PointerButton::Primary);
    let entwurf = ui.plan.barrierefrei.entwurf.as_ref().expect("Entwurf");
    let Bezug::Tuer { tuer, seite, .. } = &entwurf.angaben.bezug else {
        panic!("Bezug zur Tür erwartet")
    };
    assert_eq!((*tuer, *seite), (TUER, Wandseite::Plus));
    // Das Programm schlägt kein Maß vor und legt noch nichts an.
    let leer = Form::Rechteck {
        breite: 0.,
        tiefe: 0.,
    };
    assert_eq!(entwurf.angaben.form, leer);
    assert!(!entwurf.angaben.quelle.belegt());
    assert!(ui.plan.book.barrierefrei.is_empty());
}

#[test]
fn verschieben_abbrechen_und_loeschen() {
    let mut ui = Ui::neu();
    let anlegen = Auftrag::Anlegen {
        ebene: 0,
        angaben: an_der_tuer(QUADRAT),
    };
    anlegen.ausfuehren(&mut ui.plan).unwrap();
    ui.plan.notice = None;
    ui.frame(vec![], Modifiers::NONE);
    let start = ui.mitte();
    assert!(start.dist(Pt::new(2.5, 0.85)) < 1e-9);

    // An der Mitte ziehen: volle Zentimeter, ein Schritt im Verlauf.
    let ziel = Pt::new(2., 1.8);
    let (von, nach) = (ui.pos(start), ui.pos(ziel));
    ui.zeiger(von);
    ui.knopf(von, PointerButton::Primary, true);
    ui.zeiger(von + (nach - von) * 0.5);
    ui.zeiger(nach);
    assert!(ui.plan.barrierefrei.zug.is_some(), "Fläche folgt dem Zeiger");
    assert!(ui.mitte() == start, "Vor dem Loslassen bleibt der Plan gleich");
    ui.knopf(nach, PointerButton::Primary, false);
    assert!(ui.plan.barrierefrei.zug.is_none());
    assert!(ui.mitte().dist(ziel) < 0.02, "{:?}", ui.mitte());
    assert_eq!(ui.plan.book.barrierefrei.liste[&1].revision, 2);
    ui.taste(Key::Z, true);
    assert!(ui.mitte() == start);

    // Esc bricht den Zug ab.
    ui.plan.notice = None;
    ui.zeiger(von);
    ui.knopf(von, PointerButton::Primary, true);
    ui.zeiger(nach);
    ui.zeiger(nach);
    assert!(ui.plan.barrierefrei.zug.is_some());
    ui.taste(Key::Escape, false);
    ui.knopf(nach, PointerButton::Primary, false);
    assert!(ui.mitte() == start);

    // Wählen, Entf und Rücknahme.
    ui.klick(von, PointerButton::Primary);
    assert_eq!(ui.plan.barrierefrei.gewaehlt, Some(1));
    ui.taste(Key::Delete, false);
    assert!(ui.plan.book.barrierefrei.is_empty());
    ui.taste(Key::Z, true);
    assert_eq!(ui.plan.book.barrierefrei.liste.len(), 1);
}
