use super::*;
pub(crate) struct View {
    epoch: u64,
    list: Vec<Record>,
    current: usize,
    pub(super) selected: BTreeSet<Scope>,
    query: String,
    draft: Option<Material>,
    loaded: bool,
    message: Option<R<String>>,
}
impl View {
    pub(super) fn shelf() -> Id {
        Id::new("kionov.baustoffe.buero")
    }
    pub(crate) fn new(p: &Plan, ctx: &Context) -> Self {
        let entries = ctx
            .data(|d| d.get_temp::<Vec<Entry>>(Id::new("kionov.library")))
            .unwrap_or_else(Library::examples);
        let mut list = catalog(&p.doc, &p.book, &entries);
        if let Some(cards) = ctx.data(|d| d.get_temp::<std::sync::Arc<Vec<Card>>>(Self::shelf())) {
            for card in cards.iter() {
                let key = card.key();
                if list.iter().all(|r| r.key != key) {
                    list.push(Record {
                        key,
                        uses: Vec::new(),
                    });
                }
            }
        }
        let mut v = Self {
            epoch: p.revision.epoch(),
            list,
            current: 0,
            selected: BTreeSet::new(),
            query: String::new(),
            draft: None,
            loaded: false,
            message: None,
        };
        let start = v
            .list
            .iter()
            .position(|v| !v.uses.is_empty() && v.key.value.role == "MINERAL_WOOL")
            .unwrap_or(0);
        v.select(start);
        v
    }
    fn select(&mut self, index: usize) {
        self.current = index;
        self.draft = None;
        self.loaded = false;
        self.message = None;
        self.selected = self.list[index]
            .uses
            .iter()
            .filter(|u| u.assigned.is_empty() && matches!(u.kind, Scope::Type(_)))
            .map(|u| u.kind)
            .collect()
    }
    fn begin(&mut self) {
        let mut m = self.list[self.current].key.value.clone();
        m.source.clear();
        m.alpha = None;
        self.draft = Some(m);
        self.loaded = false;
        self.message = None;
    }
    fn load(&mut self, card: Card) -> R<()> {
        if card.value.role != self.list[self.current].key.value.role {
            return Err("Die Schichtrolle passt nicht zum gewählten Material.".into());
        }
        self.loaded = true;
        self.draft = Some(card.value);
        self.message = None;
        Ok(())
    }
    fn apply(&mut self, p: &mut Plan, ctx: &Context) -> R<()> {
        let card = Card::new(self.draft.as_ref().ok_or("Baustoff auswählen.")?)?;
        let msg = self.list[self.current].commit(p, self.epoch, &self.selected, &card)?;
        *self = Self::new(p, ctx);
        if let Some(i) = self.list.iter().position(|r| r.key == card.key()) {
            self.select(i);
        }
        self.message = Some(Ok(msg));
        Ok(())
    }
    pub(crate) fn show(&mut self, ui: &mut Ui, p: &mut Plan, size: Vec2) -> bool {
        let mut leave = false;
        let stale = self.epoch != p.revision.epoch();
        ui.horizontal_wrapped(|ui| {
            if ui.button("‹ Bauteile").clicked() {
                leave = true;
            }
            ui.label(bold("Baustoffe", 17.));
            if self.draft.is_none() && ui.button("Büroordner …").clicked() {
                if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                    match Card::scan(&dir) {
                        Err(e) => self.message = Some(Err(e)),
                        Ok((cards, skipped)) => {
                            let count = cards.len();
                            let current = self.list[self.current].key.clone();
                            ui.ctx().data_mut(|d| {
                                d.insert_temp(Self::shelf(), std::sync::Arc::new(cards))
                            });
                            *self = Self::new(p, ui.ctx());
                            if let Some(i) = self.list.iter().position(|r| r.key == current) {
                                self.select(i);
                            }
                            self.message = Some(Ok(format!(
                                "{count} Bürobaustoffe · {skipped} ungültige Dateien übersprungen"
                            )));
                        }
                    }
                }
            }
            if stale {
                ui.label(txt("Plan geändert").color(RED));
                if ui.button("Neu laden").clicked() {
                    *self = Self::new(p, ui.ctx())
                }
            } else if self.draft.is_none()
                && ui
                    .add_enabled(!p.back.is_empty(), Button::new("Zurück"))
                    .on_hover_text("Letzten Projektschritt zurücknehmen")
                    .clicked()
            {
                p.history(false);
                *self = Self::new(p, ui.ctx());
            }
        });
        ui.separator();
        let h = size.y - 88.;
        let left = (size.x * 0.23).clamp(174., 285.);
        let w = size.x - left - 22.;
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(vec2(left, h), Layout::top_down(Align::Min), |ui| {
                ui.set_width(left);
                ui.add(
                    TextEdit::singleline(&mut self.query)
                        .desired_width(left)
                        .hint_text("Name oder Quelle"),
                );
                let q = self.query.to_lowercase();
                let mut next = None;
                ScrollArea::vertical()
                    .id_salt("stoffliste")
                    .max_height(h - 35.)
                    .show(ui, |ui| {
                        for (i, r) in self.list.iter().enumerate() {
                            let m = &r.key.value;
                            let terms = format!("{} {} {} {}", m.name, m.source, m.role, r.key.id)
                                .to_lowercase();
                            if !q.split_whitespace().all(|word| terms.contains(word)) {
                                continue;
                            }
                            let label = m.name.split(" / ").next().unwrap_or(&m.name);
                            if ui
                                .add_enabled(
                                    self.draft.is_none(),
                                    Button::new(label)
                                        .selected(self.current == i)
                                        .truncate()
                                        .min_size(vec2(left - 18., 26.)),
                                )
                                .on_hover_text(format!("{}\n{}\n{}", m.name, m.source, r.key.id))
                                .clicked()
                            {
                                next = Some(i)
                            }
                            let status = if r.uses.is_empty() && r.key.id.starts_with("KM-") {
                                "Büro".into()
                            } else if r.uses.is_empty() {
                                "Bibliothek".into()
                            } else {
                                format!("{} Zuordnungen", r.uses.len())
                            };
                            ui.add(Label::new(txt(status).size(11.).color(SUB)).truncate());
                            ui.add_space(4.);
                        }
                    });
                if let Some(i) = next {
                    self.select(i)
                }
            });
            ui.separator();
            ui.allocate_ui_with_layout(vec2(w, h), Layout::top_down(Align::Min), |ui| {
                ui.set_width(w);
                ScrollArea::vertical()
                    .max_height(h)
                    .id_salt(("stoffdetails", self.current))
                    .show(ui, |ui| {
                        ui.set_width(w - 14.);
                        self.details(ui, p, stale);
                    });
            });
        });
        ui.separator();
        let (s, c) = match &self.message {
            Some(Ok(s)) => (s.as_str(), TEAL),
            Some(Err(e)) => (e.as_str(), RED),
            None => (
                "Auswahl · Achslängen abzgl. Öffnungen · Einzelwände separat auswählen",
                SUB,
            ),
        };
        ui.add(Label::new(txt(s).color(c).size(12.)).truncate())
            .on_hover_text(s);
        leave
    }
    fn details(&mut self, ui: &mut Ui, p: &mut Plan, stale: bool) {
        let m = &self.list[self.current].key.value;
        ui.label(bold(&m.name, 17.));
        ui.label(txt(&m.source).size(12.).color(SUB));
        ui.horizontal_wrapped(|ui| {
            if self.draft.is_none() {
                if ui.button("Variante anlegen").clicked() {
                    self.begin();
                }
                if ui.button("Baustoff laden …").clicked() {
                    if let Some(Err(e)) = Card::pick().map(|r| r.and_then(|card| self.load(card))) {
                        self.message = Some(Err(e))
                    }
                }
            } else if ui.button("Verwerfen").clicked() {
                self.select(self.current)
            }
            if ui
                .button("Datei sichern …")
                .on_hover_text("Einzelbaustoff als .kmat im Büroordner sichern")
                .clicked()
            {
                if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                    self.message = Some(
                        self.draft
                            .as_ref()
                            .map(Card::new)
                            .unwrap_or_else(|| Card::new(&self.list[self.current].key.value))
                            .and_then(|card| card.save(&dir))
                            .map(|path| format!("Gesichert · {}", path.display())),
                    );
                }
            }
        });
        if self.draft.is_none() && !self.list[self.current].uses.is_empty() {
            let old = &self.list[self.current].key.value;
            let mut candidates = self
                .list
                .iter()
                .filter(|r| r.key.value.role == old.role && r.key.value != *old)
                .peekable();
            if candidates.peek().is_some() {
                let mut pick = None;
                ComboBox::from_id_salt("passende-stoffe")
                    .selected_text("Passenden Baustoff wählen")
                    .width(ui.available_width() - 12.)
                    .show_ui(ui, |ui| {
                        for r in candidates {
                            let m = &r.key.value;
                            if ui
                                .selectable_label(
                                    false,
                                    format!("{} · λ {} · ρ {}", m.name, m.lambda, m.rho),
                                )
                                .on_hover_text(&m.source)
                                .clicked()
                            {
                                pick = Some(m.clone());
                            }
                        }
                    });
                if let Some(m) = pick {
                    self.draft = Some(m);
                    self.loaded = true;
                    self.message = None;
                }
            }
        }
        let r = &self.list[self.current];
        let old = &r.key.value;
        if let Some(ref mut draft) = self.draft {
            if self.loaded {
                ui.label(bold(format!("Datei · {}", draft.name), 14.));
                ui.label(txt(&draft.source));
            } else {
                super::super::baustoff::fields(ui, draft);
            }
        }
        let next = self.draft.as_ref().unwrap_or(old);
        ui.horizontal_wrapped(|ui| {
            for (field, a, b, unit) in [
                ("λ", old.lambda, next.lambda, "W/(m·K)"),
                ("ρ", old.rho, next.rho, "kg/m³"),
                ("c", old.cp, next.cp, "J/(kg·K)"),
                ("μ", old.mu, next.mu, ""),
            ] {
                let numbers = if a == b {
                    format!("{a}")
                } else {
                    format!("{a} → {b}")
                };
                ui.label(
                    txt(format!("{field} {} {unit}", numbers.replace('.', ",")))
                        .color(if a == b { SUB } else { TEAL })
                        .size(13.),
                );
            }
        });
        ui.separator();
        if r.uses.is_empty() {
            ui.label(txt(
                "Noch nicht zugeordnet. Im Wandaufbau eine passende Schicht wählen.",
            ));
            return;
        }
        for u in &r.uses {
            let mut selected = self.selected.contains(&u.kind);
            let label = format!(
                "{}  ·  {} mm  ·  Achse {} m³",
                u.title,
                if u.faces == 2 {
                    format!("2 × {}", fmt(u.mm))
                } else {
                    fmt(u.mm)
                },
                fmt(u.volume())
            );
            if ui
                .add_enabled(u.assigned.is_empty(), Checkbox::new(&mut selected, label))
                .changed()
            {
                if selected {
                    self.selected.insert(u.kind);
                } else {
                    self.selected.remove(&u.kind);
                }
            }
            if !u.assigned.is_empty() {
                ui.label(txt(format!("Fachzuordnung prüfen · Wand {:?}", u.assigned)).color(RED));
            }
            if !u.local.is_empty() {
                ui.label(txt(format!("Lokal ausgenommen · Wand {:?}", u.local)).color(SUB));
            }
            let walls = u
                .walls
                .iter()
                .map(|(id, ix, _)| format!("{} W-{id:02}", p.book.level_name(*ix)))
                .collect::<Vec<_>>()
                .join("   ");
            ui.add(
                Label::new(
                    txt(format!("{} m²   ·   {walls}", fmt(u.area())))
                        .size(12.)
                        .color(SUB),
                )
                .truncate(),
            )
            .on_hover_text(walls);
            let spec = match u.kind {
                Scope::Type(id) => p
                    .book
                    .types
                    .definitions
                    .get(&id)
                    .and_then(|def| def.assembly.as_ref())
                    .map(Assembly::spec),
                Scope::Single(id) => p.book.walls.get(&id).cloned(),
            };
            if let Some(s) = spec {
                let (rect, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 14.), Sense::hover());
                let mut x = rect.left();
                for (i, (_, label, mm)) in s.layers().into_iter().enumerate() {
                    if mm <= 0. {
                        continue;
                    }
                    let label = s.layer_material(i).map_or(
                        if i == 0 && s.partition() {
                            "Innenputz"
                        } else {
                            label
                        },
                        |m| m.name.as_str(),
                    );
                    let width = rect.width() * mm / s.total();
                    let band = Rect::from_min_size(pos2(x, rect.top()), vec2(width, rect.height()));
                    ui.painter().rect_filled(
                        band,
                        0.,
                        if (u.layer == i || u.faces == 2 && i == 0) && selected {
                            TEAL
                        } else {
                            [SUB, SOFT, EDGE, SUB][i]
                        },
                    );
                    ui.interact(band, ui.id().with((u.kind, i)), Sense::hover())
                        .on_hover_text(format!("{label} · {mm} mm"));
                    x += width;
                }
            }
            ui.add_space(6.);
        }
        let (n, v) = r.totals(&self.selected);
        let mass = if old.rho == next.rho {
            fmt(v * old.rho)
        } else {
            format!("{} → {}", fmt(v * old.rho), fmt(v * next.rho))
        };
        ui.label(txt(format!("{n} Wände · Achse {} m³ · {mass} kg", fmt(v))).size(13.));
        if let Some(model) = r.model(&self.selected) {
            let kg = if old.rho == next.rho {
                fmt(model * old.rho)
            } else {
                format!("{} → {}", fmt(model * old.rho), fmt(model * next.rho))
            };
            ui.label(bold(format!("Modell {} m³ · {kg} kg",fmt(model)),14.).color(TEAL)).on_hover_text("Schichtkörper mit Anschlüssen und Öffnungen. Sturzbereiche und Deckenränder zählen separat.");
        } else {
            ui.label(txt("Modellvolumen nicht vollständig verfügbar.").color(RED));
        }
        if self.draft.is_some() {
            ui.label(
                txt("Dicken bleiben erhalten. Schalldämmung des bisherigen Aufbaus entfällt.")
                    .size(12.)
                    .color(SUB),
            );
            let valid = !stale && !self.selected.is_empty() && old != next;
            if ui
                .add_enabled(
                    valid,
                    Button::new(RichText::new("Material ersetzen").color(WHITE)).fill(crate::app::HAUPT),
                )
                .clicked()
            {
                if let Err(e) = self.apply(p, ui.ctx()) {
                    self.message = Some(Err(e))
                }
            }
        }
    }
}
