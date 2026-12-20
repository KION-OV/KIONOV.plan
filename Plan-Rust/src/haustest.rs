//! Modell, Wirkung der Änderung und Erhalt der Nebenarbeit.
use crate::{
    app::{find, Plan, Tool},
    detail::{decode, encode, Basis, Book, Cut, Draft},
    ebenen::{revise, Edit},
    kern::{Doc, Kind, Op, Pt},
    platte,
};
use eframe::egui::{vec2, Context, Pos2, RawInput, Rect};
fn demo() -> (Context, Plan) {
    let c = Context::default();
    let mut p = Plan::new(&c);
    p.sample_house();
    (c, p)
}
fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 0.000001, "{a} <> {b}")
}
#[test]
fn direct_and_agent_paths_address_same_slab() {
    let (c, mut p) = demo();
    let id = p.plate_wall(1).unwrap();
    assert_eq!(id, 42);
    assert_eq!(p.auto_plate(&c, 1).unwrap(), id);
    p.open_detail(id);
    assert_eq!(p.book.index(), 1);
    assert!(p.ng.open);
    assert_eq!(p.ng.id, id);
    assert!(!p.dirty());
}
#[test]
fn eg_changes_floor_plate_and_top_only_after_apply() {
    let (c, mut p) = demo();
    let mut e = Edit::from(p.book.house.as_ref().unwrap());
    e.height = 3.15;
    let r = revise(&p.doc, &p.book, &e).unwrap();
    assert_eq!(r.walls, 12);
    near(p.book.house.as_ref().unwrap().z(1), 3.33);
    near(r.book.house.as_ref().unwrap().z(1), 3.48);
    near(r.book.house.as_ref().unwrap().top(), 6.43);
    assert_eq!(find(&r.doc, 19), find(&p.doc, 19));
    assert_ne!(find(&r.doc, 6), find(&p.doc, 6));
    p.apply_revision(&c, r, false);
    p.switch_floor(1);
    near(find(&p.doc, 42).unwrap().height, 2.75);
    p.history(false);
    assert!(!p.dirty());
    p.history(true);
    near(p.book.house.as_ref().unwrap().top(), 6.43)
}
#[test]
fn drawing_in_eg_and_og_preserves_hosts_and_details() {
    let (_, mut p) = demo();
    assert!(p.switch_floor(1));
    assert!(!p.dirty());
    let b = Basis::read(&p.doc, 55).unwrap();
    let mut s = p.book.spec(&b);
    s.projection = 70.;
    p.edit_spec(&b, s);
    assert!(p.approve_detail(55));
    p.switch_floor(0);
    p.tool(Tool::Box);
    p.place(Pt::new(0., 14.));
    p.place(Pt::new(4., 18.));
    let wall = p.doc.items[p.doc.items.len() - 4].id;
    assert!(wall > 72);
    p.tool(Tool::Draw(Kind::Window));
    p.place(Pt::new(2., 14.));
    assert_eq!(p.doc.items.last().unwrap().host, wall);
    assert_eq!(p.book.windows[&55].projection, 70.);
    let (doc, book) = decode(encode(&p.doc, &p.book).as_bytes()).unwrap();
    assert_eq!(doc, p.doc);
    assert_eq!(book, p.book);
    p.switch_floor(1);
    assert_eq!(find(&p.doc, 55).unwrap().host, 42);
    assert!(find(&p.doc, wall).is_none());
}
#[test]
fn height_rejects_window_collision_and_preserves_partial_wall() {
    let (_, mut p) = demo();
    let mut e = Edit::from(p.book.house.as_ref().unwrap());
    e.height = 2.2;
    let before = p.doc.clone();
    assert!(revise(&p.doc, &p.book, &e).is_err());
    assert_eq!(before, p.doc);
    let mut item = find(&p.doc, 11).unwrap().clone();
    item.height = 1.2;
    assert!(p.execute(&[Op::Set { item }]));
    e.height = 3.5;
    let revision = revise(&p.doc, &p.book, &e).unwrap();
    near(find(&revision.doc, 11).unwrap().height, 1.2);
    assert_eq!(revision.walls, 11);
    let mut item = find(&p.doc, 6).unwrap().clone();
    item.height = 3.8;
    assert!(!p.execute(&[Op::Set { item }]));
}
#[test]
fn level_edit_during_work_never_rebases_a_proposal() {
    let (c, mut p) = demo();
    let id = p.auto_plate(&c, 1).unwrap();
    assert_eq!(id, 42);
    let mut d = p.ng.briefs[&id].clone();
    assert_eq!(d.base.wall, 42);
    assert!(d.fresh(&p.doc, &p.book));
    let mut e = Edit::from(p.book.house.as_ref().unwrap());
    e.height = 3.15;
    let rev = revise(&p.doc, &p.book, &e).unwrap();
    p.apply_revision(&c, rev, false);
    assert!(!d.fresh(&p.doc, &p.book));
    p.switch_floor(1);
    d.spec.impact = 40.;
    assert!(d.checked(&p.doc, &p.book).is_err());
    p.ng.clear_queue();
}
#[test]
fn linked_plate_updated_globally_and_undo_restores_everything() {
    let (_, mut p) = demo();
    p.open_detail(42);
    assert_eq!(p.ng.cut, Cut::Slab);
    let before = p.book.clone();
    let b = Basis::read(&p.doc, 42).unwrap();
    let mut draft = Draft::new(&p.book, b);
    draft.spec.impact = 50.;
    draft.spec.slab = 240.;
    assert!(draft.changes().iter().any(|s| s.contains("+3,365")));
    p.ng.drafts.insert(42, draft);
    assert!(p.approve_detail(42));
    near(p.book.house.as_ref().unwrap().z(1), 3.365);
    let other = p.book.spec(&Basis::read(&p.doc, 40).unwrap());
    assert_eq!(other.slab, 240.);
    assert_eq!(other.impact, 50.);
    p.history(false);
    assert_eq!(p.book, before);
}
#[test]
fn create_from_blank_copy_and_empty_third_floor() {
    let (_, mut p) = demo();
    p.replace(Doc::default(), "Platten");
    assert!(p.create_building(None).is_err());
    p.tool(Tool::Box);
    p.place(Pt::new(0., 0.));
    p.place(Pt::new(7., 6.));
    p.create_building(None).unwrap();
    p.create_building(Some(true)).unwrap();
    assert_eq!(p.book.index(), 1);
    assert_eq!(p.doc.items.len(), 4);
    p.create_building(Some(false)).unwrap();
    assert_eq!(p.book.index(), 2);
    assert!(p.doc.items.is_empty());
    let h = p.book.house.as_ref().unwrap();
    near(platte::flaeche(&h.levels[2].plate.outline), 42.);
    h.check(&p.doc).unwrap();
    p.open_section();
    let prof = p.profile();
    let s = crate::schnittbild::zeichne(&p.doc, &p.book, &prof, None)
        .0
        .svg_body();
    assert!(!s.contains("NaN"));
}
#[test]
fn invalid_nested_plans_and_contours_are_rejected() {
    let (_, mut p) = demo();
    let before = p.book.clone();
    p.book.house.as_mut().unwrap().levels[1].plan.items[0].id = 1;
    assert!(decode(encode(&p.doc, &p.book).as_bytes()).is_err());
    p.book = before;
    p.book.house.as_mut().unwrap().roof.outline.swap(0, 2);
    assert!(decode(encode(&p.doc, &p.book).as_bytes()).is_err());
    let plain = crate::beispiel::haus();
    let old = encode(&plain, &Book::default());
    assert_eq!(decode(old.as_bytes()).unwrap(), (plain, Book::default()));
}
#[test]
fn ui_across_views_and_bounds() {
    let (c, mut p) = demo();
    for size in [vec2(1024., 620.), vec2(1440., 900.)] {
        for stage in 0..5 {
            match stage {
                0 => {
                    p.tool(Tool::Select);
                    p.perspective = true
                }
                1 => p.open_section(),
                2 => {
                    p.open_detail(42);
                }
                3 => {
                    p.tool(Tool::Select);
                    p.switch_floor(0);
                }
                _ => {
                    p.open_section();
                    p.switch_floor(1);
                }
            }
            for _ in 0..2 {
                let _ = c.run(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                        ..Default::default()
                    },
                    |ctx| p.ui(ctx),
                );
            }
            assert!(p.area.is_positive());
            assert!(p.area.width() > 400.);
        }
    }
}
