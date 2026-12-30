use super::planung::{self, Space, Use};
use super::*;
use crate::app::{bold, txt, INK, PAPER, RED, SUB, TEAL, WHITE};
use eframe::egui::*;
mod vergleich;
mod versatz;
mod vorbereitung;

#[derive(Default)]
pub(crate) struct Editor {
    preparation: Option<Box<vorbereitung::Preparation>>,
    pub(super) cabinet: schrank::Memory,
    pub(super) kitchen: kueche::Memory,
    pub(crate) freeze: bool,
    recent: Option<(u64, std::time::Instant, Reflow)>,
    pub(super) moves: Vec<(Piece, Piece)>,
    pub open: bool,
    agent: Option<(LayoutJob, LayoutRequest)>,
    panel: Box<Panel>,
}
#[derive(Default)]
struct Panel {
    gallery:Option<Box<assets::Gallery>>,
    workshop: Option<Box<werkstatt::Studio>>,
    workshop_from_model:bool,
    show_stock: bool,
    stock: Option<Box<crate::typen::stoffe::View>>,
    solution: Option<(u64, usize, Reflow)>,
    scope: Option<String>,
    usage: Use,
    search: String,
    selected: Option<String>,
    draft: Option<Piece>,
    drag: Option<(Piece, Pt)>,
    report: String,
    error: bool,
    materials: bool,
    project_only: bool,
    close: bool,
    zoom: f32,
    pan: Vec2,
    width: u16,
    wege: Option<(u64, String)>,
    compare: Option<Box<planung::varianten::Comparison>>,
    pending: Option<LayoutJob>,
}
impl Plan {
    pub(in crate::moebel) fn open_asset_copy(&mut self, f:&Piece,material:Option<&str>,edge:bool)->Result<usize,String>{
        if self.furnishing.open{return Err("Die aktuelle Möbelbearbeitung zuerst abschließen.".into())}
        let mut view=werkstatt::Studio::from_asset(f,self.revision.epoch())?;
        let n=view.prepare(material,edge)?;
        self.open_furniture();
        if !self.furnishing.open{return Err("Werkstatt gerade nicht verfügbar.".into())}
        self.furnishing.panel.workshop=Some(Box::new(view));
        self.furnishing.panel.workshop_from_model=true;
        Ok(n)
    }
    pub(crate) fn asset_demo(&mut self)->Result<(),String>{
        self.furniture_demo()?;
        self.furnishing.panel.gallery=Some(Box::new(assets::Gallery::new(None, self.revision.epoch())));
        Ok(())
    }
    pub(crate) fn open_joinery(&mut self){
        if !self.furnishing.open {self.open_furniture();}
        if !self.furnishing.open {return}
        let level=self.book.identity.part("storey",self.book.index());
        let mut kitchens=self.book.volumes.furniture.iter().filter(|v|v.level==level && v.family==Family::Kitchen);
        let source=kitchens.next().cloned().filter(|_|kitchens.next().is_none());
        self.furnishing.panel.selected=source.as_ref().map(|f|f.id.clone());
        self.furnishing.panel.workshop=Some(Box::new(werkstatt::Studio::new(source,self.revision.epoch())));
    }
    pub(crate) fn furniture_demo(&mut self) -> Result<(), String> {
        self.furniture_case()?;
        let report = self.furnish(None, Use::Auto, false)?;
        self.furnishing.panel.notify(Ok(report));
        Ok(())
    }
    pub(crate) fn open_furniture(&mut self) {
        if self.furnishing.agent.is_some() {
            self.note("Die Laufwege werden gerade verglichen.", false);
            return;
        }
        if self.proposal.is_some() || self.group_active() {
            self.note("Bitte zuerst die laufende Bearbeitung abschließen.", true);
            return;
        }
        self.furnishing.open = true;
        self.furnishing.panel = Box::default();
    }
    pub(crate) fn open_materials(&mut self) {
        if self.furnishing.open {
            return;
        }
        self.open_furniture();
        if self.furnishing.open {
            self.furnishing.panel.materials = true;
            self.furnishing.panel.show_stock = true;
        }
    }
    pub(crate) fn furniture_ui(&mut self, ctx: &Context) {
        let mut panel = std::mem::take(&mut self.furnishing.panel);
        let mut open = self.furnishing.open;
        let size = (ctx.screen_rect().size() - vec2(52., 90.))
            .min(vec2(1420., 890.))
            .max(vec2(630., 360.));
        Window::new("Möbel und Materialien")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .fixed_size(size)
            .show(ctx, |ui| {
                ui.set_width(size.x);
                panel.show(ui, self, size);
            });
        self.furnishing.open = open && !panel.close && self.furnishing.open;
        if self.furnishing.open {
            self.furnishing.panel = panel;
        }
    }
}
impl Panel {
    fn clear(&mut self) {
        self.draft = None;
        self.selected = None;
        self.drag = None
    }
    fn notify(&mut self, result: Result<String, String>) {
        self.error = result.is_err();
        self.report = result.unwrap_or_else(|e| e);
    }
    fn store(&mut self, p: &mut Plan, mut f: Piece, rooms: &[Space]) {
        let mut items = p.book.volumes.furniture.clone();
        let Some(space) = rooms.iter().find(|r| r.contains(f.centre)) else {
            self.notify(Err(
                "Möbel innerhalb eines geschlossenen Raums ablegen.".into()
            ));
            return;
        };
        f.offset = space.info.offset;
        f.automatic = false;
        if let Err(why) = space.check(&f, &p.doc, &p.book, &items, false) {
            if let Some(hit)=space.opening_conflict(&f,&p.doc,&p.book,&items) {
                self.notify(Err(hit.message(false)));
                return;
            }
            self.notify(Err(format!("{} · {why}", f.name())));
            return;
        }
        let id = f.id.clone();
        let message = format!("{} · {} · manuell", space.title(), f.name());
        if let Some(item) = items.iter_mut().find(|o| o.id == id) {
            *item = f
        } else {
            items.push(f)
        }
        let result = p.set_pieces(items);
        if result.is_ok() {
            self.clear();
            self.selected = Some(id)
        }
        self.notify(result.map(|_| message));
    }
    fn show(&mut self, ui: &mut Ui, p: &mut Plan, size: Vec2) {
        if let Some(mut view)=self.gallery.take_if(|_|self.workshop.is_none()){
            match view.show(ui,size,p.revision.epoch()){
                assets::Outcome::Stay=>self.gallery=Some(view),
                assets::Outcome::Workshop=>{
                    match werkstatt::Studio::from_asset(&view.piece,p.revision.epoch()){
                        Ok(work)=>self.workshop=Some(Box::new(work)),
                        Err(e)=>view.message=e,
                    }
                    self.gallery=Some(view);
                }
                assets::Outcome::Back=>{},
                assets::Outcome::Apply(mut f)=>{
                    if p.book.volumes.furniture.iter().any(|o|o.id==f.id){
                        self.store(p,f,&planung::spaces(&p.doc,&p.book));
                        if self.error{view.message=self.report.clone();self.gallery=Some(view);}
                    }else{
                        f.level=p.book.identity.part("storey",p.book.index());
                        self.clear();
                        self.draft=Some(f);
                        self.notify(Ok("Im Grundriss absetzen · R dreht".into()));
                    }
                }
            }
            return
        }
        if let Some(mut view)=self.workshop.take(){
            match view.show(ui,size,p.revision.epoch()){
                werkstatt::Action::Stay=>self.workshop=Some(view),
                werkstatt::Action::Back=>{self.close=self.workshop_from_model;},
                werkstatt::Action::Use(mut f)=>{
                    self.gallery=None;
                    self.workshop_from_model=false;
                    if p.book.volumes.furniture.iter().any(|o|o.id==f.id){
                        self.store(p,f,&planung::spaces(&p.doc,&p.book));
                        if self.error{view.error(self.report.clone());self.workshop=Some(view)}
                    }else{
                        f.level=p.book.identity.part("storey",p.book.index());
                        self.clear();self.draft=Some(f);self.notify(Ok("Im Grundriss absetzen · R dreht".into()))
                    }
                }
            }
            return;
        }
        if std::mem::take(&mut self.show_stock) {
            self.stock = Some(Box::new(crate::typen::stoffe::View::new(p, ui.ctx())));
        }
        if let Some(view) = &mut self.stock {
            if view.show(ui, p, size) {
                self.stock = None;
            }
            return;
        }
        self.poll(p);
        if self.wege.as_ref().is_some_and(|(stand,_)|*stand!=p.revision.epoch()) {
            self.wege=None;
        }
        if let Some((_,bericht))=&self.wege {
            let mut offen=true;
            Window::new("Wege im Gebäude").open(&mut offen).resizable(true).default_width(510.).show(ui.ctx(),|ui|{
                ScrollArea::both().max_height(size.y*0.65).show(ui,|ui|{
                    for zeile in bericht.lines(){ui.label(zeile);}
                });
            });
            if !offen { self.wege=None; }
        }
        let spaces = planung::spaces(&p.doc, &p.book);
        let ix = p.book.index();
        let label = self
            .scope
            .as_ref()
            .and_then(|k| spaces.iter().find(|r| r.key == *k))
            .map(|r| r.title());
        if label.is_none() {
            self.scope = None
        }
        if self.solution.is_some() {
            self.repair_bar(ui, p);
        } else if self.pending.is_some() || self.compare.is_some() {
            self.compare_bar(ui, p);
        } else {
            ui.horizontal_wrapped(|ui| {
                if let Some(h) = &p.book.house {
                    let mut next = ix;
                    ComboBox::from_id_salt("m_level")
                        .width(66.)
                        .selected_text(h.name(ix))
                        .show_ui(ui, |ui| {
                            for j in 0..h.levels.len() {
                                ui.selectable_value(&mut next, j, h.name(j));
                            }
                        });
                    if next != ix && p.switch_floor(next) {
                        *self = Default::default();
                        ui.ctx().request_repaint();
                    }
                }
                ComboBox::from_id_salt("m_room")
                    .width(158.)
                    .selected_text(label.as_deref().unwrap_or("Ganzes Geschoss"))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.scope, None, "Ganzes Geschoss");
                        for r in &spaces {
                            ui.selectable_value(&mut self.scope, Some(r.key.clone()), r.title());
                        }
                    });
                if self.scope.is_some() {
                    ComboBox::from_id_salt("m_use")
                        .width(107.)
                        .selected_text(self.usage.name())
                        .show_ui(ui, |ui| {
                            for u in Use::ALL {
                                ui.selectable_value(&mut self.usage, u, u.name());
                            }
                        });
                }
                if ui
                    .add(
                        Button::new(RichText::new("Automatisch einrichten").color(WHITE))
                            .fill(crate::app::HAUPT),
                    )
                    .on_hover_text("Fehlende Möbel ergänzen. Vorhandenes bleibt stehen.")
                    .clicked()
                {
                    self.clear();
                    self.notify(p.furnish(self.scope.as_deref(), self.usage, false));
                }
                if self.scope.is_none() && p.book.house.as_ref().is_some_and(|h|h.levels.len()>1)
                    && ui.button("Alle Geschosse").on_hover_text("Fehlende Möbel nach Raumbuch ergänzen. Treppen und Laufwege freihalten.").clicked(){
                    self.clear();
                    self.notify(p.furnish_house(false));
                }
                if ui
                    .button("Varianten")
                    .on_hover_text("Laufwege und Bewegungsfläche vergleichen")
                    .clicked()
                {
                    self.clear();
                    self.calculate(p, ui.ctx());
                }
                for (redo, name, enabled) in [
                    (false, "Zurück", !p.back.is_empty()),
                    (true, "Wiederholen", !p.future.is_empty()),
                ] {
                    if ui.add_enabled(enabled, Button::new(name)).clicked() {
                        p.history(redo);
                        self.clear();
                        self.report.clear();
                    }
                }
                if let Some(key)=self.scope.as_deref() {
                    if self.width==0 {self.width=60}
                    ui.add(DragValue::new(&mut self.width).range(30..=300).suffix(" cm"));
                    if ui.button("Gebäudewege prüfen").on_hover_text("Vom gewählten Raum durch Türen und über Treppen zu allen Räumen").clicked(){
                        let bericht=planung::wege::pruefen(&p.doc,&p.book,key,self.width).unwrap_or_else(|e|e);
                        self.wege=Some((p.revision.epoch(),bericht));
                    }
                }
                if ui
                    .button("Stellplätze prüfen")
                    .on_hover_text("Nach Änderungen an Wänden, Öffnungen oder Möbeln")
                    .clicked()
                {
                    self.clear();
                    let change =
                        planung::nachfuehren::repair(&p.doc, &p.book, self.scope.as_deref());
                    if change.is_empty() {
                        self.notify(Ok("Keine geometrischen Überschneidungen erkannt.".into()))
                    } else {
                        self.report.clear();
                        self.solution = Some((p.revision.epoch(), ix, change));
                    }
                }
                if ui.button("3D").clicked() {
                    p.perspective = true;
                    p.view.single = p.book.house.is_some();
                    p.view.overview();
                    self.close = true
                }
                if ui.button("Einpassen").clicked() {
                    self.zoom = 1.;
                    self.pan = Vec2::ZERO
                }
            });
        }
        if ix != p.book.index() {
            return;
        }
        ui.separator();
        let h = size.y - if size.x < 1040. { 96. } else { 72. };
        let w = if size.x < 920. { 205. } else { 246. };
        ui.horizontal_top(|ui| {
            let area = vec2(size.x - w - ui.spacing().item_spacing.x, h);
            self.canvas(ui, p, &spaces, area);
            ui.allocate_ui_with_layout(vec2(w, h), Layout::top_down(Align::Min), |ui| {
                ui.set_width(w);
                ScrollArea::vertical()
                    .id_salt("m_scroll")
                    .max_height(h)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_width(w - 14.);
                        if let Some((_, _, v)) = &self.solution {
                            ui.label(bold("Stellplätze", 14.));
                            ui.label(txt(v.describe()));
                        } else if let Some(v) = &mut self.compare {
                            vergleich::details(ui, v)
                        } else if self.pending.is_none() {
                            self.library(ui, p, &spaces);
                        }
                    });
            });
        });
        ui.separator();
        let n = p
            .book
            .volumes
            .furniture
            .iter()
            .filter(|v| v.ix(&p.book) == Some(ix))
            .count();
        let msg = if self.draft.is_some() && !self.error {
            "Im Plan platzieren · R drehen · Esc abbrechen"
        } else if self.report.is_empty() {
            "Ziehen zum Verschieben · Mausrad zum Zoomen · Mitteltaste zum Schwenken"
        } else {
            self.report.lines().next().unwrap_or("")
        };
        ui.add(
            Label::new(txt(format!("{n} Möbel   /   {msg}")).color(if self.error {
                RED
            } else {
                SUB
            }))
            .truncate(),
        )
        .on_hover_text(&self.report);
    }
    fn library(&mut self, ui: &mut Ui, p: &mut Plan, spaces: &[Space]) {
        let mut follow = !p.furnishing.freeze;
        if ui.checkbox(&mut follow,"Möbel mitführen").on_hover_text("Bei Wand- und Öffnungsänderungen automatisch gesetzte Möbel im Raum verschieben. Manuell platzierte Möbel bleiben fixiert.").changed(){
            p.furnishing.freeze=!follow;
        }
        let selected = self
            .selected
            .as_ref()
            .and_then(|s| p.book.volumes.furniture.iter().find(|f| f.id == *s))
            .cloned();
        if let Some(mut f) = self.draft.clone().or(selected) {
            ui.horizontal(|ui| {
                if ui.small_button("Alle").clicked() {
                    self.clear()
                }
                ui.label(bold(f.name(), 14.));
            });
            let creating = self.draft.is_some();
            if !creating && self.selected.is_none() {
                return;
            }
            let before = f.clone();
            if f.asset.is_some() && ui.button("3D konfigurieren").clicked(){
                self.gallery=Some(Box::new(assets::Gallery::new(Some(f.clone()),p.revision.epoch())));
            }
            if (f.shop.is_some()||f.family==Family::Kitchen)&&ui.button("Tischlerei öffnen").clicked(){
                self.workshop=Some(Box::new(werkstatt::Studio::new(Some(f.clone()),p.revision.epoch())));
            }
            if !creating {
                let mut fixed = !f.automatic;
                if ui
                    .checkbox(&mut fixed, "Position fixieren")
                    .on_hover_text(
                        "Vor dem automatischen Umstellen und der Wegeoptimierung schützen",
                    )
                    .changed()
                {
                    f.automatic = !fixed;
                }
            }
            Grid::new("möbelmaße").num_columns(2).show(ui, |ui| {
                for (i, label) in ["Breite", "Tiefe", "Höhe"].iter().enumerate() {
                    ui.label(txt(*label));
                    if f.shop.is_some(){ui.label(format!("{:.0} mm",f.size[i]*1000.));ui.end_row();continue}
                    let mut cm = f.size[i] * 100.;
                    if ui
                        .add(
                            DragValue::new(&mut cm)
                                .speed(0.5)
                                .range(10.0..=1200.)
                                .suffix(" cm"),
                        )
                        .changed()
                    {
                        f.size[i] = cm / 100.;
                    }
                    ui.end_row();
                }
                ui.label(txt("Winkel"));
                let mut deg = f.angle.to_degrees();
                if ui
                    .add(DragValue::new(&mut deg).suffix("°").range(-360.0..=360.))
                    .changed()
                {
                    f.angle = deg.to_radians()
                }
                ui.end_row();
                if !creating {
                    for (label, x) in [("X", &mut f.centre.x), ("Y", &mut f.centre.y)] {
                        ui.label(txt(label));
                        ui.add(DragValue::new(x).speed(0.01).fixed_decimals(3).suffix(" m"));
                        ui.end_row();
                    }
                }
            });
            ui.separator();
            if f.shop.is_none(){
            ui.label(bold(f.material(), 13.));
            for row in Finish::ALL.chunks(5) {
                ui.horizontal(|ui| {
                    for &finish in row {
                        let (name, [r, g, b]) = finish.data();
                        let (rect, res) = ui.allocate_exact_size(vec2(27., 25.), Sense::click());
                        let stroke = if f.finish == finish {
                            Stroke::new(2_f32, TEAL)
                        } else {
                            Stroke::new(0.6_f32, SUB)
                        };
                        ui.painter().rect(
                            rect,
                            4.,
                            Color32::from_rgb(r, g, b),
                            stroke,
                            StrokeKind::Inside,
                        );
                        if res.on_hover_text(name).clicked() {
                            f.finish = finish
                        }
                    }
                });
            }
            }
            if ui.button("90° drehen").clicked() {
                f.angle = (f.angle + std::f64::consts::FRAC_PI_2).rem_euclid(std::f64::consts::TAU)
            }
            if creating {
                self.draft = Some(f);
                return;
            }
            if f != before {
                if f.size == before.size && f.angle == before.angle && f.centre == before.centre {
                    let mut items = p.book.volumes.furniture.clone();
                    if let Some(item) = items.iter_mut().find(|i| i.id == f.id) {
                        *item = f.clone();
                        self.notify(
                            p.set_pieces(items)
                                .map(|_| format!("{} · {}", f.name(), f.material())),
                        );
                    }
                } else {
                    self.store(p, f.clone(), spaces);
                }
                return;
            }
            ui.horizontal_wrapped(|ui| {
                if ui.button("Kopieren").clicked() {
                    f.id = crate::baukoerper::uid();
                    self.clear();
                    self.draft = Some(f.clone())
                }
                if ui.button("Entfernen").clicked() {
                    let mut items = p.book.volumes.furniture.clone();
                    items.retain(|v| v.id != f.id);
                    self.notify(
                        p.set_pieces(items)
                            .map(|_| format!("{} entfernt", f.name())),
                    );
                    self.clear();
                }
            });
            let room = spaces.iter().find(|s| s.contains(f.centre));
            let others = p
                .book
                .volumes
                .furniture
                .iter()
                .filter(|v| v.accepts_finish(&f, None))
                .count();
            if others > 0 {
                ui.separator();
                ui.label(txt(format!(
                    "{} auf weitere {} übertragen",
                    f.material(),
                    f.name()
                )));
                ui.horizontal_wrapped(|ui| {
                    let n = room.map_or(0, |r| {
                        p.book
                            .volumes
                            .furniture
                            .iter()
                            .filter(|v| v.accepts_finish(&f, Some(r)))
                            .count()
                    });
                    if n > 0 && ui.button(format!("Raum · {n}")).clicked() {
                        self.notify(p.copy_finish(&f, room))
                    }
                    if ui.button(format!("Geschoss · {others}")).clicked() {
                        self.notify(p.copy_finish(&f, None))
                    }
                });
            }
            return;
        }
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.materials, false, "Möbel");
            ui.selectable_value(&mut self.materials, true, "Bauteile");
        });
        if !self.materials && ui.button("3D-Bibliothek").clicked(){
            self.gallery=Some(Box::new(assets::Gallery::new(None,p.revision.epoch())));
        }
        if ui.button("Küche & Tischlerei").clicked(){
            self.workshop=Some(Box::new(werkstatt::Studio::new(None,p.revision.epoch())));
        }
        ui.add(
            TextEdit::singleline(&mut self.search)
                .desired_width(ui.available_width())
                .hint_text("Name oder Material"),
        );
        if self.materials {
            ui.horizontal_wrapped(|ui| {
                if ui.button("Baustoffe").clicked() {
                    self.stock = Some(Box::new(crate::typen::stoffe::View::new(p, ui.ctx())));
                }
                if ui.button("Wandtypen").clicked() {
                    self.close = true;
                    p.open_wall_types(None)
                }
                if ui.button("Fenster").clicked() {
                    self.close = true;
                    p.open_families("")
                }
                if ui.button("Bauteilbibliothek").clicked() {
                    self.close = true;
                    p.open_parts()
                }
            });
            for (id, title, spec) in p.book.types.project_stacks(&self.search) {
                ui.separator();
                if ui
                    .button(&title)
                    .on_hover_text("Projektaufbau bearbeiten")
                    .clicked()
                {
                    self.close = true;
                    p.open_wall_types(Some(id));
                }
                ui.label(
                    txt(format!(
                        "{} mm · {} mm {}",
                        spec.total(),
                        spec.core,
                        spec.core_name()
                    ))
                    .size(12.),
                );
                crate::detail_ui::layers(ui, &spec);
                if spec.interior.is_some(){
                    ui.label(txt(spec.interior_label()).size(12.).color(SUB));
                }
                if let Some(entry) = spec.library_entry() {
                    for m in &entry.materials {
                        ui.label(txt(&m.name)).on_hover_text(format!(
                            "{} · λ {} W/(m·K) · ρ {} kg/m³ · c {} J/(kg·K) · μ {}",
                            m.source, m.lambda, m.rho, m.cp, m.mu
                        ));
                    }
                }
            }
            let entries = ui
                .data(|d| d.get_temp::<Vec<crate::library::Entry>>(Id::new("kionov.library")))
                .unwrap_or_else(crate::library::Library::examples);
            for e in entries
                .iter()
                .filter(|e| super::matches_wall(e, &self.search))
            {
                ui.separator();
                ui.label(bold(&e.wall.name, 13.))
                    .on_hover_text(&e.wall.source);
                let full = e.wall.mm.iter().sum::<f32>().max(1.);
                let (r, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 17.), Sense::hover());
                let mut x = r.left();
                for (i, m) in e.materials.iter().enumerate() {
                    let mm = e.wall.mm[i];
                    let width = r.width() * mm / full;
                    ui.painter().rect_filled(
                        Rect::from_min_size(pos2(x, r.top()), vec2(width, r.height())),
                        0.,
                        [
                            SUB,
                            Color32::from_rgb(240, 211, 144),
                            Color32::from_rgb(191, 141, 113),
                            TEAL,
                        ][i],
                    );
                    x += width;
                    ui.label(txt(format!("{mm} mm · {}", m.name)))
                        .on_hover_text(format!(
                            "{} · λ {} W/(m·K) · {} kg/m³\n{}",
                            m.role, m.lambda, m.rho, m.source
                        ));
                }
            }
            return;
        }
        let q = self.search.to_lowercase();
        ui.checkbox(&mut self.project_only, "Im Projekt verwendet");
        let variants = if self.project_only {
            variants(&p.book.volumes.furniture)
        } else {
            Family::ALL
                .iter()
                .filter(|&&kind|kind!=Family::Joinery)
                .map(|&kind| {
                    let (_, size, finish) = kind.data();
                    (kind, size, finish, 0,None,None)
                })
                .collect()
        };
        for (family, size, finish, count,shop,asset) in variants {
            let [w, d, h] = size;
            let name = asset.as_ref().and_then(|a|a.title()).unwrap_or_else(||shop.as_ref().map_or(family.data().0,|s|s.title())).to_owned();
            if !format!("{} {}", name, finish.data().0)
                .to_lowercase()
                .contains(q.trim())
            {
                continue;
            }
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 47.), Sense::click());
            if resp.hovered() {
                ui.painter().rect_filled(r, 5., crate::app::SOFT);
            }
            let mut f = Piece {
                asset,
                shop,
                family,
                centre: Pt::default(),
                angle: 0.,
                size,
                finish,
                level: String::new(),
                id: String::new(),
                offset: 0.,
                automatic: false,
                gespiegelt: false,
            };
            f.paint(
                ui.painter(),
                |v| {
                    r.left_center()
                        + vec2(22., 0.)
                        + vec2(v.x as f32, v.y as f32) * (35. / w.max(d) as f32)
                },
                None,
            );
            for (dy, label, color, font) in [
                (-8., name.into(), INK, crate::app::sem(12.)),
                (
                    9.,
                    format!(
                        "{}{:.0} × {:.0} × {:.0} cm",
                        if count > 0 {
                            format!("{count} St. · ")
                        } else {
                            String::new()
                        },
                        w * 100.,
                        d * 100.,
                        h * 100.
                    ),
                    SUB,
                    FontId::proportional(11.),
                ),
            ] {
                ui.painter().text(
                    r.left_center() + vec2(49., dy),
                    Align2::LEFT_CENTER,
                    label,
                    font,
                    color,
                );
            }
            if resp
                .on_hover_text(f.material())
                .on_hover_cursor(CursorIcon::PointingHand)
                .clicked()
            {
                f.level = p.book.identity.part("storey", p.book.index());
                f.id = crate::baukoerper::uid();
                if count==0{f.use_default_asset();}
                if family==Family::Kitchen && count==0{if let Err(e)=werkstatt::Design::line().install(&mut f){self.notify(Err(e));return}}
                self.draft = Some(f);
                self.error = false;
            }
        }
    }
    fn canvas(&mut self, ui: &mut Ui, p: &mut Plan, spaces: &[Space], size: Vec2) {
        let (res, pen) = ui.allocate_painter(size, Sense::click_and_drag());
        let r = res.rect;
        pen.rect_filled(r, 6., PAPER);
        let mut bounds = Rect::NOTHING;
        let v = |p: Pt| vec2(p.x as f32, p.y as f32);
        for i in p.doc.items.iter().filter(|i| i.kind == Kind::Wall) {
            bounds.extend_with(v(i.a).to_pos2());
            bounds.extend_with(v(i.b).to_pos2());
        }
        if !bounds.is_positive() || spaces.is_empty() {
            pen.text(
                r.center(),
                Align2::CENTER_CENTER,
                "Zuerst einen geschlossenen Raum zeichnen",
                crate::app::sem(14.),
                INK,
            );
            return;
        }
        self.zoom = self.zoom.max(1.);
        if res.hovered() {
            let factor = ui.input(|i| (i.smooth_scroll_delta.y * 0.004).exp());
            let next = (self.zoom * factor).clamp(1., 10.);
            if let Some(m) = res.hover_pos() {
                self.pan += (m - r.center() - self.pan) * (1. - next / self.zoom)
            }
            self.zoom = next;
        }
        if res.dragged_by(PointerButton::Middle) {
            self.pan += res.drag_delta()
        }
        let scale =
            self.zoom * ((size.x - 60.) / bounds.width()).min((size.y - 64.) / bounds.height());
        let origin = r.center() + self.pan - bounds.center().to_vec2() * scale;
        let pos = |a: Pt| origin + v(a) * scale;
        let point = |m: Pos2| {
            Pt::new(
                ((m.x - origin.x) / scale) as f64,
                ((m.y - origin.y) / scale) as f64,
            )
        };
        let book = self.compare.as_ref().map_or(&p.book, |v| &v.preview);
        crate::planbild::draw_layers(&pen, &p.doc, book, origin, scale, None, &[], None);
        if let Some((_, _, v)) = &self.solution {
            v.overlay(&pen, &p.book, p.book.index(), pos);
            return;
        }
        if let Some(v) = &self.compare {
            vergleich::draw(&pen, v, pos);
            return;
        }
        if self.pending.is_some() {
            return;
        }
        for space in spaces {
            if Some(&space.key) == self.scope.as_ref() {
                pen.add(Shape::closed_line(
                    space.room.punkte.iter().map(|q| pos(*q)).collect(),
                    Stroke::new(2_f32, TEAL),
                ));
            }
            if scale > 29. && !space.info.name.is_empty() {
                let at = pos(space.room.mitte);
                if p.book
                    .volumes
                    .furniture
                    .iter()
                    .all(|f| f.ix(&p.book) != Some(p.book.index()) || !f.hit(space.room.mitte))
                {
                    pen.text(
                        at,
                        Align2::CENTER_CENTER,
                        &space.info.name,
                        crate::app::sem(11.),
                        SUB,
                    );
                }
            }
        }
        if !ui.ctx().wants_keyboard_input() {
            if ui.input(|i| i.key_pressed(Key::Escape)) {
                self.clear();
                self.error = false;
            }
            if ui.input(|i| i.key_pressed(Key::R)) {
                if let Some(f) = &mut self.draft {
                    f.angle =
                        (f.angle + std::f64::consts::FRAC_PI_2).rem_euclid(std::f64::consts::TAU)
                }
            }
        }
        if res.secondary_clicked() {
            self.clear()
        }
        if let Some(mut f) = self.draft.clone() {
            if let Some(m) = res.hover_pos() {
                f.centre = point(m);
                if let Some(s) = spaces.iter().find(|s| s.contains(f.centre)) {
                    f.offset = s.info.offset
                }
                let valid = spaces
                    .iter()
                    .any(|s| s.fits(&f, &p.doc, &p.book, &p.book.volumes.furniture, false));
                f.paint(&pen, pos, Some(if valid { TEAL } else { RED }));
                if res.clicked() {
                    self.store(p, f, spaces)
                }
            }
            return;
        }
        let ix = p.book.index();
        let find = |a: Pt| {
            p.book
                .volumes
                .furniture
                .iter()
                .rev()
                .find(|f| f.ix(&p.book) == Some(ix) && f.hit(a))
                .cloned()
        };
        // Den Griff schon beim Drücken binden. Bei schnellen Bewegungen kann
        // der Zeiger im ersten Drag-Frame bereits neben dem Möbel stehen.
        let pressed = res.contains_pointer() && ui.input(|i| i.pointer.primary_pressed());
        if pressed || (self.drag.is_none() && res.clicked()) {
            if let Some(m) = ui
                .input(|i| i.pointer.press_origin())
                .or(res.interact_pointer_pos())
            {
                let a = point(m);
                let hit = find(a);
                self.selected = hit.as_ref().map(|f| f.id.clone());
                if hit.is_none() {
                    self.scope = spaces.iter().find(|s| s.contains(a)).map(|s| s.key.clone());
                    self.usage = Use::Auto
                }
                if pressed {
                    self.drag = hit.map(|f| {
                        let diff = f.centre - a;
                        (f, diff)
                    })
                }
            }
        }
        if let Some(f) = p
            .book
            .volumes
            .furniture
            .iter()
            .find(|v| Some(&v.id) == self.selected.as_ref() && v.ix(&p.book) == Some(ix))
        {
            f.paint(&pen, pos, Some(TEAL));
        }
        if let Some((mut f, delta)) = self.drag.clone() {
            if let Some(m) = ui.input(|i| i.pointer.interact_pos()) {
                let start = f.centre;
                f.centre = point(m) + delta;
                if let Some(s) = spaces.iter().find(|s| s.contains(f.centre)) {
                    f.offset = s.info.offset;
                }
                let valid = spaces
                    .iter()
                    .any(|s| s.fits(&f, &p.doc, &p.book, &p.book.volumes.furniture, false));
                f.paint(&pen, pos, Some(if valid { TEAL } else { RED }));
                if ui.input(|i| i.pointer.primary_released())
                    && r.contains(m)
                    && start.dist(f.centre) * scale as f64 > 2.
                {
                    self.store(p, f, spaces);
                }
            }
            if !ui.input(|i| i.pointer.primary_down()) {
                self.drag = None;
            }
        }
    }
}
