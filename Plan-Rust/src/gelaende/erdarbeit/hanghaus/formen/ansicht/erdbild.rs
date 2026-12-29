//! LAND-06, LAND-07 · Schnitt zwischen zwei Bohrungen, belastete Flächen,
//! Bauwerke in der Grube und Stützmauern je Bauphase.
use super::*;
use eframe::egui::{pos2, Painter, Rect, Shape};
use netz::meter;

const BELASTET: Color32 = Color32::from_rgb(145, 71, 7);
const WASSER: Color32 = Color32::from_rgb(28, 92, 150);

impl Editor {
    /// Farbe je Schicht. Das Schichtmodell gibt sie vor, weitere Namen folgen.
    fn schichtfarbe(&self, name: &str) -> Color32 {
        let farben = &self.current.soil.colors;
        let [r, g, b] = farben.iter().find(|(s, _)| s == name).map_or_else(
            || {
                let k = self
                    .params
                    .schichtnamen()
                    .iter()
                    .filter(|n| farben.iter().all(|(s, _)| s != *n))
                    .position(|n| n == name)
                    .unwrap_or(0);
                boden::PALETTE[(farben.len() + k) % boden::PALETTE.len()]
            },
            |(_, c)| *c,
        );
        Color32::from_rgb(r, g, b)
    }
    /// Volle Säulen sind gemessen, blasse Flächen abgeleitet. Bleibt der
    /// Baugrund offen, ist die Fläche dazwischen leer.
    pub(super) fn bohrschnitt_malen(&self, ui: &Ui, r: Rect) {
        let pen = ui.painter_at(r);
        let mitte = |text: &str| {
            pen.text(
                r.center(),
                Align2::CENTER_CENTER,
                text,
                FontId::proportional(15.),
                SUB,
            );
        };
        if self.params.bores.len() < 2 {
            return mitte("Zwei Bohrungen erforderlich");
        }
        let q = match self.bohrschnitt() {
            Ok(q) => q,
            Err(e) => return mitte(&e),
        };
        let mut lo = f64::INFINITY;
        let mut hi = f64::NEG_INFINITY;
        let zuege = q.gelaende.zuege.iter().flatten().map(|p| p[1]);
        let unten = q
            .saeulen
            .iter()
            .flat_map(|s| s.schichten.last())
            .map(|t| t.2);
        for z in zuege.chain(unten) {
            lo = lo.min(z);
            hi = hi.max(z);
        }
        let area = Rect::from_min_max(r.min + vec2(64., 52.), r.max - vec2(54., 62.));
        if area.width() < 60. || area.height() < 40. || !(hi - lo).is_finite() {
            return;
        }
        let breite = 26_f32.min(area.width() / 10.);
        let (sx, sz) = (
            area.width() / q.laenge as f32,
            area.height() / (hi - lo).max(0.01) as f32,
        );
        let ort = |s: f64, z: f64| {
            pos2(
                area.left() + s as f32 * sx,
                area.bottom() - (z - lo) as f32 * sz,
            )
        };
        let font = FontId::proportional(12.);
        for band in &q.baender {
            let farbe = self.schichtfarbe(&band.name).gamma_multiply(0.42);
            for w in band.stationen.windows(2) {
                pen.add(Shape::convex_polygon(
                    vec![
                        ort(w[0][0], w[0][1]),
                        ort(w[1][0], w[1][1]),
                        ort(w[1][0], w[1][2]),
                        ort(w[0][0], w[0][2]),
                    ],
                    farbe,
                    Stroke::NONE,
                ));
                pen.extend(Shape::dashed_line(
                    &[ort(w[0][0], w[0][2]), ort(w[1][0], w[1][2])],
                    Stroke::new(1.2_f32, INK.gamma_multiply(0.6)),
                    7.,
                    5.,
                ));
            }
        }
        for zug in &q.gelaende.zuege {
            for w in zug.windows(2) {
                pen.line_segment(
                    [ort(w[0][0], w[0][1]), ort(w[1][0], w[1][1])],
                    Stroke::new(2.2_f32, INK),
                );
            }
        }
        for t in &q.spiegel {
            pen.extend(Shape::dashed_line(
                &[ort(0., t.z[0]), ort(q.laenge, t.z[1])],
                Stroke::new(1.6_f32, WASSER),
                9.,
                5.,
            ));
        }
        for (i, s) in q.saeulen.iter().enumerate() {
            let links = i == 0;
            let x = ort(s.s, 0.).x;
            // Beschriftung zeigt zur Mitte, Höhen stehen außen.
            let (innen, aussen, zur_mitte, nach_aussen) = if links {
                (
                    x + breite / 2. + 6.,
                    x - breite / 2. - 5.,
                    Align2::LEFT_CENTER,
                    Align2::RIGHT_CENTER,
                )
            } else {
                (
                    x - breite / 2. - 6.,
                    x + breite / 2. + 5.,
                    Align2::RIGHT_CENTER,
                    Align2::LEFT_CENTER,
                )
            };
            for (name, oben, tief) in &s.schichten {
                let feld = Rect::from_min_max(
                    pos2(x - breite / 2., ort(0., *oben).y),
                    pos2(x + breite / 2., ort(0., *tief).y),
                );
                pen.rect_filled(feld, 0., self.schichtfarbe(name));
                pen.rect_stroke(
                    feld,
                    0.,
                    Stroke::new(1.2_f32, INK),
                    egui::StrokeKind::Middle,
                );
                pen.text(
                    pos2(innen, feld.center().y),
                    zur_mitte,
                    name,
                    font.clone(),
                    INK,
                );
                pen.text(
                    pos2(aussen, feld.bottom()),
                    nach_aussen,
                    meter(*tief),
                    font.clone(),
                    SUB,
                );
            }
            pen.text(
                pos2(x, ort(0., s.z).y - 8.),
                Align2::CENTER_BOTTOM,
                format!("B{} · {}", s.bohrung + 1, meter(s.z)),
                FontId::proportional(14.),
                INK,
            );
            for (_, z) in &s.wasser {
                let y = ort(0., *z).y;
                pen.line_segment(
                    [pos2(x - breite / 2., y), pos2(x + breite / 2., y)],
                    Stroke::new(3_f32, WASSER),
                );
            }
        }
        if q.grund.is_some() {
            pen.text(
                area.center(),
                Align2::CENTER_CENTER,
                "Baugrund offen",
                FontId::proportional(17.),
                BELASTET,
            );
        }
        pen.text(
            r.center_top() + vec2(0., 8.),
            Align2::CENTER_TOP,
            "Höhen in m   ·   überhöht dargestellt",
            FontId::proportional(13.),
            SUB,
        );
        let fuss = r.center_bottom() - vec2(0., 10.);
        pen.text(
            fuss,
            Align2::CENTER_BOTTOM,
            "Säulen gemessen · blasse Flächen abgeleitet · blau Grundwasser",
            font,
            INK,
        );
    }
    /// Stützmauern, die in der gewählten Phase schon stehen. Ohne Bauphase
    /// bleiben sie aus dem Aushubbild heraus.
    pub(super) fn mauern_im_aushub(&self, data: &Study) -> Vec<Facet> {
        let phase = if self.phase == 0 { 16 } else { self.phase };
        self.params
            .wall
            .iter()
            .filter(|w| w.bauphase.is_some_and(|b| b <= phase))
            .flat_map(|w| w.build(&data.surface, &data.tin).unwrap_or_default())
            .collect()
    }
    pub(super) fn erdbau_malen(&self, pen: &Painter, cam: Camera, data: &Study, aushub: bool) {
        let forms = if self.original_view {
            &self.original
        } else {
            &self.params
        };
        let t = &data.surface;
        let font = FontId::proportional(12.);
        let umriss = |ring: &[Pt], z: &dyn Fn(Pt) -> f64, name: &str, farbe: Color32| {
            let pts = ring
                .iter()
                .map(|&p| cam.project(v(p, z(p))))
                .collect::<Vec<_>>();
            if pts.is_empty() {
                return;
            }
            let mitte = pts.iter().fold(Vec2::ZERO, |m, p| m + p.to_vec2()) / pts.len() as f32;
            pen.add(Shape::closed_line(pts, Stroke::new(2_f32, farbe)));
            pen.text(
                mitte.to_pos2(),
                Align2::CENTER_CENTER,
                name,
                font.clone(),
                farbe,
            );
        };
        if !aushub {
            let hoch = |p: Pt| t.height(&data.tin, p).unwrap_or(cam.origin[2]);
            for l in &forms.lasten {
                umriss(&l.ring, &hoch, &l.name, BELASTET);
            }
        }
        if aushub || self.tool == Tool::Pit {
            for (i, p) in forms.pit.iter().enumerate() {
                let sohle = p.floor(self.base.datum);
                let ab = aushub && self.phase != 0 && p.phase > self.phase;
                let name = p.bau.as_ref().map_or("", |b| b.name.as_str());
                let titel = if name.is_empty() {
                    format!("Bauwerk {}", i + 1)
                } else {
                    name.to_owned()
                };
                if !ab {
                    umriss(p.bauwerk(), &|_| sohle, &titel, INK);
                }
            }
        }
    }
}
