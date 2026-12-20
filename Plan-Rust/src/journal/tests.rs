use super::*;
use crate::kern::{Kind, Pt};
use eframe::egui::Context;
#[test]
fn beide_geschosse_bleiben_ein_schritt_auch_nach_ansichtswechsel() {
    let mut p = Plan::new(&Context::default());
    let (d, b) = crate::wohnhaus::project().unwrap();
    p.show_residence(d.clone(), b.clone());
    assert!(probe::windows(&mut p, 30.).is_err());
    assert!(p.back.is_empty() && p.future.is_empty());
    assert_eq!(p.doc, d);
    assert_eq!(p.book, b);
    probe::windows(&mut p, 0.175).unwrap();
    assert_eq!(p.back.len(), 1);
    let s = &p.back[0];
    assert_eq!(s.row_count(), 2);
    assert_eq!(s.stored(), 4);
    assert_eq!(s.levels.iter().map(|l| l.level).collect::<Vec<_>>(), [1, 2]);
    assert!(s.check(&p.doc, &p.book, 0, 1).is_err());
    let good = p.record();
    assert!(p.switch_floor(2));
    let i = p.doc.items.iter().position(|v| v.id == 57).unwrap();
    let old = p.doc.items[i].sill;
    p.doc.items[i].sill += 0.1;
    let altered = p.record();
    assert!(p.apply_step(false).is_err());
    assert_eq!(p.doc, altered.doc);
    assert_eq!(p.book, altered.book);
    assert_eq!(p.back.len(), 1);
    assert!(p.future.is_empty());
    p.doc.items[i].sill = old;
    p.history(false);
    assert_eq!(p.doc, d);
    assert_eq!(p.book, b);
    assert_eq!(p.revision.current(), 0);
    p.history(true);
    assert_eq!(p.doc, good.doc);
    assert_eq!(p.book, good.book);
    p.history(false);
    probe::windows(&mut p, -0.1).unwrap();
    assert_eq!(p.revision.current(), 2);
    assert!(p.future.is_empty());
}
fn sample(list: &[u32]) -> Doc {
    Doc {
        items: list
            .iter()
            .map(|&id| Item {
                id,
                kind: Kind::Line,
                a: Pt::new(id as f64, 3.),
                b: Pt::new(id as f64, 7.),
                ..Item::default()
            })
            .collect(),
    }
}
#[test]
fn einfuegen_entfernen_umsortieren_und_neue_kennung() {
    let mut clock = Clock::default();
    let original = sample(&(1..=200).collect::<Vec<_>>());
    let old = Book::default();
    for mut d in [
        sample(&[]),
        sample(&[200, 1, 6, 9, 10, 170]),
        sample(&(0..=200).collect::<Vec<_>>()),
        sample(&(1..=200).rev().collect::<Vec<_>>()),
    ] {
        let mut b = Book::default();
        for v in &mut d.items {
            if v.id == 0 {
                v.id = 205
            }
        }
        crate::identitaet::reconcile(&original, &old, &d, &mut b);
        let s = Step::record(&original, &old, &d, &b, "Reihenfolge", &mut clock);
        if d.items.len() == 201 {
            assert_eq!(s.stored(), 1)
        }
        let target = d.clone();
        let last = b.clone();
        for _ in 0..3 {
            s.check(&d, &b, s.revisions[1], 1).unwrap();
            s.apply(&mut d, &mut b, 0);
            assert_eq!(d, original);
            assert_eq!(b, old);
            s.check(&d, &b, s.revisions[0], 0).unwrap();
            s.apply(&mut d, &mut b, 1);
            assert_eq!(d, target);
            assert_eq!(b, last);
        }
    }
}
#[test]
fn zufaellige_zeilenfolgen_mit_gleichzeitiger_wertaenderung() {
    let mut d = sample(&(1..101).collect::<Vec<_>>());
    let mut b = Book::default();
    let mut seed = 81515u32;
    let mut next = |lim: usize| {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        seed as usize % lim
    };
    let mut clock = Clock::default();
    for turn in 1..=200 {
        let mut change = d.clone();
        for k in 0..8 {
            let l = change.items.len();
            match next(4) {
                0 if l > 6 => {
                    change.items.remove(next(l));
                }
                1 => change
                    .items
                    .insert(next(l + 1), sample(&[1000 + turn * 10 + k]).items.remove(0)),
                2 => change.items[next(l)].a.x += 1.,
                _ => change.items.swap(next(l), next(l)),
            }
        }
        let mut dest = b.clone();
        crate::identitaet::reconcile(&d, &b, &change, &mut dest);
        let s = Step::record(&d, &b, &change, &dest, "Zufallsfolge", &mut clock);
        let before = (d.clone(), b.clone());
        s.apply(&mut d, &mut b, 1);
        assert_eq!(d, change);
        assert_eq!(b, dest);
        s.apply(&mut d, &mut b, 0);
        assert_eq!(d, before.0);
        assert_eq!(b, before.1);
        d = change;
        b = dest;
    }
}
#[test]
fn leeres_haus_zum_wohnhaus_und_zurueck_inklusive_wandwerte() {
    let mut d = Doc::default();
    let mut b = Book::default();
    let mut clock = Clock::default();
    let (a, t) = crate::wohnhaus::project().unwrap();
    let s = Step::record(&d, &b, &a, &t, "Haus", &mut clock);
    let initial = b.clone();
    s.apply(&mut d, &mut b, 1);
    assert_eq!(d, a);
    assert_eq!(b, t);
    assert!(b.house.is_some());
    b.house.as_mut().unwrap().switch(&mut d, 0);
    s.check(&d, &b, 1, 1).unwrap();
    s.apply(&mut d, &mut b, 0);
    assert_eq!(d, Doc::default());
    assert_eq!(b, initial);
    s.apply(&mut d, &mut b, 1);
    assert_eq!(d, a);
    assert_eq!(b, t);
}
#[test]
fn leere_und_geaenderte_wandbelegung_und_neue_teile_sind_unterscheidbar() {
    let mut d = crate::beispiel::haus();
    let mut b = Book::default();
    let mut clock = Clock::default();
    let mut t = b.clone();
    t.walls.insert(1, Default::default());
    let s = Step::record(&d, &b, &d, &t, "Aufbau", &mut clock);
    assert_eq!(s.stored(), 0);
    assert_eq!(s.meta.labels(), ["Wandaufbauten"]);
    s.apply(&mut d, &mut b, 1);
    assert_eq!(b, t);
    b.walls.remove(&1);
    assert!(s.check(&d, &b, 1, 1).is_err());
    b = t;
    s.apply(&mut d, &mut b, 0);
    assert!(b.walls.is_empty())
}
