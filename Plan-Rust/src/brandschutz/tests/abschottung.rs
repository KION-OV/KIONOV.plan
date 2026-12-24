//! BRA-04 · Abnahme Abschottungen am Prüfhaus aus BRA-01. Nur synthetische
//! Werte. Bericht: Plan-Rust/Test/BRA-04/Abschottungen.md
use super::*;
use crate::brandschutz::abschottung::{stellen, verwaist, Durchbruch, Mangel, Stelle, Vorgang};
use crate::brandschutz::luecken::passt;
use crate::brandschutz::tisch::Tisch;
use crate::brandschutz::{formen, Brandschutz};
use eframe::egui::Key;
use std::collections::BTreeSet;

/// Abschnitte West und Ost, Leitung quer durch Wand 5 bei y 5,00 und z 1,50.
fn plan() -> Box<Plan> {
    let mut p = haus();
    anlegen(&mut p, "West", &[(0, A)]);
    anlegen(&mut p, "Ost", &[(0, B)]);
    leitung(&mut p);
    p
}
fn leitung(p: &mut Plan) {
    let mut book = p.book.clone();
    crate::netze::sample_crossing(&mut book, 0, Pt::new(3., 5.), Pt::new(5., 5.), 1.5).unwrap();
    p.book = book;
}
/// Durchbruchsanfrage der Koordination, wie sie im Projekt gespeichert ist:
/// Leitung 60 × 40 mm, je Seite 40 mm Trasse und 60 mm Abstand.
fn anfrage(p: &mut Plan) {
    let s = durchgaenge(p).remove(0);
    let link: u32 = s.durchgang.leitung[2..].parse().unwrap();
    let mut netz = serde_json::to_value(&p.book.network).unwrap();
    netz["inquiries"] = serde_json::json!([{
        "link": link,
        "object": p.book.identity.key("item/5"),
        "label": "Prüfdurchbruch",
        "p": { "x": 4.0, "y": 5.0 },
        "z": 1.5,
        "size": [260.0, 240.0],
        "depth": 0.2,
        "tray_mm": 40.0,
        "part_mm": 60.0
    }]);
    p.book.network = serde_json::from_value(netz).unwrap();
}
fn durchgaenge(p: &Plan) -> Vec<Stelle> {
    stellen(&p.doc, &p.book, &ableiten(&p.doc, &p.book))
}
fn eine(p: &Plan) -> Stelle {
    let mut s = durchgaenge(p);
    assert_eq!(s.len(), 1, "{s:?}");
    s.remove(0)
}
fn tu(p: &mut Plan, vorgang: Vorgang) {
    Auftrag::Abschottung { vorgang }.ausfuehren(p).unwrap();
}
fn minuten(m: f64) -> Wert {
    Wert {
        minuten: m,
        klasse: String::new(),
        quelle: "Synthetischer Nachweis".into(),
        stand: "Fassung A".into(),
    }
}
fn nachweis(p: &mut Plan, m: f64) {
    let wert = minuten(m);
    tu(p, Vorgang::Nachweisen { schott: 1, wert });
}
fn pruefen(p: &mut Plan) {
    tu(
        p,
        Vorgang::Pruefen {
            schott: 1,
            person: "Muster Fachperson".into(),
            datum: "2026-12-24".into(),
            vermerk: String::new(),
        },
    );
}
fn fordern(p: &mut Plan, m: f64) {
    Auftrag::Belegen {
        bauteil: eine(p).durchgang.bauteil,
        art: Belegart::Anforderung,
        wert: minuten(m),
    }
    .ausfuehren(p)
    .unwrap();
}
/// Alles vorhanden: Durchbruch, Anforderung, Abschottung und Nachweis 90.
fn belegt() -> Box<Plan> {
    let mut p = plan();
    anfrage(&mut p);
    fordern(&mut p, 90.);
    let stellen = [eine(&p).durchgang.key].into();
    let bezeichnung = "Schott West".into();
    tu(
        &mut p,
        Vorgang::Anlegen {
            bezeichnung,
            stellen,
        },
    );
    nachweis(&mut p, 90.);
    p
}

/// Abnahme: Jede fehlende Angabe wird einzeln genannt, bis die Stelle belegt
/// und fachlich geprüft ist.
#[test]
fn abnahme_jede_stelle_mit_durchfuehrung_und_fachpruefung() {
    let mut p = plan();
    let s = eine(&p);
    assert_eq!(
        s.maengel,
        [
            Mangel::DurchbruchFehlt,
            Mangel::AnforderungFehlt,
            Mangel::AbschottungFehlt
        ]
    );
    assert!(!s.abweichend());
    nah(s.durchgang.ort.x, 4., "Ort x");
    nah(s.durchgang.z, 1.5, "Ort z");
    nah(s.durchgang.mass[0], 0.06, "Leitungsbreite");
    // Ohne Abschottung bleibt das Rechenmodell aus BRA-01 unverändert.
    let a = stand(&p);
    assert!(!a.rechenstand.ergebnisse.contains_key("abschottungen"));

    anfrage(&mut p);
    let Durchbruch::Anfrage([b, h]) = eine(&p).durchbruch else {
        panic!("Durchbruch nicht gefunden");
    };
    nah(b, 0.26, "0,06 + 2 × 0,10");
    nah(h, 0.24, "0,04 + 2 × 0,10");
    let mut p = belegt();
    assert_eq!(eine(&p).maengel, [Mangel::PruefungFehlt]);
    pruefen(&mut p);
    let s = eine(&p);
    assert!(s.maengel.is_empty(), "{:?}", s.maengel);
    assert_eq!(s.status(), "belegt und fachlich geprüft");
    let a = stand(&p);
    for (name, soll) in [
        ("stellen", 1.),
        ("ohne_abschottung", 0.),
        ("nachweis_kleiner", 0.),
        ("offen", 0.),
    ] {
        nah(a.wert(&format!("abschottungen.{name}")), soll, name);
    }
    let lauf = a.rechenstand.ergebnisse["abschottungen"].gueltig().unwrap();
    assert!(reproduziere(lauf, VERFAHREN).unwrap().is_empty());
}

/// Grenzfall: 90 zu 90 Minuten deckt die Anforderung, 89 nicht. Eine eigene
/// Anforderung an der Leitung geht der Wand vor.
#[test]
fn grenzfall_gleiche_minuten_und_anforderung_der_leitung() {
    let mut p = belegt();
    pruefen(&mut p);
    nachweis(&mut p, 89.);
    let s = eine(&p);
    assert_eq!(
        s.maengel,
        [Mangel::Minuten(89., 90.), Mangel::PruefungVeraltet]
    );
    assert!(s.abweichend());
    assert!(s.status().contains("Nachweis 89 min, gefordert 90 min"));
    nah(
        stand(&p).wert("abschottungen.nachweis_kleiner"),
        1.,
        "Abweichung",
    );
    Auftrag::Belegen {
        bauteil: s.durchgang.key,
        art: Belegart::Anforderung,
        wert: minuten(60.),
    }
    .ausfuehren(&mut p)
    .unwrap();
    assert_eq!(eine(&p).maengel, [Mangel::PruefungVeraltet]);
}

/// Nach einer Modelländerung gelten Durchbruch und Fachprüfung nicht weiter.
/// Eine entfernte Leitung hinterlässt einen Hinweis.
#[test]
fn modellaenderung_macht_pruefung_ungueltig() {
    let mut p = belegt();
    pruefen(&mut p);
    let vorher = stand(&p).eingaberevision;
    p.doc.items.iter_mut().find(|w| w.id == 5).unwrap().thick = 0.3;
    assert_eq!(
        eine(&p).maengel,
        [Mangel::DurchbruchFehlt, Mangel::PruefungVeraltet]
    );
    assert_ne!(stand(&p).eingaberevision, vorher);

    p.book.network = Default::default();
    let s = durchgaenge(&p);
    assert!(s.is_empty());
    let h = verwaist(&p.book, &s);
    assert!(h.len() == 1 && h[0].contains("nicht mehr"), "{h:?}");
    let pruefung = Vorgang::Pruefen {
        schott: 1,
        person: "Muster Fachperson".into(),
        datum: "2026-12-24".into(),
        vermerk: String::new(),
    };
    let e = Auftrag::Abschottung { vorgang: pruefung }.ausfuehren(&mut p);
    assert!(e.unwrap_err().contains("berichtigen"));
}

/// Deckenöffnung 0,40 × 0,30 m als vorhandener Durchbruch. Gegenprobe: Der
/// Kanal wird von Hand gegen die Ränder gehalten.
#[test]
fn deckenoeffnung_zaehlt_als_durchbruch() {
    let loch = formen::aus(&rechteck(7.8, 3.85, 8.2, 4.15));
    let mitte = Pt::new(8., 4.);
    for (ort, mass, soll) in [
        (mitte, [0.4, 0.3], true),
        // Hochkant gedreht passt derselbe Kanal ebenfalls.
        (mitte, [0.3, 0.4], true),
        (mitte, [0.41, 0.3], false),
        (mitte, [0.3, 0.3], true),
        (mitte, [0.31, 0.31], false),
        // 0,10 m aus der Mitte bleiben zum Rand 0,05 m.
        (Pt::new(8., 4.1), [0.1, 0.1], true),
        (Pt::new(8., 4.1), [0.12, 0.12], false),
        (Pt::new(9., 4.), [0.01, 0.01], false),
    ] {
        assert_eq!(passt(&loch, ort, mass), soll, "{ort:?} {mass:?}");
    }

    let mut p = haus();
    let h = p.book.house.as_ref().unwrap();
    let typ = decke::deckentyp(decke::werkzeug::STANDARDTYP).unwrap();
    decke::Auftrag::Anlegen {
        ebene: 1,
        typ: typ.id.clone(),
        kontur: decke::werkzeug::ausrichten(h.levels[1].plate.outline.clone()),
        unterkante: h.z(1) - typ.dicke(),
    }
    .ausfuehren(&mut p)
    .unwrap();
    let id = *p.book.decken.liste.keys().next().unwrap();
    decke::Auftrag::Oeffnung {
        decke: id,
        oeffnung: decke::Oeffnung {
            id: 0,
            name: "Steigzone".into(),
            kontur: rechteck(7.8, 3.85, 8.2, 4.15),
            schichten: None,
        },
    }
    .ausfuehren(&mut p)
    .unwrap();
    anlegen(&mut p, "Unten", &[(0, B)]);
    anlegen(&mut p, "Oben", &[(1, B)]);
    let mut g = ableiten(&p.doc, &p.book);
    let steig = |tag: &str, x: f64, mass: [f64; 2]| Strecke {
        tag: tag.into(),
        system: "Probe".into(),
        mass,
        von: (Pt::new(x, 4.), 1.),
        bis: (Pt::new(x, 4.), 5.),
    };
    let strecken = [
        steig("S-90", 8., [0.4, 0.3]),
        steig("S-91", 8., [0.5, 0.3]),
        steig("S-92", 7., [0.1, 0.1]),
    ];
    let d = durchdringungen(&p.book, &strecken, &mut g);
    // Nur die Leitung neben der Öffnung zählt weiter als Durchdringung.
    assert_eq!(d.len(), 1);
    assert_eq!((d[0].leitung.as_str(), d[0].nummer), ("S-92", 1));
    g.durchdringungen = Some(d);
    let s = stellen(&p.doc, &p.book, &g);
    let art: Vec<_> = s
        .iter()
        .map(|s| (s.durchgang.leitung.as_str(), &s.durchbruch))
        .collect();
    assert_eq!(art.len(), 3, "{art:?}");
    assert_eq!(art[0], ("S-92", &Durchbruch::Fehlt));
    assert!(matches!(art[1], ("S-90", Durchbruch::Deckenoeffnung(n)) if n.contains("Steigzone")));
    assert!(matches!(art[2], ("S-91", Durchbruch::ZuKlein(_))));
    assert!(s[2].abweichend());
}

/// Zwei Leitungen in einer Abschottung, Wechsel, Fehleingaben, Rücknahme,
/// JSON, Speichern und alte Projekte.
#[test]
fn auftraege_json_und_alte_projekte() {
    let mut p = plan();
    let alt = p.book.brandschutz.clone();
    let text = serde_json::to_string(&alt).unwrap();
    assert!(!text.contains("schotts"));
    assert_eq!(serde_json::from_str::<Brandschutz>(&text).unwrap(), alt);

    let mut book = p.book.clone();
    crate::netze::sample_crossing(&mut book, 0, Pt::new(3., 4.6), Pt::new(5., 4.6), 1.5).unwrap();
    p.book = book;
    let keys: Vec<String> = durchgaenge(&p)
        .into_iter()
        .map(|s| s.durchgang.key)
        .collect();
    assert_eq!(keys.len(), 2);
    let anlegen = Auftrag::Abschottung {
        vorgang: Vorgang::Anlegen {
            bezeichnung: "Kombischott".into(),
            stellen: keys.iter().cloned().collect(),
        },
    };
    p.brandschutz_json(&serde_json::to_string(&anlegen).unwrap())
        .unwrap();
    let eins = p.book.brandschutz.clone();
    p.history(false);
    assert_eq!(p.book.brandschutz, alt);
    p.history(true);
    assert_eq!(p.book.brandschutz, eins);
    tu(
        &mut p,
        Vorgang::Anlegen {
            bezeichnung: "Einzelschott".into(),
            stellen: [keys[1].clone()].into(),
        },
    );
    let s = &p.book.brandschutz.schotts;
    assert_eq!(s[&1].stellen, BTreeSet::from([keys[0].clone()]));
    assert_eq!(s[&2].stellen, BTreeSet::from([keys[1].clone()]));

    let vorher = p.book.brandschutz.clone();
    for falsch in [
        Vorgang::Anlegen {
            bezeichnung: "Leer".into(),
            stellen: BTreeSet::new(),
        },
        Vorgang::Anlegen {
            bezeichnung: " ".into(),
            stellen: [keys[0].clone()].into(),
        },
        Vorgang::Zuordnen {
            schott: 1,
            stellen: ["leitung/S-99/fehlt".to_string()].into(),
        },
        Vorgang::Nachweisen {
            schott: 9,
            wert: minuten(90.),
        },
        Vorgang::Nachweisen {
            schott: 1,
            wert: Wert {
                quelle: String::new(),
                ..minuten(90.)
            },
        },
        // Ohne Nachweis gibt es nichts zu prüfen.
        Vorgang::Pruefen {
            schott: 1,
            person: "Muster Fachperson".into(),
            datum: "2026-12-24".into(),
            vermerk: String::new(),
        },
    ] {
        let a = Auftrag::Abschottung { vorgang: falsch };
        assert!(a.ausfuehren(&mut p).is_err(), "{a:?}");
        assert_eq!(p.book.brandschutz, vorher);
    }
    nachweis(&mut p, 90.);
    let agent = r#"{"auftrag":"abschottung","vorgang":{"art":"pruefen","schott":1,"person":"Agent","datum":"2026-12-24"}}"#;
    assert!(p
        .brandschutz_json(agent)
        .unwrap_err()
        .contains("Fachperson"));
    pruefen(&mut p);

    // Nach dem Laden ist die Fachprüfung weiter aktuell.
    let path = std::env::temp_dir().join(format!("{}.kplan", crate::ausgabe::uid()));
    crate::modellkern::save(&path, &p.doc, &p.book, None).unwrap();
    let geladen = crate::modellkern::load(&path);
    std::fs::remove_file(path).unwrap();
    let (doc, book) = geladen.map(|g| (g.0, g.1)).unwrap();
    assert_eq!(book.brandschutz, p.book.brandschutz);
    let s = stellen(&doc, &book, &ableiten(&doc, &book));
    assert!(!s[0].maengel.contains(&Mangel::PruefungVeraltet));
    assert!(!s[0].maengel.contains(&Mangel::PruefungFehlt));
}

/// Mit echten Klicks: Stelle anhaken, Abschottung anlegen, Nachweis und
/// Fachprüfung eintragen, letzten Schritt zurücknehmen.
#[test]
fn bedienung_abschottung_anlegen_und_pruefen() {
    let mut t = Tisch::neu(|c| {
        let mut p = Box::new(Plan::new(c));
        p.load_project(zeichnung(), Book::default(), "BRA-04 Bedientest");
        anlegen(&mut p, "West", &[(0, A)]);
        anlegen(&mut p, "Ost", &[(0, B)]);
        leitung(&mut p);
        p
    });
    t.p.run_entry_action(crate::einstieg::Action::FireSections);
    t.klick("Abschottungen");
    t.anker("Leitungen durch Abschnittsgrenzen");
    t.rollen("offen: Durchbruch fehlt im Modell");
    // Der Grund steht auch an der Stelle im Grundriss.
    assert!(t.sieht("D1 Durchbruch fehlt im Modell +2"));
    t.klick("durch Wand #5");
    t.tippen("Bezeichnung der Abschottung", "Schott West");
    t.waehle("Abschottung anlegen");
    assert_eq!(t.p.book.brandschutz.schotts[&1].bezeichnung, "Schott West");
    t.rollen("Nachweis der Abschottung fehlt");
    t.tippen("Zahl aus dem Beleg", "90");
    t.tippen("Dokument oder Prüfzeugnis", "Synthetischer Nachweis");
    t.tippen("Ausgabe, Revision oder Datum", "Fassung A");
    t.waehle("Nachweis eintragen");
    assert_eq!(
        t.p.book.brandschutz.schotts[&1].nachweis,
        Some(minuten(90.))
    );
    t.tippen("Name der Fachperson", "Muster Fachperson");
    t.tippen("JJJJ-MM-TT", "2026-12-24");
    t.waehle("Fachprüfung eintragen");
    t.rollen("Fachprüfung: Muster Fachperson · 2026-12-24");
    t.taste(Key::Z, true);
    assert!(t.p.book.brandschutz.schotts[&1].pruefung.is_none());
}
