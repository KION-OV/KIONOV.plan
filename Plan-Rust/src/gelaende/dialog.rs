use super::*;
use crate::{
    app::{bold, sem, txt, INK, NAVY, PAPER, RED, SUB, TEAL, WHITE},
    detail_ui::button,
};
use eframe::egui::*;
use std::io::{Read, Write};
use std::path::Path;

#[derive(Default)]
pub struct Editor {
    pub open: bool,
    base: Option<(Doc, Book)>,
    pub(super) draft: Site,
    pub(super) free: bool,
    pub(super) generate: bool,
    tin: Vec<[usize; 3]>,
    point: usize,
    yaw: f32,
    angle: f32,
    status: String,
    error: String,
    old: Option<Free>,
    /// LAND-02 · Neue Höhen für das vorhandene Grundstück einlesen.
    pub(super) behalten: bool,
    /// ENT-02 · Arbeitsbereich für Kataster und Kontext innerhalb des Standorts.
    kataster: Option<Box<crate::grundstueck::dialog::Ansicht>>,
}
impl Editor {
    pub fn pending(&self) -> bool {
        self.open
            && (self.generate
                || self
                    .base
                    .as_ref()
                    .is_some_and(|(_, b)| b.site != self.draft))
    }
    pub(super) fn start(d: &Doc, b: &Book) -> Self {
        let mut s = Self {
            open: true,
            base: Some((d.clone(), b.clone())),
            draft: b.site.clone(),
            yaw: -0.39,
            angle: 0.66,
            behalten: true,
            ..Self::default()
        };
        s.refresh();
        s
    }
    fn refresh(&mut self) {
        self.tin = self
            .draft
            .land
            .as_ref()
            .and_then(|v| v.triangulate().ok())
            .unwrap_or_default();
        self.point = 0;
        self.status.clear();
        self.error.clear();
    }
    pub(super) fn load(&mut self, path: &Path, update: bool) -> Result<(), String> {
        let ext = path.extension().and_then(|x| x.to_str()).unwrap_or("");
        let file = path
            .file_name()
            .and_then(|x| x.to_str())
            .ok_or("Dateinamen prüfen.")?;
        let mut hinweise = vec![];
        if self.free {
            if !ext.eq_ignore_ascii_case("obj") {
                return Err("Eine OBJ-Datei auswählen.".into());
            }
            let data = read_local(path)?;
            let prior = if update {
                Some(
                    self.draft
                        .free
                        .as_ref()
                        .ok_or("Zuerst eine Referenz auswählen.")?,
                )
            } else {
                None
            };
            let next = Free::parse(&data, file, prior)?;
            self.old = prior.cloned();
            self.draft.free = Some(next);
            self.draft.show_free = true;
        } else {
            let e = einlesen::datei(path, &self.draft.vorgabe(self.behalten))?;
            hinweise = e.meldungen;
            // LAND-01 · Höhenversatz und vertauschte Achsen vor der Übernahme nennen.
            hinweise.extend(self.draft.gelaende_vergleichen(&e.land));
            self.draft.land = Some(e.land);
            self.draft.work = None;
            self.draft.show_land = true;
            self.generate = false;
        }
        self.refresh();
        self.status = format!("{file} eingelesen. Bitte die Vorschau prüfen.");
        for h in hinweise {
            self.status.push('\n');
            self.status.push_str(&h);
        }
        if !self.free
            && self
                .base
                .as_ref()
                .is_some_and(|(_, b)| b.site.work.is_some())
        {
            self.status.push_str("\nNeuer Bestand. Die Übernahme entfernt die bisherige Massenbilanz, Geländeformen und Bohrprofile.");
        }
        Ok(())
    }
    fn pick(&mut self, update: bool) {
        let (name, ext) = if self.free {
            ("OBJ", vec!["obj"])
        } else {
            ("Gelände", [&["csv"], einlesen::ENDUNGEN.as_slice()].concat())
        };
        if let Some(path) = rfd::FileDialog::new().add_filter(name, &ext).pick_file() {
            if let Err(e) = self.load(&path, update) {
                self.error = e;
            }
        }
    }
    fn save(&self) -> Result<String, String> {
        let (ext, text) = if self.free {
            (
                "obj",
                self.draft.free.as_ref().ok_or("Keine Referenz.")?.obj()?,
            )
        } else {
            (
                "csv",
                self.draft.land.as_ref().ok_or("Kein Gelände.")?.csv(),
            )
        };
        let Some(path) = rfd::FileDialog::new()
            .set_file_name(format!(
                "KIONOV-{}.{ext}",
                if self.free { "Freiform" } else { "Gelaende" }
            ))
            .add_filter(ext, &[ext])
            .save_file()
        else {
            return Ok(String::new());
        };
        write_local(&path, &text)?;
        Ok(format!("{} lokal geschrieben.", path.display()))
    }
    pub(super) fn apply(&self, p: &mut Plan) -> Result<(), String> {
        let (doc, prior) = self.base.as_ref().ok_or("Der Ausgangsstand fehlt.")?;
        if !prior.equivalent(doc, &p.book, &p.doc) {
            return Err("Projekt wurde geändert. Die Studie neu öffnen.".into());
        }
        let mut b = p.book.clone();
        let mut data = self.draft.clone();
        data.validate()?;
        let d = if self.generate {
            data.materialize(&p.doc, &mut b)?
        } else {
            p.doc.clone()
        };
        b.site = data;
        p.try_commit_all(d, b, false)?;
        p.view.renderer.invalidate();
        p.section.cache = None;
        if self.generate {
            p.fit = true;
            p.perspective = true;
            p.bau.cap = true;
            p.height = p.current_height();
        }
        Ok(())
    }
}
pub(super) fn read_local(path: &Path) -> Result<String, String> {
    let f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut bytes = Vec::new();
    f.take(8_388_609)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > 8_388_608 {
        return Err("Bis zu 8 MiB je Quelldatei.".into());
    }
    String::from_utf8(bytes).map_err(|_| "Bitte UTF-8 verwenden.".to_owned())
}
pub(super) fn write_local(path: &Path, text: &str) -> Result<(), String> {
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::AlreadyExists {
                "Datei ist bereits vorhanden. Einen neuen Namen wählen.".to_string()
            } else {
                e.to_string()
            }
        })?;
    f.write_all(text.as_bytes())
        .and_then(|_| f.sync_all())
        .map_err(|e| e.to_string())
}
fn dec(x: f64) -> String {
    format!("{x:.2}").replace('.', ",")
}
fn control(ui: &mut Ui, n: &mut f64, lo: f64, hi: f64, suffix: &str) {
    ui.add(
        DragValue::new(n)
            .speed(0.01)
            .range(lo..=hi)
            .max_decimals(4)
            .suffix(suffix)
            .custom_formatter(|n, _| {
                format!("{n:.4}")
                    .trim_end_matches('0')
                    .trim_end_matches('.')
                    .replace('.', ",")
            })
            .custom_parser(|s| {
                s.trim()
                    .replace(',', ".")
                    .parse::<f64>()
                    .ok()
                    .filter(|x| x.is_finite())
            }),
    );
}
fn field(ui: &mut Ui, name: &str, v: &mut f64, min: f64, max: f64) {
    ui.horizontal(|ui| {
        ui.label(txt(name));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            control(ui, v, min, max, " m")
        });
    });
}
struct View {
    x: f32,
    y: f32,
    scale: f32,
    centre: Pos2,
    local: Vec2,
}
impl View {
    fn new(vertices: &[V], r: Rect, x: f32, y: f32) -> Self {
        let mut v = Self {
            x,
            y,
            scale: 1.,
            centre: r.center(),
            local: Vec2::ZERO,
        };
        let mut box_ = Rect::NOTHING;
        for &p in vertices {
            box_.extend_with(v.raw(p).to_pos2());
        }
        if box_.is_finite() {
            v.scale = ((r.width() - 82.) / box_.width().max(0.05))
                .min((r.height() - 82.) / box_.height().max(0.05));
            v.local = box_.center().to_vec2();
        }
        v
    }
    fn raw(&self, p: V) -> Vec2 {
        let (s, c) = self.x.sin_cos();
        vec2(
            c * p[0] as f32 - s * p[1] as f32,
            (s * p[0] as f32 + c * p[1] as f32) * self.y.sin() - p[2] as f32 * self.y.cos(),
        )
    }
    fn at(&self, p: V) -> Pos2 {
        self.centre + (self.raw(p) - self.local) * self.scale
    }
    fn depth(&self, p: V) -> f64 {
        let (s, c) = (self.x as f64).sin_cos();
        (s * p[0] + c * p[1]) * (self.y as f64).cos() + p[2] * (self.y as f64).sin()
    }
}
fn draw_mesh(p: &Painter, v: &View, mut faces: Vec<([V; 3], Color32)>) {
    let centre = |t: [V; 3]| t.iter().map(|&a| v.depth(a)).sum::<f64>();
    faces.sort_by(|a, b| centre(a.0).total_cmp(&centre(b.0)));
    for (tri, col) in faces {
        let points = tri.map(|a| v.at(a));
        p.add(Shape::convex_polygon(
            points.to_vec(),
            col,
            Stroke::new(0.6f32, SUB.gamma_multiply(0.4)),
        ));
    }
}
fn marker(p: &Painter, q: Pos2, n: &str, color: Color32) {
    let w = (n.chars().count() as f32 * 7. + 10.).max(17.);
    p.rect_filled(Rect::from_center_size(q, vec2(w, 17.)), 4, color);
    p.text(q, Align2::CENTER_CENTER, n, sem(11.), WHITE);
}
fn scene(ui: &mut Ui, s: &mut Editor, h: f32) {
    let (r, res) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click_and_drag());
    let p = ui.painter_at(r);
    p.rect_filled(r, 6, PAPER);
    if res.dragged() {
        let delta = res.drag_delta();
        s.yaw += delta.x * 0.012;
        s.angle = (s.angle + delta.y * 0.008).clamp(0.1, std::f32::consts::FRAC_PI_2);
    }
    let mut caption = String::new();
    if s.free {
        if let Some(mesh) = &s.draft.free {
            let points = (0..mesh.nodes.len())
                .map(|i| mesh.world(i))
                .collect::<Vec<_>>();
            let view = View::new(&points, r, s.yaw, s.angle);
            let faces = mesh
                .triangles
                .iter()
                .map(|tri| {
                    let points = tri.map(|q| mesh.world(q));
                    let n = normal(points[0], points[1], points[2]);
                    let value = (48. * dot(n, [0.25, -0.6, 0.7]).abs() / norm(n).max(1e-8)) as u8;
                    (
                        points,
                        Color32::from_rgb(76 + value, 136 + value, 149 + value),
                    )
                })
                .collect();
            draw_mesh(&p, &view, faces);
            for (i, q) in points.iter().take(3).enumerate() {
                marker(&p, view.at(*q), &(i + 1).to_string(), NAVY);
            }
            caption = format!(
                "{} Punkte   ·   {} Dreiecke   ·   {} m² Oberfläche",
                mesh.nodes.len(),
                mesh.triangles.len(),
                dec(mesh.area())
            );
        }
    } else if let Some(land) = &s.draft.land {
        let mut points = land
            .points
            .iter()
            .map(|v| [v.p.x, v.p.y, v.z])
            .collect::<Vec<_>>();
        let mut mass = Vec::new();
        if let Some(v) = s.draft.variants.get(s.draft.selected) {
            for i in 0..=v.count {
                let band = v.ring().map(|p| [p.x, p.y, v.base + i as f64 * v.height]);
                points.extend(band);
                mass.push(band);
            }
        }
        let view = View::new(&points, r, s.yaw, s.angle);
        let faces = s
            .tin
            .iter()
            .map(|&tri| {
                let world = land.xyz(tri);
                let elevation = (world[0][2] + world[1][2] + world[2][2]) / 3.;
                let light = (elevation * 8.).clamp(-12., 15.) as i16;
                (
                    world,
                    Color32::from_rgb(
                        (186 + light) as u8,
                        (207 + light) as u8,
                        (182 + light) as u8,
                    ),
                )
            })
            .collect();
        draw_mesh(&p, &view, faces);
        p.add(Shape::closed_line(
            land.limits.iter().map(|&i| view.at(points[i])).collect(),
            Stroke::new(2f32, SUB),
        ));
        for &[a, b] in &land.breaks {
            p.line_segment(
                [view.at(points[a]), view.at(points[b])],
                Stroke::new(2f32, Color32::from_rgb(154, 88, 46)),
            );
        }
        for i in 0..land.points.len() {
            let q = view.at(points[i]);
            p.circle_filled(q, 3., SUB);
            if res.clicked()
                && res
                    .interact_pointer_pos()
                    .is_some_and(|at| at.distance(q) < 10.)
            {
                s.point = i;
            }
            if i == s.point || land.limits.contains(&i) && land.limits.len() <= 8 {
                marker(
                    &p,
                    q - vec2(0., 13.),
                    &format!("{}  {}", land.points[i].code, dec(points[i][2])),
                    if i == s.point { TEAL } else { SUB },
                );
            }
        }
        for levels in mass.windows(2) {
            let mut sides = (0..4)
                .map(|i| {
                    let j = (i + 1) % 4;
                    [levels[0][i], levels[0][j], levels[1][j], levels[1][i]]
                })
                .collect::<Vec<_>>();
            let key = |a: &[V; 4]| a.iter().map(|&q| view.depth(q)).sum::<f64>();
            sides.sort_by(|a, b| key(a).total_cmp(&key(b)));
            for (i, q) in sides.into_iter().enumerate() {
                p.add(Shape::convex_polygon(
                    q.map(|q| view.at(q)).to_vec(),
                    if i % 2 == 0 {
                        Color32::from_rgb(99, 159, 165)
                    } else {
                        Color32::from_rgb(122, 180, 185)
                    },
                    Stroke::new(1f32, NAVY),
                ));
            }
        }
        if let Some(top) = mass.last() {
            p.add(Shape::convex_polygon(
                top.map(|q| view.at(q)).to_vec(),
                Color32::from_rgb(232, 246, 245),
                Stroke::new(1.6f32, TEAL),
            ));
        }
        caption = format!(
            "Grundstück {} m²   ·   Gelände {} m²   ·   {} Dreiecke",
            dec(platte::flaeche(&land.plot())),
            dec(land.terrain_area(&s.tin)),
            s.tin.len()
        );
    }
    if caption.is_empty() {
        let mut job = eframe::egui::text::LayoutJob::simple(
            if s.free {
                "OBJ öffnen oder das asymmetrische Dach als Beispiel laden."
            } else {
                "Gelände als CSV, LandXML, DXF, XYZ oder ASC öffnen oder die drei Hofvarianten laden."
            }
            .into(),
            sem(13.),
            SUB,
            (r.width() - 32.).max(80.),
        );
        job.halign = Align::Center;
        let g = p.layout_job(job);
        p.galley(pos2(r.center().x, r.center().y - g.size().y / 2.), g, SUB);
    } else {
        p.text(
            r.min + vec2(13., 10.),
            Align2::LEFT_TOP,
            caption,
            sem(12.5),
            NAVY,
        );
        p.text(
            r.left_bottom() + vec2(13., -10.),
            Align2::LEFT_BOTTOM,
            "Zum Drehen ziehen",
            FontId::proportional(11.),
            SUB,
        );
    }
}
fn add_variant(s: &mut Editor) {
    let Some(t) = &s.draft.land else { return };
    let mut bounds = Rect::NOTHING;
    for q in t.plot() {
        bounds.extend_with(pos2(q.x as f32, q.y as f32));
    }
    let centre = bounds.center();
    let (w, d) = (bounds.width() as f64 * 0.35, bounds.height() as f64 * 0.35);
    let mut n = 1;
    while s
        .draft
        .variants
        .iter()
        .any(|v| v.name == format!("Variante {n}"))
    {
        n += 1;
    }
    let v = Variant {
        name: format!("Variante {n}"),
        p: Pt::new(centre.x as f64 - w * 0.5, centre.y as f64 - d * 0.5),
        width: w.max(1.),
        depth: d.max(1.),
        count: 2,
        height: 3.1,
        base: t
            .height(&s.tin, Pt::new(centre.x as f64, centre.y as f64))
            .unwrap_or_default(),
    };
    s.draft.selected = s.draft.variants.len();
    s.draft.variants.push(v);
}
fn variants(ui: &mut Ui, s: &mut Editor) {
    let Some(_) = &s.draft.land else {
        ui.label(bold("Punkte und Bruchlinien", 16.));
        ui.label(txt("Eine Zeile je Punkt, Linie oder Grundstück. Als Trennzeichen dient das Semikolon. Lokale Meter mit Punkt oder Komma."));
        ui.monospace("P;P1;0;0;0.35\nP;P2;8;0;0.20\nP;P3;8;5;0.10\nB;P1;P3\nG;P1;P2;P3");
        return;
    };
    ui.horizontal(|ui| {
        ui.label(bold("Varianten", 16.));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui
                .add_enabled(s.draft.variants.len() < 12, Button::new("+ Variante"))
                .clicked()
            {
                add_variant(s);
            }
        });
    });
    let t = s.draft.land.as_ref().unwrap();
    let plot = t.plot();
    for (i, v) in s.draft.variants.iter().enumerate() {
        let active = i == s.draft.selected;
        let (r, res) = ui.allocate_exact_size(vec2(ui.available_width(), 34.), Sense::click());
        if res.clicked() {
            s.draft.selected = i;
        }
        let p = ui.painter_at(r);
        p.rect_filled(
            r,
            4,
            if active {
                Color32::from_rgb(222, 246, 248)
            } else {
                PAPER
            },
        );
        let c = if !terrain::enclosed(&v.ring(), &plot) {
            RED
        } else if active {
            TEAL
        } else {
            INK
        };
        p.text(
            r.left_center() + vec2(9., 0.),
            Align2::LEFT_CENTER,
            v.name.chars().take(18).collect::<String>(),
            sem(12.5),
            c,
        );
        p.text(
            r.right_center() - vec2(9., 0.),
            Align2::RIGHT_CENTER,
            format!(
                "{} × {} = {} m²",
                v.count,
                dec(v.footprint()),
                dec(v.area())
            ),
            sem(12.),
            c,
        );
    }
    ui.separator();
    if let Some(v) = s.draft.variants.get_mut(s.draft.selected) {
        ui.add_sized(
            vec2(ui.available_width(), 26.),
            TextEdit::singleline(&mut v.name).char_limit(40),
        );
        ui.horizontal(|ui| {
            ui.label(txt("X"));
            control(ui, &mut v.p.x, -1e5, 1e5, " m");
            ui.label(txt("Y"));
            control(ui, &mut v.p.y, -1e5, 1e5, " m");
        });
        ui.horizontal(|ui| {
            ui.label(txt("Breite"));
            control(ui, &mut v.width, 1., 2000., " m");
            ui.label(txt("Tiefe"));
            control(ui, &mut v.depth, 1., 2000., " m");
        });
        ui.horizontal(|ui| {
            ui.label(txt("Geschosse"));
            ui.add(DragValue::new(&mut v.count).range(1..=crate::gebaeude::MAX_LEVELS));
            ui.label(txt("Höhe"));
            control(ui, &mut v.height, 1., 20., " m");
        });
        field(ui, "FFB im Gelände", &mut v.base, -10000., 10000.);
        let mid = v.p + Pt::new(v.width * 0.5, v.depth * 0.5);
        if !terrain::enclosed(&v.ring(), &plot) {
            ui.label(bold("Außerhalb des Grundstücks", 12.).color(RED));
        } else if let Some(h) = t.height(&s.tin, mid) {
            ui.label(
                bold(
                    format!("Mitte {} m   ·   FFB relativ {} m", dec(h), dec(v.base - h)),
                    12.,
                )
                .color(TEAL),
            );
        }
        ui.label(txt(format!("Achsenfläche {} m² × {} Ebenen. Geschosshöhe inklusive 33 cm Deckenaufbau. Kein Flächennachweis.",dec(v.footprint()),v.count)));
    }
    ui.separator();
    ui.checkbox(&mut s.draft.show_land, "Gelände im 3D-Modell");
    if let Some(w) = &s.draft.work {
        ui.label(txt(w.in_model()).color(TEAL));
    }
    if let Some(q) = t.points.get(s.point) {
        ui.label(txt(format!(
            "{}   ·   {} Punkte   ·   {} Bruchlinien",
            t.source,
            t.points.len(),
            t.breaks.len()
        )));
        ui.label(txt(format!(
            "{}   ·   X {}    Y {}    Z {} m",
            q.code,
            dec(q.p.x),
            dec(q.p.y),
            dec(q.z)
        )));
    }
}
fn free_fields(ui: &mut Ui, s: &mut Editor) {
    let Some(r) = &mut s.draft.free else {
        ui.label(bold("Freie Referenz", 16.));
        ui.label(txt("OBJ mit Flächen, Z oben und Y vorwärts. Die Projektdatei hält das Netz und seine Zuordnung lokal."));
        return;
    };
    ui.label(bold(
        format!("{}  ·  v{}", r.meta.source, r.meta.version),
        14.,
    ));
    if let Some(v) = r.volume() {
        ui.label(bold(format!("Kanten geschlossen   ·   {} m³", dec(v)), 13.).color(TEAL));
    } else {
        ui.label(bold("Offenes oder uneinheitliches Netz · kein Volumen", 12.).color(RED));
    }
    ui.horizontal(|ui| {
        ui.label(txt("Quelldaten"));
        for unit in ["m", "cm", "mm"] {
            ui.selectable_value(&mut r.meta.unit, unit.to_owned(), unit);
        }
    });
    ui.checkbox(&mut s.draft.show_free, "Referenz im 3D-Modell");
    ui.separator();
    ui.label(bold("Kontrollpunkte im Projekt", 13.));
    for i in 0..3 {
        let [x, y, z] = r.world(i);
        ui.label(txt(format!(
            "{}     X {}     Y {}     Z {} m",
            i + 1,
            dec(x),
            dec(y),
            dec(z)
        )));
    }
    if let Some(old) = &s.old {
        let delta = (0..3)
            .map(|i| norm(sub(r.world(i), old.world(i))))
            .fold(0., f64::max);
        ui.label(
            bold(
                format!("Größte Änderung bei 1–3   ·   {} mm", dec(delta * 1000.)),
                12.,
            )
            .color(if delta < 1e-5 { TEAL } else { RED }),
        );
    }
    ui.separator();
    ui.label(bold("Matrix ab Meterkoordinaten", 13.));
    for row in r.meta.matrix.iter_mut().take(3) {
        ui.horizontal(|ui| {
            for n in row {
                control(ui, n, -100000., 100000., "");
            }
        });
    }
    ui.monospace("0          0          0          1");
    ui.label(txt("Blender mit Y vorwärts und Z oben, Skalierung 1. Beim Aktualisieren bleiben Einheit und Matrix des Projekts erhalten. Die Netzreferenz fließt in keine Baustoffmenge ein."));
}
impl Plan {
    pub fn open_site(&mut self) {
        if !self.site.open && self.aussenbereich_offen() {
            *self.site = Editor::start(&self.doc, &self.book);
        }
    }
    /// LAND-03 · Öffnet den Standort mit einer vorbereiteten Grundstücksansicht.
    pub(crate) fn grundstueck_zeigen(&mut self, a: crate::grundstueck::dialog::Ansicht) {
        self.open_site();
        if self.site.open {
            self.site.kataster = Some(Box::new(a));
        }
    }
    pub fn site_ui(&mut self, c: &Context) {
        let mut s = std::mem::take(&mut self.site);
        if !s.open {
            return;
        }
        if s.base.is_none() {
            *s = Editor::start(&self.doc, &self.book);
        }
        if let Some(mut a) = s.kataster.take() {
            use crate::grundstueck::dialog::Ende;
            match a.zeigen(c, self) {
                Ende::Offen => {
                    s.kataster = Some(a);
                    self.site = s;
                }
                Ende::Schliessen => self.site = s,
                // Der Standort beginnt mit dem neuen Projektstand.
                Ende::Uebernommen => *self.site = Editor::start(&self.doc, &self.book),
            }
            return;
        }
        let mut kataster = false;
        let mut accept = false;
        let mut coordinates = false;
        let mut earth = false;
        let mut terrain_tools=false;
        let mut discard = false;
        let mut close = false;
        let w = crate::bereich::breite(c, 536.);
        let h = crate::bereich::hoehe(c, eframe::egui::Id::new("lokales_gelaende"), 260., 308.);
        let modal=crate::bereich::show(c, eframe::egui::Id::new("lokales_gelaende"),|ui|{
            ui.set_width(w);
            ui.horizontal(|ui|{
                ui.label(crate::bereich::titel(c, "Standort").color(NAVY));
                if ui.selectable_value(&mut s.free,false,"Gelände und Varianten").clicked(){s.error.clear();}
                if ui.selectable_value(&mut s.free,true,"Freiform").clicked(){s.generate=false;s.error.clear();}
                if ui.add_enabled(!s.pending(),Button::new("Vermessung")).on_disabled_hover_text("Zuerst die Geländeänderung prüfen oder verwerfen.").clicked(){coordinates=true;}
                if ui.add_enabled(!s.pending(),Button::new("Kataster und OSM")).on_hover_text("Flurstücke aus GeoJSON, DXF oder GML. OSM-Auszug und Kartenausschnitt als getrennter Kontext.").on_disabled_hover_text("Zuerst die Geländeänderung prüfen oder verwerfen.").clicked(){kataster=true;}
                ui.with_layout(Layout::right_to_left(Align::Center),|ui|{close=crate::bedienung::key(ui,30.,29.,"close","",false,false).clicked();});
            });
            ui.separator();
            ui.horizontal_wrapped(|ui|{
                if ui.button(if s.free{"OBJ öffnen"}else{"Gelände öffnen"}).clicked(){s.pick(false);}
                if !s.free&&s.draft.land.is_some(){ui.checkbox(&mut s.behalten,"Grundstücksgrenze behalten").on_hover_text("LandXML, DXF, XYZ und ASC werden auf das vorhandene Grundstück zugeschnitten. Eine CSV-Datei bringt ihre eigene Grenze mit.");}
                if s.free&&ui.add_enabled(s.draft.free.is_some(),Button::new("OBJ aktualisieren")).clicked(){s.pick(true);}
                let exists=if s.free{s.draft.free.is_some()}else{s.draft.land.is_some()};
                if ui.add_enabled(exists,Button::new(if s.free{"OBJ exportieren"}else{"CSV exportieren"})).clicked(){
                    match s.save(){Ok(m)=>{s.status=m;s.error.clear()},Err(e)=>s.error=e}
                }
                if !exists&&ui.button("Beispiel laden").clicked(){
                    if s.free{s.draft.free=Some(Free::sample());s.draft.show_free=true;}
                    else{let m=Site::sample();s.draft.land=m.land;s.draft.variants=m.variants;s.draft.selected=0;s.draft.show_land=true;}
                    s.refresh();
                }
                if !s.free&&ui.add_enabled(!s.pending(),Button::new("Abtrag und Auftrag")).on_disabled_hover_text("Zuerst die Geländeänderung prüfen oder verwerfen.").clicked(){earth=true;}
                if !s.free&&s.draft.land.is_some()&&ui.add_enabled(!s.pending(),Button::new("In 3D bearbeiten")).on_disabled_hover_text("Zuerst das Grundstück übernehmen.").clicked(){terrain_tools=true;}
                if ui.button("Draufsicht").clicked(){s.angle=std::f32::consts::FRAC_PI_2;s.yaw=0.;}
                if ui.button("Perspektive").clicked(){s.angle=0.66;s.yaw=-0.39;}
            });
            ui.horizontal_top(|ui|{
                ui.allocate_ui_with_layout(vec2(w-366.,h),Layout::top_down(Align::Min),|ui|scene(ui,&mut s,h));
                ui.allocate_ui_with_layout(vec2(354.,h),Layout::top_down(Align::Min),|ui|{
                    ScrollArea::vertical().id_salt(("standort",s.free)).max_height(h).auto_shrink([false,false]).show(ui,|ui|{
                        ui.set_width(333.);
                        if s.free{free_fields(ui,&mut s);}else{variants(ui,&mut s);}
                    });
                });
            });
            ui.separator();
            if !s.error.is_empty(){ui.label(bold(&s.error,12.).color(RED));}
            else if !s.status.is_empty(){ui.label(txt(&s.status));}
            else if s.free{ui.label(txt("Nur Referenz. Bei geändertem OBJ die Punktreihenfolge und die Lage vor Übernahme vergleichen."));}
            else{ui.label(txt("Lokale Meter. X nach rechts, Y nach unten und Z nach oben. Höhen zwischen Messpunkten werden je Dreieck linear interpoliert."));}
            ui.horizontal(|ui|{
                if !s.free&&!s.draft.variants.is_empty(){
                    let new=self.doc.items.is_empty()&&self.book.house.is_none()&&self.book.volumes.is_empty();
                    ui.checkbox(&mut s.generate,if new{"Gewählte Variante als Geschosse anlegen"}else{"Gewählte Variante als zusätzliche freie Platten anlegen"});
                }
                ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                    accept=ui.add_enabled_ui(s.pending(),|ui|button(ui,148.,"Übernehmen",true)).inner.clicked();
                    discard=button(ui,134.,if s.pending(){"Verwerfen"}else{"Schließen"},false).clicked();
                });
            });
        });
        if kataster && !s.pending() {
            s.kataster = Some(Box::new(crate::grundstueck::dialog::Ansicht::neu(self)));
            self.site = s;
            c.request_repaint();
            return;
        }
        if terrain_tools && !s.pending() {
            self.open_terrain_tools();
            return;
        }
        if earth && !s.pending() {
            self.open_earthwork("");
            return;
        }
        if coordinates && !s.pending() {
            self.open_coordinates();
            return;
        }
        if discard {
            return;
        }
        if close || modal.should_close() {
            if !s.pending() {
                return;
            }
            s.error = "Bitte die Vorschau übernehmen oder verwerfen.".into();
        } else if accept {
            match s.apply(self) {
                Ok(()) => return,
                Err(e) => s.error = e,
            }
        }
        self.site = s;
    }
}
