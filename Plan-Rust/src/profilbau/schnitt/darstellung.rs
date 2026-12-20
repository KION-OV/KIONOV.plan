use super::super::darstellung::{axes, grid, message, ruler};
use super::*;
use crate::{
    app::{sem, txt, INK, PAPER, SUB, TEAL},
    raum::werkstueck::Piece,
};
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, Painter, Pos2, Rect, Sense, Shape, Stroke, Ui, Vec2,
};
use geometriekern::Bounds;
mod schnittbild;
const OCHRE: Color32 = Color32::from_rgb(161, 78, 17);
const FILL: Color32 = Color32::from_rgb(184, 229, 232);
#[derive(Default, Copy, Clone, PartialEq, Eq)]
pub(super) enum Mode {
    #[default]
    Space,
    Plan,
    Cross,
}
#[derive(Default, Copy, Clone, PartialEq, Eq)]
pub(super) enum Stage {
    Before,
    #[default]
    Result,
    Tool,
}
pub(super) struct Bake {
    pub result: ResultSet,
    pub source: Vec<Boundary>,
    tool: Boundary,
    pieces: [Option<Piece>; 3],
    single: Option<(usize, Piece)>,
    axis: Point,
    origin: Point,
    delta: Point,
    base: f64,
    rise: f64,
    pub gpu: bool,
    slices: Option<(f64, usize, Stage, R<schnittbild::Drawing>)>,
    cross: Option<(Stage, R<schnittbild::Drawing>)>,
}
fn piece<'a>(
    ctx: &egui::Context,
    shells: impl Iterator<Item = &'a Boundary>,
    amber: bool,
) -> Option<Piece> {
    let mut skin = Skin {
        points: vec![],
        faces: vec![],
    };
    for q in shells {
        let n = skin.points.len() as u32;
        skin.points.extend_from_slice(&q.points);
        skin.faces.extend(q.faces.iter().map(|t| {
            let side = if amber || t.source.tool {
                Side::Inner(0)
            } else {
                match t.source.surface {
                    Surface::Top => Side::End,
                    Surface::Bottom => Side::Begin,
                    Surface::Edge { .. } => Side::Outer,
                }
            };
            Triangle {
                nodes: t.nodes.map(|i| i + n),
                side,
            }
        }));
    }
    (!skin.points.is_empty()).then(|| Piece::cut(ctx, &skin))
}
impl Bake {
    fn new(ctx: &egui::Context, b: &Book, q: &Link) -> R<Self> {
        let result = q.calculate(b)?;
        let source = q
            .targets
            .iter()
            .map(|id| GeometryKernel::prism_boundary(place(b, id)?.1).map_err(problem))
            .collect::<R<Vec<_>>>()?;
        let (draw, form) = q.displaced(b)?;
        let tool = GeometryKernel::prism_boundary(Operand {
            drawing: &draw,
            form,
        })
        .map_err(problem)?;
        let Motion::Extrude {
            height: rise,
            offset: delta,
        } = form.motion
        else {
            return Err(problem(Fault::Motion));
        };
        let axis = delta.unit().unwrap_or(p(1., 0.));
        let origin = draw.measure().map_err(crate::profil::cause)?.center;
        let pieces = [
            piece(ctx, source.iter(), false),
            piece(ctx, result.targets.iter().map(|v| &v.result), false),
            piece(ctx, std::iter::once(&tool), true),
        ];
        let gpu = pieces.iter().flatten().all(Piece::hardware);
        Ok(Self {
            result,
            source,
            tool,
            pieces,
            single: None,
            axis,
            origin,
            delta,
            base: form.base,
            rise,
            gpu,
            slices: None,
            cross: None,
        })
    }
    pub fn heights(&self, i: usize) -> (f64, f64) {
        let Some(v) = self.result.targets.get(i) else {
            return (0., 1.);
        };
        let (a, b) = v
            .result
            .bounds()
            .or_else(|| self.source[i].bounds())
            .unwrap();
        (a[2], b[2])
    }
    fn height(&self, i: usize, fraction: f64) -> f64 {
        let (a, b) = self.heights(i);
        a + (b - a) * fraction
    }
    fn shell(&self, i: usize, s: Stage) -> &Boundary {
        match s {
            Stage::Result => &self.result.targets[i].result,
            Stage::Before => &self.source[i],
            Stage::Tool => &self.tool,
        }
    }
    fn locate(&self, z: f64) -> Point {
        self.origin + self.delta * ((z - self.base) / self.rise)
    }
    fn marker(&self, z: f64) -> Vec<Vec<Position>> {
        let mut lines = vec![];
        if let Ok(q) = self.tool.horizontal(z) {
            for ring in q.rings {
                lines.push(
                    ring.points
                        .iter()
                        .chain(ring.points.first())
                        .map(|pt| [pt.x, pt.y, z])
                        .collect(),
                )
            }
        }
        lines
    }
    fn drawing(
        &mut self,
        mode: Mode,
        stage: Stage,
        index: usize,
        z: f64,
    ) -> &R<schnittbild::Drawing> {
        if mode == Mode::Cross {
            if self.cross.as_ref().is_none_or(|(s, _)| *s != stage) {
                self.cross = Some((stage, schnittbild::vertical(self, stage)))
            }
            &self.cross.as_ref().unwrap().1
        } else {
            if self
                .slices
                .as_ref()
                .is_none_or(|(d, i, s, _)| (*d, *i, *s) != (z, index, stage))
            {
                self.slices = Some((
                    z,
                    index,
                    stage,
                    schnittbild::horizontal(self, index, z, stage),
                ))
            }
            &self.slices.as_ref().unwrap().3
        }
    }
}
pub(super) struct View {
    pub mode: Mode,
    pub stage: Stage,
    pub index: usize,
    pub fraction: f64,
    pub trace: bool,
    pub edge: Option<Segment>,
    cache: Option<(Link, R<Bake>)>,
    yaw: f32,
    pitch: f32,
    zoom: f32,
    pan: Vec2,
    pub shift: bool,
    drag: Option<(Pos2, f32, Position)>,
}
impl Default for View {
    fn default() -> Self {
        Self {
            mode: Mode::Space,
            stage: Stage::Result,
            index: 0,
            fraction: 0.5,
            trace: false,
            edge: None,
            cache: None,
            yaw: -0.45,
            pitch: 0.76,
            zoom: 1.,
            pan: Vec2::ZERO,
            shift: false,
            drag: None,
        }
    }
}
impl View {
    pub fn fit(&mut self) {
        self.zoom = 1.;
        self.pan = Vec2::ZERO;
        self.yaw = -0.45;
        self.pitch = 0.76;
        self.drag = None
    }
    pub fn update(&mut self, ctx: &egui::Context, book: &Book, input: &R<Link>) {
        let Ok(next) = input else {
            self.cache = None;
            return;
        };
        if self.cache.as_ref().is_some_and(|(k, _)| k == next) {
            return;
        }
        let trial = Bake::new(ctx, book, next);
        self.edge = None;
        if let Ok(set) = &trial {
            self.index = self.index.min(set.result.targets.len().saturating_sub(1));
            self.edge = set.result.tracked;
            if let Some(q) = self.edge {
                if let Some(i) = set
                    .result
                    .targets
                    .iter()
                    .position(|t| t.result.edges.contains(&q))
                {
                    self.index = i
                }
            }
        }
        self.cache = Some((next.clone(), trial))
    }
    pub fn baked(&self) -> R<&Bake> {
        self.cache
            .as_ref()
            .ok_or("Bitte die Eingaben prüfen.")?
            .1
            .as_ref()
            .map_err(Clone::clone)
    }
    #[cfg(test)]
    pub fn z(&self) -> R<f64> {
        Ok(self.baked()?.height(self.index, self.fraction))
    }
    pub fn result(&self) -> R<&ResultSet> {
        self.baked().map(|s| &s.result)
    }
    pub fn toolbar(&mut self, ui: &mut Ui, w: f32, edit: bool) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.;
            for (i, s) in [
                (Mode::Space, "3D"),
                (Mode::Plan, "Grundriss"),
                (Mode::Cross, "Schnitt"),
            ] {
                if ui.selectable_value(&mut self.mode, i, s).changed() {
                    self.fit();
                    self.shift = false;
                }
            }
            if w > 328. && ui.button("Einpassen").clicked() {
                self.fit()
            }
            if w > 508. && self.mode == Mode::Space {
                ui.checkbox(&mut self.trace, "Werkzeugspur")
                    .on_hover_text("Kontur in der eingestellten Schnitthöhe einblenden");
            }
            if w > 492. && self.mode == Mode::Plan && edit {
                if ui.selectable_label(self.shift, "Werkzeug ziehen").clicked() {
                    self.shift = !self.shift;
                    self.stage = Stage::Result
                }
            }
        });
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.;
            for (s, label) in [
                (Stage::Before, "Ausgangsform"),
                (Stage::Result, "Ergebnis"),
                (Stage::Tool, "Werkzeug"),
            ] {
                if ui.selectable_value(&mut self.stage, s, label).changed() {
                    self.shift = false;
                    self.drag = None
                }
            }
            let reference=self.result().ok().and_then(|b|b.tracked);
            if self.mode==Mode::Space&&self.stage==Stage::Result&&(self.edge.is_some()||reference.is_some())&&w>=420.{
                let active=self.edge.is_some();
                if ui.button(if active{"Alle Ziele"}else{"Kante"}).on_hover_text("Die gewählte Kante mit dem zugehörigen Körper einzeln anzeigen. Der gespeicherte Bezug bleibt erhalten.").clicked(){
                    self.edge=if active{None}else{reference};
                    self.trace=false;
                    self.fit()
                }
                if w<628.{return}
            }
            if w > 522. {
                let wide = w > 690.;
                if let Ok(b) = self.baked() {
                    let name = if self.mode == Mode::Space {
                        if b.gpu {
                            "GPU"
                        } else {
                            "CPU"
                        }
                    } else if self.mode == Mode::Cross {
                        "Hochschnitt"
                    } else {
                        "Schnitthöhe"
                    };
                    let value = if wide {
                        format!("{name} · {}", mass(b.result.volume()))
                    } else {
                        name.to_string()
                    };
                    ui.label(txt(value).size(12.).color(SUB));
                }
            }
        });
    }
}

impl View {
    fn planes(&mut self, ui: &mut Ui, w: f32) {
        let Ok(b) = self.baked() else { return };
        let list = b
            .result
            .targets
            .iter()
            .map(|q| format!("{} · {}", q.floor, q.name))
            .collect::<Vec<_>>();
        let mut which = self.index;
        let (a, b) = b.heights(which);
        let mut z = (a + (b - a) * self.fraction) * 1000.;
        let responsive = w > 601.;
        let selector = (w * 0.306).clamp(124., 232.);
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("Schnittlage")
                .width(selector)
                .truncate()
                .selected_text(&list[which])
                .show_ui(ui, |ui| {
                    for (i, key) in list.iter().enumerate() {
                        ui.selectable_value(&mut which, i, key);
                    }
                });
            if responsive {
                ui.label(txt("Höhe").size(13.).color(SUB));
            }
            ui.spacing_mut().slider_width =
                (w - selector - if responsive { 272. } else { 219. }).clamp(56., 395.);
            if ui
                .add(
                    egui::Slider::new(&mut z, (a * 1000.)..=(b * 1000.))
                        .max_decimals(4)
                        .suffix(" mm"),
                )
                .changed()
            {
                self.fraction = ((z * 0.001 - a) / (b - a)).clamp(0., 1.)
            }
            if w > 428. && ui.button("Mitte").clicked() {
                self.fraction = 0.5
            }
        });
        if which != self.index {
            self.index = which;
            self.fraction = 0.5;
            self.drag = None;
            self.edge = None
        }
    }
    pub fn canvas(
        &mut self,
        ui: &mut Ui,
        w: f32,
        h: f32,
        input: &R<Link>,
        edit: bool,
    ) -> Option<Position> {
        let start = ui.cursor().min.y;
        self.toolbar(ui, w, edit);
        if self.mode == Mode::Plan || self.mode == Mode::Space && self.trace {
            self.planes(ui, w)
        }
        if self.mode == Mode::Plan && edit && w <= 492. && h > 260. {
            if ui.selectable_label(self.shift, "Werkzeug ziehen").clicked() {
                self.shift = !self.shift;
                self.stage = Stage::Result
            }
        }
        let left = h - (ui.cursor().min.y - start);
        let (rect, res) =
            ui.allocate_exact_size(vec2(w - 2., left.max(46.)), Sense::click_and_drag());
        let pen = ui.painter_at(rect);
        pen.rect_filled(rect, 4., PAPER);
        grid(&pen, rect);
        if let Err(e) = input {
            message(&pen, rect, e);
            return None;
        }
        if let Err(e) = self.baked() {
            message(&pen, rect, &e);
            return None;
        }
        if res.double_clicked() {
            self.fit()
        }
        let move_tool =
            self.mode == Mode::Plan && self.shift && edit && !ui.input(|e| e.modifiers.shift);
        if !move_tool {
            self.drag = None
        }
        if res.dragged() && !move_tool {
            let d = ui.input(|e| e.pointer.delta());
            if self.mode != Mode::Space || ui.input(|e| e.modifiers.shift) {
                self.pan += d
            } else {
                self.yaw += d.x * 0.009;
                self.pitch = (self.pitch + d.y * 0.009).clamp(0.06, 1.57)
            }
        }
        if res.hovered() && self.drag.is_none() {
            if let Some(q) = ui.input(|e| e.pointer.hover_pos()) {
                let wheel = ui.input(|e| e.smooth_scroll_delta.y);
                if wheel.abs() > 0.01 {
                    let z = (self.zoom * (wheel / 235.).exp()).clamp(0.35, 150.);
                    self.pan = q - rect.center() - (q - rect.center() - self.pan) * (z / self.zoom);
                    self.zoom = z
                }
            }
        }
        let r = rect.shrink2(vec2(8., (rect.height() * 0.06).min(21.)));
        let Some((link, Ok(b))) = self.cache.as_mut() else {
            return None;
        };
        let z = b.height(self.index, self.fraction);
        let scale = if self.mode == Mode::Space {
            let idx = match self.stage {
                Stage::Before => 0,
                Stage::Result => 1,
                Stage::Tool => 2,
            };
            let mut measure = if self.trace { b.marker(z) } else { Vec::new() };
            if self.stage == Stage::Result {
                if let Some(q) = self.edge {
                    measure.push(vec![q.start, q.end])
                }
            }
            // Bei mehreren Durchbrüchen zeigt die Messung nur den Körper
            // der Kante. Verdeckt das OG die untere Öffnung, würde die
            // eingeblendete Messlinie sonst auf dem oberen Boden schweben.
            let isolate = if self.stage == Stage::Result && b.result.targets.len() > 1 {
                self.edge.and_then(|e| {
                    b.result
                        .targets
                        .iter()
                        .position(|t| t.result.edges.contains(&e))
                })
            } else {
                None
            };
            let v = if let Some(i) = isolate {
                if b.single.as_ref().is_none_or(|(index, _)| i != *index) {
                    b.single = piece(
                        ui.ctx(),
                        std::iter::once(&b.result.targets[i].result),
                        false,
                    )
                    .map(|p| (i, p));
                }
                b.single.as_mut().map(|(_, p)| p)
            } else {
                b.pieces[idx].as_mut()
            };
            let Some(v) = v else {
                message(&pen, r, "Kein Material in dieser Lage.");
                return None;
            };
            let view = [
                self.yaw,
                self.pitch,
                self.zoom,
                self.pan.x / r.width(),
                self.pan.y / r.height(),
            ];
            let rate = v.paint(&pen.with_clip_rect(r), r, view, &measure);
            if rect.height() > 156. {
                axes(&pen, rect, self.yaw, self.pitch)
            }
            if r.width() > 292. && r.height() > 136. {
                let title = if self.stage == Stage::Tool {
                    b.result.tool_name.clone()
                } else if self.stage == Stage::Result && self.edge.is_some() {
                    let prefix = isolate
                        .map(|i| {
                            format!(
                                "{} · ",
                                b.result.targets[i]
                                    .floor
                                    .chars()
                                    .take(17)
                                    .collect::<String>()
                            )
                        })
                        .unwrap_or_default();
                    format!(
                        "{prefix}Kante · {}",
                        meter(length(self.edge.as_ref().unwrap()))
                    )
                } else {
                    format!(
                        "{} · {}",
                        b.result.targets.len(),
                        if b.result.targets.len() == 1 {
                            "Zielkörper"
                        } else {
                            "Zielkörper gesamt"
                        }
                    )
                };
                schnittbild::label(
                    &pen,
                    r.right_top() + vec2(-8., 3.),
                    Align2::RIGHT_TOP,
                    &title,
                    INK,
                )
            }
            rate
        } else {
            let source = b.drawing(self.mode, self.stage, self.index, z);
            match source {
                Err(e) => {
                    message(&pen, r, e);
                    return None;
                }
                Ok(v) => v.paint(&pen, r, self.pan, self.zoom, move_tool),
            }
        };
        if rect.height() > 124. && scale > 0. {
            ruler(&pen, rect, scale)
        }
        if move_tool && scale > 0. {
            if res.hovered() || res.dragged() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Move);
            }
            if res.drag_started() {
                if let Some(at) = ui.input(|e| e.pointer.press_origin()) {
                    self.drag = Some((at, scale, link.offset))
                }
            }
            if let Some((origin, k, xyz)) = self.drag {
                if let Some(q) = res.interact_pointer_pos() {
                    let dx = q - origin;
                    let shift = |i: usize, d: f32| {
                        (xyz[i] * 1000. + (d / k) as f64 * 1000.).round() * 0.001
                    };
                    if res.drag_stopped() {
                        self.drag = None
                    }
                    return Some([shift(0, dx.x), shift(1, dx.y), xyz[2]]);
                }
            }
            if res.drag_stopped() {
                self.drag = None
            }
        }
        None
    }
}
