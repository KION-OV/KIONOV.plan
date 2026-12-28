//! LAND-05 · Anschlüsse, Übergänge, gesperrte Punkte und Differenzflächen im
//! Geländebild.
use super::*;
use crate::app::WARNUNG;
use eframe::egui::{Painter, Rect, Shape};

const HOEHER: Color32 = Color32::from_rgb(201, 112, 28);
const TIEFER: Color32 = Color32::from_rgb(42, 104, 178);

impl Editor {
    pub(super) fn hang_malen(&self, pen: &Painter, cam: Camera, data: &Study) {
        if self.tool != Tool::Hang && !self.review {
            return;
        }
        let Some(h) = data.hang() else {
            return;
        };
        let t = &data.surface;
        let ort = |k: usize| cam.project(v(t.points[k].p, t.points[k].z));
        let vergleich = self
            .hang
            .vergleich
            .as_ref()
            .filter(|_| self.tool == Tool::Hang && !self.original_view);
        if let Some(q) = vergleich {
            for (ring, hoch) in &q.teile {
                let farbe = if *hoch > 0. { HOEHER } else { TIEFER };
                pen.add(Shape::convex_polygon(
                    ring.iter().map(|&p| cam.project(p)).collect(),
                    farbe.gamma_multiply(0.45),
                    Stroke::NONE,
                ));
            }
        }
        for u in &h.uebergaenge {
            let q = h.korridor(t, u);
            let ecken = [q.von[0], q.von[1], q.nach[1], q.nach[0], q.von[0]].map(ort);
            pen.extend(Shape::dashed_line(
                &ecken,
                Stroke::new(1.6_f32, TEAL),
                6.,
                4.,
            ));
            let mitte = |[a, b]: [usize; 2]| {
                let (a, b) = (&t.points[a], &t.points[b]);
                ((a.p + b.p) * 0.5, (a.z + b.z) / 2.)
            };
            // Der Pfeil zeigt bergab.
            let (mut a, mut b) = (mitte(q.von), mitte(q.nach));
            if a.1 < b.1 {
                std::mem::swap(&mut a, &mut b);
            }
            let laenge = a.0.dist(b.0);
            if laenge < 0.01 {
                continue;
            }
            let prozent = 100. * (a.1 - b.1) / laenge;
            let (p, r) = (cam.project(v(a.0, a.1)), cam.project(v(b.0, b.1)));
            pen.arrow(p + (r - p) * 0.2, (r - p) * 0.6, Stroke::new(2_f32, TEAL));
            schild(
                pen,
                p + (r - p) * 0.5,
                format!("{} %", netz::meter(prozent)),
                TEAL,
            );
        }
        let gewaehlt = self.hang.gewaehlt.as_ref();
        let mut belegt: Vec<Rect> = vec![];
        // Der gewählte Anschluss bekommt zuerst Platz für seine Beschriftung.
        let mut liste = h.anschluesse.iter().collect::<Vec<_>>();
        liste.sort_by_key(|a| Some(&a.name) != gewaehlt);
        for a in liste {
            let ist = Some(&a.name) == gewaehlt;
            let pts = a.punkte.iter().map(|&k| ort(k)).collect::<Vec<_>>();
            let mitte =
                (pts.iter().fold(Vec2::ZERO, |m, p| m + p.to_vec2()) / pts.len() as f32).to_pos2();
            let strich = Stroke::new(if ist { 4_f32 } else { 2.6 }, if ist { TEAL } else { INK });
            match pts.as_slice() {
                [p] => {
                    pen.circle_stroke(*p, 7., strich);
                }
                [p, q] => {
                    pen.line_segment([*p, *q], strich);
                }
                _ => {
                    // Die Kante am Haus ist kräftiger als der übrige Rand.
                    pen.line_segment([pts[0], pts[1]], strich);
                    let rand = Stroke::new(strich.width * 0.55, strich.color);
                    pen.add(Shape::closed_line(pts.clone(), rand));
                }
            }
            let [p, q] = a.kante().map(|k| t.points[k].z);
            let text = format!("{}\n{} m", a.name, netz::meter((p + q) / 2.));
            let g = pen.layout_no_wrap(text, FontId::proportional(12.), strich.color);
            let r = Rect::from_center_size(mitte - vec2(0., 20.), g.size()).expand(3.);
            if ist || !belegt.iter().any(|b| b.intersects(r)) {
                pen.rect_filled(r, 3., Color32::from_white_alpha(225));
                pen.galley(r.min + vec2(3., 3.), g, strich.color);
                belegt.push(r);
            }
        }
        for &k in h.gesperrt.keys().filter(|&&k| k < t.points.len()) {
            let r = Rect::from_center_size(ort(k), vec2(11., 11.));
            pen.rect_filled(r, 2., WARNUNG);
            pen.text(
                r.right_center() + vec2(4., 0.),
                Align2::LEFT_CENTER,
                "fest",
                FontId::proportional(11.),
                WARNUNG,
            );
        }
        if let Some(q) = vergleich {
            let mut at = pen.clip_rect().left_top() + vec2(10., 10.);
            let [a, b] = &q.staende;
            for (farbe, was) in [(HOEHER, "höher"), (TIEFER, "tiefer")] {
                if !q.teile.iter().any(|(_, d)| (*d > 0.) == (farbe == HOEHER)) {
                    continue;
                }
                let text = format!("„{}“ {was} als „{}“", b.name, a.name);
                let g = pen.layout_no_wrap(text, FontId::proportional(12.), INK);
                let r = Rect::from_min_size(at, g.size() + vec2(24., 6.));
                pen.rect_filled(r, 3., Color32::from_white_alpha(230));
                pen.rect_filled(
                    Rect::from_min_size(at + vec2(5., 5.), vec2(11., 11.)),
                    2.,
                    farbe,
                );
                pen.galley(at + vec2(21., 3.), g, INK);
                at.y += r.height() + 4.;
            }
        }
    }
}
fn schild(pen: &Painter, at: Pos2, text: String, farbe: Color32) {
    let g = pen.layout_no_wrap(text, FontId::proportional(12.), farbe);
    let r = Rect::from_center_size(at, g.size()).expand(3.);
    pen.rect_filled(r, 3., Color32::from_white_alpha(225));
    pen.galley(r.min + vec2(3., 3.), g, farbe);
}
