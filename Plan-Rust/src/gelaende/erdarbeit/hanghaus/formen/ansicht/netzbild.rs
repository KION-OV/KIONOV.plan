//! LAND-02 · Höhenlinien, Aussparungen, Grenze, Kanten und Profil im Bild.
use super::*;
use crate::app::PAPER;
use dialog::netzwerk::{Art, LISTE};
use eframe::egui::{pos2, Painter, Shape};

const LINIE: Color32 = Color32::from_rgb(122, 92, 58);
const GRENZE: Color32 = Color32::from_rgb(145, 71, 7);
const LOCH: Color32 = Color32::from_rgb(180, 35, 24);

impl Camera {
    /// Verkleinert Punkte und Griffe, die im Bild enger als 12 Punkte liegen.
    /// Sonst verdeckt eine große Aufnahme ihr eigenes Gelände.
    pub(super) fn punktmass(&self, t: &Terrain) -> f32 {
        let ring = t.plot();
        let flaeche = ring
            .iter()
            .zip(ring.iter().cycle().skip(1))
            .map(|(a, b)| a.x * b.y - a.y * b.x)
            .sum::<f64>()
            .abs()
            / 2.;
        let weite = (flaeche / t.points.len().max(1) as f64).sqrt() as f32 * self.k;
        (weite / 12.).clamp(0.3, 1.)
    }
}
impl Editor {
    /// Aktive Kamera. Der Lageplan ist die Ansicht senkrecht von oben.
    pub(super) fn im_lageplan(&self) -> bool {
        self.netz.lageplan && self.tool != Tool::Layers
    }
    pub(super) fn blick(&self) -> Orbit {
        if self.im_lageplan() {
            self.netz.plan
        } else {
            self.camera
        }
    }
    #[cfg(test)]
    pub(in crate::gelaende::erdarbeit::hanghaus::formen) fn ort_im_bild(&self, q: V) -> Pos2 {
        self.blick()
            .camera(self.netz.bild, &self.before.surface)
            .project(q)
    }
    pub(super) fn netz_malen(&self, pen: &Painter, cam: Camera, data: &Study) {
        let t = &data.surface;
        let hoch = |p: Pt| cam.project(v(p, t.height(&data.tin, p).unwrap_or(cam.origin[2])));
        let punkt = |i: usize| cam.project(v(t.points[i].p, t.points[i].z));
        let font = FontId::proportional(12.);
        if !self.original_view {
            for l in &self.netz.isolinien {
                let [a, b] = [l.a, l.b].map(|p| cam.project([p.x, p.y, l.height]));
                pen.line_segment([a, b], Stroke::new(1_f32, LINIE.gamma_multiply(0.75)));
            }
        }
        let werkzeug = matches!(
            self.tool,
            Tool::Edge | Tool::Contour | Tool::Hole | Tool::Zone | Tool::Query
        );
        if self.netz.lageplan || werkzeug {
            for [a, b] in self.formen().bruchkanten(t) {
                pen.line_segment(
                    [punkt(a), punkt(b)],
                    Stroke::new(1.6_f32, INK.gamma_multiply(0.6)),
                );
            }
            pen.add(Shape::closed_line(
                t.limits.iter().map(|&i| punkt(i)).collect(),
                Stroke::new(1.6_f32, SUB),
            ));
        }
        for (k, ring) in t.holes.iter().enumerate() {
            let pts = ring.iter().map(|&i| punkt(i)).collect::<Vec<_>>();
            let mitte = pts.iter().fold(Vec2::ZERO, |m, p| m + p.to_vec2()) / pts.len() as f32;
            let platz = egui::Rect::from_points(&pts).size();
            pen.add(Shape::closed_line(pts, Stroke::new(2_f32, LOCH)));
            // In kleinen Aussparungen bleibt nur die Nummer.
            let n = k + 1;
            let ganz = format!(
                "Aussparung {n}\n{} m²",
                netz::meter(platte::flaeche(&t.hole(k)))
            );
            for text in [ganz, n.to_string()] {
                let g = pen.layout_no_wrap(text, font.clone(), LOCH);
                if g.size().x + 8. < platz.x && g.size().y + 4. < platz.y {
                    pen.galley(mitte.to_pos2() - g.size() * 0.5, g, LOCH);
                    break;
                }
            }
        }
        if let Some(ring) = self.formen().zonenring(t) {
            let mut pts = ring.iter().map(|&p| hoch(p)).collect::<Vec<_>>();
            pts.push(pts[0]);
            pen.extend(Shape::dashed_line(
                &pts,
                Stroke::new(2.2_f32, GRENZE),
                9.,
                5.,
            ));
        }
        if self.tool == Tool::Edge && !self.original_view {
            // Freie Diagonalen, von denen die Menge abhängt.
            for (i, d) in self.netz.diagonalen.iter().enumerate() {
                let code = d.kante.map(|k| &t.points[k].code);
                let ist = self
                    .netz
                    .diagonale
                    .as_ref()
                    .is_some_and(|c| code == [&c[0], &c[1]]);
                if ist || i < LISTE && d.volumen.abs() >= 0.005 {
                    let w = if ist { 3.5_f32 } else { 1.8 };
                    pen.extend(Shape::dashed_line(
                        &d.kante.map(punkt),
                        Stroke::new(w, GRENZE),
                        6.,
                        4.,
                    ));
                }
            }
            if let Some([a, b]) = &self.netz.kante {
                if let (Ok(a), Ok(b)) = (Forms::finde(data, a), Forms::finde(data, b)) {
                    pen.line_segment([punkt(a), punkt(b)], Stroke::new(4_f32, TEAL));
                    let (p, q) = (t.points[a].p, t.points[b].p);
                    let d = q - p;
                    let m = (p + q) * 0.5;
                    let n = Pt::new(-d.y, d.x) * (0.08 + 1. / p.dist(q).max(0.01));
                    let z = (t.points[a].z + t.points[b].z) / 2.;
                    let (von, nach) = (cam.project(v(m, z)), cam.project(v(m + n, z)));
                    let r = (nach - von).normalized() * 26.;
                    pen.arrow(von, r, Stroke::new(2_f32, TEAL));
                    pen.text(
                        von + r * 1.3,
                        Align2::CENTER_CENTER,
                        "+",
                        FontId::proportional(15.),
                        TEAL,
                    );
                }
            }
        }
        if self.netz.art.is_some() || matches!(self.tool, Tool::Hole | Tool::Zone | Tool::Contour) {
            let hilf = self.formen().hilfspunkte();
            let mass = cam.punktmass(t);
            for i in (0..data.ansprechbar).filter(|i| !hilf.contains(i)) {
                pen.circle_filled(punkt(i), 2.6 * mass, INK);
            }
        }
        if self.tool == Tool::Query && !self.original_view {
            // Das Profil folgt der Oberfläche, über einer Aussparung fehlt es.
            for w in self.netz.messung.windows(2) {
                if let Ok(q) = abfrage::profil(t, &data.tin, w) {
                    let at =
                        |[s, z]: [f64; 2]| cam.project(v(w[0] + (w[1] - w[0]) * (s / q.laenge), z));
                    for z in &q.zuege {
                        pen.add(Shape::line(
                            z.iter().map(|&p| at(p)).collect(),
                            Stroke::new(3_f32, TEAL),
                        ));
                    }
                }
            }
            for (i, &p) in self.netz.messung.iter().enumerate() {
                let at = hoch(p);
                pen.circle_filled(at, 9., TEAL);
                pen.text(
                    at,
                    Align2::CENTER_CENTER,
                    (i + 1).to_string(),
                    font.clone(),
                    WHITE,
                );
            }
        }
        self.hoehenzahlen(pen, cam);
    }
    /// Eine Zahl je Höhe am längsten Abschnitt, über allen Kanten. Zahlen, die
    /// eine andere überdecken würden, entfallen.
    fn hoehenzahlen(&self, pen: &Painter, cam: Camera) {
        if self.original_view {
            return;
        }
        let mut lang = std::collections::BTreeMap::<i64, (f32, Pos2)>::new();
        for l in &self.netz.isolinien {
            let [a, b] = [l.a, l.b].map(|p| cam.project([p.x, p.y, l.height]));
            let e = lang
                .entry((l.height * 1000.).round() as i64)
                .or_insert((0., a));
            if a.distance(b) > e.0 {
                *e = (a.distance(b), a + (b - a) * 0.3);
            }
        }
        let mut belegt: Vec<egui::Rect> = vec![];
        for (mm, (len, at)) in lang {
            let text = netz::meter(mm as f64 / 1000.);
            let g = pen.layout_no_wrap(text, FontId::proportional(11.), LINIE);
            let r = egui::Rect::from_center_size(at, g.size()).expand(1.);
            if len > 34. && !belegt.iter().any(|q| q.intersects(r)) {
                pen.rect_filled(r, 2., Color32::from_white_alpha(225));
                pen.galley(r.min + vec2(1., 1.), g, LINIE);
                belegt.push(r);
            }
        }
    }
    fn formen(&self) -> &Forms {
        if self.original_view {
            &self.original
        } else {
            &self.params
        }
    }
    /// Nächste Bruchkante unter dem Zeiger.
    pub(super) fn kante_unter(&self, cam: Camera, at: Pos2) -> Option<[String; 2]> {
        self.naechste(cam, at, self.params.bruchkanten(&self.current.surface))
    }
    pub(super) fn diagonale_unter(&self, cam: Camera, at: Pos2) -> Option<[String; 2]> {
        let v = self.netz.diagonalen.iter().map(|d| d.kante).collect();
        self.naechste(cam, at, v)
    }
    fn naechste(&self, cam: Camera, at: Pos2, kanten: Vec<[usize; 2]>) -> Option<[String; 2]> {
        let t = &self.current.surface;
        let punkt = |i: usize| cam.project(v(t.points[i].p, t.points[i].z));
        kanten
            .into_iter()
            .map(|[a, b]| {
                let (p, q) = (punkt(a), punkt(b));
                let d = q - p;
                let s = ((at - p).dot(d) / d.length_sq().max(1e-6)).clamp(0., 1.);
                ((p + d * s).distance(at), [a, b])
            })
            .filter(|(d, _)| *d < 9.)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, e)| e.map(|i| t.points[i].code.clone()))
    }
    /// Beim Zeichnen rastet der Zeiger auf vorhandenen Punkten ein.
    pub(super) fn raste(&self, cam: Camera, at: Pos2) -> Option<Pt> {
        self.netz.art?;
        let t = &self.current.surface;
        (0..self.current.ansprechbar)
            .map(|i| {
                (
                    cam.project(v(t.points[i].p, t.points[i].z)).distance(at),
                    t.points[i].p,
                )
            })
            .filter(|(d, _)| *d < 10.)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, p)| p)
    }
    pub(in crate::gelaende::erdarbeit::hanghaus::formen) fn zeigt_profil(&self) -> bool {
        self.tool == Tool::Query && self.netz.messung.len() > 1 && !self.review
            || self.wegprofil_da()
    }
    /// Längsprofil unter dem Modell, Bestand und Planung übereinander.
    pub(in crate::gelaende::erdarbeit::hanghaus::formen) fn profilbild(&self, ui: &mut Ui) {
        let (r, _) = ui.allocate_exact_size(ui.available_size(), egui::Sense::hover());
        let pen = ui.painter_at(r);
        pen.rect_filled(r, 6., WHITE);
        let font = FontId::proportional(12.);
        if self.wegprofil_da() {
            self.wegprofil(&pen, r);
            return;
        }
        let linie = &self.netz.messung;
        let neu = abfrage::profil(&self.current.surface, &self.current.tin, linie);
        let stock = self
            .base
            .land
            .as_ref()
            .map(|t| abfrage::profil(t, &self.stock_tin, linie));
        let (Ok(neu), Some(Ok(alt))) = (neu, stock) else {
            pen.text(
                r.center(),
                Align2::CENTER_CENTER,
                "Kein Profil an dieser Stelle",
                font,
                SUB,
            );
            return;
        };
        let g = [neu.grenzen(), alt.grenzen()];
        let Some([lo, hi]) = g
            .into_iter()
            .flatten()
            .reduce(|a, b| [a[0].min(b[0]), a[1].max(b[1])])
        else {
            pen.text(
                r.center(),
                Align2::CENTER_CENTER,
                "Entlang der Linie liegt kein Gelände",
                font,
                SUB,
            );
            return;
        };
        let feld = egui::Rect::from_min_max(r.min + vec2(58., 28.), r.max - vec2(18., 24.));
        if feld.width() < 40. || feld.height() < 20. {
            return;
        }
        let kx = feld.width() / neu.laenge as f32;
        let kz = feld.height() / (hi - lo).max(0.2) as f32;
        let at = |[s, z]: [f64; 2]| {
            pos2(
                feld.left() + s as f32 * kx,
                feld.bottom() - (z - lo) as f32 * kz,
            )
        };
        for [a, b] in neu.luecken() {
            let q = egui::Rect::from_x_y_ranges(at([a, lo]).x..=at([b, lo]).x, feld.y_range());
            pen.rect_filled(q, 0., PAPER);
            if q.width() > 74. {
                pen.text(
                    q.center(),
                    Align2::CENTER_CENTER,
                    "ohne Gelände",
                    font.clone(),
                    LOCH,
                );
            }
        }
        for z in if hi - lo < 1e-6 {
            vec![lo]
        } else {
            vec![lo, (lo + hi) / 2., hi]
        } {
            let y = at([0., z]).y;
            pen.hline(
                feld.x_range(),
                y,
                Stroke::new(1_f32, Color32::from_black_alpha(26)),
            );
            pen.text(
                pos2(feld.left() - 6., y),
                Align2::RIGHT_CENTER,
                netz::meter(z),
                font.clone(),
                SUB,
            );
        }
        let mut s = 0.;
        for (i, p) in linie.iter().enumerate() {
            if i > 0 {
                s += linie[i - 1].dist(*p);
            }
            let x = at([s, lo]).x;
            pen.vline(
                x,
                feld.y_range(),
                Stroke::new(1_f32, Color32::from_black_alpha(40)),
            );
            let (text, seite) = (
                format!("{} · {} m", i + 1, netz::meter(s)),
                i + 1 == linie.len(),
            );
            let ecke = if i == 0 {
                Align2::LEFT_TOP
            } else if seite {
                Align2::RIGHT_TOP
            } else {
                Align2::CENTER_TOP
            };
            pen.text(pos2(x, feld.bottom() + 5.), ecke, text, font.clone(), SUB);
        }
        for z in &alt.zuege {
            let pts = z.iter().map(|&p| at(p)).collect::<Vec<_>>();
            pen.extend(Shape::dashed_line(&pts, Stroke::new(1.6_f32, SUB), 6., 4.));
        }
        for z in &neu.zuege {
            pen.add(Shape::line(
                z.iter().map(|&p| at(p)).collect(),
                Stroke::new(2.6_f32, TEAL),
            ));
        }
        pen.text(
            r.min + vec2(12., 7.),
            Align2::LEFT_TOP,
            format!(
                "Planung durchgezogen, Bestand gestrichelt · Höhenmaßstab {}-fach",
                format!("{:.1}", kz / kx).replace('.', ",")
            ),
            font,
            INK,
        );
    }
    pub(super) fn zeichenfarbe(&self) -> Color32 {
        match self.netz.art {
            Some(Art::Aussparung) => LOCH,
            Some(Art::Grenze) => GRENZE,
            Some(Art::Hoehenlinie) => LINIE,
            None => TEAL,
        }
    }
}
