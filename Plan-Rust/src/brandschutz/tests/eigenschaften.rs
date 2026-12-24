//! BRA-02 · Abnahme Bauteileigenschaften am Prüfhaus. Nur synthetische
//! Klassen und Quellen. Bericht: Plan-Rust/Test/BRA-02/Bauteileigenschaften.md
use super::*;
use crate::brandschutz::eigenschaften::{
    vergleiche, Befund, Grund, Inhalt, Merkmal, Merkmalsangabe, Merkmalswert, Status,
};
use crate::brandschutz::tisch::Tisch;

const SOLL: Belegart = Belegart::Anforderung;
const IST: Belegart = Belegart::Vorhanden;

fn merkmal(inhalt: Inhalt) -> Merkmalswert {
    Merkmalswert {
        inhalt,
        quelle: "Synthetisches Konzept".into(),
        stand: "Fassung A".into(),
    }
}
fn klasse(k: &str) -> Inhalt {
    Inhalt::Klasse(k.into())
}
fn bauteil(p: &Plan, art: &str, id: u32) -> String {
    format!("{art}/{}", p.book.identity.part("item", id))
}
fn setzen(p: &mut Plan, key: &str, m: Merkmal, art: Belegart, inhalt: Inhalt) {
    Auftrag::EigenschaftBelegen {
        bauteil: key.into(),
        merkmal: m,
        art,
        wert: merkmal(inhalt),
    }
    .ausfuehren(p)
    .unwrap();
}
fn befund<'a>(a: &'a Auswertung, key: &str) -> &'a Befund {
    a.befunde.iter().find(|b| b.bauteil.key == key).unwrap()
}
fn status(a: &Auswertung, key: &str, m: Merkmal) -> Status {
    let b = befund(a, key);
    b.zeilen
        .iter()
        .find(|z| z.merkmal == Some(m))
        .unwrap()
        .status
}
fn zaehler(a: &Auswertung) -> [f64; 5] {
    [
        "anzahl",
        "belegt",
        "nicht_gefordert",
        "abweichend",
        "ungeklaert",
    ]
    .map(|n| {
        a.rechenstand
            .wert(&format!("eigenschaften_2_3.{n}"))
            .unwrap()
    })
}

/// Unabhängige Gegenprobe: die vollständige Entscheidungstafel aus dem
/// Bericht, ohne das Verfahren zu benutzen.
#[test]
fn entscheidungstafel() {
    let (k, l) = (klasse("Muster 1"), klasse("Muster 2"));
    let (ja, nein) = (Inhalt::Ja, Inhalt::Nein);
    let tafel = [
        (None, None, Status::Offen(Grund::Beides)),
        (None, Some(&ja), Status::Offen(Grund::Anforderung)),
        (None, Some(&nein), Status::Offen(Grund::Anforderung)),
        (Some(&ja), None, Status::Offen(Grund::Nachweis)),
        (Some(&k), None, Status::Offen(Grund::Nachweis)),
        (Some(&nein), None, Status::NichtGefordert),
        (Some(&nein), Some(&nein), Status::NichtGefordert),
        (Some(&nein), Some(&ja), Status::NichtGefordert),
        (Some(&ja), Some(&ja), Status::Deckt),
        (Some(&ja), Some(&nein), Status::Abweichung),
        (Some(&k), Some(&k), Status::Deckt),
        (Some(&k), Some(&l), Status::Offen(Grund::Klasse)),
    ];
    for (soll, ist, erwartet) in tafel {
        let a = Merkmalsangabe {
            anforderung: soll.cloned().map(merkmal),
            vorhanden: ist.cloned().map(merkmal),
        };
        assert_eq!(vergleiche(Some(&a)), erwartet, "{soll:?} | {ist:?}");
        // Ohne vollständigen Beleg ist ein Bauteil nie gedeckt.
        if ist.is_none() {
            assert_ne!(vergleiche(Some(&a)), Status::Deckt);
        }
    }
    assert_eq!(vergleiche(None), Status::Offen(Grund::Beides));
    // Kein Statustext behauptet, etwas sei erfüllt oder zulässig.
    for (_, _, s) in tafel {
        assert!(!s.titel().contains("erfüllt") && !s.titel().contains("zulässig"));
    }
}

/// Handrechnung für BA 2 | BA 3 unten: Wand 6 und Wand 7 haben je ein
/// Merkmal, Tür 12 hat drei. Zusammen fünf.
#[test]
fn abnahme_grenze_mit_fuenf_eigenschaften() {
    let mut p = abnahme();
    let (w6, w7, t12) = (
        bauteil(&p, "wand", 6),
        bauteil(&p, "wand", 7),
        bauteil(&p, "oeffnung", 12),
    );
    let leer = stand(&p);
    assert!(leer.rechenstand.wert("eigenschaften_2_3.anzahl").is_none());
    let b = leer
        .befunde
        .iter()
        .filter(|b| b.bauteil.paar == [BA2, BA3])
        .collect::<Vec<_>>();
    assert_eq!(b.len(), 3);
    assert_eq!(b.iter().map(|b| b.zeilen.len()).sum::<usize>(), 3 + 5);
    assert!(b.iter().all(|b| b.offen() == b.zeilen.len()));

    use Merkmal::{Baustoff, Rauchschutz, Selbstschluss};
    // Wand 6: zwei Klassen ohne bekannte Rangfolge, bleibt ungeklärt.
    setzen(&mut p, &w6, Baustoff, SOLL, klasse("Muster 1"));
    setzen(&mut p, &w6, Baustoff, IST, klasse("Muster 2"));
    // Wand 7: dieselbe Klasse in anderer Schreibweise.
    setzen(&mut p, &w7, Baustoff, SOLL, klasse("Muster 1"));
    setzen(&mut p, &w7, Baustoff, IST, klasse("muster1"));
    // Tür 12: nicht gefordert, gedeckt und abweichend.
    setzen(&mut p, &t12, Baustoff, SOLL, Inhalt::Nein);
    setzen(&mut p, &t12, Rauchschutz, SOLL, Inhalt::Ja);
    setzen(&mut p, &t12, Rauchschutz, IST, Inhalt::Ja);
    setzen(&mut p, &t12, Selbstschluss, SOLL, Inhalt::Ja);
    setzen(&mut p, &t12, Selbstschluss, IST, Inhalt::Nein);
    let a = stand(&p);
    assert_eq!(zaehler(&a), [5., 2., 1., 1., 1.]);
    assert_eq!(status(&a, &w6, Baustoff), Status::Offen(Grund::Klasse));
    assert_eq!(status(&a, &w7, Baustoff), Status::Deckt);
    assert_eq!(status(&a, &t12, Baustoff), Status::NichtGefordert);
    assert_eq!(status(&a, &t12, Rauchschutz), Status::Deckt);
    assert_eq!(status(&a, &t12, Selbstschluss), Status::Abweichung);

    // Der Befund nennt die Stelle: Tür 12 von x 4,6 bis 5,4 auf y 2.
    let t = befund(&a, &t12);
    assert_eq!(t.ebene, 0);
    nah(t.ort.x, 5., "Tür x");
    nah(t.ort.y, 2., "Tür y");
    let text = t.anzeige(&p.book);
    assert!(text.contains("Selbstschluss: Nachweis weicht ab"), "{text}");
    assert!(text.contains("x 5,00 y 2,00"), "{text}");

    // Quelle und Klasse stehen im Lauf, der Lauf ist wiederholbar.
    let lauf = a.rechenstand.ergebnisse["eigenschaften_2_3"]
        .gueltig()
        .unwrap();
    assert!(lauf.eingaben.iter().any(|(_, e)| e.herkunft.objekt == w7
        && e.herkunft.stand == "Synthetisches Konzept · Fassung A · muster1"));
    assert!(reproduziere(lauf, VERFAHREN).unwrap().is_empty());
    for w in &lauf.warnungen {
        assert!(!w.contains("zulässig") && !w.contains("erfüllt"), "{w}");
    }
}

/// Grenzfall Feuerwiderstand: gleich viele Minuten decken die Anforderung,
/// eine Minute weniger nicht. Ein Wert allein bleibt offen.
#[test]
fn grenzfall_gleiche_minuten() {
    let mut p = abnahme();
    let w7 = bauteil(&p, "wand", 7);
    let mut minuten = |art, minuten| {
        Auftrag::Belegen {
            bauteil: w7.clone(),
            art,
            wert: Wert {
                minuten,
                klasse: String::new(),
                quelle: "Synthetisches Konzept".into(),
                stand: "Fassung A".into(),
            },
        }
        .ausfuehren(&mut p)
        .unwrap();
        befund(&stand(&p), &w7).zeilen[0].status
    };
    assert_eq!(minuten(SOLL, 60.), Status::Offen(Grund::Nachweis));
    assert_eq!(minuten(IST, 60.), Status::Deckt);
    assert_eq!(minuten(IST, 59.), Status::Abweichung);
}

/// Eine geänderte Angabe entwertet nur den Vergleich ihres Seitenpaars.
#[test]
fn aenderung_macht_nur_den_vergleich_veraltet() {
    let mut p = abnahme();
    let w7 = bauteil(&p, "wand", 7);
    setzen(&mut p, &w7, Merkmal::Baustoff, SOLL, klasse("Muster 1"));
    let eins = stand(&p);
    setzen(&mut p, &w7, Merkmal::Baustoff, IST, klasse("Muster 1"));
    let zwei = auswerten(&p.doc, &p.book, Some(eins.rechenstand.clone())).unwrap();
    let nur: BTreeSet<String> = ["eigenschaften_2_3".to_string()].into();
    assert_eq!(zwei.neu, nur);
    assert_ne!(zwei.eingaberevision, eins.eingaberevision);
    // Andere Klasse auf beiden Seiten: gleiches Ergebnis, aber neuer Lauf.
    setzen(&mut p, &w7, Merkmal::Baustoff, SOLL, klasse("Muster 3"));
    setzen(&mut p, &w7, Merkmal::Baustoff, IST, klasse("Muster 3"));
    let drei = auswerten(&p.doc, &p.book, Some(zwei.rechenstand.clone())).unwrap();
    assert_eq!(drei.neu, nur);
    assert_eq!(zaehler(&drei), zaehler(&zwei));
    // Verschwindet die Wand aus der Grenze, bleibt der Beleg als Hinweis.
    Auftrag::Entfernen { abschnitt: 3 }
        .ausfuehren(&mut p)
        .unwrap();
    Auftrag::Entfernen { abschnitt: 2 }
        .ausfuehren(&mut p)
        .unwrap();
    let vier = stand(&p);
    if !vier.befunde.iter().any(|b| b.bauteil.key == w7) {
        assert!(vier.grenzen.hinweise.iter().any(|h| h.contains(&w7)));
    }
    assert!(p.book.brandschutz.eigenschaften.contains_key(&w7));
}

/// Falsche Angaben ändern nichts. Rücknahme, JSON, Datei und alte Projekte.
#[test]
fn eingaben_ruecknahme_datei_und_alter_bestand() {
    let mut p = abnahme();
    let (w7, t12) = (bauteil(&p, "wand", 7), bauteil(&p, "oeffnung", 12));
    let vorher = p.book.brandschutz.clone();
    let mit = |bauteil: &str, merkmal, art, wert| Auftrag::EigenschaftBelegen {
        bauteil: bauteil.into(),
        merkmal,
        art,
        wert,
    };
    let ohne_quelle = Merkmalswert {
        quelle: " ".into(),
        ..merkmal(Inhalt::Ja)
    };
    for falsch in [
        mit(&t12, Merkmal::Rauchschutz, IST, ohne_quelle),
        mit(&t12, Merkmal::Rauchschutz, IST, merkmal(klasse("Muster"))),
        mit(&t12, Merkmal::Baustoff, IST, merkmal(Inhalt::Ja)),
        mit(&t12, Merkmal::Baustoff, IST, merkmal(klasse(" "))),
        // Eine Wand hat keinen Selbstschluss.
        mit(&w7, Merkmal::Selbstschluss, SOLL, merkmal(Inhalt::Ja)),
        mit("wand/fremd", Merkmal::Baustoff, SOLL, merkmal(klasse("A"))),
        Auftrag::EigenschaftEntfernen {
            bauteil: t12.clone(),
            merkmal: Merkmal::Rauchschutz,
            art: IST,
        },
    ] {
        assert!(falsch.ausfuehren(&mut p).is_err(), "{falsch:?}");
        assert_eq!(p.book.brandschutz, vorher);
    }

    let a = mit(&t12, Merkmal::Rauchschutz, IST, merkmal(Inhalt::Ja));
    let json = serde_json::to_string(&a).unwrap();
    assert_eq!(Auftrag::aus_json(&json).unwrap(), a);
    let v = a.vorschau(&p.doc, &p.book).unwrap();
    assert_eq!(p.book.brandschutz, vorher, "die Vorschau ändert nichts");
    let offen = |k: &[super::super::auftrag::Kennzahl]| {
        k.iter()
            .find(|k| k.titel == "Eigenschaften offen")
            .unwrap()
            .wert
    };
    // Der Nachweis ohne Anforderung schließt die Eigenschaft nicht.
    assert_eq!(offen(&v.vorher), offen(&v.nachher));
    p.brandschutz_json(&json).unwrap();
    let nachher = p.book.brandschutz.clone();
    p.history(false);
    assert_eq!(p.book.brandschutz, vorher);
    p.history(true);
    assert_eq!(p.book.brandschutz, nachher);

    let path = std::env::temp_dir().join(format!("{}.kplan", crate::ausgabe::uid()));
    crate::modellkern::save(&path, &p.doc, &p.book, None).unwrap();
    let geladen = crate::modellkern::load(&path);
    std::fs::remove_file(path).unwrap();
    assert_eq!(geladen.unwrap().1.brandschutz, nachher);

    Auftrag::EigenschaftEntfernen {
        bauteil: t12,
        merkmal: Merkmal::Rauchschutz,
        art: IST,
    }
    .ausfuehren(&mut p)
    .unwrap();
    assert_eq!(p.book.brandschutz, vorher);
    // Ein Projekt nach BRA-01 liest sich unverändert und schreibt nichts Neues.
    let alt = serde_json::to_string(&vorher).unwrap();
    assert!(!alt.contains("eigenschaften"));
    assert_eq!(serde_json::from_str::<Brandschutz>(&alt).unwrap(), vorher);
}

/// Der Weg mit echten Klicks: Tür wählen, Anforderung eintragen, Vorschau
/// prüfen, übernehmen und zurücknehmen.
#[test]
fn bedienung_eigenschaft_belegen() {
    let mut t = Tisch::neu(|c| {
        let mut p = Box::new(Plan::new(c));
        p.load_project(zeichnung(), Book::default(), "BRA-02 Bedientest");
        anlegen(&mut p, "West", &[(0, A)]);
        anlegen(&mut p, "Ost", &[(0, B)]);
        p
    });
    let tuer = bauteil(&t.p, "oeffnung", 11);
    t.p.run_entry_action(crate::einstieg::Action::FireSections);
    t.anker("In Grundriss und Schnitt zeigen");
    t.rollen("Tür #11");
    t.klick("Tür #11");
    t.rollen("Selbstschluss: offen, Anforderung und Nachweis fehlen");
    t.waehle("Selbstschluss");
    // Ohne Auswahl gibt es keinen Knopf zum Prüfen.
    t.rollen("„gefordert“ oder „nicht gefordert“ wählen.");
    assert!(!t.sieht("Eigenschaft prüfen"));
    t.waehle("gefordert");
    t.tippen("Dokument oder Prüfzeugnis", "Synthetisches Konzept");
    t.tippen("Ausgabe, Revision oder Datum", "Fassung A");
    t.waehle("Eigenschaft prüfen");
    assert!(t.p.book.brandschutz.eigenschaften.is_empty(), "Vorschau");
    t.waehle("Übernehmen");
    let soll = Merkmalsangabe {
        anforderung: Some(merkmal(Inhalt::Ja)),
        vorhanden: None,
    };
    assert_eq!(
        t.p.book.brandschutz.eigenschaften[&tuer][&Merkmal::Selbstschluss],
        soll
    );
    t.rollen("Selbstschluss: offen, Nachweis fehlt");
    t.p.history(false);
    assert!(t.p.book.brandschutz.eigenschaften.is_empty());
}
