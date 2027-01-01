use super::super::tests::beispiel;
use super::*;

/// Platte 5 × 4 m, 24 cm, C30/37 mit synthetischem Bezug zum Lauf „R“.
fn feld(aendern: impl FnOnce(&mut Feld)) -> Feld {
    let mut f = beispiel();
    f.id = "D-01".into();
    f.netz = vec![Element {
        id: 0,
        punkte: [[0., 0.], [5000., 0.], [0., 4000.]],
    }]
    .into();
    f.herkunft = Some(Herkunft {
        id: "D-01".into(),
        quelle: "P-01".into(),
        modell: "M".into(),
        snapshot: String::new(),
        lauf: "R".into(),
        bericht: String::new(),
        land: f.land.clone(),
        region: f.region.clone(),
        regel: f.grundlage.clone(),
        probe: true,
        geprueft: true,
        stoff: String::new(),
        stand: String::new(),
        kombinationen: Default::default(),
    });
    aendern(&mut f);
    let stand = f.quelle_hash();
    f.herkunft.as_mut().unwrap().stand = stand;
    f
}
fn suche(f: &Feld) -> Flaechenwahl {
    let s = crate::Stand {
        flaechen: vec![f.clone()],
        ..Default::default()
    };
    s.flaeche_suchen("D-01", "R").unwrap().unwrap()
}
fn genuegt(f: &Feld, m: [Matte; 2]) -> bool {
    let mut f = f.clone();
    let dicke = f.dicke_mm;
    einsetzen(&mut f, dicke, m);
    f.details(None)
        .is_ok_and(|e| erfuellt(&e.nachweis).is_ok() && e.weitere_fehler().is_none())
}

/// Handrechnung der Mindestbewehrung aus dem Rissmoment, Stahl mit fyk:
/// M = 2,9 · 240² / 6 = 27,84 kNm/m. Innere Lage d = 240 − 35 − 8 − 4 = 193 mm,
/// dreieckige Druckzone x ≈ 25 mm, z ≈ 185 mm, As ≈ 301 mm²/m.
/// Ø 8 / 150 hat 335 mm²/m, Ø 8 / 175 nur 287 mm²/m. Das bestimmt die oberen
/// Lagen. Unten verlangt der Vergleich für schräge Risse mehr: Er liegt bei
/// 125 mm Abstand bei 1,19 und bei 100 mm bei 0,76.
#[test]
fn kleinste_plattenbewehrung() {
    let f = feld(|_| {});
    let w = suche(&f);
    let n = w.nachher.as_ref().expect("Bewehrung gefunden");
    assert_eq!(n.dicke_mm, 240.);
    assert_eq!(n.stab_mm, [8.; 4]);
    assert_eq!(n.teilung_mm, [100., 100., 150., 150.]);
    assert_eq!(w.vorher.stab_mm, [12.; 4]);
    let m = 2.9 * 1000. * 240f64.powi(2) / 6.;
    let bedarf = m / (185. * 500.);
    assert!((bedarf - 301.).abs() < 1.);
    let [unten, gut, knapp] = [100., 150., 175.].map(|s| Matte { d: 8., s });
    assert!(gut.stahl() > bedarf && knapp.stahl() < bedarf);
    assert!(genuegt(&f, [unten, gut]));
    assert!(!genuegt(&f, [Matte { d: 8., s: 125. }, gut]) && !genuegt(&f, [unten, knapp]));
    assert!(w.ausnutzung.unwrap() <= 1. && w.massgebend.is_some());
    // Nicht geführte Nachweise bleiben offen und werden nicht zur Fußnote.
    for x in [
        "Erfordernis und Nachweis für Durchstanzen",
        "Auflagerstreifen und Durchbiegung",
    ] {
        assert!(w.offen.iter().any(|o| o.starts_with(x)), "{:?}", w.offen);
    }
    assert!(!w.grenzen.is_empty());
    let neu: Auftrag = serde_json::from_value(w.eingabe).unwrap();
    assert_eq!(neu.stab_mm, [8.; 4]);
}

/// Querkraft 170 kN/m ohne Schubbewehrung. Bei 24 cm sind höchstens
/// 0,1 · 2 · (100 · 0,02 · 30)^(1/3) · 201 = 157 kN/m möglich.
#[test]
fn platte_wird_fuer_querkraft_dicker() {
    let f = feld(|f| {
        for l in f.lasten.iter_mut().filter(|l| l.art == "ULS_STR") {
            l.werte[6] = 170.;
        }
    });
    assert!(0.2 * 60f64.cbrt() * 201. < 170.);
    let w = suche(&f);
    let n = w.nachher.expect("Dicke gefunden");
    assert!(n.dicke_mm > 240., "{n:?}");
    assert!(w.ausnutzung.unwrap() <= 1.);
}

#[test]
fn fehlende_angabe_und_fremder_lauf_sperren() {
    let w = suche(&feld(|f| f.betrachter.clear()));
    assert!(w.nachher.is_none() && w.eingabe.is_null());
    assert!(
        w.gruende.iter().any(|x| x.contains("Bearbeitung")),
        "{:?}",
        w.gruende
    );
    let s = crate::Stand {
        flaechen: vec![feld(|_| {})],
        ..Default::default()
    };
    assert!(s.flaeche_suchen("D-01", "R2").unwrap().is_err());
    assert!(s.flaeche_suchen("D-99", "R").is_none());
}

#[test]
fn erneuern_laesst_flaeche_ohne_auszug_beim_alten_lauf() {
    let mut s = crate::Stand {
        flaechen: vec![feld(|_| {})],
        ..Default::default()
    };
    let vorher = s.flaechen.clone();
    let p = crate::Plan::lokal("rebar-local-synthetisch".into());
    // Gleicher Lauf, kein Auszug nötig.
    let (neu, offen) = s.flaechen_erneuern(&p, "R", |_| panic!("unnötiger Auszug"));
    assert!(neu.is_empty() && offen.is_empty() && s.flaechen == vorher);
    let (neu, offen) = s.flaechen_erneuern(&p, "R2", |id| Err(format!("kein Auszug für {id}")));
    assert!(neu.is_empty());
    assert_eq!(offen, ["D-01 · kein Auszug für D-01"]);
    let (neu, offen) = s.flaechen_erneuern(&p, "R2", |_| Ok(b"{}".to_vec()));
    assert!(neu.is_empty());
    assert_eq!(offen.len(), 1);
    assert!(s.flaechen == vorher);
    assert!(s.flaeche_suchen("D-01", "R2").unwrap().is_err());
}

/// Braucht den synthetischen Bericht der Tragwerksprüfung.
#[test]
fn erneuern_uebernimmt_lauf_und_behaelt_bewehrung() {
    let Some(wurzel) = std::env::var_os("REBAR_WANDABGLEICH_ORDNER") else {
        return;
    };
    let dir = Path::new(&wurzel).join("DE");
    let halt = std::sync::atomic::AtomicBool::new(false);
    let p = crate::Plan::oeffnen(&dir.join("Wand.kplan"), &halt).unwrap();
    let bericht = std::fs::read(dir.join("Bericht.json")).unwrap();
    let aktuell = import::lesen(&bericht, &p).unwrap().felder.remove(0);
    let run = aktuell.laufkennung().unwrap().to_owned();
    let mut alt = aktuell.clone();
    alt.herkunft.as_mut().unwrap().lauf = "alt".into();
    alt.dicke_mm -= 20.;
    alt.eingabe.stab_mm = [14.; 4];
    alt.bestaetigt = "bestätigt".into();
    let id = alt.herkunft.as_ref().unwrap().id.clone();
    let mut s = crate::Stand {
        flaechen: vec![alt],
        ..Default::default()
    };
    assert!(s.flaeche_suchen(&id, &run).unwrap().is_err());
    let (erneuert, offen) = s.flaechen_erneuern(&p, &run, |_| Ok(bericht.clone()));
    assert_eq!(erneuert, [id.as_str()]);
    assert!(offen.is_empty(), "{offen:?}");
    let neu = &s.flaechen[0];
    assert_eq!(neu.laufkennung(), Some(run.as_str()));
    assert_eq!(neu.dicke_mm, aktuell.dicke_mm);
    assert_eq!(neu.eingabe.stab_mm, [14.; 4]);
    assert!(neu.bestaetigt.is_empty());
    assert!(s.flaeche_suchen(&id, &run).unwrap().is_ok());
}

fn mit_verzicht() -> Feld {
    let mut f = feld(|f| {
        f.herkunft.as_mut().unwrap().snapshot = "Stand 1".into();
        f.stanzverzicht = Some(ohne_durchstanzen::Angabe {
            grund: "Linienlager auf Wänden, keine Einzelstütze".into(),
            beleg: "Synthetischer Positionsplan".into(),
            ..Default::default()
        });
    });
    f.stanzverzicht_bestaetigen().unwrap();
    f
}
fn stanzen_offen(w: &[String]) -> bool {
    w.iter().any(|x| {
        x.starts_with("Erfordernis und Nachweis für Durchstanzen")
            || x.starts_with("Durchstanzen nicht erforderlich")
    })
}

/// Die Angabe klärt nur diesen Punkt und ändert weder Dicke noch Bewehrung.
#[test]
fn ohne_durchstanzen_mit_beleg_ist_nicht_offen() {
    let ohne = suche(&feld(|_| {}));
    assert!(stanzen_offen(&ohne.offen));
    let mit = suche(&mit_verzicht());
    assert!(!stanzen_offen(&mit.offen), "{:?}", mit.offen);
    assert_eq!(mit.offen.len() + 1, ohne.offen.len());
    assert_eq!(mit.nachher, ohne.nachher);
    assert_eq!(mit.ausnutzung, ohne.ausnutzung);
    assert!(mit
        .quellen
        .iter()
        .any(|x| x.contains("Synthetischer Positionsplan")));
    let mut stand = crate::Stand {
        flaechen: vec![mit_verzicht()],
        ..Default::default()
    };
    stand.lagen_eintragen("D-01", &mit.eingabe).unwrap();
    assert!(matches!(stand.flaechen[0].ohne_durchstanzen(), Some(Ok(_))));
}

#[test]
fn ohne_durchstanzen_gilt_nur_fuer_bestaetigten_bezug() {
    let gut = mit_verzicht();
    let gueltig = |f: &Feld| matches!(f.ohne_durchstanzen(), Some(Ok(_)));
    assert!(gueltig(&gut));
    // Eine Mattenvariante ändert die Art der Auflager nicht.
    let mut f = gut.clone();
    f.dicke_mm += 40.;
    f.eingabe.stab_mm = [14.; 4];
    assert!(gueltig(&f));
    let aendern: [fn(&mut Feld); 8] = [
        |f| f.herkunft.as_mut().unwrap().lauf = "R2".into(),
        |f| f.herkunft.as_mut().unwrap().stand = "andere Lasten".into(),
        |f| f.id = "P-02".into(),
        |f| f.ringe_mm[0][2][0] += 100.,
        |f| f.herkunft.as_mut().unwrap().snapshot = "Stand 2".into(),
        |f| f.stanzverzicht.as_mut().unwrap().grund.push_str(" neu"),
        |f| f.stanzverzicht.as_mut().unwrap().beleg.clear(),
        |f| f.stanzverzicht.as_mut().unwrap().stand.clear(),
    ];
    for (i, a) in aendern.iter().enumerate() {
        let mut f = gut.clone();
        a(&mut f);
        assert!(matches!(f.ohne_durchstanzen(), Some(Err(_))), "Fall {i}");
    }
    // Ohne Beleg keine Bestätigung. Ein angelegter Nachweis hat Vorrang.
    let mut f = gut.clone();
    f.stanzverzicht.as_mut().unwrap().beleg = " ".into();
    assert!(f.stanzverzicht_bestaetigen().is_err());
    let mut f = gut.clone();
    f.durchstanzen = Some(Default::default());
    assert!(f.ohne_durchstanzen().is_none());
}

/// Bestehende Projekte ohne die Angabe behalten ihre Speicherform.
#[test]
fn ohne_durchstanzen_aendert_alte_staende_nicht() {
    let alt = feld(|_| {});
    let json = serde_json::to_value(&alt).unwrap();
    assert!(json.get("stanzverzicht").is_none());
    let gelesen: Feld = serde_json::from_value(json).unwrap();
    assert_eq!(gelesen.stand(), alt.stand());
    let mit = mit_verzicht();
    let mut ohne = mit.clone();
    ohne.stanzverzicht = None;
    assert_ne!(mit.stand(), ohne.stand());
    let mut neu = ohne.clone();
    neu.abgleichen(&mit);
    assert_eq!(neu.stanzverzicht, mit.stanzverzicht);
}

/// STR-18 erkennt den Hinweis am Wortlaut und wertet ihn nur bei Flächen, die
/// der Bemessungslauf selbst erneuert hat, als Grenze. Hier bleibt er offen.
#[test]
fn ungepruefter_lauf_bleibt_offen() {
    let satz = "Der STRUCT-Lauf ist als ungeprüft gekennzeichnet.";
    let hat = |v: &[String]| v.iter().any(|x| x == satz);
    let w = suche(&feld(|f| f.herkunft.as_mut().unwrap().geprueft = false));
    assert!(w.nachher.is_some());
    assert!(hat(&w.offen) && !hat(&w.grenzen));
    assert!(!hat(&suche(&feld(|_| {})).offen));
}

#[test]
fn lagenauftrag_ist_bauteilgebunden_und_uebernimmt_keine_lasten() {
    let mut a = feld(|_| {});
    a.bestaetigt = a.stand();
    let w = suche(&a);
    let mut b = feld(|f| {
        f.id = "D-02".into();
        f.herkunft.as_mut().unwrap().id = "D-02".into();
    });
    b.bestaetigt = b.stand();
    let mut s = crate::Stand {
        flaechen: vec![a.clone(), b.clone()],
        ..Default::default()
    };
    assert!(s.lagenauftrag("D-01", &w.eingabe, Some("R2")).is_err());
    s.flaechen[0].eingabe.stab_mm[0] += 2.;
    assert!(s.lagenauftrag("D-01", &w.eingabe, Some("R")).is_err());
    s.flaechen[0] = a.clone();
    s.flaechen[0].dicke_mm += 20.;
    assert!(s.lagen_eintragen("D-01", &w.eingabe).is_err());
    s.flaechen[0] = a.clone();
    assert!(s.lagen_eintragen("D-02", &w.eingabe).is_err());
    let mut falsch = w.eingabe.clone();
    falsch["lasten"] = serde_json::json!([]);
    assert!(s.lagen_eintragen("D-01", &falsch).is_err());
    assert!(!s.lagenauftrag("D-01", &w.eingabe, Some("R")).unwrap());
    s.lagen_eintragen("D-01", &w.eingabe).unwrap();
    assert!(s.lagenauftrag("D-01", &w.eingabe, None).unwrap());
    assert!(s.lagenauftrag("D-01", &w.eingabe, Some("R")).is_err());
    assert_eq!(s.flaechen[1], b);
    let neu = &s.flaechen[0];
    assert_eq!(neu.quelle_hash(), a.quelle_hash());
    assert!(neu.bestaetigt.is_empty());
    assert_eq!(neu.eingabe.teilung_mm, [100., 100., 150., 150.]);
    let gelesen: crate::Stand = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
    assert_eq!(gelesen.flaechen, s.flaechen);
    s.flaechen.push(a);
    assert!(s.flaeche_suchen("D-01", "R").unwrap().is_err());
    assert!(s.lagen_eintragen("D-01", &w.eingabe).is_err());
}
