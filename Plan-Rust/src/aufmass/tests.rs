use super::*;

#[test]
fn sichtwarnung_sperrt_die_skalierung_auch_bei_exakter_laenge() {
    let mut a = test(1, Scale, 1., 1000.);
    a.frame = "Bildraum · 123".into();
    a.id = "bildmass-123-1-2".into();
    let mut b = test(2, Building, 2., 2000.);
    b.frame = a.frame.clone();
    b.id = "bildmass-123-3-4".into();
    b.sight = Some("Punkt 3 · Tiefensprung".into());
    let mut s = Survey::default();
    s.add(a).unwrap();
    s.add(b.clone()).unwrap();
    let result = Survey::assess(&b, &s.scales(), None);
    assert_eq!(result.state, Check::Sight);
    assert_eq!(result.error_mm, Some(0.));
    assert_eq!(s.accuracy(&[result.clone(), result], Building).matching, 0);
    b.role = Scale;
    assert!(b.validate().is_err());
    b.role = Building;
    b.id = "feld-3-4".into();
    b.frame = "Lokal".into();
    assert!(b.validate().is_err());
}

fn test(id: u32, role: Role, length: f64, mm: f64) -> SurveyObservation {
    SurveyObservation {
        mobile: None,
        sight: None,
        id: format!("test-{id}"),
        role,
        source: Source::Tape,
        frame: "Raum 1".into(),
        evidence: format!("Messblatt 7, Zeile {id}"),
        location: "EG · Test".into(),
        segment: Segment::Points {
            a: [0.; 3],
            b: [length, 0., 0.],
            metric: false,
        },
        measured_mm: mm,
        sigma_mm: 1.,
        verification: None,
    }
}
#[test]
fn richtung_und_id_duerfen_kontrolle_nicht_verdoppeln() {
    let mut s = Survey::default();
    s.add(test(1, Scale, 2., 4000.)).unwrap();
    let mut duplicate = test(2, Building, 2., 4000.);
    duplicate.segment = Segment::Points {
        a: [2., 0., 0.],
        b: [0.; 3],
        metric: false,
    };
    assert!(s.add(duplicate).is_err());
    let mut same = test(2, Building, 5., 10000.);
    same.evidence = " MESSBLATT   7, Zeile 1 ".trim().into();
    assert!(s.add(same).is_err());
    assert!(s.add(test(1, Detail, 3., 6000.)).is_err());
    assert_eq!(s.observations.len(), 1);
    let mut other = test(3, Building, 5., 10000.);
    other.frame = "Raum 2".into();
    s.add(other).unwrap();
    let q = s.evaluate(&Doc::default(), &Book::default());
    assert_eq!(q[1].state, Check::Unscaled);
    assert_eq!(s.accuracy(&q, Building).missing, 1);
    assert_eq!(s.accuracy(&q, Building).ratio(), Some(0.));
    assert_eq!(s.accuracy(&q, Detail).ratio(), None);
}
#[test]
fn bekannter_raum_kontrolle_ist_vom_massstab_unabhaengig() {
    let mut s = Survey::default();
    s.add(test(1, Scale, 2., 4000.)).unwrap();
    s.add(test(2, Building, 2.5, 5020.)).unwrap();
    let mut diagonal = test(3, Building, 1., 6410.);
    diagonal.segment = Segment::Points {
        a: [0.; 3],
        b: [2., 2.5, 0.],
        metric: false,
    };
    s.add(diagonal).unwrap();
    s.add(test(4, Detail, 0.15, 305.)).unwrap();
    s.add(test(5, Detail, 0.10, 205.01)).unwrap();
    let mut uncertain = test(6, Detail, 0.50, 1000.);
    uncertain.sigma_mm = 8.;
    s.add(uncertain).unwrap();
    let q = s.evaluate(&Doc::default(), &Book::default());
    assert_eq!(q[0].state, Check::Fit);
    assert!((q[2].predicted_mm.unwrap() - 41_f64.sqrt() * 1000.).abs() < 1e-8);
    assert_eq!(q[1].error_mm, Some(-20.));
    assert_eq!(s.accuracy(&q, Building).matching, 2);
    assert_eq!(s.accuracy(&q, Building).count, 2);
    assert_eq!(s.accuracy(&q, Detail).matching, 1);
    assert_eq!(q[4].state, Check::Outside);
    assert_eq!(q[5].state, Check::Uncertain);
    s.observations[2].measured_mm = 500.;
    assert_eq!(s.scales()["raum 1"], 2.);
    assert_eq!(
        s.evaluate(&Doc::default(), &Book::default())[2].state,
        Check::Outside
    );
}
#[test]
fn kontrollquote_95_prozent_mit_genau_einer_ueberschreitung() {
    let mut s = Survey::default();
    s.add(test(1, Scale, 1., 1000.)).unwrap();
    for i in 2..22 {
        let d = i as f64;
        s.add(test(i, Building, d, d * 1000. + d)).unwrap();
    }
    let report = s.evaluate(&Doc::default(), &Book::default());
    let r = s.accuracy(&report, Building);
    assert_eq!(r.ratio(), Some(95.));
    assert_eq!(r.p95, Some(20.));
}
#[test]
fn gewichtete_referenzen_und_defekte_eingaben() {
    let mut s = Survey::default();
    s.add(test(1, Scale, 1., 2000.)).unwrap();
    let mut second = test(2, Scale, 2., 4004.);
    second.sigma_mm = 2.;
    s.add(second).unwrap();
    assert!((s.scales()["raum 1"] - 2.001).abs() < 1e-10);
    for mm in [f64::NAN, f64::INFINITY, 0., -0.1] {
        assert!(s.add(test(3, Building, 3., mm)).is_err());
    }
    let mut bad = test(3, Building, 3., 6000.);
    bad.sigma_mm = -1.;
    assert!(s.add(bad).is_err());
    let mut invalid = test(4, Fabrication, 3., 6000.);
    invalid.verification = Some("Handaufmaß".into());
    assert!(s.add(invalid.clone()).is_err());
    if let Segment::Points { metric, .. } = &mut invalid.segment {
        *metric = true;
    }
    invalid.frame = "Plan".into();
    invalid.source = Source::Photo;
    invalid.verification = Some("Nachweis".into());
    assert!(s.add(invalid).is_err());
    assert_eq!(s.observations.len(), 2);
}
#[test]
fn bauteile_sind_revisionssicher_und_jedes_fertigungsmass_bleibt_einzeln() {
    let (d, mut b) = crate::wohnhaus::project().unwrap();
    let survey = &mut b.survey;
    let last = survey.observations.last_mut().unwrap();
    assert_eq!(last.role, Fabrication);
    last.verification = Some("Synthetische Gegenprobe M04-A".into());
    let after = |doc: &Doc, book: &Book| book.survey.evaluate(doc, book).last().unwrap().state;
    assert_eq!(after(&d, &b), Check::Confirmed);
    let mut changed = d.clone();
    changed.items.iter_mut().find(|i| i.id == 127).unwrap().b.y += 0.001;
    assert_eq!(after(&changed, &b), Check::Unverified);
    let i = changed.items.iter_mut().find(|i| i.id == 127).unwrap();
    i.a.y += 0.001;
    assert_eq!(after(&changed, &b), Check::Unverified);
    changed.items.retain(|i| i.id != 127);
    assert_eq!(after(&changed, &b), Check::Missing);
    let mut other = b.clone();
    crate::identitaet::reconcile(&changed, &b, &d, &mut other);
    assert_eq!(after(&d, &other), Check::Missing);
    let bytes = crate::detail::encode(&d, &b);
    let (_, loaded) = crate::detail::decode(bytes.as_bytes()).unwrap();
    assert_eq!(loaded.survey, b.survey);
    let report = String::from_utf8(loaded.survey.report_csv(&d, &loaded)).unwrap();
    assert!(report.contains("Vor Ort dokumentiert"));
}
#[test]
fn bestand_ist_von_der_auswertung_getrennt() {
    let mut p = Plan::new(&eframe::egui::Context::default());
    let (d, b) = crate::wohnhaus::project().unwrap();
    p.show_residence(d, b);
    let s = p.book.survey.clone();
    let q = s.evaluate(&p.doc, &p.book);
    assert_eq!(q[0].state, Check::Within);
    assert_eq!(q[1].state, Check::Outside);
    assert_eq!(q[2].state, Check::Within);
    assert_eq!(q[3].state, Check::Unverified);
    assert!(p.execute(&[crate::kern::Op::Delete { id: 125 }]));
    assert_eq!(s, p.book.survey);
    assert_eq!(s.evaluate(&p.doc, &p.book)[2].state, Check::Missing);
    p.history(false);
    assert_eq!(s.evaluate(&p.doc, &p.book)[2].state, Check::Within);
    let files = crate::ausgabe::package(&p.doc, &p.book).unwrap();
    assert!(!files.iter().any(|(name, _)| name.contains("Messungen")));
}
