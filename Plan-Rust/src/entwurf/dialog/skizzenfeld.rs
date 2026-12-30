//! Handskizze im Entwurfsstudio. Änderungen bleiben bis zur Bestätigung lokal.
use super::super::{
    linien::{self, dist, project},
    skizze::Sketch,
};
use super::*;
use egui::{Color32, Pos2, Rect, Sense};
use std::sync::Arc;
mod ausschnitt;
mod masse;
mod probe;
type State = (Sketch, Option<Arc<Photo>>);
#[derive(Default, Copy, Clone, PartialEq)]
enum Tool {
    #[default]
    Pen,
    Corner,
    Move,
    Split,
    Remove,
    Wall,
    Door,
    Window,
    Measure,
    Kontrolle,
    Crop,
    Label,
}
#[derive(Default)]
pub(super) struct Pad {
    state: State,
    past: Vec<State>,
    future: Vec<State>,
    texture: Option<egui::TextureHandle>,
    tool: Tool,
    pending: Vec<XY>,
    drag: Option<XY>,
    stroke: Vec<XY>,
    hidden: bool,
    ratio: f64,
    use_ratio: bool,
    selected: Option<usize>,
    preview: Option<Proposal>,
    spatial: bool,
    original: Option<Arc<Photo>>,
    initialized: bool,
    wishes: String,
    horizontal: bool,
    blatt: ausschnitt::Ausschnitt,
}
impl Pad {
    pub(super) fn geschoss(&self, b: &Book) -> String {
        let ix = if self.initialized {
            self.state.0.level
        } else {
            b.index()
        };
        if ix >= b.house.as_ref().map_or(1, |h| h.levels.len()) {
            "Neues Geschoss".into()
        } else {
            b.level_name(ix).to_owned()
        }
    }

    fn erkennen(&mut self) -> R<()> {
        let img = &self.state.1.as_ref().ok_or("Zuerst das Bild laden.")?.gray;
        let found = linien::detect(img, self.state.0.room)?;
        self.state.0.lines = found;
        self.state.0.stroke.clear();
        self.state.0.labels.clear();
        self.selected = None;
        self.reset_tool(Tool::Move);
        Ok(())
    }

    fn uebernehmen(&mut self, p: &mut Plan) -> R<()> {
        let built = self.preview.as_ref().ok_or("Entwurf zuerst prüfen.")?;
        if built.epoch != p.revision.epoch() {
            self.preview = None;
            return Err("Modell geändert. Vorschau erneut prüfen.".into());
        }
        p.floor_change_ready()?;
        p.commit_identified(built.doc.clone(), built.book.clone(), false)?;
        p.select(None);
        p.fit = true;
        p.note(
            "Handskizze übernommen · Strg+Z nimmt den Schritt zurück.",
            false,
        );
        self.preview = None;
        Ok(())
    }

    fn reset_tool(&mut self, tool: Tool) {
        self.blatt.werkzeug();
        self.pending.clear();
        self.stroke.clear();
        self.drag = None;
        self.tool = tool;
    }
    fn record(&mut self, before: State) {
        if self.past.len() >= 40 {
            self.past.remove(0);
        }
        self.past.push(before);
        self.future.clear();
        self.preview = None;
    }
    fn history(&mut self, redo: bool) {
        let (from, to) = if redo {
            (&mut self.future, &mut self.past)
        } else {
            (&mut self.past, &mut self.future)
        };
        if let Some(s) = from.pop() {
            if !same(&s.1, &self.state.1) {
                self.blatt = Default::default();
            }
            to.push(std::mem::replace(&mut self.state, s));
            self.texture = None;
            self.preview = None;
            self.selected = None;
        }
        self.reset_tool(Tool::Move);
    }
    fn source(&mut self, img: Option<Arc<Photo>>, ix: usize) {
        self.blatt = Default::default();
        self.state = (
            Sketch {
                level: ix,
                room: self.state.0.room,
                ..Default::default()
            },
            img,
        );
        self.texture = None;
        self.selected = None;
        self.hidden = false;
        self.reset_tool(if self.state.1.is_some() {
            Tool::Corner
        } else {
            Tool::Pen
        });
    }
    fn size(&self) -> XY {
        self.state.1.as_ref().map_or([1200., 900.], |g| {
            [g.gray.width() as f64, g.gray.height() as f64]
        })
    }
    fn cut(&mut self) -> R<()> {
        use crate::papierplan::{Entzerrung, Format, Grau};
        let corners: [XY; 4] = self
            .pending
            .clone()
            .try_into()
            .map_err(|_| "Vier Ecken setzen.")?;
        let img = &self.state.1.as_ref().ok_or("Bild laden.")?.gray;
        let g = Grau::aus(
            img.width() as usize,
            img.height() as usize,
            img.as_raw().clone(),
        )?;
        let fmt = if self.use_ratio {
            Format::Eigen(self.ratio)
        } else {
            Format::WieImBild
        };
        let e = Entzerrung::neu(corners.map(point), fmt)?;
        let out = e.raster(&g, 1.)?;
        let photo = Photo::load(&out.png()?)?;
        self.source(Some(Arc::new(photo)), self.state.0.level);
        Ok(())
    }
    pub(super) fn controls(
        &mut self,
        ui: &mut Ui,
        p: &mut Plan,
        plot: &mut Option<Plot>,
    ) -> R<bool> {
        if !self.initialized {
            self.state.0.level = p.book.index();
            self.initialized = true;
        }
        let before = self.state.clone();
        let epoch = p.revision.epoch();
        let result = self.fields(ui, p, plot);
        if p.revision.epoch() == epoch
            && (self.state.0 != before.0 || !same(&before.1, &self.state.1))
        {
            self.record(before);
        }
        result
    }
    fn fields(&mut self, ui: &mut Ui, p: &mut Plan, plot: &mut Option<Plot>) -> R<bool> {
        ui.label(bold("Handskizze", 18.));
        if let Some(built) = &self.preview {
            let ix = self.state.0.level;
            let plan = built
                .book
                .house
                .as_ref()
                .map_or(&built.doc, |h| h.doc(&built.doc, ix));
            let old = p
                .book
                .house
                .as_ref()
                .filter(|h| ix < h.levels.len())
                .map_or(&p.doc, |h| h.doc(&p.doc, ix));
            let new = |w: &&Item| !old.items.iter().any(|o| o.id == w.id);
            ui.label(format!(
                "{} · {} Räume",
                built.book.level_name(ix),
                crate::raeume::erkennen(plan).len()
            ));
            ui.label(format!(
                "Neu · {} Wände und {} Öffnungen",
                plan.items
                    .iter()
                    .filter(new)
                    .filter(|w| w.kind == Kind::Wall)
                    .count(),
                plan.items
                    .iter()
                    .filter(new)
                    .filter(|w| w.kind.is_opening())
                    .count()
            ));
            ui.label("Die vorhandenen Bauteile bleiben erhalten. Maße, Fenster und Türen vor der Übernahme prüfen.");
            if self.state.0.assumed {
                ui.colored_label(RED, "Maßstab angenommen");
            }
            if let (Ok(Some(k)), Ok(f)) = (self.state.0.abgleich(), self.state.0.scale()) {
                ui.label(k.hinweis(f));
            }
            if self.state.1.is_some() {
                ui.label("Der sichtbare Bildausschnitt wird lokal im Projekt gespeichert.");
            }
            ui.checkbox(&mut self.spatial, "3D-Vorschau");
            let done = primary(ui, "Ins Modell übernehmen");
            let more = self.original.is_some()
                && ui.button("Übernehmen und nächsten Plan wählen").clicked();
            if done || more {
                self.uebernehmen(p)?;
                if more {
                    let ix = p.book.house.as_ref().map_or(1, |h| h.levels.len());
                    self.source(self.original.clone(), ix);
                    self.past.clear();
                    self.future.clear();
                    self.preview = None;
                    self.spatial = false;
                    *plot = None;
                    self.reset_tool(Tool::Crop);
                    return Ok(false);
                }
                return Ok(true);
            }
            if ui.button("Weiterzeichnen").clicked() {
                self.preview = None;
                self.spatial = false;
            }
            return Ok(false);
        }
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.state.0.room, false, "Gebäude");
            ui.selectable_value(&mut self.state.0.room, true, "Einzelraum");
        });
        let levels = p.book.house.as_ref().map_or(1, |h| h.levels.len());
        egui::ComboBox::from_id_salt("skizze_geschoss")
            .selected_text(if self.state.0.level == levels {
                "Neues Geschoss".into()
            } else {
                p.book.level_name(self.state.0.level)
            })
            .show_ui(ui, |ui| {
                for ix in 0..levels {
                    ui.selectable_value(&mut self.state.0.level, ix, p.book.level_name(ix));
                }
                if !p.doc.items.is_empty() {
                    ui.selectable_value(&mut self.state.0.level, levels, "Neues Geschoss darüber");
                }
            });
        if self.state.0.level != p.book.index() {
            ui.small("Die aktive Ansicht bleibt beim Übernehmen auf dem bisherigen Geschoss.");
        }
        if !self.state.0.locked {
            if ui.button("Foto oder Zeichnung laden …").clicked() {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("Bild", &["jpg", "jpeg", "png"])
                    .pick_file()
                {
                    let g = Arc::new(Photo::load(&quelle::read(&path, 20 * 1024 * 1024)?)?);
                    self.original = Some(g.clone());
                    self.source(Some(g), self.state.0.level);
                }
            }
            if self.state.1.is_some() {
                if ui.button("Ausschnitt und Ausrichtung").clicked() {
                    self.reset_tool(Tool::Crop);
                }
                if self.tool == Tool::Crop {
                    ui.label("Vier Ecken des Ausschnitts ab oben links im Uhrzeigersinn setzen. Die erste Seite wird waagerecht.");
                    ui.checkbox(&mut self.use_ratio, "Seitenverhältnis vorgeben");
                    if self.use_ratio {
                        number(ui, "Breite / Höhe", &mut self.ratio, 0.2..=5.);
                    } else {
                        ui.small("Das Seitenverhältnis wird aus dem Foto geschätzt.");
                    }
                    if ui
                        .add_enabled(
                            self.pending.len() == 4,
                            egui::Button::new("Entzerren und zuschneiden"),
                        )
                        .clicked()
                    {
                        self.cut()?
                    }
                    if ui.button("Punkte neu setzen").clicked() {
                        self.pending.clear();
                    }
                }
                if ui.button("Ganzes Blatt wieder anzeigen").clicked() {
                    self.source(self.original.clone(), self.state.0.level);
                }
                if !self.state.0.lines.ring.is_empty()
                    && ui.button("Umriss neu nachziehen").clicked()
                {
                    self.state.0.lines = Default::default();
                    self.state.0.stroke.clear();
                    self.state.0.labels.clear();
                    self.reset_tool(Tool::Corner);
                }
                if ui.button("Wände vorschlagen").clicked() {
                    self.erkennen()?;
                }
            }
        }
        ui.separator();
        self.masse(ui);
        let sketch = &mut self.state.0;
        ui.checkbox(
            &mut sketch.locked,
            "Außenkontur und ihre Öffnungen fixieren",
        );
        if sketch.locked
            && matches!(
                self.tool,
                Tool::Corner
                    | Tool::Pen
                    | Tool::Split
                    | Tool::Measure
                    | Tool::Kontrolle
                    | Tool::Crop
            )
        {
            self.tool = Tool::Wall;
            self.pending.clear();
        }
        if sketch.locked
            && !sketch.room
            && sketch.lines.inside.is_empty()
            && sketch.labels.is_empty()
        {
            ui.label("Innen aufteilen");
            ui.small("Nur Raumnamen, zum Beispiel Küche, Wohnen, Bad. Gleich breite Abschnitte als Vorschlag. Bestehende Öffnungen bleiben erhalten.");
            ui.text_edit_singleline(&mut self.wishes);
            ui.checkbox(&mut self.horizontal, "Von oben nach unten");
            if ui.button("Aufteilung vorschlagen").clicked() {
                let brief = varianten::Brief::parse(&self.wishes)?;
                if brief
                    .rooms
                    .iter()
                    .any(|r| r.area.is_some() || r.side.is_some() || r.near.is_some())
                {
                    return Err("Für die einfache Aufteilung nur die Raumnamen nennen.".into());
                }
                let (walls, labels) = crate::textentwurf::skizze::aufteilen(
                    &sketch.lines.ring,
                    brief.rooms.len(),
                    !self.horizontal,
                )?;
                let mut next = sketch.clone();
                next.lines.inside = walls;
                next.labels = labels
                    .into_iter()
                    .zip(brief.rooms.into_iter().map(|r| r.name))
                    .collect();
                next.prepare(p, None, plot.as_ref())?;
                *sketch = next;
            }
        }
        if !sketch.lines.cuts.is_empty() {
            ui.separator();
            let count = sketch.lines.cuts.len();
            let i = self.selected.unwrap_or(0).min(count - 1);
            let mut choice = i;
            egui::ComboBox::from_id_salt("skizze_loch")
                .selected_text(format!("Öffnung {} von {count}", i + 1))
                .show_ui(ui, |ui| {
                    for (j, (host, _, _, window)) in sketch.lines.cuts.iter().enumerate() {
                        ui.selectable_value(
                            &mut choice,
                            j,
                            format!(
                                "{} · {} an Wand {}",
                                j + 1,
                                if *window { "Fenster" } else { "Tür" },
                                host + 1
                            ),
                        );
                    }
                });
            self.selected = Some(choice);
            let mass: Vec<_> = sketch
                .lines
                .edges()
                .map(|e| sketch.wandmass(e).ok())
                .collect();
            let n = sketch.lines.ring.len();
            let max = n + sketch.lines.inside.len();
            let (host, t, w, window) = &mut sketch.lines.cuts[choice];
            let mut remove = false;
            if !sketch.locked || *host >= n {
                ui.horizontal(|ui| {
                    ui.selectable_value(window, false, "Tür");
                    ui.selectable_value(window, true, "Fenster");
                });
                let mut h = *host + 1;
                ui.add(
                    egui::DragValue::new(&mut h)
                        .range(if sketch.locked { n + 1 } else { 1 }..=max)
                        .prefix("Wand "),
                );
                *host = h - 1;
                ui.add(egui::Slider::new(t, 0.0..=1.).text("Mitte"));
                if let Some(&Some(s)) = mass.get(*host) {
                    let mut width = *w * s;
                    if number(ui, "Breite in m", &mut width, 0.3..=8.) {
                        *w = width / s;
                    }
                }
                remove = ui.button("Öffnung entfernen").clicked();
            }
            if remove {
                sketch.lines.cuts.remove(choice);
                self.selected = None;
            }
        }
        for (_, name) in &mut sketch.labels {
            ui.text_edit_singleline(name);
        }
        ui.collapsing("Annahmen und Lage", |ui| {
            number(ui, "Wandhöhe in m", &mut sketch.height, 2.5..=5.);
            number(ui, "Umriss in m", &mut sketch.widths[0], 0.06..=0.8);
            number(ui, "Innen in m", &mut sketch.widths[1], 0.06..=0.8);
            ui.small("Im Haus gilt die vorhandene Geschosshöhe. Standardhöhen für Türen und Fenster prüfen.");
            ui.add_enabled_ui(!sketch.locked, |ui| {
                number(ui, "Drehung in °", &mut sketch.angle, -360.0..=360.);
                number(ui, "Ecke 1 · X in m", &mut sketch.shift[0], -1000.0..=1000.);
                number(ui, "Ecke 1 · Y in m", &mut sketch.shift[1], -1000.0..=1000.);
                let first = sketch.lines.edges().next();
                if let Some([dx,dy]) = first.and_then(|e|sketch.vektor(e).ok()) {
                    let doc = p.book.house.as_ref().filter(|h| sketch.level < h.levels.len())
                        .map_or(&p.doc, |h| h.doc(&p.doc, sketch.level));
                    if sketch.level < levels && !doc.items.is_empty() {
                        ui.label("Wand 1 an Bestand ausrichten");
                        egui::ScrollArea::vertical().max_height(150.).show(ui, |ui| {
                            for w in doc.items.iter().filter(|w| w.kind == Kind::Wall) {
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(format!("Wand {}", w.id));
                                    for (title,x,y) in [("ab Anfang",w.a,w.b),("ab Ende",w.b,w.a)] {
                                        if ui.button(title).clicked(){
                                            let direction = (y.y-x.y).atan2(y.x-x.x);
                                            sketch.angle = (direction-dy.atan2(dx)).to_degrees();
                                            sketch.shift = [x.x,x.y];
                                        }
                                    }
                                });
                            }
                        });
                    }
                }
            });
        });
        if p.book.site.is_empty() {
            if ui.button("Grundstück aus GeoJSON …").clicked() {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("Lokale Meter", &["json", "geojson"])
                    .pick_file()
                {
                    *plot = Some(Plot::parse(&quelle::read(&path, 1024 * 1024)?, true)?);
                }
            }
            if plot.is_some() && ui.button("Grundstück lösen").clicked() {
                *plot = None;
            }
        }
        ui.small(format!("Annahmen · Wände {:.0}/{:.0} cm, Höhe {:.2} m. Nummerierte Achsen und Öffnungen prüfen.",sketch.widths[0]*100.,sketch.widths[1]*100.,sketch.height));
        if primary(ui, "Entwurf prüfen") {
            if matches!(self.tool, Tool::Measure | Tool::Kontrolle) && !self.pending.is_empty() {
                return Err("Zweiten Messpunkt setzen oder die Eingabe abbrechen.".into());
            }
            self.preview = Some(sketch.prepare(p, self.state.1.as_deref(), plot.as_ref())?);
            self.spatial = false;
        }
        Ok(false)
    }

    pub(super) fn canvas(
        &mut self,
        ui: &mut Ui,
        p: &Plan,
        view: &mut Viewport,
        plot: Option<&Plot>,
    ) -> R<()> {
        if let Some(model) = &self.preview {
            if self.spatial {
                view.orbit(ui, model);
                return Ok(());
            }
        }
        let live = self.preview.is_none();
        if live {
            view.pick(None);
            // Auch ohne Fensterauswahl kann die Geometrie geändert worden sein.
            view.piece = None;
        }
        if live {
            ui.horizontal_wrapped(|ui| {
                let locked = self.state.0.locked;
                for (tool, name) in [
                    (Tool::Pen, "Freihand"),
                    (Tool::Corner, "Ecken"),
                    (Tool::Move, "Verschieben"),
                    (Tool::Split, "Teilen"),
                    (Tool::Wall, "Innenwand"),
                    (Tool::Door, "Tür"),
                    (Tool::Window, "Fenster"),
                    (Tool::Label, "Raum"),
                    (Tool::Remove, "Entfernen"),
                ] {
                    if locked && matches!(tool, Tool::Pen | Tool::Corner | Tool::Split) {
                        continue;
                    }
                    if ui.selectable_label(self.tool == tool, name).clicked() {
                        self.reset_tool(tool);
                    }
                }
                if ui
                    .add_enabled(!self.past.is_empty(), egui::Button::new("Zurück"))
                    .clicked()
                {
                    self.history(false);
                }
                if ui
                    .add_enabled(!self.future.is_empty(), egui::Button::new("Wiederholen"))
                    .clicked()
                {
                    self.history(true);
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            if self.state.1.is_some() || !self.state.0.stroke.is_empty() {
                ui.checkbox(&mut self.hidden, "Skizze ausblenden");
            }
            self.blatt.leiste(ui);
            if live && self.blatt.zeichnen() {
                ui.label(match self.tool {
                    Tool::Pen => "Umriss in einem Zug zeichnen und nahe dem Startpunkt schließen.",
                    Tool::Corner => {
                        "Ecken der Reihe nach setzen. Die letzte Kante schließt automatisch."
                    }
                    Tool::Wall => "Anfang und Ende setzen. Nahe Wände rasten ein.",
                    Tool::Door | Tool::Window => "Beide Laibungen auf derselben Wand anklicken.",
                    Tool::Measure => "Anfang und Ende der bekannten Strecke wählen.",
                    Tool::Kontrolle => "Zwei Punkte für die zweite bekannte Strecke wählen, möglichst quer zum Bezug.",
                    Tool::Crop => "Ausschnitt ab oben links im Uhrzeigersinn markieren.",
                    Tool::Label => "In den Raum klicken, dann rechts benennen.",
                    Tool::Split => "Auf die Außenkante klicken, um eine Ecke einzufügen.",
                    Tool::Move => "Ecke, Wandende, Raumname oder Öffnungsmitte ziehen.",
                    Tool::Remove => "Ecke, Innenwand, Raumname oder Öffnung anklicken.",
                });
            }
            if !self.pending.is_empty() && ui.button("Abbrechen").clicked() {
                self.pending.clear();
            }
        });
        let [w, h] = self.size();
        let size = ui.available_size().max(vec2(1., 1.));
        let (r, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
        let (rect, z) = self.blatt.bild(ui, r, &response, vec2(w as f32, h as f32));
        #[cfg(test)]
        ui.ctx()
            .data_mut(|d| d.insert_temp(egui::Id::new("ENT-03.Zeichenfläche"), rect));
        let pos = |a: XY| rect.min + vec2(a[0] as f32, a[1] as f32) * z;
        let pixel = |a: Pos2| {
            let v = (a - rect.min) / z;
            [(v.x as f64).clamp(0., w), (v.y as f64).clamp(0., h)]
        };
        let painter = ui.painter_at(r);
        painter.rect_filled(rect, 0., WHITE);
        if !self.hidden {
            for pair in self.state.0.stroke.windows(2) {
                painter.line_segment([pos(pair[0]), pos(pair[1])], Stroke::new(1.5_f32, SUB));
            }
            if let Some(img) = &self.state.1 {
                let t = self.texture.get_or_insert_with(|| {
                    ui.ctx().load_texture(
                        "Skizzenausschnitt",
                        egui::ColorImage::from_gray([w as usize, h as usize], img.gray.as_raw()),
                        Default::default(),
                    )
                });
                painter.image(
                    t.id(),
                    rect,
                    Rect::from_min_max(Pos2::ZERO, egui::pos2(1., 1.)),
                    WHITE.gamma_multiply(0.72),
                );
            }
        }
        let tol = 11. / z as f64;
        if live && self.blatt.zeichnen() {
            if let Some(q) = response.interact_pointer_pos() {
                let v = pixel(q);
                if response.clicked() && rect.contains(q) {
                    let before = self.state.clone();
                    self.click(v, tol)?;
                    if before.0 != self.state.0 {
                        self.record(before);
                    }
                }
                if response.drag_started_by(egui::PointerButton::Primary) {
                    let start = pixel(ui.input(|i| i.pointer.press_origin()).unwrap_or(q));
                    self.drag = Some(start);
                    self.stroke = vec![start];
                }
                if response.dragged_by(egui::PointerButton::Primary) && self.drag.is_some() {
                    if self.tool == Tool::Pen {
                        self.stroke.push(v);
                    } else if self.tool == Tool::Move {
                        let start = self.drag.unwrap();
                        let before = self.state.clone();
                        if self.move_to(start, v, tol) {
                            if self.stroke.len() == 1 {
                                self.record(before);
                                self.stroke.push(v);
                            }
                            self.drag = Some(v);
                        }
                    }
                }
            }
            if response.drag_stopped_by(egui::PointerButton::Primary) {
                if self.tool == Tool::Pen && self.stroke.len() >= 3 {
                    let stroke = std::mem::take(&mut self.stroke);
                    if dist(stroke[0], *stroke.last().unwrap()) > tol * 2.5 {
                        return Err(
                            "Der Stiftzug ist offen. Bis zur ersten Ecke zurückzeichnen.".into(),
                        );
                    }
                    let mut ring = linien::simplify(&stroke, tol * 0.7);
                    if dist(ring[0], *ring.last().unwrap()) < tol * 2.5 {
                        ring.pop();
                    }
                    if !(3..=32).contains(&ring.len()) {
                        return Err("Drei bis 32 Ecken zeichnen.".into());
                    }
                    self.record(self.state.clone());
                    self.state.0.stroke = stroke;
                    self.state.0.lines = linien::Lines {
                        ring,
                        ..Default::default()
                    };
                    self.state.0.labels.clear();
                    self.selected = None;
                    self.reset_tool(Tool::Move);
                }
                self.drag = None;
                self.stroke.clear();
            }
        }
        let s = &self.state.0;
        let label = |p: XY, msg: String, color| {
            let q = pos(p);
            painter.circle_filled(q, 4., color);
            painter.text(
                q + vec2(4., -4.),
                Align2::LEFT_BOTTOM,
                msg,
                FontId::proportional(14.),
                color,
            );
        };
        if let Ok(v) = s.placement() {
            let inv = |a: Pt| pos(v.bildpunkt(a));
            if let Some(site) = plot {
                painter.add(egui::Shape::closed_line(
                    site.ring.iter().copied().map(inv).collect(),
                    Stroke::new(1.5_f32, TEAL),
                ));
            }
            let doc = match &p.book.house {
                Some(h) if s.level < h.levels.len() => Some(h.doc(&p.doc, s.level)),
                None if s.level == 0 => Some(&p.doc),
                _ => None,
            };
            if let Some(d) = doc {
                for i in &d.items {
                    if i.kind == Kind::Wall || i.kind.is_opening() {
                        painter.line_segment(
                            [inv(i.a), inv(i.b)],
                            Stroke::new(if i.kind.is_opening() { 7_f32 } else { 4_f32 }, SUB),
                        );
                    }
                }
            }
        }
        for (i, [a, b]) in s.lines.edges().enumerate() {
            let color = if s.locked && i < s.lines.ring.len() {
                NAVY
            } else {
                TEAL
            };
            painter.line_segment([pos(a), pos(b)], Stroke::new(2_f32, color));
            painter.circle_filled(pos(a), 4., color);
            painter.circle_filled(pos(b), 4., color);
            let m = pos(a).lerp(pos(b), 0.5);
            let length = s
                .wandmass([a, b])
                .map(|scale| format!(" · {:.2} m", scale * dist(a, b)))
                .unwrap_or_default();
            painter.text(
                m,
                Align2::CENTER_BOTTOM,
                format!("{}{length}", i + 1),
                FontId::proportional(13.),
                color,
            );
        }
        // Ein Wandende ohne Anschluss kann Absicht sein. Die konkrete
        // Stelle markieren, ohne die Zeichnung künstlich zu schließen.
        for (i, edge) in s.lines.inside.iter().enumerate() {
            for &q in edge {
                if !s
                    .lines
                    .edges()
                    .enumerate()
                    .any(|(j, e)| j != i + s.lines.ring.len() && dist(project(e, q).0, q) < 0.01)
                {
                    label(q, "Anschluss?".into(), RED);
                }
            }
        }
        if let Some(&first) = s.lines.ring.first() {
            label(first, "1".into(), NAVY);
        }
        for (j, &(i, t, width, window)) in s.lines.cuts.iter().enumerate() {
            if let Some([a, b]) = s.lines.edges().nth(i) {
                let center = pos(a).lerp(pos(b), t as f32);
                let half = (pos(b) - pos(a)).normalized() * (width as f32 * z / 2.);
                let c = if self.selected == Some(j) {
                    RED
                } else {
                    Color32::from_rgb(145, 71, 7)
                };
                painter.line_segment([center - half, center + half], Stroke::new(5_f32, c));
                label(
                    pixel(center),
                    format!("{} · {}?", j + 1, if window { "Fenster" } else { "Tür" }),
                    c,
                );
            }
        }
        for (q, n) in &s.labels {
            label(*q, n.clone(), INK);
        }
        for list in [&self.pending, &s.reference] {
            for (i, &q) in list.iter().enumerate() {
                label(q, (i + 1).to_string(), RED);
            }
            for e in list.windows(2) {
                painter.line_segment([pos(e[0]), pos(e[1])], Stroke::new(1.5_f32, RED));
            }
        }
        let blau = Color32::from_rgb(35, 83, 164);
        for (i, &q) in s.kontrollpunkte.iter().enumerate() {
            label(q, format!("K{}", i + 1), blau);
        }
        for k in s.kontrollpunkte.windows(2) {
            painter.line_segment([pos(k[0]), pos(k[1])], Stroke::new(1.6, blau));
        }
        if self.tool == Tool::Pen {
            for e in self.stroke.windows(2) {
                painter.line_segment([pos(e[0]), pos(e[1])], Stroke::new(2_f32, INK));
            }
        }
        Ok(())
    }

    fn click(&mut self, q: XY, tol: f64) -> R<()> {
        let s = &mut self.state.0;
        let n = s.lines.ring.len();
        let nearest = |p: XY| {
            s.lines
                .edges()
                .enumerate()
                .map(|(i, e)| {
                    let (a, t) = project(e, p);
                    (i, a, t, dist(a, p))
                })
                .filter(|v| v.3 < tol)
                .min_by(|a, b| a.3.total_cmp(&b.3))
        };
        let edge = nearest(q);
        let hit = self.pending.first().and_then(|&a| nearest(a));
        let opening = s.lines.cuts.iter().position(|&(i, t, _, _)| {
            s.lines
                .edges()
                .nth(i)
                .is_some_and(|[a, b]| dist(q, lerp(a, b, t)) < tol)
        });
        match self.tool {
            Tool::Crop => {
                if self.pending.len() < 4 {
                    self.pending.push(q);
                }
            }
            Tool::Measure | Tool::Kontrolle => {
                if s.locked {
                    return Err("Zuerst die Fixierung lösen.".into());
                }
                self.pending.push(q);
                if self.pending.len() == 2 {
                    if self.tool == Tool::Kontrolle {
                        s.kontrollpunkte = std::mem::take(&mut self.pending);
                    } else {
                        s.reference = std::mem::take(&mut self.pending);
                    }
                    s.wahl = None;
                    self.tool = Tool::Move;
                }
            }
            Tool::Corner if !s.locked => {
                if n >= 32 {
                    return Err("Höchstens 32 Ecken setzen.".into());
                }
                if n >= 3 && dist(q, s.lines.ring[0]) < tol {
                    self.tool = Tool::Move;
                    return Ok(());
                }
                if s.lines.cuts.iter().any(|c| c.0 < n) {
                    return Err("Kontur über Teilen oder Verschieben ändern.".into());
                }
                for c in &mut s.lines.cuts {
                    c.0 += 1;
                }
                s.lines.ring.push(q);
            }
            Tool::Label => s.labels.push((q, "Raum".into())),
            Tool::Wall => {
                let v = edge.map_or(q, |x| x.1);
                if let Some(a) = self.pending.pop() {
                    if dist(a, v) > 1. {
                        s.lines.inside.push([a, v]);
                    }
                } else {
                    self.pending.push(v);
                }
            }
            Tool::Door | Tool::Window => {
                let Some((i, v, t, _)) = edge else {
                    return Err("Eine Wand anklicken.".into());
                };
                if s.locked && i < n {
                    return Err("Die Außenkontur ist fixiert.".into());
                }
                if let Some((j, a, u, _)) = hit {
                    if j != i {
                        return Err("Die zweite Laibung auf derselben Wand setzen.".into());
                    }
                    self.pending.clear();
                    self.selected = Some(s.lines.cuts.len());
                    s.lines
                        .cuts
                        .push((i, (t + u) * 0.5, dist(a, v), self.tool == Tool::Window));
                } else {
                    self.pending = vec![q];
                }
            }
            Tool::Move => self.selected = opening,
            Tool::Split if !s.locked => {
                let Some((i, v, t, _)) = edge.filter(|e| e.0 < n) else {
                    return Err("Eine Außenkante wählen.".into());
                };
                let [a, b] = s.lines.edges().nth(i).unwrap();
                if t <= 0.
                    || t >= 1.
                    || s.lines
                        .cuts
                        .iter()
                        .any(|c| c.0 == i && (c.1 - t).abs() * dist(a, b) <= c.2 / 2.)
                {
                    return Err("Einen freien Punkt der Kante wählen.".into());
                }
                for c in &mut s.lines.cuts {
                    if c.0 > i {
                        c.0 += 1;
                    } else if c.0 == i {
                        if c.1 < t {
                            c.1 /= t;
                        } else {
                            c.0 += 1;
                            c.1 = (c.1 - t) / (1. - t);
                        }
                    }
                }
                s.lines.ring.insert(i + 1, v);
            }
            Tool::Remove => {
                if let Some(i) = opening {
                    if !s.locked || s.lines.cuts[i].0 >= n {
                        s.lines.cuts.remove(i);
                        self.selected = None;
                    }
                } else if let Some(i) = s.labels.iter().position(|v| dist(v.0, q) < tol) {
                    s.labels.remove(i);
                } else if let Some((i, _, _, _)) = edge.filter(|e| e.0 >= n) {
                    s.lines.inside.remove(i - n);
                    s.lines.cuts.retain(|c| c.0 != i);
                    for c in &mut s.lines.cuts {
                        if c.0 > i {
                            c.0 -= 1;
                        }
                    }
                } else if !s.locked {
                    if let Some(i) = s.lines.ring.iter().position(|&a| dist(a, q) < tol) {
                        if s.lines
                            .cuts
                            .iter()
                            .any(|c| c.0 == i || c.0 == (i + n - 1) % n)
                        {
                            return Err("Zuerst die angrenzende Öffnung neu zuordnen.".into());
                        }
                        s.lines.ring.remove(i);
                        for c in &mut s.lines.cuts {
                            if c.0 > i {
                                c.0 -= 1;
                            }
                        }
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }
    fn move_to(&mut self, start: XY, q: XY, tol: f64) -> bool {
        let s = &mut self.state.0;
        let n = s.lines.ring.len();
        for (p, _) in &mut s.labels {
            if dist(*p, start) < tol {
                *p = q;
                return true;
            }
        }
        let edges: Vec<_> = s.lines.edges().collect();
        for (i, c) in s.lines.cuts.iter_mut().enumerate() {
            if s.locked && c.0 < n {
                continue;
            }
            if let Some(&[a, b]) = edges.get(c.0) {
                if dist(lerp(a, b, c.1), start) < tol {
                    self.selected = Some(i);
                    c.1 = project([a, b], q).1;
                    return true;
                }
            }
        }
        let source = edges
            .iter()
            .skip(if s.locked { n } else { 0 })
            .flatten()
            .copied()
            .filter(|&p| dist(p, start) < tol)
            .min_by(|&a, &b| dist(a, start).total_cmp(&dist(b, start)));
        let Some(a) = source else { return false };
        let snap = edges
            .iter()
            .filter(|e| !e.contains(&a))
            .map(|&e| project(e, q).0)
            .filter(|&v| dist(q, v) < tol * 0.6)
            .min_by(|&a, &b| dist(q, a).total_cmp(&dist(q, b)))
            .unwrap_or(q);
        for p in s
            .lines
            .ring
            .iter_mut()
            .skip(if s.locked { n } else { 0 })
            .chain(s.lines.inside.iter_mut().flatten())
        {
            if *p == a {
                *p = snap;
            }
        }
        true
    }
}
fn number(ui: &mut Ui, name: &str, x: &mut f64, range: std::ops::RangeInclusive<f64>) -> bool {
    ui.horizontal(|ui| {
        ui.label(name);
        ui.add(
            egui::DragValue::new(x)
                .range(range)
                .speed(0.01)
                .max_decimals(4),
        )
        .changed()
    })
    .inner
}
fn lerp(a: XY, b: XY, t: f64) -> XY {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}
fn same(a: &Option<Arc<Photo>>, b: &Option<Arc<Photo>>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
        (None, None) => true,
        _ => false,
    }
}
