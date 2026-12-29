//! Schnitte und Hervorhebung sind reine Ansichtseinstellungen. Die sechs
//! Positionen bleiben in den Projektachsen, auch wenn der Fokus wechselt.
use super::{gpu::kennung::Visual, Plan, Viewport};
use crate::{
    app::{bold, find, name, txt, EDGE, NAVY, SOFT, TEAL, WHITE},
    kern::Kind,
};
use eframe::egui::*;

#[derive(Clone, Debug)]
pub(in crate::raum) struct Reference {
    pub id: u32,
    pub name: String,
    pub key: String,
    pub faint: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub(in crate::raum) struct Limits {
    pub lower: [f64; 3],
    pub upper: [f64; 3],
}
impl Limits {
    fn new() -> Self {
        Self {
            lower: [0.; 3],
            upper: [1.; 3],
        }
    }
    fn padded(mut self) -> Option<Self> {
        for i in 0..3 {
            let a = self.lower[i];
            let b = self.upper[i];
            if !a.is_finite() || !b.is_finite() || a > b {
                return None;
            }
            self.lower[i] = (a * 10.).floor() / 10. - 0.2;
            self.upper[i] = (b * 10.).ceil() / 10. + 0.2;
        }
        Some(self)
    }
    fn limit(&mut self, whole: &Limits) {
        for k in 0..3 {
            self.lower[k] = self.lower[k].clamp(whole.lower[k], whole.upper[k] - 0.005);
            self.upper[k] = self.upper[k].clamp(
                self.lower[k] + 0.005,
                whole.upper[k].max(self.lower[k] + 0.005),
            );
        }
    }
}
#[derive(Clone, Debug)]
pub(in crate::raum) struct Slice {
    pub open: bool,
    pub display: bool,
    pub active: bool,
    pub off: Option<Reference>,
    pub bounds: Limits,
    whole: Option<Limits>,
    epoch: u64,
    edges: bool,
    lighting: bool,
}
impl Default for Slice {
    fn default() -> Self {
        Self {
            open: false,
            display: false,
            active: false,
            off: None,
            bounds: Limits::new(),
            whole: None,
            epoch: 0,
            edges: true,
            lighting: true,
        }
    }
}
/// Zwei Griffe in einem gemeinsamen Maßstab. Auch an nahen Grenzen
/// lässt sich der gewünschte Wert über sein eigenes Zahlenfeld setzen.
fn range(
    ui: &mut Ui,
    current: f64,
    other: f64,
    end: bool,
    left: f64,
    right: f64,
    width: f32,
) -> Option<f64> {
    let mut value = current;
    let r = ui
        .add_sized(
            [width, 26.],
            DragValue::new(&mut value)
                .speed(0.005)
                .fixed_decimals(3)
                .range(if end {
                    (other + 0.005).min(right)..=right
                } else {
                    left..=(other - 0.005).max(left)
                })
                .custom_parser(|s| {
                    s.trim()
                        .replace(',', ".")
                        .parse::<f64>()
                        .ok()
                        .filter(|n| n.is_finite())
                }),
        )
        .on_hover_text(if end {
            "Obergrenze in Metern"
        } else {
            "Untergrenze in Metern"
        });
    r.changed().then_some(value)
}
fn axis_ui(ui: &mut Ui, s: &mut Slice, k: usize, all: &Limits) {
    let axis = ["X", "Y", "Z"][k];
    let mut lo = s.bounds.lower[k];
    let mut hi = s.bounds.upper[k];
    let left = all.lower[k].min(lo);
    let right = all.upper[k].max(hi);
    let old = (lo, hi);
    let span = right - left;
    ui.push_id(axis, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.;
            ui.add_sized(
                [16., 26.],
                Label::new(bold(axis, 13.).color(if s.active { TEAL } else { NAVY })),
            );
            let width = if left.abs().max(right.abs()) >= 1000. {
                89.
            } else {
                68.
            };
            if let Some(v) = range(ui, lo, hi, false, left, right, width) {
                lo = v
            }
            let w = (ui.available_width() - width - 6.).max(20.);
            let (r, resp) = ui.allocate_exact_size(vec2(w, 27.), Sense::click_and_drag());
            let track = r.shrink2(vec2(7., 0.));
            if span > 0. && track.width() >= 6. {
                let vpos = |v: f64| {
                    pos2(
                        track.left() + track.width() * ((v - left) / span) as f32,
                        r.center().y,
                    )
                };
                let clip = |x: f32| {
                    ((left + span * ((x - track.left()) / track.width()) as f64) * 1000.).round()
                        / 1000.
                };
                if let Some(pt) = resp.interact_pointer_pos() {
                    if resp.clicked() || resp.dragged() {
                        let start = ui.input(|i| i.pointer.press_origin()).unwrap_or(pt);
                        let first = || start.x <= (vpos(lo).x + vpos(hi).x) * 0.5;
                        let key = resp.id.with("griff");
                        let low = if resp.clicked() {
                            first()
                        } else {
                            ui.data_mut(|d| {
                                if resp.drag_started() {
                                    d.insert_temp(key, first())
                                }
                                d.get_temp::<bool>(key).unwrap_or_else(first)
                            })
                        };
                        if low {
                            lo = clip(pt.x).clamp(left, (hi - 0.005).max(left))
                        } else {
                            hi = clip(pt.x).clamp((lo + 0.005).min(right), right)
                        }
                    }
                }
                let paint = ui.painter();
                let color = if s.active || resp.hovered() || resp.dragged() {
                    TEAL
                } else {
                    NAVY
                };
                paint.line_segment(
                    [track.left_center(), track.right_center()],
                    Stroke::new(3_f32, EDGE),
                );
                paint.line_segment([vpos(lo), vpos(hi)], Stroke::new(3_f32, color));
                for anchor in [lo, hi] {
                    paint.circle(vpos(anchor), 5., WHITE, Stroke::new(1.7_f32, color));
                }
                resp.on_hover_cursor(CursorIcon::ResizeHorizontal)
                    .on_hover_text(format!("{axis} · {:.3} m sichtbar", hi - lo));
            }
            if let Some(v) = range(ui, hi, lo, true, left, right, width) {
                hi = v
            }
        });
    });
    if (lo, hi) != old {
        s.active = true;
        s.bounds.lower[k] = lo;
        s.bounds.upper[k] = hi;
    }
}
impl Slice {
    pub fn modified(&self) -> bool {
        self.active || self.off.is_some() || !self.edges || !self.lighting
    }
    pub fn apply(&mut self, p: &Plan, v: &mut Visual) {
        if self.active {
            let origin = super::super::fokus::origin(p.current(), &p.book);
            for (i, d) in [origin.x, origin.y, 0.].into_iter().enumerate() {
                v.lo[i] = (self.bounds.lower[i] - d) as f32;
                v.hi[i] = (self.bounds.upper[i] - d) as f32;
            }
            v.lo[3] = 1.;
        }
        if let Some(q) = &self.off {
            if q.key == p.book.identity.key(&format!("item/{}", q.id)) {
                v.keys[1] = q.id;
                v.keys[2] = if q.faint { 2 } else { 1 };
            } else {
                self.off = None
            }
        }
        v.keys[3] = u32::from(self.edges) + 2 * u32::from(self.lighting);
    }
    /// BIM-48: Ausgeblendetes Bauteil, dessen Dreiecke keine Kennung tragen. Die
    /// Szene muss sie weglassen, auch bei blasser Darstellung.
    pub fn freies_bauteil(&self, p: &Plan) -> Option<u32> {
        let q = self.off.as_ref()?;
        crate::raum::wandform::frei_gezeichnet(p, q.id).then_some(q.id)
    }
    pub fn shade(&mut self, p: &Plan, faint: bool) {
        if let Some(item) = p.sel.and_then(|id| find(p.current(), id)) {
            let id = item.id;
            self.off = Some(Reference {
                id,
                name: format!("{} #{id}", name(item.kind)),
                key: p.book.identity.key(&format!("item/{id}")),
                faint,
            })
        }
    }
    pub fn level(&mut self, p: &Plan) {
        if let Some(h) = &p.book.house {
            let i = h.active;
            let z = h.z(i) + p.bau.gap.max(0.) as f64 * i as f64;
            self.bounds.lower[2] = z - 0.01;
            self.bounds.upper[2] = z + h.levels[i].clear.min(1.35);
            if let Some(q) = &self.whole {
                self.bounds.limit(q)
            }
            self.active = true
        }
    }
    fn around(&mut self, p: &Plan) {
        let Some(q) = p.sel.and_then(|i| find(p.current(), i)) else {
            return;
        };
        let z = p.book.house.as_ref().map_or(0., |h| {
            h.z(h.active) + p.bau.gap.max(0.) as f64 * h.active as f64
        });
        let base = q.sill + z;
        let gap = 0.30 + q.thick * 0.5;
        self.bounds = Limits {
            lower: [q.a.x.min(q.b.x) - gap, q.a.y.min(q.b.y) - gap, base - 0.15],
            upper: [
                q.a.x.max(q.b.x) + gap,
                q.a.y.max(q.b.y) + gap,
                base + q.height + 0.15,
            ],
        };
        if let Some(s) = &self.whole {
            self.bounds.limit(s)
        }
        self.active = true
    }
    fn panel(&mut self, ui: &mut Ui, p: &Plan, all: Limits) {
        let chosen = p
            .sel
            .and_then(|id| find(p.current(), id))
            .filter(|q| matches!(q.kind, Kind::Wall | Kind::Door | Kind::Window));
        ui.spacing_mut().item_spacing = vec2(5., 5.);
        ui.spacing_mut().interact_size.y = 26.;
        ui.horizontal_wrapped(|ui| {
            for (on, label) in [(false, "Grenzen"), (true, "Sichtbarkeit")] {
                let selected = on == self.display;
                if ui
                    .add(
                        Button::new(bold(label, 12.).color(if selected { TEAL } else { NAVY }))
                            .stroke(Stroke::NONE)
                            .fill(if selected { SOFT } else { WHITE })
                            .corner_radius(9),
                    )
                    .clicked()
                {
                    self.display = on;
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .button(bold("Alles zurück", 11.))
                    .on_hover_text("Alle Grenzen, Sichtbarkeit und Licht zurücksetzen")
                    .clicked()
                {
                    self.active = false;
                    self.off = None;
                    self.edges = true;
                    self.lighting = true;
                    self.bounds = all.clone();
                }
            });
        });
        if !self.display {
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut self.active, bold("Aktiv", 12.));
                if ui
                    .button("Gesamt")
                    .on_hover_text("Box um das ganze Modell legen")
                    .clicked()
                {
                    self.bounds = all.clone();
                    self.active = true
                }
                if ui
                    .add_enabled(p.book.house.is_some(), Button::new("Geschoss"))
                    .on_hover_text("Aktives Geschoss bei 1,35 m schneiden")
                    .clicked()
                {
                    self.bounds = all.clone();
                    self.level(p)
                }
                if ui
                    .add_enabled(chosen.is_some(), Button::new("Auswahl"))
                    .on_hover_text("Den gewählten Einbau mit Rand zeigen")
                    .clicked()
                {
                    self.around(p)
                }
            });
            ui.label(txt(if p.bau.gap > 0. {
                "In m · mit Geschossabstand"
            } else {
                "Von und bis · Projektachsen in m"
            }));
            for k in 0..3 {
                axis_ui(ui, self, k, &all)
            }
            return;
        }
        ui.separator();
        if let Some(x) = chosen {
            ui.label(bold(format!("{} #{}", name(x.kind), x.id), 14.));
            ui.horizontal_wrapped(|ui| {
                if ui.button("Ausblenden").clicked() {
                    self.shade(p, false)
                }
                if ui
                    .button("Transparent")
                    .on_hover_text("Bauteil sichtbar lassen und dahinter wählen")
                    .clicked()
                {
                    self.shade(p, true)
                }
            });
        } else if self.off.is_none() {
            ui.label(txt("Wand, Tür oder Fenster im Modell wählen."));
        }
        if let Some(x) = &self.off {
            let label = if x.faint {
                "transparent"
            } else {
                "ausgeblendet"
            };
            ui.label(bold(format!("{} · {label}", x.name), 12.).color(TEAL));
            ui.horizontal(|ui| {
                ui.label(txt("Klick wählt dahinter."));
                if ui.button("Wieder zeigen").clicked() {
                    self.off = None
                }
            });
        }
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut self.edges, "Kanten");
            ui.checkbox(&mut self.lighting, "Schattierung");
        });
    }
}
impl Viewport {
    pub(crate) fn reset_section(&mut self) {
        self.slice = Default::default();
        self.cancel_click()
    }
    pub(in crate::raum) fn bounds(&self, p: &Plan) -> Option<Limits> {
        let display = &self.scene.as_ref()?.fast.camera_points;
        let origin = super::super::fokus::origin(p.current(), &p.book);
        let mut ext = Limits {
            lower: [f64::INFINITY; 3],
            upper: [f64::NEG_INFINITY; 3],
        };
        for &(point, _, _) in &display.markers {
            for (k, value) in [
                origin.x + point.0 as f64,
                origin.y + point.1 as f64,
                point.2 as f64,
            ]
            .into_iter()
            .enumerate()
            {
                ext.lower[k] = ext.lower[k].min(value);
                ext.upper[k] = ext.upper[k].max(value)
            }
        }
        ext.padded()
    }
    pub(crate) fn section_tools(&mut self, ui: &mut Ui, p: &Plan, area: Rect) {
        if !self.gpu_active() || self.partial || area.width() < 182. || area.height() < 160. {
            return;
        }
        let on = self.slice.modified();
        let headline = if on && !self.slice.active {
            "Sicht · geändert"
        } else if on {
            "Schnittbox · aktiv"
        } else {
            "Schnittbox"
        };
        let width = if on { 147. } else { 112. };
        let rect = Rect::from_min_size(
            area.right_bottom() - vec2(width + 14., 48.),
            vec2(width, 34.),
        );
        let button = Button::new(bold(headline, 12.).color(if on {
            WHITE
        } else if self.slice.open {
            TEAL
        } else {
            NAVY
        }))
        .corner_radius(9)
        .fill(if on {
            TEAL
        } else if self.slice.open {
            SOFT
        } else {
            WHITE
        })
        .stroke(Stroke::new(1_f32, if on { TEAL } else { EDGE }));
        if ui
            .put(rect, button)
            .on_hover_text("Sichtbereich einstellen und Bauteile ausblenden")
            .clicked()
        {
            self.slice.open = !self.slice.open
        }
        if !self.slice.open {
            return;
        }
        if self.slice.whole.is_none() || self.slice.epoch != self.epoch {
            let Some(all) = self.bounds(p) else { return };
            if !self.slice.active {
                self.slice.bounds = all.clone();
            }
            self.slice.whole = Some(all);
            self.slice.epoch = self.epoch;
        }
        let Some(all) = self.slice.whole.clone() else {
            return;
        };
        let mut open = true;
        let desired = (area.width() - 40.).clamp(264., 292.);
        let h = (area.height() - 113.)
            .max(155.)
            .min(ui.ctx().screen_rect().height() - 110.);
        let pos = area.left_top() + vec2(14., 58.);
        let before = (
            self.slice.active,
            self.slice.bounds.clone(),
            self.slice.lighting,
            self.slice.edges,
            self.slice.off.as_ref().map(|x| (x.id, x.faint)),
        );
        Window::new("Schnittbox")
            .fade_in(false)
            .fade_out(false)
            .frame(
                Frame::window(&ui.ctx().style())
                    .fill(WHITE)
                    .stroke(Stroke::new(1_f32, EDGE))
                    .inner_margin(10.),
            )
            .id(Id::new("plan/schnittbox"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_pos(pos)
            .default_size(vec2(desired, h.min(185.)))
            .show(ui.ctx(), |ui| {
                ui.set_width(desired);
                ScrollArea::vertical()
                    .auto_shrink([false, true])
                    .max_height(h)
                    .show(ui, |ui| self.slice.panel(ui, p, all));
            });
        self.slice.open = open;
        if before
            != (
                self.slice.active,
                self.slice.bounds.clone(),
                self.slice.lighting,
                self.slice.edges,
                self.slice.off.as_ref().map(|x| (x.id, x.faint)),
            )
        {
            self.cancel_click();
            ui.ctx().request_repaint();
        }
    }
}
