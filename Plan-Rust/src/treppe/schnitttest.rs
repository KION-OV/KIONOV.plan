//! BIM-16 · Schnitt durch Formtreppen. Eingebunden in `schnittbild`.
use super::*;
use crate::schnitt::berechne;
use crate::treppe::{form::Form, probe};

fn schnitt(s: &Stair, a: Pt, b: Pt) -> Vec<Step> {
    steps(s, probe::HOEHE, &berechne(&Doc::default(), a, b))
}
/// Gemeinsame Regeln: steigend geordnet, Lage im Auftritt gültig.
fn pruefe(f: Form, run: &[Step]) {
    assert!(!run.is_empty(), "{f:?}");
    for t in run {
        assert!(t.u <= t.w + 1e-9, "{f:?} {t:?}");
        assert!(t.b > t.a, "{f:?} {t:?}");
    }
    for w in run.windows(2) {
        assert!(w[1].top > w[0].top, "{f:?} steigt nicht");
        assert!(w[1].a >= w[0].a - 1e-7, "{f:?} Reihenfolge");
    }
}

#[test]
fn laengsschnitt_durch_den_ersten_lauf_trifft_stufen_und_podest() {
    for f in probe::FORMEN {
        let s = probe::treppe(f);
        let teile = s.abschnitte();
        let run = schnitt(&s, Pt::new(0., -1.), Pt::new(0., 12.));
        pruefe(f, &run);
        // Erster Auftritt beginnt am Antritt, 1 m hinter Schnittbeginn.
        assert!((run[0].a - 1.).abs() < 1e-6, "{f:?} {:?}", run[0]);
        assert_eq!(run[0].j, 0);
        assert!((run[0].top - probe::oben(&s, 0)).abs() < 1e-9);
        assert!(run[0].u < 1e-9, "{f:?} Setzstufe am Antritt");
        if f.podest() {
            let p = teile.iter().position(|t| t.podest).unwrap();
            let last = run.last().unwrap();
            assert!(last.podest && last.j == p, "{f:?}");
            assert!((last.top - probe::oben(&s, p)).abs() < 1e-9, "{f:?} Podesthöhe");
            assert_eq!(run.iter().filter(|t| t.podest).count(), 1);
            // Alle Auftritte des ersten Laufs vor dem Podest.
            assert_eq!(run.len(), p + 1, "{f:?}");
        } else {
            assert!(run.iter().all(|t| !t.podest));
            // Keilstufen in der Wendung werden ebenfalls geschnitten.
            assert!(run.len() > 1);
        }
    }
}

#[test]
fn querschnitt_durch_das_podest_der_u_treppe_ist_waagrecht() {
    let s = probe::treppe(Form::UPodest);
    let teile = s.abschnitte();
    let p = teile.iter().position(|t| t.podest).unwrap();
    let (lo, hi) = teile[p].ecken.iter().fold(
        (Pt::new(f64::MAX, f64::MAX), Pt::new(f64::MIN, f64::MIN)),
        |(lo, hi), q| (Pt::new(lo.x.min(q.x), lo.y.min(q.y)), Pt::new(hi.x.max(q.x), hi.y.max(q.y))),
    );
    let y = (lo.y + hi.y) * 0.5;
    let run = schnitt(&s, Pt::new(lo.x - 1., y), Pt::new(hi.x + 1., y));
    assert_eq!(run.len(), 1, "{run:?}");
    let t = run[0];
    assert!(t.podest && t.j == p);
    assert!(((t.b - t.a) - (hi.x - lo.x)).abs() < 1e-6);
    assert!(((t.b - t.a) - (2. * s.width + 0.10)).abs() < 1e-6, "zwei Läufe und Auge");
}

#[test]
fn schnittbild_mit_formtreppe_im_haus() {
    let doc = crate::beispiel::haus();
    let mut house = House::new(&doc).unwrap();
    house.add(&doc, true).unwrap();
    let d = Stair::sample().start;
    for f in probe::FORMEN {
        let s = probe::verschoben(probe::treppe(f), d);
        let mut h = house.clone();
        h.stairs.push(s.clone());
        let total = h.z(1) - h.z(0);
        let book = Book {
            house: Some(h),
            ..Book::default()
        };
        let a = Pt::new(d.x, d.y - 1.);
        let p = berechne(&doc, a, Pt::new(d.x, d.y + 12.));
        let run = steps(&s, total, &p);
        pruefe(f, &run);
        // Das Schnittbild zeichnet die Treppe ohne Fehler.
        let _ = zeichne(&doc, &book, &p, None);
    }
}

/// BIM-27: Zwei Treppen im selben Geschosspaar. Sollwerte in
/// `Test/BIM-27/Referenzgrundlagen.md`.
#[test]
fn schnitt_quer_und_laengs_durch_zwei_treppen() {
    let doc = crate::beispiel::haus();
    let mut house = House::new(&doc).unwrap();
    house.add(&doc, true).unwrap();
    house.stairs = vec![Stair::sample(), crate::treppe::mehrfachtest::lauf_b()];
    house.check(&doc).unwrap();
    let quer = berechne(&doc, Pt::new(-1., 5.), Pt::new(13., 5.));
    // Die Decke zerfällt in drei Strecken, die Bodenplatte bleibt ganz.
    let decke = plate_spans(&house, 1, &quer);
    let laengen: Vec<f64> = decke.iter().map(|(a, b)| b - a).collect();
    assert_eq!(laengen.len(), 3, "{decke:?}");
    for (ist, soll) in laengen.iter().zip([8.21, 0.80, 0.79]) {
        assert!((ist - soll).abs() < 1e-7, "{laengen:?}");
    }
    assert_eq!(plate_spans(&house, 0, &quer).len(), 1);
    let total = house.z(1) - house.z(0);
    let book = Book {
        house: Some(house),
        ..Book::default()
    };
    // Der Längsschnitt trifft nur den eigenen Lauf und dessen Öffnung.
    for (n, x) in [(0, 10.65), (1, 8.75)] {
        let p = berechne(&doc, Pt::new(x, 9.), Pt::new(x, 1.));
        let h = book.house.as_ref().unwrap();
        for (m, s) in h.stairs.iter().enumerate() {
            let run = steps(s, total, &p);
            assert_eq!(run.len(), if m == n { s.rises - 1 } else { 0 });
        }
        assert_eq!(plate_spans(h, 1, &p).len(), 2);
        let _ = zeichne(&doc, &book, &p, None);
    }
    let _ = zeichne(&doc, &book, &quer, None);
}
