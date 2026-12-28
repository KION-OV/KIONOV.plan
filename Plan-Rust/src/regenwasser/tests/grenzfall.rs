//! Grenzfälle: höheres Dach auf tieferem Dach, Flächen ohne Weg,
//! übereinanderliegende Dächer, dazu Vorgänge mit Vorschau und Rücknahme.
use super::super::vorgang::{bericht, Vorgang};
use super::*;
use crate::app::Plan;
use crate::baukoerper::dach::Aenderung;

/// Rechteckiges Dach ohne Überstand. Traufe im Süden, beim Satteldach auch
/// im Norden.
fn rechteck(id: &str, x: [f64; 2], y: [f64; 2], traufe: f64, flach: bool) -> Dach {
    let ring = vec![
        pt(x[0], y[0]),
        pt(x[1], y[0]),
        pt(x[1], y[1]),
        pt(x[0], y[1]),
    ];
    let nord = if flach { Kante::Giebel } else { Kante::Traufe };
    Dach {
        id: id.into(),
        name: format!("Dach {id}"),
        level: "0".into(),
        traufe,
        ueberstand: 0.,
        typ: TYPEN[if flach { 2 } else { 0 }].key.into(),
        form: if flach { Form::Flach } else { Form::Sattel },
        umriss: ring.clone(),
        teile: vec![Teil {
            ring,
            kanten: vec![Kante::Traufe, Kante::Giebel, nord, Kante::Giebel],
            neigung: if flach { FLACH } else { 35. },
            profil: None,
        }],
        gauben: Vec::new(),
        ablaeufe: Vec::new(),
        flaechen: Vec::new(),
        waende: false,
        attika: None,
        traufholz: Default::default(),
    }
}
/// Satteldach 10 × 6 m auf 6 m Höhe, östlich daneben ein Flachdach 4 × 6 m
/// auf 3 m. Das Fallrohr Süd des Satteldachs läuft auf das Flachdach.
fn zwei_daecher() -> Book {
    let mut oben = rechteck("oben", [0., 10.], [0., 6.], 6., false);
    oben.ablaeufe = vec![ablauf("o-sued", 10., 0.), ablauf("o-nord", 10., 6.)];
    let mut unten = rechteck("unten", [10., 14.], [0., 6.], 3., true);
    unten.ablaeufe = vec![ablauf("u-1", 12., 1.5), ablauf("u-2", 12., 4.5)];
    let beiwerte = BTreeMap::from([beiwert(&oben, 1.), beiwert(&unten, 0.5)]);
    let mut b = buch(vec![oben, unten]);
    let mut sued = fallrohr("r-sued", &["o-sued"]);
    sued.ziel = Some(Ziel::Dach {
        dach: "unten".into(),
        ort: pt(10.5, 1.),
    });
    b.regenwasser = Entwaesserung {
        revision: 1,
        regen: Some(regen(300.)),
        beiwerte,
        rinnen: vec![
            rinne("g-sued", "oben", &[(0, 0)], &["o-sued"]),
            rinne("g-nord", "oben", &[(0, 2)], &["o-nord"]),
        ],
        fallrohre: vec![
            sued,
            fallrohr("r-nord", &["o-nord"]),
            fallrohr("r-1", &["u-1"]),
            fallrohr("r-2", &["u-2"]),
        ],
        ..Default::default()
    };
    b.regenwasser.pruefe().unwrap();
    b
}
fn dach_mut(b: &mut Book, i: usize) -> &mut Dach {
    &mut b.volumes.fit.as_mut().unwrap().daecher[i]
}
fn offen(a: &Auswertung) -> Vec<&Befund> {
    a.netz
        .befunde
        .iter()
        .filter(|x| x.stufe == Stufe::Offen)
        .collect()
}

#[test]
fn hoeheres_dach_entwaessert_auf_das_tiefere() {
    let b = zwei_daecher();
    let (a, mut s) = frisch(&b);
    assert!(a.netz.befunde.is_empty(), "{:?}", a.netz.befunde);
    // Satteldach je Seite 10 × 3 m. Flachdach je Ablauf 4 × 3 m, Grenze y = 3.
    let grund = [30., 30., 12. + 30., 12.];
    // Beiwert oben 1,0 und unten 0,5. Das Wasser von oben zählt nur einmal.
    let wirksam = [30., 30., 6. + 30., 6.];
    for (i, f) in a.fallrohre.iter().enumerate() {
        near(f.grund.unwrap(), grund[i], 1e-6);
        near(f.wirksam.unwrap(), wirksam[i], 1e-6);
        near(f.abfluss.unwrap(), wirksam[i] * 0.03, 1e-6);
    }
    assert_eq!(a.fallrohre[0].weiter.as_deref(), Some("Ablauf u-1"));
    // Gegenrechnung über die Dächer: 0,03 l/(s·m²) auf 60 m² × 1,0 und 24 m² × 0,5.
    let enden: f64 = a
        .fallrohre
        .iter()
        .filter(|f| f.weiter.is_none())
        .map(|f| f.abfluss.unwrap())
        .sum();
    near(enden, 0.03 * (60. + 12.), 1e-6);
    near(s.wert("bilanz.grund").unwrap(), 84., 1e-6);
    near(s.wert("bilanz.zugeordnet").unwrap(), 84., 1e-6);
    // Die Höhe allein ändert keine Summe, also rechnet kein Schritt neu.
    let mut hoeher = b.clone();
    dach_mut(&mut hoeher, 1).traufe = 3.5;
    let neu = auswerten(&hoeher, &mut s).unwrap();
    assert!(neu.gerechnet.is_empty(), "{:?}", neu.gerechnet);
    assert!(bericht(&b, &a).contains("entwässert auf das tiefere Dach in Ablauf u-1"));
}

#[test]
fn wasser_laeuft_nicht_bergauf() {
    // Am Auslauf liegt das Flachdach auf 6,00 m + 2 %, die Traufe auf 6,00 m.
    let mut b = zwei_daecher();
    dach_mut(&mut b, 1).traufe = 6.;
    let (a, _) = frisch(&b);
    assert!(a.netz.weiter.is_empty());
    let o = offen(&a);
    assert_eq!(o.len(), 1, "{o:?}");
    assert!(o[0].text.contains("nicht tiefer"), "{}", o[0].text);
    near(o[0].grund, 30., 1e-6);
    assert_eq!(o[0].ort, Some(pt(10.5, 1.)));
    near(a.fallrohre[2].grund.unwrap(), 12., 1e-6);
    // Auslauf neben dem Dach.
    let mut b = zwei_daecher();
    b.regenwasser.fallrohre[0].ziel = Some(Ziel::Dach {
        dach: "unten".into(),
        ort: pt(20., 1.),
    });
    let (a, _) = frisch(&b);
    assert!(offen(&a)[0].text.contains("trifft das gewählte Dach nicht"));
}

#[test]
fn flaechen_ohne_ablauf_sind_verortet() {
    let mut b = zwei_daecher();
    b.regenwasser.rinnen.remove(1);
    let (a, s) = frisch(&b);
    let o = offen(&a);
    assert_eq!(o.len(), 1, "{o:?}");
    assert!(o[0].text.contains("keine Rinne an der Traufe"));
    assert_eq!(o[0].dach, "oben");
    assert!(o[0].ort.unwrap().dist(pt(5., 6.)) < 1e-9);
    near(o[0].grund, 30., 1e-6);
    // Die Bilanz führt die Fläche als offen, die Summe bleibt vollständig.
    near(s.wert("dach/oben.grund").unwrap(), 60., 1e-6);
    near(s.wert("dach/oben.zugeordnet").unwrap(), 30., 1e-6);
    near(s.wert("dach/oben.offen").unwrap(), 30., 1e-6);
    near(s.wert("bilanz.offen").unwrap(), 30., 1e-6);
    // Der nun trockene Ablauf ist ein Hinweis.
    assert!(a
        .netz
        .befunde
        .iter()
        .any(|x| x.stufe == Stufe::Hinweis && x.text.contains("kein Wasser")));

    // Flachdach ohne Ablauf in der Fläche.
    let mut b = zwei_daecher();
    b.regenwasser.fallrohre.truncate(2);
    b.regenwasser.fallrohre[0].ziel = None;
    dach_mut(&mut b, 1).ablaeufe.clear();
    let (a, _) = frisch(&b);
    let o = offen(&a);
    assert_eq!(o.len(), 1, "{o:?}");
    assert!(o[0].text.contains("kein Ablauf in der Dachfläche"));
    near(o[0].grund, 24., 1e-6);

    // Ablauf ohne Fallrohr.
    let mut b = zwei_daecher();
    b.regenwasser.fallrohre.remove(1);
    let (a, s) = frisch(&b);
    let o = offen(&a);
    assert_eq!(o.len(), 1, "{o:?}");
    assert!(o[0].text.contains("kein Fallrohr"));
    assert_eq!(o[0].ort, Some(pt(10., 6.)));
    near(o[0].grund, 30., 1e-6);
    near(s.wert("bilanz.zugeordnet").unwrap(), 84., 1e-6);
}

#[test]
fn freie_traufe_nennt_das_dach_darunter() {
    let oben = rechteck("oben", [0., 10.], [0., 6.], 6., false);
    let unten = rechteck("unten", [0., 10.], [-4., 0.], 3., true);
    let (a, _) = frisch(&buch(vec![oben, unten]));
    let o = offen(&a);
    assert_eq!(o.len(), 3, "{o:?}");
    assert!(o[0].text.contains("tropft auf Dach unten"), "{}", o[0].text);
    assert!(!o[1].text.contains("tropft"), "{}", o[1].text);
}

#[test]
fn uebereinanderliegende_daecher_werden_gemeldet() {
    let mut b = zwei_daecher();
    let unten = dach_mut(&mut b, 1);
    // Das Flachdach reicht 1 m unter das Satteldach.
    *unten = Dach {
        ablaeufe: unten.ablaeufe.clone(),
        ..rechteck("unten", [9., 13.], [0., 6.], 3., true)
    };
    let (a, _) = frisch(&b);
    let h: Vec<_> = a
        .netz
        .befunde
        .iter()
        .filter(|x| x.text.contains("übereinander"))
        .collect();
    assert_eq!(h.len(), 1, "{h:?}");
    near(h[0].grund, 6., 1e-6);
}

#[test]
fn vorschlag_uebernimmt_die_ablaufzuordnung_des_dachmodells() {
    let mut d = l_dach();
    d.ablaeufe = vec![ablauf("a-so", 12.5, 1.5), ablauf("a-nw", -0.5, 8.5)];
    let b = buch(vec![d]);
    let v = Vorgang::Vorschlag {
        dach: "dach-l".into(),
    };
    let (b, text) = v.anwenden(&b).unwrap();
    assert!(text.contains("6 Rinnen und 2 Fallrohre"), "{text}");
    let (a, _) = frisch(&b);
    // Sollwerte aus dem Prüfbericht zu BIM-13.
    near(a.fallrohre[0].grund.unwrap(), 68.5, 1e-6);
    near(a.fallrohre[1].grund.unwrap(), 40.5, 1e-6);
    // Regenspende, Beiwert und Einleitstelle bleiben offen.
    assert_eq!(a.fallrohre[0].abfluss, None);
    assert!(a
        .netz
        .befunde
        .iter()
        .any(|x| x.text.contains("Einleitstelle")));
    // Ein zweiter Vorschlag ändert nichts mehr.
    assert!(v.anwenden(&b).is_err());
}

#[test]
fn vorgang_mit_vorschau_ruecknahme_und_agenteneingang() {
    let mut p = Plan::new(&Default::default());
    p.replace(crate::beispiel::haus(), "Haus");
    let mut d = l_dach();
    d.level = p.book.identity.part("storey", 0);
    p.dach_setzen(Aenderung::Neu(d)).unwrap();
    let vorher = p.book.clone();
    let liste = [
        Vorgang::Vorschlag {
            dach: "dach-l".into(),
        },
        Vorgang::Beiwert {
            dach: "dach-l".into(),
            wert: 0.9,
            beleg: beleg(),
        },
    ];
    // Die Vorschau ändert das Projekt nicht.
    let w = p.regenwasser_pruefen(&liste).unwrap();
    assert_eq!(p.book, vorher);
    assert!(w.vorschau.contains("ungeklärt"), "{}", w.vorschau);
    p.regenwasser_uebernehmen(w).unwrap();
    assert_eq!(p.book.regenwasser.rinnen.len(), 6);
    assert_eq!(p.book.regenwasser.revision, 2);
    p.history(false);
    assert_eq!(p.book, vorher, "Strg+Z nimmt alles in einem Schritt zurück");
    p.history(true);

    // Der Agent übergibt denselben Vorgang als JSON.
    let json = r#"{"vorgang":"regen","regen":{"spende":300,"dauer":5,
        "beleg":{"quelle":"Synthetischer Prüfwert","stand":"REG-01"}}}"#;
    let w = p.regenwasser_json(json).unwrap();
    assert!(w.vorschau.contains("l/s"));
    assert!(!w.vorschau.contains("ungeklärt"), "{}", w.vorschau);
    let alt = p.regenwasser_json(json).unwrap();
    p.regenwasser_uebernehmen(w).unwrap();
    // Eine überholte Vorschau wird nicht übernommen.
    assert!(p.regenwasser_uebernehmen(alt).is_err());
    // Ohne Quelle und mit unbekannten Bezügen bleibt alles, wie es ist.
    let stand = p.book.clone();
    assert!(p
        .regenwasser_json(&json.replace("Synthetischer Prüfwert", ""))
        .is_err());
    for falsch in [
        rinne("x", "dach-l", &[(0, 9)], &["a-so"]),
        rinne("x", "dach-l", &[(0, 0)], &["a-so"]),
        rinne("x", "fehlt", &[(0, 0)], &[]),
    ] {
        let v = Vorgang::Rinne { rinne: falsch };
        assert!(p.regenwasser_setzen(&[v]).is_err());
    }
    assert_eq!(p.book, stand);
}

#[test]
fn angaben_ueberstehen_speichern_und_alte_dateien_bleiben_lesbar() {
    let leer = serde_json::to_value(Book::default()).unwrap();
    assert!(leer.get("regenwasser").is_none());
    let alt: Book = serde_json::from_value(leer).unwrap();
    assert!(alt.regenwasser.is_empty());
    let e = zwei_daecher().regenwasser;
    let text = serde_json::to_string(&e).unwrap();
    let neu: Entwaesserung = serde_json::from_str(&text).unwrap();
    assert_eq!(neu, e);
    // Ein gelöschtes Dach blockiert das Projekt nicht, es wird gemeldet.
    let mut b = zwei_daecher();
    b.volumes.fit.as_mut().unwrap().daecher.remove(1);
    b.regenwasser.pruefe().unwrap();
    let (a, _) = frisch(&b);
    assert!(offen(&a)[0].text.contains("trifft das gewählte Dach nicht"));
}
