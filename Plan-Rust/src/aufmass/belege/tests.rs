use super::*;
use super::{
    eingabe::{Edit, Mode},
    probe::{enter, item},
    status::{Reading, State},
    verlauf::{Evidence, Gauge},
};
use eframe::egui::Context;
use Property::*;
fn house() -> Plan {
    let mut p = Plan::new(&Context::default());
    let (d, b) = crate::wohnhaus::project().unwrap();
    p.show_residence(d, b);
    p.linked = true;
    p
}
#[test]
fn jede_eigenschaft_hat_ihre_eigene_herkunft() {
    let p = house();
    let vals = bericht::values(&p, 122).unwrap();
    for q in &vals {
        q.validate().unwrap();
        let r = Reading::new(q, None);
        match q.field {
            Length => {
                assert_eq!(r.state, State::Measured);
                assert!(r.info().contains("M-02"));
                assert!(r.warning.contains("+27 mm"));
            }
            Net => {
                assert_eq!(r.state, State::Derived);
                assert!(r.info().contains("#125"));
                assert!(q.value.area().unwrap() > 0.)
            }
            _ => assert_eq!(r.state, State::Open),
        }
    }
    assert!(p.book.sources.is_empty());
    let q = item(&p, 125, Net).unwrap();
    let window = find(&p.doc, 125).unwrap();
    assert!((window.height * 2.8 - q.value.area().unwrap()).abs() < 1e-6);
}
#[test]
fn beleg_allein_bestaetigt_keine_fertigung() {
    let mut p = house();
    let q = item(&p, 127, Length).unwrap();
    let mut e = Edit::new(&q, &p.book, Mode::Confirm);
    e.note = "Muster · Protokoll im Büro.".into();
    let a = e.preview(&p).unwrap();
    assert!(a.changes.is_empty());
    e.commit(&mut p, &a).unwrap();
    let b = item(&p, 127, Length).unwrap();
    assert_eq!(b, q);
    assert!(Reading::new(&b, p.book.sources.latest(&b))
        .warning
        .contains("Fertigungsmaß"));
    assert!(p
        .book
        .survey
        .evaluate(&p.doc, &p.book)
        .iter()
        .any(|e| e.state == Check::Unverified));
}
#[test]
fn belegkette_abweisen_korrigieren_und_sichern() {
    let mut p = house();
    enter(&mut p, Core, Mode::Assume, "Kern verdeckt").unwrap();
    enter(&mut p, Fibre, Mode::Assume, "Dämmstoff unbekannt").unwrap();
    enter(&mut p, Core, Mode::Confirm, "Öffnung auf Blatt 3").unwrap();
    enter(&mut p, Core, Mode::Reject, "Falsche Wand").unwrap();
    let core = item(&p, 122, Core).unwrap();
    let s = &p.book.sources;
    assert_eq!(
        s.lineage(&core).iter().map(|q| q.seq).collect::<Vec<_>>(),
        [4, 3, 1]
    );
    assert_eq!(Reading::new(&core, s.latest(&core)).state, State::Open);
    let (_, copy) =
        crate::detail::decode(crate::detail::encode(&p.doc, &p.book).as_bytes()).unwrap();
    assert_eq!(copy.sources, *s);
    for idx in 0..5 {
        let mut bad = p.book.clone();
        let badrow = &mut bad.sources.0[2];
        match idx {
            0 => badrow.note.push_str(" nachträglich"),
            1 => badrow.prior = Some(2),
            2 => badrow.seq = 99,
            3 => badrow.basis.field = Height,
            _ => badrow.basis.subject.key = "item/123".into(),
        }
        assert!(bad.sources.validate().is_err());
        assert!(crate::detail::decode(crate::detail::encode(&p.doc, &bad).as_bytes()).is_err());
        assert!(p.try_commit_all(p.doc.clone(), bad, false).is_err());
    }
}
#[test]
fn pruefung_veraltet_und_alle_folgen_in_einem_schritt() {
    let mut p = house();
    enter(&mut p, Core, Mode::Confirm, "Prüfung an der Ostwand").unwrap();
    let b = item(&p, 122, Length).unwrap();
    let mut e = Edit::new(&b, &p.book, Mode::Change);
    let a = e.preview(&p).unwrap();
    assert!(a.changes.iter().any(|c| c.old.id == 122));
    let before = (p.doc.clone(), p.book.clone());
    e.note.push('X');
    assert!(e.commit(&mut p, &a).is_err());
    assert_eq!((&p.doc, &p.book), (&before.0, &before.1));
    e.note.pop();
    e.commit(&mut p, &a).unwrap();
    let q = item(&p, 122, Length).unwrap();
    assert_eq!(q.value.numeric(), Some(5973.));
    assert_ne!(q.location, b.location);
    let measurements = p.book.survey.evaluate(&p.doc, &p.book);
    assert_eq!(measurements[1].state, Check::Used);
    assert!(measurements[1].error_mm.unwrap().abs() < 1e-6);
    let accuracy = p.book.survey.accuracy(&measurements, Building);
    assert_eq!((accuracy.matching, accuracy.count), (1, 1));
    let mut renamed = p.book.survey.clone();
    renamed.observations[1].id = "Neue Nummer".into();
    assert_eq!(renamed.evaluate(&p.doc, &p.book)[1].state, Check::Used);
    renamed.observations[1].evidence = "Frische Kontrollmessung".into();
    assert_eq!(renamed.evaluate(&p.doc, &p.book)[1].state, Check::Moved);
    let wall = crate::app::find(&p.doc, 122).unwrap();
    renamed.observations[1].segment = Segment::element(wall, &p.book);
    assert_eq!(renamed.evaluate(&p.doc, &p.book)[1].state, Check::Within);
    let c = item(&p, 122, Core).unwrap();
    assert!(Reading::new(&c, p.book.sources.latest(&c)).stale);
    assert_eq!(p.book.survey, before.1.survey);
    assert!(e.commit(&mut p, &a).is_err());
    p.history(false);
    assert_eq!((&p.doc, &p.book), (&before.0, &before.1));
    p.history(true);
    assert_eq!(item(&p, 122, Length).unwrap(), q);
}
#[test]
fn formfehler_und_gescheiterte_serie_ohne_nebeneffekt() {
    let mut p = house();
    let q = item(&p, 125, Height).unwrap();
    let ok = Evidence::Distance {
        how: Gauge::Tape,
        um: 1234567,
        sigma: 2200,
    };
    for wrong in [
        Evidence::Distance {
            how: Gauge::Tape,
            um: -20,
            sigma: 2000,
        },
        Evidence::Distance {
            how: Gauge::Laser,
            um: 510000,
            sigma: 0,
        },
        Evidence::Adopt {
            how: Gauge::Tape,
            um: 1234567,
            sigma: 2200,
            before: Box::new(q.clone()),
        },
    ] {
        assert!(p
            .book
            .sources
            .batch(vec![
                (q.clone(), ok.clone(), "Muster".into()),
                (q.clone(), wrong, "Beleg".into())
            ])
            .is_err());
        assert!(p.book.sources.is_empty())
    }
    for note in ["", " ", " =Text", "Bild\nZeile", "Beleg\u{202e}X"] {
        assert!(p
            .book
            .sources
            .append(q.clone(), ok.clone(), note.into())
            .is_err());
    }
    assert!(p.book.sources.is_empty());
    p.book.sources.append(q.clone(), ok, "=4+3".into()).unwrap();
    let csv = bericht::files(&p, 125).unwrap();
    assert!(std::str::from_utf8(&csv[1].1).unwrap().contains("'=4+3"));
}
#[test]
fn eigene_korrektur_und_ki_original_getrennt() {
    let p = probe::prepared().unwrap();
    let b = item(&p, 122, CoreSize).unwrap();
    let r = Reading::new(&b, p.book.sources.latest(&b));
    assert_eq!(r.state, State::Agent);
    assert_eq!(r.source, "185 mm");
    assert_eq!(b.value.numeric(), Some(175.));
    assert!(r.info().contains("Synthetische Antwort"));
    assert!(r.warning.contains("korrigiert"));
    assert!(p
        .book
        .sources
        .latest(&item(&p, 121, Core).unwrap())
        .is_none());
}
#[test]
fn vorbereiteter_stand_passt_in_den_ueblichen_stapel() {
    // 2 MB reserviert Windows für den Hauptthread, ebenso Rust für neue Threads.
    // Die feste Größe gilt unabhängig von RUST_MIN_STACK.
    std::thread::Builder::new()
        .stack_size(2 * 1024 * 1024)
        .spawn(|| {
            let p = probe::prepared().unwrap();
            assert_eq!(
                item(&p, 122, CoreSize).unwrap().value.numeric(),
                Some(175.)
            );
        })
        .unwrap()
        .join()
        .unwrap();
}
#[test]
fn kopie_und_ersatz_erben_nichts() {
    let mut p = house();
    enter(&mut p, Core, Mode::Confirm, "Kern an #122").unwrap();
    let mut d = p.doc.clone();
    let mut i = find(&d, 122).unwrap().clone();
    i.id = 9901;
    i.a.x += 60.;
    i.b.x += 60.;
    d.items.push(i.clone());
    p.commit(d);
    assert!(p
        .book
        .sources
        .latest(&item(&p, i.id, Core).unwrap())
        .is_none());
    let mut b = p.book.clone();
    b.sources
        .append(
            item(&p, i.id, Core).unwrap(),
            Evidence::Confirm,
            "Nur am Original".into(),
        )
        .unwrap();
    p.try_commit_all(p.doc.clone(), b, false).unwrap();
    let original = item(&p, i.id, Core).unwrap();
    let mut d = p.doc.clone();
    d.items.retain(|q| q.id != i.id);
    p.commit(d);
    let mut d = p.doc.clone();
    d.items.push(i.clone());
    p.commit(d);
    let fresh = item(&p, i.id, Core).unwrap();
    assert_ne!(original.subject.key, fresh.subject.key);
    assert!(p.book.sources.latest(&fresh).is_none());
    assert!(p.book.sources.latest(&original).is_some());
}
