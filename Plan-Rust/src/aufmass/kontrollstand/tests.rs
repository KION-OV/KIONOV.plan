use super::probe::*;
use super::*;
use eframe::egui::Context;
fn house() -> Plan {
    let mut p = Plan::new(&Context::default());
    trial(&mut p).unwrap();
    p
}
#[test]
fn drei_stufen_und_keine_leere_bestaetigung() {
    let mut p = house();
    let x = Study::new(&p, None).unwrap();
    let b = &x.tests[0];
    assert_eq!(b.count.matching, 1);
    assert_eq!(b.count.tests, 2);
    assert_eq!(b.count.above, 1);
    assert_eq!(b.rows[0].obs.id, "WH-122");
    assert!(!b.count.enough(Building));
    assert_eq!(x.tests[2].rows[0].status(), "Vor Ort prüfen");
    assert!(request(&p, Fabrication).is_err());
    request(&p, Detail).unwrap().run(&mut p).unwrap();
    assert!(Study::new(&p, None).unwrap().tests[1].approved());
    assert!(request(&p, Detail).is_err());
    p.book.survey = Survey::default();
    for r in ROLES {
        assert!(request(&p, r).is_err())
    }
    assert!(!Study::new(&p, None).unwrap().tests[1].approved());
}
#[test]
fn ziel_bei_neunzehn_und_sperre_bei_achtzehn_oder_unsicherheit() {
    let mut p = house();
    for role in [Building, Detail] {
        p.book.survey = sample(role, 1);
        let q = &Study::new(&p, None).unwrap().tests[index(role)];
        assert!(q.count.enough(role));
        assert_eq!(q.count.p95, role.limit());
        assert_eq!(q.count.matching, 19);
        assert!(q.synthetic);
        let stale = request(&p, role).unwrap();
        p.book.survey.observations[0].sigma_mm = role.limit().unwrap() + 1.;
        assert!(request(&p, role).is_err() && stale.run(&mut p).is_err());
        p.book.survey = sample(role, 2);
        let q = &Study::new(&p, None).unwrap().tests[index(role)];
        assert!(q.count.p95 > role.limit());
        assert_eq!(q.count.matching, 18);
        assert!(request(&p, role).is_err());
    }
}
#[test]
fn massstab_ist_kein_kontrollmass_und_aendert_nur_die_betroffene_gruppe() {
    let mut p = house();
    let mut s = sample(Detail, 0);
    for o in &mut s.observations {
        let Segment::Points { metric, .. } = &mut o.segment else {
            panic!()
        };
        *metric = false;
    }
    let mut scale = s.observations[0].clone();
    scale.role = Scale;
    scale.id = "REF-1".into();
    scale.measured_mm = 2000.;
    scale.evidence = "Skalierung".into();
    scale.segment = Segment::Points {
        a: [0.; 3],
        b: [2., 0., 0.],
        metric: false,
    };
    p.book.survey = s;
    assert!(request(&p, Detail).is_err());
    p.book.survey.add(scale).unwrap();
    let mut extra = p.book.survey.observations[0].clone();
    extra.frame = "Süd".into();
    extra.id = "test-33".into();
    extra.evidence = "Andere Messung".into();
    p.book.survey.add(extra).unwrap();
    assert!(request(&p, Detail).is_err());
    let selected = |p: &Plan| Study::new(p, Some("Ansicht Ost".into())).unwrap();
    let q = selected(&p);
    assert_eq!(q.tests[1].count.tests, 20);
    assert_eq!(q.tests[1].scales.len(), 1);
    let r = Request::new(&q, Detail, "Prüfperson", "2026-12-13", "Nur Test", None).unwrap();
    r.run(&mut p).unwrap();
    assert!(selected(&p).tests[1].approved());
    p.book.survey.observations[21].measured_mm += 100.;
    assert!(selected(&p).tests[1].approved());
    p.book.survey.observations[20].measured_mm += 2.;
    assert!(!selected(&p).tests[1].approved());
}
#[test]
fn lage_kritische_masskontrolle_und_pruefsumme() {
    let mut p = house();
    p.book.survey.observations[3].verification = Some("Musterbeleg A".into());
    request(&p, Fabrication).unwrap().run(&mut p).unwrap();
    let signed = p.book.inspections.clone();
    assert!(Study::new(&p, None).unwrap().tests[2].approved());
    assert!(p.execute(&[crate::kern::Op::Move {
        id: 127,
        dx: 0.,
        dy: 0.125
    }]));
    let q = &Study::new(&p, None).unwrap().tests[2];
    assert!(q.rows[0].moved);
    assert!(q.rows[0].error_mm.unwrap().abs() < 1e-8);
    assert!(!q.approved());
    assert!(request(&p, Fabrication).is_err());
    p.history(false);
    assert!(Study::new(&p, None).unwrap().tests[2].approved());
    let mut b = p.book.clone();
    b.inspections.0[0].note.push('X');
    assert!(b.inspections.validate().is_err());
    assert!(p.try_commit_all(p.doc.clone(), b, false).is_err());
    assert_eq!(p.book.inspections, signed);
}
#[test]
fn baupunkt_und_bauteil_auf_derselben_strecke_nicht_doppelt_freigeben() {
    let mut p = house();
    let mut o = p.book.survey.observations[2].clone();
    o.id = "neu".into();
    o.evidence = "Verschiedene Quellen".into();
    o.segment = Segment::Points {
        a: [16., 5.6, 0.72],
        b: [16., 2.8, 0.72],
        metric: true,
    };
    p.book.survey.add(o).unwrap();
    let s = Study::new(&p, None).unwrap();
    assert!(s.tests[1].rows.iter().all(|v| v.duplicate));
    assert!(request(&p, Detail).is_err())
}
#[test]
fn verschobene_oeffnung_und_zurueckgewiesene_messung_bleiben_offen() {
    let mut p = house();
    assert!(p.execute(&[crate::kern::Op::Move {
        id: 125,
        dx: 0.,
        dy: 0.125
    }]));
    let q = &Study::new(&p, None).unwrap().tests[1];
    assert!(q.rows[0].moved);
    assert!(q.count.not_ready > 0);
    assert_eq!(
        p.book.survey.evaluate(&p.doc, &p.book)[2].state,
        Check::Moved
    );
    assert!(request(&p, Detail).is_err());
    p.history(false);
    assert!(request(&p, Detail).is_ok());
}
