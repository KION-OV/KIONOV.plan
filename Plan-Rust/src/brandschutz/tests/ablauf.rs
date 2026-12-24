//! Neuberechnung, Belege, Durchdringungen, Aufträge und Speichern am
//! Prüfhaus der Abnahme.
use super::*;

/// Eine Wand unter der Decke hinterlässt eine verortete Lücke.
#[test]
fn niedrige_wand_und_gezielte_neuberechnung() {
    let p = abnahme();
    let vorher = stand(&p);
    let mut doc = p.doc.clone();
    doc.items.iter_mut().find(|i| i.id == 5).unwrap().height = 2.5;
    let a = auswerten(&doc, &p.book, Some(vorher.rechenstand.clone())).unwrap();
    // Wand 5 unten grenzt 4 m an BA 2 und 2 m an den Schacht.
    nah(wert(&a, [BA1, BA2], "wand_luecke"), 4. * 0.5, "Lücke 1|2");
    nah(wert(&a, [BA1, BA3], "wand_luecke"), 2. * 0.5, "Lücke 1|3");
    assert_eq!(a.grenzen.luecken.len(), 2);
    assert!(a
        .grenzen
        .luecken
        .iter()
        .all(|l| l.art == Lueckenart::UeberWand && l.ebene == 0));
    let l = a
        .grenzen
        .luecken
        .iter()
        .find(|l| l.paar == [BA1, BA2])
        .unwrap();
    nah(l.ort.y, 4., "Mitte des Wandstücks");
    nah(l.z, 2.75, "Höhe der Lücke");
    // Nur die beiden betroffenen Paare und die Summe rechnen neu.
    let soll = [
        "belege_1_2",
        "belege_1_3",
        "gesamt",
        "grenze_1_2",
        "grenze_1_3",
    ];
    assert_eq!(a.neu, schritte(&soll));
    assert_ne!(a.eingaberevision, vorher.eingaberevision);
}

fn schritte(namen: &[&str]) -> BTreeSet<String> {
    namen.iter().map(|s| s.to_string()).collect()
}
fn beleg(minuten: f64) -> Wert {
    Wert {
        minuten,
        klasse: String::new(),
        quelle: "Synthetische Annahme".into(),
        stand: "2026-12-23".into(),
    }
}

/// Unbekanntes bleibt ungeklärt. Belegte Werte werden nur verglichen.
#[test]
fn belege_bleiben_nachvollziehbar_und_sonst_ungeklaert() {
    let mut p = abnahme();
    let leer = stand(&p);
    let gb = |a: &Auswertung, n: &str| a.rechenstand.wert(&format!("belege_2_3.{n}")).unwrap();
    // Wand 6, Tür 12 und Wand 7 unten.
    assert_eq!((gb(&leer, "anzahl"), gb(&leer, "ungeklaert")), (3., 3.));
    nah(gb(&leer, "flaeche_ungeklaert"), 12., "alles offen");
    let wand7 = format!("wand/{}", p.book.identity.part("item", 7));
    let setzen = |art, minuten| Auftrag::Belegen {
        bauteil: wand7.clone(),
        art,
        wert: beleg(minuten),
    };
    setzen(Belegart::Anforderung, 60.)
        .ausfuehren(&mut p)
        .unwrap();
    let halb = auswerten(&p.doc, &p.book, Some(leer.rechenstand.clone())).unwrap();
    assert_eq!(
        gb(&halb, "ungeklaert"),
        3.,
        "eine Angabe allein genügt nicht"
    );
    setzen(Belegart::Vorhanden, 30.).ausfuehren(&mut p).unwrap();
    let a = auswerten(&p.doc, &p.book, Some(halb.rechenstand.clone())).unwrap();
    assert_eq!((gb(&a, "belegt"), gb(&a, "ungeklaert")), (1., 2.));
    assert_eq!(gb(&a, "vorhanden_kleiner"), 1.);
    nah(gb(&a, "flaeche_ungeklaert"), 6., "Wand 6 mit Tür 12");
    // Flächen bleiben gültig, nur Belege und Summe rechnen neu.
    let soll = ["belege_2_3", "gesamt"];
    assert_eq!(a.neu, schritte(&soll));
    // Quelle, Einheit und Stand stehen im Lauf. Jeder Lauf ist wiederholbar.
    let lauf = a.rechenstand.ergebnisse["belege_2_3"].gueltig().unwrap();
    let e = lauf
        .eingaben
        .iter()
        .find(|(k, _)| k.ends_with("/vorhanden"))
        .unwrap()
        .1;
    assert_eq!(e.einheit, "min");
    assert_eq!(e.herkunft.objekt, wand7);
    assert_eq!(e.herkunft.stand, "Synthetische Annahme · 2026-12-23");
    a.rechenstand.pruefe().unwrap();
    for r in a.rechenstand.ergebnisse.values() {
        let lauf = r.gueltig().expect("alle Schritte gerechnet");
        assert!(reproduziere(lauf, VERFAHREN).unwrap().is_empty());
        for w in &lauf.warnungen {
            assert!(!w.contains("zulässig") && !w.contains("erfüllt"), "{w}");
        }
    }
    Auftrag::BelegEntfernen {
        bauteil: wand7,
        art: Belegart::Vorhanden,
    }
    .ausfuehren(&mut p)
    .unwrap();
    assert_eq!(gb(&stand(&p), "ungeklaert"), 3.);
}

/// Leitungen durch Wand und Decke der Grenze, nicht durch Türen und nicht
/// innerhalb eines Abschnitts.
#[test]
fn durchdringungen_sind_verortet() {
    let mut p = abnahme();
    let mut book = p.book.clone();
    crate::netze::sample_crossing(&mut book, 0, Pt::new(3., 5.), Pt::new(5., 5.), 1.5).unwrap();
    p.book = book;
    let g = ableiten(&p.doc, &p.book);
    let d = g.durchdringungen.as_ref().unwrap();
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].paar, [BA1, BA2]);
    nah(d[0].ort.x, 4., "Ort x");
    nah(d[0].ort.y, 5., "Ort y");
    nah(d[0].z, 1.5, "Ort z");
    assert!(d[0].key.starts_with("leitung/S-"));
    assert!(g.bauteile(&p.book).iter().any(|b| b.key == d[0].key));

    let strecke = |tag: &str, von: (f64, f64, f64), bis: (f64, f64, f64)| Strecke {
        tag: tag.into(),
        system: "Probe".into(),
        mass: [0.1, 0.1],
        von: (Pt::new(von.0, von.1), von.2),
        bis: (Pt::new(bis.0, bis.1), bis.2),
    };
    let mut g: Grenzen = g;
    let d = durchdringungen(
        &p.book,
        &[
            // Steigstrang durch die Decke zwischen BA 2 und BA 1.
            strecke("S-90", (8., 4., 1.), (8., 4., 5.)),
            // Steigstrang im Schacht und in BA 1.
            strecke("S-91", (5., 1., 1.), (5., 1., 5.)),
            strecke("S-92", (2., 4., 1.), (2., 4., 5.)),
            // Durch die offene Tür 11.
            strecke("S-93", (3., 3.5, 1.), (5., 3.5, 1.)),
        ],
        &mut g,
    );
    assert_eq!(d.len(), 1, "{d:?}");
    assert_eq!((d[0].ebene, d[0].paar), (1, [BA1, BA2]));
    nah(d[0].ort.x, 8., "Steigstrang x");
    assert!(g
        .hinweise
        .iter()
        .any(|h| h.contains("S-93") && h.contains("Tür #11")));
}

/// Räume ohne Zuordnung bleiben sichtbar und fehlende Räume gehen nicht
/// stillschweigend verloren.
#[test]
fn offene_zuordnungen_werden_genannt() {
    let mut p = haus();
    anlegen(&mut p, "", &[(0, A)]);
    let a = stand(&p);
    let ohne = [BA1, Seite::Ohne];
    nah(wert(&a, ohne, "wand_brutto"), 18., "Wand 5 unten");
    nah(wert(&a, ohne, "decke_brutto"), 24., "Decke über A");
    let mut book = p.book.clone();
    book.brandschutz
        .abschnitte
        .get_mut(&1)
        .unwrap()
        .raeume
        .insert("room/0/99/1".into(), "Alter Raum".into());
    book.brandschutz.angaben.insert(
        "wand/verschwunden".into(),
        Angabe {
            anforderung: Some(beleg(30.)),
            vorhanden: None,
        },
    );
    let g = ableiten(&p.doc, &book);
    assert!(g.hinweise.iter().any(|h| h.contains("Alter Raum")));
    assert!(g.hinweise.iter().any(|h| h.contains("wand/verschwunden")));
}

/// Hand und Agent nehmen denselben Weg. Ungültiges ändert nichts, jeder
/// Auftrag ist ein Schritt.
#[test]
fn auftraege_json_ruecknahme_und_ungueltige_eingaben() {
    let mut p = haus();
    let (a, b) = (raum(&p, 0, A.0, A.1), raum(&p, 0, B.0, B.1));
    let eins = Auftrag::Anlegen {
        name: "Eins".into(),
        raeume: vec![a.clone(), b.clone()],
    };
    p.brandschutz_json(&serde_json::to_string(&eins).unwrap())
        .unwrap();
    let mut q = haus();
    eins.ausfuehren(&mut q).unwrap();
    assert_eq!(p.book.brandschutz, q.book.brandschutz);
    // Ein Raum wechselt den Abschnitt und gehört nie zu zweien.
    let vorher = p.book.brandschutz.clone();
    let zwei = Auftrag::Anlegen {
        name: "Zwei".into(),
        raeume: vec![b.clone()],
    };
    zwei.ausfuehren(&mut p).unwrap();
    assert_eq!(p.book.brandschutz.abschnitt_von(&b), Some(2));
    assert_eq!(p.book.brandschutz.abschnitte[&1].raeume.len(), 1);
    let nachher = p.book.brandschutz.clone();
    p.history(false);
    assert_eq!(p.book.brandschutz, vorher);
    p.history(true);
    assert_eq!(p.book.brandschutz, nachher);

    let ohne_quelle = Wert {
        quelle: " ".into(),
        ..beleg(30.)
    };
    let wand5 = format!("wand/{}", p.book.identity.part("item", 5));
    for falsch in [
        Auftrag::Zuordnen {
            abschnitt: 9,
            raeume: vec![a.clone()],
        },
        Auftrag::Zuordnen {
            abschnitt: 1,
            raeume: vec!["room/0/99/1".into()],
        },
        Auftrag::Loesen {
            raeume: vec!["room/0/99/1".into()],
        },
        Auftrag::Belegen {
            bauteil: wand5.clone(),
            art: Belegart::Vorhanden,
            wert: ohne_quelle,
        },
        Auftrag::Belegen {
            bauteil: wand5,
            art: Belegart::Vorhanden,
            wert: beleg(f64::NAN),
        },
        Auftrag::Belegen {
            bauteil: "wand/unbekannt".into(),
            art: Belegart::Anforderung,
            wert: beleg(30.),
        },
        Auftrag::Anzeigen { sichtbar: true },
    ] {
        assert!(falsch.ausfuehren(&mut p).is_err(), "{falsch:?}");
        assert_eq!(p.book.brandschutz, nachher);
    }
    assert!(p
        .brandschutz_json(r#"{"auftrag":"freigeben","abschnitt":1}"#)
        .is_err());
}

/// Speichern und Laden. Ältere Projekte haben das Feld nicht.
#[test]
fn speichern_laden_und_alter_bestand() {
    let mut p = abnahme();
    let tuer = format!("oeffnung/{}", p.book.identity.part("item", 12));
    Auftrag::Belegen {
        bauteil: tuer,
        art: Belegart::Anforderung,
        wert: beleg(30.),
    }
    .ausfuehren(&mut p)
    .unwrap();
    let path = std::env::temp_dir().join(format!("{}.kplan", crate::ausgabe::uid()));
    crate::modellkern::save(&path, &p.doc, &p.book, None).unwrap();
    let geladen = crate::modellkern::load(&path);
    std::fs::remove_file(path).unwrap();
    let (doc, book, _) = geladen.unwrap();
    assert_eq!(book.brandschutz, p.book.brandschutz);
    // Gleiche Eingaben ergeben dieselbe Eingaberevision.
    let neu = auswerten(&doc, &book, None).unwrap();
    assert_eq!(neu.eingaberevision, stand(&p).eingaberevision);

    let leer = Brandschutz::default();
    assert!(leer.is_empty());
    assert_eq!(serde_json::to_string(&leer).unwrap(), "{}");
    assert_eq!(serde_json::from_str::<Brandschutz>("{}").unwrap(), leer);
    let ohne = serde_json::to_string(&Book::default()).unwrap();
    assert!(!ohne.contains("brandschutz"));
    assert!(ableiten(&doc, &Book::default()).waende.is_empty());
}

/// Auswertung im Programm: unveränderter Stand kommt aus dem Zwischenspeicher.
#[test]
fn auswertung_folgt_dem_modell() {
    let mut p = abnahme();
    let a = p.brandschutz_stand().unwrap();
    let b = p.brandschutz_stand().unwrap();
    assert!(std::sync::Arc::ptr_eq(&a, &b));
    Auftrag::Entfernen { abschnitt: 3 }
        .ausfuehren(&mut p)
        .unwrap();
    let c = p.brandschutz_stand().unwrap();
    assert!(c.grenzen.waende.iter().all(|w| !w.paar.contains(&BA3)));
    assert!(c.rechenstand.wert("abschnitt_3.grundflaeche").is_none());
}
