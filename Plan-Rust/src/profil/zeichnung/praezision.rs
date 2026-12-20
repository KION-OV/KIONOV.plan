use super::super::fang::{Background, Choice, Query};
use super::*;
use eframe::egui::{Key, Modifiers};
use geometriekern::konstruktion::Frame;
#[derive(Default)]
pub(in crate::profil) struct Aim {
    pub pin: Option<Frame>,
    pub active: Option<Choice>,
    pub badge: String,
    pub lock: Option<Frame>,
    prev: Option<Pos2>,
    cycle: usize,
    cache: Option<Background>,
    pub armed: bool,
    pub tangent: bool,
}
impl Aim {
    pub fn reset(&mut self) {
        self.pin = None;
        self.lock = None;
        self.armed = false;
        self.tangent = false;
        self.cycle = 0;
        self.prev = None
    }
    pub fn anchor(&mut self, choice: Choice, follow: bool) -> R<()> {
        let u = if follow {
            choice
                .tangent
                .ok_or("Mit dem Zeiger zuerst eine Kante anpeilen.")?
        } else {
            self.pin.map(Frame::axis).unwrap_or(p(1., 0.))
        };
        self.pin = Some(Frame::new(choice.at, u).map_err(cause)?);
        self.armed = false;
        self.tangent = false;
        self.cycle = 0;
        Ok(())
    }
    fn found(
        &mut self,
        plan: &Plan,
        avoid: Option<&str>,
        sk: &Sketch,
        v: View,
        screen: Pos2,
        query: Query,
        next: bool,
    ) -> Choice {
        let bg = if v.background {
            let cache = self.cache.get_or_insert_with(|| {
                Background::build(
                    &plan.doc,
                    &plan.book.sketches,
                    &plan.book.identity.part("storey", plan.book.index()),
                    avoid,
                )
            });
            Some(&*cache)
        } else {
            None
        };
        let hits = query.hits(sk, bg);
        self.lock = hits.locked;
        if !self.prev.is_some_and(|p| p.distance(screen) <= 2.) {
            self.cycle = 0;
            self.prev = Some(screen)
        }
        self.cycle = (self.cycle + usize::from(next)) % hits.choices.len();
        let q = hits.choices[self.cycle];
        self.badge = q.message();
        if hits.choices.len() > 1 {
            self.badge.push_str(&format!(
                "   {} / {}{} · Tab",
                self.cycle + 1,
                hits.choices.len(),
                if hits.partial { "+" } else { "" }
            ))
        }
        self.active = Some(q);
        q
    }
}
pub(in crate::profil) fn target(
    ui: &mut Ui,
    pad: &mut Pad,
    view: View,
    plan: &Plan,
    pt: Pos2,
    mouse: bool,
) -> (Point, String, bool) {
    let keys = !ui.ctx().wants_keyboard_input() && pad.drag.is_none() && !pad.fields_dirty();
    let (shift, tab, f, r, m) = ui.input_mut(|i| {
        (
            i.modifiers.shift,
            keys && i.consume_key(Modifiers::NONE, Key::Tab),
            keys && i.consume_key(Modifiers::NONE, Key::F),
            keys && i.consume_key(Modifiers::NONE, Key::R),
            keys && i.consume_key(Modifiers::NONE, Key::M),
        )
    });
    let query = Query {
        at: view.model(pt),
        scale: view.scale,
        snap: view.snap,
        grid: view.grid,
        shift,
        detach: pad.drag.is_some(),
        pin: pad.aim.pin,
    };
    let id = pad.key_value().map(str::to_owned);
    let q = pad
        .aim
        .found(plan, id.as_deref(), &pad.state.sketch, view, pt, query, tab);
    let fixed = f || r || mouse && pad.aim.armed;
    if fixed {
        match pad.aim.anchor(q, r || pad.aim.tangent) {
            Ok(()) => {
                pad.error.clear();
                pad.info = format!("Bezug bei {} mm. Umschalt hält die Richtung.", xy(q.at))
            }
            Err(e) => pad.error = e,
        }
    }
    if m {
        pad.start_measure(false)
    }
    (q.at, pad.aim.badge.clone(), fixed || pad.aim.armed || m)
}
fn axis(painter: &Painter, v: View, line: Frame, primary: bool, shift: bool) {
    let color = if shift {
        Color32::from_rgb(185, 75, 10)
    } else if primary {
        TEAL
    } else {
        Color32::from_rgb(86, 105, 149)
    };
    let u = line.axis();
    let d = vec2(u.x as f32, u.y as f32);
    let c = v.pos(line.project(v.center));
    let extent = v.area.size().length();
    if c.distance(v.area.center()) > extent {
        return;
    }
    painter.extend(Shape::dashed_line(
        &[c - d * extent, c + d * extent],
        Stroke::new(if shift { 1.8_f32 } else { 1.15_f32 }, color),
        if primary { 11. } else { 5. },
        5.,
    ));
    let origin = v.pos(line.origin());
    if !shift && v.area.shrink(52.).contains(origin) {
        painter.arrow(origin, d * 36., Stroke::new(1.65_f32, color));
        painter.text(
            origin + d * 47.,
            Align2::CENTER_CENTER,
            if primary { "X′" } else { "Y′" },
            sem(12.),
            color,
        );
    }
}
pub(in crate::profil) fn show(painter: &Painter, v: View, pad: &Pad, hovered: bool) {
    if pad.prompt || pad.check.is_some() {
        return;
    }
    if let Some(l) = pad.aim.pin {
        axis(painter, v, l, true, false);
        axis(painter, v, l.orthogonal(), false, false);
        let q = v.pos(l.origin());
        if v.area.contains(q) {
            painter.circle(q, 5.5, WHITE, Stroke::new(1.6_f32, TEAL));
            painter.circle_filled(q, 2., INK);
        }
    }
    if hovered {
        if let Some(l) = pad.aim.lock {
            axis(painter, v, l, true, true)
        }
    }
    if let Some(sheet) = &pad.sheet {
        let a = sheet.at.origin();
        if sheet.draw && sheet.mode != mass::Mode::Absolute && v.area.contains(v.pos(a)) {
            painter.circle_stroke(v.pos(a), 7.2, Stroke::new(2.1_f32, TEAL));
        }
    }
}
