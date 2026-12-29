use super::*;
use crate::app::{sem, EDGE, INK, NAVY, PAPER, SUB, TEAL, WHITE};
use ansicht::Pad;
use bilanz::*;
use eframe::egui::*;
pub(super) const RUST: Color32 = Color32::from_rgb(154, 69, 21);
const EARTH: Color32 = Color32::from_rgb(239, 181, 141);
const WATER: Color32 = Color32::from_rgb(115, 205, 208);
const GREEN: Color32 = Color32::from_rgb(200, 218, 191);
const GREY: Color32 = Color32::from_rgb(219, 226, 233);
fn polygon(p: &Painter, v: Vec<Pos2>, c: Color32) {
    p.add(Shape::convex_polygon(v, c, Stroke::new(0.65_f32, c)));
}
fn mark(p: &Painter, txt: &str, at: Pos2, f: Color32, w: f32, size: f32) {
    let r = Rect::from_center_size(at, vec2(w, size + 13.));
    p.rect_filled(r, 5., Color32::from_white_alpha(242));
    p.text(at, Align2::CENTER_CENTER, txt, sem(size), f);
}
pub(super) fn banner(ui: &mut Ui, w: f32, d: &Pad) {
    ui.horizontal(|ui| {
        ui.set_height(31.);
        if let Some(q) = if !d.previous && d.proposal.is_some() {
            d.proposal_image.as_ref().map(|(c, _)| c)
        } else {
            d.calc.as_ref()
        } {
            let t = q.result.totals;
            for (c, title, m) in [(EARTH, "Abtrag", t.cut), (WATER, "Auftrag", t.fill)] {
                let (r, _) = ui.allocate_exact_size(vec2(12., 12.), Sense::hover());
                ui.painter().rect_filled(r, 2., c);
                ui.label(crate::app::bold(format!("{title}  {}", mass(m)), 13.).color(INK));
                ui.add_space(6.);
            }
            if w > 610. {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(crate::app::txt(balance(t)).color(TEAL).size(13.));
                });
            }
        } else {
            ui.label(crate::app::bold("Bestand und Zielhöhen", 14.));
        }
    });
}
fn xy(a: Station) -> Point {
    Point::new(a[0], a[1])
}
type Station = [f64; 3];
fn perimeter(p: &Painter, t: &Terrain, color: Color32, dash: bool, at: &impl Fn(Point) -> Pos2) {
    let mut v = t
        .plot()
        .iter()
        .map(|n| at(Point::new(n.x, n.y)))
        .collect::<Vec<_>>();
    if let Some(&first) = v.first() {
        v.push(first)
    }
    if dash {
        // Die zweite Linie zeigt die geplante Grenze auch bei gleicher Lage.
        for pair in v.windows(2) {
            let d = pair[1] - pair[0];
            let n = (d.length() / 13.).ceil().clamp(1., 500.) as usize;
            if !Rect::from_two_pos(pair[0], pair[1]).intersects(p.clip_rect()) {
                continue;
            }
            for k in 0..n {
                let a = pair[0] + d * (k as f32 / n as f32);
                p.line_segment([a, a + d * (0.6 / n as f32)], Stroke::new(1.7_f32, color));
            }
        }
    } else {
        p.add(Shape::line(v, Stroke::new(1.7_f32, color)));
    }
}
fn boxes(p: &Painter, land: &Surface, stage: Stage, at: &impl Fn(Point) -> Pos2, lines: bool) {
    let span = (land.high - land.low).max(0.001);
    for t in land.triangles() {
        let v = t.map(|q| at(xy(q))).to_vec();
        let z = t.iter().map(|a| a[2]).sum::<f64>() / 3.;
        let c = if stage == Stage::Earth {
            GREY
        } else {
            let k = ((z - land.low) / span * 36.) as u8;
            Color32::from_rgb(198 + k, 217 + k / 2, 195 + k / 3)
        };
        if lines {
            p.add(Shape::closed_line(
                v,
                Stroke::new(0.8_f32, SUB.gamma_multiply(0.55)),
            ));
        } else {
            polygon(p, v, c)
        }
    }
}
fn nice(v: f64) -> f64 {
    let m = 10f64.powf(v.log10().floor());
    let j = v / m;
    m * if j >= 5. {
        5.
    } else if j >= 2. {
        2.
    } else {
        1.
    }
}
fn bar(p: &Painter, r: Rect, k: f64) {
    let amount = nice(120. / k);
    let a = pos2(r.left() + 21., r.bottom() - 18.);
    let b = a + vec2((k * amount) as f32, 0.);
    let s = Stroke::new(1.4_f32, NAVY);
    p.line_segment([a, b], s);
    for x in [a, b] {
        p.line_segment([x - vec2(0., 6.), x + vec2(0., 1.)], s);
    }
    p.text(
        (a + b.to_vec2()) * 0.5 - vec2(0., 7.),
        Align2::CENTER_BOTTOM,
        if amount >= 1. {
            format!("{} m", plain(amount))
        } else {
            format!("{} mm", plain(amount * 1000.))
        },
        sem(11.5),
        NAVY,
    );
}
fn spot(p: &Painter, q: Pos2, label: &str) {
    p.circle_filled(q, 5., WHITE);
    p.circle_stroke(q, 4.2, Stroke::new(1.7_f32, NAVY));
    p.circle_filled(q, 1.8, NAVY);
    p.text(
        q + vec2(0., -13.),
        Align2::CENTER_BOTTOM,
        label,
        sem(12.),
        INK,
    );
}
pub(super) fn draw(ui: &mut Ui, d: &mut Pad, size: Vec2) {
    let (r, res) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let p = ui.painter_at(r);
    p.rect_filled(r, 5., PAPER);
    d.pointer = None;
    if d.calc.is_none() {
        let a = if d.form.stock.is_none() {
            "Noch kein Bestand"
        } else {
            "Eingaben prüfen"
        };
        p.text(
            r.center() - vec2(0., 18.),
            Align2::CENTER_CENTER,
            a,
            sem(18.),
            NAVY,
        );
        p.text(
            r.center() + vec2(0., 16.),
            Align2::CENTER_CENTER,
            if d.form.stock.is_none() {
                "Ein Gelände öffnen oder den Keil laden."
            } else {
                "Mengen bleiben bis zur Klärung offen."
            },
            FontId::proportional(14.),
            SUB,
        );
        return;
    }
    let (c, contours) = if !d.previous && d.proposal.is_some() {
        d.proposal_image.as_ref().map(|(a, b)| (a, b))
    } else {
        None
    }
    .unwrap_or_else(|| (d.calc.as_ref().unwrap(), &d.contours));
    let t = d.form.stock.as_ref().unwrap();
    let mut bounds = c.before.bounds;
    bounds.add(c.after.bounds.lo);
    bounds.add(c.after.bounds.hi);
    let u = bounds.size();
    let mid = bounds.middle();
    let fit = (((r.width() - 110.).max(60.) as f64) / u.x)
        .min(((r.height() - 120.).max(50.) as f64) / u.y);
    let centre = r.center();
    let cursor = ui
        .input(|e| e.pointer.hover_pos())
        .filter(|q| r.contains(*q) && (res.hovered() || res.dragged()));
    if let Some(pt) = cursor {
        let dy = ui.input(|e| e.smooth_scroll_delta.y);
        if dy.abs() > 0.01 {
            let z = (d.scale * (dy / 235.).exp()).clamp(0.65, 60.);
            d.pan = pt - centre - (pt - centre - d.pan) * (z / d.scale);
            d.scale = z;
        }
    }
    if res.dragged() {
        d.pan += ui.input(|i| i.pointer.delta())
    }
    let origin = centre + d.pan;
    let k = fit * d.scale as f64;
    let at = |q: Point| origin + vec2(((q.x - mid.x) * k) as f32, ((q.y - mid.y) * k) as f32);
    let pos = |a: Pos2| mid + Point::new((a.x - origin.x) as f64 / k, (a.y - origin.y) as f64 / k);
    if let Some(q) = cursor {
        let pt = pos(q);
        d.pointer = Some(pt);
        if res.clicked() {
            d.pinned = Some(pt)
        }
    }
    if res.secondary_clicked() {
        d.pinned = None
    }
    let mode = d.form.stage;
    let land = if mode == Stage::Design {
        &c.after
    } else {
        &c.before
    };
    let points = if mode == Stage::Design { &c.design } else { t };
    let grid = nice(115. / k);
    for (first, limit, unit) in [(r.left(), r.right(), true), (r.top(), r.bottom(), false)] {
        let (x, v) = if unit {
            (origin.x, mid.x)
        } else {
            (origin.y, mid.y)
        };
        let start = (((first - x) as f64 / k + v) / grid).ceil();
        let step = k * grid;
        let a = x as f64 + (grid * start - v) * k;
        for i in 0..90 {
            let v = (a + i as f64 * step) as f32;
            if v > limit {
                break;
            }
            p.line_segment(
                if unit {
                    [pos2(v, r.top()), pos2(v, r.bottom())]
                } else {
                    [pos2(r.left(), v), pos2(r.right(), v)]
                },
                Stroke::new(0.6_f32, EDGE.gamma_multiply(0.65)),
            );
        }
    }
    boxes(&p, land, mode, &at, false);
    if mode == Stage::Earth {
        boxes(&p, &c.after, mode, &at, false);
        for poly in &c.result.pieces {
            polygon(
                &p,
                poly.rim.iter().map(|q| at(q.at)).collect(),
                match poly.kind {
                    Soil::Cut => EARTH,
                    Soil::Fill => WATER,
                    Soil::Same => GREEN,
                },
            );
        }
    }
    if d.show_edges {
        boxes(&p, land, mode, &at, true);
        if mode == Stage::Earth {
            boxes(&p, &c.after, mode, &at, true)
        }
    }
    let lauf = crate::text::bildschirm::beginnen(&p); // PLN-07
    let mut labels = Vec::<Rect>::new();
    let mut placed = std::collections::BTreeSet::<i64>::new();
    let mut notes = Vec::new();
    let step_level = d.form.step().unwrap_or(1.);
    if d.form.lines {
        for line in contours {
            let a = at(line.a);
            let b = at(line.b);
            let major = (line.height / step_level).round() as i64 % 5 == 0;
            if !Rect::from_two_pos(a, b).intersects(r) {
                continue;
            }
            p.line_segment(
                [a, b],
                Stroke::new(
                    if major { 1.35_f32 } else { 0.95_f32 },
                    Color32::from_rgba_unmultiplied(35, 68, 85, 125),
                ),
            );
            let key = (line.height / step_level).round() as i64;
            if labels.len() < 38
                && a.distance(b) > 86.
                && !placed.contains(&key)
                && line.height > land.low + 1e-8
                && line.height < land.high - 1e-8
            {
                let q = a.lerp(b, 0.28);
                let shape = Rect::from_center_size(q, vec2(67., 25.));
                if r.shrink(27.).contains(q) && labels.iter().all(|l| !l.intersects(shape)) {
                    labels.push(shape);
                    placed.insert(key);
                    notes.push((q, plain(line.height)));
                }
            }
        }
    }
    perimeter(&p, points, NAVY, false, &at);
    if mode == Stage::Earth {
        perimeter(&p, &c.design, TEAL, true, &at)
    }
    if d.show_edges {
        for &[a, b] in &points.breaks {
            let p0 = points.points[a].p;
            let p1 = points.points[b].p;
            p.line_segment(
                [at(Point::new(p0.x, p0.y)), at(Point::new(p1.x, p1.y))],
                Stroke::new(2.0_f32, NAVY),
            );
        }
    }
    let mut blocked = Vec::new();
    let mut ids = vec![];
    for n in &points.points {
        let q = at(Point::new(n.p.x, n.p.y));
        if !r.expand(5.).contains(q) {
            continue;
        }
        let label = if ids.len() < 28
            && ids
                .iter()
                .all(|a: &Pos2| (a.x - q.x).abs() > 105. || (a.y - q.y).abs() > 44.)
        {
            ids.push(q);
            blocked.push(Rect::from_center_size(q - vec2(0., 15.), vec2(102., 28.)));
            format!(
                "{} · {}",
                n.code.chars().take(6).collect::<String>(),
                plain(n.z)
            )
        } else {
            String::new()
        };
        spot(&p, q, &label)
    }
    if mode == Stage::Earth {
        for (kind, name, color) in [
            (Soil::Cut, "−  Abtrag", RUST),
            (Soil::Fill, "+  Auftrag", TEAL),
            (Soil::Same, "±  Gleich", INK),
        ] {
            let parts = || c.result.pieces.iter().filter(|v| v.kind == kind);
            let Some(big) = parts().max_by(|a, b| a.area.total_cmp(&b.area)) else {
                continue;
            };
            let middle = big
                .rim
                .iter()
                .map(|v| v.at)
                .fold(Point::default(), |a, b| a + b)
                / big.rim.len() as f64;
            let q = at(middle);
            if r.shrink2(vec2(52., 24.)).contains(q) && big.area * k * k > 11900. {
                blocked.push(Rect::from_center_size(q, vec2(106., 33.)));
                mark(&p, name, q, color, 94., 13.)
            }
        }
    }
    for (q, name) in notes {
        let shape = Rect::from_center_size(q, vec2(64., 25.));
        if blocked.iter().all(|l| !l.intersects(shape)) {
            mark(&p, &name, q, SUB, 50., 10.5)
        }
    }
    if let Some(q) = d.pinned {
        let a = at(q);
        p.circle_filled(a, 5., WHITE);
        p.circle_stroke(a, 7., Stroke::new(2.0_f32, TEAL));
        p.line_segment(
            [a - vec2(11., 0.), a + vec2(11., 0.)],
            Stroke::new(1.3_f32, TEAL),
        );
        p.line_segment(
            [a - vec2(0., 11.), a + vec2(0., 11.)],
            Stroke::new(1.3_f32, TEAL),
        );
    }
    crate::text::bildschirm::fest(&p, || bar(&p, r, k));
    let tag = if mode == Stage::Earth && partial(c.result.totals) {
        "Grau · ohne Vergleich"
    } else if mode == Stage::Earth && d.form.lines {
        "Höhenlinien im Bestand"
    } else {
        "X nach rechts   ·   Y nach unten"
    };
    crate::text::bildschirm::fest(&p, || p.text(r.right_bottom() - vec2(14., 12.), Align2::RIGHT_BOTTOM, tag, sem(11.5), SUB));
    lauf.ordnen(&p, None);
}
