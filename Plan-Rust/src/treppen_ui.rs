use crate::{
    app::*,
    bedienung::key,
    detail_ui::button,
    gebaeude::{elevation, House},
    inspektor::field,
    kern::{Doc, Pt},
    stufen::{Edit, BRIEF},
    symbol::icon,
    treppe::{Kennung, Stair},
};
use eframe::egui::*;
const WOOD: Color32 = Color32::from_rgb(241, 203, 156);
const WALNUT: Color32 = Color32::from_rgb(142, 84, 38);
const SLATE: Color32 = Color32::from_rgb(60, 79, 98);
fn dec(v: f64, places: usize) -> String {
    format!("{v:.places$}").replace('.', ",")
}
fn mm(v: f64) -> String {
    format!("{} mm", dec(v * 1000., 1))
}
fn m(v: f64) -> String {
    format!("{} m", dec(v, 3))
}
fn bar(p: &Painter, a: Pos2, b: Pos2, color: Color32, w: f32) {
    p.line_segment([a, b], Stroke::new(w, color));
}
fn panel(p: &Painter, r: Rect) {
    p.rect(r, 7, WHITE, Stroke::new(1f32, EDGE), StrokeKind::Inside);
}
fn dot(p: &Painter, a: Pos2) {
    p.circle_filled(a, 6.0, TEAL);
    p.circle_filled(a, 2.4, WHITE);
}

fn axis(a: Pt, b: Pt) -> Pt {
    if (a.x - b.x).abs() > (a.y - b.y).abs() {
        Pt::new(b.x, a.y)
    } else {
        Pt::new(a.x, b.y)
    }
}
fn dim(p: &Painter, a: Pos2, b: Pos2, label: String, color: Color32) {
    let u = (b - a).normalized();
    let v = vec2(-u.y, u.x);
    bar(p, a - u * 5., b + u * 5., color, 0.9);
    for pt in [a, b] {
        bar(p, pt - (u - v) * 3.5, pt + (u - v) * 3.5, color, 1.3);
    }
    let mid = a.lerp(b, 0.5);
    let g = p.layout_no_wrap(label, sem(12.), color);
    let r = Rect::from_center_size(mid, g.size() + vec2(8., 4.));
    p.rect_filled(r, 2, WHITE);
    p.galley(mid - g.size() / 2., g, color);
}
/// Auftritt, an dem die Grundrissschnittebene (rund 1,00 m über dem
/// Fertigfußboden) den Lauf schneidet. Ohne Geschosshöhe mit 2,80 m gerechnet.
fn schnitt_stufe(s: &Stair) -> usize {
    ((s.rises as f64 * 1.0 / 2.80).round() as usize).clamp(1, s.rises.saturating_sub(2).max(1))
}
/// Grundrissdarstellung nach DIN 1356-1: Auftritte und Podest, oberhalb der
/// Schnittebene gestrichelt, Schnittlinie als Bruchlinie, Lauflinie mit Kreis
/// am Antritt und Pfeil am Austritt, Handläufe an den gewählten Seiten.
pub fn draw_stair(p: &Painter, origin: Pos2, scale: f32, s: &Stair, upper: bool, active: bool) {
    let map = |a: Pt| origin + vec2(a.x as f32, a.y as f32) * scale;
    let (a, b) = s.hole();
    let hole = Rect::from_two_pos(map(a), map(b));
    let first = if upper { s.covered } else { 0 };
    let ink = if active { TEAL } else { SLATE };
    let cut = schnitt_stufe(s);
    if upper {
        p.rect_filled(hole, 0, SOFT);
    }
    let stufen = s.stufen();
    for (j, st) in stufen.iter().enumerate().skip(first) {
        let pts: Vec<Pos2> = st.ecken.iter().map(|q| map(*q)).collect();
        if pts.len() < 3 {
            continue;
        }
        let ueber = !upper && j >= cut;
        let fill = if upper || ueber {
            PAPER
        } else if st.podest {
            Color32::from_rgb(250, 232, 205)
        } else if j < s.covered {
            Color32::from_rgb(255, 244, 227)
        } else {
            Color32::from_rgb(247, 217, 180)
        };
        let line = Stroke::new(0.9f32, if upper { SUB } else { WALNUT });
        if ueber {
            p.add(Shape::convex_polygon(pts.clone(), fill, Stroke::NONE));
            let mut ring = pts.clone();
            ring.push(pts[0]);
            p.extend(Shape::dashed_line(&ring, Stroke::new(0.8f32, SUB), 4., 3.));
        } else {
            p.add(Shape::convex_polygon(pts, fill, line));
        }
    }
    // Schnittlinie quer zum Lauf an der Vorderkante des geschnittenen Auftritts.
    if !upper {
        if let Some(st) = stufen.get(cut) {
            let l = s.linie();
            let t = l.teilung(s.art.form, s.rises.saturating_sub(1));
            let (links, rechts) = l.kante(t[cut].0, !s.art.form.gerade() && !s.art.form.podest());
            let _ = st;
            let (la, ra) = (map(links), map(rechts));
            let d = ra - la;
            let n = vec2(-d.y, d.x).normalized() * 5.;
            let mid = la + d * 0.5;
            let zick = [la - n, mid - d * 0.06 - n, mid + n * 1.6, mid + d * 0.06 - n * 1.6, ra + n];
            p.add(Shape::line(zick.to_vec(), Stroke::new(1.3f32, INK)));
        }
    }
    for rail in s.gelaender_linien() {
        let pts: Vec<Pos2> = rail.iter().map(|q| map(*q)).collect();
        p.add(Shape::line(pts, Stroke::new(1.8f32, if upper { SUB } else { ink })));
    }
    p.rect_stroke(
        hole,
        0,
        Stroke::new(if active { 2.1f32 } else { 1.4f32 }, TEAL),
        StrokeKind::Middle,
    );
    // Lauflinie: Kreis am Antritt, Pfeil am oberen Fertigfußboden.
    let l = s.linie();
    let t = l.teilung(s.art.form, s.rises.saturating_sub(1));
    let s0 = if upper { t.get(first).map_or(0., |v| v.0) } else { 0. };
    let total = l.laenge();
    let mut pts = vec![map(l.punkt(s0).0)];
    let mut acc = 0.;
    for w in l.punkte.windows(2) {
        acc += w[0].dist(w[1]);
        if acc > s0 + 1e-9 && acc < total - 1e-9 {
            pts.push(map(w[1]));
        }
    }
    let tip = map(s.end);
    let u = (tip - pts[pts.len() - 1]).normalized();
    let head = (s.width as f32 * scale * 0.22).clamp(4., 11.);
    let back = tip - u * head;
    pts.push(back);
    p.add(Shape::line(pts.clone(), Stroke::new(1.4f32, ink)));
    if !upper {
        p.circle_stroke(pts[0], (head * 0.45).max(2.6), Stroke::new(1.4f32, ink));
    }
    let wing = vec2(-u.y, u.x) * head * 0.45;
    p.add(Shape::convex_polygon(vec![tip, back + wing, back - wing], ink, Stroke::NONE));
}
fn floor(p: &Painter, r: Rect, finish: f32) {
    if r.width() < 1. || r.height() < 1. {
        return;
    }
    let split = r.top() + finish.min(r.height());
    p.rect_filled(r, 0, Color32::from_rgb(230, 237, 240));
    for n in 0..(r.width() / 10.) as usize {
        let x = r.left() + n as f32 * 10.;
        bar(
            p,
            pos2(x, r.bottom()),
            pos2((x + 7.).min(r.right()), (r.bottom() - 7.).max(split)),
            SUB,
            0.65,
        );
        if n % 2 == 0 {
            p.circle_filled(pos2(x + 3., (r.bottom() + split) * 0.5), 0.95, SUB);
        }
    }
    p.rect_filled(
        Rect::from_min_max(r.min, pos2(r.right(), split)),
        0,
        Color32::from_rgb(235, 219, 196),
    );
    bar(p, pos2(r.left(), split), pos2(r.right(), split), SUB, 0.9);
    p.rect_stroke(r, 0, Stroke::new(1.1f32, INK), StrokeKind::Inside);
    bar(p, r.left_top(), r.right_top(), WALNUT, 2.2);
}
fn profile(ui: &mut Ui, r: Rect, h: &House, e: &mut Edit) {
    let p = ui.painter_at(r);
    panel(&p, r);
    let s = &mut e.stair;
    let ix = s.lower;
    let a = &h.levels[ix];
    let b = &h.levels[ix + 1];
    let height = s.height(h) as f32;
    let length = s.len() as f32;
    let head = r.left_top() + vec2(17., 15.);
    p.text(head, Align2::LEFT_TOP, "Längsschnitt", sem(15.), INK);
    p.text(
        r.right_top() + vec2(-16., 16.),
        Align2::RIGHT_TOP,
        format!("{}  →  {}", h.name(ix), h.name(ix + 1)),
        sem(12.),
        TEAL,
    );
    let k = ((r.width() - 132.) / (length + 1.05))
        .min((r.height() - 144.) / (height + 0.28))
        .max(1.);
    let start = pos2(
        r.center().x - length * k * 0.5,
        r.center().y + height * k * 0.5 + 7.,
    );
    let end = start + vec2(length, -height) * k;
    let step = s.going() as f32 * k;
    let rise = s.rise(h) as f32 * k;
    let edge = start.x + s.covered as f32 * step;
    let uk = end.y + b.plate.depth() as f32 * k;
    let left = start.x - 0.58 * k;
    let right = end.x + 0.58 * k;
    let alt = h.z(ix);
    let col = if s.air(h) + 1e-8 < e.goal { RED } else { TEAL };
    let label = |pt: Pos2, anchor: Align2, text: String, color: Color32| {
        p.text(pt, anchor, text, sem(12.), color);
    };
    let guide = Color32::from_rgb(169, 188, 198);
    let dimtop = end.y - 34.;
    for x in [edge, end.x] {
        bar(&p, pos2(x, dimtop - 7.), pos2(x, end.y), guide, 0.85)
    }
    if !e.remove {
        dim(
            &p,
            pos2(edge, dimtop),
            pos2(end.x, dimtop),
            format!(
                "Öffnung   {}",
                m((s.rises - 1 - s.covered) as f64 * s.going())
            ),
            TEAL,
        );
    }
    floor(
        &p,
        Rect::from_min_max(
            pos2(left, end.y),
            pos2(if e.remove { right } else { edge }, uk),
        ),
        b.plate.finish as f32 * k,
    );
    floor(
        &p,
        Rect::from_min_max(pos2(end.x, end.y), pos2(right, uk)),
        b.plate.finish as f32 * k,
    );
    floor(
        &p,
        Rect::from_min_max(
            pos2(left, start.y),
            pos2(right, start.y + a.plate.depth() as f32 * k),
        ),
        a.plate.finish as f32 * k,
    );
    label(
        pos2(left, end.y - 6.),
        Align2::LEFT_BOTTOM,
        elevation(h.z(ix + 1)),
        INK,
    );
    label(
        pos2(left, start.y - 6.),
        Align2::LEFT_BOTTOM,
        elevation(alt),
        INK,
    );
    let x = right + 19.;
    for y in [start.y, end.y] {
        bar(&p, pos2(right, y), pos2(x + 5., y), guide, 0.9)
    }
    dim(&p, pos2(x, start.y), pos2(x, end.y), m(height as f64), INK);
    if e.remove {
        return;
    }
    let run = vec2(step, -rise);
    let c = start + vec2(0., -rise * 0.15);
    let d = end + vec2(0., rise * 0.85);
    let depth = vec2(0., (k * 0.145).min(21.));
    p.add(Shape::convex_polygon(
        vec![c, d, d + depth, c + depth.min(vec2(0., rise * 0.15))],
        SLATE,
        Stroke::new(1f32, INK),
    ));
    let t = (k * 0.043).clamp(1.6, 6.5);
    for j in 0..s.rises - 1 {
        let at = start + run * j as f32;
        let a = at - vec2(0., rise);
        p.rect_filled(Rect::from_min_max(a, pos2(a.x + t * 0.6, at.y)), 0, WALNUT);
        p.rect(
            Rect::from_min_size(a - vec2(t * 0.36, 0.), vec2(step + t * 0.36, t)),
            0,
            WOOD,
            Stroke::new(0.9f32, WALNUT),
            StrokeKind::Inside,
        );
    }
    let before = pos2(edge, start.y - s.covered as f32 * rise);
    let handle = pos2(edge, uk);
    let measure = (edge - step * 0.53).max(left + 6.);
    bar(&p, handle, before, col, 0.8);
    dim(
        &p,
        pos2(measure, before.y),
        pos2(measure, uk),
        m(s.air(h)),
        col,
    );
    let y = start.y + a.plate.depth() as f32 * k + 22.;
    for x in [start.x, end.x] {
        bar(&p, pos2(x, start.y), pos2(x, y + 5.), guide, 0.9);
    }
    dim(
        &p,
        pos2(start.x, y),
        pos2(end.x, y),
        format!("{} × {}   =   {}", s.rises - 1, mm(s.going()), m(s.len())),
        INK,
    );
    let resp = ui
        .interact(
            Rect::from_center_size(handle, vec2(26., 26.)),
            Id::new("Öffnungsgriff"),
            Sense::drag(),
        )
        .on_hover_cursor(CursorIcon::ResizeHorizontal)
        .on_hover_text("Deckenkante ziehen · rastet an den Stufen ein");
    if resp.dragged() {
        if let Some(ptr) = resp.interact_pointer_pos() {
            s.covered = (((ptr.x - start.x) / step).round() as usize).min(s.rises - 2)
        }
    }
    dot(&p, handle);
    if r.width() > 425. && r.height() > 380. {
        let ct = pos2(start.x + length * k * 0.72, start.y - height * k * 0.19);
        label(
            ct,
            Align2::CENTER_BOTTOM,
            format!("{} Steigungen", s.rises),
            SUB,
        );
        label(ct + vec2(0., 5.), Align2::CENTER_TOP, mm(s.rise(h)), TEAL);
    }
    p.text(
        r.left_bottom() + vec2(16., -12.),
        Align2::LEFT_BOTTOM,
        "Deckenkante am türkisen Punkt ziehen",
        FontId::proportional(11.),
        SUB,
    );
}
fn plan(ui: &mut Ui, r: Rect, h: &House, doc: &Doc, e: &mut Edit) {
    let p = ui.painter_at(r);
    panel(&p, r);
    let s = &mut e.stair;
    let ix = s.lower + e.upper as usize;
    let f = &h.levels[ix];
    let mut lo = f.plate.outline[0];
    let mut hi = lo;
    for &a in &f.plate.outline {
        lo = crate::treppe::rect(lo, a).0;
        hi = crate::treppe::rect(hi, a).1;
    }
    let v = r.shrink2(vec2(12., 44.));
    let k = (v.width() / (hi.x - lo.x + 2.6) as f32)
        .min(v.height() / (hi.y - lo.y + 2.6) as f32)
        .max(0.01);
    let o = v.center() - vec2((lo.x + hi.x) as f32, (lo.y + hi.y) as f32) * (k * 0.5);
    let map = |pt: Pt| o + vec2(pt.x as f32, pt.y as f32) * k;
    let world = |p: Pos2| {
        Pt::new(
            (((p.x - o.x) / k) * 20.).round() as f64 / 20.,
            (((p.y - o.y) / k) * 20.).round() as f64 / 20.,
        )
    };
    let pen = ui.painter_at(v);
    for t in crate::platte::dreiecke(&f.plate.outline) {
        pen.add(Shape::convex_polygon(
            t.into_iter().map(map).collect(),
            PAPER,
            Stroke::NONE,
        ));
    }
    crate::planbild::draw(&pen, h.doc(doc, ix), o, k, None, &[], None);
    if !e.remove {
        draw_stair(&pen, o, k, s, e.upper, true)
    }
    if e.place {
        let response = ui
            .interact(v, Id::new("Stufen setzen"), Sense::click())
            .on_hover_cursor(CursorIcon::Crosshair);
        if let Some(ptr) = response.hover_pos() {
            let b = world(ptr);
            if let Some(a) = e.a {
                bar(&pen, map(a), map(axis(a, b)), TEAL, 3.);
                dot(&pen, map(a))
            }
            if response.clicked() {
                if let Some(a) = e.a {
                    let b = axis(a, b);
                    if (0.5..=24.).contains(&a.dist(b)) {
                        s.start = a;
                        s.end = b;
                        e.place = false;
                        e.a = None
                    }
                } else {
                    e.a = Some(b)
                }
            }
        }
    } else if !e.remove {
        for (i, pt) in [s.start, s.end, (s.start + s.end) * 0.5]
            .into_iter()
            .enumerate()
        {
            let a = map(pt);
            let resp = ui
                .interact(
                    Rect::from_center_size(a, vec2(19., 19.)),
                    Id::new(("Lauf", i)),
                    Sense::drag(),
                )
                .on_hover_cursor(CursorIcon::Grab)
                .on_hover_text(["Antritt ziehen", "Austritt ziehen", "Lauf verschieben"][i]);
            if resp.dragged() {
                if let Some(ptr) = resp.interact_pointer_pos() {
                    let v = world(ptr);
                    if i == 2 {
                        let shift = v - pt;
                        s.start = s.start + shift;
                        s.end = s.end + shift
                    } else {
                        let b = if i == 0 { s.end } else { s.start };
                        let q = axis(b, v);
                        if (0.5..=24.).contains(&q.dist(b)) {
                            if i == 0 {
                                s.start = q
                            } else {
                                s.end = q
                            }
                        }
                    }
                }
            }
            if i == 2 {
                pen.rect_filled(Rect::from_center_size(a, vec2(10., 10.)), 2, TEAL);
            } else {
                dot(&pen, a)
            }
        }
    }
    p.text(
        r.left_top() + vec2(13., 14.),
        Align2::LEFT_TOP,
        format!("Grundriss   ·   {}", h.name(ix)),
        sem(14.),
        INK,
    );
    let toggle = Rect::from_min_size(r.right_top() + vec2(-83., 9.), vec2(72., 28.));
    if ui
        .put(
            toggle,
            Button::new(bold(if e.upper { "Antritt" } else { "Austritt" }, 12.)),
        )
        .clicked()
    {
        e.upper = !e.upper;
    }
    let note = if e.place {
        if e.a.is_some() {
            "2   Austritt setzen"
        } else {
            "1   Antritt setzen"
        }
    } else {
        "Enden ziehen  ·  Mitte verschiebt den Lauf"
    };
    p.text(
        r.center_bottom() + vec2(0., -13.),
        Align2::CENTER_BOTTOM,
        note,
        FontId::proportional(11.),
        if e.place { TEAL } else { SUB },
    );
}
fn head(ui: &mut Ui, a: &str, b: &str) {
    ui.horizontal(|ui| {
        ui.label(bold(a, 14.));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(txt(b));
        });
    });
}
/// Öffnungsfläche der übrigen Treppen in derselben Platte.
fn weitere_oeffnungen(h: &House, k: crate::treppe::Kennung) -> f64 {
    h.treppen_in(k.lower + 1).filter(|s| s.kennung() != k).map(Stair::area).sum()
}
fn stats(ui: &mut Ui, r: Rect, h: &House, e: &Edit) {
    let s = &e.stair;
    let p = ui.painter_at(r);
    panel(&p, r);
    let qty = if e.remove { 0. } else { s.area() };
    let pl = &h.levels[s.lower + 1].plate;
    // BIM-27: Der Beton der Platte enthält auch die Öffnungen der übrigen Treppen.
    let andere = weitere_oeffnungen(h, e.base.kennung());
    let list = [
        ("Steigung", mm(s.rise(h))),
        ("Auftritt", mm(s.going())),
        ("Unter der Decke", m(s.air(h))),
        ("Öffnung", format!("{} m²", dec(qty, 3))),
        (
            "Beton netto",
            format!("{} m³", dec(pl.volume() - (qty + andere) * pl.slab, 3)),
        ),
    ];
    let w = r.width() / list.len() as f32;
    for (j, (title, value)) in list.iter().enumerate() {
        let a = pos2(r.left() + w * j as f32, r.center().y);
        if j > 0 {
            bar(&p, a - vec2(0., 18.), a + vec2(0., 18.), EDGE, 1.)
        }
        p.text(
            a + vec2(13., -3.),
            Align2::LEFT_BOTTOM,
            *title,
            FontId::proportional(11.5),
            SUB,
        );
        p.text(
            a + vec2(13., 2.),
            Align2::LEFT_TOP,
            if e.remove && j < 3 { "—" } else { value },
            sem(if w < 145. { 14. } else { 16. }),
            if j == 2 && s.air(h) + 1e-8 < e.goal {
                RED
            } else if j == 3 {
                TEAL
            } else {
                INK
            },
        );
    }
}
fn properties(ui: &mut Ui, h: &House, e: &mut Edit) {
    let s = &mut e.stair;
    let ix = s.lower;
    head(
        ui,
        "Treppenlauf",
        &format!("{} → {}", h.name(ix), h.name(ix + 1)),
    );
    ui.label(txt(format!(
        "Fertigboden   {} → {}",
        elevation(h.z(ix)),
        elevation(h.z(ix + 1))
    )));
    ui.add_enabled_ui(!e.remove, |ui| {
        ui.columns(2, |col| {
            col[0].label(txt("Steigungen"));
            col[0].add_sized(
                [col[0].available_width(), 29.],
                DragValue::new(&mut s.rises).range(3..=48).speed(0.1),
            );
            s.covered = s.covered.min(s.rises - 2);
            field(&mut col[1], "Laufbreite", &mut s.width, 0.4..=4., false);
        });
        let mut length = s.len();
        ui.columns(2, |col| {
            if field(&mut col[0], "Lauflänge", &mut length, 0.5..=24., false) {
                s.end = s.start + s.axis() * length;
            }
            field(
                &mut col[1],
                "Zugabe je Seite",
                &mut s.margin,
                0.0..=0.4,
                false,
            );
        });
        ui.horizontal(|ui| {
            if ui
                .button(if e.place { "Abbrechen" } else { "Neu zeichnen" })
                .clicked()
            {
                e.place = !e.place;
                e.a = None
            }
            if ui.button("Umkehren").clicked() {
                std::mem::swap(&mut s.start, &mut s.end)
            }
        });
        CollapsingHeader::new("Position und Richtung").show(ui, |ui| {
            let last = s.start;
            let len = s.len();
            ui.columns(2, |col| {
                field(
                    &mut col[0],
                    "Antritt X",
                    &mut s.start.x,
                    -100000.0..=100000.,
                    false,
                );
                field(
                    &mut col[1],
                    "Antritt Y",
                    &mut s.start.y,
                    -100000.0..=100000.,
                    false,
                );
            });
            s.end = s.end + (s.start - last);
            ui.horizontal(|ui| {
                for (t, v) in [
                    ("→", Pt::new(1., 0.)),
                    ("←", Pt::new(-1., 0.)),
                    ("↑", Pt::new(0., -1.)),
                    ("↓", Pt::new(0., 1.)),
                ] {
                    if ui.selectable_label(s.axis().dist(v) < 0.0001, t).clicked() {
                        s.end = s.start + v * len
                    }
                }
            });
        });
        ui.separator();
        head(ui, "Deckenöffnung", &h.name(ix + 1));
        ui.label(txt(format!(
            "{} × {}",
            m(s.len() - s.going() * s.covered as f64),
            m(s.width + s.margin * 2.)
        )));
        ui.horizontal(|ui| {
            ui.label(txt("Überdeckte Auftritte"));
            ui.add(
                DragValue::new(&mut s.covered)
                    .range(0..=s.rises - 2)
                    .speed(0.1),
            );
        });
        ui.horizontal(|ui| {
            ui.label(txt("Frei ab")).on_hover_text("Senkrecht vom letzten überdeckten Auftritt bis zur Unterkante der Rohdecke. Eigenes Entwurfsziel.");
            ui.add(
                DragValue::new(&mut e.goal)
                    .range(1.0..=4.5)
                    .speed(0.01)
                    .fixed_decimals(3)
                    .custom_formatter(|n,_|format!("{:.3}",n).replace('.',","))
                    .custom_parser(|s|s.trim().replace(',',".").parse::<f64>().ok())
                    .suffix(" m"),
            );
            if ui
                .button("Einpassen")
                .on_hover_text("Kleinste Öffnung im Stufenraster für dein freies Maß")
                .clicked()
            {
                let _ = s.optimize(h, e.goal);
            }
        });
        if h.levels[s.lower].clear<e.goal{
            ui.label(bold("Das Ziel liegt über der lichten Höhe dieser Ebene.",12.).color(RED));
        }else if s.air(h) + 1e-8 < e.goal {
            ui.label(bold("Freies Maß unter deinem Ziel.", 12.).color(RED));
        }
    });
    let was = e.base.was.as_ref();
    if e.remove || was != Some(s) {
        ui.separator();
        head(
            ui,
            if e.remove {
                "Treppe entfernen"
            } else if e.suggested.is_some() {
                "KI-Vorschlag prüfen"
            } else {
                "Änderung prüfen"
            },
            &h.name(ix + 1),
        );
        let p = &h.levels[ix + 1].plate;
        let old = was.map_or(0., Stair::area);
        let new = if e.remove { 0. } else { s.area() };
        let andere = weitere_oeffnungen(h, e.base.kennung());
        if let Some(v) = was.filter(|_| !e.remove) {
            if v.rises != s.rises {
                ui.label(txt(format!(
                    "{} → {} Steigungen   ·   {} → {}",
                    v.rises,
                    s.rises,
                    mm(v.rise(h)),
                    mm(s.rise(h))
                )));
            }
            if v.covered != s.covered || v.rises != s.rises {
                ui.label(txt(format!("Frei   {} → {}", m(v.air(h)), m(s.air(h)))));
            }
            if v.start != s.start || v.end != s.end {
                ui.label(txt(format!(
                    "Neue Lage   X {}   Y {}   →   X {}   Y {}",
                    dec(s.start.x, 2),
                    dec(s.start.y, 2),
                    dec(s.end.x, 2),
                    dec(s.end.y, 2)
                )));
            }
            if v.width != s.width {
                ui.label(txt(format!("Breite   {} → {}", m(v.width), m(s.width))));
            }
            if v.margin != s.margin {
                ui.label(txt(format!("Zugabe   {} → {}", mm(v.margin), mm(s.margin))));
            }
        }
        ui.label(
            bold(
                format!("Öffnung   {} → {} m²", dec(old, 3), dec(new, 3)),
                13.,
            )
            .color(TEAL),
        );
        ui.label(txt(format!(
            "Beton   {} → {} m³",
            dec(p.volume() - (old + andere) * p.slab, 3),
            dec(p.volume() - (new + andere) * p.slab, 3)
        )));
        if let Some(v) = &e.suggested {
            if v != s {
                ui.label(bold(format!("Von Hand geändert   ·   KI hatte {} Steigungen und {} m² Öffnung vorgesehen.",v.rises,dec(v.area(),3)),12.).color(TEAL));
            }
            ui.label(bold("Offener Anschluss   ·   KI", 12.).color(SUB));
            ui.label(txt(&e.question));
        }
    }
    if was.is_some() {
        ui.checkbox(&mut e.remove, "Treppe entfernen und Öffnung schließen");
    }
    if let Some(l) = h.stair_log.iter().rev().find(|l| {
        l.original
            .as_ref()
            .or(l.applied.as_ref())
            .is_some_and(|s| s.kennung() == e.base.kennung())
    }) {
        ui.collapsing("Letzte Übernahme", |ui| {
            ui.label(txt(if l.task.is_empty() {
                "Von Hand"
            } else {
                &l.task
            }));
            for (label, v) in [
                ("Vorher", &l.original),
                ("KI", &l.proposed),
                ("Übernommen", &l.applied),
            ] {
                if let Some(v) = v {
                    ui.label(txt(format!(
                        "{label}    {} Steigungen   ·   {} m breit   ·   {} m²",
                        v.rises,
                        dec(v.width, 2),
                        dec(v.area(), 3)
                    )));
                }
            }
            if l.applied.is_none() {
                ui.label(txt("Treppe entfernt."));
            }
            ui.label(txt(&l.question));
        });
    }
}
impl Plan {
    pub fn stair_link(&mut self) {
        if let Some(h) = self.book.house.as_ref().filter(|h| h.levels.len() > 1) {
            let k = self
                .st
                .edit
                .as_ref()
                .filter(|e| e.changed() || self.st.job.is_some())
                .map(|e| e.base.kennung())
                .unwrap_or_else(|| {
                    // Ab dem aktiven Geschoss die erste vorhandene Treppe.
                    let lower = h.active.min(h.levels.len() - 2);
                    let erste = h.laeufe(lower).next();
                    erste.map_or(lower.into(), |s| s.kennung())
                });
            self.open_stair(k)
        } else {
            self.note("Lege in 3D zuerst zwei Geschosse an.", false)
        }
    }
    pub fn stair_ui(&mut self, c: &Context) {
        let Some(h) = self.book.house.clone() else {
            self.st.open = false;
            return;
        };
        let Some(mut e) = self
            .st
            .edit
            .clone()
            .filter(|e| e.base.ix + 1 < h.levels.len())
        else {
            self.st.open = false;
            self.st.edit = None;
            return;
        };
        let ix = e.base.ix;
        let k = e.base.kennung();
        let strip = || {
            Frame::new()
                .fill(WHITE)
                .stroke(Stroke::new(1f32, EDGE))
                .inner_margin(Margin::symmetric(16, 0))
        };
        let mut view = false;
        let mut wahl = k;
        let mut cut = false;
        let mut start = false;
        let mut reset = false;
        let mut apply = false;
        TopBottomPanel::top("stair_head")
            .exact_height(54.)
            .frame(strip())
            .show(c, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.label(bold("Treppe", 17.));
                    ui.add_enabled_ui(!e.changed() && self.st.job.is_none(), |ui| {
                        ComboBox::from_id_salt("Treppenpaar")
                            .selected_text(format!("{}  →  {}{}", h.name(ix), h.name(ix + 1), k.zusatz()))
                            .width(if k.nr > 0 { 176. } else { 123. })
                            .show_ui(ui, |ui| {
                                for lower in 0..h.levels.len() - 1 {
                                    let paar = format!("{}  →  {}", h.name(lower), h.name(lower + 1));
                                    let mut vorhanden: Vec<Kennung> =
                                        h.laeufe(lower).map(Stair::kennung).collect();
                                    let voll = vorhanden.len() >= crate::treppe::JE_PAAR;
                                    if vorhanden.is_empty() {
                                        vorhanden.push(lower.into());
                                    }
                                    let neu = Kennung { lower, nr: h.freie_nr(lower) };
                                    let weitere = !voll && !vorhanden.contains(&neu);
                                    for k in vorhanden {
                                        ui.selectable_value(&mut wahl, k, format!("{paar}{}", k.zusatz()));
                                    }
                                    if weitere {
                                        ui.selectable_value(&mut wahl, neu, format!("{paar} · weitere Treppe"));
                                    }
                                }
                            });
                    });
                    ui.separator();
                    ui.label(
                        bold(
                            if e.remove {
                                "Rückbau"
                            } else if e.suggested.is_some() {
                                "KI-Entwurf"
                            } else if e.changed() {
                                "Vorschau"
                            } else {
                                "Modellstand"
                            },
                            13.,
                        )
                        .color(TEAL),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        view = key(ui, 112., 32., "cube", "3D-Modell", false, false)
                            .on_hover_text("Übernommenen Stand mit geöffnetem Dach zeigen")
                            .clicked();
                        ui.add_enabled_ui(!e.changed() && e.base.was.is_some(), |ui| {
                            cut = button(ui, 144., "Schnitt am Lauf", false)
                                .on_hover_text("Schnittlinie A–A auf die Laufachse setzen")
                                .clicked()
                        });
                        if ui.available_width() > 151. {
                            if ui
                                .add_enabled_ui(self.st.job.is_none(), |ui| {
                                    button(ui, 145., "L- / U-Treppe", false)
                                })
                                .inner
                                .on_hover_text("Podesttreppe auf freien Platten entwerfen")
                                .clicked()
                            {
                                self.open_turns();
                            }
                        }
                    });
                });
            });
        TopBottomPanel::bottom("stair_ai").exact_height(65.).frame(strip()).show(c,|ui|{
            ui.horizontal_centered(|ui|{
                let r=ui.allocate_space(vec2(24.,30.)).1;icon(ui.painter(),r.center(),"ai",TEAL);
                ui.label(bold("Treppen-KI",14.));
                if let Some(j)=&self.st.job{
                    ui.spinner();ui.label(txt(format!("{} s   ·   Variante wird vorbereitet. Du kannst im Plan weiterzeichnen.",j.when.elapsed().as_secs())));
                    if ui.button("Abbrechen").clicked(){self.cancel_stair();}
                    if ui.button("Weiterzeichnen").clicked(){self.tool(Tool::Select)}
                }else if e.suggested.is_some(){
                    ui.add_sized(vec2((ui.available_width()-230.).max(80.),32.),Label::new(txt(&e.text)).truncate()).on_hover_text(&e.text);
                    ui.with_layout(Layout::right_to_left(Align::Center),|ui|{ui.label(bold("Maße rechts direkt korrigieren",13.).color(TEAL));});
                }else if self.dictation.is_some(){ui.label(txt("Diktat läuft …"));}
                else{
                    if ui.button("Diktat").clicked(){self.st.voice=true;self.st.prompt.clear();self.dictate(c)}
                    let w=(ui.available_width()-269.).max(130.);
                    let response=ui.add_sized([w,35.],TextEdit::singleline(&mut self.st.prompt).hint_text("Steigungen und freie Höhe nennen …").char_limit(800).margin(Margin::symmetric(10,8)));
                    if ui.button("Beispiel").clicked(){self.st.prompt=BRIEF.into();}
                    start=button(ui,171.,"Variante ausarbeiten",true).clicked()||response.lost_focus()&&ui.input(|i|i.key_pressed(Key::Enter));
                }
            });
        });
        SidePanel::right("stair_props")
            .exact_width((c.screen_rect().width() * 0.247).clamp(298., 370.))
            .resizable(false)
            .frame(strip().inner_margin(Margin::symmetric(14, 12)))
            .show(c, |ui| {
                let height = ui.available_height();
                ScrollArea::vertical()
                    .id_salt(("stair_props", ix))
                    .max_height((height - 64.).max(140.))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        properties(ui, &h, &mut e);
                        if let Err(msg) = e.check(&h, &self.doc) {
                            ui.label(bold(msg, 12.).color(RED));
                        }
                        if !self.st.error.is_empty() {
                            ui.label(bold(&self.st.error, 12.).color(RED));
                        }
                    });
                ui.separator();
                ui.horizontal(|ui| {
                    reset = button(ui, 101., "Verwerfen", false).clicked();
                    ui.add_enabled_ui(
                        e.changed() && e.check(&h, &self.doc).is_ok() && !e.place,
                        |ui| {
                            apply = button(
                                ui,
                                ui.available_width(),
                                if e.remove { "Entfernen" } else { "Übernehmen" },
                                true,
                            )
                            .clicked()
                        },
                    );
                });
            });
        CentralPanel::default()
            .frame(Frame::new().fill(PAPER).inner_margin(Margin::same(14)))
            .show(c, |ui| {
                let r = ui.available_rect_before_wrap();
                self.area = r;
                let info = Rect::from_min_max(pos2(r.left(), r.bottom() - 67.), r.max);
                let top = r.top();
                let bottom = info.top() - 12.;
                let split = r.right() - (r.width() * 0.355).max(270.);
                let section = Rect::from_min_max(r.min, pos2(split - 11., bottom));
                let loc = Rect::from_min_max(pos2(split, top), pos2(r.right(), bottom));
                if self.st.large || e.place {
                    plan(
                        ui,
                        Rect::from_min_max(r.min, pos2(r.right(), bottom)),
                        &h,
                        &self.doc,
                        &mut e,
                    );
                } else {
                    profile(ui, section, &h, &mut e);
                    plan(ui, loc, &h, &self.doc, &mut e);
                    let caption = Rect::from_min_max(
                        pos2(loc.left() + 13., loc.top() + 46.),
                        pos2(loc.right() - 13., loc.top() + 76.),
                    );
                    if loc.height() > 348. {
                        let p = ui.painter_at(loc);
                        p.text(
                            caption.left_top(),
                            Align2::LEFT_TOP,
                            if e.upper {
                                "Deckenöffnung"
                            } else {
                                "Laufrichtung"
                            },
                            FontId::proportional(12.),
                            SUB,
                        );
                    }
                }
                let at = Rect::from_min_size(pos2(r.right() - 111., bottom - 73.), vec2(97., 28.));
                if !e.place
                    && ui
                        .put(
                            at,
                            Button::new(bold(
                                if self.st.large {
                                    "Verkleinern"
                                } else {
                                    "Vergrößern"
                                },
                                12.,
                            )),
                        )
                        .clicked()
                {
                    self.st.large = !self.st.large;
                }
                stats(ui, info, &h, &e);
            });
        self.st.edit = Some(e);
        if wahl != k {
            self.open_stair(wahl);
            return;
        }
        if reset {
            if h.treppe(k).is_none() {
                self.cancel_stair();
                self.st.edit = None;
                self.tool(Tool::Select);
            } else {
                self.reset_stair(k)
            }
        }
        if apply {
            match self.approve_stair() {
                Ok(()) => {}
                Err(msg) => self.st.error = msg,
            }
        }
        if start {
            if let Err(msg) = self.start_stair(c) {
                self.st.error = msg
            }
        }
        if view {
            self.tool(Tool::Select);
            self.perspective = true;
            self.bau.gap = 0.;
            self.bau.cap = false;
            self.view.pitch = 0.98;
            self.view.renderer.invalidate();
        }
        if cut {
            if let Some(s) = h.treppe(k) {
                self.switch_floor(ix);
                self.open_section();
                self.set_axis(s.line())
            }
        }
    }
}
