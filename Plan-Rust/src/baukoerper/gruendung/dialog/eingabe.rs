use super::*;
fn number(ui: &mut Ui, n: &mut f64, lo: f64, hi: f64, w: f32, s: &str) -> bool {
    let k = if s == " mm" { 1000. } else { 1. };
    let mut raw = *n * k;
    let digits = if s == " m" { 3 } else { 2 };
    let step = if s == " m" {
        0.005
    } else if s == "°" {
        0.25
    } else {
        1.
    };
    let view = DragValue::new(&mut raw)
        .range(lo * k..=hi * k)
        .max_decimals(digits)
        .speed(step)
        .suffix(s)
        .custom_parser(move |t| {
            t.trim()
                .trim_end_matches(s.trim())
                .trim()
                .replace(',', ".")
                .parse::<f64>()
                .ok()
                .filter(|x| x.is_finite())
        });
    let changed = ui.add_sized(vec2(w, 27.), view).changed();
    if changed && raw.is_finite() {
        *n = raw / k;
        true
    } else {
        false
    }
}
fn field(ui: &mut Ui, t: &str, n: &mut f64, lo: f64, hi: f64, s: &str) -> bool {
    let w = ui.available_width();
    ui.horizontal(|ui| {
        ui.add_sized(
            vec2((w - 145.).max(122.), 26.),
            Label::new(txt(t).size(13.5).color(SUB)).truncate(),
        );
        number(ui, n, lo, hi, 126., s)
    })
    .inner
}
fn coords(ui: &mut Ui, t: &str, v: &mut Pt) -> bool {
    let w = ((ui.available_width() - 98.) * 0.5).min(162.);
    ui.horizontal(|ui| {
        ui.add_sized(vec2(57., 26.), Label::new(txt(t).color(SUB).size(13.)));
        let a = number(ui, &mut v.x, -1e6, 1e6, w, " m");
        let b = number(ui, &mut v.y, -1e6, 1e6, w, " m");
        a || b
    })
    .inner
}
fn datum(ui: &mut Ui, b: &Book, k: &Base) -> Option<Base> {
    let d = k.resolve(b).ok()?;
    let name = |q: &Datum| format!("{}  ·  {}", q.title, height(q.z));
    let mut chosen = None;
    egui::ComboBox::from_id_salt("platte")
        .selected_text(name(&d))
        .width(ui.available_width() - 3.)
        .truncate()
        .show_ui(ui, |ui| {
            for q in choices(b) {
                if ui.selectable_label(&q.key == k, name(&q)).clicked() {
                    chosen = Some(q.key)
                }
            }
        });
    chosen
}
impl Pad {
    pub(super) fn selector(&mut self, ui: &mut Ui) {
        let s = self.active().map_or_else(
            |_| "Fundament wählen".into(),
            |f| format!("{}   ·   {}", f.label, f.form.name()),
        );
        let mut next = None;
        egui::ComboBox::from_id_salt("fundament")
            .selected_text(s)
            .width(ui.available_width() - 3.)
            .truncate()
            .show_ui(ui, |ui| {
                for (ix, f) in self.draft.data.items.iter().enumerate() {
                    if ui
                        .selectable_label(
                            self.selected == Some(ix),
                            format!("{:02}   {}  ·  {}", ix + 1, f.label, mm(f.length())),
                        )
                        .clicked()
                    {
                        next = Some(ix)
                    }
                }
            });
        if let Some(ix) = next {
            self.choose(ix)
        }
    }
    pub(super) fn tool(&mut self, t: Tool) {
        self.clear();
        self.reset_touch();
        self.view = View::Plan;
        self.tool = t;
        self.page = Page::Draw;
        self.side = false;
    }
    pub(super) fn insert(&mut self, ix: usize) {
        self.choose(ix);
        self.reset_touch();
        self.page = Page::Measures;
        self.top = true;
        self.info = "Im Entwurf ergänzt. Maße und Bezug prüfen.".into();
    }
    fn fixture_visible(&self) -> bool {
        self.original.data.is_empty()
            && self.draft.data.is_empty()
            && self.backing.house.is_some()
            && self
                .backing
                .volumes
                .bodies
                .iter()
                .any(|q| q.kind == Kind::Slab && q.label == "Bodenplatte Anbau")
    }
    pub(super) fn draw_menu(&mut self, ui: &mut Ui, p: &mut Plan) {
        title(ui, "Bezug");
        if let Some(k) = datum(ui, &self.backing, &self.base) {
            self.base = k;
            self.reset_touch();
            self.selected = None;
            self.clear();
            self.reset_camera();
            self.view = View::Plan
        }
        let Ok(at) = self.base.resolve(&self.backing) else {
            hint(ui, "Bezug fehlt.");
            return;
        };
        if at.is_plate() {
            let mark = self.draft.data.is_base(&self.base);
            let fresh = self
                .draft
                .plates
                .iter()
                .any(|q| Base::body(&q.id) == self.base);
            hint(
                ui,
                format!(
                    "Unterkante {}   ·   {}   ·   {}",
                    height(at.z),
                    mm(at.thick),
                    vol(at.concrete())
                ),
            );
            if button(
                ui,
                226.,
                if !mark {
                    "Als Bodenplatte zuordnen"
                } else if fresh {
                    "Neue Platte entfernen"
                } else {
                    "Zuordnung lösen"
                },
                false,
            )
            .clicked()
            {
                self.clear();
                if mark {
                    let ok = self.draft.unmark(&self.base);
                    if let Err(e) = ok {
                        self.error = e
                    } else {
                        self.refresh(p);
                        self.no_objects()
                    }
                } else {
                    self.draft.mark(&self.base)
                }
            }
        } else {
            hint(ui, "Höhenbezug zum Fertigboden. Keine Platte zugeordnet.")
        }
        ui.add_space(4.);
        ui.separator();
        let col = ((ui.available_width() - 12.) / 2.).min(201.);
        for pair in [
            [(Tool::Move, "Auswählen"), (Tool::Tie, "Unter Wand")],
            [(Tool::Strip, "Streifen"), (Tool::Pad, "Einzelfundament")],
            [(Tool::Plate, "Neue Platte"), (Tool::Axis, "Schnitt setzen")],
        ] {
            ui.horizontal(|ui| {
                for (t, name) in pair {
                    if ui
                        .add_enabled_ui(t != Tool::Axis || !self.draft.data.is_empty(), |ui| {
                            button(ui, col, name, t == self.tool)
                        })
                        .inner
                        .clicked()
                    {
                        self.tool(t)
                    }
                }
            });
        }
        if self.tool == Tool::Tie {
            if let Some(w) = p.sel.and_then(|id| {
                plan(&p.doc, &self.backing, at.level)
                    .items
                    .iter()
                    .find(|q| q.id == id && q.kind == Drawing::Wall)
            }) {
                if button(ui, 253., &format!("An Wand #{} setzen", w.id), false).clicked() {
                    match self.draft.along(&self.backing, &self.base, w) {
                        Ok(i) => self.insert(i),
                        Err(e) => self.error = e,
                    }
                }
            }
        }
        if self.tool == Tool::Plate {
            field(ui, "Dicke", &mut self.plate_depth, 0.05, 3., " mm");
            field(ui, "OK ab Fertigboden", &mut self.offset, -50., 50., " m");
        }
        hint(ui, self.tool_hint());
        ui.checkbox(&mut self.guide, "Punkte und 5-cm-Raster fangen");
        if self.fixture_visible() && button(ui, 235., "Wohnhaus einrichten", false).clicked() {
            self.clear();
            match self.draft.reference(p) {
                Ok(()) => {
                    self.choose(1);
                    self.reset_camera();
                    self.reset_touch();
                    self.side = false;
                    self.info = "Beispiel mit 2 Platten und 3 Fundamenten.".into()
                }
                Err(e) => self.error = e,
            }
        }
        if !self.draft.data.items.is_empty() {
            ui.separator();
            title(ui, "Fundamente");
            let mut select = None;
            for (i, f) in self.draft.data.items.iter().enumerate() {
                let name = format!("{:02}   ·   {}   ·   {}", i + 1, f.label, vol(f.volume()));
                if ui
                    .selectable_label(Some(i) == self.selected, txt(name).size(13.5))
                    .clicked()
                {
                    select = Some(i)
                }
            }
            if let Some(i) = select {
                self.choose(i);
                self.reset_touch();
                self.page = Page::Measures
            }
        }
        if !self.draft.data.is_empty() {
            ui.separator();
            title(ui, "Schnitt A–A");
            let mut axis = self.draft.data.axis(&self.backing);
            let a = coords(ui, "A", &mut axis[0]);
            let b = coords(ui, "A′", &mut axis[1]);
            if a || b {
                self.draft.data.section = Some(axis);
                self.clear()
            }
            ui.horizontal_wrapped(|ui| {
                if ui.button("Automatisch").clicked() {
                    self.draft.data.section = None;
                    self.clear()
                }
                if ui.button("Richtung umkehren").clicked() {
                    axis.swap(0, 1);
                    self.draft.data.section = Some(axis);
                    self.clear()
                }
            });
        }
    }
    fn no_objects(&mut self) {
        if self.draft.data.bases.is_empty() && self.draft.data.items.is_empty() {
            self.draft.data.section = None;
            self.view = View::Plan
        }
    }
    pub(super) fn measures(&mut self, ui: &mut Ui, p: &Plan) {
        self.selector(ui);
        let Some(ix) = self.selected.filter(|i| *i < self.draft.data.items.len()) else {
            hint(
                ui,
                "Zeichne zuerst im Plan oder wähle ein Fundament aus der Liste.",
            );
            if button(ui, 170., "Zum Zeichnen", false).clicked() {
                self.page = Page::Draw;
                self.view = View::Plan
            }
            return;
        };
        let old = self.draft.data.items[ix].clone();
        let mut f = old.clone();
        ui.add(
            TextEdit::singleline(&mut f.label)
                .char_limit(68)
                .desired_width(f32::INFINITY)
                .hint_text("Bezeichnung"),
        );
        if let Some(base) = datum(ui, &self.backing, &f.base) {
            f.base = base
        }
        let (Ok(d), Ok(z)) = (f.base.resolve(&self.backing), f.top(&self.backing)) else {
            return;
        };
        hint(
            ui,
            format!(
                "OK {}   ·   tiefste Sohle {}   ·   {}",
                height(z),
                height(z - f.lowest()),
                vol(f.volume())
            ),
        );
        field(ui, "Breite", &mut f.width, 0.08, 100., " mm");
        field(
            ui,
            if f.steps.is_empty() {
                "Höhe"
            } else {
                "Höhe am Anfang"
            },
            &mut f.depth,
            0.08,
            50.,
            " mm",
        );
        field(
            ui,
            if d.is_plate() {
                "Unter Platte"
            } else {
                "Unter Fertigboden"
            },
            &mut f.drop,
            0.,
            200.,
            " mm",
        );
        if f.form == Form::Strip {
            ui.separator();
            title(ui, "Abtreppung");
            if !f.steps.is_empty() {
                hint(ui, "Abstand von A   ·   Gesamthöhe   ·   Stufe")
            }
            let mut remove = None;
            for (i, v) in f.steps.iter_mut().enumerate() {
                let w = ((ui.available_width() - 114.) / 2.).min(144.);
                ui.horizontal(|ui| {
                    number(ui, &mut v.at, 0., 5000., w, " mm");
                    number(ui, &mut v.depth, 0.08, 50., w, " mm");
                    if ui
                        .button(format!("{} löschen", i + 1))
                        .on_hover_text(format!("Stufe {} entfernen", i + 1))
                        .clicked()
                    {
                        remove = Some(i)
                    }
                });
            }
            if let Some(i) = remove {
                f.steps.remove(i);
            }
            if ui
                .add_enabled(f.steps.len() < 48, Button::new("Stufe ergänzen"))
                .clicked()
            {
                let mut span = (0., 0., 0.);
                let mut a = 0.;
                let mut depth = f.depth;
                for (station, m) in f
                    .steps
                    .iter()
                    .map(|q| (q.at, q.depth))
                    .chain([(f.length(), 0.)])
                {
                    if station - a > span.1 - span.0 {
                        span = (a, station, depth)
                    }
                    a = station;
                    depth = m;
                }
                if span.1 - span.0 < 0.10 - EPS {
                    self.error = "Für die neue Stufe fehlen 100 mm Platz.".into()
                } else {
                    let at = ((span.0 + span.1) * 500.).round() / 1000.;
                    let depth = if span.2 <= 49.8 {
                        span.2 + 0.20
                    } else {
                        span.2 - 0.20
                    };
                    f.steps.push(Step { at, depth });
                    f.steps.sort_by(|u, v| u.at.total_cmp(&v.at))
                }
            }
        }
        ui.separator();
        if let Some(t) = &mut f.tie {
            title(ui, &format!("Wandachse #{}", t.number));
            field(ui, "Abstand A", &mut t.start, -100., 5000., " mm");
            field(ui, "Abstand B", &mut t.end, -100., 5000., " mm");
            field(ui, "Quer zur Achse", &mut t.side, -100., 5000., " mm");
            hint(ui, "Positive Randabstände verkürzen das Fundament.");
            if button(ui, 185., "Wandbindung lösen", false).clicked() {
                f.tie = None
            }
        } else {
            title(ui, "Freie Achse");
            let mut center = f.center();
            let mut len = f.length();
            let u = f.tangent();
            let mut angle = u.y.atan2(u.x).to_degrees();
            let a = coords(ui, "Mitte", &mut center);
            let b = field(ui, "Länge", &mut len, 0.10, 5000., " mm");
            let c = field(ui, "Richtung", &mut angle, -360., 360., "°");
            if a || b || c {
                f.oriented(center, len, angle.to_radians())
            }
            if f.form == Form::Strip {
                coords(ui, "A", &mut f.a);
                coords(ui, "B", &mut f.b);
            }
        }
        if f != old {
            self.clear();
            match f.relink(&p.doc, &self.backing) {
                Ok(()) => {
                    self.draft.mark(&f.base);
                    self.base = f.base.clone();
                    self.draft.data.items[ix] = f.clone();
                }
                Err(e) => self.error = e,
            }
        }
        if let Err(e) = self.draft.data.items[ix].check() {
            hint(ui, e)
        }
        if let Some(q) = self.orders.iter().find(|q| q.after.id == old.id) {
            title(ui, "Auftrag");
            hint(ui, q.explain());
            if q.after != f {
                hint(ui, "Im Anschluss wurden Maße oder Zuordnungen geändert.")
            }
        }
        ui.separator();
        if ui.button(txt("Fundament entfernen").color(RED)).clicked() {
            self.draft.data.items.remove(ix);
            self.orders.retain(|q| q.after.id != old.id);
            self.selected = None;
            self.page = Page::Draw;
            self.view = View::Plan;
            self.clear();
            self.no_objects();
            self.reset_touch();
            self.top = true;
        }
    }
}
