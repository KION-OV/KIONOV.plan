//! Arbeitsbereich „Strangschema“ mit echten Eingabeereignissen im Fenster.
use super::*;
use crate::einstieg::Action;
use crate::trinkwasser::tests::bedienung::{Tisch, GROSS};
use eframe::egui::{Event, Key, Modifiers, Vec2};

fn tisch(groesse: Vec2, (d, b): (Doc, Book)) -> Tisch {
    let mut t = Tisch::neu(groesse);
    t.p.show_residence(d, b);
    t.p.entry.open = false;
    t.p.konto.ohne_ki();
    t.p.run_entry_action(Action::Strangschema);
    assert!(t.p.strangschema.open);
    t
}
fn quelle(t: &mut Tisch) {
    t.fuelle("etwa Datenblatt", "Synthetischer Prüffall");
    t.fuelle("Stand", "2026-12-26");
}

#[test]
fn befehlssuche_oeffnet_den_bereich() {
    let mut t = Tisch::neu(GROSS);
    let (d, b) = haus();
    t.p.show_residence(d, b);
    t.p.entry.open = false;
    t.bild(vec![], Modifiers::NONE);
    t.taste(Key::K, true);
    t.bild(vec![Event::Text("Strangschema".into())], Modifiers::NONE);
    t.taste(Key::Enter, false);
    assert!(t.p.strangschema.open);
    for text in [
        "Schema",
        "Liste",
        "Kein Stand festgehalten",
        "Stand festhalten",
        "PW 01.1",
    ] {
        assert!(t.sieht(text), "{text}");
    }
    t.taste(Key::Escape, false);
    assert!(!t.p.strangschema.open);
}

/// Vom Klick auf den Strang über die Vorschau bis zur Rücknahme.
#[test]
fn kennzeichen_eingeben_uebernehmen_und_zuruecknehmen() {
    let mut t = tisch(GROSS, haus());
    let vorher = t.p.book.clone();
    t.klick("PW 01.1");
    assert_eq!(t.p.strangschema.wahl, Some(Wahl::Strang(33)));
    // Leeres Textfeld mit dem Namen als Platzhalter unter der Beschriftung.
    let feld = t.orte("Kennzeichen").len();
    assert!(feld >= 2, "{feld}");
    let ort = *t
        .orte("Kennzeichen")
        .iter()
        .max_by(|a, b| a.x.total_cmp(&b.x))
        .unwrap();
    klick_auf(&mut t, ort);
    t.bild(vec![Event::Text("K-A".into())], Modifiers::NONE);
    t.klick("Vormerken");
    assert_eq!(t.p.strangschema.maske.fehler, None);
    // Vorschau: Die Zeichnung zeigt das Kennzeichen, der Plan ist unverändert.
    assert!(t.p.strangschema.pending() && t.p.book == vorher);
    assert!(t.sieht("Vorschau · noch nicht übernommen") && t.sieht("K-A"));
    t.klick("Übernehmen");
    assert!(!t.p.strangschema.pending());
    assert_eq!(
        t.p.book.strangschema.straenge[&33],
        wahl("kennzeichen", "K-A")
    );
    t.taste(Key::Z, true);
    assert_eq!(t.p.book, vorher);
    assert!(t.sieht("PW 01.1"));
}
fn klick_auf(t: &mut Tisch, pos: eframe::egui::Pos2) {
    t.bild(vec![Event::PointerMoved(pos)], Modifiers::NONE);
    for pressed in [true, false] {
        let e = Event::PointerButton {
            pos,
            button: eframe::egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        t.bild(vec![e], Modifiers::NONE);
    }
    t.bild(vec![], Modifiers::NONE);
}

/// Nennweite nur mit Quelle, auf Wunsch für den ganzen Strang.
#[test]
fn nennweite_braucht_eine_quelle_und_gilt_auf_wunsch_im_ganzen_strang() {
    let mut t = tisch(GROSS, haus());
    t.p.strangschema.wahl = Some(Wahl::Strecke(36));
    t.fuelle("offen", "25");
    t.klick("Vormerken");
    assert!(t.p.strangschema.entwurf.is_empty());
    let fehler = t.p.strangschema.maske.fehler.clone().unwrap();
    assert!(fehler.contains("Quelle"), "{fehler}");
    quelle(&mut t);
    t.klick("Für alle Strecken von Strang PW 01.2");
    t.klick("Vormerken");
    let ids: Vec<u32> = t
        .p
        .strangschema
        .entwurf
        .iter()
        .map(|v| match v {
            Vorgang::Nennweite { strecke, angabe } if angabe.wert("dn") == Some(25.) => *strecke,
            v => panic!("{v:?}"),
        })
        .collect();
    assert_eq!(ids, [36, 37, 38]);
    t.klick("Übernehmen");
    assert_eq!(t.p.book.strangschema.strecken.len(), 3);
}

/// Ungesicherte Angaben halten den Bereich offen, bis eine Wahl getroffen ist.
#[test]
fn schliessen_mit_offener_vorschau_fragt_nach() {
    let mut t = tisch(GROSS, haus());
    t.p.strangschema.entwurf = vorgaenge();
    let vorher = t.p.book.clone();
    t.klick("Schließen");
    assert!(t.p.strangschema.open);
    t.klick("Weiter bearbeiten");
    assert!(t.p.strangschema.open && t.p.strangschema.pending());
    t.klick("Schließen");
    t.klick("Verwerfen und schließen");
    assert!(!t.p.strangschema.open && t.p.book == vorher);
}

/// Stand festhalten, Modell ändern, Meldung sehen, neu festhalten.
#[test]
fn veralteter_stand_ist_sofort_sichtbar() {
    let mut t = tisch(GROSS, haus_mit_angaben());
    t.klick("Stand festhalten");
    assert!(t.sieht("Festgehaltener Stand ist aktuell"));
    let (d, mut b) = (t.p.doc.clone(), t.p.book.clone());
    b.network.probe_versetzen(9, 7.4, 0.8, 1.2);
    t.p.try_commit_all(d, b, false).unwrap();
    // Höhe an der Entnahmestelle und an ihrer Leitung samt Länge.
    assert!(t.sieht("Veraltet · 2 Abweichungen zum Modell"));
    assert!(t.sieht("Abweichungen vom festgehaltenen Stand (2)"));
    t.klick("Stand festhalten");
    assert!(t.sieht("Festgehaltener Stand ist aktuell"));
}

#[test]
fn liste_und_sprung_ins_leitungsnetz() {
    let mut t = tisch(GROSS, haus_mit_angaben());
    t.klick("Liste");
    assert!(t.sieht("Entnahmestellen"));
    t.klick("11 · WC EG");
    assert_eq!(t.p.strangschema.wahl, Some(Wahl::Stelle(11)));
    assert!(t.sieht("Strang PWC 01.1"));
    t.klick("Im Leitungsnetz zeigen");
    assert!(!t.p.strangschema.open && t.p.network.open);
}

#[test]
fn projekt_ohne_netz_fuehrt_zu_den_leitungsnetzen() {
    let (d, mut b) = haus();
    b.network = Default::default();
    b.trinkwasser = Default::default();
    let mut t = tisch(GROSS, (d, b));
    assert!(t.sieht("Noch kein Trink- oder Schmutzwassernetz"));
    t.klick("Leitungsnetze öffnen");
    assert!(t.p.network.open && !t.p.strangschema.open);
}

/// Titel, Stand, Hauptaktion und Befunde bleiben auch im kleinen Fenster da.
#[test]
fn kleine_fenster_zeigen_das_wesentliche() {
    for groesse in [
        Vec2::new(1280., 720.),
        Vec2::new(1024., 700.),
        Vec2::new(720., 900.),
    ] {
        let mut t = tisch(groesse, haus_mit_angaben());
        for text in [
            "Strangschema",
            "Schließen",
            "Stand festhalten",
            "K-A",
            "Netze",
        ] {
            assert!(t.sieht(text), "{groesse:?} {text}");
        }
    }
}
