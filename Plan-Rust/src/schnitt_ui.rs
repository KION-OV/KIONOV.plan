//! Ansicht, Schnittführung und beauftragte Baugruppen teilen dasselbe Dokument.
use crate::{
    app::*, bedienung::key, detail::*, detail_ui::button, inspektor::field, kern::*,
    querschnitt::*, schnitt::Profil, schnittbild, schnittplan, symbol::icon,
    text::{bildschirm, schild::{Abbildung, Ansicht, Hand}},
};
use eframe::egui::*;

fn strip() -> Frame {
    Frame::new()
        .fill(WHITE)
        .stroke(Stroke::new(1f32, EDGE))
        .inner_margin(Margin::symmetric(14, 0))
}
fn metres(n: f64) -> String {
    format!("{n:.2} m").replace('.', ",")
}
impl Plan {
    fn section_bar(&mut self, c: &Context) {
        TopBottomPanel::top("Schnittwerkzeuge")
            .frame(strip())
            .exact_height(56.)
            .show(c, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.;
                    ui.label(bold("A–A", 16.).color(TEAL));
                    if self.book.house.is_some() {
                        self.level_picker(ui);
                    }
                    ui.add_space(8.);
                    // Neben der Geschosswahl reicht der Platz im schmalen
                    // Fenster nur für kurze Beschriftungen.
                    let eng = ui.available_width() < 620.;
                    let (breite, text) = if eng {
                        (76., "Linie")
                    } else {
                        (135., "Linie zeichnen")
                    };
                    if key(
                        ui,
                        breite,
                        32.,
                        "line",
                        text,
                        self.section.draw,
                        false,
                    )
                    .on_hover_text("Linie zeichnen · Zwei Punkte im Grundriss setzen")
                    .clicked()
                    {
                        let new = !self.section.draw;
                        self.ng.agenda = false;
                        self.section.stop_drawing();
                        self.section.draw = new;
                        self.section.large = new;
                    }
                    for (title, v) in [("Quer", false), ("Längs", true)] {
                        if key(ui, 66., 32., "", title, false, false)
                            .on_hover_text(if v {
                                "Senkrecht durch die Mitte"
                            } else {
                                "Waagerecht durch die Mitte"
                            })
                            .clicked()
                        {
                            self.set_axis(Axis::middle(&self.doc, v))
                        }
                    }
                    let (breite, text) = if eng {
                        (86., "Umkehren")
                    } else {
                        (134., "Blick umkehren")
                    };
                    if key(ui, breite, 32., "", text, false, false)
                        .on_hover_text("Blickrichtung des Schnitts umkehren")
                        .clicked()
                    {
                        let a = self.axis();
                        self.set_axis(Axis { a: a.b, b: a.a })
                    }
                    if ui.available_width() > 666.
                        && key(ui, 118., 32., "export", "Schnittblatt", false, false)
                            .on_hover_text("SVG mit zugehörigen Details speichern")
                            .clicked()
                    {
                        self.export_section()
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
                                        "Rückgängig"
                                    })
                                    .clicked()
                                    {
                                        self.history(redo)
                                    }
                                },
                            );
                        }
                        if ui.available_width() > 114. {
                            self.auto_switch(ui)
                        }
                    });
                });
            });
    }
    fn section_prompt(&mut self, c: &Context, p: &Profil) {
        TopBottomPanel::bottom("Schnittauftrag").frame(strip()).exact_height(68.).show(c,|ui|{
            ui.horizontal_centered(|ui|{
                let (r,_)=ui.allocate_exact_size(vec2(24.,30.),Sense::hover());
                icon(ui.painter(),r.center(),"ai",TEAL);
                if ui.button("Agenten").clicked() { self.live.open=true; }
                ui.add_space(6.);
                if let Some(w)=&self.ng.busy{
                    ui.spinner();
                    ui.label(bold(format!("{}   ·   {} s",w.original.base.title(),w.start.elapsed().as_secs()),13.).color(TEAL));
                    let wait=self.ng.queue.len();
                    ui.label(txt(format!("{wait} warten   /   {} zur Prüfung",self.ng.drafts.len())));
                    ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                        if button(ui,151.,"Weiterzeichnen",true).clicked(){self.tool(Tool::Select)}
                        if ui.button("Aufträge zeigen").clicked(){self.ng.agenda=true}
                    });
                    return
                }
                if self.dictation.is_some(){ui.label(txt("Lokales Diktat läuft. Prüfe den Text vor dem Start."));return}
                let options=if self.section.only_one{"Auswahl"}else{"Im Schnitt"};
                ComboBox::from_id_salt("Auftragsbereich").width(110.).selected_text(options).show_ui(ui,|ui|{
                    ui.selectable_value(&mut self.section.only_one,false,"Im Schnitt");
                    ui.selectable_value(&mut self.section.only_one,true,"Auswahl");
                });
                if key(ui,57.,32.,"","Diktat",false,false).clicked(){self.section.voice=true;self.dictate(c)}
                let n=self.section_targets(p).iter().filter(|b|!self.ng.drafts.contains_key(&b.id)&&!self.ng.queue.contains(&b.id)).count();
                let beispiel=ui.available_width()>439.;
                let input=ui.add_sized(vec2((ui.available_width()-if beispiel{283.}else{206.}).max(156.),36.),TextEdit::singleline(&mut self.section.request).margin(Margin::symmetric(9,8)).hint_text("Auftrag eingeben oder Variante ausarbeiten lassen …"));
                if beispiel&&key(ui,72.,32.,"","Beispiel",false,false).clicked(){self.section.request=BRIEF.into()}
                if n==0 {
                    if !self.ng.drafts.is_empty(){
                        if button(ui,188.,"Vorschläge prüfen",true).clicked(){self.ng.agenda=true}
                    }else{ui.label(txt(if self.ng.queue.is_empty(){"Kein freier Anschluss"}else{"Auftrag vorgemerkt"}));}
                    return
                }
                let fire=ui.add_enabled_ui(!self.section.large,|ui|button(ui,188.,&format!("{n} × ausarbeiten"),true)).inner.on_hover_text("Geprüft wird jeder Anschluss einzeln. Bei leerem Feld schlägt die KI eine Variante vor.").clicked();
                if (fire||input.lost_focus()&&ui.input(|i|i.key_pressed(Key::Enter)))&&!self.section.large{
                    self.schedule_section(c,p);
                }
            });
        });
    }
    fn section_map(&mut self, ui: &mut Ui, height: f32) {
        let mut a = self.axis();
        let was_drawing = self.section.draw;
        if schnittplan::karte(
            ui,
            &self.doc,
            &self.book,
            &mut a.a,
            &mut a.b,
            self.sel,
            height,
            &mut self.section.first,
            &mut self.section.draw,
        ) {
            self.section.moving = Some(a);
        }
        if self.section.moving.is_some() && !ui.input(|i| i.pointer.primary_down()) {
            let large = self.section.large && !was_drawing;
            self.set_axis(a);
            self.section.large = large;
            ui.ctx().request_repaint();
        }
    }
    fn section_side(&mut self, c: &Context) {
        SidePanel::right("Schnittprüfung").exact_width((c.screen_rect().width()*0.247).clamp(282.,360.)).resizable(false)
            .frame(Frame::new().fill(WHITE).stroke(Stroke::new(1f32,EDGE)).inner_margin(Margin::symmetric(15,12))).show(c,|ui|{
                if self.ng.agenda{self.tasks(ui);return}
                ScrollArea::vertical().id_salt("Schnitteigenschaften").auto_shrink([false,false]).show(ui,|ui|{
                    ui.horizontal(|ui|{
                        ui.label(bold("Schnittführung",16.));
                        ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                            if key(ui,98.,30.,"fit",if self.section.large{"Zurück"}else{"Größer"},self.section.large,false).clicked(){
                                if self.section.large{self.section.stop_drawing()}else{self.section.large=true}
                            }
                        });
                    });
                    if !self.section.large{
                        let h=(ui.available_width()*0.68).min(222.);
                        self.section_map(ui,h);
                        ui.label(txt("Linie oder Endpunkte ziehen   ·   Shift für 90°"));
                    }else{
                        ui.label(txt("Die rote Linie bestimmt Schnitt und Blickrichtung. Verschiebe sie als Ganzes oder ziehe die Endpunkte."));
                    }
                    let mut a=self.axis();
                    ui.push_id("Koordinaten",|ui|{
                        CollapsingHeader::new("Koordinaten in Metern").show(ui,|ui|{
                            let mut changed=false;
                            for (i,q) in [&mut a.a,&mut a.b].into_iter().enumerate(){
                                ui.columns(2,|col|{
                                    changed|=field(&mut col[0],&format!("X{}",i+1),&mut q.x,-300005.0..=300005.0,false);
                                    changed|=field(&mut col[1],&format!("Y{}",i+1),&mut q.y,-300005.0..=300005.0,false);
                                })
                            }
                            if changed&&a.valid(){self.section.moving=Some(a)}
                            if self.section.moving.is_some()&&!ui.input(|i|i.pointer.primary_down()){
                                self.set_axis(a)
                            }
                        });
                    });
                    ui.separator();
                    let p=self.shared_profile();
                    let ids=rows(&p);
                    ui.horizontal(|ui|{
                        ui.label(bold("Geschnittene Bauteile",14.));
                        ui.with_layout(Layout::right_to_left(Align::Center),|ui|{ui.label(txt(format!("{}",ids.len())));});
                    });
                    if ids.is_empty(){ui.label(txt("Die Linie trifft keine Wand."));}
                    for id in ids {
                        let Some(i)=find(&self.doc,id) else {continue};
                        let state=if let Some(d)=self.ng.drafts.get(&id){
                            if d.error.is_empty()&&d.fresh(&self.doc,&self.book){"Prüfen".to_owned()}else{"Rückfrage".to_owned()}
                        }else if self.ng.busy.as_ref().is_some_and(|w|w.id==id){"KI arbeitet".into()}
                        else if self.ng.queue.contains(&id){"Vorgemerkt".into()}
                        else if i.kind==Kind::Wall{format!("{:.0} mm",i.thick*1000.)}
                        else{format!("Wand {:02}",i.host)};
                        let (r,resp)=ui.allocate_exact_size(vec2(ui.available_width(),34.),Sense::click());
                        let active=Some(id)==self.sel;
                        let color=if active{TEAL}else{INK};
                        let pen=ui.painter();
                        pen.rect_filled(r,5,if active{SOFT}else if resp.hovered(){EDGE}else{PAPER});
                        let point=r.left_center()+vec2(18.,0.);
                        icon(pen,point,match i.kind{Kind::Window=>"window",Kind::Door=>"door",_=>"wall"},color);
                        pen.text(point+vec2(19.,0.),Align2::LEFT_CENTER,format!("{}  {id:02}",name(i.kind)),sem(13.),color);
                        pen.text(r.right_center()-vec2(11.,0.),Align2::RIGHT_CENTER,state,sem(12.),if self.ng.drafts.contains_key(&id){TEAL}else{SUB});
                        if resp.on_hover_cursor(CursorIcon::PointingHand).clicked(){self.select(Some(id))}
                    }
                    let Some(id)=self.sel else{return};
                    let Some(i)=find(&self.doc,id).cloned()else{return};
                    ui.add_space(6.);
                    ui.separator();
                    ui.label(bold(format!("{} {id:02}   /   Höhen",name(i.kind)),14.));
                    let Some(edit)=self.edit.as_mut() else {return};
                    ui.columns(2,|col|{
                        if edit.kind==Kind::Window{
                            field(&mut col[0],"Brüstung",&mut edit.sill,0.0..=1000.0,false);
                        }else{
                            col[0].label(txt(if edit.kind==Kind::Wall{"Dicke"}else{"Breite"}));
                            col[0].label(bold(metres(if edit.kind==Kind::Wall{edit.thick}else{edit.a.dist(edit.b)}),14.));
                        }
                        field(&mut col[1],"Höhe",&mut edit.height,0.001..=1000.0,false);
                    });
                    let item=edit.clone();
                    if item!=i{
                        let op=Op::Set{item};
                        let result=crate::anschluss::apply(&self.doc,std::slice::from_ref(&op),self.linked);
                        if let Err(e)=&result{ui.label(txt(e).color(RED));}
                        ui.horizontal(|ui|{
                            if ui.add_enabled(result.is_ok(),Button::new("Höhen anwenden")).clicked(){self.execute(&[op]);}
                            if ui.button("Zurücksetzen").clicked(){self.select(Some(id))}
                        });
                    }else if i.kind.is_opening(){
                        ui.label(txt(format!("Oberkante   +{} über Fertigfußboden",metres(i.height+i.sill))));
                    }
                    if let Some(b)=basis(&self.doc,&self.book,id){
                        ui.add_space(4.);
                        if let Some(dr)=self.ng.drafts.get(&id){
                            ui.label(bold(if dr.ai{"KI-Vorschlag"}else{"Eigener Entwurf"},13.).color(TEAL));
                            for line in dr.changes(){ui.label(txt(line));}
                        }else{
                            let spec=self.book.spec(&b);
                            ui.label(txt(format!("{} {} mm   ·   {} {} mm",spec.core_name(),spec.core,spec.insulation_name(),spec.insulation)));
                        }
                        let title=if self.ng.drafts.contains_key(&id){"Änderungen prüfen"}else{"Anschluss bearbeiten"};
                        if button(ui,ui.available_width(),title,self.ng.drafts.contains_key(&id)).clicked(){self.open_detail(id)}
                    }else if i.kind!=Kind::Door{
                        ui.label(txt("Für diesen Aufbau ist keine passende Vorlage hinterlegt."));
                    }
                });
            });
    }

    pub(crate) fn section_canvas(&mut self, ui: &mut Ui, p: &Profil) {
        if self.section.open {
        self.area = ui.available_rect_before_wrap();
        if self.section.large {
            ui.horizontal(|ui| {
                ui.label(bold(
                    if self.section.draw {
                        if self.section.first.is_none() {
                            "Startpunkt im Grundriss setzen"
                        } else {
                            "Zweiten Punkt setzen"
                        }
                    } else {
                        "Schnittlinie verschieben"
                    },
                    17.,
                ));
                ui.label(txt("Raster 5 cm   ·   Shift für 90°   ·   Esc beendet"));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if button(
                        ui,
                        127.,
                        if self.section.draw {
                            "Abbrechen"
                        } else {
                            "Zum Schnitt"
                        },
                        false,
                    )
                    .clicked()
                    {
                        self.section.stop_drawing()
                    }
                });
            });
            let h = ui.available_height();
            self.section_map(ui, h);
            return;
        }
        ui.horizontal(|ui| {
            ui.label(bold("Schnitt A–A", 18.));
            ui.add_space(5.);
            ui.label(bold(self.book.level_name(self.book.index()), 12.).color(TEAL));
            let art = if self.book.section.is_some() {
                "Eigene Linie"
            } else {
                "Mittelschnitt"
            };
            // Im schmalen Fenster gehört der Platz den Knöpfen zum Zoomen.
            if ui.available_width() > 360. {
                ui.label(txt(format!("  /   {}   ·   {art}", metres(p.len))));
            } else {
                ui.label(txt(format!("  /   {}", metres(p.len))))
                    .on_hover_text(art);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if key(ui, 30., 30., "fit", "", false, false)
                    .on_hover_text("Einpassen   Pos1")
                    .clicked()
                {
                    self.section.fit()
                }
                if key(ui, 30., 30., "plus", "", false, false).clicked() {
                    self.section.zoom = (self.section.zoom * 1.25).min(9.)
                }
                ui.label(txt(format!("{:.0} %", 100. * self.section.zoom)));
                if key(ui, 30., 30., "minus", "", false, false).clicked() {
                    self.section.zoom = (self.section.zoom / 1.25).max(0.7)
                }
            });
        });
        ui.add_space(4.);
        }
        let w = ui.available_width();
        let base = self.sel.filter(|_|self.section.open).and_then(|id| basis(&self.doc, &self.book, id));
        let strip = base.is_some() && ui.available_height() > 415.;
        let height = (ui.available_height() - if strip { 112. } else { 0. }).max(100.);
        // UX-06: Solange ein Vorschlag wartet, ist der Schnitt nur Ansicht.
        // Zoomen mit dem Mausrad bleibt, Greifen und Ziehen ruhen.
        let sinn = if self.proposal.is_some() { Sense::hover() } else { Sense::click_and_drag() };
        let (r, resp) = ui.allocate_exact_size(vec2(w, height), sinn);
        let pen = ui.painter_at(r);
        pen.rect_filled(r, 6, WHITE);
        // PLN-07: Ein Zug auf einer Kote oder Maßzahl versetzt sie.
        let schildzug = self.schild_eingabe(ui, &resp, Ansicht::Schnitt);
        if resp.dragged() && !schildzug && self.section.lifting.is_none() && !resp.drag_started() {
            self.section.pan += resp.drag_delta()
        }
        if resp.hovered() && self.section.lifting.is_none() {
            let wheel = ui.input(|i| i.smooth_scroll_delta.y);
            if wheel != 0. {
                let z = self.section.zoom;
                self.section.zoom = (z * (wheel * 0.0035).exp()).clamp(0.7, 9.);
                let rel = resp.hover_pos().unwrap_or(r.center()) - r.center();
                self.section.pan = rel - (rel - self.section.pan) * (self.section.zoom / z)
            }
        }
        let drawing=self.section_drawing(p);
        let (image,hits,model)=drawing.as_ref();
        let compact=model.size[0]>0.;
        let bounds=if compact { vec2(model.size[0]+54.,model.size[1]+54.) }else{vec2(1000.,520.)};
        let k = ((w - 14.) / bounds.x).min((height - 16.) / bounds.y).max(0.08) * self.section.zoom;
        let size = vec2(1000., 520.) * k;
        self.section.pan = self.section.pan.clamp(-size * 0.51, size * 0.51);
        let offset = if compact {vec2(0.,47.*k)} else {Vec2::ZERO};
        let page = Rect::from_center_size(r.center() + self.section.pan + offset, size);
        let mut preview=None;
        let pointer = ui.input(|i| i.pointer.latest_pos());
        let origin = ui.input(|i| i.pointer.press_origin()).or(pointer);
        let local = |v: [f32; 2]| page.min + vec2(v[0], v[1]) * k;
        let tag = |hit:&crate::schnittbild::Treffer| {
            let point = local(hit.point);
            let link = page.min + vec2(hit.x, hit.y) * k - point;
            point + link.normalized() * link.length().min(64.)
        };
        // Zeigerproben beziehen sich auf dieselbe Maßstabsabbildung wie die Zeichnung.
        #[cfg(test)]
        for hit in hits {
            let at = tag(hit);
            ui.ctx().data_mut(|d| {
                d.insert_temp(
                    eframe::egui::Id::new(("Schnittgriff", hit.id, hit.cut.name())),
                    (local(hit.point), k * hit.scale, at),
                )
            });
        }
        let over = if resp.drag_started() {
            origin
        } else {
            resp.hover_pos()
        };
        let grip = hits
            .iter()
            .filter(|h| h.cut.opening())
            .filter_map(|h| {
                let d = local(h.point).distance(over?);
                // Der Fangradius eines Fenstergriffs darf weder den schmalen
                // Sturz noch eine angrenzende Geschossdecke verdecken.
                let at=over?;
                if compact && d > 3. && model.targets.iter().any(|&(_,target,a,b)| {
                    target != schnittbild::Pick::Item(h.id)
                        && Rect::from_two_pos(local(a),local(b)).contains(at)
                }) {
                    return None;
                }
                (d < 12.).then_some((d, h))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, h)| *h);
        if let Some(g) = grip.filter(|_| !schildzug && resp.drag_started_by(PointerButton::Primary)) {
            if let Some(i) = find(&self.doc, g.id).cloned() {
                self.select(Some(i.id));
                self.section.lifting = Some((i, g.cut, k * g.scale, origin.unwrap().y))
            }
        }
        let mut caption = None;
        if let Some((mut item, cut, scale, y0)) = self.section.lifting.clone() {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
            if let Some(pos) = pointer {
                let delta = (y0 - pos.y) as f64 / scale as f64;
                let steps = if ui.input(|i| i.modifiers.shift) {
                    1000.
                } else {
                    100.
                };
                let value = if cut == Cut::Sill {
                    &mut item.sill
                } else {
                    &mut item.height
                };
                *value = ((*value + delta) * steps).round() / steps;
                let label = format!(
                    "{}   {:.3} m",
                    if cut == Cut::Sill {
                        "Brüstung"
                    } else {
                        "Fensterhöhe"
                    },
                    value
                )
                .replace('.', ",");
                let op = Op::Set { item: item.clone() };
                let result = crate::anschluss::apply(&self.doc, &[op], self.linked).and_then(|d| {
                    basis(&d, &self.book, item.id)
                        .ok_or("Öffnung zu klein für den Aufbau.".to_string())?;
                    Ok(d)
                });
                if let Ok(doc) = &result {
                    preview = Some(schnittbild::working(doc, &self.book, p, self.sel, compact, Some(&mut self.section.prepared)).0);
                    caption = Some((pos, label, TEAL))
                } else {
                    caption = Some((pos, "Öffnung passt nicht".into(), RED))
                }
                if resp.drag_stopped_by(PointerButton::Primary) {
                    match result {
                        Ok(d) => self.commit(d),
                        Err(e) => self.note(e, true),
                    }
                    self.section.lifting = None;
                    ui.ctx().request_repaint();
                }
            }
            if !ui.input(|i| i.pointer.primary_down()) {
                self.section.lifting = None;
            }
        }
        // UX-06: Wartet ein Vorschlag des Agenten, zeigt der Schnitt ihn
        // („Nachher“). „Vorher“ im Agentenpanel schaltet auf den Bestand.
        let vorschlag = if preview.is_none() { self.agent_schnittbild(p, compact) } else { None };
        let gezeigt = preview.as_ref().or(vorschlag.as_deref()).unwrap_or(image);
        let abbildung = gezeigt.nullpunkt.map(|null| {
            let je_m = gezeigt.units_per_mm * 1000. * k;
            Abbildung { null: local(null), je_m: vec2(je_m, -je_m) }
        });
        let lauf = bildschirm::beginnen(&pen);
        gezeigt.paint(&pen, page, false);
        bildschirm::fest(&pen, || self.agent_schnittmarke(&pen, r));
        if let Some((pos, ref label, col)) = caption {
            let rect = Rect::from_center_size(
                pos2(
                    if r.width() < 170. {
                        r.center().x
                    } else {
                        (pos.x + 96.).clamp(r.left() + 85., r.right() - 85.)
                    },
                    pos.y - 32.,
                ),
                vec2(169., 29.),
            );
            pen.rect_filled(rect, 5, col);
            bildschirm::fest(&pen, || pen.text(rect.center(), Align2::CENTER_CENTER, label, sem(12.), WHITE));
        } else if let Some(g) = grip {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
            pen.circle_stroke(local(g.point), 8., Stroke::new(2f32, TEAL));
            resp.clone().on_hover_text(if g.cut == Cut::Sill {
                "Ziehen verschiebt das Fenster. Shift für Millimeter."
            } else {
                "Ziehen ändert die Fensterhöhe. Shift für Millimeter."
            });
            if resp.clicked() {
                self.select(Some(g.id))
            }
        }
        pen.rect_stroke(r, 6, Stroke::new(1f32, EDGE), StrokeKind::Inside);
        let mut hot = false;
        let mut speech_hit = grip.map(|g| (self.book.index(), g.id));
        for refpoint in hits {
            let point = local(refpoint.point);
            let center = tag(refpoint);
            let active = self.sel == Some(refpoint.id);
            let hover = resp.hover_pos().is_some_and(|p| p.distance(center) < 14.);
            let show = active || hover || self.section.open;
            if !r.contains(center) { continue; }
            if show {
                pen.line_segment([point,center], Stroke::new(1_f32,TEAL));
                pen.circle_filled(center,12.,if active {TEAL} else {WHITE});
                pen.circle_stroke(center,12.,Stroke::new(1_f32,TEAL));
                pen.text(center,Align2::CENTER_CENTER,format!("D{}",refpoint.cut.code()),sem(10.),if active {WHITE} else {TEAL});
            } else {
                // BIM-21: Auch im Ruhezustand ein lesbarer Detailhinweis
                // (Kreis mit Nummer, DIN 1356-1), nur kleiner und leiser.
                pen.line_segment([point,center], Stroke::new(0.6_f32,TEAL));
                pen.circle_filled(center,9.,WHITE);
                pen.circle_stroke(center,9.,Stroke::new(0.8_f32,TEAL));
                pen.text(center,Align2::CENTER_CENTER,format!("D{}",refpoint.cut.code()),sem(7.5),TEAL);
            }
            if resp
                .hover_pos()
                .is_some_and(|p| p.distance(center) < 14.)
            {
                hot = true;
                speech_hit = Some((self.book.index(), refpoint.id));
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                pen.circle_stroke(center, 13., Stroke::new(2f32, TEAL));
                resp.clone()
                    .on_hover_text(if self.section.open {format!("{} öffnen", refpoint.cut.name())}else{"Im Grundriss auswählen".into()});
                if resp.clicked() {
                    if self.section.open {
                        self.open_detail(refpoint.id);
                        self.ng.view(refpoint.cut);
                    } else if find(&self.doc,refpoint.id).is_some(){
                        self.select(Some(refpoint.id));
                    }
                }
                break;
            }
        }
        // PLN-07: Koten, Maße und Stempel weichen einander und den
        // Detailkreisen aus.
        let schilder = {
            let texte = self.schild_texte();
            lauf.ordnen(&pen, abbildung.map(|abbildung| Hand { ansicht: Ansicht::Schnitt, texte: &texte, abbildung }))
        };
        if let Some(abbildung) = abbildung {
            self.schild_merken(bildschirm::Blick { ansicht: Ansicht::Schnitt, abbildung, schilder });
        }
        if (compact || self.live.listening()) && self.section.lifting.is_none() && caption.is_none() {
            use schnittbild::Pick;
            let mut nearest=None;
            let mut distance=5_f32;
            for &(ix,target,a,b) in &model.targets {
                let rect=Rect::from_two_pos(local(a),local(b));
                if !r.intersects(rect) {continue;}
                if compact && self.plate_highlight(ix,target) {
                    pen.rect_stroke(rect,0,Stroke::new(1.7_f32,TEAL),StrokeKind::Middle);
                }
                if let Pick::Item(id)=target {
                    if compact && self.sel==Some(id) {
                        pen.rect_stroke(rect,0,Stroke::new(1.7_f32,TEAL),StrokeKind::Middle);
                    }
                }
                #[cfg(test)]
                ui.ctx().data_mut(|d| d.insert_temp(Id::new(("Schnittobjekt",ix,format!("{target:?}"))),rect.center()));
                if let Some(pos)=resp.hover_pos().filter(|_|!hot && grip.is_none()) {
                    let dist=rect.distance_to_pos(pos);
                    if dist<distance || (dist==0. && matches!(target,Pick::Network(_))) {
                        distance=dist;
                        nearest=Some((ix,target,rect));
                    }
                }
            }
            if let Some((ix,target,rect))=nearest {
                hot=true;
                if let Pick::Item(id) = target {
                    speech_hit = Some((ix, id));
                }
                pen.rect_stroke(rect.expand(1.),0,Stroke::new(1.5_f32,TEAL),StrokeKind::Outside);
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                let name=match target {
                    Pick::Stair(nr)=>format!("Treppe{}",crate::treppe::Kennung{lower:ix,nr}.zusatz()),
                    Pick::Roof=>"Dachplatte".to_string(),
                    Pick::Plate if ix==0=>"Bodenplatte".to_string(),
                    Pick::Plate=>"Geschossdecke".to_string(),
                    Pick::Item(id)=>format!("Bauteil #{id}"),
                    Pick::Network(id)=>self.book.network.module_problem(id,&self.book)
                        .unwrap_or_else(||self.book.network.section_label(id)),
                };
                resp.clone().on_hover_text(format!("{} · {name}",self.book.level_name(ix)));
                if compact && resp.clicked() {
                    if self.anchor.is_some() || self.drag.is_some() || self.section.panes.placing() {
                        self.note("Zeichenvorgang mit Esc beenden.",false);
                    } else if self.switch_floor(ix) {
                        match target {
                            Pick::Stair(nr)=>self.pick_model_stair(crate::treppe::Kennung{lower:ix,nr}),
                            Pick::Network(id)=>self.select_network_node(id),
                            Pick::Plate|Pick::Roof=>self.pick_plate(target==Pick::Roof),
                            Pick::Item(id)=>{
                                self.tool(Tool::Select);
                                self.select(Some(id));
                            }
                        }
                    }
                }
            }
        }
        if self.live.listening() {
            if let Some(pos) = resp.hover_pos() {
                let stable = !resp.dragged() && self.section.lifting.is_none() && caption.is_none();
                self.sample_model(speech_hit.filter(|_| stable), pos);
            }
        }
        if !hot && resp.double_clicked() {
            self.section.fit()
        }
        if let Some(b) = base.filter(|_| strip) {
            ui.add_space(4.);
            ui.horizontal(|ui| {
                ui.label(bold(format!("{}   /   Anschlüsse", b.code()), 13.));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(txt("Punkt am Fenster ziehen   ·   Nummer öffnet Detail"));
                });
            });
            let s = self.book.spec(&b);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.;
                let cuts = self.book.menus(&b);
                let width = ((ui.available_width() + 6.) / cuts.len() as f32 - 6.).min(248.);
                for cut in cuts {
                    let (r, resp) = ui.allocate_exact_size(vec2(width, 64.), Sense::click());
                    let pen = ui.painter_at(r);
                    pen.rect_filled(r, 5, if resp.hovered() { SOFT } else { WHITE });
                    let v = (width - 82.).clamp(36., 88.);
                    let pic = Rect::from_center_size(
                        pos2(r.left() + 6. + v / 2., r.center().y),
                        vec2(v, v * 0.66),
                    );
                    crate::anschlusskante::bild(cut, &s, &b, &self.book).paint(&pen, pic, true);
                    let x = pic.right() + 5.;
                    pen.text(
                        pos2(x, r.center().y - 10.),
                        Align2::LEFT_CENTER,
                        format!("D {}", cut.code()),
                        sem(11.),
                        TEAL,
                    );
                    pen.text(
                        pos2(x, r.center().y + 10.),
                        Align2::LEFT_CENTER,
                        cut.name(),
                        sem(if width < 170. { 11. } else { 13. }),
                        INK,
                    );
                    pen.rect_stroke(
                        r,
                        5,
                        Stroke::new(1f32, if resp.hovered() { TEAL } else { EDGE }),
                        StrokeKind::Inside,
                    );
                    if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        self.open_detail(b.id);
                        self.ng.view(cut)
                    }
                }
            });
        }
    }
    pub fn section_ui(&mut self, c: &Context) {
        self.section_bar(c);
        let mut p = self.shared_profile();
        let state=(self.revision.epoch(),self.book.index(),self.axis());
        if self.live.open { self.live_bar(c); } else { self.section_prompt(c, &p); }
        self.section_side(c);
        if state!=(self.revision.epoch(),self.book.index(),self.axis()){p=self.shared_profile();}
        self.kennzahlenzeilen(c); // LIVE-01
        CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(Color32::from_rgb(239, 243, 246))
                    .inner_margin(Margin::symmetric(16, 12)),
            )
            .show(c, |ui| self.section_canvas(ui, &p));
    }
}
