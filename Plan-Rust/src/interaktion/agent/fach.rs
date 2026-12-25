//! KI-10 · Bedientest eines Fachauftrags im Agentenpanel, breit und schmal.
//! Der Auftrag wird als JSON eingefügt, es läuft kein Sprachmodell.
use super::*;
use crate::agent::fachauftraege::{finde, probe::antwort};
use serde_json::json;

impl TestUi {
    /// Ein Bild in freier Fenstergröße.
    fn bild(&mut self, groesse: [f32; 2], events: Vec<Event>) {
        self.time += 1.0 / 30.0;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, groesse.into())),
            time: Some(self.time),
            focused: true,
            events,
            ..Default::default()
        };
        let _ = self.ctx.run(input, |ctx| self.plan.ui(ctx));
    }
    fn klick(&mut self, groesse: [f32; 2], name: &str) {
        let r = self.agent(name);
        let fenster = Rect::from_min_size(Pos2::ZERO, groesse.into());
        assert!(fenster.contains_rect(r), "{name} {r:?} in {groesse:?}");
        let pos = r.center();
        self.bild(groesse, vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            let button = PointerButton::Primary;
            let modifiers = Modifiers::NONE;
            self.bild(
                groesse,
                vec![Event::PointerButton {
                    pos,
                    button,
                    pressed,
                    modifiers,
                }],
            );
        }
        for _ in 0..3 {
            self.bild(groesse, vec![]);
        }
    }
}

fn messung(ui: &TestUi) -> String {
    let id = ui.plan.doc.items.iter().find(|i| i.kind == Kind::Wall);
    let auftrag = json!({"befehl": "kontrollmessung", "bauteil": id.unwrap().id,
        "merkmal": "wandstaerke", "mm": 365, "unsicherheit_mm": 2,
        "geraet": "laser", "beleg": "Blatt 4"});
    antwort(finde("bestandspruefung").unwrap(), &auftrag)
}

#[test]
fn fachauftrag_annehmen_und_zuruecknehmen_in_allen_breiten() {
    for groesse in [[1440., 900.], [1280., 720.], [1024., 620.], [720., 640.]] {
        let mut ui = TestUi::haus();
        ui.plan.fach_waehlen(finde("bestandspruefung"));
        ui.plan.agent_oeffnen();
        ui.plan.prompt = messung(&ui);
        for _ in 0..4 {
            ui.bild(groesse, vec![]);
        }
        let vorher = ui.plan.book.clone();
        ui.klick(groesse, "Prüfen");
        assert_eq!(ui.letzte_karte(), Some(Zustand::Offen));
        assert!(ui.plan.prompt.is_empty());
        let schritte = ui.plan.back.len();
        ui.klick(groesse, "Annehmen");
        assert_eq!(ui.letzte_karte(), Some(Zustand::Angenommen));
        assert_eq!(ui.plan.back.len(), schritte + 1);
        ui.klick(groesse, "Zurücknehmen");
        assert_eq!(ui.plan.back.len(), schritte);
        assert!(ui.plan.book.survey == vorher.survey);
        assert!(ui.plan.book.sources == vorher.sources);
    }
}

#[test]
fn veraltete_karte_bietet_kein_annehmen_an() {
    let groesse = [1440., 900.];
    let mut ui = TestUi::haus();
    ui.plan.fach_waehlen(finde("bestandspruefung"));
    ui.plan.agent_oeffnen();
    ui.plan.prompt = messung(&ui);
    ui.plan.agent_senden(&Context::default());
    crate::agent::fachauftraege::probe::weiterzeichnen(&mut ui.plan);
    let stand = ui.plan.revision.current();
    for _ in 0..4 {
        ui.bild(groesse, vec![]);
    }
    // Der Hauptknopf der Karte prüft nur neu.
    let marke = Id::new(("Agent", "Annehmen".to_owned()));
    assert!(ui.ctx.data(|d| d.get_temp::<Rect>(marke)).is_none());
    ui.klick(groesse, "Erneut prüfen");
    assert_eq!(ui.plan.revision.current(), stand);
    assert!(ui.plan.fach_aktuell());
    ui.klick(groesse, "Ablehnen");
    assert_eq!(ui.letzte_karte(), Some(Zustand::Abgelehnt));
    assert_eq!(ui.plan.revision.current(), stand);
}

/// STR-17 · Eine Sammlung lässt sich mit der Maus einzeln übernehmen.
#[test]
fn einzelne_tragwerksangabe_abwaehlen_und_annehmen() {
    let groesse = [1440., 900.];
    let mut ui = TestUi::haus();
    let f = finde("tragwerksangaben").unwrap();
    let waende: Vec<String> = ui
        .plan
        .doc
        .items
        .iter()
        .filter(|i| i.kind == Kind::Wall)
        .take(2)
        .map(|i| crate::tragangaben::wand(&ui.plan.book, i.id))
        .collect();
    let material = |k: &str| {
        json!({"bauteile": [k], "angabe": "material", "wert": "C25/30", "einheit": null,
            "begruendung": "Synthetischer Fall.", "quelle": null})
    };
    let auftrag = json!({"vorgang": "vorschlagen",
        "vorschlaege": [material(&waende[0]), material(&waende[1])]});
    ui.plan.fach_waehlen(Some(f));
    ui.plan.agent_oeffnen();
    ui.plan.prompt = antwort(f, &auftrag);
    for _ in 0..4 {
        ui.bild(groesse, vec![]);
    }
    ui.klick(groesse, "Prüfen");
    assert_eq!(ui.letzte_karte(), Some(Zustand::Offen));
    ui.klick(groesse, "Vorschlag 2");
    ui.klick(groesse, "Annehmen");
    assert_eq!(ui.letzte_karte(), Some(Zustand::Angenommen));
    let liste = &ui.plan.book.tragwerksstand.annahmen.liste;
    assert_eq!(liste.len(), 1);
    assert_eq!(liste[0].bauteil, waende[0]);
    ui.klick(groesse, "Zurücknehmen");
    assert!(ui.plan.book.tragwerksstand.annahmen.liste.is_empty());
}
