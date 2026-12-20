use super::*;
use crate::{detail, geschossende, ifc, ifc_check, mengen, raum};
use eframe::egui::Context;

#[test]
fn desktop_dialogs_fit_and_stack_properties_in_a_column() {
    use eframe::egui::{vec2, Pos2, RawInput, Rect, Shape};
    for size in [vec2(1024., 620.), vec2(1440., 900.)] {
        for stairs in [false, true] {
            let ctx = Context::default();
            let mut plan = Plan::new(&ctx);
            plan.sample_house();
            if stairs {
                plan.sample_turns();
            } else {
                plan.sample_volumes();
                plan.open_volumes();
            }
            let screen = Rect::from_min_size(Pos2::ZERO, size);
            let mut frame = |i: usize| {
                ctx.run(
                    RawInput {
                        screen_rect: Some(screen),
                        time: Some(i as f64 / 30.),
                        focused: true,
                        ..Default::default()
                    },
                    |ctx| plan.volumes_ui(ctx),
                )
            };
            for i in 0..6 {
                frame(i);
            }
            let shapes = frame(6).shapes;
            let locate = |needle: &str| {
                shapes
                    .iter()
                    .find_map(|s| {
                        let Shape::Text(t) = &s.shape else {
                            return None;
                        };
                        let rect = Rect::from_min_size(t.pos, t.galley.size());
                        (t.galley.text() == needle
                            && screen.contains_rect(rect)
                            && s.clip_rect.expand(1.).contains_rect(rect))
                        .then_some(rect)
                    })
                    .unwrap_or_else(|| panic!("{needle} außerhalb des Dialogs bei {size:?}"))
            };
            let (title, first, second) = if stairs {
                ("Podesttreppe", "L-Treppe", "Steigungen")
            } else {
                ("Baukörper", "Satteldach", "Neigung")
            };
            let heading = locate(title);
            let upper = locate(first);
            let lower = locate(second);
            let action = locate("Übernehmen");
            assert!(heading.left() >= 12. && heading.top() > 6.);
            assert!(action.right() <= size.x - 12. && action.bottom() < size.y - 6.);
            assert!(upper.left() > size.x * 0.55 && lower.left() > size.x * 0.55);
            assert!(
                lower.top() > upper.bottom() + 12.,
                "Eigenschaften überlappen bei {size:?}"
            );
            assert!(lower.bottom() < action.top());
        }
    }
}
fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-7, "{a} != {b}");
}
fn sample() -> Plan {
    let mut p = Plan::new(&Context::default());
    p.sample_house();
    p.sample_volumes();
    p.book.volumes.validate().unwrap();
    p.book.volumes.validate_levels(&p.book).unwrap();
    p
}

#[test]
fn holes_only_cut_owner_even_on_same_floor() {
    let mut p = sample();
    let plate = p.book.volumes.bodies[1].clone();
    let twin = Body::new(Kind::Slab, plate.ring.clone(), &p.book);
    p.book.volumes.bodies.push(twin.clone());
    p.book.volumes.validate().unwrap();
    near(plate.net(), 24. - 0.8 * 1.4 - 1.15 * 1.4);
    near(twin.net(), 24.);
    let a = Pt::new(11., 4.);
    let z = Pt::new(18., 4.);
    let cut = plate.sections(0., a, z);
    assert_eq!(cut.len(), 3);
    near(cut[0].x1, 1.8);
    near(cut[1].x0, 2.6);
    near(cut[2].x0, 4.15);
    let backwards = plate.sections(0., z, a);
    for (x, y) in cut.iter().zip(backwards.iter().rev()) {
        near(x.x0, a.dist(z) - y.x1);
    }
    assert_eq!(twin.sections(0., a, z).len(), 1);
    for body in &p.book.volumes.bodies {
        near(
            body.net(),
            body.triangles()
                .iter()
                .map(|t| platte::flaeche(t) * body.area_factor())
                .sum(),
        );
    }
    let table = &mengen::tables(&p.doc, &p.book, &p.book.meta)[1];
    let row = table
        .rows
        .iter()
        .find(|r| r[1].contains("Seitenflügel"))
        .unwrap();
    assert_eq!(row[6], "21,2700");
}
#[test]
fn concave_gable_has_real_crest_net_and_sloped_sections() {
    let p = sample();
    let mut v = p.book.volumes.bodies[2].clone();
    let z = v.z(&p.book);
    let rise = 4.25 * v.pitch.to_radians().tan();
    near(v.summit(), rise);
    let cut = v.sections(z, Pt::new(4., -1.), Pt::new(4., 9.));
    assert_eq!(cut.len(), 2);
    near(cut[0].z0, z);
    near(cut[0].z1, z + rise);
    near(cut[1].z0, z + rise);
    near(cut[1].z1, z);
    near(cut[1].x1, 9.25);
    v.angle = 23.;
    v.ridge = 0.36;
    v.cuts.push(Cut::new(Pt::new(3., 3.), Pt::new(5., 4.)));
    v.check().unwrap();
    near(
        v.net(),
        (16.5 * 8.5 - 2. * 8. - 2.) / v.pitch.to_radians().cos(),
    );
    let tris = v.triangles();
    near(
        tris.iter().map(|t| platte::flaeche(t)).sum(),
        v.net() / v.area_factor(),
    );
    assert!(!v.ridge_lines().is_empty());
    assert!(v
        .mesh(z)
        .iter()
        .all(|face| face.points.iter().all(|(_, h)| h.is_finite())));
}
#[test]
fn basement_walls_fit_both_windings_and_floor_ids_follow_changes() {
    let mut p = sample();
    let v = &mut p.book.volumes.bodies[0];
    near(v.wall_volume(), (64. - 7.52 * 7.52) * 2.6);
    v.ring.reverse();
    v.check().unwrap();
    near(v.wall_volume(), (64. - 7.52 * 7.52) * 2.6);
    let spans = v.sections(v.z, Pt::new(-1., 4.), Pt::new(10., 4.));
    assert_eq!(spans.iter().filter(|s| s.wall).count(), 2);
    assert!(spans.iter().all(|s| s.z0 < 0.));
    let roof = &p.book.volumes.bodies[2];
    let top = roof.z(&p.book);
    p.book.house.as_mut().unwrap().levels[0].clear += 0.12;
    near(p.book.volumes.bodies[2].z(&p.book), top + 0.12);
    p.book.house.as_mut().unwrap().levels[0].clear -= 0.12;
    assert!(geschossende::prepare(&p.doc, &p.book).is_err());
    p.book.volumes.bodies[2].level = None;
    p.book.volumes.bodies[2].z = top;
    geschossende::prepare(&p.doc, &p.book).unwrap();
}
#[test]
fn reject_invalid_openings_and_duplicate_keys() {
    let p = sample();
    let mut invalid = p.book.volumes.clone();
    invalid.bodies[1].cuts[1].lo.x = 13.;
    assert!(invalid.validate().is_err());
    invalid.bodies[1].cuts[1].lo.x = 11.;
    assert!(invalid.validate().is_err());
    invalid.bodies[1].cuts.clear();
    invalid.bodies[1].id = invalid.bodies[2].id.clone();
    assert!(invalid.validate().is_err());
    let mut moved = p.book.volumes.clone();
    moved.bodies[2].level = Some("gone".into());
    assert!(moved.validate_levels(&p.book).is_err());
}
#[test]
fn integrated_ifc_contains_extra_storey_plates_and_pitched_roof() {
    let p = sample();
    let (data, scan) = ifc_check::checked(&p.doc, &p.book, &p.book.meta).unwrap();
    assert_eq!(scan.kinds["IFCBUILDINGSTOREY"], 3);
    assert!(data.contains("IFCTRIANGULATEDFACESET("));
    assert!(data.contains(".GABLE_ROOF."));
    let id = ifc::global_id(
        &p.book.meta.uid,
        "ROOF",
        &format!("free/{}", p.book.volumes.bodies[2].id),
    );
    assert_eq!(data.matches(&id).count(), 1);
    let saved = detail::encode(&p.doc, &p.book);
    let (d, b) = detail::decode(saved.as_bytes()).unwrap();
    assert_eq!(b.volumes, p.book.volumes);
    let image = |b: &Book| raum::gebaeude(&d, b, None, 0.64, 0.55, 200, 172, 0.7, true);
    let full = image(&b);
    let mut base = b.clone();
    base.volumes = Volumes::default();
    assert_ne!(full.pixels, image(&base).pixels);
}
#[test]
fn one_commit_and_undo_for_all_solids_holes_and_datum_links() {
    let mut p = Plan::new(&Context::default());
    p.sample_house();
    let mut e = Editor::start(&p.doc, &p.book);
    e.draft = Volumes::sample(&p.book);
    assert!(e.pending());
    e.apply(&mut p).unwrap();
    assert_eq!(p.book.volumes, e.draft);
    assert!(e.apply(&mut p).is_err());
    p.history(false);
    assert!(p.book.volumes.is_empty());
    p.history(true);
    assert_eq!(p.book.volumes, e.draft);
}

#[test]
fn turning_stairs_follow_two_heights_and_both_landing_forms() {
    let mut p = Plan::new(&Context::default());
    p.sample_house();
    p.sample_turns();
    let mut turn = p.volumes.turn.as_ref().unwrap().current.clone();
    for form in [Form::L, Form::U] {
        turn.form = form;
        for clear in [2.67, 3.31] {
            p.book.house.as_mut().unwrap().levels[0].clear = clear;
            let v = p.volumes.draft.with_turn(&turn).unwrap();
            v.validate().unwrap();
            v.validate_levels(&p.book).unwrap();
            let f = turn.layout(&v, &p.book).unwrap();
            near(
                f.height * turn.count as f64,
                p.book.house.as_ref().unwrap().z(1),
            );
            assert_eq!(f.steps.len(), turn.count - 1);
            assert_eq!(f.steps.iter().filter(|q| q.land).count(), 1);
            near(f.steps[turn.first - 1].z, turn.first as f64 * f.height);
            near(f.steps.last().unwrap().z + f.height, f.high);
            assert!(f.rail_length() > 10.);
            assert!(f.mesh(true, 0.).len() > 12);
            assert_eq!(v.bodies[1].cuts[0], turn.opening());
            assert!(v.bodies[0].cuts.is_empty());
        }
    }
}

#[test]
fn movement_zone_identifies_plate_and_exact_location() {
    let mut p = Plan::new(&Context::default());
    p.sample_house();
    p.sample_turns();
    let turn = p.volumes.turn.as_ref().unwrap().current.clone();
    let mut v = p.volumes.draft.with_turn(&turn).unwrap();
    let f = turn.layout(&v, &p.book).unwrap();
    let landing = f.steps[turn.first - 1];
    let a = landing.lo + Pt::new(0.1, 0.1);
    let c = landing.hi - Pt::new(0.1, 0.1);
    let mut obstacle = Body::new(
        Kind::Slab,
        vec![a, Pt::new(c.x, a.y), c, Pt::new(a.x, c.y)],
        &p.book,
    );
    obstacle.label = "Zwischenplatte".into();
    obstacle.level = None;
    obstacle.z = landing.z + 1.6;
    v.bodies.push(obstacle);
    let conflict = f.clash(&turn, &v, &p.book).unwrap();
    assert!(conflict.message.contains("Zwischenplatte"));
    assert_eq!(conflict.step + 1, turn.first);
    assert!(conflict.p.x > a.x && conflict.p.x < c.x && conflict.p.y > a.y && conflict.p.y < c.y);
    near(conflict.z, landing.z + 1.6 - 0.24);
    assert!(v.validate_levels(&p.book).is_err());
    v.bodies.last_mut().unwrap().z = landing.z + turn.head + 0.24;
    v.validate_levels(&p.book).unwrap();
}

#[test]
fn landing_and_linked_cut_share_undo_and_ifc_roundtrip() {
    let mut p = Plan::new(&Context::default());
    p.sample_house();
    p.sample_turns();
    let mut e = std::mem::take(&mut p.volumes);
    let t = e.turn.take().unwrap().current;
    e.draft = e.draft.with_turn(&t).unwrap();
    e.apply(&mut p).unwrap();
    assert_eq!(p.book.volumes.turns.len(), 1);
    assert_eq!(p.book.volumes.bodies[1].cuts.len(), 1);
    let encoded = detail::encode(&p.doc, &p.book);
    let (d, b) = detail::decode(encoded.as_bytes()).unwrap();
    assert_eq!(b.volumes, e.draft);
    let (_, inventory) = ifc_check::checked(&d, &b, &b.meta).unwrap();
    assert_eq!(inventory.kinds["IFCRAILING"], 1);
    assert_eq!(inventory.kinds["IFCSTAIR"], 1);
    p.history(false);
    assert!(p.book.volumes.is_empty());
    p.history(true);
    assert_eq!(p.book.volumes, e.draft);
    let mut changed = t.clone();
    changed.form = Form::L;
    let proposal = p.book.volumes.with_turn(&changed).unwrap();
    assert_eq!(proposal.bodies[1].cuts.len(), 1);
    assert_ne!(proposal.bodies[1].cuts[0], e.draft.bodies[1].cuts[0]);
    let mut checked = b.volumes.clone();
    checked.remove_turn(&t.id);
    assert!(checked.bodies[1].cuts.is_empty());
    assert!(checked.turns.is_empty());
}

#[test]
fn structured_local_variants_preserve_request_and_need_review() {
    let mut p = Plan::new(&Context::default());
    p.sample_house();
    p.sample_turns();
    let s = p.volumes.turn.as_mut().unwrap();
    let old = s.current.clone();
    let measures = crate::stufen::TurnMeasures {
        form: "beide".into(),
        steigungen: 20,
        auftritt_mm: 270,
        breite_mm: 1000,
        freiraum_mm: 2200,
        podest_mm: 1150,
    };
    s.generate(Some(measures)).unwrap();
    assert_eq!(s.variants.len(), 4);
    for t in &s.variants {
        assert_eq!(t.count, 20);
        near(t.going, 0.270);
        near(t.head, 2.2);
    }
    assert_eq!(s.current, old);
    assert!(p.book.volumes.is_empty());
    let invalid = crate::stufen::TurnMeasures {
        form: "U".into(),
        steigungen: 0,
        auftritt_mm: 2,
        breite_mm: 1000,
        freiraum_mm: 200,
        podest_mm: 80,
    };
    assert!(s.generate(Some(invalid)).is_err());
}
