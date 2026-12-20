//! Durchgängige Tests vom ausstehenden Detailauftrag bis zur Übernahme.
//! Der Kanal ersetzt nur die Modellantwort. Es startet kein Modellserver.
use crate::{
    app::{find, Plan, Tool},
    detail::*,
    kern::{Kind, Op, Pt},
    studio::*,
};
use eframe::egui::Context;
use std::{sync::mpsc, time::Instant};

const WINDOW: u32 = 18;

#[test]
fn bank_geometry_tracks_the_corrected_value() {
    let mut s = Spec {
        projection: 60.,
        slope: 6.,
        ..Spec::default()
    };
    assert!((s.projection_drop() - 22.5974).abs() < 0.001);
    assert!(s.measurement(true).contains("22,6 mm"));
    s.projection = 65.;
    assert!(s.measurement(true).contains("23,1 mm"));
    assert!(s.measurement(false).contains("−330 mm"));
}

#[test]
fn five_cuts_follow_same_spec_and_have_handles() {
    let doc = crate::beispiel::haus();
    let base = Basis::read(&doc, WINDOW).unwrap();
    let start = Spec::default();
    let mut end = start.clone();
    end.insulation = 198.;
    let ctx = Context::default();
    let _app = Plan::new(&ctx);
    let _ = ctx.run(Default::default(), |ctx| {
        for cut in CUTS {
            let a = crate::papier::sheet("A&B <C>", &base, &start, "Studie", &[cut]);
            let b = crate::papier::sheet("A&B <C>", &base, &end, "Studie", &[cut]);
            assert_ne!(a, b);
            assert!(a.contains("A&amp;B &lt;C&gt;"));
            let page = eframe::egui::Rect::from_min_size(
                eframe::egui::Pos2::ZERO,
                eframe::egui::vec2(1000., 660.),
            );
            let img = crate::papier::Bild::build(cut, &start, &base);
            assert!(
                img.handles(&ctx.debug_painter(), page)
                    .iter()
                    .any(|(i, _)| *i == 1),
                "{cut:?}"
            );
        }
    });
}

struct Reply {
    sender: mpsc::Sender<Result<Draft, String>>,
    result: Draft,
}

fn pending() -> (Context, Plan, Reply) {
    let ctx = Context::default();
    let mut plan = Plan::new(&ctx);
    plan.ng.auto = false;
    plan.ng.queue.clear();
    plan.open_detail(WINDOW);
    let base = Basis::read(&plan.doc, WINDOW).unwrap();
    let mut original = Draft::new(&plan.book, base);
    original.ai = true;
    original.request = "Passe Dämmung und Neigung der Fensterbank an.".into();
    let mut result = original.clone();
    result.spec.insulation = 180.;
    result.spec.slope = 8.;
    result.reason = "Die Fensterbank erhält mehr Gefälle.".into();
    result.check = "Den Überstand vor der Freigabe prüfen.".into();
    let (sender, rx) = mpsc::channel();
    plan.ng.busy = Some(Work {
        id: WINDOW,
        start: Instant::now(),
        rx,
        original,
    });
    plan.watch_details(&ctx);
    assert!(plan.ng.busy.is_some());
    assert!(plan.ng.drafts.is_empty());
    (ctx, plan, Reply { sender, result })
}

impl Reply {
    fn deliver(self, ctx: &Context, plan: &mut Plan) {
        self.sender.send(Ok(self.result)).unwrap();
        let before = plan.record();
        plan.watch_details(ctx);
        assert!(plan.ng.busy.is_none());
        assert_eq!(plan.doc, before.doc);
        assert_eq!(plan.book, before.book);
    }
}

fn must_reject(plan: &mut Plan) {
    let before = plan.record();
    let undo = plan.back.len();
    assert!(!plan.approve_detail(WINDOW));
    assert_eq!(plan.doc, before.doc);
    assert_eq!(plan.book, before.book);
    assert_eq!(plan.back.len(), undo);
}

#[test]
fn independent_line_survives_review_approval_and_undo() {
    let (ctx, mut plan, reply) = pending();
    let wall = reply.result.base.wall;
    let thickness = reply.result.spec.total() as f64 / 1000.;
    let count = plan.doc.items.len();
    plan.tool(Tool::Draw(Kind::Line));
    plan.place(Pt::new(1.0, 1.0));
    plan.place(Pt::new(2.5, 1.5));
    plan.tool(Tool::Select);
    assert_eq!(plan.doc.items.len(), count + 1);
    let line = plan.doc.items.last().unwrap().clone();
    assert_eq!(line.kind, Kind::Line);
    let drawn = plan.record();
    reply.deliver(&ctx, &mut plan);
    assert!(plan.ng.drafts[&WINDOW].error.is_empty());
    assert!(plan.approve_detail(WINDOW));
    assert_eq!(find(&plan.doc, line.id), Some(&line));
    assert_eq!(find(&plan.doc, wall).unwrap().thick, thickness);
    assert_eq!(plan.book.history.len(), 1);
    assert!(!plan.book.history[0].edited);
    plan.history(false);
    assert_eq!(plan.doc, drawn.doc);
    assert_eq!(plan.book, drawn.book);
    plan.history(true);
    assert_eq!(find(&plan.doc, line.id), Some(&line));
    assert_eq!(plan.book.history.len(), 1);
}

#[test]
fn deleting_window_or_host_during_work_never_restores_it() {
    for remove_host in [false, true] {
        let (ctx, mut plan, reply) = pending();
        let id = if remove_host {
            reply.result.base.wall
        } else {
            WINDOW
        };
        assert!(plan.execute(&[Op::Delete { id }]));
        assert!(find(&plan.doc, WINDOW).is_none());
        reply.deliver(&ctx, &mut plan);
        assert!(!plan.ng.drafts.contains_key(&WINDOW));
        must_reject(&mut plan);
    }
}

#[test]
fn moving_host_before_delivery_marks_the_proposal_stale() {
    let (ctx, mut plan, reply) = pending();
    let wall = reply.result.base.wall;
    assert!(plan.execute(&[Op::Move {
        id: wall,
        dx: -0.15,
        dy: 0.
    }]));
    assert!(!reply.result.fresh(&plan.doc, &plan.book));
    reply.deliver(&ctx, &mut plan);
    assert!(!plan.ng.drafts[&WINDOW].error.is_empty());
    must_reject(&mut plan);
}

#[test]
fn approval_rechecks_changes_made_after_delivery() {
    for delete in [false, true] {
        let (ctx, mut plan, reply) = pending();
        let host = reply.result.base.wall;
        reply.deliver(&ctx, &mut plan);
        assert!(plan.ng.drafts[&WINDOW].error.is_empty());
        let op = if delete {
            Op::Delete { id: WINDOW }
        } else {
            let mut item = find(&plan.doc, host).unwrap().clone();
            item.height += 0.1;
            Op::Set { item }
        };
        assert!(plan.execute(&[op]));
        must_reject(&mut plan);
    }
}

#[test]
fn manual_correction_is_identifiable_in_saved_revision() {
    let (ctx, mut plan, reply) = pending();
    let ai = reply.result.clone();
    reply.deliver(&ctx, &mut plan);
    let mut corrected = ai.spec.clone();
    corrected.slope = 6.5;
    plan.edit_spec(&ai.base, corrected.clone());
    assert!(plan.book.history.is_empty());
    assert!(plan.approve_detail(WINDOW));
    assert!(!plan.ng.drafts.contains_key(&WINDOW));
    assert!(!plan.approve_detail(WINDOW));
    let (doc, book) = decode(encode(&plan.doc, &plan.book).as_bytes()).unwrap();
    assert_eq!(book.history.len(), 1);
    let note = &book.history[0];
    assert!(note.ai && note.edited);
    assert_eq!(note.id, WINDOW);
    assert_eq!(note.wall, ai.base.wall);
    assert_eq!(note.request, ai.request);
    assert_eq!(note.source, ai.base);
    assert_eq!(note.after, corrected);
    assert!(note.changes.iter().any(|line| line.contains("Neigung")));
    let actual = book.spec(&Basis::read(&doc, WINDOW).unwrap());
    assert_eq!(actual.slope, 6.5);
    assert_ne!(actual.slope, ai.spec.slope);
}

#[test]
fn late_reply_preserves_manual_draft_for_same_window() {
    let (ctx, mut plan, reply) = pending();
    let mut manual = reply.result.was.clone();
    manual.projection = 68.;
    plan.edit_spec(&reply.result.base, manual.clone());
    reply.deliver(&ctx, &mut plan);
    let kept = &plan.ng.drafts[&WINDOW];
    assert_eq!(kept.spec, manual);
    assert!(kept.edited && !kept.ai);
    assert!(plan.approve_detail(WINDOW));
    assert!(!plan.book.history[0].ai);
    assert_eq!(plan.book.history[0].after, manual);
}
