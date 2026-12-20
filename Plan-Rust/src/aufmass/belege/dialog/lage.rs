//! Ausschnitt im lokalen Achsenkreuz. A und B sind die echten Enden.
use super::*;
use crate::kern::Pt;
pub(super) fn draw(
    ui: &mut Ui,
    context: &[Item],
    target: u32,
    w: f32,
    h: f32,
    trial: Option<&Preview>,
) {
    let Some(base) = context.first() else { return };
    let (r, _) = ui.allocate_exact_size(vec2(w - 8., h), Sense::hover());
    if !ui.is_rect_visible(r) {
        return;
    }
    let pa = ui.painter_at(r);
    pa.rect_filled(r, 5., Color32::from_rgb(19, 34, 52));
    let delta = |id: u32| trial.and_then(|t| t.changes.iter().find(|q| q.old.id == id));
    let a = base.a;
    let b = base.b;
    let (mut low, mut high) = (
        Pt::new(a.x.min(b.x), a.y.min(b.y)),
        Pt::new(a.x.max(b.x), a.y.max(b.y)),
    );
    for x in context.iter().filter(|x| x.id == base.id || x.id == target) {
        if let Some(n) = delta(x.id) {
            for q in [n.new.a, n.new.b] {
                low.x = low.x.min(q.x);
                low.y = low.y.min(q.y);
                high.x = high.x.max(q.x);
                high.y = high.y.max(q.y);
            }
        }
    }
    let center = (high + low) * 0.5;
    let scale = ((r.height() - 54.) as f64 / (high.y - low.y).max(0.35))
        .min((r.width() - 110.) as f64 / (high.x - low.x).max(0.35));
    let map = |p: Pt| {
        r.center()
            + vec2(
                ((p.x - center.x) * scale) as f32,
                ((p.y - center.y) * scale) as f32,
            )
    };
    let muted = Color32::from_rgb(94, 117, 140);
    let white = Color32::from_rgb(229, 240, 247);
    let cyan = Color32::from_rgb(67, 213, 230);
    let orange = Color32::from_rgb(255, 191, 74);
    let grid = Stroke::new(1_f32, Color32::from_rgb(33, 52, 72));
    let d =
        (scale.max(1.) as f32 * 10f32.powf((34. / scale as f32).log10().round())).clamp(20., 72.);
    for n in 0..(r.width() / d) as i32 + 1 {
        pa.vline(r.left() + 6. + d * n as f32, r.y_range(), grid);
    }
    for n in 0..(r.height() / d) as i32 + 1 {
        pa.hline(r.x_range(), r.top() + 6. + d * n as f32, grid);
    }
    for i in context.iter().filter(|i| i.id != target) {
        let size = (i.thick * scale).clamp(3., 22.) as f32;
        let color = if i.kind.is_opening() { white } else { muted };
        pa.line_segment([map(i.a), map(i.b)], Stroke::new(size, color));
    }
    let Some(i) = context.iter().find(|i| i.id == target) else {
        return;
    };
    let main = if let Some(c) = delta(target) {
        pa.line_segment([map(c.old.a), map(c.old.b)], Stroke::new(10_f32, orange));
        &c.new
    } else {
        i
    };
    let one = map(main.a);
    let two = map(main.b);
    pa.line_segment(
        [one, two],
        Stroke::new((main.thick * scale).clamp(4., 15.) as f32, cyan),
    );
    if i.kind == Kind::Wall {
        for j in context
            .iter()
            .filter(|x| x.host == i.id && x.kind.is_opening())
        {
            let j = delta(j.id).map_or(j, |c| &c.new);
            pa.line_segment(
                [map(j.a), map(j.b)],
                Stroke::new(3_f32, Color32::from_rgb(23, 67, 84)),
            );
        }
    }
    let vertical = (one.y - two.y).abs() > (one.x - two.x).abs();
    for (p, tag) in [(one, "A"), (two, "B")] {
        pa.circle_filled(p, 4., cyan);
        pa.circle_stroke(p, 5., Stroke::new(1_f32, white));
        pa.text(
            p + if vertical {
                vec2(16., 0.)
            } else {
                vec2(0., -16.)
            },
            Align2::CENTER_CENTER,
            tag,
            crate::app::sem(12.),
            white,
        );
    }
    pa.text(
        r.left_top() + vec2(10., 9.),
        Align2::LEFT_TOP,
        "Grundriss",
        FontId::proportional(12.),
        white,
    );
    pa.text(
        r.right_bottom() - vec2(10., 8.),
        Align2::RIGHT_BOTTOM,
        format!("{} mm", decimal(main.a.dist(main.b) * 1000., 2)),
        crate::app::sem(13.),
        cyan,
    );
}
