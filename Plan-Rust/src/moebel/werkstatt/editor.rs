use super::*;
use crate::app::{bold, txt, INK, PAPER, RED, SUB, TEAL, WHITE};
use eframe::egui::*;
pub(in crate::moebel) enum Action {
    Back,
    Stay,
    Use(Piece),
}
pub(in crate::moebel) struct Studio {
    current: Design,
    source: Option<Piece>,
    epoch: u64,
    library: Vec<Design>,
    filter: String,
    idx: usize,
    page: usize,
    inside: bool,
    section: bool,
    row: i32,
    extension: i32,
    message: Option<R<String>>,
    history: Vec<Design>,
    undo: bool,
    stock: zuschnitt::Stock,
    sheet: usize,
}
fn amount(ui: &mut Ui, title: &str, v: &mut i32, l: i32, h: i32) {
    ui.horizontal_wrapped(|ui| {
        ui.label(txt(title));
        ui.add(DragValue::new(v).range(l..=h));
    });
}
fn plywood(ui: &mut Ui, title: &str, product: &mut Ply, gauge: &mut i32, min: i32, max: i32) {
    ui.push_id(title, |ui| {
        ui.label(txt(title).size(12.).color(SUB));
        ComboBox::from_id_salt("platte")
            .selected_text(product.name())
            .width(ui.available_width() - 5.)
            .truncate()
            .show_ui(ui, |ui| {
                for p in [Ply::Free, Ply::WisaPremium, Ply::GarnicaPoplar] {
                    ui.selectable_value(product, p, p.name());
                }
            });
        if let Some([x, y]) = product.size() {
            ui.horizontal_wrapped(|ui| {
                ComboBox::from_id_salt("dicke")
                    .selected_text(format!("{} mm", *gauge))
                    .width(74.)
                    .show_ui(ui, |ui| {
                        for &v in product.gauges() {
                            ui.selectable_value(gauge, v, format!("{v} mm"));
                        }
                    });
                ui.hyperlink_to(format!("{x} × {y} mm ↗"), product.source());
            });
            if product.check(*gauge).is_err() {
                ui.colored_label(RED, "Passende Plattendicke wählen.");
            }
        } else {
            amount(ui, "Dicke", gauge, min, max)
        }
    });
}
fn decor(ui: &mut Ui, index: &mut usize, title: &str) {
    ui.push_id(title, |ui| {
        ui.label(txt(title).size(12.).color(SUB));
        let color = |k: usize| {
            let [r, g, b] = DECORS[k].1;
            Color32::from_rgb(r, g, b)
        };
        ComboBox::from_id_salt("m")
            .selected_text(DECORS[*index].0)
            .width(ui.available_width() - 5.)
            .truncate()
            .show_ui(ui, |ui| {
                for (i, d) in DECORS.iter().enumerate() {
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(13., 13.), Sense::hover());
                        ui.painter().rect_filled(r, 2., color(i));
                        ui.selectable_value(index, i, d.0);
                    });
                }
            });
        if *index != 0 {
            ui.hyperlink_to("Dekor beim Hersteller ↗", url(*index));
        }
    });
}
fn hardware(ui: &mut Ui, title: &str, index: &mut usize, brands: &[(&str, &str)]) {
    ui.label(txt(title).color(SUB).size(12.));
    ComboBox::from_id_salt(title)
        .width(ui.available_width() - 6.)
        .truncate()
        .selected_text(brands[*index].0)
        .show_ui(ui, |ui| {
            for (i, b) in brands.iter().enumerate() {
                ui.selectable_value(index, i, b.0);
            }
        });
    ui.hyperlink_to("Beschlag beim Hersteller ↗", brands[*index].1);
}
impl Studio {
    pub(in crate::moebel) fn cut_check(&self) -> R<(usize, usize, usize)> {
        let (sheets, over) = self.stock.layout(&self.current.boards)?.counts();
        let free = self.current.boards.iter().filter(|b| b.needs_ply()).count();
        Ok((sheets, over, free))
    }
    // Nur für die noch unberührte Kopie nach Abgleich des Quellmöbels.
    pub(in crate::moebel) fn show_prepared_cut(&mut self, epoch:u64) {
        self.epoch = epoch;
        self.page = 3;
    }
    pub(in crate::moebel) fn prepare(&mut self, material:Option<&str>,edge:bool)->R<usize>{
        self.prepare_with_fill(material,edge,None).map(|(count,_)|count)
    }
    pub(in crate::moebel) fn prepare_with_fill(&mut self, material:Option<&str>,edge:bool,fill:Option<&str>)->R<(usize,usize)>{
        let mut next=self.current.clone();
        let ply=|name:&str| -> R<Ply> {match name{
            "garnica"=>Ok(Ply::GarnicaPoplar),"wisa"=>Ok(Ply::WisaPremium),
            _=>Err("Unbekannter Träger.".into())
        }};
        if let Some(name)=material{
            // T001 ist der Unterboden der frischen Bibliothekskopie.
            next.assign(0,ply(name)?)?;
        }
        if edge{next.edge_proposal()?;}
        let filled=if let Some(name)=fill { next.fill_open(self.stock,ply(name)?)? } else {0};
        next.check()?;
        if self.current!=next{
            self.history.push(std::mem::replace(&mut self.current,next));
        }
        Ok((self.current.boards.len(),filled))
    }
    pub(in crate::moebel) fn from_asset(piece:&Piece, epoch:u64)->R<Self>{
        let model=Design::from_asset(piece)?;
        let mut studio=Self::new(None,epoch);
        studio.replace(model);
        Ok(studio)
    }
    pub(in crate::moebel) fn new(source: Option<Piece>, epoch: u64) -> Self {
        let library = Design::library();
        let current = source
            .as_ref()
            .and_then(|p| p.shop.as_deref())
            .cloned()
            .unwrap_or_else(|| library[0].clone());
        let page = if source.is_some() { 1 } else { 0 };
        let first = current
            .system
            .as_ref()
            .and_then(|s| s.bays.iter().position(|b| b.wood.is_some()));
        Self {
            source,
            current,
            library,
            epoch,
            filter: String::new(),
            page,
            inside: false,
            section: first.is_some(),
            row: 0,
            extension: 0,
            idx: first.unwrap_or_default(),
            message: None,
            history: vec![],
            undo: false,
            stock: Default::default(),
            sheet: 0,
        }
    }
    pub(in crate::moebel) fn error(&mut self, s: String) {
        self.message = Some(Err(s))
    }
    fn replace(&mut self, model: Design) {
        self.current = model;
        self.idx = 0;
        self.page = 1;
        self.inside = false;
        self.section = false;
        self.extension = 0;
        self.row = 0;
    }
    fn library(&mut self, ui: &mut Ui) {
        if ui.button("Von Null beginnen").clicked() {
            self.replace(Design {
                name: "Eigenbau".into(),
                kitchen: false,
                boards: vec![],
                orders: vec![],
                system: None,
            });
        }
        if ui.button("Vorlage laden …").clicked() {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("Tischlerei", &["kmoebel"])
                .pick_file()
            {
                match Design::read(&path) {
                    Ok(m) => self.replace(m),
                    Err(e) => self.error(e),
                }
            }
        }
        ui.separator();
        ui.add(TextEdit::singleline(&mut self.filter).hint_text("Möbel oder Artikel suchen"));
        let q = self.filter.trim().to_lowercase();
        let mut found = false;
        for i in 0..self.library.len() {
            let m = &self.library[i];
            if !m.name.to_lowercase().contains(&q)
                && !m.orders.iter().any(|o| o.to_lowercase().contains(&q))
            {
                continue;
            }
            found = true;
            if ui.selectable_label(self.current == *m, &m.name).clicked() {
                self.replace(m.clone());
                break;
            }
        }
        if !found {
            ui.label("Keine passende Vorlage.");
        }
    }
    fn config(&mut self, ui: &mut Ui) {
        let m = &mut self.current;
        ui.add(TextEdit::singleline(&mut m.name).char_limit(64));
        ui.checkbox(&mut m.kitchen, "Küchenmöbel");
        if let Some(s) = &mut m.system {
            ui.separator();
            ui.label(bold("Module · mm", 15.));
            ui.horizontal_wrapped(|ui| {
                for i in 0..s.bays.len() {
                    ui.selectable_value(&mut self.idx, i, format!("{:02}", i + 1));
                }
                if s.bays.len() < 16 && ui.button("+ Modul").clicked() {
                    s.bays.push(s.bays[self.idx.min(s.bays.len() - 1)].clone());
                    self.idx = s.bays.len() - 1;
                }
            });
            self.idx = self.idx.min(s.bays.len() - 1);
            let b = &mut s.bays[self.idx];
            ComboBox::from_id_salt("front")
                .width(ui.available_width() - 6.)
                .selected_text(b.kind.title())
                .show_ui(ui, |ui| {
                    for k in Front::ALL {
                        if ui.selectable_value(&mut b.kind, k, k.title()).changed() {
                            b.wood = None;
                            if matches!(k, Front::Open | Front::Gap | Front::Purchase) {
                                b.decor = None;
                            }
                            b.count = if matches!(k, Front::Drawer | Front::Hob) {
                                3
                            } else {
                                1
                            };
                        }
                    }
                });
            if b.kind == Front::Purchase {
                ui.horizontal_wrapped(|ui| {
                    for (width, _) in METOD {
                        ui.selectable_value(&mut b.width, width, width.to_string());
                    }
                });
                if let Some(code) = metod(b.width) {
                    ui.hyperlink_to(format!("IKEA {code} ↗"), ikea(code));
                }
                ui.label(txt("Systemmaß 600 × 800 mm · Zukauf ohne Front").size(12.));
            } else {
                amount(ui, "Breite", &mut b.width, 120, 2400);
                match b.kind {
                    Front::Drawer | Front::Hob => amount(ui, "Auszüge", &mut b.count, 1, 12),
                    Front::Gap | Front::Sink => {}
                    _ => amount(ui, "Fachböden", &mut b.count, 0, 12),
                }
            }
            if b.kind == Front::Drawer {
                let mut enabled = b.wood.is_some();
                if ui.checkbox(&mut enabled, "Holzschubkästen").changed() {
                    b.wood = enabled.then(|| Drawer::new(s.depth - s.front - s.back));
                    self.section = enabled;
                    self.row = 0;
                    self.extension = 0;
                }
                if let Some(drawer) = &mut b.wood {
                    amount(ui, "Kastentiefe", &mut drawer.length, 100, 1400);
                    ui.collapsing("Kasten und Freiräume", |ui| {
                        plywood(
                            ui,
                            "Rahmen",
                            &mut drawer.frame_product,
                            &mut drawer.side,
                            6,
                            35,
                        );
                        plywood(
                            ui,
                            "Boden",
                            &mut drawer.bottom_product,
                            &mut drawer.floor,
                            3,
                            30,
                        );
                        amount(ui, "Seitlich je", &mut drawer.play, 1, 100);
                        amount(ui, "Unten", &mut drawer.below, 1, 200);
                        amount(ui, "Oben", &mut drawer.above, 1, 200);
                        amount(ui, "Höhe · 0 automatisch", &mut drawer.cap, 0, 3000);
                        ui.label(txt("Führung und Plattenformat prüfen").size(12.).color(SUB));
                    });
                }
            }
            if !matches!(b.kind, Front::Open | Front::Gap | Front::Purchase) {
                let mut local = b.decor.is_some();
                if ui.checkbox(&mut local, "Eigenes Frontdekor").changed() {
                    b.decor = local.then_some(s.finish[1]);
                }
                if let Some(v) = &mut b.decor {
                    decor(ui, v, "Nur dieses Modul");
                }
            }
            ui.horizontal_wrapped(|ui| {
                if self.idx > 0 && ui.button("←").clicked() {
                    s.bays.swap(self.idx, self.idx - 1);
                    self.idx -= 1;
                }
                if self.idx + 1 < s.bays.len() && ui.button("→").clicked() {
                    s.bays.swap(self.idx, self.idx + 1);
                    self.idx += 1;
                }
                if s.bays.len() > 1 && ui.button("Entfernen").clicked() {
                    s.bays.remove(self.idx);
                    self.idx = self.idx.saturating_sub(1);
                }
            });
            ui.separator();
            amount(ui, "Korpushöhe", &mut s.height, 150, 3000);
            amount(ui, "Tiefe mit Front", &mut s.depth, 100, 1400);
            amount(ui, "Sockel", &mut s.toe, 0, 300);
            amount(ui, "Abdeckung", &mut s.top, 0, 100);
            if s.bays.iter().any(|b| {
                matches!(
                    b.kind,
                    Front::Left | Front::Right | Front::Pair | Front::Open
                ) && b.count > 0
            }) {
                ui.collapsing("Bodenträger", |ui| {
                    ui.checkbox(&mut s.supports, "Bohrbild entwerfen");
                    if s.supports {
                        for (v, t) in s.drilling.iter_mut().zip([
                            "Randabstand",
                            "Unter Fachboden",
                            "Ø",
                            "Tiefe",
                        ]) {
                            amount(ui, t, v, 1, 1000);
                        }
                        ui.label(
                            txt("Je zwei Bohrungen pro Seite und Fach. Beschlag prüfen.")
                                .size(12.)
                                .color(SUB),
                        );
                    }
                });
            }
            ui.collapsing("Aufbau und Fugen", |ui| {
                amount(ui, "Plattenstärke", &mut s.thick, 8, 50);
                amount(ui, "Rückwand", &mut s.back, 3, 30);
                amount(ui, "Front", &mut s.front, 8, 50);
                amount(ui, "Fuge", &mut s.gap, 1, 12);
                amount(ui, "Kante · 0,1 mm", &mut s.band, 0, 50);
            });
        } else {
            if ui.add_enabled(m.boards.len()<m.limit(),Button::new("+ Platte")).clicked() {
                m.boards
                    .push(Board::new("Platte", [0, 0, 0], [600, 550, 19], 2, 1));
                self.idx = m.boards.len() - 1;
            }
            if m.boards.is_empty() {
                return;
            }
            self.idx = self.idx.min(m.boards.len() - 1);
            ComboBox::from_id_salt("part")
                .width(ui.available_width() - 6.)
                .truncate()
                .selected_text(format!("T{:03} {}", self.idx + 1, m.boards[self.idx].name))
                .show_ui(ui, |ui| {
                    for (i, a) in m.boards.iter().enumerate() {
                        ui.selectable_value(&mut self.idx, i, format!("T{:03} {}", i + 1, a.name));
                    }
                });
            ui.horizontal_wrapped(|ui| {
                if ui.add_enabled(m.boards.len()<m.limit(),Button::new("Kopieren")).clicked() {
                    m.boards.push(m.boards[self.idx].clone());
                    self.idx = m.boards.len() - 1;
                }
                if ui.button("Entfernen").clicked() {
                    m.boards.remove(self.idx);
                    self.idx = self.idx.saturating_sub(1);
                }
            });
            let Some(a) = m.boards.get_mut(self.idx) else {
                return;
            };
            ui.add(TextEdit::singleline(&mut a.name).char_limit(64));
            a.source_note(ui);
            ui.horizontal_wrapped(|ui| {
                ui.label("Dicke");
                for (i, t) in ["X", "Y", "Z"].iter().enumerate() {
                    ui.selectable_value(&mut a.axis, i, *t);
                }
            });
            Grid::new("xyz").show(ui, |ui| {
                ui.label("mm");
                ui.label("Start");
                ui.label("Maß");
                ui.end_row();
                for (i, k) in ["X", "Y", "Z"].iter().enumerate() {
                    ui.label(*k);
                    ui.add(DragValue::new(&mut a.pos[i]).range(0..=12000));
                    ui.add(DragValue::new(&mut a.dims[i]).range(1..=12000));
                    ui.end_row();
                }
            });
            ui.label(
                txt(format!(
                    "U / V entlang {}",
                    ["Y / Z", "X / Z", "X / Y"][a.axis]
                ))
                .color(SUB),
            );
            ui.collapsing("Kanten · 0,1 mm", |ui| {
                for (v, t) in a.edge.iter_mut().zip(["U min", "U max", "V min", "V max"]) {
                    amount(ui, t, v, 0, 50);
                }
            });
            ui.collapsing("Bohrungen", |ui| {
                if a.holes.len() < 128 && ui.button("+ Bohrung").clicked() {
                    a.holes.push(Hole {
                        u: 32,
                        v: 32,
                        diam: 5,
                        depth: 10,
                        reverse: false,
                    });
                }
                let mut del = None;
                for (i, b) in a.holes.iter_mut().enumerate() {
                    ui.push_id(i, |ui| {
                        ui.checkbox(&mut b.reverse, "Seite B");
                        amount(ui, "U", &mut b.u, 1, 12000);
                        amount(ui, "V", &mut b.v, 1, 12000);
                        amount(ui, "Ø", &mut b.diam, 1, 120);
                        amount(ui, "Tiefe", &mut b.depth, 1, 120);
                        if ui.small_button("Löschen").clicked() {
                            del = Some(i);
                        }
                    });
                    ui.separator();
                }
                if let Some(i) = del {
                    a.holes.remove(i);
                }
            });
        }
    }
    fn materials(&mut self, ui: &mut Ui) {
        let m = &mut self.current;
        if let Err(e)=m.batch(ui,self.idx){ self.message=Some(Err(e)); }
        if let Some(s) = &mut m.system {
            for (id, name) in s
                .finish
                .iter_mut()
                .zip(["Korpus", "Front", "Rückwand", "Abdeckung"])
            {
                decor(ui, id, name)
            }
            ui.separator();
            hardware(ui, "Scharniere", &mut s.hinge, &HINGES);
            if s.bays
                .iter()
                .any(|b| matches!(b.kind, Front::Drawer | Front::Hob) && b.wood.is_none())
            {
                hardware(ui, "Auszüge ohne Holzkasten", &mut s.slide, &SLIDES);
            }
            if s.bays.iter().any(|b| b.wood.is_some()) {
                for (i, b) in s.bays.iter().enumerate() {
                    if let Some(spec) = b.wood {
                        ui.label(format!(
                            "M{:02} · Rahmen {} mm · {}\nBoden {} mm · {}",
                            i + 1,
                            spec.side,
                            spec.frame_product.name(),
                            spec.floor,
                            spec.bottom_product.name()
                        ));
                    }
                }
                ui.label(
                    txt("Führung, Last und Verbindungen offen.")
                        .size(12.)
                        .color(SUB),
                );
            }
        } else if let Some(a) = m.boards.get_mut(self.idx) {
            ui.label(bold(&a.name, 14.));
            a.source_note(ui);
            ui.label("Träger");
            ui.add(TextEdit::singleline(&mut a.substrate).char_limit(64));
            for p in Ply::PRODUCTS {
                if ui.small_button(p.name()).clicked() {
                    a.substrate = p.name().into();
                }
                if a.substrate == p.name() {
                    let [x, y] = p.size().unwrap();
                    ui.hyperlink_to(format!("{x} × {y} mm ↗"), p.source());
                }
            }
            ui.horizontal_wrapped(|ui| {
                for v in [
                    "MDF",
                    "HDF",
                    "Spanplatte",
                    "Multiplex",
                    "Massivholz",
                    "Tischlerplatte",
                    "Arbeitsplatte",
                ] {
                    if ui.small_button(v).clicked() {
                        a.substrate = v.into()
                    }
                }
            });
            let title=if a.origin.is_some(){"Dekor · Neutral übernimmt die 3D-Oberfläche"}else{"Dekor"};
            decor(ui, &mut a.decor, title);
            ui.horizontal(|ui| {
                ui.label("Faser");
                ui.selectable_value(&mut a.grain, false, "U");
                ui.selectable_value(&mut a.grain, true, "V");
            });
        }
        ui.label(
            txt("Farben angenähert · Träger, Dekor und Verfügbarkeit prüfen.")
                .size(12.)
                .color(SUB),
        );
    }
    fn preview(&mut self, ui: &mut Ui, w: f32, h: f32) {
        let wood = self
            .current
            .system
            .as_ref()
            .and_then(|s| s.bays.get(self.idx))
            .and_then(|b| b.wood);
        if wood.is_none() {
            self.section = false;
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(bold(&self.current.name, 16.));
            if ui
                .selectable_label(!self.inside && !self.section, "Front")
                .clicked()
            {
                self.inside = false;
                self.section = false
            }
            if ui
                .selectable_label(self.inside && !self.section, "Innen")
                .clicked()
            {
                self.inside = true;
                self.section = false
            }
            if wood.is_some() && ui.selectable_label(self.section, "Schnitt").clicked() {
                self.section = true;
            }
        });
        let outcome = self.current.rebuild().and_then(|_| self.current.check());
        if self.section && outcome.is_ok() {
            self.section_view(ui, w, h, wood.unwrap());
            return;
        }
        let (resp, p) = ui.allocate_painter(vec2(w, (h * 0.52).max(122.)), Sense::hover());
        let r = resp.rect;
        p.rect_filled(r, 6., PAPER);
        let Ok([x, y, z]) = outcome else {
            ui.colored_label(RED, outcome.unwrap_err());
            return;
        };
        let k = ((w - 38.) / x as f32).min((r.height() - 54.) / z as f32);
        let pt = |u: i32, v: i32| {
            r.center()
                + vec2(
                    (u as f32 - x as f32 * 0.5) * k,
                    (z as f32 * 0.5 - v as f32) * k,
                )
        };
        let mut sorted: Vec<_> = self.current.boards.iter().enumerate().collect();
        sorted.sort_by_key(|(_, a)| a.pos[1] + a.dims[1]);
        for (i, a) in sorted {
            if self.inside && a.axis == 1 && a.pos[1] > 0 && !a.name.ends_with(" Vorne") {
                continue;
            }
            let [left, _, base] = a.pos;
            let [dx, _, dz] = a.dims;
            let area = Rect::from_two_pos(pt(left, base), pt(left + dx, base + dz));
            let [red, g, b] = a.surface().1;
            let highlight = self.current.system.is_none() && i == self.idx;
            p.rect(
                area,
                0.,
                Color32::from_rgb(red, g, b),
                if highlight {
                    Stroke::new(2_f32, TEAL)
                } else {
                    Stroke::new(0.75_f32, SUB)
                },
                StrokeKind::Inside,
            );
        }
        if let Some(s) = &self.current.system {
            let mut start = 0;
            for (i, m) in s.bays.iter().enumerate() {
                let area =
                    Rect::from_two_pos(pt(start, s.toe), pt(start + m.width, s.toe + s.height));
                if m.kind == Front::Purchase {
                    p.rect_filled(area, 0., Color32::from_gray(223));
                }
                if i == self.idx {
                    p.rect_stroke(area, 0., Stroke::new(2_f32, TEAL), StrokeKind::Inside);
                }
                if ui
                    .interact(area, ui.id().with(("bay", i)), Sense::click())
                    .clicked()
                {
                    self.idx = i;
                    self.page = 1
                }
                p.text(
                    area.center_bottom() + vec2(0., (s.toe as f32 * k) + 4.),
                    Align2::CENTER_TOP,
                    m.width.to_string(),
                    FontId::proportional(11.),
                    INK,
                );
                if area.width() > 51. {
                    p.text(
                        area.center(),
                        Align2::CENTER_CENTER,
                        match m.kind {
                            Front::Gap => "Gerät",
                            Front::Purchase => "METOD",
                            Front::Sink => "Spüle",
                            Front::Hob => "Kochen",
                            _ => "",
                        },
                        FontId::proportional(12.),
                        INK,
                    );
                }
                start += m.width;
            }
        }
        ui.label(bold(
            format!(
                "{x} × {y} × {z} mm   ·   {} Teile",
                self.current.boards.len()
            ),
            14.,
        ));
        ScrollArea::vertical()
            .id_salt("parts")
            .max_height((h * 0.48 - 72.).max(60.))
            .show(ui, |ui| {
                for item in &self.current.orders {
                    ui.label(txt(item).size(12.).color(SUB));
                }
                for (i, a) in self.current.boards.iter().enumerate() {
                    let [u, v, t] = a.uv();
                    if ui
                        .selectable_label(
                            self.current.system.is_none() && i == self.idx,
                            format!("T{:03}  {}    {u} × {v} × {t}", i + 1, a.name),
                        )
                        .on_hover_text(a.surface().0)
                        .clicked()
                        && self.current.system.is_none()
                    {
                        self.idx = i;
                        self.page = 1;
                    }
                }
            });
    }
    fn section_view(&mut self, ui: &mut Ui, w: f32, h: f32, spec: Drawer) {
        let s = self.current.system.as_ref().unwrap();
        let bay = &s.bays[self.idx];
        let start: i32 = s.bays[..self.idx].iter().map(|b| b.width).sum();
        let x = start + bay.width / 2;
        self.row = self.row.clamp(0, bay.count - 1);
        self.extension = self.extension.clamp(0, spec.length);
        ui.horizontal_wrapped(|ui| {
            ui.label("Kasten");
            for i in 0..bay.count {
                ui.selectable_value(&mut self.row, i, format!("{:02}", i + 1));
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Auszug");
            ui.add(Slider::new(&mut self.extension, 0..=spec.length).suffix(" mm"));
        });
        let Ok(body) = spec.body(s, self.idx, self.row) else {
            return;
        };
        let name = format!("M{:02} Front 1.{}", self.idx + 1, self.row + 1);
        let height = s.toe + s.height + s.top;
        let (resp, p) = ui.allocate_painter(vec2(w, (h - 198.).max(95.)), Sense::hover());
        let r = resp.rect;
        p.rect_filled(r, 5., PAPER);
        let total = (s.depth + spec.length) as f32;
        let scale = ((w - 32.) / total).min((r.height() - 28.) / height as f32);
        let pt = |y: i32, z: i32| {
            r.center()
                + vec2(
                    (y as f32 - total * 0.5) * scale,
                    (height as f32 * 0.5 - z as f32) * scale,
                )
        };
        for (i, a) in self.current.boards.iter().enumerate() {
            let [px, py, pz] = a.pos;
            let [dx, dy, dz] = a.dims;
            if x < px || x >= px + dx {
                continue;
            }
            let chosen = a.name.starts_with(&body.id) || a.name == name;
            let y = py + if chosen { self.extension } else { 0 };
            let rect = Rect::from_two_pos(pt(y, pz), pt(y + dy, pz + dz));
            let [r, g, b] = DECORS[a.decor].1;
            let color = if chosen {
                TEAL
            } else {
                Color32::from_rgb(r, g, b)
            };
            p.rect(
                rect,
                0.,
                color,
                Stroke::new(0.8_f32, INK),
                StrokeKind::Inside,
            );
            ui.interact(rect, ui.id().with(("cut", i)), Sense::hover())
                .on_hover_text(format!(
                    "T{:03} · {} · {} × {} × {} mm",
                    i + 1,
                    a.name,
                    dx,
                    dy,
                    dz
                ));
        }
        let [a, b, c] = body.inside;
        ui.label(bold(format!("{} · innen {a} × {b} × {c} mm", body.id), 14.));
        ui.label(
            txt(format!(
                "Hinten {} mm frei · Auszug als Vorschau ohne Beschlagprüfung",
                body.rear
            ))
            .color(SUB)
            .size(12.),
        );
    }
    pub(in crate::moebel) fn show(&mut self, ui: &mut Ui, size: Vec2, epoch: u64) -> Action {
        let mut action = Action::Stay;
        let before = self.current.clone();
        self.undo = false;
        ui.horizontal_wrapped(|ui|{
        if ui.button("‹ Möbel").clicked(){action=Action::Back}
        for (i,name) in ["Bibliothek","Konstruktion","Material","Zuschnitt"].iter().enumerate(){ui.selectable_value(&mut self.page,i,*name);}
        if ui.add_enabled(!self.history.is_empty(),Button::new("Zurück")).clicked(){self.current=self.history.pop().unwrap();self.idx=0;self.undo=true;}
        if self.current.system.as_ref().is_some_and(|s|!s.bays.iter().any(|b|b.kind==Front::Purchase))&&ui.add_enabled(self.current.check().is_ok(),Button::new("In Teile auflösen")).on_hover_text("Modulbindung und reservierte Gerätenischen lösen. Zurück stellt die Bindung wieder her.").clicked(){
            self.current.system=None;self.idx=0;self.page=1;
        }
    });
        ui.separator();
        let h = size.y - 123.;
        let right = (size.x * 0.32).clamp(240., 330.);
        let w = size.x - right - ui.spacing().item_spacing.x - 4.;
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(vec2(w, h), Layout::top_down(Align::Min), |ui| {
                ui.set_width(w);
                if self.page == 3 {
                    if let Ok(plan) = self
                        .current
                        .check()
                        .and_then(|_| self.stock.layout(&self.current.boards))
                    {
                        plan.preview(ui, vec2(w, h), &mut self.sheet, &self.current.boards);
                    } else {
                        ui.colored_label(RED, "Konstruktion oder Plattenformat prüfen.");
                    }
                } else {
                    self.preview(ui, w, h);
                }
            });
            ui.allocate_ui_with_layout(vec2(right, h), Layout::top_down(Align::Min), |ui| {
                ui.set_width(right);
                ScrollArea::vertical()
                    .id_salt(("work", self.page))
                    .max_height(h)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_width(right - 17.);
                        match self.page {
                            0 => self.library(ui),
                            1 => self.config(ui),
                            2 => self.materials(ui),
                            _ => {
                                let prev = self.stock;
                                ui.label(bold("Rohplatte · mm", 15.));
                                ui.small("Freies Format · WISA und Garnica verwenden ihre Produktmaße");
                                amount(ui, "Länge mit Faser", &mut self.stock.x, 100, 12000);
                                amount(ui, "Breite", &mut self.stock.y, 100, 12000);
                                amount(ui, "Rand je Seite", &mut self.stock.trim, 0, 100);
                                amount(ui, "Sägefuge · 0,1 mm", &mut self.stock.kerf, 1, 200);
                                if prev != self.stock {
                                    self.sheet = 0;
                                    self.message = None;
                                }
                                ui.small("Rand und Sägefuge gelten für alle Platten.");
                                match self.current.missing_materials(ui,self.stock) {
                                    Ok(true)=>{self.sheet=0;ui.ctx().request_repaint();}
                                    Err(e)=>self.message=Some(Err(e)),
                                    Ok(false)=>()
                                }
                                if let Err(e) = self.stock.layout(&[]) {
                                    ui.colored_label(RED, e);
                                }
                            }
                        }
                    });
            });
        });
        let valid = self.current.rebuild();
        if before != self.current {
            self.message = None;
            if !self.undo {
                if self.history.len() >= 32 {
                    self.history.remove(0);
                }
                self.history.push(before);
            }
        }
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    valid.is_ok() && epoch == self.epoch,
                    Button::new(
                        RichText::new(if self.source.is_some() {
                            "Übernehmen"
                        } else {
                            "Im Plan platzieren"
                        })
                        .color(WHITE),
                    )
                    .fill(crate::app::HAUPT),
                )
                .clicked()
            {
                let mut piece = self
                    .source
                    .clone()
                    .unwrap_or_else(|| Piece::new(Family::Joinery, String::new()));
                match self.current.clone().install(&mut piece) {
                    Ok(()) => action = Action::Use(piece),
                    Err(e) => self.error(e),
                }
            }
            if ui
                .add_enabled(
                    valid.is_ok() && self.stock.layout(&[]).is_ok(),
                    Button::new("Werkstattmappe …"),
                )
                .on_hover_text("Vorlage, Stückliste, Zuschnitt, Bohrungen und DXF pro Teil")
                .clicked()
            {
                if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                    self.message = Some(
                        self.current
                            .pack_with(&dir, self.stock)
                            .map(|p| p.display().to_string()),
                    );
                }
            }
            ui.label(txt("Prüfstand · keine CNC-Freigabe").color(SUB).size(12.));
        });
        if epoch != self.epoch {
            ui.colored_label(RED, "Plan geändert · Möbel erneut öffnen.");
        } else if let Some(msg) = &self.message {
            let label = match msg {
                Ok(s) => s,
                Err(e) => e,
            };
            ui.add(Label::new(txt(label).color(if msg.is_ok() { TEAL } else { RED })).truncate())
                .on_hover_text(label);
        }
        action
    }
}
