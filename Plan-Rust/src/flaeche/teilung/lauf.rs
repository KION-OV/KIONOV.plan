use super::*;
impl Plan {
    pub(crate) fn draw_stair_in_plan(&mut self) {
        let Some(h) = &self.book.house else {
            self.note("Zuerst zwei Geschosse anlegen.", false);
            return;
        };
        // BIM-27: Ist schon eine Treppe dieses Geschosses gewählt, entsteht
        // eine weitere. Sonst wählt der erste Griff die vorhandene Treppe.
        let gewaehlt = self.stair_selected()
            && self.section.panes.picked.as_ref().is_some_and(|s| s.lower == h.active);
        let vorhanden = h.laeufe(h.active).next().map(Stair::kennung);
        if let Some(k) = vorhanden.filter(|_| !gewaehlt) {
            self.pick_model_stair(k);
            self.note("Treppe gewählt. Mit G zeichnest du eine weitere Treppe.", false);
            return;
        }
        if h.active + 1 >= h.levels.len() {
            self.note("Im unteren Geschoss beginnen.", false);
            return;
        }
        // BIM-16: echtes Treppenwerkzeug mit Formen und Feldeingabe.
        self.treppe_starten();
    }
    pub(crate) fn pick_model_stair(&mut self, k: impl Into<crate::treppe::Kennung>) {
        let k = k.into();
        let Some(s) = self
            .book
            .house
            .as_ref()
            .and_then(|h| h.treppe(k))
            .cloned()
        else {
            return;
        };
        self.tool(Tool::Select);
        self.select(None);
        self.section.panes.picked = Some(s);
        self.section.panes.clearance = 0.;
    }
    pub(crate) fn place_hint(&mut self, ui: &mut Ui) {
        let label = match self.section.panes.tool {
            Some(LineTool::Section(None)) => "Schnitt · Anfang",
            Some(LineTool::Section(Some(_))) => "Schnitt · Ende",
            Some(LineTool::Stair(None)) => "Treppe · Antritt",
            Some(LineTool::Stair(Some(_))) => "Treppe · Austritt",
            None => return,
        };
        ui.label(bold(label, 13.).color(TEAL));
        if ui
            .small_button("×")
            .on_hover_text("Abbrechen · Esc")
            .clicked()
        {
            self.section.panes.cancel_tool()
        }
    }
    pub(crate) fn place_model_line(
        &mut self,
        pen: &Painter,
        resp: &Response,
        r: Rect,
        o: Pos2,
        k: f32,
        q: Pt,
    ) {
        let Some(mode) = self.section.panes.tool else {
            return;
        };
        if resp.secondary_clicked() {
            self.section.panes.cancel_tool();
            return;
        }
        if !resp.hovered() && !resp.clicked() {
            return;
        }
        let first = match mode {
            LineTool::Section(a) | LineTool::Stair(a) => a,
        };
        let end = if let Some(a) = first
            .filter(|_| matches!(mode, LineTool::Stair(_)) || resp.ctx.input(|i| i.modifiers.shift))
        {
            axis(a, q)
        } else {
            q
        };
        let pos = o + vec(end) * k;
        pen.circle_stroke(pos, 5., Stroke::new(1.6_f32, TEAL));
        if let Some(start) = first {
            pen.line_segment([o + vec(start) * k, pos], Stroke::new(2_f32, TEAL));
            tag(
                pen,
                r,
                pos + vec2(12., 10.),
                &format!("{:.3} m", start.dist(end)),
                TEAL,
            );
            if matches!(mode, LineTool::Stair(_)) && start.dist(end) > 0.5 {
                crate::treppen_ui::draw_stair(pen, o, k, &self.new_flight(start, end), false, true);
            }
        }
        if resp.clicked() {
            self.accept_model_point(mode, end)
        }
    }
    fn new_flight(&self, start: Pt, end: Pt) -> Stair {
        let mut stair = Stair {
            lower: self.book.index(),
            start,
            end,
            ..Stair::sample()
        };
        if let Some(h) = self
            .book
            .house
            .as_ref()
            .filter(|h| stair.lower + 1 < h.levels.len())
        {
            stair.nr = h.freie_nr(stair.lower);
            stair.rises = (stair.height(h) / 0.18).round().clamp(3., 48.) as usize;
            stair.covered = 0;
            let _ = stair.optimize(h, 2.1);
        }
        stair
    }
    pub(super) fn accept_model_point(&mut self, mode: LineTool, end: Pt) {
        match mode {
            LineTool::Section(None) => self.section.panes.tool = Some(LineTool::Section(Some(end))),
            LineTool::Stair(None) => self.section.panes.tool = Some(LineTool::Stair(Some(end))),
            LineTool::Section(Some(a)) => {
                let line = Axis { a, b: end };
                if line.valid() {
                    self.set_axis(line);
                    self.section.panes.tool = None;
                    self.section.show_line = true;
                } else {
                    self.note("Mindestens 5 cm Abstand.", true)
                }
            }
            LineTool::Stair(Some(a)) => {
                let s = self.new_flight(a, end);
                match self.update_flight(None, Some(s.clone())) {
                    Ok(()) => {
                        self.section.panes.tool = None;
                        self.pick_model_stair(s.kennung());
                    }
                    Err(e) => self.note(e, true),
                }
            }
        }
    }
    pub(super) fn update_flight(
        &mut self,
        old: Option<&Stair>,
        new: Option<Stair>,
    ) -> Result<(), String> {
        if self.proposal.is_some()
            || self.job.is_some()
            || self.st.job.is_some()
            || self.st.edit.as_ref().is_some_and(|e| e.changed())
        {
            return Err("Laufende Änderung zuerst abschließen.".into());
        }
        let k = old.or(new.as_ref()).ok_or("Treppe fehlt.")?.kennung();
        let ix = k.lower;
        let mut book = self.book.clone();
        let h = book.house.as_mut().ok_or("Geschosse fehlen.")?;
        if h.treppe(k) != old
            || ix + 1 >= h.levels.len()
            || new.as_ref().is_some_and(|s| s.kennung() != k)
        {
            return Err("Treppenstand geändert. Lauf neu auswählen.".into());
        }
        h.set_stair(k, new.clone());
        h.stair_log.push(crate::treppe::Log {
            original: old.cloned(),
            applied: new,
            proposed: None,
            task: "Grundriss".into(),
            question: String::new(),
            height: h.z(ix + 1) - h.z(ix),
            clear: h.levels[ix].clear,
        });
        if h.stair_log.len() > 100 {
            h.stair_log.remove(0);
        }
        h.check(&self.doc)?;
        self.try_commit_all(self.doc.clone(), book, false)?;
        self.st.edit = None;
        Ok(())
    }
    pub(crate) fn stair_selected(&self) -> bool {
        !self.perspective
            && !self.ng.agenda
            && self.proposal.is_none()
            && self.section.panes.picked.as_ref().is_some_and(|s| {
                self.book.house.as_ref().is_some_and(|h| {
                    (h.active == s.lower || h.active == s.lower + 1) && h.treppe(s) == Some(s)
                })
            })
    }

    pub(crate) fn stair_properties(&mut self, ui: &mut Ui) {
        let Some(original) = self.section.panes.picked.clone() else {
            return;
        };
        let Some(h) = self.book.house.as_ref() else {
            return;
        };
        let mut s = original.clone();
        let k = s.kennung();
        let lower = s.lower;
        ui.label(bold(
            format!("Treppe · {} → {}{}", h.name(lower), h.name(lower + 1), k.zusatz()),
            16.,
        ));
        ui.label(txt(format!(
            "Steigung {:.1}  ·  Auftritt {:.1} mm",
            s.rise(h) * 1000.,
            s.going() * 1000.
        )
        .replace('.', ",")));
        ui.add_space(6.);
        let mut length = s.len();
        Grid::new(("Laufmaße", k))
            .spacing(vec2(8., 7.))
            .show(ui, |ui| {
                for (name, value, range) in [
                    ("Breite", &mut s.width, 0.4..=4.),
                    ("Länge", &mut length, 0.5..=24.),
                    ("Rand je Seite", &mut s.margin, 0.0..=0.4),
                ] {
                    ui.label(name);
                    ui.add(
                        DragValue::new(value)
                            .range(range)
                            .speed(0.005)
                            .fixed_decimals(3)
                            .suffix(" m"),
                    );
                    ui.end_row();
                }
                ui.label("Steigungen");
                ui.add(DragValue::new(&mut s.rises).range(3..=48));
                ui.end_row();
                ui.label("Überdeckt");
                s.covered = s.covered.min(s.rises - 2);
                ui.add(DragValue::new(&mut s.covered).range(0..=s.rises - 2));
                ui.end_row();
            });
        if (length - original.len()).abs() > 1e-8 {
            s.end = s.start + s.axis() * length;
        }
        if ui.button("Laufrichtung umkehren").clicked() {
            std::mem::swap(&mut s.start, &mut s.end);
        }
        ui.separator();
        ui.label(bold(
            format!("Deckenöffnung · {:.2} m²", s.area()).replace('.', ","),
            14.,
        ));
        ui.label(txt(format!(
            "{:.0} × {:.0} mm  ·  Kopfhöhe {:.3} m",
            (s.width + 2. * s.margin) * 1000.,
            s.at(s.covered).dist(s.end) * 1000.,
            s.air(h)
        )
        .replace('.', ",")));
        let target = &mut self.section.panes.clearance;
        if *target == 0. {
            *target = s.air(h).clamp(1., 4.5);
        }
        let mut adjust = false;
        ui.horizontal_wrapped(|ui| {
            ui.label("Ziel");
            ui.add(
                DragValue::new(target)
                    .range(1.0..=4.5)
                    .speed(0.005)
                    .fixed_decimals(3)
                    .suffix(" m"),
            );
            adjust = ui
                .button("Einpassen")
                .on_hover_text(
                    "Öffnung auf ganze Auftritte begrenzen und die gewünschte Kopfhöhe einhalten.",
                )
                .clicked();
        });
        if adjust {
            if let Err(e) = s.optimize(h, *target) {
                self.note(e, true);
                return;
            }
        }
        ui.separator();
        let cut = ui.button("Schnitt durch Lauf").clicked();
        let mut advanced = false;
        let mut remove = false;
        ui.menu_button("Mehr", |ui| {
            advanced = ui.button("Varianten und KI").clicked();
            remove = ui.button("Treppe entfernen").clicked();
            if remove || advanced {
                ui.close_menu();
            }
        });
        if s != original || remove {
            let next = (!remove).then_some(s);
            match self.update_flight(Some(&original), next.clone()) {
                Ok(()) => self.section.panes.picked = next,
                Err(e) => self.note(e, true),
            }
        } else if cut {
            let link = crate::querschnitt::Link::stair(&self.book, k);
            self.set_linked_axis(s.line(),Some(link));
            self.split_view(None, self.section.panes.horizontal);
            self.pick_model_stair(k);
        } else if advanced {
            self.open_stair(k);
        }
    }
}
