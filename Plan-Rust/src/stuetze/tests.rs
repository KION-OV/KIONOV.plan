use super::auftrag::raster;
use super::werkzeug::{fang, schraffur, treffer, Modus, Werkzeug};
use super::*;

fn p(x: f64, y: f64) -> Pt {
    Pt::new(x, y)
}
fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} != {b}");
}
fn lauf(stand: &Tragwerk, auftraege: &[Auftrag]) -> Tragwerk {
    let h = Hoehen::eben();
    auftraege.iter().fold(stand.clone(), |s, a| a.anwenden(&s, &h).unwrap().0)
}
fn zwei_stuetzen() -> Tragwerk {
    lauf(
        &Tragwerk::default(),
        &[Auftrag::Stuetzen { ebene: 0, typ: STANDARD_STUETZE.into(), punkte: vec![p(0., 0.), p(6., 0.)], drehung: 0. }],
    )
}

#[test]
fn stuetze_setzen_mit_typ_und_hoehe_bis_unter_die_decke() {
    let t = lauf(
        &Tragwerk::default(),
        &[Auftrag::Stuetzen { ebene: 0, typ: "S-STB30".into(), punkte: vec![p(1., 2.)], drehung: 15. }],
    );
    let s = &t.stuetzen[&1];
    assert_eq!(s.kennung(), "S-01");
    assert_eq!(s.querschnitt, Querschnitt::Rechteck { breite: 0.3, tiefe: 0.3 });
    assert_eq!(s.stoff, "B");
    assert_eq!((s.unten, s.oben), (Kante::GESCHOSS, Kante::DECKE));
    let h = Hoehen::eben();
    near(s.laenge(&h), LICHTE_OHNE_GESCHOSS);
    near(s.volumen(&h), 0.09 * 2.5);
    // Die gedrehte Kontur bleibt um den Fußpunkt zentriert.
    let k = s.kontur();
    let m = k.iter().fold(p(0., 0.), |a, b| a + *b);
    near(m.x / 4., 1.);
    near(m.y / 4., 2.);
    near(k[0].dist(k[2]), (0.18f64).sqrt());
    assert!(!s.angepasst());
}

#[test]
fn raster_drei_mal_zwei() {
    let a = Auftrag::Raster {
        ebene: 0,
        typ: "S-HEB200".into(),
        ursprung: p(10., 20.),
        nx: 3,
        ny: 2,
        dx: 5.,
        dy: 4.,
        drehung: 0.,
    };
    let (t, text) = a.anwenden(&Tragwerk::default(), &Hoehen::eben()).unwrap();
    assert!(text.starts_with("Raster 3 × 2 · 6 Stützen S-01 bis S-06"), "{text}");
    let fuesse: Vec<Pt> = t.stuetzen.values().map(|s| s.fuss).collect();
    assert_eq!(
        fuesse,
        vec![p(10., 20.), p(15., 20.), p(20., 20.), p(10., 24.), p(15., 24.), p(20., 24.)]
    );
    assert!(t.stuetzen.values().all(|s| s.stoff == STAHL));
    // Gedrehtes Raster: die erste Reihe läuft nach +y.
    let r = raster(p(0., 0.), 2, 1, 5., 4., 90.);
    near(r[1].x, 0.);
    near(r[1].y, 5.);
    // Zu enger Abstand und zu große Raster ändern nichts.
    let eng = Auftrag::Raster { ebene: 0, typ: "S-STB30".into(), ursprung: p(0., 0.), nx: 2, ny: 1, dx: 0.05, dy: 1., drehung: 0. };
    assert!(eng.anwenden(&Tragwerk::default(), &Hoehen::eben()).is_err());
    let gross = Auftrag::Raster { ebene: 0, typ: "S-STB30".into(), ursprung: p(0., 0.), nx: 50, ny: 50, dx: 1., dy: 1., drehung: 0. };
    assert!(gross.anwenden(&Tragwerk::default(), &Hoehen::eben()).is_err());
}

#[test]
fn traeger_zwischen_zwei_stuetzen_haengt_unter_der_decke() {
    let t = lauf(
        &zwei_stuetzen(),
        &[Auftrag::Traeger { ebene: 0, typ: "T-STB30-50".into(), a: p(0., 0.), b: p(6., 0.), unter_decke: 0.1 }],
    );
    let r = &t.traeger[&1];
    assert_eq!((r.von, r.bis), (Some(1), Some(2)));
    near(r.laenge(), 6.);
    let (u, o) = r.z(&Hoehen::eben());
    near(o, 2.4);
    near(u, 1.9);
    near(r.volumen(), 0.3 * 0.5 * 6.);
    // Ein frei endender Träger hat kein Auflager.
    let frei = lauf(
        &t,
        &[Auftrag::Traeger { ebene: 0, typ: "T-HEA240".into(), a: p(6., 0.), b: p(6., 4.), unter_decke: 0. }],
    );
    assert_eq!((frei.traeger[&2].von, frei.traeger[&2].bis), (Some(2), None));
    // Verschieben einer Stütze nimmt das Trägerende mit.
    let v = lauf(&t, &[Auftrag::Verschieben { teil: Teil::Stuetze(2), dx: 0.5, dy: 0. }]);
    assert_eq!(v.traeger[&1].b, p(6.5, 0.));
    // Löschen der Stütze lässt den Träger frei stehen.
    let l = lauf(&t, &[Auftrag::Entfernen { teil: Teil::Stuetze(1) }]);
    assert_eq!(l.traeger[&1].von, None);
    // Stützentyp als Träger wird abgelehnt.
    let falsch = Auftrag::Traeger { ebene: 0, typ: "S-STB30".into(), a: p(0., 0.), b: p(6., 0.), unter_decke: 0. };
    assert!(falsch.anwenden(&t, &Hoehen::eben()).is_err());
}

#[test]
fn typwechsel_querschnitt_und_baustoff() {
    let t = lauf(&zwei_stuetzen(), &[Auftrag::Typ { teil: Teil::Stuetze(1), typ: "S-HEB200".into() }]);
    let s = &t.stuetzen[&1];
    assert_eq!(s.querschnitt, Querschnitt::Profil { reihe: Profilreihe::Heb, nenn: 200 });
    assert_eq!(s.stoff, STAHL);
    // HEB 200: 2 · 200 · 15 + 170 · 9 = 7530 mm².
    near((s.querschnitt.flaeche() * 1e6).round(), 7530.);
    assert_eq!(s.querschnitt.kontur_lokal().len(), 12);
    // Freier Querschnitt bleibt beim Typ, gilt aber als angepasst.
    let t = lauf(&t, &[Auftrag::Querschnitt { teil: Teil::Stuetze(1), querschnitt: Querschnitt::Rund { durchmesser: 0.4 } }]);
    assert!(t.stuetzen[&1].angepasst());
    assert_eq!(t.stuetzen[&1].querschnitt.text(), "Ø 40 cm");
    let t = lauf(&t, &[Auftrag::Stoff { teil: Teil::Stuetze(1), stoff: "T".into() }]);
    assert_eq!(stoff(&t.stuetzen[&1].stoff).unwrap().schraffur, Schraffur::Holz);
    // Unbekannter Typ, Trägertyp an einer Stütze und unbekannter Baustoff.
    let h = Hoehen::eben();
    assert!(Auftrag::Typ { teil: Teil::Stuetze(1), typ: "X".into() }.anwenden(&t, &h).is_err());
    assert!(Auftrag::Typ { teil: Teil::Stuetze(1), typ: "T-HEB300".into() }.anwenden(&t, &h).is_err());
    assert!(Auftrag::Stoff { teil: Teil::Stuetze(1), stoff: "?".into() }.anwenden(&t, &h).is_err());
    assert!(Auftrag::Querschnitt { teil: Teil::Stuetze(1), querschnitt: Querschnitt::Profil { reihe: Profilreihe::Hea, nenn: 180 } }
        .anwenden(&t, &h)
        .is_err());
}

#[test]
fn typliste_und_baustoffe_aus_der_bibliothek() {
    for art in [Art::Stuetze, Art::Traeger] {
        let namen: Vec<_> = typen_fuer(art).map(|t| t.name).collect();
        for soll in ["Stahl", "Holz BSH"] {
            assert!(namen.iter().any(|n| n.starts_with(soll) || n.contains(soll)), "{soll} fehlt bei {art:?}");
        }
        assert!(namen.iter().any(|n| n.starts_with("Stahlbeton")));
    }
    for t in typen() {
        t.querschnitt.pruefe().unwrap();
        assert!(stoff(t.stoff).is_some(), "{}", t.id);
    }
    assert!(stoff("B").unwrap().bibliothek);
    assert_eq!(stoff("B").unwrap().schraffur, Schraffur::Beton);
    assert!(!stoff(STAHL).unwrap().bibliothek);
    assert!(tragstoffe().iter().any(|s| s.schluessel == "T"));
}

#[test]
fn hoehenbezug_und_ungueltige_auftraege_aendern_nichts() {
    let t = zwei_stuetzen();
    let h = Hoehen { z: vec![0., 2.8], licht: vec![2.5, 2.4] };
    let a = Auftrag::Hoehe {
        stuetze: 1,
        unten: Kante { bezug: Bezug::Geschoss, versatz: -0.3 },
        oben: Kante { bezug: Bezug::DeckeDarueber, versatz: 0.3 },
    };
    let (n, _) = a.anwenden(&t, &h).unwrap();
    near(n.stuetzen[&1].laenge(&h), 3.1);
    let zu_kurz = Auftrag::Hoehe { stuetze: 1, unten: Kante::DECKE, oben: Kante::DECKE };
    assert!(zu_kurz.anwenden(&t, &h).is_err());
    // Gleicher Fußpunkt doppelt.
    let doppelt = Auftrag::Stuetzen { ebene: 0, typ: STANDARD_STUETZE.into(), punkte: vec![p(6., 0.)], drehung: 0. };
    let e = doppelt.anwenden(&t, &h).unwrap_err();
    assert!(e.contains("S-02") && e.ends_with("Keine Änderung."), "{e}");
    // Auf einem zweiten Geschoss ist derselbe Punkt frei.
    let oben = Auftrag::Stuetzen { ebene: 1, typ: STANDARD_STUETZE.into(), punkte: vec![p(6., 0.)], drehung: 0. };
    assert_eq!(oben.anwenden(&t, &h).unwrap().0.stuetzen.len(), 3);
    assert!(Auftrag::Stuetzen { ebene: 5, typ: STANDARD_STUETZE.into(), punkte: vec![p(9., 0.)], drehung: 0. }
        .anwenden(&t, &h)
        .is_err());
    assert!(Auftrag::Entfernen { teil: Teil::Traeger(4) }.anwenden(&t, &h).is_err());
}

#[test]
fn kopieren_in_reihe_und_drehen() {
    let t = lauf(
        &zwei_stuetzen(),
        &[
            Auftrag::Reihe { stuetze: 1, anzahl: 3, dx: 0., dy: 4. },
            Auftrag::Drehen { stuetze: 3, drehung: -90. },
        ],
    );
    assert_eq!(t.stuetzen.len(), 5);
    assert_eq!(t.stuetzen[&5].fuss, p(0., 12.));
    near(t.stuetzen[&3].drehung, 270.);
    assert!(Auftrag::Reihe { stuetze: 1, anzahl: 1, dx: 0., dy: 0. }.anwenden(&t, &Hoehen::eben()).is_err());
}

#[test]
fn agentenauftrag_als_json_nimmt_denselben_weg() {
    let json = r#"{"auftrag":"raster","ebene":0,"typ":"S-BSH16","ursprung":{"x":0,"y":0},"nx":3,"ny":2,"dx":4,"dy":3}"#;
    let a = Auftrag::aus_json(json).unwrap();
    let (t, _) = a.anwenden(&Tragwerk::default(), &Hoehen::eben()).unwrap();
    assert_eq!(t.stuetzen.len(), 6);
    let teil = r#"{"auftrag":"entfernen","teil":{"stuetze":2}}"#;
    let (t, text) = Auftrag::aus_json(teil).unwrap().anwenden(&t, &Hoehen::eben()).unwrap();
    assert_eq!(text, "S-02 entfernt");
    assert_eq!(t.stuetzen.len(), 5);
    assert!(Auftrag::aus_json(r#"{"auftrag":"raster","fremd":1}"#).is_err());
}

#[test]
fn speichern_wiederoeffnen_und_altes_projekt_ohne_stuetzen() {
    let d = crate::beispiel::haus();
    // Altes Projekt ohne Feld `tragwerk`.
    let alt = crate::detail::encode(&d, &crate::detail::Book::default());
    assert!(!alt.contains("tragwerk"));
    let (_, b) = crate::detail::decode(alt.as_bytes()).unwrap();
    assert!(b.tragwerk.is_empty());
    // Mit Stützen und Träger.
    let mut book = crate::detail::Book::default();
    book.tragwerk = lauf(
        &zwei_stuetzen(),
        &[
            Auftrag::Traeger { ebene: 0, typ: "T-HEB300".into(), a: p(0., 0.), b: p(6., 0.), unter_decke: 0. },
            Auftrag::Drehen { stuetze: 2, drehung: 30. },
        ],
    );
    let text = crate::detail::encode(&d, &book);
    assert!(text.contains("tragwerk"));
    let (_, b) = crate::detail::decode(text.as_bytes()).unwrap();
    assert_eq!(b.tragwerk, book.tragwerk);
}

#[test]
fn fachoperation_ist_mit_strg_z_ruecknehmbar() {
    let mut plan = crate::app::Plan::new(&eframe::egui::Context::default());
    let ebene = plan.book.index();
    Auftrag::Raster { ebene, typ: "S-STB25".into(), ursprung: p(0., 0.), nx: 3, ny: 2, dx: 4., dy: 4., drehung: 0. }
        .ausfuehren(&mut plan)
        .unwrap();
    Auftrag::Traeger { ebene, typ: STANDARD_TRAEGER.into(), a: p(0., 0.), b: p(4., 0.), unter_decke: 0. }
        .ausfuehren(&mut plan)
        .unwrap();
    assert_eq!((plan.book.tragwerk.stuetzen.len(), plan.book.tragwerk.traeger.len()), (6, 1));
    assert!(plan.apply_step(false).unwrap());
    assert!(plan.book.tragwerk.traeger.is_empty());
    assert!(plan.apply_step(false).unwrap());
    assert!(plan.book.tragwerk.is_empty());
    assert!(plan.apply_step(true).unwrap());
    assert!(plan.apply_step(true).unwrap());
    assert_eq!(plan.book.tragwerk.traeger[&1].bis, Some(2));
    let schritte = plan.back.len();
    assert!(Auftrag::Entfernen { teil: Teil::Stuetze(99) }.ausfuehren(&mut plan).is_err());
    assert_eq!(plan.back.len(), schritte);
}

#[test]
fn werkzeug_setzt_stuetze_raster_und_traeger_mit_fang() {
    let mut w = Werkzeug::default();
    let a = w.setzen(p(1., 1.), 0).unwrap();
    assert!(matches!(a, Auftrag::Stuetzen { ref punkte, .. } if punkte == &vec![p(1., 1.)]));
    // Getipptes Maß relativ zur letzten Stütze.
    assert!(w.tippen("5;0"));
    assert_eq!(w.punkt(p(9., 9.)).unwrap(), p(6., 1.));
    w.modus = Modus::Raster;
    assert_eq!(w.vorschau(p(0., 0.)).len(), 6);
    w.modus = Modus::Traeger;
    assert!(w.setzen(p(0., 0.), 0).is_none());
    assert!(w.tippen("4"));
    let b = w.punkt(p(10., 0.)).unwrap();
    near(b.x, 4.);
    let tr = w.setzen(b, 0).unwrap();
    assert!(matches!(tr, Auftrag::Traeger { a, .. } if a == p(0., 0.)));
    // Kettenzeichnen: das Ende ist der nächste Anfang.
    assert_eq!(w.start, Some(b));
    assert!(w.abbrechen());
    // Fang: Stützenmitte vor allgemeinem Fang.
    let t = zwei_stuetzen();
    assert_eq!(fang(&t, 0, p(6.05, 0.02), (p(6.1, 0.), "Raster"), 0.1), (p(6., 0.), "Stütze"));
    assert_eq!(fang(&t, 0, p(3., 0.), (p(3., 0.), "Raster"), 0.1).1, "Raster");
    assert_eq!(fang(&t, 1, p(6.05, 0.02), (p(6.1, 0.), "Raster"), 0.1).1, "Raster");
}

#[test]
fn treffer_schraffur_schnitt_und_mengen() {
    let t = lauf(
        &zwei_stuetzen(),
        &[Auftrag::Traeger { ebene: 0, typ: "T-STB30-50".into(), a: p(0., 0.), b: p(6., 0.), unter_decke: 0. }],
    );
    assert_eq!(treffer(&t, 0, p(0.1, 0.1), 0.01), Some(Teil::Stuetze(1)));
    assert_eq!(treffer(&t, 0, p(3., 0.1), 0.01), Some(Teil::Traeger(1)));
    assert_eq!(treffer(&t, 0, p(3., 2.), 0.01), None);
    // Schraffur liegt vollständig im Querschnitt.
    let k = t.stuetzen[&1].kontur();
    let l = schraffur(&k, 45., 0.05);
    assert!(l.len() >= 8);
    for (a, b) in &l {
        for q in [a, b] {
            assert!(q.x.abs() <= 0.15 + 1e-9 && q.y.abs() <= 0.15 + 1e-9);
        }
    }
    // Schnitt quer durch Stütze 1.
    let mut book = crate::detail::Book::default();
    book.tragwerk = t.clone();
    let s = ansicht::schnitt(&book, p(-1., 0.05), p(1., 0.05));
    assert_eq!(s.len(), 2, "Stütze und Träger");
    let q = s[0].0;
    near(q[0][0], 0.85);
    near(q[1][0], 1.15);
    near(q[2][1], 2.5);
    // Mengen: zwei Stützen in einer Zeile, ein Träger.
    let m = ansicht::mengen(&t, &Hoehen::eben());
    assert_eq!(m.len(), 2);
    assert_eq!(m[0].stueck, 2);
    near(m[0].laenge, 5.);
    near(m[0].volumen, 0.09 * 5.);
    near(m[0].masse, 0.45 * 2.4);
    near(m[1].volumen, 0.9);
    // 3D: geschlossene Körper, Profil aus drei Teilen.
    let mut n = 0;
    ansicht::flaechen(&book, 0., None, |_, _| n += 1);
    assert_eq!(n, 2 * 12 + 12);
    assert_eq!(ansicht::teile(&Querschnitt::Profil { reihe: Profilreihe::Hea, nenn: 240 }).len(), 3);
    let tab = ansicht::tabelle(&book, &crate::ausgabe::Meta::default()).unwrap();
    assert_eq!(tab.rows.len(), 2);
    assert_eq!(tab.columns.len(), tab.rows[0].len());
    assert!(ansicht::tabelle(&crate::detail::Book::default(), &crate::ausgabe::Meta::default()).is_none());
}

#[test]
fn ifc_export_als_column_und_beam() {
    let d = crate::beispiel::haus();
    let mut h = crate::gebaeude::House::new(&d).unwrap();
    h.add(&d, true).unwrap();
    let mut book = crate::detail::Book::default();
    book.house = Some(h);
    let hoehen = Hoehen::aus(&book);
    assert_eq!(hoehen.anzahl(), 2);
    book.tragwerk = [
        Auftrag::Traeger { ebene: 0, typ: "T-HEB300".into(), a: p(0., 0.), b: p(6., 0.), unter_decke: 0. },
        Auftrag::Stuetzen { ebene: 1, typ: "S-BSH16".into(), punkte: vec![p(2., 2.)], drehung: 0. },
    ]
    .iter()
    .fold(zwei_stuetzen(), |t, a| a.anwenden(&t, &hoehen).unwrap().0);
    let mut meta = crate::ausgabe::Meta::default();
    meta.uid = "test-tragwerk".into();
    let out = crate::ifc::write(&d, &book, &meta).unwrap();
    assert_eq!(out.matches("=IFCCOLUMN(").count(), 3);
    assert_eq!(out.matches("=IFCBEAM(").count(), 1);
    assert!(out.contains(".COLUMN.);") && out.contains(".BEAM.);"));
    assert!(out.contains("IFCIDENTIFIER('HEB 300')"));
}
