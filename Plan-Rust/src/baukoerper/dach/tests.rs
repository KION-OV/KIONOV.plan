//! BIM-13 · Abnahmefall L-Haus mit zurückspringendem Anbau, Walm auf dem
//! Haupthaus und Sattel auf dem Anbau. Die Sollwerte sind von Hand
//! gerechnet, nicht aus dem Programm übernommen.
use super::flaechen::{hoehe, linien, schnitt, Art};
use super::vorgang::{anwenden, Vorgabe};
use super::*;
use crate::app::Plan;

const T: f64 = 3.;
fn t35() -> f64 {
    35f64.to_radians().tan()
}
fn near(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() < tol, "{a} != {b}");
}
fn pt(x: f64, y: f64) -> Pt {
    Pt::new(x, y)
}
/// Haupthaus 8 × 8 m, Anbau 4 × 6 m, um 2 m hinter die Hausfront gesetzt.
fn l_umriss() -> Vec<Pt> {
    vec![pt(0., 0.), pt(8., 0.), pt(8., 2.), pt(12., 2.), pt(12., 8.), pt(0., 8.)]
}
fn l_dach(form: Form) -> Dach {
    let umriss = l_umriss();
    Dach {
        id: "dach-test".into(),
        name: "Dach 1".into(),
        level: "0".into(),
        traufe: T,
        ueberstand: 0.5,
        typ: TYPEN[0].key.into(),
        form,
        teile: umriss::teile(&umriss, form, 35.).unwrap(),
        umriss,
        gauben: Vec::new(),
        ablaeufe: Vec::new(),
        flaechen: Vec::new(),
        waende: false,
        attika: None,
        traufholz: Default::default(),
    }
}
fn gleiche_strecke(l: &super::Linie, a: Pt, b: Pt) -> bool {
    (l.a.dist(a) < 1e-6 && l.b.dist(b) < 1e-6) || (l.a.dist(b) < 1e-6 && l.b.dist(a) < 1e-6)
}

#[test]
fn l_haus_zerfaellt_in_walm_und_sattelanbau_bis_zur_hausmitte() {
    let d = l_dach(Form::Kombiniert);
    assert_eq!(d.teile.len(), 2);
    assert_eq!(d.teile[0].ring, vec![pt(0., 0.), pt(8., 0.), pt(8., 8.), pt(0., 8.)]);
    assert_eq!(d.teile[0].kanten, vec![Kante::Traufe; 4]);
    // Der Anbau reicht bis zur Mitte des Haupthauses, dort liegt sein Anschluss.
    assert_eq!(d.teile[1].ring, vec![pt(4., 2.), pt(12., 2.), pt(12., 8.), pt(4., 8.)]);
    assert_eq!(
        d.teile[1].kanten,
        vec![Kante::Traufe, Kante::Giebel, Kante::Traufe, Kante::Anschluss]
    );
    d.pruefen().unwrap();
}

#[test]
fn dachaufsicht_zeigt_rueckspruch_grat_kehle_und_first() {
    let d = l_dach(Form::Kombiniert);
    let f = d.flaechen().unwrap();
    let t = t35();
    // Grundfläche: Haupthaus mit Überstand 9 × 9 m, dazu der Anbau östlich
    // des Haupthauses 4 × 7 m.
    let summe: f64 = f.iter().map(|x| x.grundflaeche()).sum();
    near(summe, 81. + 28., 1e-6);
    // Teilflächen je Traufe.
    let teil = |k: (usize, usize)| -> f64 {
        f.iter().filter(|x| (x.teil, x.kante) == k).map(|x| x.grundflaeche()).sum()
    };
    near(teil((0, 0)), 20.25, 1e-6); // Haupthaus Süd
    near(teil((0, 1)), 8., 1e-6); // Haupthaus Ost, bis auf den Rücksprung verdeckt
    near(teil((0, 2)), 20.25, 1e-6);
    near(teil((0, 3)), 20.25, 1e-6);
    near(teil((1, 0)), 20.125, 1e-6); // Anbau Süd bis zur Kehle
    near(teil((1, 2)), 20.125, 1e-6); // Anbau Nord, in einer Ebene mit Haupthaus Nord
    // Rücksprung: vor dem Anbau liegt kein Dach.
    assert!(hoehe(&f, pt(10., 1.)).is_none());
    assert!(hoehe(&f, pt(10., 1.6)).is_some());
    near(hoehe(&f, pt(4., 4.)).unwrap(), T + 4. * t, 1e-9);
    near(hoehe(&f, pt(10., 5.)).unwrap(), T + 3. * t, 1e-9);
    // Linien.
    let l = linien(&f);
    let von = |a: Art| l.iter().filter(|x| x.art == a).collect::<Vec<_>>();
    let kehle = von(Art::Kehle);
    assert_eq!(kehle.len(), 1, "{l:#?}");
    assert!(gleiche_strecke(kehle[0], pt(8.5, 1.5), pt(5., 5.)), "{kehle:?}");
    let first = von(Art::First);
    assert_eq!(first.len(), 1, "{first:?}");
    assert!(gleiche_strecke(first[0], pt(5., 5.), pt(12.5, 5.)));
    near(first[0].za, T + 3. * t, 1e-9);
    let grat = von(Art::Grat);
    let projiziert: f64 = grat.iter().map(|x| x.a.dist(x.b)).sum();
    near(projiziert, 14.5 * 2f64.sqrt(), 1e-6);
    // Vier Grate treffen sich in der Walmspitze (4|4), dort wechselt die
    // Steigung. Der nordöstliche endet am Anbaufirst.
    for (a, b) in [
        (pt(-0.5, -0.5), pt(4., 4.)),
        (pt(-0.5, 8.5), pt(4., 4.)),
        (pt(8.5, -0.5), pt(4., 4.)),
        (pt(5., 5.), pt(4., 4.)),
    ] {
        assert!(grat.iter().any(|x| gleiche_strecke(x, a, b)), "{grat:?}");
    }
    assert_eq!(grat.len(), 4);
    // Je Meter Grundmaß steigt der Grat um tan 35° auf √2 m Grundriss:
    // 14,5 · √(2 + tan² 35°) = 22,882 m.
    let wahr: f64 = grat.iter().map(|x| x.laenge()).sum();
    near(wahr, 14.5 * (2. + t * t).sqrt(), 1e-6);
    near(wahr, 22.882, 1e-3);
    let ortgang: f64 = von(Art::Ortgang).iter().map(|x| x.a.dist(x.b)).sum();
    near(ortgang, 7., 1e-6); // Giebel des Anbaus bei x = 12,5
    assert!(von(Art::Versatz).is_empty());
    let traufe: f64 = von(Art::Traufe).iter().map(|x| x.a.dist(x.b)).sum();
    // 9 + 9 + 9 (Haupthaus West, Süd, Nord) + 2 (Ost vor dem Rücksprung)
    // + 4 + 4 (Anbau Süd und Nord östlich des Haupthauses)
    near(traufe, 9. + 9. + 9. + 2. + 4. + 4., 1e-6);
}

#[test]
fn zwei_schnitte_durch_haupthaus_rueckspruch_und_anbau() {
    let d = l_dach(Form::Kombiniert);
    let f = d.flaechen().unwrap();
    let t = t35();
    // Schnitt A–A bei y = 1 durch den Rücksprung: Dach nur über dem Haupthaus.
    let a = schnitt(&f, pt(-2., 1.), pt(14., 1.));
    near(a.first().unwrap().0, 1.5, 1e-9);
    near(a.last().unwrap().2, 10.5, 1e-9);
    let z = |x: f64| {
        a.iter()
            .find(|s| s.0 - 1e-9 <= x && x <= s.2 + 1e-9)
            .map(|s| s.1 + (s.3 - s.1) * (x - s.0) / (s.2 - s.0))
            .unwrap()
    };
    near(z(1.5), T - 0.5 * t, 1e-9); // Traufe West mit Überstand
    near(z(3.), T + t, 1e-9); // Grat bei x = 1
    near(z(6.), T + t, 1e-9); // Südfläche, waagerecht im Schnitt
    near(z(9.), T + t, 1e-9); // Grat bei x = 7
    near(z(10.5), T - 0.5 * t, 1e-9);
    assert!(a.iter().all(|s| s.2 <= 10.5 + 1e-9), "kein Dach vor dem Anbau");
    // Schnitt B–B bei x = 10 durch den Anbau.
    let b = schnitt(&f, pt(10., -1.), pt(10., 10.));
    near(b.first().unwrap().0, 2.5, 1e-9);
    near(b.last().unwrap().2, 9.5, 1e-9);
    let first = b.iter().flat_map(|s| [s.1, s.3]).fold(f64::MIN, f64::max);
    near(first, T + 3. * t, 1e-9);
    assert!(b.iter().any(|s| (s.0 - 6.).abs() < 1e-9 || (s.2 - 6.).abs() < 1e-9), "First bei y = 5");
}

#[test]
fn ablauf_erhaelt_die_zugehoerigen_dachteilflaechen() {
    let mut d = l_dach(Form::Kombiniert);
    d.ablaeufe = vec![
        Ablauf { id: "ablauf-a".into(), name: "Fallrohr Südost".into(), ort: pt(12.5, 1.5), durchmesser: None },
        Ablauf { id: "ablauf-b".into(), name: "Fallrohr Nordwest".into(), ort: pt(-0.5, 8.5), durchmesser: None },
    ];
    let f = d.flaechen().unwrap();
    let e = d.einzuege(&f);
    let cos = 35f64.to_radians().cos();
    // Südost: Haupthaus Süd und Ost, Anbau Süd und Nord.
    near(e[0].grund, 20.25 + 8. + 20.125 + 20.125, 1e-6);
    near(e[0].dach, e[0].grund / cos, 1e-6);
    assert_eq!(e[0].teile.len(), 4);
    // Nordwest: Haupthaus West und Nord.
    near(e[1].grund, 20.25 + 20.25, 1e-6);
    assert_eq!(
        e[1].teile.iter().map(|t| t.0.as_str()).collect::<Vec<_>>(),
        ["Teil 1 · Traufe 3", "Teil 1 · Traufe 4"]
    );
    near(e[0].grund + e[1].grund, 109., 1e-6);
}

#[test]
fn flachdach_teilt_einzugsflaechen_nach_naechstem_ablauf() {
    let mut d = l_dach(Form::Flach);
    assert_eq!(d.teile.len(), 1);
    d.ueberstand = 0.;
    d.ablaeufe = vec![
        Ablauf { id: "ablauf-a".into(), name: "A".into(), ort: pt(2., 4.), durchmesser: None },
        Ablauf { id: "ablauf-b".into(), name: "B".into(), ort: pt(10., 4.), durchmesser: None },
    ];
    let f = d.flaechen().unwrap();
    near(f.iter().map(|x| x.grundflaeche()).sum::<f64>(), 88., 1e-6);
    let e = d.einzuege(&f);
    // Grenze bei x = 6: links 6 × 8 = 48 m², rechts 88 − 48 = 40 m².
    near(e[0].grund, 48., 1e-6);
    near(e[1].grund, 40., 1e-6);
}

#[test]
fn formen_flach_pult_sattel_walm_auf_dem_rechteck() {
    let r = vec![pt(0., 0.), pt(10., 0.), pt(10., 6.), pt(0., 6.)];
    let t = t35();
    for (form, first) in [
        (Form::Flach, T + 6. * 0.02),
        (Form::Pult, T + 6. * t),
        (Form::Sattel, T + 3. * t),
        (Form::Walm, T + 3. * t),
    ] {
        let teile = umriss::teile(&r, form, 35.).unwrap();
        let mut d = l_dach(form);
        d.umriss = r.clone();
        d.teile = teile;
        d.ueberstand = 0.;
        let f = d.flaechen().unwrap();
        near(f.iter().map(|x| x.grundflaeche()).sum::<f64>(), 60., 1e-6);
        let top = f.iter().flat_map(|x| x.ring.iter().map(|p| x.ebene.at(*p))).fold(f64::MIN, f64::max);
        near(top, first, 1e-6);
        let l = linien(&f);
        let anzahl = |a: Art| l.iter().filter(|x| x.art == a).count();
        match form {
            Form::Walm => {
                assert_eq!(anzahl(Art::Grat), 4);
                assert_eq!(anzahl(Art::First), 1);
            }
            Form::Sattel => {
                assert_eq!(anzahl(Art::First), 1);
                // Je Giebel steigt ein Ortgang zum First und einer fällt ab.
                assert_eq!(anzahl(Art::Ortgang), 4);
            }
            _ => assert_eq!(f.len(), 1),
        }
    }
}

#[test]
fn ortgang_steht_mit_der_wahren_laenge_im_mengenbericht() {
    // Satteldach auf 10 × 6 m, 35°, ohne Überstand. Je Giebel zwei Schrägen
    // über 3 m: 2 · 6 / cos 35° = 14,649 m, im Grundriss nur 12 m.
    let r = vec![pt(0., 0.), pt(10., 0.), pt(10., 6.), pt(0., 6.)];
    let mut d = l_dach(Form::Sattel);
    d.teile = umriss::teile(&r, Form::Sattel, 35.).unwrap();
    d.umriss = r;
    d.ueberstand = 0.;
    let m = d.mengen().unwrap();
    let von = |a: Art| m.linien.iter().find(|x| x.0 == a).unwrap().1;
    near(von(Art::Ortgang), 12. / 35f64.to_radians().cos(), 1e-6);
    near(von(Art::Ortgang), 14.649, 1e-3);
    near(von(Art::First), 10., 1e-6);
    near(von(Art::Traufe), 20., 1e-6);
    let s = d.bericht(&Book::default()).unwrap();
    assert!(s.contains("Ortgang 14,65 m") || s.contains("Ortgang 14.65 m"), "{s}");
}

#[test]
fn dachkoerper_bilden_jede_ebene_genau_ab() {
    // Die ebene Dachfläche wird als Dachkörper mit First am Rand gespeichert.
    // Beide Richtungen der Steigung müssen dieselbe Höhe ergeben.
    let mut b = Book::default();
    let mut d = l_dach(Form::Kombiniert);
    d.id = neue_id();
    anwenden(&mut b, Aenderung::Neu(d.clone())).unwrap();
    let d = &daecher(&b)[0];
    let f = d.flaechen().unwrap();
    assert_eq!(d.flaechen.len(), f.len());
    for (x, id) in f.iter().zip(&d.flaechen) {
        let v = b.volumes.bodies.iter().find(|v| &v.id == id).unwrap();
        v.check().unwrap();
        let c = x.ring.iter().fold(Pt::default(), |s, p| s + *p) * (1. / x.ring.len() as f64);
        let probe = c + Pt::new(0.013, -0.007);
        let s = v.sections(v.z(&b), probe - Pt::new(1e-3, 0.), probe + Pt::new(1e-3, 0.));
        assert!(!s.is_empty());
        near(s[0].z0, x.ebene.at(probe - Pt::new(1e-3, 0.)), 1e-9);
        near(v.gross(), x.dachflaeche(), 1e-9);
    }
}

#[test]
fn neigung_form_und_kante_laufen_ueber_eine_ruecknehmbare_operation() {
    let mut p = Plan::new(&Default::default());
    p.replace(crate::beispiel::haus(), "Haus");
    let vorher = p.book.clone();
    let v = Vorgabe { form: Form::Kombiniert, ..Default::default() };
    let msg = p.dach_aus_gebaeude(pt(4., 4.), &v).unwrap();
    assert!(msg.contains("Walm mit Sattelanbau"), "{msg}");
    let d = daecher(&p.book)[0].clone();
    assert_eq!(d.teile.len(), 2);
    let flaechen = d.flaechen.len();
    assert!(flaechen >= 6);
    assert_eq!(p.book.volumes.bodies.len(), vorher.volumes.bodies.len() + flaechen);
    // Außenwandflucht: Achsen plus halbe Wanddicke 0,18 m.
    assert!(d.umriss.iter().any(|p| p.dist(pt(-0.18, -0.18)) < 1e-9), "{:?}", d.umriss);
    // Neigung ändern und zurücknehmen.
    p.dach_setzen(Aenderung::Neigung { dach: d.id.clone(), grad: 42. }).unwrap();
    assert_eq!(daecher(&p.book)[0].neigung(), 42.);
    p.history(false);
    assert_eq!(daecher(&p.book)[0].neigung(), 35.);
    // Kantenrolle: Giebel des Anbaus wird Traufe, das Dach wird zum Walm.
    p.dach_setzen(Aenderung::Kante { dach: d.id.clone(), teil: 1, kante: 1, rolle: Kante::Traufe }).unwrap();
    assert_eq!(daecher(&p.book)[0].teile[1].form(), Form::Walm);
    // Form wechseln.
    let msg = p.dach_setzen(Aenderung::Form { dach: d.id.clone(), form: Form::Flach }).unwrap();
    assert!(msg.contains("Flachdach"), "{msg}");
    assert_eq!(daecher(&p.book)[0].teile.len(), 1);
    p.history(false);
    p.history(false);
    assert_eq!(daecher(&p.book)[0].teile[1].kanten[1], Kante::Giebel);
    p.history(false);
    assert_eq!(p.book, vorher, "Strg+Z entfernt das Dach vollständig");
    // Unzulässige Neigung ändert nichts.
    assert!(p.dach_setzen(Aenderung::Neigung { dach: d.id.clone(), grad: 42. }).is_err());
}

#[test]
fn gauben_schneiden_die_dachflaeche_und_liefern_mengen() {
    let mut b = Book::default();
    let r = vec![pt(0., 0.), pt(10., 0.), pt(10., 8.), pt(0., 8.)];
    let mut d = l_dach(Form::Sattel);
    d.id = neue_id();
    d.umriss = r.clone();
    d.teile = umriss::teile(&r, Form::Sattel, 40.).unwrap();
    let id = d.id.clone();
    anwenden(&mut b, Aenderung::Neu(d)).unwrap();
    for (art, mitte) in [(Gaubenart::Schlepp, 3.), (Gaubenart::Sattel, 7.)] {
        anwenden(
            &mut b,
            Aenderung::Gaube {
                dach: id.clone(),
                gaube: Gaube {
                    id: String::new(),
                    art,
                    teil: 0,
                    kante: 0,
                    mitte,
                    abstand: 0.8,
                    breite: 1.8,
                    hoehe: 1.3,
                    neigung: if art == Gaubenart::Schlepp { 12. } else { 30. },
                },
            },
        )
        .unwrap();
    }
    let d = daecher(&b)[0].clone();
    let schnitte: usize = b.volumes.bodies.iter().map(|v| v.cuts.len()).sum();
    assert_eq!(schnitte, 2);
    let m = d.mengen().unwrap();
    let ta = 40f64.to_radians().tan();
    // Schleppgaube: Tiefe = Fronthöhe / (tan α − tan β).
    let tief = 1.3 / (ta - 12f64.to_radians().tan());
    near(m.gauben[0].1, 1.8 * tief / 12f64.to_radians().cos(), 1e-9);
    near(m.gauben[0].2, 1.8 * 1.3, 1e-9);
    let brutto: f64 = d.flaechen().unwrap().iter().map(|x| x.dachflaeche()).sum();
    near(m.dach, brutto - m.abzug, 1e-9);
    assert!(m.abzug > 0.);
    // 3D und Schnitt.
    let z = 0.;
    for g in &d.gauben {
        assert!(g.flaechen(&d, z).len() >= 6);
        let mut s = Vec::new();
        let c = g.oeffnung(&d).unwrap();
        let mitte = (c.lo + c.hi) * 0.5;
        g.spans(&d, z, mitte - Pt::new(0., 5.), mitte + Pt::new(0., 5.), &mut s);
        assert!(!s.is_empty());
        // Das Gaubendach liegt über der Dachfläche.
        let r = g.rahmen(&d).unwrap();
        assert!(s.iter().all(|x| x.z0 >= r.dach(0.8) - 1e-9));
    }
    // Zu steile Schleppgaube wird abgelehnt.
    let mut g = d.gauben[0].clone();
    g.neigung = 41.;
    assert!(anwenden(&mut b, Aenderung::Gaube { dach: id, gaube: g }).is_err());
}

/// Die Traufflucht des Anbaus liegt bei y = 1,5 und teilt die Westfläche des
/// Haupthauses nicht. Eine Gaube von y = 1,1 bis 2,9 hat dort Platz.
#[test]
fn gaube_ueber_der_anbautraufe_liegt_in_einer_durchgehenden_flaeche() {
    let mut b = Book::default();
    let mut d = l_dach(Form::Sattel);
    d.id = neue_id();
    let f = d.flaechen().unwrap();
    let west: Vec<_> = f.iter().filter(|x| (x.teil, x.kante) == (0, 3)).collect();
    assert_eq!(west.len(), 1, "{west:?}");
    near(west[0].grundflaeche(), 4.5 * 9., 1e-6);
    near(f.iter().map(|x| x.grundflaeche()).sum::<f64>(), 81. + 28., 1e-6);
    let id = d.id.clone();
    anwenden(&mut b, Aenderung::Neu(d)).unwrap();
    let gaube = |mitte: f64| Gaube {
        id: String::new(),
        art: Gaubenart::Schlepp,
        teil: 0,
        kante: 3,
        mitte,
        abstand: 0.7,
        breite: 1.8,
        hoehe: 0.8,
        neigung: 12.,
    };
    // Die Kante läuft von y = 8 nach y = 0.
    anwenden(&mut b, Aenderung::Gaube { dach: id.clone(), gaube: gaube(6.) }).unwrap();
    assert_eq!(b.volumes.bodies.iter().map(|v| v.cuts.len()).sum::<usize>(), 1);
    // Über den Ortgang hinaus bleibt sie abgelehnt.
    assert!(anwenden(&mut b, Aenderung::Gaube { dach: id, gaube: gaube(8.) }).is_err());
}

/// Ältere Dateien enthalten die Westfläche in zwei Stücken. Beim nächsten
/// Ändern rücken die Nummern auf, der Wandanschluss bleibt am Anbau.
#[test]
fn wandanschluss_folgt_der_flaeche_und_nicht_ihrer_nummer() {
    let mut b = Book::default();
    let mut d = l_dach(Form::Sattel);
    d.id = neue_id();
    anwenden(&mut b, Aenderung::Neu(d)).unwrap();
    let d = daecher(&b)[0].clone();
    let mut alt = b.volumes.bodies.clone();
    let west = alt.iter().position(|v| v.ring.iter().all(|q| q.x < 4. + 1e-6)).unwrap();
    let mut nord = alt[west].clone();
    for q in &mut alt[west].ring {
        q.y = q.y.min(1.5);
    }
    for q in &mut nord.ring {
        q.y = q.y.max(1.5);
    }
    alt.insert(west + 1, nord);
    for (n, v) in alt.iter_mut().enumerate() {
        v.id = d.flaechen_id(n);
    }
    let letzte = alt.len() - 1;
    let ring = &alt[letzte].ring;
    let ort = ring.iter().fold(Pt::default(), |s, q| s + *q) * (1. / ring.len() as f64);
    b.volumes.fit.as_mut().unwrap().daecher[0].flaechen = alt.iter().map(|v| v.id.clone()).collect();
    b.volumes.bodies = alt;
    let head = Some(crate::baukoerper::wandform::Head { roof: d.flaechen_id(letzte), gap: 0. });
    b.volumes.forms.0.insert(7, crate::baukoerper::wandform::Profile { head, ..Default::default() });
    anwenden(&mut b, Aenderung::Neigung { dach: d.id.clone(), grad: 36. }).unwrap();
    assert_eq!(b.volumes.bodies.len(), letzte);
    let roof = &b.volumes.forms.0[&7].head.as_ref().unwrap().roof;
    assert_eq!(*roof, d.flaechen_id(letzte - 1));
    let v = b.volumes.bodies.iter().find(|v| v.id == *roof).unwrap();
    assert!(super::flaechen::innen(&v.ring, ort));
}

#[test]
fn innenwaende_reichen_bis_zum_dach() {
    let mut p = Plan::new(&Default::default());
    p.replace(crate::beispiel::haus(), "Haus");
    let v = Vorgabe { form: Form::Kombiniert, ..Default::default() };
    p.dach_aus_gebaeude(pt(4., 4.), &v).unwrap();
    let id = daecher(&p.book)[0].id.clone();
    let vorher = p.book.clone();
    let msg = p.dach_waende_fuehren(&id).unwrap();
    // Wand 11 steht ganz unter der Nordfläche des Haupthauses.
    let head = p.book.volumes.forms.0.get(&11).and_then(|f| f.head.as_ref()).expect(&msg);
    assert!(daecher(&p.book)[0].flaechen.contains(&head.roof));
    // Wände unter Grat oder Kehle führt das Dach selbst.
    assert!(!msg.contains("Nicht angeschlossen"), "{msg}");
    assert!(super::wand::koepfe(&p.doc, &p.book).iter().any(|k| k.innen), "{msg}");
    p.history(false);
    assert_eq!(p.book, vorher);
}

#[test]
fn bericht_nennt_linien_schichten_und_ablaeufe() {
    let mut d = l_dach(Form::Kombiniert);
    d.ablaeufe = vec![Ablauf { id: "ablauf-a".into(), name: "Fallrohr".into(), ort: pt(12.5, 1.5), durchmesser: None }];
    let s = d.bericht(&Book::default()).unwrap();
    for soll in ["Kehle", "Grat", "First", "Dachziegel", "Fallrohr · Grundfläche 109,00 m²"] {
        assert!(s.contains(soll), "{soll} fehlt in\n{s}");
    }
}

/// IfcRoofTypeEnum folgt der Dachform. Ein Flachdach war früher ein Satteldach.
#[test]
fn ifc_nennt_die_dachform() {
    let faelle = [
        (Form::Flach, "FLAT_ROOF"),
        (Form::Pult, "SHED_ROOF"),
        (Form::Sattel, "GABLE_ROOF"),
        (Form::Walm, "HIP_ROOF"),
        (Form::Kombiniert, "HIP_ROOF"),
    ];
    for (form, soll) in faelle {
        let mut p = Plan::new(&eframe::egui::Context::default());
        p.replace(crate::beispiel::haus(), "IFC");
        let vorher = crate::ifc::write(&p.doc, &p.book, &p.book.meta).unwrap();
        p.dach_aus_gebaeude(pt(4., 4.), &Vorgabe { form, ..Default::default() }).unwrap();
        let nachher = crate::ifc::write(&p.doc, &p.book, &p.book.meta).unwrap();
        for art in ["FLAT_ROOF", "SHED_ROOF", "GABLE_ROOF", "HIP_ROOF"] {
            let mehr = |t: &str| t.matches(&format!(".{art}.")).count() as i64;
            let neu = if art == soll { daecher(&p.book)[0].flaechen.len() as i64 } else { 0 };
            assert_eq!(mehr(&nachher) - mehr(&vorher), neu, "{form:?} · {art}");
        }
    }
}
