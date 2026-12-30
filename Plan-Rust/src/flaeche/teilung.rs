//! Arbeitsflächen desselben Modells mit unabhängigen Kameras.
use super::*;
use crate::{querschnitt::Axis, treppe::Stair};
mod decke;
mod raster;
mod fokus;
mod lauf;
mod wand;
mod anschluss;
mod innenfenster;

#[derive(Default)]
pub(crate) struct Panes {
    pub(crate) enabled: bool,
    pub(crate) gespiegelt: bool,
    pub(crate) getauscht: bool,
    horizontal: bool,
    einzeln: Option<bool>,
    fokus: fokus::Fokus,
    fraction: f32,
    grid: raster::GridMode,
    column: f32,
    row: f32,
    pub(crate) fitted: Option<(Pt, f32)>,
    ref_fit: Option<(Pt, f32)>,
    ref_size: Vec2,
    second_active: bool,
    other: Option<usize>,
    model: bool,
    camera: Option<(Pt, f32)>,
    synced: bool,
    tool: Option<LineTool>,
    picked: Option<Stair>,
    clearance: f64,
    slab: Option<decke::Draft>,
}
#[derive(Clone, Copy)]
enum LineTool {
    Section(Option<Pt>),
    Stair(Option<Pt>),
}
impl Panes {
    pub(crate) fn anordnung(&self) -> ([f32;3],bool) {
        ([self.fraction,self.column,self.row], self.enabled && self.grid == raster::GridMode::PlanSectionModel)
    }
    pub(crate) fn teile_setzen(&mut self, werte:[f32;3]){
        [self.fraction,self.column,self.row]=werte.map(|x| if (0.05..=0.95).contains(&x){x}else{0.});
        self.einzeln=None;
    }
    pub(crate) fn alle_zeigen(&mut self){ self.einzeln=Some(false); }
    pub(crate) fn maximieren(&mut self, modell:bool) {
        self.einzeln=Some(true);
        self.fokus=if modell {fokus::Fokus::Modell}else{fokus::Fokus::Plan};
    }
    #[cfg(test)]
    pub(crate) fn reference_camera(&self) -> Option<(Pt, f32)> {
        self.camera
    }
    pub(crate) fn clear_stair(&mut self) { self.picked = None; }
    pub(crate) fn picked_stair(&self) -> Option<&Stair> {
        self.picked.as_ref()
    }
    pub(crate) fn cancel_tool(&mut self) {
        self.tool = None;
        self.picked = None;
        self.slab = None;
    }
    pub(crate) fn placing(&self) -> bool {
        self.tool.is_some()
    }
    pub(crate) fn section_visible(&self) -> bool {
        self.enabled && (self.grid.active() || (!self.model && self.other.is_none()))
    }
    pub(crate) fn model_visible(&self) -> bool {
        self.enabled && (self.model || self.grid.model())
    }
    fn rects(&mut self, ui: &mut Ui, r: Rect) -> [Rect; 2] {
        let [a,b] = Self::divide(ui, r, self.horizontal, &mut self.fraction, "Modellteiler");
        if self.second_active != self.getauscht { [b,a] } else { [a,b] }
    }
    fn divide(ui: &mut Ui, r: Rect, horizontal: bool, fraction: &mut f32, id: &str) -> [Rect; 2] {
        let across = !horizontal;
        let length = if across { r.width() } else { r.height() };
        let low = if across { r.left() } else { r.top() };
        if (*fraction) == 0. {
            *fraction = 0.5
        }
        let min = (if across { 195. } else { 125. } / length.max(1.)).min(0.47);
        let at = low + length * (*fraction).clamp(min, 1. - min);
        let mut a = r;
        let mut b = r;
        let mut bar = r;
        if across {
            a.max.x = at - 4.;
            b.min.x = at + 4.;
            bar.min.x = a.max.x;
            bar.max.x = b.min.x;
        } else {
            a.max.y = at - 4.;
            b.min.y = at + 4.;
            bar.min.y = a.max.y;
            bar.max.y = b.min.y;
        }
        let grip = ui
            .interact(bar, ui.id().with(id), Sense::click_and_drag())
            .on_hover_cursor(if across {
                CursorIcon::ResizeHorizontal
            } else {
                CursorIcon::ResizeVertical
            });
        if grip.double_clicked() {
            *fraction = 0.5
        } else if grip.dragged() {
            if let Some(pos) = grip.interact_pointer_pos() {
                let v = if across { pos.x } else { pos.y };
                *fraction = ((v - low) / length.max(1.)).clamp(min, 1. - min);
            }
        }
        ui.painter().rect_filled(bar, 0., EDGE);
        ui.painter().rect_filled(
            Rect::from_center_size(
                bar.center(),
                if across { vec2(3., 36.) } else { vec2(36., 3.) },
            ),
            2.,
            if grip.hovered() || grip.dragged() {
                TEAL
            } else {
                SUB
            },
        );
        [a,b]
    }
}
impl Plan {
    pub(crate) fn single_plan(&mut self) {
        self.section.compare = None;
        self.section.panes.enabled = false;
        self.section.panes.grid = Default::default();
        self.section.panes.clear_plate();
        self.section.panes.tool = None;
        self.workspace.plan_rect = None;
        self.fit = true;
    }
    pub(crate) fn compare_view(&mut self) {
        self.split_view(None, true);
        self.section.panes.grid = raster::GridMode::Compare;
    }
    pub(crate) fn split_view(&mut self, level: Option<usize>, horizontal: bool) {
        self.section.compare = None;
        let panes = &mut self.section.panes;
        panes.enabled = true;
        panes.einzeln=None;
        panes.fokus=Default::default();
        panes.grid = Default::default();
        panes.clear_plate();
        panes.model = false;
        panes.horizontal = horizontal;
        panes.other = level;
        panes.camera = None;
        panes.second_active = false;
        panes.tool = None;
        self.workspace.plan_rect = None;
        self.fit = true;
        self.section.fit();
        self.section.show_line = true;
    }
    pub(crate) fn split_section(&mut self) {
        if self.section.panes.section_visible() && !self.perspective {
            self.single_plan();
        } else {
            self.perspective = false;
            self.split_view(None, self.section.panes.horizontal);
        }
    }
    pub(crate) fn pane_menu(&mut self, ui: &mut Ui) {
        ui.menu_button("Teilen", |ui| {
            if self.section.panes.enabled && ui.button("Ansicht maximieren …").clicked(){
                self.section.panes.einzeln=Some(true);
                ui.close_menu();
            }
            let other = self.book.house.as_ref().and_then(|h| {
                (h.levels.len() > 1).then(|| {
                    if h.active + 1 < h.levels.len() {
                        h.active + 1
                    } else {
                        h.active - 1
                    }
                })
            });
            for (name, horizontal) in [("Nebeneinander", false), ("Übereinander", true)] {
                if ui.button(name).clicked() {
                    let view = if self.section.panes.enabled {
                        self.section.panes.other
                    } else {
                        other
                    };
                    let model = self.section.panes.model;
                    self.split_view(view, horizontal);
                    self.section.panes.model = model;
                    ui.close_menu();
                }
            }
            if ui.button("Grundriss + 3D").clicked() {
                self.split_view(None, self.section.panes.horizontal);
                self.section.panes.model = true;
                ui.close_menu();
            }
            self.grid_menu(ui, other);
            let mut daten = self.daten_sichtbar(ui.ctx());
            if ui.checkbox(&mut daten, "Modellwerte und Vergleich").changed() {
                self.rahmen.cae.daten = Some(daten);
            }
            ui.checkbox(&mut self.rahmen.cae.detail, "Öffnungsdetail");
            if self.section.panes.enabled && ui.button("Eine Fläche").clicked() {
                self.single_plan();
                ui.close_menu();
            }
        });
    }
    fn activate_floor(&mut self, ix: usize, hit: Option<u32>) {
        if self.anchor.is_some() || self.drag.is_some() || self.section.panes.placing() {
            self.note("Zeichenvorgang mit Esc beenden.", false);
            return;
        }
        let old = self.book.index();
        let camera = (self.center, self.scale);
        if ix != old && self.switch_floor(ix) {
            let panes = &mut self.section.panes;
            panes.other = Some(old);
            std::mem::swap(&mut panes.fitted, &mut panes.ref_fit);
            panes.second_active = !panes.second_active;
            if let Some((c, s)) = panes.camera.replace(camera) {
                self.center = c;
                self.scale = s;
                self.fit = false;
            }
            self.workspace.plan_rect = None;
            self.select(hit);
        }
    }
    fn reference_plan(&mut self, ui: &mut Ui, ix: usize) {
        let Some(h) = &self.book.house else { return };
        if ix >= h.levels.len() {
            return;
        }
        let doc = h.doc(&self.doc, ix);
        let r = ui.available_rect_before_wrap();
        #[cfg(test)]
        ui.ctx().data_mut(|d| d.insert_temp(Id::new("Vergleichsfläche"),r));
        let resp = ui.interact(r, ui.id().with("Vergleich"), Sense::click_and_drag());
        let panes = &mut self.section.panes;
        let synced = panes.synced;
        if !synced && panes.ref_size != r.size() && panes.camera == panes.ref_fit {
            panes.camera = None;
        }
        panes.ref_size = r.size();
        if synced {
            self.section.panes.camera = Some((self.center, self.scale));
        }
        let fitting = self.section.panes.camera.is_none();
        let camera = self.section.panes.camera.get_or_insert_with(|| {
            let (c, w, d) = bounds(doc, &h.levels[ix].plate.outline);
            (
                c,
                ((r.width() - 48.) / w)
                    .min((r.height() - 48.) / d)
                    .clamp(0.0005, 650.),
            )
        });
        if fitting { self.section.panes.ref_fit = Some(*camera); }
        if resp.dragged() {
            camera.0 = camera.0 - point(resp.drag_delta() / camera.1);
        }
        if let Some(pos) = resp.hover_pos() {
            let wheel = ui.input(|i| i.smooth_scroll_delta.y);
            let old = camera.1;
            camera.1 = (old * (wheel * 0.0045).exp()).clamp(0.0005, 5000.);
            camera.0 = camera.0 + point((pos - r.center()) * (1. / old - 1. / camera.1));
        }
        if synced && *camera != (self.center, self.scale) {
            (self.center, self.scale) = *camera;
            ui.ctx().request_repaint();
        }
        let scale = camera.1;
        let o = r.center() - vec(camera.0) * scale;
        let pen = ui.painter_at(r);
        paper(&pen, r, o, scale, self.grid);
        let ring = &h.levels[ix].plate.outline;
        if ring.len() >= 3 {
            pen.add(Shape::closed_line(
                ring.iter().map(|&v| o + vec(v) * scale).collect(),
                Stroke::new(1_f32, EDGE),
            ));
        }
        let hit = resp
            .hover_pos()
            .and_then(|pos| kern::hit(doc, point((pos - o) / scale), 6. / scale as f64));
        if self.live.listening() {
            if let Some(pos)=resp.hover_pos() {self.live.sample_plan_reference(&self.book,doc,ix,hit,self.sel,point((pos-o)/scale));}
        }
        planbild::draw_inner(&pen, doc, Some(&self.book), o, scale, None, &[], hit);
        self.furniture_marks(&pen, ix, o, scale);
        for stair in &h.stairs {
            if stair.lower == ix || stair.lower + 1 == ix {
                crate::treppen_ui::draw_stair(&pen, o, scale, stair, stair.lower != ix, self.section.panes.picked_stair() == Some(stair));
            }
        }
        if let Some(a) = self.book.section.filter(|_| self.section.show_line) {
            crate::schnittplan::overlay(&pen, r, o + vec(a.a) * scale, o + vec(a.b) * scale);
        }
        if resp
            .on_hover_text("Klick zum Bearbeiten · Ziehen verschiebt")
            .clicked()
        {
            self.activate_floor(ix, hit)
        }
    }
    pub(crate) fn drawing_area(&mut self, ui: &mut Ui) {
        let r = ui.available_rect_before_wrap();
        // UX-06: Wartet ein Vorschlag, bleibt die reine Schnittansicht neben
        // dem Grundriss stehen und zeigt Vorher und Nachher. 3D, zweites
        // Geschoss und Raster schließen wie bisher.
        let panes = &self.section.panes;
        let nur_schnitt = !panes.model && panes.other.is_none() && !panes.grid.active();
        if !self.section.panes.enabled
            || self.perspective
            || (self.proposal.is_some() && !nur_schnitt)
            || r.width() < 230.
            || r.height() < 160.
        {
            self.canvas(ui);
            return;
        }
        if self.section.panes.grid == raster::GridMode::Compare && self.comparison_axis().is_none() {
            self.section.compare = None;
            self.section.panes.grid = Default::default();
        }
        let active = self.book.index();
        if self.section.panes.other.is_some_and(|ix| {
            ix == active
                || self
                    .book
                    .house
                    .as_ref()
                    .is_none_or(|h| ix >= h.levels.len())
        }) {
            self.section.panes.other = self
                .book
                .house
                .as_ref()
                .and_then(|h| (0..h.levels.len()).find(|&i| i != active));
            self.section.panes.camera = None;
        }
        if self.section.panes.other.is_none() && self.section.panes.grid.needs_floor() {
            self.section.panes.grid = Default::default();
        }
        if self.einzeln(ui,r){return;}
        let (plans, extra) = self.section.panes.columns(ui, r);
        let [main, other] = self.section.panes.rects(ui, plans);
        let mut field = |id: usize, rect: Rect| {
            let mut u = ui.new_child(
                UiBuilder::new()
                    .id_salt(("Modellfläche", id))
                    .max_rect(rect)
                    .layout(Layout::top_down(Align::Min)),
            );
            u.set_clip_rect(rect.intersect(ui.clip_rect()));
            u
        };
        let mut a = field(0, main);
        let mut b = field(1, other);
        a.painter().rect_filled(main, 0., WHITE);
        b.painter().rect_filled(other, 0., WHITE);
        a.horizontal(|u| {
            u.set_height(30.);
            u.add_space(6.);
            u.label(bold(self.book.level_name(active), 13.).color(TEAL));
            if self.section.panes.section_visible()
                && u.button("Schnittlinie")
                    .on_hover_text("Zwei Punkte im Grundriss setzen")
                    .clicked()
            {
                self.tool(Tool::Select);
                self.section.panes.tool = Some(LineTool::Section(None));
            }
            if self.section.panes.section_visible() {
                self.section_library(u);
                self.connection_sections(u);
                if matches!(self.book.section_links.get(""),Some(crate::querschnitt::Link::Missing)) {
                    u.colored_label(RED,"Bezug fehlt");
                }
            }
        });
        a.painter().line_segment(
            [main.left_top(), main.right_top()],
            Stroke::new(3_f32, TEAL),
        );
        b.horizontal(|u| {
            u.set_height(30.);
            u.add_space(5.);
            let mut selected = (self.section.panes.model, self.section.panes.other);
            let name = if selected.0 {
                "3D".to_owned()
            } else {
                selected
                    .1
                    .map_or_else(|| "Schnitt A–A".to_owned(), |ix| self.book.level_name(ix))
            };
            ComboBox::from_id_salt("Bezugsansicht")
                .width(94.)
                .selected_text(name)
                .show_ui(u, |u| {
                    if !self.section.panes.grid.needs_floor() {
                        u.selectable_value(&mut selected, (false, None), "Schnitt A–A");
                    }
                    if !self.section.panes.grid.active() {
                        u.selectable_value(&mut selected, (true, None), "3D");
                    }
                    if let Some(h) = self.book.house.as_ref().filter(|_| !self.section.panes.grid.single_floor()) {
                        for i in (0..h.levels.len()).rev().filter(|&i| i != active) {
                            u.selectable_value(&mut selected, (false, Some(i)), h.name(i));
                        }
                    }
                });
            if selected != (self.section.panes.model, self.section.panes.other) {
                self.section.panes.tool = None;
                self.section.panes.clear_plate();
                self.section.panes.model = selected.0;
                self.section.panes.other = selected.1;
                self.section.panes.camera = None;
                self.section.fit();
                self.section.show_line = true;
            }
            if selected.1.is_some() && u.available_width() > 152. {
                u.toggle_value(&mut self.section.panes.synced, "Koppeln")
                    .on_hover_text("Mittelpunkt und Maßstab beider Grundrisse verbinden");
            }
            if u.small_button("Fit").on_hover_text("Einpassen").clicked() {
                if selected.1.is_some() && self.section.panes.synced {
                    self.fit = true;
                }
                if selected.0 {
                    self.view.home()
                }
                self.section.panes.camera = None;
                self.section.fit()
            }
            if selected == (false, None) && self.section.panes.section_visible()
                && u.available_width() > 97.
                && u.button("Vollbild").clicked()
            {
                self.open_section()
            }
            if u.small_button("×")
                .on_hover_text("Fläche schließen")
                .clicked()
            {
                self.single_plan()
            }
        });
        self.canvas(&mut a);
        if self.section.panes.model {
            let rect = b.available_rect_before_wrap();
            self.model(&mut b, rect, true);
        } else if let Some(ix) = self.section.panes.other {
            self.reference_plan(&mut b, ix)
        } else {
            let p = self.shared_profile();
            self.section_canvas(&mut b, &p)
        }
        if self.section.panes.enabled {
            if let Some(rect) = extra { self.extra_views(ui, rect); }
        }
        ui.advance_cursor_after_rect(r);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stair_model_and_section_cache() {
        let mut p = Plan::new(&Context::default());
        p.sample_house();
        p.tool(Tool::Select);
        let initial = p.book.clone();
        let flight = Stair::sample();
        // Zweipunktplatzierung im Schnittbereich, unabhängig vom Treppenwerkzeug.
        p.section.panes.tool = Some(LineTool::Stair(None));
        p.accept_model_point(p.section.panes.tool.unwrap(), flight.start);
        p.accept_model_point(p.section.panes.tool.unwrap(), flight.end);
        let stair = p.book.house.as_ref().unwrap().stair(0).unwrap().clone();
        assert_eq!(stair.start, flight.start);
        assert!(p.book.house.as_ref().unwrap().cut_area(1) > 0.);
        assert!(!p.st.open);
        p.set_axis(stair.line());
        let profile = p.shared_profile();
        assert!(std::sync::Arc::ptr_eq(&profile, &p.shared_profile()));
        let start = std::time::Instant::now();
        let drawing = p.section_drawing(&profile);
        let cold = start.elapsed();
        assert!(!drawing.0.marks.is_empty());
        let start = std::time::Instant::now();
        for _ in 0..1000 {
            assert!(std::sync::Arc::ptr_eq(
                &drawing,
                &p.section_drawing(&profile)
            ));
        }
        println!(
            "Schnitt kalt {cold:?}, 1000 Cache-Zugriffe {:?}",
            start.elapsed()
        );
        let mut invalid = stair.clone();
        invalid.width = 5.;
        assert!(p.update_flight(Some(&stair), Some(invalid)).is_err());
        assert!(std::sync::Arc::ptr_eq(
            &drawing,
            &p.section_drawing(&profile)
        ));
        p.update_flight(Some(&stair), None).unwrap();
        assert_eq!(p.book.house.as_ref().unwrap().cut_area(1), 0.);
        let after = p.shared_profile();
        assert!(!std::sync::Arc::ptr_eq(&after, &profile));
        assert!(!std::sync::Arc::ptr_eq(
            &drawing,
            &p.section_drawing(&after)
        ));
        p.history(false);
        assert_eq!(p.book.house.as_ref().unwrap().stair(0), Some(&stair));
        p.history(false);
        p.history(false);
        assert_eq!(p.book, initial);
    }
}

// Nur Ansichtszustand. Laufende Zeichenaufträge, Zwischenspeicher und
// Entwürfe dürfen beim Laden eines Arbeitsplatzes nie wieder anlaufen.
#[derive(Clone,serde::Serialize,serde::Deserialize)]
pub(crate) struct Aufteilung {
    enabled:bool, horizontal:bool, einzeln:Option<bool>, fokus:fokus::Fokus,
    grid:raster::GridMode, second_active:bool, other:Option<usize>, model:bool,
    camera:Option<(Pt,f32)>, synced:bool, gespiegelt:bool,getauscht:bool,
    vergleich:Option<(String,f32,[f32;2])>,
}
impl Plan {
    pub(crate) fn aufteilung(&self)->Aufteilung{
        let p=&self.section.panes;
        Aufteilung{
            enabled:p.enabled,horizontal:p.horizontal,einzeln:p.einzeln,fokus:p.fokus,
            grid:p.grid,second_active:p.second_active,other:p.other,model:p.model,
            camera:p.camera,synced:p.synced,gespiegelt:p.gespiegelt,getauscht:p.getauscht,
            vergleich:self.section.compare.as_ref().map(|v|(v.name.clone(),v.state.zoom,v.state.pan.into())),
        }
    }
    pub(crate) fn aufteilen(&mut self,a:Aufteilung){
        self.section.compare=None;
        self.workspace.plan_rect=None;
        let p=&mut self.section.panes;
        p.enabled=a.enabled;
        p.horizontal=a.horizontal;
        p.einzeln=a.einzeln;
        p.fokus=a.fokus;
        p.grid=a.grid;
        p.other=a.other.filter(|&ix|self.book.house.as_ref().is_some_and(|h|ix<h.levels.len() && ix!=h.active));
        p.second_active=a.second_active && p.other.is_some();
        p.model=a.model;
        p.camera=a.camera.filter(|(_,s)|*s>0. && p.other.is_some());
        p.fitted=None;
        p.ref_fit=None;
        p.synced=a.synced;
        p.gespiegelt=a.gespiegelt;
        p.getauscht=a.getauscht;
        if p.grid==raster::GridMode::Compare {
            if let Some((name,zoom,pan))=a.vergleich.filter(|(n,_,_)|self.book.section_lines.contains_key(n)){
                let mut state=Box::<crate::querschnitt::Section>::default();
                state.zoom=zoom.max(0.01);
                state.pan=pan.into();
                self.section.compare=Some(crate::querschnitt::Comparison{name,state});
            }else{
                p.grid=raster::GridMode::PlanSectionModel;
                p.einzeln=None;
            }
        }
        if p.other.is_none() && p.grid.needs_floor(){
            p.grid=raster::GridMode::PlanSectionModel;
            p.einzeln=None;
        }
    }
}
