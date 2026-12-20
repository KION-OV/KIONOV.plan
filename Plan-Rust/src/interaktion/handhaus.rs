//! UX-05 · Bedienrunde CAD: ein kleines Haus vollständig von Hand. Alle
//! Werkzeuge kommen über Kurzbefehle, Maße werden am Zeiger getippt, Typen
//! über die Leertaste gewählt. Klickpositionen im Rahmen (Palette,
//! Infoleiste, Browser) nutzt der Test bewusst nicht, damit er den Umbau
//! des Rahmens (UX-06) übersteht. Seit dem zweiten Lauf kommt er ohne
//! direkte Funktionsaufrufe aus: Geschosse, Modi und Höhe gehen über Tasten.
use super::*;
use crate::stuetze::werkzeug::Modus as StuetzModus;

impl TestUi {
    fn hh_tippen(&mut self, s: &str) {
        self.frame(vec![Event::Text(s.into())], Modifiers::NONE);
    }
    /// Grundriss neu einpassen, damit Modellkoordinaten im Bild liegen.
    fn hh_einpassen(&mut self) {
        self.plan.fit = true;
        for _ in 0..2 {
            self.frame(vec![], Modifiers::NONE);
        }
    }
    /// Taste mit Umschalt, z. B. Umschalt+Bild auf.
    fn hh_umschalt(&mut self, key: Key) {
        for pressed in [true, false] {
            self.frame(
                vec![Event::Key { key, physical_key: Some(key), pressed, repeat: false, modifiers: Modifiers::SHIFT }],
                Modifiers::SHIFT,
            );
        }
        self.frame(vec![], Modifiers::NONE);
    }
    fn hh_typ(&mut self, suche: &str) {
        self.key(Key::Space, false);
        assert!(self.plan.types.wahl.offen(), "Leertaste öffnet die Typliste");
        self.hh_tippen(suche);
        self.key(Key::Enter, false);
        assert!(!self.plan.types.wahl.offen(), "Enter übernimmt den Typ");
    }
}

fn waende(ui: &TestUi) -> Vec<crate::kern::Item> {
    ui.plan.doc.items.iter().filter(|i| i.kind == Kind::Wall).cloned().collect()
}
fn typ_id(ui: &TestUi, name: &str) -> u32 {
    ui.plan
        .book
        .types
        .eintraege(Kind::Wall)
        .into_iter()
        .find(|e| e.name == name)
        .unwrap_or_else(|| panic!("Typ fehlt: {name}"))
        .id
}
fn meldung(ui: &TestUi) -> String {
    ui.plan.notice.as_ref().map_or(String::new(), |n| n.0.clone())
}

#[test]
fn haus_von_hand_zeichnen_speichern_und_wieder_oeffnen() {
    let mut ui = TestUi::blank();

    // 1 · Leeres Blatt mit Strg+N. Es bringt eine Außen- und eine Innenwand
    // mit, damit die Typliste beim ersten Wandzug nicht leer ist.
    ui.key(Key::N, true);
    ui.hh_einpassen();
    assert!(ui.plan.doc.items.is_empty());
    assert!(!ui.plan.dirty(), "Ein neues Blatt gilt nicht als geändert");
    let aussen = typ_id(&ui, "Außenwand 36");
    let innen = typ_id(&ui, "Innenwand 12");

    // 2 · Hülle als Raum mit R: Leertaste, „außen“, Enter. Vor der ersten
    // Ecke öffnet Tab das Höhenfeld, 2,8 und Enter übernehmen die Höhe.
    // Dann erste Ecke, Breite, Tab, Tiefe, Enter.
    ui.key(Key::R, false);
    assert_eq!(ui.plan.tool, Tool::Box);
    ui.hh_typ("außen");
    assert_eq!(ui.plan.zeichenvorgabe(Kind::Wall).typ, Some(aussen));
    ui.hover(2., 2.);
    ui.key(Key::Tab, false);
    assert_eq!(ui.plan.feldnummer(), 2, "Tab vor dem ersten Punkt öffnet das Höhenfeld");
    ui.hh_tippen("2,8");
    ui.key(Key::Enter, false);
    assert!((ui.plan.height - 2.8).abs() < 1e-9, "Höhe {}", ui.plan.height);
    assert!(ui.plan.anchor.is_none() && ui.plan.doc.items.is_empty());
    assert_eq!(ui.plan.tool, Tool::Box, "Enter mit nur der Höhe beendet das Werkzeug nicht");
    assert_eq!(ui.plan.feldnummer(), 0);
    ui.click(2., 2.);
    ui.hover(5., 4.);
    ui.hh_tippen("8");
    ui.key(Key::Tab, false);
    ui.hh_tippen("6");
    ui.key(Key::Enter, false);
    let w = waende(&ui);
    assert_eq!(w.len(), 4, "{}", meldung(&ui));
    for i in &w {
        assert!((i.thick - 0.36).abs() < 1e-9 && (i.height - 2.8).abs() < 1e-9, "{i:?}");
        assert_eq!(ui.plan.book.types.quelle(i.id), Some(aussen));
    }

    // 3 · Innenwand mit W: Leertaste, „innen“ (Name vor Schicht „Innenputz“),
    // Anfang auf der Nordwand, Richtung zeigen, Länge 6 tippen, Esc.
    ui.key(Key::W, false);
    assert_eq!(ui.plan.tool, Tool::Draw(Kind::Wall));
    ui.hh_typ("innen");
    assert_eq!(ui.plan.zeichenvorgabe(Kind::Wall).typ, Some(innen));
    ui.click(6., 2.);
    ui.hover(6., 5.);
    // Im laufenden Zug führt Tab, Tab ins Höhenfeld.
    ui.key(Key::Tab, false);
    assert_eq!(ui.plan.feldnummer(), 1);
    ui.key(Key::Tab, false);
    assert_eq!(ui.plan.feldnummer(), 2, "Zweites Tab führt ins Höhenfeld");
    ui.hh_tippen("2,8");
    ui.key(Key::Enter, false);
    assert!(ui.plan.anchor.is_some(), "Der Zug läuft nach der Höhe weiter");
    assert_eq!(ui.plan.feldnummer(), 0);
    ui.hh_tippen("6");
    ui.key(Key::Enter, false);
    ui.key(Key::Escape, false);
    let w = waende(&ui);
    assert_eq!(w.len(), 5, "{}", meldung(&ui));
    let i = &w[4];
    assert!((i.thick - 0.12).abs() < 1e-9 && i.a.dist(Pt::new(6., 2.)) < 1e-6 && i.b.dist(Pt::new(6., 8.)) < 1e-6, "{i:?}");
    assert_eq!(ui.plan.book.types.quelle(i.id), Some(innen));

    // 4 · Tür in die Südwand (T), Fenster in die Westwand (F). Die
    // Leertaste gehört dort dem Anschlag (BIM-14). Die Werkzeugtaste ein
    // zweites Mal öffnet die Typliste, Esc schließt sie wieder.
    ui.key(Key::T, false);
    assert_eq!(ui.plan.tool, Tool::Draw(Kind::Door));
    ui.key(Key::T, false);
    assert!(ui.plan.types.wahl.offen(), "T, T öffnet die Türtypen");
    ui.key(Key::Escape, false);
    assert!(!ui.plan.types.wahl.offen());
    assert_eq!(ui.plan.tool, Tool::Draw(Kind::Door), "Esc schließt nur die Liste");
    ui.click(4., 8.);
    ui.key(Key::F, false);
    ui.key(Key::F, false);
    assert!(ui.plan.types.wahl.offen(), "F, F öffnet die Fenstertypen");
    ui.key(Key::Escape, false);
    assert_eq!(ui.plan.tool, Tool::Draw(Kind::Window));
    ui.click(2., 5.);
    let tuer = ui.plan.doc.items.iter().find(|i| i.kind == Kind::Door).expect("Tür");
    let fenster = ui.plan.doc.items.iter().find(|i| i.kind == Kind::Window).expect("Fenster");
    assert!(w[..4].iter().any(|x| x.id == tuer.host) && w[..4].iter().any(|x| x.id == fenster.host));

    // 5 · Decke mit N. N noch einmal schaltet den Modus weiter, nach vier
    // Wechseln steht wieder „Rechteck“. Dann zwei Ecken.
    ui.key(Key::N, false);
    assert!(ui.plan.decke_aktiv());
    let mut modi = vec![ui.plan.decke.modus];
    for _ in 0..4 {
        ui.key(Key::N, false);
        assert!(ui.plan.decke_aktiv(), "N bleibt im Deckenwerkzeug");
        modi.push(ui.plan.decke.modus);
    }
    {
        use crate::platte::decke::werkzeug::Modus as D;
        assert_eq!(modi, [D::Rechteck, D::Polygon, D::Raum, D::Waende, D::Rechteck]);
    }
    ui.hh_einpassen();
    ui.click(2., 2.);
    ui.click(10., 8.);
    let d = ui.plan.book.decken.get(1).unwrap_or_else(|| panic!("Decke · {}", meldung(&ui)));
    assert!((crate::platte::flaeche(&d.kontur) - 48.).abs() < 1e-6);

    // 6 · Obergeschoss mit Umschalt+Bild auf. Es legt das Gebäude an, kopiert
    // das EG nach oben und bleibt im Grundriss. Bild ab führt ins EG.
    ui.key(Key::V, false);
    ui.hh_umschalt(Key::PageUp);
    assert_eq!(ui.plan.book.house.as_ref().map(|h| h.levels.len()), Some(2), "{}", meldung(&ui));
    assert_eq!(ui.plan.book.index(), 1);
    assert!(!ui.plan.perspective, "Der Grundriss bleibt stehen");
    // Zurück ins EG über die Befehlssuche: Strg+K, „geschoss darunter“, Enter.
    ui.key(Key::K, true);
    ui.frame(vec![], Modifiers::NONE);
    assert!(ui.plan.entry.open, "Strg+K öffnet die Befehlssuche");
    ui.hh_tippen("geschoss darunter");
    ui.frame(vec![], Modifiers::NONE);
    ui.key(Key::Enter, false);
    ui.frame(vec![], Modifiers::NONE);
    assert!(!ui.plan.entry.open);
    assert_eq!(ui.plan.book.index(), 0, "{}", meldung(&ui));
    ui.key(Key::PageDown, false);
    assert_eq!(ui.plan.book.index(), 0, "Unter dem EG bleibt es beim EG");
    ui.hh_einpassen();

    // 7 · Treppe mit G: Antritt, Richtung zeigen, Länge 4 tippen, Enter.
    ui.key(Key::G, false);
    assert!(ui.plan.treppe_aktiv(), "{}", meldung(&ui));
    ui.click(9., 7.4);
    ui.hover(9., 4.);
    ui.hh_tippen("4");
    ui.key(Key::Enter, false);
    let treppe = ui.plan.book.house.as_ref().and_then(|h| h.stair(0)).cloned();
    let treppe = treppe.unwrap_or_else(|| panic!("Treppe · {}", meldung(&ui)));
    assert!((treppe.len() - 4.).abs() < 1e-6, "{}", treppe.len());

    // 8 · Dach mit U im Obergeschoss: Klick ins Gebäude.
    ui.key(Key::V, false);
    ui.key(Key::PageUp, false);
    assert_eq!(ui.plan.book.index(), 1, "{}", meldung(&ui));
    ui.hh_einpassen();
    ui.key(Key::U, false);
    assert!(ui.plan.dach_aktiv());
    ui.click(7., 6.);
    let daecher = crate::baukoerper::dach::daecher(&ui.plan.book).len();
    assert_eq!(daecher, 1, "Dach · {}", meldung(&ui));
    // Der Wechsel zur Stütze beendet das Dach zentral über `Plan::tool`.
    ui.key(Key::C, false);
    assert!(ui.plan.stuetze_aktiv() && !ui.plan.dach_aktiv() && !ui.plan.rahmen.dach.aktiv);

    // 9 · Stützen mit C. Leertaste öffnet die Stützentypen, Suche „bsh“,
    // Pfeil nach unten, Enter wählt Holz 20 × 20.
    ui.hh_einpassen();
    ui.key(Key::Space, false);
    assert!(ui.plan.types.wahl.offen(), "Leertaste öffnet die Stützentypen");
    ui.hh_tippen("bsh");
    ui.key(Key::ArrowDown, false);
    ui.key(Key::Enter, false);
    assert!(!ui.plan.types.wahl.offen());
    assert_eq!(ui.plan.stuetze.typ_stuetze, "S-BSH20");
    assert!(ui.plan.stuetze_aktiv(), "Das Werkzeug bleibt nach der Typwahl aktiv");
    ui.click(7., 4.);
    ui.click(7., 7.);
    assert_eq!(ui.plan.book.tragwerk.stuetzen.len(), 2, "{}", meldung(&ui));
    // Träger: C, C schaltet Stütze → Raster → Träger.
    ui.key(Key::C, false);
    assert_eq!(ui.plan.stuetze.modus, StuetzModus::Raster);
    ui.key(Key::C, false);
    assert_eq!(ui.plan.stuetze.modus, StuetzModus::Traeger);
    assert!(ui.plan.stuetze_aktiv());
    ui.hh_einpassen();
    ui.click(7., 4.);
    ui.click(7., 7.);
    let t = ui.plan.book.tragwerk.traeger.values().next().expect("Träger").clone();
    assert!(t.von.is_some() && t.bis.is_some(), "Träger von Stütze zu Stütze");

    // 10 · Beschriftung mit X: Klick, tippen, Enter.
    ui.key(Key::X, false);
    assert!(ui.plan.text_aktiv() && !ui.plan.stuetze_aktiv());
    // Kurz warten: egui zählt Klicks innerhalb von 0,6 s als Mehrfachklick.
    for _ in 0..30 {
        ui.frame(vec![], Modifiers::NONE);
    }
    ui.click(4., 5.);
    ui.frame(vec![], Modifiers::NONE);
    assert!(ui.plan.text.editor.is_some(), "Inline-Editor · {}", meldung(&ui));
    ui.hh_tippen("Wohnen");
    ui.key(Key::Enter, false);
    assert_eq!(ui.plan.book.texte.liste.len(), 1);
    ui.key(Key::Escape, false);

    // 11 · Speichern und wieder öffnen.
    let path = std::env::temp_dir().join(format!("{}.kplan", crate::ausgabe::uid()));
    crate::modellkern::save(&path, &ui.plan.doc, &ui.plan.book, None).unwrap();
    let geladen = crate::modellkern::load(&path);
    std::fs::remove_file(&path).unwrap();
    let (doc, book, _) = geladen.unwrap();
    assert_eq!(doc, ui.plan.doc);
    assert_eq!(book, ui.plan.book);
}
