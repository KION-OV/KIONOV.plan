use crate::{app::*, bedienung::key, detail::*, kern::*, papier::Bild, symbol::icon};
use eframe::egui::*;

pub(crate) fn button(ui: &mut Ui, width: f32, label: &str, primary: bool) -> Response {
    ui.add_sized(
        vec2(width, 34.),
        Button::new(
            RichText::new(label)
                .font(sem(13.))
                .color(if primary { WHITE } else { INK }),
        )
        .corner_radius(9)
        .fill(if primary { crate::app::HAUPT } else { PAPER })
        .stroke(Stroke::new(1f32, if primary { crate::app::HAUPT } else { EDGE })),
    )
}
fn chip(ui: &mut Ui, label: &str, on: bool) -> bool {
    let bg = if on { SOFT } else { PAPER };
    ui.add(
        Button::new(bold(label, 12.).color(if on { TEAL } else { SUB }))
            .fill(bg)
            .stroke(Stroke::NONE)
            .corner_radius(9),
    )
    .clicked()
}
fn group(ui: &mut Ui, label: &str, info: &str) {
    ui.add_space(3.);
    ui.horizontal(|ui| {
        ui.label(bold(label, 14.));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(txt(info));
        });
    });
}
fn technical_question(check: &str, window: bool) -> &str {
    let q = check.to_lowercase();
    if q.is_empty()
        || [
            "zulässig",
            "grenzwert",
            "wertebereich",
            "innerhalb des",
            "[",
            "eingabegrenz",
            "limits",
        ]
        .iter()
        .any(|w| q.contains(w))
    {
        if window {
            "Wie schließen die seitlichen Endstücke der Fensterbank an die Laibung und die Abdichtung an?"
        } else {
            "Wie wird die Abdichtung am Übergang von der Bodenplatte zum Sockel weitergeführt?"
        }
    } else {
        check
    }
}
fn fields(ui: &mut Ui, s: &mut Spec, was: &Spec, keys: &[usize]) {
    for pair in keys.chunks(2) {
        ui.columns(2, |cols| {
            for (j, &k) in pair.iter().enumerate() {
                let u = &mut cols[j];
                let (_, label, l, h) = FIELDS[k];
                let different = was.get(k) != s.get(k);
                u.spacing_mut().item_spacing.y = 3.;
                u.label(if different {
                    bold(label, 12.).color(TEAL)
                } else {
                    txt(label)
                });
                let unit = if k == 10 { "°" } else { " mm" };
                let v = DragValue::new(s.value(k))
                    .range(l..=h)
                    .clamp_existing_to_range(false)
                    .speed(if k == 10 { 0.1 } else { 0.5 })
                    .max_decimals(if k == 10 { 1 } else { 0 })
                    .suffix(unit)
                    .custom_parser(|t| {
                        t.trim()
                            .replace(',', ".")
                            .parse::<f64>()
                            .ok()
                            .filter(|v| v.is_finite())
                    });
                u.add_sized(vec2(u.available_width(), 27.), v)
                    .on_hover_text(format!(
                        "Modellwert {}{}  ·  Ziehen oder klicken und tippen",
                        was.get(k),
                        unit
                    ));
            }
        });
    }
}
pub(crate) fn layers(ui: &mut Ui, s: &Spec) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.), Sense::hover());
    let p = ui.painter();
    let mut x = r.left();
    for (mm, c) in [
        (s.outside, Color32::from_rgb(180, 195, 204)),
        (s.insulation, Color32::from_rgb(246, 227, 183)),
        (s.core, s.material().rgb()),
        (s.inside, Color32::from_rgb(175, 190, 197)),
    ] {
        let w = r.width() * mm / s.total();
        let a = Rect::from_min_size(pos2(x, r.top()), vec2(w, r.height()));
        p.rect_filled(a, 0, c);
        p.rect_stroke(
            a,
            0,
            Stroke::new(0.7f32, Color32::from_rgb(150, 162, 165)),
            StrokeKind::Inside,
        );
        if w > 40. {
            p.text(
                a.center(),
                Align2::CENTER_CENTER,
                format!("{mm}"),
                sem(12.),
                INK,
            );
        }
        x += w;
    }
}
fn map(ui: &mut Ui, d: &Doc, id: u32) -> Option<u32> {
    let (r, response) = ui.allocate_exact_size(vec2(94., 62.), Sense::click());
    let p = ui.painter_at(r);
    p.rect_filled(r, 5, PAPER);
    let mut ext = Rect::NOTHING;
    let pt = |p: Pt| pos2(p.x as f32, p.y as f32);
    for i in d.items.iter().filter(|i| i.kind == Kind::Wall) {
        ext.extend_with(pt(i.a));
        ext.extend_with(pt(i.b))
    }
    if !ext.is_finite() {
        return None;
    }
    let k =
        ((r.width() - 16.) / ext.width().max(0.1)).min((r.height() - 14.) / ext.height().max(0.1));
    let m = |a: Pt| r.center() + (pt(a) - ext.center()) * k;
    let mut next = None;
    for i in d.items.iter().filter(|i| i.kind == Kind::Wall) {
        p.line_segment([m(i.a), m(i.b)], Stroke::new(1.7f32, SUB));
    }
    for i in d.items.iter().filter(|i| i.kind.is_opening()) {
        p.line_segment(
            [m(i.a), m(i.b)],
            Stroke::new(1.8f32, Color32::from_rgb(160, 207, 218)),
        );
    }
    if let Some(i) = find(d, id) {
        let at = m((i.a + i.b) * 0.5);
        p.line_segment([m(i.a), m(i.b)], Stroke::new(3.2f32, TEAL));
        p.circle_filled(at, 5.5, TEAL);
        p.circle_filled(at, 2.4, WHITE);
    }
    if response.clicked() {
        if let Some(at) = response.interact_pointer_pos() {
            let v = ext.center() + (at - r.center()) / k;
            next = crate::kern::hit(d, Pt::new(v.x as f64, v.y as f64), (4. / k) as f64)
                .filter(|id| Basis::read(d, *id).is_some());
        }
    }
    response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text("Wand oder Fenster im Grundriss anklicken");
    next
}
impl Plan {
    pub fn auto_switch(&mut self, ui: &mut Ui) {
        // UX-06: verständlicher Name statt „KI parallel“.
        let mut auto = self.ng.auto;
        if ui.toggle_value(&mut auto,"Details automatisch").on_hover_text("Neue und geänderte Fenster und Wände automatisch zur Detailausarbeitung vormerken. Vor dem Übernehmen prüfst du jeden Entwurf.").changed() {
            self.details_automatisch(auto);
        }
    }
    /// Schaltet die automatische Detailausarbeitung beim Zeichnen.
    pub(crate) fn details_automatisch(&mut self, an: bool) {
        self.ng.auto = an;
        if !an { self.ng.stop_automatic() }
        self.note(if an {"Details werden beim Zeichnen vorgemerkt. Zeichne eine Wand oder ein Fenster."} else {"Automatische Detailausarbeitung aus. Bereits laufende Arbeit kannst du im Auftrag abbrechen."}, false);
    }
    pub fn task_button(&mut self, ui: &mut Ui) {
        let pending = self.ng.drafts.len();
        let s = if let Some(w) = &self.ng.busy {
            format!("KI  ·  {} s", w.start.elapsed().as_secs())
        } else if self.ng.paused && !self.ng.queue.is_empty() {
            format!("{} pausiert", self.ng.queue.len())
        } else if pending > 0 {
            format!("{pending} zur Prüfung")
        } else if !self.ng.queue.is_empty() {
            format!("{} in Arbeit", self.ng.queue.len())
        } else if self.detailauftraege_offen() > 0 {
            format!("{} zu prüfen", self.detailauftraege_offen()) // DET-01
        } else {
            "Detailaufträge".into()
        };
        if key(
            ui,
            130.,
            34.,
            "ai",
            &s,
            self.ng.agenda || self.ng.busy.is_some() || pending > 0 || self.detailauftraege_offen() > 0,
            false,
        )
        .clicked()
        {
            self.ng.agenda = !self.ng.agenda;
        }
    }
    pub fn tasks(&mut self, ui: &mut Ui) {
        group(ui, "Detailaufträge", "lokal");
        self.detailauftraege_liste(ui); // DET-01
        if button(
            ui,
            ui.available_width(),
            "Detailserie planen und prüfen",
            true,
        )
        .clicked()
        {
            self.open_campaign();
        }
        if ui
            .checkbox(&mut self.ng.auto, "Beim Zeichnen mitarbeiten")
            .changed()
            && !self.ng.auto
        {
            self.ng.stop_automatic()
        }
        ui.label(txt("Die KI bereitet Änderungen an neu gezeichneten oder verschobenen Fenstern und massiven Wänden vor. Du entscheidest über jeden Vorschlag."));
        if let Some(w) = &self.ng.busy {
            ui.separator();
            ui.label(
                bold(
                    format!(
                        "{}   ·   {} s",
                        w.original.base.title(),
                        w.start.elapsed().as_secs()
                    ),
                    14.,
                )
                .color(TEAL),
            );
            ui.label(txt(&w.original.request));
            if ui.button("Auftrag abbrechen").clicked() {
                self.cancel_detail()
            }
        }
        if !self.ng.queue.is_empty() {
            let count = self.ng.queue.len();
            let batches = self
                .ng
                .queue
                .iter()
                .map(|id| self.ng.group_of(*id))
                .collect::<std::collections::BTreeSet<_>>()
                .len();
            let state = if self.ng.paused {
                "pausiert"
            } else {
                "vorgemerkt"
            };
            ui.label(
                bold(
                    format!(
                        "{count} {state}   ·   {} {}",
                        batches,
                        if batches == 1 { "Gruppe" } else { "Gruppen" }
                    ),
                    13.,
                )
                .color(TEAL),
            );
            ui.horizontal_wrapped(|ui| {
                if ui
                    .button(if self.ng.paused {
                        "Warteliste starten"
                    } else {
                        "Pausieren"
                    })
                    .clicked()
                {
                    self.ng.paused = !self.ng.paused;
                    self.ng.single = None;
                    ui.ctx().request_repaint();
                }
                if ui.button("Liste leeren").clicked() {
                    self.ng.clear_queue()
                }
            });
        }
        ui.separator();
        if self.ng.drafts.is_empty() && self.ng.queue.is_empty() {
            ui.label(txt("Keine offenen Vorschläge."));
        }
        let mut list = self
            .ng
            .drafts
            .keys()
            .chain(self.ng.queue.iter())
            .map(|&id| {
                let title = self
                    .ng
                    .drafts
                    .get(&id)
                    .or_else(|| self.ng.briefs.get(&id))
                    .map(|d| d.base.code())
                    .unwrap_or_else(|| format!("#{id}"));
                (
                    self.ng.group_of(id),
                    id,
                    format!("{} · {title}", self.book.level_name(self.book.level(id))),
                    self.job_label(id),
                )
            })
            .collect::<Vec<_>>();
        list.sort_by_key(|r| r.0);
        ScrollArea::vertical().id_salt("Aufträge").show(ui, |ui| {
            let mut last_group = 0;
            for (group, id, title, t) in list {
                if group != 0 && group != last_group {
                    ui.add_space(4.);
                    ui.label(bold(format!("Gruppe {group}"), 12.).color(TEAL));
                    last_group = group;
                }
                ui.horizontal(|ui| {
                    if button(
                        ui,
                        ui.available_width() - 45.,
                        &format!("{title}   ·   {t}"),
                        false,
                    )
                    .clicked()
                    {
                        self.open_detail(id)
                    }
                    if key(ui, 32., 32., "close", "", false, false)
                        .on_hover_text("Auftrag oder Entwurf verwerfen")
                        .clicked()
                    {
                        self.ng.forget(id);
                    }
                });
            }
        });
        if ui.button("Zurück zu den Eigenschaften").clicked() {
            self.ng.agenda = false
        }
    }
    fn detail_bar(&mut self, c: &Context, b: &Basis, s: &Spec) {
        TopBottomPanel::top("Anschluesse")
            .exact_height(72.)
            .frame(
                Frame::new()
                    .fill(WHITE)
                    .stroke(Stroke::new(1f32, EDGE))
                    .inner_margin(Margin::symmetric(13, 0)),
            )
            .show(c, |ui| {
                ui.horizontal_centered(|ui| {
                    let w = ((ui.available_width() - 250.) / 5.).clamp(115., 177.);
                    if self.book.house.is_some() {
                        ui.label(bold(self.book.level_name(self.book.index()), 13.).color(TEAL));
                    }
                    for cut in self.book.menus(b) {
                        let active = self.ng.cut == cut;
                        let enabled = !cut.opening() || b.window();
                        let (r, resp) = ui.allocate_exact_size(vec2(w, 54.), Sense::click());
                        let p = ui.painter_at(r);
                        if active || resp.hovered() && enabled {
                            p.rect_filled(r, 7, if active { SOFT } else { PAPER });
                        }
                        let wide = w >= 140.;
                        if wide && enabled {
                            let rect = Rect::from_center_size(
                                r.left_center() + vec2(34., 0.),
                                vec2(61., 40.26),
                            );
                            p.rect_filled(rect, 3, WHITE);
                            crate::anschlusskante::bild(cut, s, b, &self.book).paint(&p, rect, true);
                        }
                        let x = r.left() + if wide { 69. } else { 13. };
                        p.text(
                            pos2(x, r.center().y - 10.),
                            Align2::LEFT_CENTER,
                            format!("D {}", cut.code()),
                            sem(10.5),
                            if active { TEAL } else { SUB },
                        );
                        p.text(
                            pos2(x, r.center().y + 9.),
                            Align2::LEFT_CENTER,
                            cut.name(),
                            sem(12.5),
                            if !enabled {
                                Color32::GRAY
                            } else if active {
                                TEAL
                            } else {
                                INK
                            },
                        );
                        if enabled {
                            if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                self.ng.view(cut)
                            }
                        } else {
                            resp.on_hover_text("Wähle ein Fenster für diesen Schnitt.");
                        }
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        self.task_button(ui);
                        for redo in [true, false] {
                            ui.add_enabled_ui(
                                if redo {
                                    !self.future.is_empty()
                                } else {
                                    !self.back.is_empty()
                                },
                                |ui| {
                                    if key(
                                        ui,
                                        32.,
                                        30.,
                                        if redo { "redo" } else { "undo" },
                                        "",
                                        false,
                                        false,
                                    )
                                    .on_hover_text(if redo {
                                        "Wiederholen"
                                    } else {
                                        "Übernahme rückgängig"
                                    })
                                    .clicked()
                                    {
                                        self.history(redo)
                                    }
                                },
                            );
                        }
                        if ui.available_width() > 111. {
                            self.auto_switch(ui)
                        }
                    });
                });
            });
    }
    fn detail_prompt(&mut self, c: &Context, b: &Basis) {
        TopBottomPanel::bottom("Detail-KI").exact_height(68.).frame(Frame::new().fill(WHITE).stroke(Stroke::new(1f32,EDGE)).inner_margin(Margin::symmetric(16,0))).show(c,|ui|{
 ui.horizontal_centered(|ui|{
 let (r,_)=ui.allocate_exact_size(vec2(26.,30.),Sense::hover());icon(ui.painter(),r.center(),"ai",TEAL);ui.label(bold("Detail-KI",14.));ui.add_space(5.);
 if let Some(w)=&self.ng.busy{
 ui.label(bold(format!("{}   ·   {} s",w.original.base.title(),w.start.elapsed().as_secs()),13.).color(TEAL));
 ui.add_sized(vec2(ui.available_width()-270.,30.),Label::new(txt(&w.original.request)).truncate());
 if button(ui,143.,"Weiterzeichnen",true).clicked(){self.ng.open=false;self.perspective=false;}
 if ui.button("Abbrechen").clicked(){self.cancel_detail()}
 }else if self.dictation.is_some(){ui.label(bold("Diktat läuft   ·   Der Text erscheint zur Prüfung im Eingabefeld.",13.).color(TEAL));}
 else if self.ng.drafts.contains_key(&b.id){
 if chip(ui,"Vorschlag",!self.ng.original){self.ng.original=false}
 if chip(ui,"Original",self.ng.original){self.ng.original=true}
 ui.add_space(7.);
 ui.label(txt("Vergleiche beide Stände. Du kannst im Grundriss weiterarbeiten."));
 ui.with_layout(Layout::right_to_left(Align::Center),|ui|{if button(ui,180.,"Im Grundriss weiter",false).clicked(){self.ng.open=false;self.perspective=false;}});
 }else{
 ui.label(bold(b.code(),12.).color(TEAL));
 if key(ui,67.,33.,"","Diktat",false,false).on_hover_text("Maximal acht Sekunden lokal diktieren").clicked(){self.ng.voice=true;self.dictate(c)}
 let (hint,example)=match self.ng.cut{
 Cut::Sill=>("Fensterbank, Rahmen und Fuge detaillieren …",crate::assistenz::WINDOW),
 Cut::Jamb=>("Laibung, Überdämmung und Montagefuge ausarbeiten …","Arbeite die Fensterlaibung mit 35 mm Überdämmung und 15 mm Montagefuge aus. Behalte die Wanddicke bei."),
 Cut::Head=>("Fensterkopf und Anschluss an den Sturz detaillieren …","Detailliere den Fensterkopf mit 30 mm Überdämmung und 14 mm Montagefuge. Prüfe die Rahmenlage als Entwurf. Wanddicke beibehalten."),
 Cut::Base=>("Sockel und Bodenaufbau detaillieren …",crate::assistenz::WALL),
 Cut::Slab=>("Deckenrand und Fußbodenaufbau detaillieren …","Ändere den Bodenaufbau am Deckenrand auf 40 mm Trittschall und 65 mm Estrich. Platte und Wand beibehalten.")
 };
 let resp=ui.add_sized(vec2(ui.available_width()-290.,38.),TextEdit::singleline(&mut self.ng.command).id_salt("Detailauftrag").margin(Margin::symmetric(10,9)).hint_text(hint));
 let submit=resp.lost_focus()&&ui.input(|i|i.key_pressed(Key::Enter));
 if key(ui,76.,34.,"","Beispiel",false,false).clicked(){self.ng.command=example.into()}
 if button(ui,183.,"Parallel ausarbeiten",true).on_hover_text(format!("Ohne Eingabe gilt dieser Auftrag\n{example}")).clicked()||submit{self.enqueue_now(c,b.id,if self.ng.command.trim().is_empty(){example.into()}else{self.ng.command.clone()});}
 }
 });
 });
    }
    fn property_fields(&mut self, ui: &mut Ui, b: &Basis, shown: &Spec, current: &Spec) {
        let mut s = shown.clone();
        let mut freiraum = None; // DET-02
        let enabled = !self.ng.original
            && !self
                .ng
                .drafts
                .get(&b.id)
                .is_some_and(|p| !p.error.is_empty() || !p.fresh(&self.doc, &self.book));
        if !enabled {
            ui.label(txt("Schreibgeschützte Ansicht"));
        } else if self.ng.busy.as_ref().is_some_and(|w| w.id == b.id) {
            ui.label(txt(
                "Änderst du hier selbst ein Maß, hat dein Entwurf Vorrang vor der KI.",
            ));
        }
        ui.add_enabled_ui(enabled, |ui| {
            if self.ng.cut.opening() {
                group(ui, "Fenstereinbau", "mm");
                let list = match self.ng.cut {
                    Cut::Sill => vec![9, 10, 5, 4, 6, 7, 8],
                    _ => vec![4, 5, 6, 7, 8],
                };
                fields(ui, &mut s, current, &list);
                // DET-02: Freiräume und Anschlussmaße
                let entwurf = self.ng.drafts.contains_key(&b.id);
                freiraum = crate::anschlusskante::anzeige::abschnitt(ui, &self.book, b, &s, self.ng.cut, entwurf);
                ui.add_space(4.);
                ui.separator();
            } else {
                group(ui, "Boden mit Platte", &format!("{} mm", s.floor()));
                if self.book.house.is_some() {
                    ui.label(txt("Die vier Schichtmaße gelten für das gesamte Geschoss."));
                }
                fields(ui, &mut s, current, &[11, 12, 13, 14]);
                if self.ng.cut == Cut::Base {
                    fields(ui, &mut s, current, &[15, 16])
                }
                ui.add_space(4.);
                ui.separator();
            }
            if (s.total() - b.thickness).abs() > 0.05 && (s.total() - current.total()).abs() < 0.05
            {
                ui.label(
                    bold(
                        format!(
                            "Modellwand {:.0} mm · Entwurf {} mm",
                            b.thickness,
                            s.total()
                        ),
                        12.,
                    )
                    .color(RED),
                );
                let fit = b.thickness - s.total() + s.insulation;
                if (40.0..=260.0).contains(&fit)
                    && ui.button("Dämmung an Modellstärke anpassen").clicked()
                {
                    s.insulation = fit;
                }
            }
            group(
                ui,
                &format!("Wand {:02}   ·   Aufbau", b.wall),
                &format!("{} mm", s.total()),
            );
            let mut partition = s.partition();
            if ui.checkbox(&mut partition,"Innenwand · beidseitig verputzt").changed() {
                s.set_partition(partition);
            }
            layers(ui, &s);
            if partition {
                ui.horizontal(|ui| {
                    ComboBox::from_id_salt("Kern innen")
                        .selected_text(s.core_name())
                        .show_ui(ui, |ui| {
                            for mat in crate::detail::material::System::INNEN {
                                if ui.selectable_label(mat==s.material(),mat.name()).clicked(){s.kern_wechseln(mat)}
                            }
                        });
                    ui.label(txt("Putz beidseitig gleich"));
                });
                let kern = s.material();
                crate::typen::stoffe::interior_ui(ui,&mut s.interior,kern);
                fields(ui, &mut s, current, &[2, 3]);
                s.outside = s.inside;
            } else {
            ui.horizontal(|ui| {
                ui.label(txt("Außen"));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(txt("Innen"));
                });
            });
            ui.columns(2, |cols| {
                ComboBox::from_id_salt("Kern")
                    .width(cols[0].available_width() - 6.)
                    .selected_text(s.core_name())
                    .show_ui(&mut cols[0], |ui| {
                        for mat in crate::detail::material::System::ALL{
                            if ui.selectable_label(mat==s.material(),mat.name()).clicked(){s.assign_material(mat)}
                        }
                    });
                ComboBox::from_id_salt("Daemmung")
                    .width(cols[1].available_width() - 6.)
                    .selected_text(s.insulation_name())
                    .show_ui(&mut cols[1], |ui| {
                        ui.selectable_value(&mut s.wood, false, "Mineralwolle");
                        ui.selectable_value(&mut s.wood, true, "Holzfaser");
                    });
            });
            fields(ui, &mut s, current, &[0, 1, 2, 3]);
            }
            if s.material().envelope(){ui.label(txt("Das Volumen umfasst die gesamte Tragschicht. Einzelne Profile und Materialanteile sind offen.").size(12.).color(SUB));}
            ui.separator();
            group(ui, "Schichtmengen", if s!=*current {"Entwurf"} else if self.book.walls.contains_key(&b.wall){"Detail"}else{"Vorlage"});
            ui.label(txt(format!("{:.2} m² Wandfläche an der Achse, netto", b.area).replace('.', ",")));
            let material=crate::schichten::vorschau(&self.doc,&self.book,b,&s);
            let rand=material.first().and_then(|m|m.edge);
            for m in material {
                ui.horizontal(|ui|{
                    ui.label(txt(m.material));
                    ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                        ui.label(bold(format!("{:.4} m³",m.volume).replace('.',","),12.).color(TEAL));
                    });
                });
            }
            if rand==Some(false){ui.label(txt("Plattenrand offen. Achslage und Wandrichtung prüfen.").color(RED));}
            if rand==Some(true){ui.label(txt("Randstreifen von Unterkante Platte bis Fertigboden. Sockelputz bis Gelände."));}
            ui.label(txt("Mit L-/T-Stößen, Öffnungsabzug und Fensterlaibungen. Ohne Verschnitt. Außen liegt links in Zeichenrichtung."));
        });
        if s != *shown {
            self.edit_spec(b, s)
        }
        // DET-02
        if let Some(befehl) = freiraum {
            match self.freiraum(&befehl) {
                Ok(text) => self.note(text, false),
                Err(e) => self.note(e, true),
            }
        }
    }
    fn review_detail(&mut self, ui: &mut Ui, b: &Basis) {
        let Some(d) = self.ng.drafts.get(&b.id).cloned() else {
            ui.label(bold("Noch keine Änderungen", 15.));
            ui.label(txt("Ändere ein Maß unter Aufbau oder erteile unten einen Detailauftrag. Die Zeichnung zeigt eine Vorlage, bis du einen Stand übernimmst."));
            return;
        };
        group(
            ui,
            if d.ai {
                "KI-Vorschlag"
            } else {
                "Manuelle Änderung"
            },
            if d.ai && d.edited {
                "korrigiert"
            } else {
                "Entwurf"
            },
        );
        if !b.window() && !self.ng.original && crate::typen::auftrag::eligible(&d) {
            if button(ui,ui.available_width(),"Als Wandtyp prüfen",false).on_hover_text("Schichten mit anderen Wänden teilen. Vor der Übernahme die Auswahl und lokale Ausnahmen prüfen.").clicked(){
                if let Err(e)=self.detail_as_type(b.id){self.note(e,true);}
                return;
            }
        }
        if !d.request.is_empty() {
            ui.label(txt(&d.request));
        }
        ui.separator();
        for line in d.changes() {
            ui.label(bold(line, 13.).color(TEAL));
        }
        if let Some(ai) = &d.suggested {
            if ai != &d.spec {
                ui.label(txt("Manuell gegenüber der KI geändert"));
                for t in ai.changes(&d.spec) {
                    ui.label(bold(t, 12.));
                }
            }
        }
        if d.was.total() != d.spec.total() || d.spec.total() != b.thickness {
            ui.label(txt(format!(
                "Die Wand wird um ihre Achse dicker oder dünner. Verbundene Öffnungen   {}",
                b.affected()
            )));
        }
        ui.label(txt(format!(
            "Wand {:02}   ·   {}   ·   {:.2} m² netto",
            b.wall,
            b.code(),
            b.area
        )
        .replace('.', ",")));
        if let Err(e) = d.checked(&self.doc, &self.book) {
            ui.label(bold(e, 13.).color(RED));
            if !d.error.is_empty() || !d.fresh(&self.doc, &self.book) {
                let manual = d.edited || !d.ai;
                if button(
                    ui,
                    ui.available_width(),
                    if manual {
                        "Eigene Änderungen neu prüfen"
                    } else {
                        "Auftrag neu starten"
                    },
                    false,
                )
                .clicked()
                {
                    match self.restart_detail(b.id) {
                        Ok(()) => {
                            self.ng.tab = if manual { 1 } else { 0 };
                            ui.ctx().request_repaint();
                        }
                        Err(e) => self.note(e, true),
                    }
                }
                return;
            }
        } else {
            ui.label(bold("Aus der Zeichnung berechnet", 12.).color(TEAL));
            ui.label(txt(d.spec.measurement(b.window())))
                .on_hover_text(if b.window() {
                    "(Einrückung + Überstand) × tan(Neigung)"
                } else {
                    "Belag + Estrich + Trittschalldämmung + Platte"
                });
            if (d.spec.total() - b.thickness).abs() > 0.05 {
                if let Ok((plan, _)) = d.checked(&self.doc, &self.book) {
                    let old = crate::raeume::mit_oeffnung(
                        &self.doc,
                        self.book.house.as_ref(),
                        self.book.index(),
                    );
                    let new = crate::raeume::mit_oeffnung(
                        &plan,
                        self.book.house.as_ref(),
                        self.book.index(),
                    );
                    let stamps = crate::raumdaten::stamps(&self.book, self.book.index(), &old);
                    for (n, r) in old
                        .iter()
                        .enumerate()
                        .filter(|(_, r)| r.innen && r.waende.contains(&b.wall))
                    {
                        if let Some(after) = new
                            .iter()
                            .find(|next| next.innen && next.waende == r.waende)
                        {
                            let change =
                                format!("{:.2} → {:.2} m² innen", r.flaeche, after.flaeche)
                                    .replace('.', ",");
                            ui.label(txt(format!("{}    {change}", stamps[n].info.number)));
                        }
                    }
                }
            }
        }
        if !d.reason.is_empty() {
            group(ui, "Begründung", if d.ai { "KI" } else { "Direkt" });
            ui.label(RichText::new(&d.reason).size(13.));
        }
        let check = technical_question(&d.check, b.window());
        group(
            ui,
            "Offen für die Fachplanung",
            if d.ai && check == d.check {
                "KI"
            } else {
                "Vorlage"
            },
        );
        ui.label(RichText::new(check).size(13.));
        ui.add_space(6.);
        if button(ui, ui.available_width(), "Maße korrigieren", false).clicked() {
            self.ng.original = false;
            self.ng.tab = 0
        }
    }
    fn logs(&mut self, ui: &mut Ui, b: &Basis) {
        let mut any = false;
        for note in self.book.history.iter().rev().filter(|n| n.wall == b.wall) {
            any = true;
            group(
                ui,
                &format!("Stand {:02}   ·   {}", note.index, note.source.code()),
                if note.ai && note.edited {
                    "KI + Korrektur"
                } else if note.ai {
                    "KI"
                } else {
                    "Manuell"
                },
            );
            if !note.request.is_empty() {
                ui.label(txt(&note.request));
            }
            for t in &note.changes {
                ui.label(bold(t, 12.).color(TEAL));
            }
            if let Some(ai) = &note.suggested {
                if ai != &note.after {
                    ui.label(bold("Deine Korrektur am KI-Vorschlag", 12.));
                    for t in ai.changes(&note.after) {
                        ui.label(txt(t));
                    }
                }
            }
            ui.label(txt(note.after.measurement(note.source.window())));
            if !note.origin.is_empty() {
                ui.push_id(("herkunft", note.index), |ui| {
                    ui.collapsing("Herkunft der Maße", |ui| {
                        for source in &note.origin {
                            ui.label(txt(source));
                        }
                    });
                });
            }
            if !note.reason.is_empty() {
                ui.label(txt(&note.reason));
            }
            if !note.check.is_empty() {
                ui.label(txt(format!(
                    "Offen   {}",
                    technical_question(&note.check, note.source.window())
                )));
            }
            ui.separator();
        }
        if !any {
            ui.label(txt(
                "Hier erscheinen übernommene Änderungen der Wand und ihrer Fenster.",
            ));
        }
    }
    fn detail_panel(&mut self, c: &Context, b: &Basis, s: &Spec, current: &Spec) {
        SidePanel::right("detailprops")
            .exact_width(if c.screen_rect().width() > 1250. {
                343.
            } else {
                302.
            })
            .resizable(false)
            .frame(
                Frame::new()
                    .fill(WHITE)
                    .stroke(Stroke::new(1f32, EDGE))
                    .inner_margin(Margin::symmetric(15, 13)),
            )
            .show(c, |ui| {
                if self.ng.agenda {
                    self.tasks(ui);
                    return;
                }
                let mut next = None;
                ui.horizontal(|ui| {
                    next = map(ui, &self.doc, b.id);
                    ui.vertical(|ui| {
                        ComboBox::from_id_salt("detail-object")
                            .width(ui.available_width() - 5.)
                            .selected_text(bold(b.title(), 15.))
                            .show_ui(ui, |ui| {
                                for k in [Kind::Window, Kind::Wall] {
                                    for i in self.doc.items.iter().filter(|i| i.kind == k) {
                                        let label = format!(
                                            "{} {:02}    ·    {:.0} mm",
                                            name(k),
                                            i.id,
                                            i.a.dist(i.b) * 1000.
                                        );
                                        if ui.selectable_label(i.id == b.id, label).clicked() {
                                            next = Some(i.id)
                                        }
                                    }
                                }
                            });
                        ui.label(txt(if b.window() {
                            format!(
                                "Wand {:02}   ·   {:.0} × {:.0} mm",
                                b.wall, b.width, b.height
                            )
                        } else {
                            format!("{:.0} × {:.0} mm", b.width, b.height)
                        }));
                    });
                });
                if let Some(n) = next {
                    if n != b.id {
                        self.open_detail(n);
                        return;
                    }
                }
                self.detailauftraege_am_bauteil(ui, b.id); // DET-01
                ui.add_space(3.);
                ui.horizontal(|ui| {
                    for (ix, label) in ["Aufbau", "Prüfung", "Verlauf"].into_iter().enumerate() {
                        let w = (ui.max_rect().width() - 14.) / 3.;
                        let mark = if ix == 1 && self.ng.drafts.contains_key(&b.id) {
                            "Prüfung •"
                        } else {
                            label
                        };
                        if key(ui, w, 30., "", mark, self.ng.tab == ix as u8, false).clicked() {
                            self.ng.tab = ix as u8
                        }
                    }
                });
                ui.separator();
                let has = self.ng.drafts.contains_key(&b.id);
                let height = (ui.available_height() - 58.).max(40.);
                ScrollArea::vertical()
                    .id_salt(("Details", b.id, self.ng.tab, self.ng.cut.code()))
                    .auto_shrink([false, false])
                    .max_height(height)
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 7.;
                        match self.ng.tab {
                            1 => self.review_detail(ui, b),
                            2 => self.logs(ui, b),
                            _ => self.property_fields(ui, b, s, current),
                        }
                    });
                ui.separator();
                ui.horizontal(|ui| {
                    let w = ui.available_width();
                    if has {
                        if button(ui, 101., "Verwerfen", false).clicked() {
                            self.ng.forget(b.id);
                            self.ng.original = false;
                            self.ng.tab = 0;
                        }
                        if self.ng.tab == 1 {
                            let can = self
                                .ng
                                .drafts
                                .get(&b.id)
                                .is_some_and(|x| x.checked(&self.doc, &self.book).is_ok())
                                && !self.ng.original;
                            if ui
                                .add_enabled_ui(can, |ui| button(ui, w - 110., "Übernehmen", true))
                                .inner
                                .clicked()
                            {
                                self.approve_detail(b.id);
                            }
                        } else if button(ui, w - 110., "Änderung prüfen", true).clicked() {
                            self.ng.tab = 1;
                            self.ng.original = false;
                        }
                    } else {
                        if button(ui, w, "Detailserie als SVG ausgeben", false).clicked() {
                            self.export_cuts()
                        }
                    }
                });
            });
    }
    fn detail_canvas(&mut self, c: &Context, b: &Basis, s: &Spec) {
        CentralPanel::default()
            .frame(Frame::new().fill(Color32::from_rgb(240, 244, 247)))
            .show(c, |ui| {
                ui.add_space(7.);
                ui.horizontal(|ui| {
                    ui.add_space(13.);
                    ui.label(bold(
                        format!(
                            "{}    /    {}",
                            if self.ng.cut.opening() {
                                b.code()
                            } else {
                                format!("W-{:02}", b.wall)
                            },
                            self.ng.cut.name()
                        ),
                        16.,
                    ));
                    let has = self.ng.drafts.contains_key(&b.id) && !self.ng.original;
                    let assigned = self.book.walls.contains_key(&b.wall)
                        && (!b.window() || self.book.windows.contains_key(&b.id));
                    let stale = (s.total() - b.thickness).abs() > 0.01;
                    let title = if has {
                        "Vorschau"
                    } else if stale {
                        "Wanddicke prüfen"
                    } else if assigned {
                        "Modellstand"
                    } else {
                        "Vorlage"
                    };
                    ui.label(bold(title, 12.).color(if stale && !has { RED } else { TEAL }));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_space(12.);
                        if key(ui, 32., 30., "fit", "", false, false)
                            .on_hover_text("Einpassen")
                            .clicked()
                        {
                            self.ng.zoom = 1.;
                            self.ng.pan = Vec2::ZERO
                        }
                        if key(ui, 30., 30., "plus", "", false, false).clicked() {
                            self.ng.zoom = (self.ng.zoom * 1.25).min(5.)
                        }
                        ui.label(txt(format!("{:.0} %", self.ng.zoom * 100.)));
                        if key(ui, 30., 30., "minus", "", false, false).clicked() {
                            self.ng.zoom = (self.ng.zoom / 1.25).max(0.5)
                        }
                        if key(ui, 32., 30., "export", "", false, false)
                            .on_hover_text("Alle Anschlüsse als SVG ausgeben")
                            .clicked()
                        {
                            self.export_cuts()
                        }
                    });
                });
                let area = ui.available_rect_before_wrap();
                self.area = area;
                let mut rect = area.shrink2(vec2(16., 7.));
                rect.max.y -= 26.;
                let resp = ui
                    .allocate_rect(rect, Sense::click_and_drag())
                    .on_hover_cursor(CursorIcon::Grab);
                if resp.hovered() {
                    let wheel = ui.input(|i| i.smooth_scroll_delta.y);
                    if wheel.abs() > 0.01 {
                        let old = self.ng.zoom;
                        let new = (old * (wheel * 0.0045).exp()).clamp(0.5, 5.);
                        let delta = resp.hover_pos().unwrap_or(rect.center()) - rect.center();
                        self.ng.pan = delta - (delta - self.ng.pan) * (new / old);
                        self.ng.zoom = new;
                    }
                }
                let k = (rect.width() / 1000.).min(rect.height() / 660.) * self.ng.zoom;
                let size = vec2(1000., 660.) * k;
                self.ng.pan = self.ng.pan.clamp(-size * 0.55, size * 0.55);
                let page = Rect::from_center_size(rect.center() + self.ng.pan, size);
                let p = ui.painter_at(rect);
                p.rect_filled(rect, 6, WHITE);
                // DET-05: Die Zeichnung zeigt die wirksamen Maße. Kommt ein Maß aus
                // Fenstertyp oder Freiraum, lässt es sich hier nicht ziehen.
                let (wirksam, fest) = crate::anschlusskante::gezeichnet(self.ng.cut, s, b, &self.book);
                let image = Bild::build(self.ng.cut, &wirksam, b);
                let mut handles = image.handles(&p, page);
                handles.retain(|(feld, _)| !fest.contains(feld));
                let hit = |pos: Pos2| {
                    handles
                        .iter()
                        .filter(|(_, r)| r.contains(pos))
                        .min_by(|a, b| a.1.area().total_cmp(&b.1.area()))
                        .map(|t| t.0)
                };
                let can =
                    !self.ng.original
                        && !self.ng.drafts.get(&b.id).is_some_and(|d| {
                            !d.error.is_empty() || !d.fresh(&self.doc, &self.book)
                        })
                        && self.ng.numeric.is_none();
                let hover = resp.hover_pos().filter(|_| can).and_then(hit);
                if resp.drag_started() && can {
                    self.ng.picked = ui
                        .input(|i| i.pointer.press_origin())
                        .and_then(hit)
                        .map(|k| (k, s.get(k)));
                }
                if resp.dragged() {
                    if let Some((idx, start)) = self.ng.picked.filter(|_| can) {
                        let delta = ui.input(|i| {
                            i.pointer
                                .interact_pos()
                                .zip(i.pointer.press_origin())
                                .map_or(0., |(a, b)| a.x - b.x)
                        });
                        let mut next = s.clone();
                        let (_, _, lo, hi) = FIELDS[idx];
                        *next.value(idx) = if idx == 10 {
                            (start + (delta / 3.).round() / 10.).clamp(lo, hi)
                        } else {
                            (start + (delta / 2.).round()).clamp(lo, hi)
                        };
                        if next != *s {
                            self.edit_spec(b, next);
                        }
                    } else {
                        self.ng.pan += resp.drag_delta()
                    }
                }
                if resp.drag_stopped() {
                    self.ng.picked = None
                }
                if resp.clicked() && can {
                    if let Some(idx) = hover {
                        let mut pt =
                            resp.interact_pointer_pos().unwrap_or(rect.center()) + vec2(-95., 18.);
                        pt = pt.clamp(
                            rect.left_top() + vec2(5., 5.),
                            rect.right_bottom() - vec2(232., 102.),
                        );
                        self.ng.numeric = Some((idx, s.get(idx).to_string(), pt, true));
                    } else if resp.double_clicked() {
                        self.ng.pan = Vec2::ZERO;
                        self.ng.zoom = 1.;
                    }
                }
                let selected = self
                    .ng
                    .picked
                    .map(|v| v.0)
                    .or(hover)
                    .or_else(|| self.ng.numeric.as_ref().map(|n| n.0));
                let old = self.book.spec(b);
                for (idx, r) in &handles {
                    if selected == Some(*idx) {
                        p.rect_filled(*r, 4, Color32::from_rgb(183, 238, 245));
                    } else if old.get(*idx) != s.get(*idx) {
                        p.rect_filled(*r, 3, SOFT);
                        p.hline(r.x_range(), r.bottom(), Stroke::new(1.4f32, TEAL));
                    }
                }
                image.paint(&p, page, false);
                if let Some(idx) = hover {
                    c.set_cursor_icon(CursorIcon::ResizeHorizontal);
                    resp.clone().on_hover_text(format!(
                        "{}   ·   zum Ändern klicken oder horizontal ziehen",
                        FIELDS[idx].1
                    ));
                }
                if let Some((idx, mut input, pos, first)) = self.ng.numeric.take() {
                    let mut done = false;
                    let (_, label, lo, hi) = FIELDS[idx];
                    Area::new(Id::new("Maßeingabe"))
                        .fixed_pos(pos)
                        .order(Order::Foreground)
                        .show(c, |ui| {
                            Frame::new()
                                .fill(WHITE)
                                .stroke(Stroke::new(1.4f32, TEAL))
                                .inner_margin(10)
                                .corner_radius(9)
                                .show(ui, |ui| {
                                    ui.set_width(206.);
                                    ui.horizontal(|ui| {
                                        ui.label(bold(label, 13.));
                                        ui.with_layout(
                                            Layout::right_to_left(Align::Center),
                                            |ui| {
                                                if key(ui, 23., 22., "close", "", false, false)
                                                    .clicked()
                                                {
                                                    done = true;
                                                }
                                            },
                                        );
                                    });
                                    ui.horizontal(|ui| {
                                        let t = ui.add_sized(
                                            [100., 28.],
                                            TextEdit::singleline(&mut input).id_salt("Wert"),
                                        );
                                        if first {
                                            t.request_focus();
                                            if let Some(mut state) = TextEdit::load_state(c, t.id) {
                                                state.cursor.set_char_range(Some(
                                                    eframe::egui::text::CCursorRange::two(
                                                        eframe::egui::text::CCursor::new(0),
                                                        eframe::egui::text::CCursor::new(
                                                            input.chars().count(),
                                                        ),
                                                    ),
                                                ));
                                                state.store(c, t.id)
                                            }
                                        }
                                        ui.label(txt(if idx == 10 { "°" } else { "mm" }));
                                        let value = input
                                            .trim()
                                            .replace(',', ".")
                                            .parse::<f32>()
                                            .ok()
                                            .filter(|n| (lo..=hi).contains(n));
                                        if ui
                                            .add_enabled(value.is_some(), Button::new("Setzen"))
                                            .clicked()
                                            || c.input(|i| i.key_pressed(Key::Enter))
                                        {
                                            if let Some(num) = value {
                                                let mut next = s.clone();
                                                *next.value(idx) = num;
                                                self.edit_spec(b, next);
                                                done = true;
                                            }
                                        }
                                    });
                                    ui.label(txt(format!("Zeichenbereich  {lo} bis {hi}")));
                                });
                        });
                    if !done && !c.input(|i| i.key_pressed(Key::Escape)) && !resp.clicked() {
                        self.ng.numeric = Some((idx, input, pos, false))
                    } else if first && !done {
                        self.ng.numeric = Some((idx, input, pos, false))
                    }
                }
                p.rect_stroke(rect, 6, Stroke::new(1f32, EDGE), StrokeKind::Inside);
                let p = ui.painter();
                let y = rect.bottom() + 15.;
                let links = p.text(
                    pos2(rect.left(), y),
                    Align2::LEFT_CENTER,
                    format!(
                        "{}   ·   {}   ·   Maße in mm",
                        if self.ng.cut == Cut::Jamb {
                            "Horizontalschnitt"
                        } else {
                            "Vertikalschnitt"
                        },
                        if self.ng.cut.opening() {
                            format!("BRH {:.0}", b.sill)
                        } else {
                            format!("H {:.0}", b.wall_height)
                        }
                    ),
                    FontId::proportional(11.5),
                    SUB,
                );
                // Der längste Hinweis, der neben die linke Angabe passt.
                let frei = rect.right() - links.right() - 16.;
                let hinweis = [
                    "Maße anklicken oder ziehen   ·   Entwurfsstudie ohne festen Maßstab",
                    "Entwurfsstudie   /   ohne festen Maßstab",
                    "Entwurf ohne festen Maßstab",
                    "Ohne festen Maßstab",
                ]
                .into_iter()
                .skip(usize::from(rect.width() <= 800.))
                .map(|t| p.layout_no_wrap(t.into(), FontId::proportional(11.5), SUB))
                .find(|g| g.size().x <= frei);
                if let Some(g) = hinweis {
                    p.galley(pos2(rect.right() - g.size().x, y - g.size().y / 2.), g, SUB);
                }
            });
    }
    pub fn studio_ui(&mut self, c: &Context) {
        let Some(mut b) = Basis::read(&self.doc, self.ng.id) else {
            self.ng.open = false;
            return;
        };
        let current = self.book.spec(&b);
        let s = self
            .ng
            .drafts
            .get(&b.id)
            .filter(|d| !self.ng.original && d.fresh(&self.doc, &self.book))
            .map(|d| d.spec.clone())
            .unwrap_or_else(|| current.clone());
        self.detail_bar(c, &b, &s);
        self.detail_prompt(c, &b);
        self.detail_panel(c, &b, &s, &current);
        self.book.locate(&mut b);
        if self.book.index() > 0 {
            if let Some(ff) = &mut b.ff {
                *ff += s.floor() - current.floor()
            }
        }
        self.detail_canvas(c, &b, &s);
    }
}
