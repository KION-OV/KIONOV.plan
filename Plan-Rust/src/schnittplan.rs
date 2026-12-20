//! Schnittführung im Grundriss. Der Ausschnitt bleibt während eines Zugs fest.
use crate::{
    app::{EDGE, PAPER, RED, WHITE},
    kern::{Doc, Kind, Pt},
    planbild,
};
use eframe::egui::*;

#[derive(Clone, Copy, PartialEq)]
enum Grip {
    A,
    B,
    Line,
}

#[derive(Clone, Copy)]
struct Map {
    center: Pt,
    scale: f32,
}

impl Map {
    fn fit(doc: &Doc, a: Pt, b: Pt, size: Vec2) -> Self {
        let mut lo = Pt::new(f64::INFINITY, f64::INFINITY);
        let mut hi = Pt::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
        let mut include = |q: Pt, radius: f64| {
            lo.x = lo.x.min(q.x - radius);
            lo.y = lo.y.min(q.y - radius);
            hi.x = hi.x.max(q.x + radius);
            hi.y = hi.y.max(q.y + radius);
        };
        for i in &doc.items {
            match i.kind {
                Kind::Circle => include(i.a, i.a.dist(i.b)),
                Kind::Light | Kind::Air => include(i.a, 0.15),
                _ => {
                    let r = if i.kind == Kind::Wall {
                        i.thick * 0.5
                    } else {
                        0.
                    };
                    include(i.a, r);
                    include(i.b, r);
                }
            }
        }
        if doc.items.is_empty() {
            include(Pt::new(0., 0.), 0.);
            include(Pt::new(12., 8.), 0.);
        }
        let pad = Pt::new(1.05, 0.5);
        lo = lo - pad;
        hi = hi + pad;
        lo.x = lo.x.min(a.x).min(b.x);
        lo.y = lo.y.min(a.y).min(b.y);
        hi.x = hi.x.max(a.x).max(b.x);
        hi.y = hi.y.max(a.y).max(b.y);
        let gap = if size.x > 500. { 58. } else { 30. };
        Self {
            center: (lo + hi) * 0.5,
            scale: ((size.x - gap).max(1.) / (hi.x - lo.x) as f32)
                .min((size.y - gap).max(1.) / (hi.y - lo.y) as f32),
        }
    }

    fn at(self, rect: Rect, p: Pt) -> Pos2 {
        rect.center()
            + vec2((p.x - self.center.x) as f32, (p.y - self.center.y) as f32) * self.scale
    }

    fn delta(self, d: Vec2) -> Pt {
        Pt::new((d.x / self.scale) as f64, (d.y / self.scale) as f64)
    }
}

#[derive(Clone, Copy)]
struct Hold {
    map: Map,
    grip: Grip,
    mouse: Pos2,
    a: Pt,
    b: Pt,
}

fn snap(p: Pt) -> Pt {
    Pt::new((p.x * 20.).round() / 20., (p.y * 20.).round() / 20.)
}

fn aim(start: Pt, p: Pt, ortho: bool) -> Pt {
    let mut q = snap(p);
    if ortho {
        if (p.x - start.x).abs() >= (p.y - start.y).abs() {
            q.y = start.y;
        } else {
            q.x = start.x;
        }
    }
    q
}

fn hit(a: Pos2, b: Pos2, p: Pos2, r: f32) -> Option<Grip> {
    let (da, db) = (a.distance(p), b.distance(p));
    if da.min(db) <= r {
        return Some(if da < db { Grip::A } else { Grip::B });
    }
    let v = b - a;
    let t = ((p - a).dot(v) / v.length_sq().max(0.001)).clamp(0., 1.);
    ((a + v * t).distance(p) < 8.).then_some(Grip::Line)
}

impl Hold {
    fn moved(self, mouse: Pos2, ortho: bool) -> (Pt, Pt) {
        let delta = self.map.delta(mouse - self.mouse);
        match self.grip {
            Grip::A => (aim(self.b, self.a + delta, ortho), self.b),
            Grip::B => (self.a, aim(self.a, self.b + delta, ortho)),
            Grip::Line => {
                // Den Verschiebungsvektor runden. Die Strecke bleibt unverändert.
                let offset = aim(Pt::default(), delta, ortho);
                (self.a + offset, self.b + offset)
            }
        }
    }
}

fn marker(p: &Painter, q: Pos2, large: bool, hot: bool, letter: &str) {
    let r = if large { 10.5 } else { 8.0 };
    if hot {
        p.circle_filled(q, r + 5., RED.gamma_multiply(0.2));
    }
    p.circle(q, r, RED, Stroke::new(1.6f32, WHITE));
    p.text(
        q,
        Align2::CENTER_CENTER,
        letter,
        FontId::proportional(if large { 13. } else { 10.5 }),
        WHITE,
    );
}

pub fn overlay(p: &Painter, r: Rect, a: Pos2, b: Pos2) {
    visible_trace(p,r,a,b,"A")
}
pub(crate) fn comparison(p: &Painter, r: Rect, a: Pos2, b: Pos2) {
    visible_trace(p,r,a,b,"B")
}
// Nur die grafische Darstellung kürzen. Profil, Richtung und Griffe im
// Schnitteditor behalten die ursprünglichen Modellkoordinaten.
fn clipped(r:Rect,a:Pos2,b:Pos2)->Option<[Pos2;2]>{
    if !r.is_positive() || !a.is_finite() || !b.is_finite(){return None;}
    let (mut lo,mut hi)=(0_f64,1_f64);
    for (x,y,min,max) in [(a.x,b.x,r.min.x,r.max.x),(a.y,b.y,r.min.y,r.max.y)]{
        let d=f64::from(y)-f64::from(x);
        if d==0.{
            if x<min || x>max{return None;}
            continue;
        }
        let s=(f64::from(min)-f64::from(x))/d;
        let t=(f64::from(max)-f64::from(x))/d;
        lo=lo.max(s.min(t));
        hi=hi.min(s.max(t));
        if hi<=lo{return None;}
    }
    Some([lo,hi].map(|t|{
        let lerp=|x:f32,y:f32| ((1.-t)*f64::from(x)+t*f64::from(y)) as f32;
        pos2(lerp(a.x,b.x),lerp(a.y,b.y))
    }))
}
fn visible_trace(p:&Painter,r:Rect,a:Pos2,b:Pos2,letter:&str){
    let r=r.intersect(p.clip_rect());
    if let Some([start,end])=clipped(r.shrink(15.),a,b).filter(|[s,t]|s.distance(*t)>=55.){
        trace(p,r,start,end,true,None,letter);
    }else if let Some(pair)=clipped(r,a,b){
        p.line_segment(pair,Stroke::new(2_f32,RED));
    }
}
fn trace(p: &Painter, r: Rect, a: Pos2, b: Pos2, large: bool, hot: Option<Grip>, letter: &str) {
    let len = a.distance(b);
    if len < 1. {
        marker(p, a, large, true, letter);
        return;
    }
    let along = (b - a) / len;
    let normal = vec2(along.y, -along.x);
    let w: f32 = if large { 2.1 } else { 1.8 };
    let bold = hot == Some(Grip::Line);
    p.line_segment([a, b], Stroke::new(w + 2., WHITE.gamma_multiply(0.85)));
    p.extend(Shape::dashed_line(
        &[a, b],
        Stroke::new(if bold { w + 1. } else { w }, RED),
        if large { 19. } else { 10. },
        4.,
    ));
    let d = if large { 22. } else { 15. };
    if len > 2. * d + 9. {
        for (pt, v) in [(a, along), (b, -along)] {
            let foot = pt + v * d;
            p.line_segment([pt, foot + v * 4.], Stroke::new(w + 0.9, RED));
            let tip = if r.shrink(3.).contains(foot + normal * d) {
                foot + normal * d
            } else {
                foot
            };
            let rear = tip - normal * d;
            let head = tip - normal * (d * 0.51);
            p.line_segment([rear, tip], Stroke::new(w + 2., WHITE));
            p.line_segment([rear, tip], Stroke::new(w, RED));
            p.add(Shape::convex_polygon(
                vec![tip, head + along * 4., head - along * 4.],
                RED,
                Stroke::NONE,
            ));
        }
    }
    marker(p, a, large, hot == Some(Grip::A), letter);
    marker(p, b, large, hot == Some(Grip::B), letter);
}

/// Nur eine Änderung der Schnittgeometrie liefert true. Der erste Zeichenklick
/// verändert ausschließlich den temporären Punkt für die Vorschau.
pub fn karte(
    ui: &mut Ui,
    doc: &Doc,
    book: &crate::detail::Book,
    a: &mut Pt,
    b: &mut Pt,
    selected: Option<u32>,
    height: f32,
    first: &mut Option<Pt>,
    draw: &mut bool,
) -> bool {
    let size = vec2(ui.available_width().max(1.), height.max(1.));
    let large = size.x > 500.;
    let (r, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let id = response.id.with("schnittgriff");
    let mut hold = ui.data_mut(|m| m.get_temp::<Hold>(id));
    let primary = PointerButton::Primary;
    if *draw || (!response.dragged_by(primary) && !response.drag_stopped_by(primary)) {
        hold = None;
    }

    // Identische Türschläge und Wandanschlüsse wie in der Hauptzeichnung.
    // Maßketten und kleine Gerätesymbole verdecken im kleinen Ausschnitt die Linie.
    let view = Doc {
        items: doc
            .items
            .iter()
            .filter(|i| {
                Some(i.id) == selected
                    || match i.kind {
                        Kind::Dim => false,
                        Kind::Light | Kind::Air => large,
                        _ => true,
                    }
            })
            .cloned()
            .collect(),
    };
    let map = hold
        .map(|h| h.map)
        .unwrap_or_else(|| Map::fit(&view, *a, *b, size));
    let (pa, pb) = (map.at(r, *a), map.at(r, *b));
    let hit_radius = if large { 15. } else { 12. };
    let ortho = ui.input(|i| i.modifiers.shift);
    let hover = response.hover_pos();
    let pointer = response
        .interact_pointer_pos()
        .or_else(|| ui.input(|i| i.pointer.latest_pos()));
    let mut preview = None;
    let before = (*a, *b);
    if *draw {
        if response.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
        }
        if let Some(mouse) =
            hover.or_else(|| pointer.filter(|q| response.clicked() && r.contains(*q)))
        {
            let raw = map.center + map.delta(mouse - r.center());
            let q = if let Some(start) = *first {
                aim(start, raw, ortho)
            } else {
                snap(raw)
            };
            preview = Some(q);
            if response.clicked_by(primary) {
                if let Some(start) = *first {
                    if start.dist(q) >= 0.049999 {
                        *a = start;
                        *b = q;
                        *first = None;
                        *draw = false;
                    }
                } else {
                    *first = Some(q);
                }
            }
        }
    } else {
        if response.drag_started_by(primary) {
            let origin = ui.input(|i| i.pointer.press_origin()).or(pointer);
            if let Some(mouse) = origin {
                if let Some(grip) = hit(pa, pb, mouse, hit_radius) {
                    hold = Some(Hold {
                        map,
                        grip,
                        mouse,
                        a: *a,
                        b: *b,
                    });
                }
            }
        }
        if let (Some(h), Some(mouse)) = (hold, pointer) {
            let (start, end) = h.moved(mouse, ortho);
            if start.dist(end) >= 0.049999 {
                *a = start;
                *b = end;
            }
        }
    }
    ui.data_mut(|m| {
        if let Some(h) = hold.filter(|_| response.dragged_by(primary)) {
            m.insert_temp(id, h);
        } else {
            m.remove::<Hold>(id);
        }
    });
    let hot = hold
        .map(|h| h.grip)
        .or_else(|| hover.and_then(|mouse| hit(pa, pb, mouse, hit_radius)));
    if !*draw && hot.is_some() {
        ui.ctx().set_cursor_icon(if hold.is_some() {
            CursorIcon::Grabbing
        } else {
            CursorIcon::Grab
        });
    }
    let p = ui.painter_at(r);
    p.rect_filled(r, 5, PAPER);
    let highlight = selected.as_slice();
    planbild::draw(
        &p,
        &view,
        map.at(r, Pt::default()),
        map.scale,
        None,
        highlight,
        None,
    );
    if let Some(h) = &book.house {
        for s in &h.stairs {
            if h.active == s.lower || h.active == s.lower + 1 {
                crate::treppen_ui::draw_stair(
                    &p,
                    map.at(r, Pt::default()),
                    map.scale,
                    s,
                    h.active != s.lower,
                    false,
                );
            }
        }
    }
    if *draw {
        if let Some(start) = *first {
            let start = map.at(r, start);
            if let Some(end) = preview {
                trace(&p, r, start, map.at(r, end), large, Some(Grip::B), "A");
            } else {
                marker(&p, start, large, true, "A");
            }
        } else if let Some(q) = preview {
            p.circle(map.at(r, q), 4., WHITE, Stroke::new(1.8f32, RED));
        }
    } else {
        trace(&p, r, map.at(r, *a), map.at(r, *b), large, hot, "A");
    }
    p.rect_stroke(r, 5, Stroke::new(1f32, EDGE), StrokeKind::Inside);
    before != (*a, *b)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hanghaus_marken_beide_richtungen_und_zoom(){
        let r=Rect::from_min_max(pos2(72.,188.),pos2(672.,554.)).shrink(15.);
        let a=pos2(-50000.,460.);
        let b=pos2(80000.,460.);
        assert_eq!(clipped(r,a,b),Some([pos2(87.,460.),pos2(657.,460.)]));
        assert_eq!(clipped(r,b,a),Some([pos2(657.,460.),pos2(87.,460.)]));
        assert_eq!(clipped(r,pos2(90.,220.),pos2(420.,230.)),Some([pos2(90.,220.),pos2(420.,230.)]));
        assert!(clipped(r,pos2(60.,0.),pos2(60.,900.)).is_none());
        let diagonal=clipped(r,pos2(150.,-80.),pos2(470.,800.)).unwrap();
        assert!(diagonal.iter().all(|p|r.contains(*p)));
        assert!(diagonal[0].y<diagonal[1].y);
    }

    #[test]
    fn endpoint_or_whole_section() {
        let a = pos2(20., 40.);
        let b = pos2(200., 120.);
        assert!(hit(a, b, a, 12.) == Some(Grip::A));
        assert!(hit(a, b, b, 12.) == Some(Grip::B));
        assert!(hit(a, b, pos2(110., 82.), 12.) == Some(Grip::Line));
        assert!(hit(a, b, pos2(110., 120.), 12.).is_none());
    }

    #[test]
    fn snap_orthogonal_and_parallel_shift() {
        assert_eq!(
            aim(Pt::new(1., 2.), Pt::new(1.3, 4.087), true),
            Pt::new(1., 4.1)
        );
        assert_eq!(snap(Pt::new(1.27, -0.83)), Pt::new(1.25, -0.85));
        let h = Hold {
            map: Map {
                center: Pt::default(),
                scale: 20.,
            },
            grip: Grip::Line,
            mouse: pos2(0., 0.),
            a: Pt::new(-1., 4.),
            b: Pt::new(13., 4.),
        };
        let (a, b) = h.moved(pos2(4., 15.), true);
        assert_eq!(a, Pt::new(-1., 4.75));
        assert_eq!(b, Pt::new(13., 4.75));
    }
}
