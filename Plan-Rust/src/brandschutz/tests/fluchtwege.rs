//! BRA-03 · Abnahme Fluchtwege am Prüfhaus der Wegsuche. Nur synthetische
//! Grenzwerte. Bericht: Plan-Rust/Test/BRA-03/Fluchtwege.md
use crate::app::Plan;
use crate::brandschutz::fluchtrechnung::{schritt, VERFAHREN};
use crate::brandschutz::fluchtwege::{fluchtstand, Fluchtstand, Groesse, Vorgang, Wegbefund};
use crate::brandschutz::tisch::Tisch;
use crate::brandschutz::{Auftrag, Brandschutz};
use crate::detail::Book;
use crate::kern::Kind;
use crate::rechnung::reproduziere;
use crate::wegsuche::grenzwert::Urteil;
use crate::wegsuche::tests::{angabe, haus_mit_treppe, nah, profil_waehlen, zeichnung};
use eframe::egui::{Context, Key};

fn plan() -> Box<Plan> {
    let mut book = Book::default();
    profil_waehlen(&mut book, "1");
    let mut p = Box::new(Plan::new(&Context::default()));
    p.load_project(zeichnung(), book, "BRA-03 Prüfhaus");
    p
}
fn tu(p: &mut Plan, vorgang: Vorgang) {
    Auftrag::Fluchtweg { vorgang }.ausfuehren(p).unwrap();
}
fn ausgang(p: &mut Plan, tuer: u32) {
    let name = String::new();
    tu(p, Vorgang::AusgangSetzen { tuer, name });
}
fn grenze(p: &mut Plan, groesse: Groesse, wert: f64) {
    let angabe = angabe(wert);
    tu(p, Vorgang::GrenzwertSetzen { groesse, angabe });
}
fn stand(p: &Plan) -> Fluchtstand {
    fluchtstand(&p.doc, &p.book).unwrap()
}
/// Befund des Raums, dessen Mitte links oder rechts von x = 4 liegt.
fn raum(s: &Fluchtstand, links: bool) -> &Wegbefund {
    s.befunde
        .iter()
        .find(|b| b.ebene == 0 && (b.mitte.x < 4.) == links)
        .unwrap()
}

/// Handrechnung: A geht geradeaus zu Tür 21, √(3,9² + 4,4²). Der zweite Weg
/// führt um die Laibung von Tür 11 zu Tür 22, 1,9 + 0,2 + √(5,9² + 0,5²).
#[test]
fn abnahme_gesperrter_ausgang_und_zweite_route() {
    let mut p = plan();
    ausgang(&mut p, 21);
    ausgang(&mut p, 22);
    let s = stand(&p);
    assert_eq!(s.ausgaenge.len(), 2);
    let a = raum(&s, true);
    let erster = a.erster.as_ref().unwrap();
    nah(erster.laenge, 3.9_f64.hypot(4.4), "1. Weg aus A");
    assert_eq!(erster.tueren, [21]);
    let z = a.zweiter.as_ref().unwrap();
    nah(z.weg.laenge, 2.1 + 5.9_f64.hypot(0.5), "2. Weg aus A");
    assert_eq!(z.weg.tueren, [11, 22]);
    assert!(z.gemeinsam.is_empty());
    assert_eq!(s.ausgaenge[z.weg.ziel].titel, "Ausgang Tür #22");
    // Dieselbe Länge steht nachrechenbar im Rechenstand.
    let name = schritt(&a.key, false);
    nah(
        s.rechnung.wert(&format!("{name}.laenge")).unwrap(),
        erster.laenge,
        "Rechenstand",
    );
    let lauf = s.rechnung.ergebnisse[&name].gueltig().unwrap();
    assert!(reproduziere(lauf, VERFAHREN).unwrap().is_empty());

    // Ausgang 21 gesperrt: Er verschwindet aus dem Netz, der frühere zweite
    // Weg wird der erste und einen weiteren gibt es nicht.
    let grund = "Baustelle".to_string();
    tu(&mut p, Vorgang::TuerSperren { tuer: 21, grund });
    let s = stand(&p);
    assert_eq!(s.ausgaenge.len(), 1);
    assert!(s
        .hinweise
        .iter()
        .any(|h| h.contains("Tür #21") && h.contains("gesperrt")));
    let a = raum(&s, true);
    let erster = a.erster.as_ref().unwrap();
    assert_eq!(erster.tueren, [11, 22]);
    // Entfernteste Ecke ist jetzt oben links: √(3,8² + 2,9²) + √(6,1² + 1,5²).
    nah(
        erster.laenge,
        3.8_f64.hypot(2.9) + 6.1_f64.hypot(1.5),
        "nach der Sperre",
    );
    assert!(a.zweiter.is_none());
    grenze(&mut p, Groesse::Zweitweg, 50.);
    let s = stand(&p);
    assert!(matches!(raum(&s, true).zweitlaenge, Urteil::Abweichung(_)));
    // Ein Schritt zurück nimmt den Grenzwert weg, ein zweiter die Sperre.
    p.history(false);
    p.history(false);
    assert_eq!(stand(&p).ausgaenge.len(), 2);
}

#[test]
fn grenzfall_weglaenge_und_fehlende_vorgabe() {
    let mut p = plan();
    // Ohne Ausgang gibt es keinen Befund und kein Ergebnis.
    assert!(stand(&p).befunde.is_empty());
    ausgang(&mut p, 21);
    let laenge = 3.9_f64.hypot(4.4);
    assert!(matches!(raum(&stand(&p), true).laenge, Urteil::Offen(_)));
    grenze(&mut p, Groesse::Weglaenge, laenge);
    assert_eq!(raum(&stand(&p), true).laenge, Urteil::Eingehalten);
    grenze(&mut p, Groesse::Weglaenge, laenge - 0.001);
    assert!(matches!(
        raum(&stand(&p), true).laenge,
        Urteil::Abweichung(_)
    ));
    // Andere Fassung des Regelprofils gewählt: wieder offen.
    profil_waehlen(&mut p.book, "2");
    let s = stand(&p);
    let u = &raum(&s, true).laenge;
    assert!(u.text().contains("nicht gewählt"), "{}", u.text());
}

/// Tür 11 ist als Rohbauöffnung 1,00 m breit. Das reicht nicht als Nachweis
/// der lichten Breite. Mit Ausstattung zählt das lichte Maß.
#[test]
fn breite_unterscheidet_rohbau_und_licht() {
    let mut p = plan();
    ausgang(&mut p, 21);
    grenze(&mut p, Groesse::Breite, 1.);
    let s = stand(&p);
    let u = &raum(&s, true).breite;
    assert!(
        u.text().contains("lichte Breite fehlt an Tür #21"),
        "{}",
        u.text()
    );
    grenze(&mut p, Groesse::Breite, 1.01);
    let s = stand(&p);
    let a = raum(&s, true);
    assert!(matches!(a.breite, Urteil::Abweichung(_)));
    assert_eq!(a.zu_schmal.as_ref().unwrap().tuer, Some(21));
    assert!(a.erster.is_some(), "Der zu schmale Weg bleibt sichtbar");
    // Mit Haustür: lichtes Maß kleiner als das Rohbaumaß.
    let bauart = "tuer_haus".to_string();
    crate::oeffnung::Auftrag::Bauart { id: 21, bauart }
        .ausfuehren(&mut p)
        .unwrap();
    let licht = stand(&p).netz.tuer(21).unwrap().licht.unwrap();
    assert!(licht < 1. && licht > 0.5);
    grenze(&mut p, Groesse::Breite, licht);
    assert_eq!(raum(&stand(&p), true).breite, Urteil::Eingehalten);
    grenze(&mut p, Groesse::Breite, licht + 0.001);
    let s = stand(&p);
    let e = raum(&s, true).zu_schmal.clone().unwrap();
    assert!(!e.roh);
    nah(e.breite, licht, "lichtes Maß");
}

#[test]
fn gesicherter_bereich_ist_ziel_und_braucht_selbst_einen_ausgang() {
    let mut p = plan();
    let s = crate::brandschutz::raeume(&p.doc, &p.book);
    let west = s.iter().find(|r| r.mitte.x < 4.).unwrap().key.clone();
    let vorgang = Vorgang::BereichSichern { raum: west };
    tu(&mut p, vorgang);
    let s = stand(&p);
    // Aus B bis zur Mitte von Tür 11: Ecke unten rechts, √(5,9² + 3,4²).
    let b = raum(&s, false);
    let w = b.erster.as_ref().unwrap();
    nah(w.laenge, 5.9_f64.hypot(3.4), "bis zum gesicherten Bereich");
    assert!(s.ausgaenge[w.ziel].gesichert);
    assert!(s.befunde.iter().all(|b| b.mitte.x > 4.));
    assert!(s
        .hinweise
        .iter()
        .any(|h| h.contains("kein Weg zu einem Ausgang ins Freie")));
    ausgang(&mut p, 21);
    assert!(stand(&p).hinweise.is_empty());
}

#[test]
fn obergeschoss_geht_ueber_die_treppe() {
    let (doc, book) = haus_mit_treppe();
    let mut p = Box::new(Plan::new(&Context::default()));
    p.load_project(doc, book, "BRA-03 zwei Geschosse");
    ausgang(&mut p, 21);
    ausgang(&mut p, 22);
    let s = stand(&p);
    let oben: Vec<&Wegbefund> = s.befunde.iter().filter(|b| b.ebene == 1).collect();
    assert_eq!(oben.len(), 2);
    for b in oben {
        let w = b.erster.as_ref().unwrap();
        assert_eq!(w.verbindungen().len(), 1);
        // Die einzige Treppe gehört zu beiden Wegen und muss genannt werden.
        let z = b.zweiter.as_ref().unwrap();
        assert!(z.gemeinsam.iter().any(|g| g.starts_with("Treppe")));
    }
}

#[test]
fn modellaenderung_veraltet_den_weg() {
    let mut p = plan();
    ausgang(&mut p, 21);
    let vorher = p.fluchtwege_stand().unwrap();
    nah(
        raum(&vorher, true).erster.as_ref().unwrap().laenge,
        3.9_f64.hypot(4.4),
        "vorher",
    );
    // Tür 21 um 1 m nach unten: neue Mitte y = 2,5.
    let mut doc = p.doc.clone();
    for t in doc.items.iter_mut().filter(|i| i.id == 21) {
        t.a.y += 1.;
        t.b.y += 1.;
    }
    let book = p.book.clone();
    p.try_commit_all(doc, book, false).unwrap();
    let neu = p.fluchtwege_stand().unwrap();
    nah(
        raum(&neu, true).erster.as_ref().unwrap().laenge,
        3.9_f64.hypot(3.4),
        "nachher",
    );
    // Tür gelöscht: Der Ausgang wird als fehlend gemeldet, kein Weg bleibt.
    let mut doc = p.doc.clone();
    doc.items.retain(|i| i.id != 21 || i.kind != Kind::Door);
    let book = p.book.clone();
    p.try_commit_all(doc, book, false).unwrap();
    let s = p.fluchtwege_stand().unwrap();
    assert!(s.befunde.is_empty());
    assert!(s.hinweise.iter().any(|h| h.contains("fehlt im Modell")));
}

#[test]
fn auftrag_als_json_und_alte_projekte() {
    let mut p = plan();
    // Ein Projekt ohne Fluchtwege schreibt das Feld nicht.
    let alt = serde_json::to_value(&p.book).unwrap();
    assert!(alt.get("brandschutz").is_none());
    assert!(serde_json::to_value(Brandschutz::default())
        .unwrap()
        .get("fluchtwege")
        .is_none());
    p.brandschutz_json(
        r#"{"auftrag":"fluchtweg","vorgang":{"art":"ausgang_setzen","tuer":21,"name":"West"}}"#,
    )
    .unwrap();
    assert_eq!(p.book.brandschutz.fluchtwege.ausgaenge[&21], "West");
    let text = serde_json::to_string(&p.book.brandschutz).unwrap();
    let neu: Brandschutz = serde_json::from_str(&text).unwrap();
    assert_eq!(neu, p.book.brandschutz);
    // Innentür, unbekannte Tür und Wiederholung ändern nichts.
    let vorher = p.book.brandschutz.clone();
    for (json, grund) in [
        (
            r#"{"auftrag":"fluchtweg","vorgang":{"art":"ausgang_setzen","tuer":11}}"#,
            "nicht ins Freie",
        ),
        (
            r#"{"auftrag":"fluchtweg","vorgang":{"art":"tuer_sperren","tuer":99}}"#,
            "gibt es nicht",
        ),
        (
            r#"{"auftrag":"fluchtweg","vorgang":{"art":"ausgang_setzen","tuer":21,"name":"West"}}"#,
            "ändert nichts",
        ),
    ] {
        let e = p.brandschutz_json(json).unwrap_err();
        assert!(e.contains(grund), "{e}");
    }
    assert_eq!(p.book.brandschutz, vorher);
}

/// Der Weg mit echten Klicks: Ausgang wählen, Raum lesen, Grenzwert
/// eintragen, Ausgang sperren und mit Strg+Z zurücknehmen.
#[test]
fn bedienung_ausgang_grenzwert_und_sperre() {
    let mut t = Tisch::neu(|c| {
        let mut book = Book::default();
        profil_waehlen(&mut book, "1");
        let mut p = Box::new(Plan::new(c));
        p.load_project(zeichnung(), book, "BRA-03 Bedientest");
        p
    });
    t.p.run_entry_action(crate::einstieg::Action::FireSections);
    t.klick("Fluchtwege");
    t.anker("Noch kein Ausgang.");
    t.waehle("Ausgang #21");
    assert!(t.p.book.brandschutz.fluchtwege.ausgaenge.contains_key(&21));
    // Zuerst der Raum mit dem kürzeren Weg, dann steht der Weg im Plan.
    t.rollen("5,88 m · offen");
    t.klick("5,88 m · offen");
    t.rollen("1. Weg 5,88 m bis Ausgang Tür #21");
    assert!(t.sieht("1. Weg 5,88 m"));
    t.tippen("Zahl aus dem Regelwerk", "5,5");
    t.tippen("Dokument und Abschnitt", "Synthetisches Konzept");
    t.tippen("Ausgabe oder Datum", "Fassung A");
    t.waehle("Grenzwert eintragen");
    let g = &t.p.book.brandschutz.fluchtwege.grenzwerte[&Groesse::Weglaenge];
    assert_eq!((g.wert, g.profil.as_str()), (5.5, "muster-wege"));
    t.rollen("Abweichung: 5,88 m, höchstens 5,50 m");
    t.waehle("gesperrt #21");
    t.rollen("ist gesperrt und zählt nicht");
    t.taste(Key::Z, true);
    assert!(t.p.book.brandschutz.fluchtwege.gesperrt.is_empty());
}
