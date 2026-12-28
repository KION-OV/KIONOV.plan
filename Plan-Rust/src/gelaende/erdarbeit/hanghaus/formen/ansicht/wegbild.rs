//! LAND-08 · Strecken, Flächen, Schleppkurve und Längsprofil im Bild.
use super::*;
use crate::app::WARNUNG;
use eframe::egui::{pos2, Painter, Rect, Shape};
use verkehr::{
    pruefung::{Befund, Urteil},
    Nutzung,
};

const FAHRT: Color32 = Color32::from_rgb(70, 84, 104);
const FEHLER: Color32 = Color32::from_rgb(180, 35, 24);

impl Editor {
    fn wegbefund(&self) -> Option<(usize, &Befund)> {
        let name = self.wege.gewaehlt.as_ref()?;
        let mut v = self.wege.befunde.iter().enumerate();
        v.find(|(_, b)| b.name == *name)
    }
    pub(super) fn wegprofil_da(&self) -> bool {
        self.tool == Tool::Wege && !self.review && self.wegbefund().is_some()
    }
    pub(super) fn wege_malen(&self, pen: &Painter, cam: Camera, data: &Study) {
        if self.tool != Tool::Wege && !self.review {
            return;
        }
        let gewaehlt = self.wege.gewaehlt.as_ref().filter(|_| !self.review);
        let ring = |v: Vec<Pos2>, breite: f32, farbe: Color32| {
            pen.add(Shape::closed_line(v, Stroke::new(breite, farbe)));
        };
        let hoch = |p: Pt| {
            let z = data.surface.height(&data.tin, p);
            cam.project(v(p, z.unwrap_or(cam.origin[2])))
        };
        let mut belegt: Vec<Rect> = vec![];
        let mut schild = |at: Pos2, text: String, farbe: Color32| {
            let g = pen.layout_no_wrap(text, FontId::proportional(12.), farbe);
            let r = Rect::from_center_size(at, g.size()).expand(3.);
            if !belegt.iter().any(|b| b.intersects(r)) {
                pen.rect_filled(r, 3., Color32::from_white_alpha(225));
                pen.galley(r.min + vec2(3., 3.), g, farbe);
                belegt.push(r);
            }
        };
        let strecken = data.verkehr().map_or(&[][..], |v| v.strecken.as_slice());
        for (s, a) in strecken.iter().zip(&data.verkehr.achsen) {
            let ist = Some(&s.name) == gewaehlt;
            let farbe = match (ist, s.nutzung) {
                (true, _) => TEAL,
                (_, Nutzung::Fahrt) => FAHRT,
                (_, Nutzung::Gang) => INK,
            };
            let links = a.stationen.iter().map(|q| cam.project(q.links));
            let rechts = a.stationen.iter().map(|q| cam.project(q.rechts));
            // Je Feld ein Viereck, Kurven sind als Ganzes nicht konvex.
            // Den Belag zeigt sonst schon das Gelände.
            let betont = ist || !s.gelaende;
            for w in a.stationen.windows(2).filter(|_| betont) {
                let [p, q] = [w[0], w[1]];
                let feld = [p.links, q.links, q.rechts, p.rechts].map(|q| cam.project(q));
                pen.add(Shape::convex_polygon(
                    feld.to_vec(),
                    farbe.gamma_multiply(0.16),
                    Stroke::NONE,
                ));
            }
            ring(
                links.chain(rechts.rev()).collect(),
                if ist { 2.6 } else { 1.6 },
                farbe,
            );
            let mitte = a.stationen.iter().map(|q| cam.project(v(q.p, q.z)));
            let mitte = mitte.collect::<Vec<_>>();
            pen.extend(Shape::dashed_line(
                &mitte,
                Stroke::new(1.2_f32, farbe),
                8.,
                5.,
            ));
            let m = a.bei(a.laenge / 2.);
            schild(cam.project(v(m.p, m.z)), s.name.clone(), farbe);
        }
        for (i, e) in data.verkehr.stellplaetze.iter().enumerate() {
            let name = data.verkehr().map(|v| &v.stellplaetze[i].name);
            let farbe = if name == gewaehlt { TEAL } else { FAHRT };
            let pts = e.map(|q| cam.project(q));
            ring(pts.to_vec(), 2., farbe);
            let m = pts.iter().fold(Vec2::ZERO, |m, p| m + p.to_vec2()) / 4.;
            schild(m.to_pos2(), name.cloned().unwrap_or_default(), farbe);
        }
        if self.original_view {
            return;
        }
        let bewegung = data.verkehr().map_or(&[][..], |v| v.flaechen.as_slice());
        for f in &self.wege.flaechen {
            let Some(q) = bewegung.iter().find(|q| q.name == f.name) else {
                continue;
            };
            let schlecht = f.punkte.iter().any(|p| p.urteil == Urteil::Abweichung);
            let farbe = if schlecht { FEHLER } else { TEAL };
            let mut pts = f.kontur.iter().map(|&p| hoch(p)).collect::<Vec<_>>();
            pts.push(pts[0]);
            pen.extend(Shape::dashed_line(&pts, Stroke::new(2_f32, farbe), 5., 3.));
            schild(hoch(q.mitte), f.name.clone(), farbe);
        }
        if let Some((i, b)) = self.wegbefund().filter(|_| !self.review) {
            let Some(a) = data.verkehr.achsen.get(i) else {
                return;
            };
            for lage in b.schlepp.iter().flat_map(|s| &s.lagen) {
                let pts = lage.map(&hoch).to_vec();
                ring(pts, 0.9, WARNUNG.gamma_multiply(0.8));
            }
            for p in b.punkte.iter().filter(|p| p.urteil == Urteil::Abweichung) {
                let Some(s) = p.s else { continue };
                let q = a.bei(s.clamp(0., a.laenge));
                let at = cam.project(v(q.p, q.z));
                pen.circle_filled(at, 6., FEHLER);
                pen.circle_stroke(at, 6., Stroke::new(1.5_f32, WHITE));
            }
        }
        if let Some((_, pts)) = &self.wege.neu {
            let pts = pts.iter().map(|&p| hoch(p)).collect::<Vec<_>>();
            for w in pts.windows(2) {
                pen.line_segment([w[0], w[1]], Stroke::new(2.6_f32, TEAL));
            }
            for (i, &p) in pts.iter().enumerate() {
                pen.circle_filled(p, 9., TEAL);
                pen.text(
                    p,
                    Align2::CENTER_CENTER,
                    (i + 1).to_string(),
                    FontId::proportional(12.),
                    WHITE,
                );
            }
        }
    }
    /// Längsprofil der gewählten Strecke mit Stufen, Schwelle und Bestand.
    pub(super) fn wegprofil(&self, pen: &Painter, r: Rect) {
        let Some((i, b)) = self.wegbefund() else {
            return;
        };
        let font = FontId::proportional(12.);
        let bestand = self.wege.bestand.get(i).map_or(&[][..], |v| v.as_slice());
        let hoehen = b.profil.iter().chain(bestand.iter().flatten());
        let (lo, hi) = hoehen.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), q| {
            (lo.min(q[1]), hi.max(q[1]))
        });
        let feld = Rect::from_min_max(r.min + vec2(58., 30.), r.max - vec2(24., 24.));
        if !lo.is_finite() || feld.width() < 40. || feld.height() < 20. {
            return;
        }
        let kx = feld.width() / b.laenge.max(0.01) as f32;
        let kz = feld.height() / (hi - lo).max(0.2) as f32;
        let at = |[s, z]: [f64; 2]| {
            pos2(
                feld.left() + s as f32 * kx,
                feld.bottom() - (z - lo) as f32 * kz,
            )
        };
        let duenn = Stroke::new(1_f32, Color32::from_black_alpha(26));
        let marken = if hi - lo < 1e-6 {
            vec![lo]
        } else {
            vec![lo, (lo + hi) / 2., hi]
        };
        for z in marken {
            let y = at([0., z]).y;
            pen.hline(feld.x_range(), y, duenn);
            pen.text(
                pos2(feld.left() - 6., y),
                Align2::RIGHT_CENTER,
                netz::meter(z),
                font.clone(),
                SUB,
            );
        }
        for (s, ecke) in [
            (0., Align2::LEFT_TOP),
            (b.laenge / 2., Align2::CENTER_TOP),
            (b.laenge, Align2::RIGHT_TOP),
        ] {
            let x = at([s, lo]).x;
            pen.vline(x, feld.y_range(), duenn);
            let text = format!("{} m", netz::meter(s));
            pen.text(pos2(x, feld.bottom() + 5.), ecke, text, font.clone(), SUB);
        }
        for z in bestand {
            let pts = z.iter().map(|&p| at(p)).collect::<Vec<_>>();
            pen.extend(Shape::dashed_line(&pts, Stroke::new(1.6_f32, SUB), 6., 4.));
        }
        let pts = b.profil.iter().map(|&p| at(p)).collect();
        pen.add(Shape::line(pts, Stroke::new(2.6_f32, TEAL)));
        if let Some(z) = b.schwelle {
            let p = at([b.laenge, z]);
            pen.line_segment([p - vec2(14., 0.), p + vec2(14., 0.)], Stroke::new(3_f32, INK));
        }
        if let Some(a) = self.current.verkehr.achsen.get(i) {
            for p in b.punkte.iter().filter(|p| p.urteil == Urteil::Abweichung) {
                if let Some(s) = p.s {
                    pen.circle_filled(at([s, a.hoehe(s)]), 5., FEHLER);
                }
            }
        }
        let absatz = b.absatz().map_or(String::new(), |d| {
            format!(" · Schwelle {} m über dem Ende", netz::meter(d))
        });
        pen.text(
            r.min + vec2(12., 7.),
            Align2::LEFT_TOP,
            format!(
                "{} · längs bis {} %{absatz} · Bestand gestrichelt · Höhenmaßstab {}-fach",
                b.name,
                netz::meter(b.laengs[0]),
                format!("{:.1}", kz / kx).replace('.', ",")
            ),
            font,
            INK,
        );
    }
}
