//! Bildschirmfeste Beschriftung und maßstäbliche Schichtstreifen im Grundriss.
use crate::{
    app::{INK, TEAL},
    detail::{Book, Spec},
    kern::{Doc, Item, Kind, Pt},
    raeume::Raum,
};
use eframe::egui::{
    pos2, vec2, Color32 as Col, FontId, Painter, Pos2, Rect, Shape, Stroke, TextStyle, Vec2,
};

#[derive(Clone, Copy)]
struct View {
    o: Pos2,
    scale: f32,
}
impl View {
    fn at(self, q: Pt) -> Pos2 {
        pos2(
            (self.o.x as f64 + q.x * self.scale as f64) as f32,
            (self.o.y as f64 + q.y * self.scale as f64) as f32,
        )
    }
}

// Intervall des Segments innerhalb eines Streifens.
fn clip(a: f32, b: f32, lo: f32, hi: f32) -> Option<(f32, f32)> {
    let d = b - a;
    if d.abs() < 1e-6 {
        return (a >= lo && a <= hi).then_some((0., 1.));
    }
    let (u, v) = ((lo - a) / d, (hi - a) / d);
    let end = u.max(v).min(1.);
    let start = u.min(v).max(0.);
    (start <= end).then_some((start, end))
}

fn touches(a: Pos2, b: Pos2, r: Rect) -> bool {
    if let (Some((u, v)), Some((s, t))) = (
        clip(a.x, b.x, r.min.x, r.max.x),
        clip(a.y, b.y, r.min.y, r.max.y),
    ) {
        return u.max(s) <= v.min(t);
    }
    false
}

fn inside(poly: &[Pos2], r: Rect) -> bool {
    let c = r.center();
    let mut odd = false;
    for (&a, &b) in poly.iter().zip(poly.iter().cycle().skip(1)) {
        if touches(a, b, r) {
            return false;
        }
        if (a.y > c.y) != (b.y > c.y) && a.x + (b.x - a.x) * (c.y - a.y) / (b.y - a.y) > c.x {
            odd = !odd;
        }
    }
    odd
}

fn reserved(doc: &Doc, v: View) -> Vec<Rect> {
    let mut boxes = Vec::new();
    for i in &doc.items {
        let (a, b) = (v.at(i.a), v.at(i.b));
        let span = Rect::from_two_pos(a, b);
        let r = match i.kind {
            Kind::Light | Kind::Air => {
                let radius =
                    (v.scale * if i.kind == Kind::Light { 0.12 } else { 0.15 }).max(7.) + 5.;
                Rect::from_center_size(a, Vec2::splat(2. * radius))
            }
            Kind::Door => {
                let d = b - a;
                let leaf = vec2(-d.y, d.x);
                span.union(Rect::from_two_pos(a + leaf, b + leaf))
                    .expand(3.)
            }
            Kind::Dim => {
                boxes.push(Rect::from_center_size(span.center(), vec2(80., 44.)));
                span.expand(7.)
            }
            Kind::Line => span.expand(3.),
            Kind::Circle => Rect::from_center_size(a, Vec2::splat(2. * a.distance(b) + 6.)),
            Kind::Window => span.expand(0.5 * v.scale * i.thick as f32 + 3.),
            Kind::Wall => continue,
        };
        boxes.push(r);
    }
    boxes
}

fn placement(room: &Raum, v: View, viewport: Rect, size: Vec2, avoid: &[Rect]) -> Option<Rect> {
    let poly: Vec<_> = room.punkte.iter().map(|&pt| v.at(pt)).collect();
    let mut bounds = Rect::NOTHING;
    for &p in &poly {
        bounds.extend_with(p);
    }
    bounds = bounds.intersect(viewport);
    if bounds.width() < size.x + 5. || bounds.height() < size.y + 5. {
        return None;
    }
    let local: Vec<_> = avoid.iter().filter(|r| bounds.intersects(**r)).collect();
    let fit = |c: Pos2| {
        let r = Rect::from_center_size(pos2(c.x.round(), c.y.round()), size);
        let safe = r.expand(2.5);
        (bounds.contains(safe.min)
            && bounds.contains(safe.max)
            && !local.iter().any(|b| b.intersects(safe))
            && inside(&poly, safe))
        .then_some(r)
    };
    let c = v.at(room.mitte);
    if let Some(r) = fit(c) {
        return Some(r);
    }
    // Bei mittigen Leuchten und Auslässen die Achse des Raums beibehalten.
    let dy = size.y * 0.5 + 19. + (v.scale * 0.15 - 8.).max(0.);
    let dx = size.x * 0.5 + 20. + (v.scale * 0.15 - 8.).max(0.);
    for delta in [vec2(0., -dy), vec2(0., dy), vec2(-dx, 0.), vec2(dx, 0.)] {
        if let Some(r) = fit(c + delta) {
            return Some(r);
        }
    }
    // Bei konkaven Räumen und engen Ausschnitten auf der sichtbaren Fläche suchen.
    let room_for_center = Rect::from_min_max(
        bounds.min + size * 0.5 + Vec2::splat(3.),
        bounds.max - size * 0.5 - Vec2::splat(3.),
    );
    let mut best = None;
    let mut score = f32::INFINITY;
    for j in 0..=8 {
        for i in 0..=6 {
            let q = room_for_center.min
                + vec2(
                    room_for_center.width() * i as f32 / 6.,
                    room_for_center.height() * j as f32 / 8.,
                );
            let d = q.distance_sq(c);
            if d < score {
                if let Some(r) = fit(q) {
                    best = Some(r);
                    score = d;
                }
            }
        }
    }
    best
}

/// Raumschilder. `belegt` sind Schilder anderer Ebenen, denen sie ausweichen.
pub fn labels(p: &Painter, rooms: &[Raum], doc: &Doc, book: &Book, o: Pos2, scale: f32, belegt: &[Rect]) {
    if rooms.is_empty() || !scale.is_finite() || scale <= 0. {
        return;
    }
    let v = View { o, scale };
    let mut avoid = reserved(doc, v);
    avoid.extend(belegt.iter().map(|r| r.expand(3.)));
    avoid.retain(|r| r.intersects(p.clip_rect()));
    // Die App verwendet Inter Semibold für Schaltflächen.
    let mut font = p
        .ctx()
        .style()
        .text_styles
        .get(&TextStyle::Button)
        .cloned()
        .unwrap_or_else(|| FontId::proportional(13.));
    let stamps = crate::raumdaten::stamps(book, book.index(), rooms);
    for (stamp, r) in stamps.into_iter().zip(rooms) {
        if r.punkte.len() < 3 {
            continue;
        }
        let mut visible = Rect::NOTHING;
        for &pt in &r.punkte {
            visible.extend_with(v.at(pt));
        }
        let visible = visible.intersect(p.clip_rect());
        // PLN-07: Ein von Hand versetztes Schild braucht keinen Platz im Raum.
        let schluessel = format!("raum:{}", stamp.key);
        let hand = book.texte.versetzt(crate::text::schild::Ansicht::Grundriss { ebene: book.index() }, &schluessel);
        // Schon die beiden obligatorischen Zeilen benötigen mehr Platz.
        if !hand && (visible.width() < 10. || visible.height() < 20.) {
            continue;
        }
        font.size = 11.5;
        let heading = stamp.info.number;
        let mut lines = vec![(p.layout_no_wrap(heading, font.clone(), TEAL), TEAL)];
        let named = !stamp.info.name.is_empty();
        if named {
            lines.push((p.layout_no_wrap(stamp.info.name, font.clone(), INK), INK));
        }
        font.size = 13.5;
        let area = format!("{:.2} m²", r.flaeche).replace('.', ",");
        lines.push((p.layout_no_wrap(area, font.clone(), INK), INK));
        if !r.innen {
            lines.push((
                p.layout_no_wrap("Achsfläche".into(), FontId::proportional(11.), INK),
                INK,
            ));
        }
        // In schmalen Räumen haben Nummer, Bezugsfläche und Wert Vorrang.
        let mut compact = !named;
        let (rect, h) = loop {
            let w = lines.iter().map(|(g, _)| g.size().x).fold(0., f32::max);
            let h = lines.iter().map(|(g, _)| g.size().y).sum::<f32>() + (lines.len() - 1) as f32;
            if hand {
                break (Rect::from_center_size(v.at(r.mitte), vec2(w + 5., h + 3.)), h);
            }
            if let Some(rect) = placement(r, v, p.clip_rect(), vec2(w + 5., h + 3.), &avoid) {
                break (rect, h);
            }
            if compact {
                break (Rect::NOTHING, 0.);
            }
            lines.remove(1);
            compact = true;
        };
        if !rect.is_positive() {
            continue;
        }
        if !hand {
            avoid.push(rect.expand(3.));
        }
        crate::text::bildschirm::gruppe(p, || schluessel, Some(v.at(r.mitte)), || {
            p.rect_filled(rect, 2, Col::from_white_alpha(232));
            let mut y = rect.center().y - h * 0.5;
            for (g, col) in lines {
                let x = rect.center().x - g.size().x * 0.5;
                let advance = g.size().y + 1.;
                p.galley(pos2(x, y), g, col);
                y += advance;
            }
        });
    }
}

struct Axis {
    a: Pos2,
    along: Vec2,
    outside: Vec2,
    len: f32,
    half: f32,
}
impl Axis {
    fn new(w: &Item, v: View) -> Self {
        let a = v.at(w.a);
        let delta = v.at(w.b) - a;
        let along = delta.normalized();
        Self {
            a,
            along,
            outside: vec2(along.y, -along.x),
            len: delta.length(),
            half: w.thick as f32 * v.scale * 0.5,
        }
    }
    fn point(&self, x: f32, depth: f32) -> Pos2 {
        self.a + self.along * x + self.outside * (self.half - depth)
    }
    fn spans(&self, doc: &Doc, id: u32, v: View) -> Vec<(f32, f32)> {
        let mut cuts = Vec::new();
        for item in &doc.items {
            if item.id == id {
                continue;
            }
            let (a, b) = (v.at(item.a) - self.a, v.at(item.b) - self.a);
            let (x, y) = (a.dot(self.along), b.dot(self.along));
            let (n, m) = (a.dot(self.outside), b.dot(self.outside));
            if item.host == id && item.kind.is_opening() {
                cuts.push((x.min(y) - 7., x.max(y) + 7.));
                continue;
            }
            // Endgriffe aller Werkzeuge sowie Leuchten und Auslässe schützen.
            let radius = if matches!(item.kind, Kind::Light | Kind::Air) {
                (v.scale * 0.15).max(7.) + 6.
            } else {
                7.
            };
            for (s, t) in [(x, n), (y, m)] {
                if t.abs() < self.half + radius {
                    cuts.push((s - radius, s + radius));
                }
            }
            if !matches!(item.kind, Kind::Wall | Kind::Line | Kind::Dim) {
                continue;
            }
            let width = if item.kind == Kind::Wall {
                v.scale * item.thick as f32 * 0.5
            } else {
                1.
            };
            let d = (b - a).normalized();
            let reach = self.half + width * d.dot(self.along).abs() + 1.;
            if let Some((t1, t2)) = clip(n, m, -reach, reach) {
                let margin = width * d.dot(self.outside).abs() + 1.5;
                let (s1, s2) = (x + (y - x) * t1, x + (y - x) * t2);
                cuts.push((s1.min(s2) - margin, s1.max(s2) + margin));
            }
        }
        cuts.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        let mut spans = Vec::new();
        let mut at = 7.0_f32;
        let end = self.len - 7.;
        for (lo, hi) in cuts {
            if lo >= end {
                break;
            }
            if lo - at > 2. {
                spans.push((at, lo));
            }
            at = at.max(hi);
        }
        if end - at > 2. {
            spans.push((at, end));
        }
        spans
    }

    fn paint(&self, p: &Painter, s: &Spec, from: f32, to: f32) {
        let core = s.material().rgb();
        let insulation = if s.wood {
            Col::from_rgb(220, 193, 145)
        } else {
            Col::from_rgb(233, 219, 169)
        };
        let bands = [
            (s.outside, Col::from_rgb(208, 222, 230)),
            (s.insulation, insulation),
            (s.core, core),
            (s.inside, Col::from_rgb(240, 244, 246)),
        ];
        let mut depth = 0.;
        let px = 2. * self.half / s.total();
        for (i, (mm, color)) in bands.into_iter().enumerate() {
            let next = depth + mm * px;
            let start = if i == 0 {
                0.8_f32.min(0.45 * mm * px)
            } else {
                depth
            };
            let end = if i == 3 {
                next - 0.8_f32.min(0.45 * mm * px)
            } else {
                next
            };
            let a = self.point(from, start);
            let b = self.point(to, start);
            p.add(Shape::convex_polygon(
                vec![a, b, self.point(to, end), self.point(from, end)],
                color,
                Stroke::NONE,
            ));
            if i > 0 {
                p.line_segment(
                    [a, b],
                    Stroke::new(
                        if i == 2 { 1.15f32 } else { 0.7f32 },
                        Col::from_rgb(69, 83, 96),
                    ),
                );
            }
            depth = next;
        }
    }
}

pub fn layers(p: &Painter, book: &Book, doc: &Doc, o: Pos2, scale: f32) {
    if book.walls.is_empty() || !scale.is_finite() || scale <= 0. {
        return;
    }
    let v = View { o, scale };
    for wall in doc
        .items
        .iter()
        .filter(|i| i.kind == Kind::Wall && i.thick as f32 * scale >= 23.)
    {
        let Some(spec) = book.walls.get(&wall.id) else {
            continue;
        };
        // Ein später geändertes Wandmaß darf keinen veralteten Aufbau vortäuschen.
        if (spec.total() - wall.thick as f32 * 1000.).abs() > 0.05 {
            continue;
        }
        let axis = Axis::new(wall, v);
        if axis.len <= 16.
            || !p
                .clip_rect()
                .expand(axis.half)
                .intersects(Rect::from_two_pos(axis.a, v.at(wall.b)))
        {
            continue;
        }
        for (start, end) in axis.spans(doc, wall.id, v) {
            axis.paint(p, spec, start, end);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stempel_im_beispielhaus_bei_55_pixel_pro_meter() {
        let doc = crate::beispiel::haus();
        let rooms = crate::raeume::erkennen(&doc);
        let v = View {
            o: pos2(60., 60.),
            scale: 55.,
        };
        let mut occupied = reserved(&doc, v);
        assert_eq!(rooms.len(), 5);
        for room in rooms {
            let r = placement(
                &room,
                v,
                Rect::from_min_max(Pos2::ZERO, pos2(800., 560.)),
                vec2(68., 35.),
                &occupied,
            )
            .expect("Der Raumstempel muss neben den Symbolen Platz finden.");
            assert!(!occupied.iter().any(|b| r.intersects(*b)));
            occupied.push(r);
        }
    }
    #[test]
    fn north_wall_excludes_windows_grips_and_junctions() {
        let doc = crate::beispiel::haus();
        let v = View {
            o: Pos2::ZERO,
            scale: 100.,
        };
        let w = &doc.items[0];
        let ax = Axis::new(w, v);
        assert!(ax.point(100., 0.).y < 0.);
        let ranges = ax.spans(&doc, w.id, v);
        let visible = |s: f32| ranges.iter().any(|&(a, b)| s >= a && s <= b);
        assert!(visible(200.) && !visible(560.) && !visible(4.));
        let west = Axis::new(&doc.items[5], v);
        assert!(west.point(100., 0.).x < 0.);
        let ranges = west.spans(&doc, 6, v);
        assert!(!ranges.iter().any(|&(a, b)| a < 640. && b > 640.));
    }
}
