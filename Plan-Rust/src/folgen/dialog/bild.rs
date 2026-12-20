use super::*;
use crate::app::{sem, AQUA, NAVY, WHITE};
pub(super) fn draw(ui: &mut Ui, r: &Pair, w: f32, h: f32, selected: &mut Option<u32>) {
    let (area, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    if !ui.is_rect_visible(area) {
        return;
    }
    let pa = ui.painter_at(area);
    let s = r.shown();
    let wall = &s.shape.wall;
    let length = wall.a.dist(wall.b);
    let old = r
        .old()
        .filter(|a| r.current.is_some() && a.shape != s.shape);
    let max_w = length.max(old.map_or(0., |a| a.shape.wall.a.dist(a.shape.wall.b)));
    let max_h = wall.height.max(old.map_or(0., |a| a.shape.wall.height));
    let px = ((w - 90.) as f64 / max_w).min((h - 72.) as f64 / max_h);
    let x0 = area.center().x - (max_w * px * 0.5) as f32;
    let y0 = area.bottom() - 40.;
    let pt = |x: f64, z: f64| pos2(x0 + (px * x) as f32, y0 - (px * z) as f32);
    let hole = |o: &Opening| {
        Rect::from_two_pos(
            pt(o.range[0], o.item.sill),
            pt(o.range[1], o.item.sill + o.item.height),
        )
    };
    let edges = |rect: Rect, pen: Stroke| {
        let q = [
            rect.left_top(),
            rect.right_top(),
            rect.right_bottom(),
            rect.left_bottom(),
        ];
        for i in 0..4 {
            pa.line_segment([q[i], q[(i + 1) % 4]], pen);
        }
    };
    pa.rect_filled(area, 6., NAVY);
    let muted = Color32::from_rgb(145, 172, 196);
    let previous = Color32::from_rgb(255, 191, 74);
    let grid = Stroke::new(1f32, Color32::from_rgb(35, 52, 73));
    let spacing = (px * 10f64.powf((34. / px).log10().round())).clamp(20., 72.) as f32;
    for i in 1..(w / spacing) as usize + 1 {
        pa.vline(area.left() + i as f32 * spacing, area.y_range(), grid);
    }
    for i in 1..(h / spacing) as usize + 1 {
        pa.hline(area.x_range(), area.top() + i as f32 * spacing, grid);
    }
    let slab = Rect::from_two_pos(pt(0., 0.), pt(length, wall.height));
    pa.rect_filled(slab, 0., Color32::from_rgb(55, 78, 101));
    edges(slab, Stroke::new(1.3_f32, muted));
    let mut loc = None;
    for o in &s.shape.holes {
        let id = o.item.id;
        let box2 = hole(o);
        let focus = ui
            .interact(
                box2.expand(2.),
                ui.id().with(("Laibung", &r.key, id)),
                Sense::click(),
            )
            .on_hover_text(format!(
                "{} #{}   ·   {} × {} mm",
                crate::app::name(o.item.kind),
                id,
                mm(o.item.a.dist(o.item.b)),
                mm(o.item.height)
            ))
            .on_hover_cursor(CursorIcon::PointingHand);
        if focus.clicked() {
            *selected = Some(id);
        }
        let accent = if *selected == Some(id) || focus.hovered() {
            AQUA
        } else {
            WHITE
        };
        if *selected == Some(id) {
            loc = Some(o.range)
        }
        pa.rect_filled(
            box2,
            0.,
            if *selected == Some(id) {
                Color32::from_rgb(11, 59, 76)
            } else {
                NAVY
            },
        );
        edges(box2, Stroke::new(1.6_f32, accent));
        if o.item.kind == Kind::Window && box2.width().min(box2.height()) > 14. {
            edges(
                box2.shrink(4.),
                Stroke::new(1_f32, accent.gamma_multiply(0.65)),
            );
        }
        if box2.width() > 48. && box2.height() > 25. {
            pa.text(
                box2.center(),
                Align2::CENTER_CENTER,
                format!("#{id}"),
                sem(13.),
                accent,
            );
        }
    }
    if let Some(q) = old {
        let d = &q.shape.wall;
        if (d.a.dist(d.b) - length).abs() > 1e-6 || (d.height - wall.height).abs() > 1e-6 {
            edges(
                Rect::from_two_pos(pt(0., 0.), pt(d.a.dist(d.b), d.height)),
                Stroke::new(1.3_f32, previous),
            )
        }
        for o in &q.shape.holes {
            if !s.shape.holes.iter().any(|a| a == o) {
                edges(hole(o), Stroke::new(1.4_f32, previous))
            }
        }
    }
    let y = y0 + 12.;
    let cuts = if let Some([a, b]) = loc {
        vec![0., a, b, length]
    } else {
        vec![0., length]
    };
    for v in cuts.windows(2) {
        let x = pt(v[0], 0.).x;
        let t = pt(v[1], 0.).x;
        pa.line_segment([pos2(x, y), pos2(t, y)], Stroke::new(1_f32, WHITE));
        for z in [x, t] {
            pa.line_segment(
                [pos2(z - 2.5, y + 4.), pos2(z + 2.5, y - 4.)],
                Stroke::new(1.2_f32, WHITE),
            );
        }
        let value = mm(v[1] - v[0]);
        if t - x > value.len() as f32 * 7. + 5. {
            pa.text(
                pos2((x + t) * 0.5, y + 4.),
                Align2::CENTER_TOP,
                value,
                sem(12.),
                WHITE,
            );
        }
    }
    pa.text(
        area.left_top() + vec2(10., 7.),
        Align2::LEFT_TOP,
        format!(
            "Wand #{}    ·    {} × {} mm",
            s.id(),
            mm(length),
            mm(wall.height)
        ),
        sem(12.),
        WHITE,
    );
    if old.is_some() {
        pa.text(
            area.right_top() + vec2(-10., 7.),
            Align2::RIGHT_TOP,
            "Bisher",
            sem(12.),
            previous,
        );
    }
    for (x, a) in [(0., "A"), (length, "B")] {
        let pos = pt(x, 0.) + vec2(if x == 0. { -14. } else { 14. }, 0.);
        pa.text(pos, Align2::CENTER_CENTER, a, sem(12.), muted);
    }
}
