//! Pointer, keyboard and text events pass through the full egui frame.
use crate::{
    app::{find, Plan, Tool},
    kern::{validate, Doc, Kind, Pt},
};
use eframe::egui::{vec2, Context, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect};

// UX-06 · Agentenpanel, Eigenschaftstabelle und Befehlssuche.
mod agent;
mod decken;
mod feldeingabe;
// UX-05 · Bedienrunde: Haus von Hand.
mod handhaus;
mod stuetzen;
mod achsen; // BIM-33
mod typwahl;

fn pending(ui: &mut TestUi) {
    let (tx, rx) = std::sync::mpsc::channel();
    ui.plan.job = Some(crate::app::Job {
        context: None,
        rx,
        linked: true,
        source: Some(1),
        since: std::time::Instant::now(),
        base: ui.plan.doc.clone(),
        request: "Wand 1 um 40 cm nach oben".into(),
    });
    tx.send(Ok(crate::app::ResponsePlan::Drawing(vec![
        crate::kern::Op::Move {
            id: 1,
            dx: 0.,
            dy: -0.4,
        },
    ])))
    .unwrap();
}

#[test]
fn proposal_is_isolated_rejectable_reversible_and_never_rebased_silently() {
    let mut ui = TestUi::blank();
    ui.plan.replace(crate::beispiel::haus(), "Haus");
    let original = ui.plan.doc.clone();
    pending(&mut ui);
    ui.frame(vec![], Modifiers::NONE);
    assert_eq!(ui.plan.doc, original);
    let next = ui.plan.current().clone();
    assert_ne!(original, next);
    ui.plan.swap = true;
    assert_eq!(ui.plan.current(), &original);
    ui.plan.swap = false;
    ui.key(Key::Escape, false);
    assert!(ui.plan.proposal.is_none());
    assert_eq!(ui.plan.doc, original);
    pending(&mut ui);
    ui.frame(vec![], Modifiers::NONE);
    ui.plan.resolve(true);
    assert_eq!(ui.plan.doc, next);
    ui.key(Key::Z, true);
    assert_eq!(ui.plan.doc, original);
    pending(&mut ui);
    ui.plan.execute(&[crate::kern::Op::Move {
        id: 31,
        dx: 0.1,
        dy: 0.1,
    }]);
    let edited = ui.plan.doc.clone();
    ui.frame(vec![], Modifiers::NONE);
    assert!(ui.plan.proposal.is_none());
    assert_eq!(ui.plan.doc, edited);
    assert!(ui.plan.notice.as_ref().unwrap().0.contains("inzwischen"));
}

#[test]
fn fenster_in_3d_waehlen_bruestung_ziehen_und_uebernehmen() {
    use eframe::egui::Id;
    let mut ui = TestUi::blank();
    ui.plan.sample_house();
    ui.plan.view.pitch = 0.28;
    ui.plan.view.yaw = -0.14;
    let start = std::time::Instant::now();
    loop {
        ui.frame(vec![], Modifiers::NONE);
        if ui.plan.view.renderer.settled() {
            break;
        }
        if start.elapsed().as_secs() > 30 {
            panic!("3D-Bild wurde nicht fertig");
        }
        std::thread::sleep(std::time::Duration::from_millis(6));
    }
    let pos = ui
        .plan
        .view
        .renderer
        .point_for_test(ui.plan.area, [1.8, 8.18, 1.36]);
    assert!(ui.plan.area.contains(pos));
    ui.frame(vec![Event::PointerMoved(pos)], Modifiers::NONE);
    ui.button(pos, true);
    ui.button(pos, false);
    assert_eq!(ui.plan.sel, Some(21));
    for _ in 0..3 {
        ui.frame(vec![], Modifiers::NONE);
    }
    let old = find(&ui.plan.doc, 21).unwrap().sill;
    let grip = ui
        .ctx
        .data(|d| d.get_temp::<Rect>(Id::new(("Eingabe", "Brüstung"))))
        .unwrap()
        .center();
    let next = grip + vec2(12., 0.);
    ui.frame(vec![Event::PointerMoved(grip)], Modifiers::NONE);
    ui.button(grip, true);
    ui.frame(vec![Event::PointerMoved(next)], Modifiers::NONE);
    ui.button(next, false);
    ui.frame(vec![], Modifiers::NONE);
    // UX-06: Der Wert wirkt mit dem Ende des Ziehens. Der frühere Knopf
    // „Anwenden“ entfällt, es bleibt ein einziger Rücknahmeschritt.
    let goal = find(&ui.plan.doc, 21).unwrap().sill;
    assert!((goal - old).abs() > 0.01);
    assert_eq!(ui.plan.edit.as_ref().unwrap().sill, goal);
    assert!(ui.plan.perspective && ui.plan.sel == Some(21));
    ui.plan.run_entry_action(crate::einstieg::Action::Plan);
    assert_eq!(ui.plan.sel, Some(21));
    ui.key(Key::Z, true);
    assert_eq!(find(&ui.plan.doc, 21).unwrap().sill, old);
}

struct TestUi {
    ctx: Context,
    plan: Plan,
    time: f64,
}

#[test]
fn rotate_pan_zoom_and_fit_through_real_pointer_events() {
    use eframe::egui::MouseWheelUnit;
    let mut ui = TestUi::blank();
    ui.plan.sample_house();
    ui.plan.notice = None;
    let original = (ui.plan.doc.clone(), ui.plan.book.clone());
    for _ in 0..3 {
        ui.frame(vec![], Modifiers::NONE);
    }
    let a = ui.plan.area.center() + vec2(60., -30.);
    let b = a + vec2(60., 10.);
    let c = b + vec2(35., 20.);
    let yaw = ui.plan.view.yaw;
    ui.frame(vec![Event::PointerMoved(a)], Modifiers::NONE);
    ui.button(a, true);
    ui.frame(vec![Event::PointerMoved(b)], Modifiers::NONE);
    ui.button(b, false);
    assert!((ui.plan.view.yaw - yaw).abs() > 0.05);
    let yaw = ui.plan.view.yaw;
    ui.button(b, true);
    ui.frame(vec![Event::PointerMoved(c)], Modifiers::SHIFT);
    ui.button(c, false);
    assert_eq!(yaw, ui.plan.view.yaw);
    assert!(ui.plan.view.pan[0] > 0.);
    let offset = (c - ui.plan.area.center()) / ui.plan.area.size();
    let before = offset - eframe::egui::Vec2::from(ui.plan.view.pan);
    ui.frame(
        vec![Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(0., 120.),
            modifiers: Modifiers::NONE,
        }],
        Modifiers::NONE,
    );
    assert!(ui.plan.view.zoom > 1.);
    let after = (offset - eframe::egui::Vec2::from(ui.plan.view.pan)) / ui.plan.view.zoom;
    assert!((before - after).length() < 1e-5);
    for _ in 0..45 {
        ui.frame(vec![], Modifiers::NONE);
    }
    for _ in 0..2 {
        ui.button(c, true);
        ui.button(c, false);
    }
    assert_eq!(ui.plan.view.yaw, -0.65);
    assert_eq!(ui.plan.view.pitch, 0.69);
    assert_eq!(ui.plan.view.zoom, 1.);
    assert_eq!(ui.plan.view.pan, [0.; 2]);
    assert_eq!((ui.plan.doc, ui.plan.book), original);
}
fn start_detail() -> (TestUi, Pos2) {
    let c = Context::default();
    let p = Plan::new(&c);
    let mut ui = TestUi {
        ctx: c,
        plan: p,
        time: 0.,
    };
    for _ in 0..3 {
        ui.frame(vec![], Modifiers::NONE);
    }
    let mut r = ui.plan.area.shrink2(vec2(16., 7.));
    r.max.y -= 26.;
    let k = (r.width() / 1000.).min(r.height() / 660.);
    let page = Rect::from_center_size(r.center(), vec2(1000., 660.) * k);
    let b = crate::detail::Basis::read(&ui.plan.doc, 18).unwrap();
    let painter = ui.ctx.debug_painter();
    let img = crate::papier::Bild::build(crate::detail::Cut::Sill, &ui.plan.book.spec(&b), &b);
    let pt = img
        .handles(&painter, page)
        .iter()
        .find(|(k, _)| *k == 9)
        .unwrap()
        .1
        .center();
    ui.frame(vec![Event::PointerMoved(pt)], Modifiers::NONE);
    (ui, pt)
}
#[test]
fn drag_dimension_in_detail() {
    let (mut ui, start) = start_detail();
    ui.button(start, true);
    let to = start + vec2(30., 0.);
    ui.frame(vec![Event::PointerMoved(to)], Modifiers::NONE);
    ui.button(to, false);
    assert_eq!(ui.plan.ng.pan, vec2(0., 0.));
    assert_eq!(ui.plan.ng.drafts[&18].spec.projection, 60.);
    assert!(ui.plan.book.history.is_empty());
}
#[test]
fn type_dimension_in_detail() {
    let (mut ui, start) = start_detail();
    ui.button(start, true);
    ui.button(start, false);
    for _ in 0..2 {
        ui.frame(vec![], Modifiers::NONE);
    }
    assert!(ui.plan.ng.numeric.is_some());
    ui.frame(vec![Event::Text("68".into())], Modifiers::NONE);
    ui.key(Key::Enter, false);
    assert_eq!(ui.plan.ng.drafts[&18].spec.projection, 68.);
    assert!(ui.plan.ng.numeric.is_none());
}

impl TestUi {
    fn blank() -> Self {
        let ctx = Context::default();
        let mut plan = Plan::new(&ctx);
        plan.replace(Doc::default(), "Leer");
        let mut ui = Self {
            ctx,
            plan,
            time: 0.0,
        };
        // Establish layout and hit regions before the first pointer event.
        ui.frame(vec![], Modifiers::NONE);
        ui.frame(vec![], Modifiers::NONE);
        assert!(ui.plan.area.is_positive() && ui.plan.scale > 0.0);
        ui.hover(5.0, 3.5);
        ui
    }

    fn frame(&mut self, events: Vec<Event>, modifiers: Modifiers) {
        self.time += 1.0 / 30.0;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1440.0, 900.0))),
            time: Some(self.time),
            focused: true,
            modifiers,
            events,
            ..Default::default()
        };
        let _ = self.ctx.run(input, |ctx| self.plan.ui(ctx));
    }

    fn hover(&mut self, x: f64, y: f64) -> Pos2 {
        let p = &self.plan;
        let pos =
            p.area.center() + vec2((x - p.center.x) as f32, (y - p.center.y) as f32) * p.scale;
        assert!(p.area.contains(pos), "Outside canvas at {x}, {y}");
        self.frame(vec![Event::PointerMoved(pos)], Modifiers::NONE);
        pos
    }

    fn button(&mut self, pos: Pos2, pressed: bool) {
        self.frame(
            vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }],
            Modifiers::NONE,
        );
    }

    fn click(&mut self, x: f64, y: f64) {
        let pos = self.hover(x, y);
        self.button(pos, true);
        self.button(pos, false);
    }

    fn key(&mut self, key: Key, ctrl: bool) {
        let modifiers = Modifiers {
            ctrl,
            command: ctrl,
            ..Default::default()
        };
        for pressed in [true, false] {
            self.frame(
                vec![Event::Key {
                    key,
                    physical_key: Some(key),
                    pressed,
                    repeat: false,
                    modifiers,
                }],
                modifiers,
            );
        }
    }
}

#[test]
fn drag_the_opening_then_commit_and_undo() {
    let mut ui = TestUi::blank();
    ui.plan.sample_stair();
    for _ in 0..3 {
        ui.frame(vec![], Modifiers::NONE);
    }
    let pos = ui
        .ctx
        .read_response(eframe::egui::Id::new("Öffnungsgriff"))
        .unwrap()
        .rect
        .center();
    ui.frame(vec![Event::PointerMoved(pos)], Modifiers::NONE);
    ui.button(pos, true);
    let to = pos + vec2(23., 0.);
    ui.frame(vec![Event::PointerMoved(to)], Modifiers::NONE);
    ui.button(to, false);
    let n = ui.plan.st.edit.as_ref().unwrap().stair.covered;
    assert_eq!(n, 5);
    assert_eq!(
        ui.plan
            .book
            .house
            .as_ref()
            .unwrap()
            .stair(0)
            .unwrap()
            .covered,
        4
    );
    ui.plan.approve_stair().unwrap();
    assert_eq!(
        ui.plan
            .book
            .house
            .as_ref()
            .unwrap()
            .stair(0)
            .unwrap()
            .covered,
        5
    );
    ui.key(Key::Z, true);
    assert_eq!(
        ui.plan
            .book
            .house
            .as_ref()
            .unwrap()
            .stair(0)
            .unwrap()
            .covered,
        4
    );
    ui.key(Key::Escape, false);
    assert!(!ui.plan.st.open);
    let saved = ui.plan.book.house.as_ref().unwrap().stair(0).unwrap().clone();
    ui.key(Key::G, false);
    assert!(!ui.plan.st.open);
    assert_eq!(ui.plan.section.panes.picked_stair(), Some(&saved));
    assert_eq!(ui.plan.book.house.as_ref().unwrap().stair(0), Some(&saved));
}
#[test]
fn stair_two_point_placement_is_real_and_cancelable() {
    let mut ui = TestUi::blank();
    ui.plan.sample_stair();
    ui.plan.st.edit.as_mut().unwrap().place = true;
    for _ in 0..3 {
        ui.frame(vec![], Modifiers::NONE);
    }
    let r = ui
        .ctx
        .read_response(eframe::egui::Id::new("Stufen setzen"))
        .unwrap()
        .rect;
    let k = (r.width() / 14.6).min(r.height() / 10.6);
    for pos in [
        r.center() + vec2(3.0, 2.95) * k,
        r.center() + vec2(3.05, -0.95) * k,
    ] {
        ui.frame(vec![Event::PointerMoved(pos)], Modifiers::NONE);
        ui.button(pos, true);
        ui.button(pos, false);
    }
    let e = ui.plan.st.edit.as_ref().unwrap();
    assert!(!e.place);
    assert_eq!(e.stair.start, Pt::new(9., 6.95));
    assert_eq!(e.stair.end, Pt::new(9., 3.05));
    e.check(ui.plan.book.house.as_ref().unwrap(), &ui.plan.doc)
        .unwrap();
    ui.plan.reset_stair(0);
    assert_eq!(
        ui.plan.st.edit.as_ref().unwrap().stair,
        crate::treppe::Stair::sample()
    );
    assert!(!ui.plan.dirty());
}
#[test]
fn rectangle_door_selection_wall_drag_and_history() {
    let mut ui = TestUi::blank();
    ui.key(Key::R, false);
    assert_eq!(ui.plan.tool, Tool::Box);
    ui.click(2.0, 1.5);
    assert!(ui.plan.anchor.is_some() && ui.plan.doc.items.is_empty());
    ui.click(8.0, 5.5);
    assert_eq!(ui.plan.doc.items.len(), 4);
    assert!(ui.plan.doc.items.iter().all(|i| i.kind == Kind::Wall));

    ui.key(Key::T, false);
    ui.click(5.0, 1.5);
    let before = ui.plan.doc.clone();
    assert_eq!(before.items.len(), 5);
    let door = before.items.iter().find(|i| i.kind == Kind::Door).unwrap();
    let wall = find(&before, door.host).unwrap();
    assert_eq!(wall.kind, Kind::Wall);
    assert!((door.a.dist(door.b) - ui.plan.door).abs() < 1e-6);

    ui.key(Key::V, false);
    ui.click(5.0, 1.5);
    assert_eq!(ui.plan.sel, Some(door.id), "Door should win over its wall");
    ui.click(3.0, 1.5);
    assert_eq!(ui.plan.sel, Some(wall.id));

    let start = ui.hover(3.0, 1.5);
    ui.button(start, true);
    ui.hover(3.0, 1.25);
    let end = ui.hover(3.0, 1.0);
    assert!(ui.plan.drag.is_some());
    assert_eq!(
        ui.plan.doc, before,
        "Drag preview must leave the drawing intact"
    );
    ui.button(end, false);
    let after = ui.plan.doc.clone();
    validate(&after).unwrap();
    for old in [wall, door] {
        let moved = find(&after, old.id).unwrap();
        let offset = Pt::new(0.0, -0.5);
        assert!(moved.a.dist(old.a + offset) < 1e-5);
        assert!(moved.b.dist(old.b + offset) < 1e-5);
    }

    ui.key(Key::Z, true);
    assert_eq!(
        ui.plan.doc, before,
        "A single undo should revert the whole drag"
    );
    ui.key(Key::Y, true);
    assert_eq!(ui.plan.doc, after);
}

#[test]
fn typed_wall_length_accepts_decimal_comma() {
    let mut ui = TestUi::blank();
    ui.key(Key::W, false);
    assert_eq!(ui.plan.tool, Tool::Draw(Kind::Wall));
    ui.click(3.0, 3.5);
    ui.hover(5.0, 3.5);
    for ch in "3,25".chars() {
        ui.frame(vec![Event::Text(ch.to_string())], Modifiers::NONE);
    }
    assert!(ui.plan.doc.items.is_empty());
    ui.key(Key::Enter, false);
    assert_eq!(ui.plan.doc.items.len(), 1);
    let wall = &ui.plan.doc.items[0];
    assert_eq!(wall.kind, Kind::Wall);
    assert!(wall.a.dist(Pt::new(3.0, 3.5)) < 1e-5);
    assert!(wall.b.dist(Pt::new(6.25, 3.5)) < 1e-5);
    assert!(ui.plan.dist.is_empty());
}

#[test]
fn drag_real_sill_and_open_link_from_building_section() {
    let (mut ui, _) = start_detail();
    ui.key(Key::S, false);
    ui.frame(vec![], Modifiers::NONE);
    assert!(ui.plan.section.open);
    assert_eq!(ui.plan.sel, Some(19));
    let pan = ui.plan.section.pan;
    let (start, scale, _) = ui
        .ctx
        .data(|d| {
            d.get_temp::<(Pos2, f32, Pos2)>(eframe::egui::Id::new((
                "Schnittgriff",
                19u32,
                crate::detail::Cut::Sill.name(),
            )))
        })
        .unwrap();
    let finish = start - vec2(0., 0.20 * scale);
    ui.frame(vec![Event::PointerMoved(start)], Modifiers::NONE);
    ui.button(start, true);
    ui.frame(vec![Event::PointerMoved(finish)], Modifiers::NONE);
    assert!(ui.plan.section.lifting.is_some());
    assert_eq!(find(&ui.plan.doc, 19).unwrap().sill, 0.9);
    ui.button(finish, false);
    assert_eq!(ui.plan.section.pan, pan);
    assert_eq!(find(&ui.plan.doc, 19).unwrap().sill, 1.1);
    assert_eq!(ui.plan.back.len(), 1);
    ui.key(Key::Z, true);
    assert_eq!(find(&ui.plan.doc, 19).unwrap().sill, 0.9);
    ui.frame(vec![], Modifiers::NONE);
    let (_, _, head) = ui
        .ctx
        .data(|d| {
            d.get_temp::<(Pos2, f32, Pos2)>(eframe::egui::Id::new((
                "Schnittgriff",
                24u32,
                crate::detail::Cut::Head.name(),
            )))
        })
        .unwrap();
    ui.frame(vec![Event::PointerMoved(head)], Modifiers::NONE);
    ui.button(head, true);
    ui.button(head, false);
    assert!(ui.plan.ng.open);
    assert_eq!(ui.plan.ng.id, 24);
    assert_eq!(ui.plan.ng.cut, crate::detail::Cut::Head);
}

#[test]
fn cut_by_two_clicks_and_restore() {
    let (mut ui, _) = start_detail();
    ui.key(Key::S, false);
    ui.frame(vec![], Modifiers::NONE);
    let r = ui.plan.area;
    let tool = Pos2::new(r.left() + 110., r.top() - 40.);
    for pos in [
        tool,
        r.left_center() + vec2(70., -55.),
        r.right_center() + vec2(-62., 105.),
    ] {
        ui.frame(vec![Event::PointerMoved(pos)], Modifiers::NONE);
        ui.button(pos, true);
        ui.button(pos, false);
        ui.frame(vec![], Modifiers::NONE);
    }
    let axis = ui.plan.book.section.unwrap();
    assert!(axis.a.y < axis.b.y && axis.a.x < axis.b.x);
    assert!(!ui.plan.section.large && !ui.plan.section.draw);
    assert_eq!(ui.plan.back.len(), 1);
    ui.key(Key::Z, true);
    assert_eq!(ui.plan.book.section, None);
    ui.key(Key::Y, true);
    assert_eq!(ui.plan.book.section, Some(axis));
}
