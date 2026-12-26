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

/// Texte auf der Zeichenfläche. Der Projektbrowser links davon nennt dieselben
/// Geschosse und Höhen. Hinter dem Bereich liegen oben und rechts noch die
/// verdeckte Kopfzeile und die Geschossliste der Architektur. Sie zählen nicht mit.
fn im_schema(t: &mut Tisch, breite: f32, text: &str) -> Vec<eframe::egui::Pos2> {
    let knopf = t.orte("Einpassen")[0];
    let (links, oben) = (knopf.x - 100., knopf.y + 20.);
    // Spalte neben der Zeichnung mit 400 Punkten und Rand.
    let rechts = breite - 436.;
    let mut orte = t.orte(text);
    orte.retain(|q| q.x > links && q.x < rechts && q.y > oben);
    orte
}

/// Beim seitlichen Rollen bleiben Name und Höhe der Geschosse stehen.
#[test]
fn geschosse_bleiben_beim_rollen_am_linken_rand() {
    for groesse in [GROSS, Vec2::new(1280., 720.), Vec2::new(1024., 700.)] {
        let mut t = tisch(groesse, haus_mit_angaben());
        let vorher = im_schema(&mut t, groesse.x, "+3,330 m");
        assert_eq!(vorher.len(), 1, "{groesse:?} {vorher:?}");
        assert!(t.sieht("1 · Hausanschluss"), "{groesse:?}");
        assert!(!t.sieht("28 · WC EG"), "{groesse:?}");
        t.p.strangschema_zeigen(54);
        assert!(t.sieht("28 · WC EG"), "{groesse:?}");
        assert!(!t.sieht("1 · Hausanschluss"), "{groesse:?}");
        for text in ["1. OG", "EG", "±0,000 m"] {
            let orte = im_schema(&mut t, groesse.x, text);
            assert_eq!(orte.len(), 1, "{groesse:?} {text} {orte:?}");
        }
        let nachher = im_schema(&mut t, groesse.x, "+3,330 m");
        assert_eq!(nachher.len(), 1, "{groesse:?} {nachher:?}");
        let weg = nachher[0] - vorher[0];
        assert!(weg.x.abs() < 20. && weg.y.abs() < 1., "{groesse:?} {weg:?}");
        // Ein Klick auf die Leiste wählt nichts, was darunter liegt.
        let wahl = t.p.strangschema.wahl;
        klick_auf(&mut t, nachher[0]);
        assert_eq!(t.p.strangschema.wahl, wahl, "{groesse:?}");
    }
}

/// „Einpassen“ zeigt das ganze Schema, „Lesbar“ stellt die Größe zurück.
#[test]
fn einpassen_zeigt_alle_straenge() {
    let mut t = tisch(GROSS, haus_mit_angaben());
    assert!(!t.sieht("S-1"));
    t.klick("Einpassen");
    for text in ["K-A", "PWC 01.1", "PWH 02.1", "S-1", "1. OG", "EG", "1. UG"] {
        let orte = im_schema(&mut t, GROSS.x, text);
        assert_eq!(orte.len(), 1, "{text} {orte:?}");
    }
    t.klick("Lesbar");
    assert!(t.sieht("K-A") && !t.sieht("S-1"));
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
