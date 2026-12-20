//! Tiefenkarte und Nachbarbilder am selben ausgewählten Aufnahmepunkt.
use super::super::oberflaeche::{gradient, Surface};
use super::*;
use crate::aufmass::bildmass::ResultSet;
use aufmasskern::dichte::{Cell, Gap, Settings};
use egui::{ColorImage, Pos2, Rect, Sense, Stroke, TextureOptions, Vec2};
use std::collections::BTreeMap;

const NIGHT: Color32 = Color32::from_rgb(16, 27, 44);
const WHITE: Color32 = Color32::WHITE;
const MINT: Color32 = Color32::from_rgb(101, 245, 222);
const AMBER: Color32 = Color32::from_rgb(253, 187, 86);
#[derive(Default, Clone, Copy, PartialEq)]
enum Layer {
    Photo,
    #[default]
    Depth,
    Check,
    Inside,
    Holes,
}
#[derive(Default)]
pub(super) struct Heat {
    pivot: usize,
    step: usize,
    pub data: Option<Arc<Surface>>,
    selected: Option<usize>,
    neighbor: Option<usize>,
    mode: Layer,
    action_measures: bool,
    texture: Option<(Layer, TextureHandle)>,
    zoom: f32,
    offset: Vec2,
}
fn de(v: f64, k: usize) -> String {
    format!("{v:.k$}").replace('.', ",")
}
fn size(v: f64, stat: &ResultSet) -> String {
    if let Some(k) = stat.scale {
        format!("{} m", de(v * k, 3))
    } else {
        format!("{} rel.", de(v, 3))
    }
}
fn muted(ui: &mut Ui, msg: impl Into<String>) {
    ui.label(txt(msg.into()).size(12.).color(SUB));
}
fn ring(p: &egui::Painter, at: Pos2, r: f32, color: Color32) {
    p.circle_stroke(at, r, Stroke::new(4.0f32, NIGHT));
    p.circle_stroke(at, r, Stroke::new(2.0f32, color));
    p.circle_filled(at, 1.3, color);
}
fn gap_color(v: Gap) -> [u8; 3] {
    match v {
        Gap::Ambiguous | Gap::Edge | Gap::Hidden => [248, 156, 56],
        Gap::Parallax | Gap::Views | Gap::Isolated => [190, 122, 222],
        Gap::Border | Gap::Contrast | Gap::Match => [66, 104, 144],
    }
}
impl Heat {
    pub(super) fn initial(s: &Selection) -> Self {
        let record = s.depth.as_ref().and_then(|r| r.surface.as_ref());
        Self {
            pivot: record
                .map(|v| v.pivot)
                .unwrap_or_else(|| s.indices().len().saturating_sub(1) / 2),
            step: record.map(|v| v.step).unwrap_or(4),
            zoom: 1.,
            ..Default::default()
        }
    }
    pub(super) fn install(&mut self, v: Arc<Surface>) {
        let keep = self
            .data
            .as_ref()
            .is_some_and(|f| Arc::ptr_eq(&f.map, &v.map));
        self.mode = if v.check.is_some() {
            Layer::Check
        } else {
            Layer::Depth
        };
        if !keep || !self.selected.is_some_and(|i| v.supported(i)) {
            self.selected = v.first();
        }
        self.pivot = v.record.pivot;
        self.step = v.record.step;
        self.texture = None;
        self.neighbor = None;
        self.data = Some(v)
    }
    fn reset_view(&mut self) {
        self.neighbor = None;
        self.zoom = 1.;
        self.offset = Vec2::ZERO
    }
    pub(super) fn show_neighbor(&mut self) {
        if let (Some(i), Some(data)) = (self.selected, &self.data) {
            self.neighbor = data
                .check
                .as_ref()
                .and_then(|c| c.other(i))
                .map(|q| q.pivot)
        }
    }
    fn paint_layer(&mut self, ctx: &Context, d: &Surface) -> TextureHandle {
        if let Some((l, t)) = &self.texture {
            if *l == self.mode {
                return t.clone();
            }
        }
        let mut bytes = Vec::with_capacity(d.map.cells.len() * 4);
        for (i, c) in d.map.cells.iter().enumerate() {
            let (rgb, alpha) = match c {
                Cell::Missing(g) if self.mode == Layer::Holes => (gap_color(*g), 158),
                Cell::Point(_) if self.mode == Layer::Holes => ([92, 228, 206], 212),
                Cell::Point(h) if self.mode == Layer::Check && d.supported(i) => {
                    (d.color(h.z), 255)
                }
                Cell::Point(h) if self.mode == Layer::Depth => (d.color(h.z), 248),
                Cell::Point(_) if self.mode == Layer::Inside && d.interior[i] => {
                    ([116, 245, 199], 255)
                }
                _ => ([0, 0, 0], 0),
            };
            bytes.extend_from_slice(&rgb);
            bytes.push(alpha);
        }
        let tex = ctx.load_texture(
            "Tiefenkarte",
            ColorImage::from_rgba_unmultiplied(d.map.grid, &bytes),
            TextureOptions::NEAREST,
        );
        self.texture = Some((self.mode, tex.clone()));
        tex
    }
    fn paint(
        &mut self,
        ui: &mut Ui,
        b: &Batch,
        cache: &mut BTreeMap<usize, TextureHandle>,
        size: Vec2,
        d: Option<&Surface>,
    ) {
        let ids = b.choice.indices();
        let k = self.neighbor.unwrap_or(self.pivot);
        let id = ids[k];
        let q = b.choice.frames[id].quality;
        let photo = ansicht::texture(ui.ctx(), cache, b, id);
        let (at, reply) = ui.allocate_exact_size(size, Sense::click_and_drag());
        let painter = ui.painter_at(at);
        painter.rect_filled(at, 4., NIGHT);
        let fitted = ansicht::fit(at.shrink(2.), &photo);
        if reply.double_clicked() {
            self.reset_view()
        }
        if reply.dragged() {
            self.offset += reply.drag_delta()
        }
        if let Some(pos) = reply.hover_pos() {
            let scroll = ui.input(|s| s.smooth_scroll_delta.y);
            let z = (self.zoom * (scroll * 0.006).exp()).clamp(1., 24.);
            self.offset += (pos - fitted.center() - self.offset) * (1. - z / self.zoom.max(1.));
            self.zoom = z
        }
        self.zoom = self.zoom.max(1.);
        let lim = fitted.size() * (self.zoom - 1.) * 0.5;
        self.offset = self.offset.clamp(-lim, lim);
        let shown =
            Rect::from_center_size(fitted.center() + self.offset, fitted.size() * self.zoom);
        let uv = Rect::from_min_max(Pos2::ZERO, egui::pos2(1., 1.));
        let full = d.is_none() || self.mode == Layer::Photo || self.neighbor.is_some();
        painter.image(
            photo.id(),
            shown,
            uv,
            if full { WHITE } else { Color32::from_gray(132) },
        );
        if let Some(d) = d {
            let m = &d.map;
            if !full {
                let overlay = self.paint_layer(ui.ctx(), d);
                let mut scaled = shown;
                scaled.set_width(shown.width() * (m.grid[0] * self.step) as f32 / q.size[0] as f32);
                scaled
                    .set_height(shown.height() * (m.grid[1] * self.step) as f32 / q.size[1] as f32);
                painter.image(overlay.id(), scaled, uv, WHITE);
            }
            if self.neighbor.is_none() && reply.clicked() && !reply.double_clicked() {
                if let Some(at) = reply.interact_pointer_pos().filter(|v| shown.contains(*v)) {
                    self.selected = m.index([
                        ((at.x - shown.left()) / shown.width()) as f64 * q.size[0] as f64,
                        ((at.y - shown.top()) / shown.height()) as f64 * q.size[1] as f64,
                    ]);
                }
            }
            if let Some(i) = self.selected {
                if let Some(j) = self.neighbor {
                    let cam = b.choice.depth.as_ref().unwrap().model.poses[j];
                    if let Some(pixel) = m.project(i, cam) {
                        let at = ansicht::uv(shown, pixel, q);
                        if let Some(found) = d
                            .check
                            .as_ref()
                            .and_then(|c| c.proof[i].iter().flatten().find(|f| f.pivot == j))
                        {
                            let there = ansicht::uv(shown, found.pixel, q);
                            painter.line_segment([at, there], Stroke::new(1.5f32, AMBER));
                            ring(&painter, there, 4., AMBER);
                        }
                        ring(&painter, at, 9., MINT);
                    }
                } else {
                    ring(
                        &painter,
                        ansicht::uv(shown, m.pixel(i), q),
                        7.,
                        if m.cells[i].hit().is_some() {
                            WHITE
                        } else {
                            AMBER
                        },
                    );
                }
            }
        }
        let label = if self.neighbor.is_some() {
            format!("Gegenbild {}", id + 1)
        } else {
            format!("Bild {}", id + 1)
        };
        let p = at.left_top() + vec2(8., 8.);
        let text = painter.layout_no_wrap(
            format!("{label}   {}×", de(self.zoom as f64, 1)),
            egui::FontId::proportional(12.),
            WHITE,
        );
        painter.rect_filled(
            Rect::from_min_size(p, text.size() + vec2(16., 8.)),
            4.,
            NIGHT.gamma_multiply(0.94),
        );
        painter.galley(p + vec2(8., 4.), text, WHITE);
        reply.on_hover_text_at_pointer(if self.neighbor.is_some(){"Türkis markiert die Projektion, Gelb die zugehörige Rasterstelle. Doppelklick für die Übersicht."}else{"Klick wählt eine Rasterstelle. Mausrad vergrößert, Ziehen verschiebt. Doppelklick für die Übersicht."});
    }
    fn properties(&mut self, ui: &mut Ui, d: &Surface, b: &Batch, stat: &ResultSet) {
        let Some(i) = self.selected else {
            muted(ui, "Eine beliebige Stelle im Bild anklicken.");
            return;
        };
        let m = &d.map;
        let ids = b.choice.indices();
        let [u, v] = m.pixel(i);
        ui.label(bold(
            format!("Messort {} · {} / {} px", i + 1, u as usize, v as usize),
            13.,
        ));
        let c = m.cells[i];
        if let Cell::Missing(g) = c {
            ui.label(bold(g.label(), 16.).color(RED));
            muted(
                ui,
                match g {
                    Gap::Border => "Die Stelle näher zur Bildmitte aufnehmen.",
                    Gap::Contrast => "Mehr Oberflächenstruktur oder Kontrollpunkte aufnehmen.",
                    Gap::Views | Gap::Match | Gap::Ambiguous => {
                        "Zusätzliche Blickrichtung mit gleicher Belichtung aufnehmen."
                    }
                    Gap::Hidden | Gap::Isolated | Gap::Edge => {
                        "Von beiden Seiten der Kante aufnehmen. Das Anschlussmaß direkt prüfen."
                    }
                    Gap::Parallax => "Den Aufnahmestandort weiter seitlich versetzen.",
                },
            );
        }
        if let Some(hit) = c.hit() {
            ui.label(bold(format!("Tiefe   {}", size(hit.z, stat)), 17.).color(TEAL)).on_hover_text("Abstand in Blickrichtung der Kamera. Der Abstand zur Kamera entlang des Sichtstrahls kann größer sein.");
            if stat.scale.is_some() && (stat.controls == 0 || stat.controls > stat.within) {
                ui.label(
                    txt(if stat.controls == 0 {
                        "Maßstab noch ohne Kontrollen."
                    } else {
                        "Kontrollmaß außerhalb des Ziels."
                    })
                    .size(12.)
                    .color(RED),
                );
            }
            let (label, color) = if d.interior[i] {
                ("Im Flächeninneren", TEAL)
            } else if d.supported(i) {
                ("Gegenprobe passt · Rand prüfen", INK)
            } else if d.check.is_some() {
                ("Gegenprobe offen", RED)
            } else {
                ("Ohne Gegenprobe", SUB)
            };
            ui.label(bold(label, 13.).color(color));
            let [r, g, b] = d.sample(b, i);
            let rgb = format!("\nRGB   {r} / {g} / {b}");
            muted(
                ui,
                format!(
                    "{} Stützansichten · {} px Versatz\nKorrelation {} · Basis {} px{}",
                    hit.views.count_ones(),
                    de(hit.offset_px as f64, 2),
                    de(hit.ncc as f64, 3),
                    de(hit.span_px as f64, 1),
                    rgb
                ),
            );
            ui.add_space(4.);
            ui.label(bold("Mit Originalen vergleichen", 13.));
            if let Some(check) = &d.check {
                for (j, &k) in check.others.iter().enumerate() {
                    if let Some(q) = check.proof[i][j] {
                        let label = format!(
                            "Bild {}   {} %   ·   {} px",
                            ids[k] + 1,
                            de(q.difference as f64, 2),
                            de(q.distance as f64, 1)
                        );
                        if ui.selectable_label(self.neighbor==Some(k),label).on_hover_text(format!("{} Nachbarpunkte · Differenz der Tiefen und Bildabstand der besten Stütze",q.samples)).clicked(){
                            self.reset_view();self.neighbor=Some(k);
                        }
                    } else {
                        muted(ui, format!("Bild {} · keine Bestätigung", ids[k] + 1));
                    }
                }
            }
            ui.horizontal_wrapped(|ui| {
                for &k in &m.sources {
                    if hit.views & (1 << k) > 0
                        && !d
                            .check
                            .as_ref()
                            .is_some_and(|c| c.proof[i].iter().flatten().any(|q| q.pivot == k))
                        && ui
                            .selectable_label(
                                self.neighbor == Some(k),
                                format!("Bild {}", ids[k] + 1),
                            )
                            .clicked()
                    {
                        self.reset_view();
                        self.neighbor = Some(k)
                    }
                }
            });
            if self.neighbor.is_some() {
                muted(
                    ui,
                    "Türkis zeigt die Projektion, Gelb die bestätigte Nachbarstelle.",
                )
            }
        }
        ui.add_space(5.);
        ui.separator();
        ui.label(bold("Gesamtes Bild", 13.));
        muted(
            ui,
            format!(
                "{} von {} Stellen · {} %",
                d.record.points,
                d.record.total,
                de(100. * d.record.points as f64 / d.record.total as f64, 1)
            ),
        );
        if let Some(n) = d.record.verified {
            muted(
                ui,
                format!("{n} in der Gegenprobe · {} innen", d.record.interior),
            );
        }
        if let Some(k) = stat.scale {
            muted(
                ui,
                format!(
                    "Basis {} m · {} von {} Kontrollen im Ziel",
                    de(k, 4),
                    stat.within,
                    stat.controls
                ),
            );
        } else {
            muted(ui,"Die Tiefe bezieht sich auf den Abstand der ersten beiden Kameras. Ein Passmaß für Meter ergänzen.")
        }
        if ui.button("Maßstab und Kontrolle").clicked() {
            self.action_measures = true
        }
        ui.add_space(4.);
        ui.label(bold("Fehlende Stellen", 13.));
        for (gap, n) in Gap::ALL.into_iter().zip(m.gaps()) {
            if n > 0 {
                let [a, b, c] = gap_color(gap);
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(Color32::from_rgb(a, b, c), "■");
                    muted(ui, format!("{} · {n}", gap.label()));
                });
            }
        }
    }
    fn legend(&self, ui: &mut Ui, d: Option<&Surface>, stat: &ResultSet) {
        ui.horizontal(|ui| {
            if self.neighbor.is_some() {
                muted(ui, "Türkis · Projektion     Gelb · Rasterpunkt");
            } else if self.mode == Layer::Holes {
                muted(ui, "Orange · Kanten    Lila · Sichten    Blau · Bild");
            } else if self.mode == Layer::Inside {
                muted(ui, "Türkis · Gegenprobe und Nachbarn rundum");
            } else if let Some(d) = d.filter(|_| self.mode != Layer::Photo) {
                muted(ui, size(d.map.range[0], stat));
                let (r, _) = ui.allocate_exact_size(
                    vec2((ui.available_width() - 100.).clamp(54., 172.), 9.),
                    Sense::hover(),
                );
                for i in 0..64 {
                    let [a, b, c] = gradient(i as f64 / 63.);
                    let x = r.left() + r.width() * i as f32 / 64.;
                    ui.painter().rect_filled(
                        Rect::from_min_size(
                            egui::pos2(x, r.top()),
                            vec2(r.width() / 64. + 0.5, r.height()),
                        ),
                        0.,
                        Color32::from_rgb(a, b, c),
                    );
                }
                muted(ui, size(d.map.range[1], stat));
            } else {
                muted(ui, "Mausrad zum Zoomen · Doppelklick für Übersicht");
            }
        });
    }
}
impl Editor {
    pub(super) fn heat_view(&mut self, ui: &mut Ui, w: f32, h: f32) {
        if self.needs_check() {
            ui.label(txt("Die Bildauswahl neu abgleichen oder zurücksetzen."));
            return;
        }
        let Some(b) = self.batch.as_mut() else { return };
        let s = &b.choice;
        let Some(r) = &s.depth else {
            self.page = Page::Depth;
            return;
        };
        let ids = s.indices();
        let state = &mut self.heat;
        if state.pivot >= ids.len() || state.step == 0 {
            *state = Heat::initial(s)
        }
        let previous = (state.pivot, state.step);
        let mut job = None;
        let mut remove = false;
        let compact = w < 760.;
        let mut settings = Settings {
            pivot: state.pivot,
            step: state.step,
        };
        ui.horizontal(|ui| {
            if ui.button("Zur Raumtiefe").clicked() {
                self.page = Page::Depth;
            }
            egui::ComboBox::from_id_salt("BildortTiefen")
                .selected_text(format!("Bild {}", ids[state.pivot] + 1))
                .width(78.)
                .show_ui(ui, |ui| {
                    for (k, i) in ids.iter().enumerate() {
                        ui.selectable_value(&mut state.pivot, k, format!("Bild {}", i + 1));
                    }
                });
            egui::ComboBox::from_id_salt("Bildraster")
                .selected_text(format!("{} px", state.step))
                .width(63.)
                .show_ui(ui, |ui| {
                    for n in [8, 4, 2] {
                        ui.selectable_value(&mut state.step, n, format!("Raster {n} px"));
                    }
                });
            settings = Settings {
                pivot: state.pivot,
                step: state.step,
            };
            if previous != (state.pivot, state.step) {
                state.reset_view();
                state.texture = None
            }
            if !compact {
                ui.label(txt("Flächen").color(TEAL).strong());
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let active = state
                    .data
                    .as_ref()
                    .filter(|v| v.record.settings() == settings);
                let stored = r.surface.as_ref().filter(|v| v.settings() == settings);
                if stored.is_some()
                    && ui
                        .button("Lösen")
                        .on_hover_text(
                            "Karte aus dem Entwurf lösen. Die Kamerabahn bleibt erhalten.",
                        )
                        .clicked()
                {
                    remove = true
                }
                if let Some(record) = active {
                    if record.check.is_none() {
                        if button(ui, 121., "Gegenprobe", true).clicked() {
                            job = Some(Work::Dense(b.clone(), settings, true, Some(record.clone())))
                        }
                    } else if !compact {
                        ui.label(txt("Gegenprobe vorhanden").size(13.).color(TEAL));
                    }
                } else if button(
                    ui,
                    if compact { 137. } else { 170. },
                    if stored.is_some() {
                        "Nachrechnen"
                    } else {
                        "Tiefen berechnen"
                    },
                    true,
                )
                .clicked()
                {
                    job = Some(Work::Dense(
                        b.clone(),
                        settings,
                        stored.is_some_and(|v| v.verified.is_some()),
                        None,
                    ))
                }
            });
        });
        let data = state
            .data
            .clone()
            .filter(|v| v.record.settings() == settings);
        let stat = &self.station.results;
        let side = if compact {
            (w * 0.39).clamp(196., 268.)
        } else {
            (w * 0.32).clamp(260., 350.)
        };
        let main = w - side - ui.spacing().item_spacing.x;
        let body = (h - 39.).max(122.);
        ui.horizontal_top(|ui|{
            ui.allocate_ui_with_layout(vec2(main,body),Layout::top_down(Align::Min),|ui|{
                ui.set_width(main);
                if let Some(d)=&data{
                    ui.horizontal(|ui|{
                        ui.spacing_mut().item_spacing.x=if compact{1.}else{5.};
                        if state.neighbor.is_some(){
                            if ui.button("Zum Ausgangsbild").clicked(){state.reset_view()}
                            ui.label(txt(format!("Bild {}",ids[state.pivot]+1)).size(12.).color(TEAL));
                        }else{
                            for(mode,name,short)in [(Layer::Photo,"Original","Foto"),(Layer::Depth,"Tiefe","Tiefe"),(Layer::Check,"Gegenprobe","Probe"),(Layer::Inside,"Innen","Innen"),(Layer::Holes,"Lücken","Lücken")]{
                                if d.check.is_none()&&matches!(mode,Layer::Check|Layer::Inside){continue}
                                ui.selectable_value(&mut state.mode,mode,txt(if compact{short}else{name}).size(if compact{12.}else{14.})).on_hover_text(match mode{
                                    Layer::Photo=>"Unverändertes Arbeitsbild der Kamera",
                                    Layer::Depth=>"Alle Tiefentreffer mit mindestens zwei Stützansichten",
                                    Layer::Check=>"Passende Nachbarpunkte in einer weiteren Tiefenkarte",
                                    Layer::Inside=>"Zusätzliche geometrische Stützung rundum und keine nahe Farbkante",
                                    Layer::Holes=>"Grund für die fehlende Tiefe am gewählten Punkt",
                                });
                            }
                        }
                    });
                }
                let height=(body-if data.is_some(){59.}else{29.}).max(68.);
                state.paint(ui,b,&mut self.texture,vec2(main,height),data.as_deref());
                state.legend(ui,data.as_deref(),stat);
            });
            ui.allocate_ui_with_layout(vec2(side,body),Layout::top_down(Align::Min),|ui|{
                ui.set_width(side);
                ScrollArea::vertical().id_salt("BefundTiefen").max_height(body).show(ui,|ui|{
                    if let Some(d)=&data{state.properties(ui,d,b,stat)}
                    else{
                        ui.label(bold("Tiefe aus mehreren Bildern",16.));
                        let [a,b]=s.frames[ids[state.pivot]].quality.size.map(|n|n as usize/settings.step);
                        muted(ui,format!("{a} × {b} Stellen · {} Messorte",a*b));
                        ui.add_space(6.);
                        if let Some(saved)=&r.surface{
                            ui.label(bold("Letzter Rechenstand",14.));
                            muted(ui,saved.label(s));
                            if saved.settings()==settings{
                                muted(ui,"Die Karte wird aus den lokalen Bildern nachgerechnet und mit dem gespeicherten Ergebnis verglichen.");
                            }else{
                                muted(ui,"Eine neue Karte ersetzt die bisherige beim Übernehmen.");
                                if ui.button("Zu diesen Werten").clicked(){state.pivot=saved.pivot;state.step=saved.step;state.reset_view();state.texture=None;}
                            }
                        }else{
                            ui.label(txt("Ein Ausgangsbild und den Abstand der Rasterpunkte wählen. Die Suche vergleicht dieselbe Stelle aus mehreren Richtungen.").size(14.));
                            ui.add_space(5.);
                            muted(ui,"Die Gegenprobe berechnet zwei weitere Karten. Widersprüche und Lücken bleiben sichtbar.");
                        }
                        ui.add_space(6.);
                        muted(ui,"Die Tiefenkarte ist ein Arbeitsstand. Für reale Maße sind getrennte Kontrollstrecken nötig.");
                    }
                });
            });
        });
        if remove {
            b.choice.depth.as_mut().unwrap().surface = None;
            *state = Heat::initial(&b.choice);
            self.dirty = true;
            self.notify(false,"Die Karte wurde aus dem Entwurf gelöst. Die Aufnahmen und die Kamerabahn bleiben erhalten.");
            return;
        }
        if std::mem::take(&mut state.action_measures) {
            self.page = Page::Measures;
        }
        if let Some(w) = job {
            self.start(ui.ctx(), w)
        }
    }
}
