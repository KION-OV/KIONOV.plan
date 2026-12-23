//! UX-06 · Bedientests für Agentenpanel, Eigenschaftstabelle und
//! Befehlssuche. Alle Eingaben laufen als Zeiger-, Tasten- und Textereignisse
//! durch `Plan::ui`. Es wird kein Sprachmodell und kein externer Dienst
//! verwendet: Der Auftrag ist ein exakter Maßbefehl.
use super::*;
use crate::rahmen::agent::{Rolle, Zustand};
use eframe::egui::Id;

// KI-10 · Fachaufträge im Panel.
mod fach;

const AUFTRAG: &str = "Verschiebe 40 cm nach oben";

impl TestUi {
    fn haus() -> Self {
        let mut ui = Self::blank();
        ui.plan.replace(crate::beispiel::haus(), "Haus");
        ui.plan.notice = None;
        ui.ruhe();
        ui
    }
    fn ruhe(&mut self) {
        for _ in 0..3 {
            self.frame(vec![], Modifiers::NONE);
        }
    }
    fn marke(&self, id: Id) -> Rect {
        self.ctx
            .data(|d| d.get_temp::<Rect>(id))
            .unwrap_or_else(|| panic!("Bedienelement fehlt: {id:?}"))
    }
    fn agent(&self, name: &str) -> Rect {
        self.marke(Id::new(("Agent", name.to_owned())))
    }
    fn druecken(&mut self, pos: Pos2) {
        self.frame(vec![Event::PointerMoved(pos)], Modifiers::NONE);
        self.button(pos, true);
        self.button(pos, false);
        self.frame(vec![], Modifiers::NONE);
    }
    fn schreiben(&mut self, s: &str) {
        self.frame(vec![Event::Text(s.into())], Modifiers::NONE);
    }
    fn letzte_karte(&self) -> Option<Zustand> {
        self.plan
            .rahmen
            .agent
            .verlauf
            .iter()
            .rev()
            .find_map(|e| e.karte.as_ref())
            .map(|k| k.zustand)
    }
}

#[test]
fn agent_panel_vorschlag_annehmen_und_mit_strg_z_zuruecknehmen() {
    let mut ui = TestUi::haus();
    let original = ui.plan.doc.clone();
    // Der Knopf „Agent“ in der Ansichtsleiste öffnet das Panel rechts.
    assert!(!ui.plan.rahmen.agent.offen);
    let knopf = ui.agent("Knopf").center();
    ui.druecken(knopf);
    assert!(ui.plan.rahmen.agent.offen);
    assert!(ui.plan.agent_kontext().starts_with("Gesamter Plan"));
    // Der Bezug folgt der Auswahl.
    ui.plan.select(Some(1));
    ui.ruhe();
    assert!(
        ui.plan.agent_kontext().starts_with("Wand 1 · "),
        "{}",
        ui.plan.agent_kontext()
    );
    // Auftrag tippen, Enter sendet.
    let feld = ui.agent("Eingabe").center();
    ui.druecken(feld);
    ui.schreiben(AUFTRAG);
    assert_eq!(ui.plan.prompt, AUFTRAG);
    ui.key(Key::Enter, false);
    ui.ruhe();
    let pr = ui.plan.proposal.as_ref().expect("Vorschlag liegt vor");
    assert_eq!(pr.request, AUFTRAG);
    // Der Plan selbst ist unverändert, die Vorschau zeigt den neuen Stand.
    assert_eq!(ui.plan.doc, original);
    assert_ne!(ui.plan.current(), &original);
    assert!(ui.plan.prompt.is_empty());
    let verlauf = &ui.plan.rahmen.agent.verlauf;
    assert_eq!(verlauf[0].rolle, Rolle::Nutzer);
    assert_eq!(verlauf[0].text, AUFTRAG);
    assert!(verlauf[0].kontext.starts_with("Wand 1"));
    let karte = verlauf[1].karte.as_ref().expect("Karte im Verlauf");
    assert_eq!(karte.zustand, Zustand::Offen);
    let wand = karte
        .zeilen
        .iter()
        .find(|z| z.titel.starts_with("Wand 1 ·"))
        .expect("Wand 1 in der Karte");
    assert!(wand.vorher.is_some() && wand.nachher.is_some() && wand.vorher != wand.nachher);
    // Annehmen übernimmt genau einen Schritt, gekennzeichnet als Agent.
    let schritte = ui.plan.back.len();
    let annehmen = ui.agent("Annehmen").center();
    ui.druecken(annehmen);
    assert!(ui.plan.proposal.is_none());
    assert_ne!(ui.plan.doc, original);
    assert_eq!(ui.plan.back.len(), schritte + 1);
    assert_eq!(ui.plan.back.last().unwrap().agent.as_deref(), Some(AUFTRAG));
    assert_eq!(ui.letzte_karte(), Some(Zustand::Angenommen));
    // Strg+Z nimmt die ganze Änderung zurück, auch bei offenem Panel.
    ui.key(Key::Z, true);
    assert_eq!(ui.plan.doc, original);
    assert_eq!(ui.plan.back.len(), schritte);
}

#[test]
fn ablehnen_laesst_den_plan_unveraendert() {
    let mut ui = TestUi::haus();
    let original = ui.plan.doc.clone();
    ui.plan.select(Some(1));
    // Strg+J öffnet das Panel und setzt den Fokus in die Eingabe.
    ui.key(Key::J, true);
    ui.ruhe();
    assert!(ui.plan.rahmen.agent.offen);
    ui.schreiben(AUFTRAG);
    ui.key(Key::Enter, false);
    ui.ruhe();
    assert!(ui.plan.proposal.is_some());
    let schritte = ui.plan.back.len();
    let ablehnen = ui.agent("Ablehnen").center();
    ui.druecken(ablehnen);
    assert!(ui.plan.proposal.is_none());
    assert_eq!(ui.plan.doc, original);
    assert_eq!(ui.plan.back.len(), schritte);
    assert_eq!(ui.letzte_karte(), Some(Zustand::Abgelehnt));
}

#[test]
fn ohne_auswahl_antwortet_der_agent_im_verlauf() {
    let mut ui = TestUi::haus();
    ui.key(Key::J, true);
    ui.ruhe();
    ui.schreiben(AUFTRAG);
    ui.key(Key::Enter, false);
    ui.ruhe();
    assert!(ui.plan.proposal.is_none());
    let letzter = ui.plan.rahmen.agent.verlauf.last().unwrap();
    assert_eq!(letzter.rolle, Rolle::Fehler);
    assert!(letzter.text.contains("auswählen"), "{}", letzter.text);
}

#[test]
fn rechtsklick_auf_die_wand_fragt_den_agenten_mit_diesem_bezug() {
    let mut ui = TestUi::haus();
    let w = find(&ui.plan.doc, 1).unwrap().clone();
    let m = (w.a + w.b) * 0.5;
    let pos = ui.hover(m.x, m.y);
    for pressed in [true, false] {
        let e = Event::PointerButton {
            pos,
            button: PointerButton::Secondary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        ui.frame(vec![e], Modifiers::NONE);
    }
    ui.ruhe();
    let punkt = ui.marke(Id::new(("Kontext", "Agent fragen …"))).center();
    ui.druecken(punkt);
    assert!(ui.plan.rahmen.agent.offen);
    assert_eq!(ui.plan.sel, Some(1));
    assert!(ui.plan.agent_kontext().starts_with("Wand 1 · "));
}

#[test]
fn wert_in_der_eigenschaftstabelle_wirkt_mit_enter() {
    let mut ui = TestUi::haus();
    ui.plan.select(Some(1));
    ui.plan.workspace.inspector = Some(true);
    ui.ruhe();
    let alt = find(&ui.plan.doc, 1).unwrap().height;
    let schritte = ui.plan.back.len();
    let feld = ui.marke(Id::new(("Eingabe", "Höhe"))).center();
    ui.druecken(feld);
    ui.key(Key::A, true);
    ui.schreiben("3,1");
    // Vor Enter ist nur der Entwurf geändert.
    assert_eq!(find(&ui.plan.doc, 1).unwrap().height, alt);
    ui.key(Key::Enter, false);
    ui.ruhe();
    assert!(
        (find(&ui.plan.doc, 1).unwrap().height - 3.1).abs() < 1e-9,
        "{:?}",
        ui.plan.notice
    );
    assert_eq!(ui.plan.back.len(), schritte + 1);
    // Von Hand geändert: kein Agentenvermerk.
    assert!(ui.plan.back.last().unwrap().agent.is_none());
    ui.key(Key::Z, true);
    assert_eq!(find(&ui.plan.doc, 1).unwrap().height, alt);
}

#[test]
fn befehlssuche_oeffnet_agent_und_werkzeuge() {
    let mut ui = TestUi::haus();
    ui.key(Key::K, true);
    ui.ruhe();
    assert!(ui.plan.entry.open);
    ui.schreiben("agent fragen");
    ui.ruhe();
    ui.key(Key::Enter, false);
    ui.ruhe();
    assert!(!ui.plan.entry.open);
    assert!(ui.plan.rahmen.agent.offen);
    // Palettenwerkzeuge ohne eigenes `Tool` stehen ebenfalls in der Suche.
    // Strg+K wirkt auch, während die Eingabe des Agenten den Fokus hat.
    ui.key(Key::K, true);
    ui.ruhe();
    ui.schreiben("dach zeichnen");
    ui.ruhe();
    ui.key(Key::Enter, false);
    ui.ruhe();
    assert!(ui.plan.dach_aktiv(), "{:?} {:?} offen {}", ui.plan.notice, ui.plan.tool, ui.plan.entry.open);
}

#[test]
fn befehlssuche_gibt_freien_text_als_auftrag_an_den_agenten() {
    let mut ui = TestUi::haus();
    let original = ui.plan.doc.clone();
    ui.plan.select(Some(1));
    ui.key(Key::K, true);
    ui.ruhe();
    ui.schreiben(AUFTRAG);
    ui.ruhe();
    ui.key(Key::Enter, false);
    ui.ruhe();
    ui.ruhe();
    assert!(ui.plan.rahmen.agent.offen);
    assert!(ui.plan.proposal.is_some(), "{:?}", ui.plan.notice);
    assert_eq!(ui.plan.doc, original);
}

impl TestUi {
    /// Wand 1 wählen, Panel öffnen, den Maßbefehl senden.
    fn vorschlag() -> Self {
        let mut ui = Self::haus();
        ui.plan.select(Some(1));
        ui.key(Key::J, true);
        ui.ruhe();
        ui.schreiben(AUFTRAG);
        ui.key(Key::Enter, false);
        ui.ruhe();
        assert!(ui.plan.proposal.is_some(), "{:?}", ui.plan.notice);
        ui
    }
}

#[test]
fn gespraech_und_agentenvermerk_stehen_im_gespeicherten_projekt() {
    // Ein Projekt ohne Gespräch enthält den Eintrag nicht. Alte Dateien
    // laden damit unverändert.
    let leer = TestUi::haus();
    let alt = crate::detail::encode(&leer.plan.doc, &leer.plan.book);
    assert!(!alt.contains("\"agent\""));
    let (_, buch) = crate::detail::decode(alt.as_bytes()).unwrap();
    assert!(buch.agent.is_empty());

    let mut ui = TestUi::vorschlag();
    let annehmen = ui.agent("Annehmen").center();
    ui.druecken(annehmen);
    ui.ruhe();
    let schritt = ui.plan.back.last().unwrap().revisions;
    let karte = ui.plan.book.agent.0[1].karte.as_ref().expect("Karte im Projekt");
    assert_eq!(karte.zustand, Zustand::Angenommen);
    assert_eq!(karte.auftrag, AUFTRAG);
    // Der Vermerk nennt den Modellstand des angenommenen Schritts.
    assert_eq!(karte.stand, Some(schritt));
    // Speichern und wieder lesen erhält Gespräch und Vermerk.
    let text = crate::detail::encode(&ui.plan.doc, &ui.plan.book);
    let (doc, buch) = crate::detail::decode(text.as_bytes()).unwrap();
    assert_eq!(buch.agent, ui.plan.book.agent);
    assert_eq!(buch, ui.plan.book);
    // Dasselbe gilt für die Projektdatei .kplan.
    let ordner = std::env::temp_dir().join(format!("kionov-ux06-{}", std::process::id()));
    std::fs::create_dir_all(&ordner).unwrap();
    let datei = ordner.join("Gespraech.kplan");
    let _ = std::fs::remove_file(&datei);
    crate::modellkern::save(&datei, &ui.plan.doc, &ui.plan.book, None).unwrap();
    let (_, aus_datei, _) = crate::modellkern::load(&datei).unwrap();
    let _ = std::fs::remove_dir_all(&ordner);
    assert_eq!(aus_datei.agent, ui.plan.book.agent);
    // Ein anderes Fenster zeigt nach dem Laden dasselbe Gespräch.
    let mut neu = TestUi::blank();
    neu.plan.doc = doc;
    neu.plan.book = buch;
    neu.ruhe();
    let verlauf = &neu.plan.rahmen.agent.verlauf;
    assert_eq!(verlauf[0].text, AUFTRAG);
    assert_eq!(verlauf[1].karte.as_ref().unwrap().stand, Some(schritt));
    // Rücknahme und Wiederholen arbeiten weiter, das Gespräch bleibt.
    let nachher = ui.plan.doc.clone();
    ui.key(Key::Z, true);
    assert_ne!(ui.plan.doc, nachher);
    assert!(!ui.plan.book.agent.is_empty());
    ui.key(Key::Y, true);
    assert_eq!(ui.plan.doc, nachher, "{:?}", ui.plan.notice);
}

#[test]
fn karte_zeigt_auf_wunsch_alle_geaenderten_bauteile() {
    let mut ui = TestUi::vorschlag();
    let karte = ui.plan.rahmen.agent.verlauf[1].karte.as_ref().unwrap();
    assert!(karte.zeilen.len() > 3, "{} Zeilen", karte.zeilen.len());
    let merker = Id::new(("Agentenkarte", 1usize));
    assert!(!ui.ctx.data(|d| d.get_temp::<bool>(merker)).unwrap_or(false));
    let knopf = ui.agent("Aufklappen").center();
    ui.druecken(knopf);
    assert!(ui.ctx.data(|d| d.get_temp::<bool>(merker)).unwrap_or(false));
    // Aufgeklappt bleiben Annehmen und Ablehnen erreichbar.
    ui.ruhe();
    let ablehnen = ui.agent("Ablehnen").center();
    ui.druecken(ablehnen);
    assert!(ui.plan.proposal.is_none());
}

#[test]
fn schnitt_zeigt_den_vorschlag_und_auf_wunsch_den_bestand() {
    let mut ui = TestUi::vorschlag();
    let w = find(&ui.plan.doc, 1).unwrap().clone();
    let m = (w.a + w.b) * 0.5;
    let quer = Pt::new(-(w.b.y - w.a.y), w.b.x - w.a.x) * (1.5 / w.a.dist(w.b));
    let p = crate::schnitt::berechne(&ui.plan.doc, m - quer, m + quer);
    assert!(!p.parts.is_empty());
    let bestand = crate::schnittbild::working(&ui.plan.doc, &ui.plan.book, &p, ui.plan.sel, false, None).0;
    let nachher = ui.plan.agent_schnittbild(&p, false).expect("Schnittbild des Vorschlags");
    assert_ne!(nachher.svg_body(), bestand.svg_body());
    // „Vorher“ zeigt wieder den Bestand.
    ui.plan.swap = true;
    assert!(ui.plan.agent_schnittbild(&p, false).is_none());
    ui.plan.swap = false;
    ui.plan.resolve(false);
    assert!(ui.plan.agent_schnittbild(&p, false).is_none());
}

#[test]
fn gespraech_knopf_schaltet_die_sprachbegleitung() {
    let mut ui = TestUi::haus();
    ui.key(Key::J, true);
    ui.ruhe();
    assert!(!ui.plan.live.open);
    let knopf = ui.agent("Gespräch").center();
    ui.druecken(knopf);
    assert!(ui.plan.live.open);
    ui.ruhe();
    let knopf = ui.agent("Gespräch").center();
    ui.druecken(knopf);
    assert!(!ui.plan.live.open);
}

#[test]
fn schmale_infoleiste_zeigt_dass_sie_weiterlaeuft() {
    let marke = Id::new("Infoleiste weiter");
    let mut ui = TestUi::haus();
    ui.plan.tool(Tool::Draw(Kind::Wall));
    ui.ruhe();
    let mut bild = |ui: &mut TestUi, events: Vec<Event>| {
        ui.time += 1.0 / 30.0;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(720.0, 640.0))),
            time: Some(ui.time),
            focused: true,
            events,
            ..Default::default()
        };
        let _ = ui.ctx.run(input, |ctx| ui.plan.ui(ctx));
    };
    for _ in 0..4 {
        bild(&mut ui, vec![]);
    }
    let pfeil = ui.marke(marke);
    assert!(pfeil.right() <= 720. && pfeil.width() > 20.);
    // Ein Klick auf den Pfeil blättert weiter: Der verdeckte Rest schrumpft.
    let rest = |ui: &TestUi| ui.ctx.data(|d| d.get_temp::<f32>(Id::new("Infoleiste Rest"))).unwrap();
    let vorher = rest(&ui);
    let m = pfeil.center();
    bild(&mut ui, vec![Event::PointerMoved(m)]);
    for pressed in [true, false] {
        bild(&mut ui, vec![Event::PointerButton { pos: m, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]);
    }
    for _ in 0..3 {
        bild(&mut ui, vec![]);
    }
    assert!(rest(&ui) < vorher - 40., "{} → {}", vorher, rest(&ui));
}

#[test]
fn auftrag_aendern_verwirft_den_vorschlag_und_legt_den_text_zurueck() {
    let mut ui = TestUi::vorschlag();
    let original = ui.plan.doc.clone();
    let k = ui.agent("Auftrag ändern").center();
    ui.druecken(k);
    ui.ruhe();
    assert!(ui.plan.proposal.is_none());
    assert_eq!(ui.plan.doc, original);
    assert_eq!(ui.plan.prompt, AUFTRAG);
    let karte = ui.plan.rahmen.agent.verlauf[1].karte.as_ref().unwrap();
    assert_eq!(karte.zustand, Zustand::Abgelehnt);
    // Geändert und erneut gesendet entsteht ein neuer Vorschlag.
    ui.plan.prompt = "Verschiebe 20 cm nach oben".into();
    ui.key(Key::Enter, false);
    ui.ruhe();
    assert!(ui.plan.proposal.is_some(), "{:?}", ui.plan.notice);
}
