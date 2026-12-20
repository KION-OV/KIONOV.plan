use super::*;

fn summe(w: &Werte) -> R<Ausgabe> {
    let a = w.get("a", "m")?;
    let b = w.get("b", "m")?;
    let mut out = Ausgabe::default();
    out.wert("laenge", a + b).zwischenwert("a", a, "m");
    if a + b > 10. {
        out.warnung("Länge über 10 m.");
    }
    Ok(out)
}
fn flaeche(w: &Werte) -> R<Ausgabe> {
    let l = w.get("s1.laenge", "m")?;
    let h = w.get("c", "m")?;
    let mut out = Ausgabe::default();
    out.wert("flaeche", l * h);
    Ok(out)
}
fn hoehe(w: &Werte) -> R<Ausgabe> {
    let mut out = Ausgabe::default();
    out.wert("doppelt", 2. * w.get("c", "m")?);
    Ok(out)
}
const VERFAHREN: &[Verfahren] = &[
    Verfahren {
        name: "Summe",
        version: 1,
        rechne: summe,
    },
    Verfahren {
        name: "Fläche",
        version: 1,
        rechne: flaeche,
    },
    Verfahren {
        name: "Höhe",
        version: 1,
        rechne: hoehe,
    },
];

fn modell(a: f64, c: f64) -> Rechenmodell {
    let mut m = Rechenmodell {
        fachmodell: Some(Herkunft {
            objekt: "Synthetisch".into(),
            stand: "R1".into(),
        }),
        ..Default::default()
    };
    m.eingabe("a", Eingabe::neu(Art::Geometrie, a, "m", "item/1", "g1"));
    m.eingabe(
        "b",
        Eingabe::neu(Art::Geometrie, 2., "m", "item/2", "g1").mit_material("AW01", "1"),
    );
    m.eingabe(
        "c",
        Eingabe::neu(Art::Randbedingung, c, "m", "Eingaben", "1.0"),
    );
    let regel = ("Synthetische Prüfregel", "2026-12");
    m.schritt(
        "s1",
        ("Summe", 1),
        regel,
        vec!["a".into(), "b".into()],
        &[("laenge", "m")],
    );
    m.schritt(
        "s2",
        ("Fläche", 1),
        regel,
        vec!["s1.laenge".into(), "c".into()],
        &[("flaeche", "m²")],
    );
    m.schritt(
        "s3",
        ("Höhe", 1),
        regel,
        vec!["c".into()],
        &[("doppelt", "m")],
    );
    m
}
fn gerechnet(a: f64, c: f64) -> Rechenstand {
    let mut s = Rechenstand::default();
    s.uebernehme(modell(a, c)).unwrap();
    assert_eq!(s.rechne(VERFAHREN).unwrap(), ["s1", "s3", "s2"]);
    s
}
fn menge(v: &[&str]) -> BTreeSet<String> {
    v.iter().map(|s| s.to_string()).collect()
}

#[test]
fn eingabe_aendern_invalidiert_nur_abhaengige_ergebnisse() {
    let mut s = gerechnet(1., 3.);
    assert_eq!(s.wert("s2.flaeche"), Some(9.));
    let s3 = s.ergebnisse["s3"].lauf.clone();
    // a betrifft s1 direkt und s2 über s1. s3 hängt nur an c.
    assert_eq!(s.uebernehme(modell(4., 3.)).unwrap(), menge(&["s1", "s2"]));
    assert_eq!(
        s.zustand("s1"),
        Some(&Zustand::Veraltet {
            ursachen: vec!["a".into()]
        })
    );
    assert_eq!(
        s.zustand("s2"),
        Some(&Zustand::Veraltet {
            ursachen: vec!["s1".into()]
        })
    );
    assert_eq!(s.zustand("s3"), Some(&Zustand::Gueltig));
    assert_eq!(s.wert("s2.flaeche"), None);
    assert_eq!(s.wert("s3.doppelt"), Some(6.));
    // Nur die veralteten Schritte werden gerechnet, s3 bleibt derselbe Lauf.
    assert_eq!(s.rechne(VERFAHREN).unwrap(), ["s1", "s2"]);
    assert_eq!(s.wert("s2.flaeche"), Some(18.));
    assert_eq!(s.ergebnisse["s3"].lauf, s3);
    // Nur c ändert sich: s2 und s3, nicht s1.
    assert_eq!(s.uebernehme(modell(4., 5.)).unwrap(), menge(&["s2", "s3"]));
    assert_eq!(s.zustand("s1"), Some(&Zustand::Gueltig));
    // Eine reine Herkunftsänderung gilt ebenfalls als neue Eingabe.
    let mut m = modell(4., 5.);
    m.eingaben.get_mut("b").unwrap().herkunft.stand = "g2".into();
    assert_eq!(s.uebernehme(m).unwrap(), menge(&["s1", "s2"]));
    assert!(matches!(s.zustand("s3"), Some(Zustand::Veraltet { .. })));
    // Unverändertes Modell: nichts wird ungültig.
    let mut t = gerechnet(1., 3.);
    assert!(t.uebernehme(modell(1., 3.)).unwrap().is_empty());
    assert!(t.rechne(VERFAHREN).unwrap().is_empty());
}

#[test]
fn methodenwechsel_invalidiert_den_schritt_und_seine_folgen() {
    let mut s = gerechnet(1., 3.);
    let mut m = modell(1., 3.);
    m.schritte.get_mut("s1").unwrap().regel.stand = "2027-01".into();
    assert_eq!(s.uebernehme(m).unwrap(), menge(&["s1", "s2"]));
    let Some(Zustand::Veraltet { ursachen }) = s.zustand("s1") else {
        panic!()
    };
    assert_eq!(ursachen, &["Schritt s1"]);
    // Eine nicht registrierte Methodenversion führt zu einem Fehler je Schritt.
    let mut m = modell(1., 3.);
    m.schritte.get_mut("s1").unwrap().methode.version = 2;
    s.uebernehme(m).unwrap();
    s.rechne(VERFAHREN).unwrap();
    assert!(matches!(s.zustand("s1"), Some(Zustand::Fehler { .. })));
    let Some(Zustand::Fehler { meldung }) = s.zustand("s2") else {
        panic!()
    };
    assert!(meldung.contains("Vorstufe s1"));
    assert_eq!(s.zustand("s3"), Some(&Zustand::Gueltig));
}

#[test]
fn historisches_ergebnis_bleibt_reproduzierbar() {
    let mut s = gerechnet(1., 3.);
    let alt = s.ergebnisse["s2"].lauf.clone().unwrap();
    assert_eq!(alt.programmversion, PROGRAMMVERSION);
    assert_eq!(alt.eingaben["s1.laenge"].art, Art::Zwischenergebnis);
    assert_eq!(
        alt.eingaben["s1.laenge"].herkunft.stand,
        s.ergebnisse["s1"].lauf.as_ref().unwrap().id
    );
    s.uebernehme(modell(9., 3.)).unwrap();
    s.rechne(VERFAHREN).unwrap();
    let neu = s.ergebnisse["s2"].lauf.clone().unwrap();
    assert_ne!(alt.eingabe_hash, neu.eingabe_hash);
    // Der alte Lauf liegt im Archiv und wiederholt sich bitgleich aus seinen Eingaben.
    let archiviert = s.archiv.iter().find(|l| l.id == alt.id).unwrap();
    assert!(reproduziere(archiviert, VERFAHREN).unwrap().is_empty());
    // Auch nach Speichern und Laden.
    let text = serde_json::to_string(&s).unwrap();
    let geladen: Rechenstand = serde_json::from_str(&text).unwrap();
    geladen.pruefe().unwrap();
    assert_eq!(geladen, s);
    let wieder = geladen.archiv.iter().find(|l| l.id == alt.id).unwrap();
    assert!(reproduziere(wieder, VERFAHREN).unwrap().is_empty());
    // Vergleich zeigt genau die geänderte Eingabe und das abhängige Ergebnis.
    let v = vergleiche(&alt, &neu);
    let felder: Vec<_> = v.iter().map(|a| a.feld.as_str()).collect();
    assert_eq!(felder, ["Eingabe s1.laenge", "Ergebnis flaeche"]);
    assert_eq!(v[1].vorher.split(' ').next(), Some("9.0"));
    // Warnung wird mitgeführt.
    assert_eq!(
        s.ergebnisse["s1"].lauf.as_ref().unwrap().warnungen,
        ["Länge über 10 m."]
    );
}

#[test]
fn manipuliertes_protokoll_und_fremde_programmversion_werden_erkannt() {
    let s = gerechnet(1., 3.);
    let mut l = s.ergebnisse["s2"].lauf.clone().unwrap();
    l.werte.get_mut("flaeche").unwrap().0 = 9.5;
    assert!(l.pruefe().is_err());
    assert!(reproduziere(&l, VERFAHREN).is_err());
    let mut alt = s.ergebnisse["s2"].lauf.clone().unwrap();
    alt.programmversion = "KIONOV.plan 0.9.8".into();
    alt.id = pruefsumme(&(
        &alt.schritt,
        &alt.eingabe_hash,
        &alt.programmversion,
        &alt.werte,
        &alt.zwischenwerte,
        &alt.warnungen,
    ));
    let v = reproduziere(&alt, VERFAHREN).unwrap();
    assert_eq!(v.len(), 1);
    assert_eq!(v[0].feld, "Programmversion");
}

#[test]
fn freigabe_nur_durch_person_und_nur_fuer_gueltige_ergebnisse() {
    let mut s = gerechnet(1., 3.);
    let agent = Akteur::Agent {
        name: "Lokaler Agent".into(),
    };
    let person = Akteur::Person {
        name: "Prüfperson A".into(),
    };
    assert!(s.freigeben("s2", &agent, "2026-12-17", "").is_err());
    assert!(!s.ergebnisse["s2"].freigegeben());
    assert!(s
        .freigeben("s2", &Akteur::Person { name: " ".into() }, "2026-12-17", "")
        .is_err());
    assert!(s.freigeben("s2", &person, "17.12.2026", "").is_err());
    s.freigeben("s2", &person, "2026-12-17", "Entwurf geprüft")
        .unwrap();
    assert!(s.ergebnisse["s2"].freigegeben());
    let id = s.ergebnisse["s2"].lauf.as_ref().unwrap().id.clone();
    assert!(s.archiv.iter().any(|l| l.id == id && l.freigabe.is_some()));
    // Änderung: Freigabe gilt nicht mehr, ein veraltetes Ergebnis ist nicht freigebbar.
    s.uebernehme(modell(2., 3.)).unwrap();
    assert!(!s.ergebnisse["s2"].freigegeben());
    assert!(s.freigeben("s2", &person, "2026-12-17", "").is_err());
    s.rechne(VERFAHREN).unwrap();
    assert!(!s.ergebnisse["s2"].freigegeben());
    // Rücknahme auf den alten Stand: derselbe Lauf mit seiner Freigabe gilt wieder.
    s.uebernehme(modell(1., 3.)).unwrap();
    s.rechne(VERFAHREN).unwrap();
    assert!(s.ergebnisse["s2"].freigegeben());
    assert_eq!(s.ergebnisse["s2"].lauf.as_ref().unwrap().id, id);
}

#[test]
fn einheiten_bezuege_und_zyklen_werden_geprueft() {
    let mut m = modell(1., 3.);
    m.eingaben.get_mut("c").unwrap().einheit = "Meter".into();
    assert!(m.pruefe().is_err());
    let mut m = modell(1., 3.);
    m.eingaben.get_mut("c").unwrap().einheit = "mm".into();
    let mut s = Rechenstand::default();
    s.uebernehme(m).unwrap();
    s.rechne(VERFAHREN).unwrap();
    let Some(Zustand::Fehler { meldung }) = s.zustand("s3") else {
        panic!()
    };
    assert!(meldung.contains("in m erwartet"));
    let mut m = modell(1., 3.);
    m.schritte
        .get_mut("s1")
        .unwrap()
        .eingaben
        .push("s2.flaeche".into());
    assert!(m.pruefe().unwrap_err().contains("zyklisch"));
    let mut m = modell(1., 3.);
    m.schritte
        .get_mut("s2")
        .unwrap()
        .eingaben
        .push("s1.unbekannt".into());
    assert!(m.pruefe().is_err());
    let mut m = modell(1., 3.);
    m.eingaben.get_mut("a").unwrap().wert = f64::NAN;
    assert!(Rechenstand::default().uebernehme(m).is_err());
}
