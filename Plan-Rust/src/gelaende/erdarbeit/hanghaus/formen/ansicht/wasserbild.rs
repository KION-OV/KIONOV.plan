//! LAND-11 · Einzugsgebiete, Senken, Fließwege und Anlagen im Bild.
use super::*;
use dialog::wasser::Bild;
use eframe::egui::{Painter, Rect, Shape};
use wasser::{fluss::Ziel, Anlage, KLEIN};

const WASSER: Color32 = Color32::from_rgb(36, 104, 178);
const GEFAHR: Color32 = Color32::from_rgb(180, 35, 24);

fn farbe(z: Ziel) -> Color32 {
    match z {
        Ziel::Oeffnung(_) => GEFAHR,
        Ziel::Anlage(_) => TEAL,
        Ziel::Senke(_) => WASSER,
        Ziel::Grenze(_) | Ziel::Loch => SUB,
    }
}

impl Editor {
    pub(super) fn wasser_malen(&self, pen: &Painter, cam: Camera, data: &Study) {
        if self.tool != Tool::Wasser {
            return;
        }
        let bild = if self.original_view {
            &self.wasser.vorher
        } else {
            &self.wasser.nachher
        };
        let hoch = |p: Pt| {
            let z = data.surface.height(&data.tin, p);
            cam.project(v(p, z.unwrap_or(cam.origin[2])))
        };
        if let Some(b) = bild {
            gebiete(pen, cam, b);
            for (weg, ziel) in &b.linien {
                pfeil(pen, cam, weg, Stroke::new(1.3_f32, farbe(*ziel)));
            }
            for &p in &self.wasser.tropfen {
                let Some((weg, ziel)) = b.stand.lauf.verlauf(p) else {
                    continue;
                };
                pfeil(pen, cam, &weg, Stroke::new(3.2_f32, farbe(ziel)));
                pen.circle_filled(hoch(p), 5., farbe(ziel));
            }
            let gewaehlt = self.wasser.gewaehlt.as_ref();
            for a in &b.stand.anlagen {
                anlage_malen(pen, &hoch, a, gewaehlt == Some(&a.name));
            }
            self.schilder(pen, cam, b, &hoch);
        }
        if let Some((_, pts)) = self.wasser.neu.as_ref().filter(|_| !self.original_view) {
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
    fn schilder(&self, pen: &Painter, cam: Camera, b: &Bild, hoch: &impl Fn(Pt) -> Pos2) {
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
        for (i, o) in b.stand.oeffnungen.iter().enumerate() {
            let m2 = b.stand.einzug(Ziel::Oeffnung(i)).values().sum::<f64>();
            let nass = m2 >= KLEIN;
            let at = hoch(o.ort);
            pen.circle_filled(at, 5., if nass { GEFAHR } else { INK });
            let text = if nass {
                format!("{} · Zulauf von {} m²", o.name, netz::meter(m2))
            } else {
                format!("{} · kein Zulauf", o.name)
            };
            schild(at - vec2(0., 18.), text, if nass { GEFAHR } else { INK });
        }
        for (k, a) in b.stand.anlagen.iter().enumerate() {
            let m2 = b.stand.einzug(Ziel::Anlage(k)).values().sum::<f64>();
            let text = format!("{} · {} m²", a.name, netz::meter(m2));
            let n = a.punkte.len() as f64;
            let m = a
                .punkte
                .iter()
                .fold(Pt::default(), |m, &p| m + p * (1. / n));
            schild(hoch(m) + vec2(0., 16.), text, TEAL);
        }
        for (i, s) in b.stand.lauf.senken.iter().enumerate() {
            if s.volumen >= 0.01 || s.spiegel.is_none() {
                let at = cam.project(s.ort);
                pen.circle_filled(at, 4., WASSER);
                let text = format!("Senke {} · {} m³", i + 1, netz::meter(s.volumen));
                schild(at + vec2(0., 15.), text, WASSER);
            }
        }
    }
}
fn vieleck(pen: &Painter, cam: Camera, ecken: &[V], farbe: Color32) {
    let pts = ecken.iter().map(|&q| cam.project(q)).collect();
    pen.add(Shape::convex_polygon(pts, farbe, Stroke::NONE));
}
fn gebiete(pen: &Painter, cam: Camera, b: &Bild) {
    for s in b.stand.lauf.stuecke.iter().filter(|s| s.flaeche > 1e-4) {
        let stark = match s.ziel {
            Ziel::Oeffnung(_) => 0.42,
            Ziel::Anlage(_) => 0.3,
            Ziel::Senke(_) => 0.22,
            Ziel::Grenze(_) | Ziel::Loch => 0.08,
        };
        vieleck(pen, cam, &s.ecken, farbe(s.ziel).gamma_multiply(stark));
    }
    for w in b.stand.lauf.senken.iter().flat_map(|s| &s.wasser) {
        vieleck(pen, cam, w, WASSER.gamma_multiply(0.5));
    }
}
/// Fließweg mit Spitze am Ende.
fn pfeil(pen: &Painter, cam: Camera, weg: &[V], strich: Stroke) {
    let pts = weg.iter().map(|&q| cam.project(q)).collect::<Vec<_>>();
    if let Some(&ende) = pts.last() {
        let von = pts.iter().rev().find(|p| p.distance(ende) > 8.);
        if let Some(&von) = von {
            let d = (ende - von).normalized();
            for seite in [d.rot90(), -d.rot90()] {
                pen.line_segment([ende, ende - d * 7. + seite * 3.5], strich);
            }
        }
    }
    pen.add(Shape::line(pts, strich));
}
fn anlage_malen(pen: &Painter, hoch: &impl Fn(Pt) -> Pos2, a: &Anlage, ist: bool) {
    let strich = Stroke::new(if ist { 3.4_f32 } else { 2.2 }, TEAL);
    let pts = a.punkte.iter().map(|&p| hoch(p)).collect::<Vec<_>>();
    match pts[..] {
        [p] => {
            pen.circle_filled(p, if ist { 8. } else { 6. }, WHITE);
            pen.circle_stroke(p, if ist { 8. } else { 6. }, strich);
        }
        [p, q] => {
            pen.line_segment([p, q], strich);
        }
        _ => {
            pen.add(Shape::closed_line(pts.clone(), strich));
        }
    }
}
