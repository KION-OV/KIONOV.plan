//! BIM-34 · Arbeitsablauf im Fenster mit echten Zeiger- und Tastatureingaben.
use super::pruefhaus;
use crate::app::Plan;
use crate::brandschutz::tisch::Tisch;
use crate::kern::Pt;
use eframe::egui::Key;

/// Öffnet das Prüfhaus in einem Fenster mit den Schriften der Anwendung.
fn tisch(mut haus: Box<Plan>) -> Tisch {
    Tisch::neu(|c| {
        let mut p = Box::new(Plan::new(c));
        p.load_project(std::mem::take(&mut haus.doc), std::mem::take(&mut haus.book), pruefhaus::NAME);
        p
    })
}

#[test]
fn einheit_im_fenster_anlegen_und_raeume_zuordnen() {
    let mut t = tisch(pruefhaus::rohbau().unwrap());
    t.p.einheiten.zeigen(0, None);
    assert!(t.sieht("Nutzungseinheiten und Flächen"));
    let schritte = t.p.back.len();
    t.klick("Name, etwa Wohnung Ost");
    t.anker("Einheit anlegen");
    t.tippen("Name, etwa Wohnung Ost", "Wohnung Nord");
    t.waehle("Einheit anlegen");
    assert_eq!(t.p.back.len(), schritte + 1);
    assert_eq!(t.p.book.einheiten.liste[&1].name, "Wohnung Nord");

    // Die neue Einheit ist gewählt, ihre Räume stehen darunter.
    t.rollen("0.3 · Wohnen West");
    t.klick("0.3 · Wohnen West");
    assert_eq!(t.p.book.einheiten.liste[&1].raeume.len(), 1);
    assert_eq!(t.p.back.len(), schritte + 2);
    assert!(t.p.notice.as_ref().is_none_or(|n| !n.1), "keine Fehlermeldung");
    t.rollen("36,04 m²");
}

#[test]
fn versetzte_wand_zeigt_die_differenz_ohne_klick() {
    let mut t = tisch(pruefhaus::haus().unwrap());
    t.p.einheiten.zeigen(0, None);
    assert!(t.sieht("Noch keine Flächenänderung"));
    pruefhaus::trennwand_versetzen(&mut t.p).unwrap();
    let texte = t.texte();
    assert!(texte.iter().any(|(t, _)| t.contains("Wohnfläche +3,85 m²")), "{:?}", texte.iter().filter(|(_, q)| q.x > 960.).collect::<Vec<_>>());
    assert!(t.sieht("Wohnfläche −3,85 m²"));
    t.klick("Geschosse und Gebäude");
    assert!(t.sieht("320,32"));
    t.klick("Rechenregeln");
    assert!(t.sieht("Wohnflächenverordnung"));
}

#[test]
fn farbiger_plan_laesst_sich_ausblenden() {
    let mut t = tisch(pruefhaus::haus().unwrap());
    t.p.einheiten.zeigen(0, None);
    t.anker("Letzte Änderung");
    let schritte = t.p.back.len();
    t.waehle("Farbiger Plan");
    let meldung = t.p.notice.as_ref().map(|n| n.0.clone());
    let lage: Vec<_> = t.texte().into_iter().filter(|(_, q)| q.x > 960.).collect();
    assert!(t.p.book.einheiten.verborgen, "{meldung:?}, {} Schritte, {lage:?}", t.p.back.len() - schritte);
    t.p.history(false);
    assert!(!t.p.book.einheiten.verborgen);
}

#[test]
fn raeume_im_grundriss_anklicken() {
    let mut t = tisch(pruefhaus::haus().unwrap());
    t.p.einheiten.zeigen(0, Some(2));
    t.anker("Letzte Änderung");
    t.waehle("Im Plan wählen");
    t.rollen("Raum oder Balkon im Grundriss anklicken");
    assert!(!t.p.perspective);
    let (doc, schritte) = (t.p.doc.clone(), t.p.back.len());
    let raeume = |t: &Tisch, id: u32| t.p.book.einheiten.liste[&id].raeume.len();

    // Wohnen West wechselt von A nach B, der zweite Klick löst den Raum.
    let west = Pt::new(1.5, 8.5);
    t.links(west);
    assert_eq!((raeume(&t, 1), raeume(&t, 2)), (0, 2));
    t.links(west);
    assert_eq!((raeume(&t, 1), raeume(&t, 2)), (0, 1));
    assert_eq!(t.p.back.len(), schritte + 2);

    // Ein Klick auf eine Wand wählt sie nicht aus und ändert nichts.
    let wand = Pt::new(0., 6.);
    t.links(wand);
    assert_eq!((t.p.sel, t.p.back.len()), (None, schritte + 2));

    // Die Wahl gilt auch im nächsten Geschoss: Der Dachboden wechselt zu B.
    assert!(t.p.switch_floor(1));
    t.texte();
    t.links(Pt::new(3., 5.));
    assert_eq!((raeume(&t, 4), raeume(&t, 2)), (2, 2));
    // Nach einem Fehlklick nimmt man zurück und wählt weiter.
    t.p.history(false);
    assert_eq!((raeume(&t, 4), t.p.einheiten.wahl_fuer()), (3, Some(2)));
    assert!(t.p.switch_floor(0));
    t.texte();

    // Nach Esc gilt wieder die normale Auswahl.
    t.taste(Key::Escape, false);
    assert!(t.p.einheiten.wahl_fuer().is_none());
    t.links(west);
    assert_eq!(raeume(&t, 2), 1);
    t.links(wand);
    assert!(t.p.sel.is_some());
    assert!(t.p.doc == doc, "Die Zeichnung bleibt");
}

#[test]
fn farbiger_plan_fuer_blaetter_im_fenster_schalten() {
    let mut t = tisch(pruefhaus::haus().unwrap());
    t.p.einheiten.zeigen(0, None);
    t.anker("Letzte Änderung");
    t.waehle("Auch auf Planblatt und PDF");
    assert!(t.p.book.einheiten.auf_blatt && !t.p.book.einheiten.verborgen);
}
