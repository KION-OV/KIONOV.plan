use super::*;
use crate::kern::{Item, Kind, Pt};
#[test]
fn two_windows_in_corner_separate_net_and_bill() {
    let mut doc = Doc::default();
    for (x, y, u, v) in [
        (0., 0., 6., 0.),
        (6., 0., 6., 4.),
        (6., 4., 0., 4.),
        (0., 4., 0., 0.),
    ] {
        doc.items.push(Item {
            id: doc.items.len() as u32 + 1,
            kind: Kind::Wall,
            a: Pt::new(x, y),
            b: Pt::new(u, v),
            height: 3.,
            thick: 0.21,
            ..Default::default()
        });
    }
    for (no, x, w) in [(5, 0.6, 1.), (6, 3., 2.)] {
        doc.items.push(Item {
            id: no,
            kind: Kind::Window,
            a: Pt::new(x, 0.),
            b: Pt::new(x + w, 0.),
            sill: 0.9,
            height: 1.,
            host: 1,
            ..Default::default()
        });
    }
    crate::kern::validate(&doc).unwrap();
    let items = rows(&doc, &Book::default());
    let rate = Rate {
        unit: Some(100.),
        currency: "EUR".into(),
        source: "Eigener Übungspreis".into(),
        date: "2026-12-12".into(),
        threshold: 1.2,
    };
    let geom = items
        .iter()
        .filter(|r| r.phase == 0)
        .map(|r| r.base)
        .sum::<f64>();
    let bill = items
        .iter()
        .filter(|r| r.phase == 0)
        .map(|r| r.billed(&rate))
        .sum::<f64>();
    // Zur Nettofläche kommen die beiden Wangen und der Sturz je Fenster.
    // Der Sturz läuft durch, die Wangen enden jeweils unter dem Sturz.
    let s = crate::detail::Spec::for_wall(210.);
    let a = (s.gap + s.overlap) as f64 / 1000.;
    let r = s.recess as f64 / 1000.;
    let i = s.inside as f64 / 1000.;
    let returns = |w: f64| {
        (r - 0.003) * a * (2. * (1. - a) + w)
            + (0.21 - r - s.frame as f64 / 1000.) * i * (2. * (1. - i) + w)
    };
    let check = (20. * 3. - 3.) * 0.21 + returns(1.) + returns(2.);
    assert!((geom - check).abs() < 1e-6, "{geom} vs {check}");
    assert!((bill - geom - 0.21).abs() < 1e-6);
    let mut c = Costs::default();
    for r in &items {
        if r.phase == 0 {
            c.rates.insert(r.key.clone(), rate.clone());
        }
    }
    let files = publish(&items, &c, &Book::default()).unwrap();
    let csv = String::from_utf8_lossy(&files[0].1);
    assert_eq!(csv.matches(";offen;").count(), 2);
    assert!(csv.contains("5 = 1,00000 m²"));
}
#[test]
fn price_gaps_currencies_and_date_guard() {
    assert!(date_ok("2024-02-29"));
    assert!(!date_ok("2026-02-29"));
    assert!(!date_ok("2026-02-30"));
    let mut v = Rate {
        unit: Some(22.5),
        currency: "CHF".into(),
        source: "".into(),
        date: "2026-12-12".into(),
        threshold: 0.,
    };
    assert!(v.check().is_err());
    v.source = "Angebot 7".into();
    v.check().unwrap();
    assert!(quote("=1+1").contains("'="));
}
#[test]
fn prices_and_separate_demolition_survive_reload() {
    let c = Context::default();
    let mut p = Plan::new(&c);
    p.sample_phases();
    let list = rows(&p.doc, &p.book);
    assert!(
        (list
            .iter()
            .filter(|r| r.phase == 2)
            .map(|r| r.base)
            .sum::<f64>()
            - 1.584)
            .abs()
            < 1e-8
    );
    p.sample_costs();
    let mut b = p.book.clone();
    b.costs = p.costs.draft.clone();
    let (_, loaded) = crate::detail::decode(crate::detail::encode(&p.doc, &b).as_bytes()).unwrap();
    assert_eq!(b.costs, loaded.costs);
    assert!(!b.costs.is_empty());
    for size in [vec2(1024., 620.), vec2(1440., 900.)] {
        let out = c.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                ..Default::default()
            },
            |c| p.costs_ui(c),
        );
        assert!(!out.shapes.is_empty());
        assert!(p.costs.open);
    }
}
