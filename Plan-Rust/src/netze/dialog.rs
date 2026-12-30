use super::*;

fn next_at(ids: &[Id], current: Option<Id>) -> Id {
    let i = ids.iter().position(|&id| Some(id) == current);
    ids[i.map_or(0, |i| (i + 1) % ids.len())]
}

#[test]
fn hanghaus_bogen_auswahl() {
    assert_eq!(next_at(&[4, 6], None), 4);
    assert_eq!(next_at(&[4, 6], Some(4)), 6);
    assert_eq!(next_at(&[4, 6], Some(6)), 4);
    assert_eq!(next_at(&[4], Some(4)), 4);
}
fn optional(ui: &mut Ui, title: &str, v: &mut Option<f64>, unit: &str) {
    ui.horizontal(|ui| {
        let mut enabled = v.is_some();
        if ui.checkbox(&mut enabled, title).changed() {
            *v = enabled.then_some(0.);
        }
        if let Some(value) = v {
            ui.add(
                DragValue::new(value)
                    .speed(0.5)
                    .range(0.0..=1e9)
                    .suffix(format!(" {unit}")),
            );
        }
    });
}
impl Editor {
    pub(super) fn connect_or_add(
        &mut self,
        hit: Option<Id>,
        p: Pt,
        b: &Book,
    ) -> Result<(), String> {
        if !self.drawing {
            if let Some(id) = hit {
                self.select(id)
            } else {
                self.selected = None
            };
            return Ok(());
        }
        let mut next = self.draft.clone();
        let id =
            hit.unwrap_or_else(|| next.add(self.s, self.group, self.role, self.ix, b, p, self.z));
        if let Some(from) = self
            .selected
            .filter(|i| self.auto_connect && next.points.contains_key(i) && *i != id)
        {
            next.connect(from, id, b)?;
        }
        next.validate()?;
        self.draft = next;
        self.select(id);
        if self.role == Source {
            self.role = Junction
        }
        self.info = format!("Punkt {id} gewählt. Weiterzeichnen oder „Auswahl“ wählen.");
        Ok(())
    }
    fn map(&mut self, ui: &mut Ui, h: f32, d: &Doc, b: &Book, q: &Analysis) {
        let (r, response) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click());
        let p = ui.painter_at(r);
        p.rect_filled(r, 6., PAPER);
        let iso = self.view == 1;
        let project = |a: Pt, z: f64| {
            if iso {
                pos2(((a.x - a.y) * 0.86) as f32, ((a.x + a.y) * 0.45 - z) as f32)
            } else {
                pos2(a.x as f32, a.y as f32)
            }
        };
        let mut bounds = Rect::NOTHING;
        let mut walls = vec![];
        for ix in 0..b.house.as_ref().map_or(1, |h| h.levels.len()) {
            if !iso && ix != self.ix {
                continue;
            }
            let z = b.house.as_ref().map_or(0., |h| h.z(ix));
            for v in &floor(d, b, ix).unwrap().items {
                if v.kind == Kind::Wall {
                    let (a, t) = (project(v.a, z), project(v.b, z));
                    bounds.extend_with(a);
                    bounds.extend_with(t);
                    walls.push((a, t, v.thick));
                }
            }
        }
        let points: BTreeMap<_, _> = self
            .draft
            .points
            .iter()
            .filter(|(_, n)| iso || n.ix == self.ix)
            .map(|(&id, n)| {
                let at = project(n.p, n.height(b));
                bounds.extend_with(at);
                (id, at)
            })
            .collect();
        if walls.is_empty() {
            bounds.extend_with(pos2(0., 0.));
            bounds.extend_with(pos2(12., 8.));
        }
        let s = ((r.width() - 58.) / (bounds.width() + 1.))
            .min((r.height() - 54.) / (bounds.height() + 1.))
            .max(0.0001);
        let origin = r.center() - bounds.center().to_vec2() * s;
        let draw = |at: Pos2| origin + at.to_vec2() * s;
        for (a, t, thick) in walls {
            p.line_segment(
                [draw(a), draw(t)],
                Stroke::new(
                    if iso {
                        2.
                    } else {
                        (thick as f32 * s).clamp(2., 24.)
                    },
                    Color32::from_rgb(203, 213, 220),
                ),
            );
        }
        let mut closest = (13., None);
        let at = response.interact_pointer_pos();
        for l in self.draft.links.values() {
            let (a, t) = (&self.draft.points[&l.a], &self.draft.points[&l.b]);
            if !iso && a.ix != self.ix && t.ix != self.ix {
                continue;
            }
            let (x, y) = (
                draw(project(a.p, a.height(b))),
                draw(project(t.p, t.height(b))),
            );
            let col = if q.errors.contains_key(&l.id) {
                RED
            } else {
                a.s.color()
            };
            if !iso && a.ix != t.ix {
                let base = if a.ix == self.ix { x } else { y };
                p.circle_stroke(base, 11., Stroke::new(1.5_f32, col));
                p.text(
                    base + vec2(12., 13.),
                    Align2::LEFT_CENTER,
                    b.level_name(if a.ix == self.ix { t.ix } else { a.ix }),
                    FontId::proportional(11.),
                    col,
                );
                continue;
            }
            p.line_segment(
                [x, y],
                Stroke::new(
                    if self.selected == Some(l.id) {
                        6.
                    } else {
                        2.6_f32
                    },
                    col,
                ),
            );
            let mid = x + (y - x) * 0.5;
            if x.distance(y) > 45. {
                p.arrow(mid, (y - x).normalized() * 9., Stroke::new(1.5_f32, col));
            }
            if let Some(pos) = at {
                let k = ((pos - x).dot(y - x) / (y - x).length_sq().max(0.001)).clamp(0., 1.);
                let delta = pos.distance(x + (y - x) * k);
                if delta < closest.0 {
                    closest = (delta, Some(l.id));
                }
            }
        }
        // Deckungsgleiche Punkte teilen die Markierung. Jeder Höhenwert ist ein eigenes Ziel.
        let mut stacks = BTreeMap::<(i32, i32), Vec<Id>>::new();
        for (&id, &xy) in &points {
            let x = draw(xy);
            stacks.entry((x.x.round() as i32, x.y.round() as i32)).or_default().push(id);
        }
        let mut label_hit = None;
        for ids in stacks.values_mut() {
            ids.sort_by(|u,v| self.draft.points[v].height(b).total_cmp(&self.draft.points[u].height(b)));
            let id = self.selected.filter(|i| ids.contains(i)).unwrap_or(ids[0]);
            let xy = points[&id];
            let n = &self.draft.points[&id];
            let x = draw(xy);
            let col = if q.errors.contains_key(&id) {
                RED
            } else {
                n.s.color()
            };
            if self.selected == Some(id) {
                p.circle_stroke(x, 11., Stroke::new(2_f32, TEAL));
                p.circle_filled(x, 8., WHITE);
            }
            if n.role == Source {
                p.rect_filled(Rect::from_center_size(x, vec2(13., 13.)), 2., col);
            } else {
                p.circle_filled(x, 6., col);
            }
            p.circle_filled(x, 2., WHITE);
            if ids.len() == 1 {
                let below = n.role == Elbow && r.width() < 430.;
                let (offset,align) = if below { (vec2(7.,7.),Align2::LEFT_TOP) }
                    else { (vec2(7.,-7.),Align2::LEFT_BOTTOM) };
                p.text(x + offset, align, id.to_string(), FontId::proportional(12.), INK);
            } else {
                let right = x.x + 120. < r.right();
                let side = if right { 1. } else { -1. };
                let align = if right { Align2::LEFT_CENTER } else { Align2::RIGHT_CENTER };
                let first = (x.y - 7. - 19. * (ids.len()-1) as f32).max(r.top()+14.);
                for (i,&key) in ids.iter().enumerate() {
                    let node = &self.draft.points[&key];
                    let label = format!("{key} · {:.2} m", node.z).replace('.', ",");
                    let center = pos2(x.x + side*16., first + i as f32 * 19.);
                    let active = self.selected == Some(key);
                    let rect = p.text(center, align, label, FontId::proportional(12.), if active { TEAL } else { INK });
                    if at.is_some_and(|k| rect.expand(2.).contains(k)) {
                        label_hit = Some(key);
                        response.clone().on_hover_cursor(CursorIcon::PointingHand);
                    }
                }
            }
            if at.is_some_and(|k| k.distance(x) < 12.) {
                closest = (0., Some(next_at(ids, self.selected)));
            }
        }
        if self.drawing && !iso {
            response.clone().on_hover_cursor(CursorIcon::Crosshair);
        }
        if response.clicked() {
            if let Some(at) = at {
                let model = (at - origin) / s;
                let snap = |v: f32| ((v * 100.).round() / 100.) as f64;
                let hit = label_hit.or(closest.1);
                if iso || !self.drawing || hit.is_some_and(|id| self.draft.links.contains_key(&id))
                {
                    if let Some(id) = hit {
                        self.select(id)
                    } else {
                        self.selected = None
                    }
                } else if let Err(err) =
                    self.connect_or_add(hit, Pt::new(snap(model.x), snap(model.y)), b)
                {
                    self.info = err;
                }
            }
        }
        p.text(
            r.left_top() + vec2(12., 10.),
            Align2::LEFT_TOP,
            if iso {
                "Isometrie · alle Geschosse".into()
            } else {
                format!("{}  ·  1 cm Raster", b.level_name(self.ix))
            },
            FontId::proportional(13.),
            INK,
        );
        p.text(
            r.left_bottom() + vec2(12., -10.),
            Align2::LEFT_BOTTOM,
            if r.width() < 430. { "Quadrat = Zentrale · Kreis = Anschluss\nRot = prüfen oder Abluft" }
            else { "Quadrat = Zentrale     Kreis = Anschluss     Rot = prüfen oder Abluft" },
            FontId::proportional(12.),
            SUB,
        );
    }
    fn inspect(&mut self, ui: &mut Ui, d: &Doc, b: &Book, q: &Analysis) {
        ui.horizontal(|ui| {
            ui.label(bold("Strang", 14.));
            ComboBox::from_id_salt("network.s")
                .selected_text(self.s.title())
                .width(120.)
                .show_ui(ui, |ui| {
                    for s in SYSTEMS {
                        if ui.selectable_value(&mut self.s, s, s.title()).changed() {
                            self.role = Source;
                            self.selected = None;
                        }
                    }
                });
            if ui
                .add(DragValue::new(&mut self.group).range(1..=999))
                .changed()
            {
                self.selected = None;
            }
        });
        if self.drawing {
            ui.horizontal(|ui| {
                ComboBox::from_id_salt("network.role")
                    .selected_text(self.role.label())
                    .width(122.)
                    .show_ui(ui, |ui| {
                        for &r in Role::roles(self.s) {
                            ui.selectable_value(&mut self.role, r, r.label());
                        }
                    });
                ui.add(
                    DragValue::new(&mut self.z)
                        .speed(0.01)
                        .range(-100.0..=100.)
                        .suffix(" m über FFB"),
                );
            });
            ui.checkbox(&mut self.auto_connect, "Ab gewähltem Punkt verbinden");
            if ui.button("Neue Linie beginnen").clicked() {
                self.selected = None;
            }
            ui.label(txt("Von der Zentrale zu den Anschlüssen zeichnen. Die Pfeile zeigen die Flussrichtung."));
        }
        ui.separator();
        let Some(id) = self.selected else {
            ui.label(txt("Punkt oder Strecke im Plan auswählen. Über „Zeichnen“ setzt du die erste Zentrale."));
            self.warnings(ui, q);
            return;
        };
        let mut delete = false;
        let mut separate = false;
        if let Some(n) = self.draft.points.get_mut(&id) {
            ui.label(
                bold(format!("{}   ·   Nr. {}", n.role.label(), n.id), 16.).color(n.s.color()),
            );
            ui.add(
                TextEdit::singleline(&mut n.name)
                    .char_limit(64)
                    .desired_width(258.),
            );
            ui.label(txt(format!(
                "{}    {}",
                b.level_name(n.ix),
                q.rooms.get(&id).map_or("Raum offen", String::as_str)
            )));
            if n.wall.is_some() {
                wand::controls(ui,n,d,b);
            } else if n.anchor.is_none() {
                ui.horizontal(|ui| {
                    ui.add(
                        DragValue::new(&mut n.p.x)
                            .prefix("X ")
                            .speed(0.01)
                            .suffix(" m"),
                    );
                    ui.add(
                        DragValue::new(&mut n.p.y)
                            .prefix("Y ")
                            .speed(0.01)
                            .suffix(" m"),
                    );
                });
                ComboBox::from_id_salt("network.move")
                    .selected_text(b.level_name(n.ix))
                    .show_ui(ui, |ui| {
                        for i in 0..b.house.as_ref().map_or(1, |h| h.levels.len()) {
                            if ui.selectable_label(n.ix == i, b.level_name(i)).clicked() {
                                n.ix = i;
                                self.ix = i;
                                n.level = b.identity.key(&format!("storey/{i}"));
                            }
                        }
                    });
                wand::controls(ui,n,d,b);
            } else if let Some((i, _)) = &n.anchor {
                ui.label(txt(format!("Position aus Grundriss · Nr. {i}")));
                if ui.button("Positionsbindung lösen").clicked() {
                    n.anchor = None;
                }
            }
            ui.add(
                DragValue::new(&mut n.z)
                    .speed(0.01)
                    .prefix("Höhe ")
                    .suffix(" m über FFB"),
            );
            if n.role.demand() {
                optional(ui, "Anschlusswert", &mut n.load, n.s.unit());
                optional(ui, "Projektziel", &mut n.target, n.s.unit());
                if n.s == Power {
                    ui.add(
                        DragValue::new(&mut n.factor)
                            .range(0.0..=1.)
                            .speed(0.01)
                            .prefix("Gleichzeitigkeit "),
                    );
                }
                if let (Some(a), Some(t)) = (n.load, n.target) {
                    ui.label(txt(format!("Abweichung {:+.2} {}", a - t, n.s.unit())));
                }
            }
            if let Some(sum) = q.sums.get(&id) {
                ui.label(bold(format!("Strang    {}", sum.label(n.s.unit())), 14.));
            }
            if self.draft.links.values().any(|l| l.a == id || l.b == id) {
                if ui.button("Verbindungen lösen").clicked() {
                    separate = true;
                }
            } else {
                ui.horizontal(|ui| {
                    ui.label(txt("Zuordnung"));
                    ui.add(
                        DragValue::new(&mut n.group)
                            .range(1..=999)
                            .prefix(n.s.title()),
                    );
                });
                if n.role == Terminal {
                    ui.horizontal_wrapped(|ui| {
                        for k in [Supply, Extract, Transfer] {
                            ui.selectable_value(&mut n.s, k, k.title());
                        }
                    });
                }
            }
            delete = ui.button("Punkt und Strecken entfernen").clicked();
        } else if let Some(l) = self.draft.links.get_mut(&id) {
            let (a, t) = (&self.draft.points[&l.a], &self.draft.points[&l.b]);
            let h = a.p.dist(t.p);
            let dz = a.height(b) - t.height(b);
            ui.label(bold(format!("Strecke {id}   ·   {} → {}", l.a, l.b), 16.));
            ui.label(txt(format!(
                "{:.3} m in 3D    ·    Δz {:+.3} m",
                h.hypot(dz),
                -dz
            )));
            if h > 0.0001 {
                ui.label(txt(format!("Gefälle {:+.2} %", 100. * dz / h)));
            }
            if matches!(a.s,Water|Drain) && l.size[0]==l.size[1] {
                if ui.add(DragValue::new(&mut l.size[0]).range(1.0..=10000.).prefix("Ø außen ").suffix(" mm")).changed(){
                    l.size[1]=l.size[0];
                }
            } else {
            ui.horizontal(|ui| {
                ui.add(
                    DragValue::new(&mut l.size[0])
                        .range(1.0..=10000.)
                        .prefix("B ")
                        .suffix(" mm"),
                );
                ui.add(
                    DragValue::new(&mut l.size[1])
                        .range(1.0..=10000.)
                        .prefix("H ")
                        .suffix(" mm"),
                );
            });
            }
            if ui.button("Richtung umkehren").clicked() {
                std::mem::swap(&mut l.a, &mut l.b);
            }
            if ui.button("Trasse prüfen und Wege suchen").clicked() {
                self.coord = Default::default();
                self.view = 3;
                self.drawing = false;
                self.info.clear();
            }
            delete = ui.button("Strecke entfernen").clicked();
        }
        if separate || delete {
            self.draft.detach(id);
        }
        if delete {
            self.draft.points.remove(&id);
            self.draft.links.remove(&id);
            self.selected = None;
        }
        self.warnings(ui, q);
    }
    fn warnings(&mut self, ui: &mut Ui, q: &Analysis) {
        ui.separator();
        for (&id, notes) in &q.errors {
            if ui
                .selectable_label(
                    false,
                    txt(format!("{id}  ·  {}", notes.join(" "))).color(RED),
                )
                .clicked()
            {
                self.select(id);
                self.view = 0;
            }
        }
    }
}
impl Plan {
    pub fn network_ui(&mut self, c: &Context) {
        let mut e = std::mem::take(&mut self.network);
        let mut close = false;
        let mut ok = false;
        let mut wasser = false; // SAN-01
        let w = crate::bereich::breite(c, 676.);
        let h = crate::bereich::hoehe(c, eframe::egui::Id::new("network.editor"), 244., 265.);
        let modal=crate::bereich::show(c, eframe::egui::Id::new("network.editor"),|ui|{
            ui.set_width(w);
            let mut undo=false;let mut publish=false;
            let old=e.draft.clone();
            ui.horizontal(|ui|{
                ui.label(crate::bereich::titel(c, if w < 740. { "Netze" } else { "Leitungsnetze" }));ui.separator();
                for (i,t) in ["Grundriss","3D","Schema","Trassen"].iter().enumerate(){if ui.selectable_value(&mut e.view,i as u8,*t).changed(){e.drawing=false;e.info.clear();}}
                ComboBox::from_id_salt("network.floor").width(66.).selected_text(self.book.level_name(e.ix)).show_ui(ui,|ui|{
                    for i in 0..self.book.house.as_ref().map_or(1,|b|b.levels.len()){ui.selectable_value(&mut e.ix,i,self.book.level_name(i));}
                });
                ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                    if ui.button(if w < 740. { "2D-Punkte" } else { "2D-Punkte einlesen" }).on_hover_text("2D-Punkte einlesen").clicked(){let count=e.draft.migrate(&self.doc,&self.book);e.info=format!("{count} Punkte. Lage gebunden, Entwurfswerte übernommen. Anschlüsse und Höhe 2,40 m prüfen.");}
                    if ui.button("Beispiel").clicked(){e.sample(&self.book);}
                });
            });
            ui.separator();
            let q=e.draft.analyze(&self.doc,&self.book);
            ui.horizontal(|ui|{
                if ui.selectable_value(&mut e.drawing,false,"Auswahl").clicked() && e.view==4 {e.view=0;}
                if ui.selectable_value(&mut e.drawing,true,"Zeichnen").clicked(){e.view=0;}
                if ui.selectable_label(e.view==4, "Anlagen").on_hover_text("Wärmeerzeugung, Abgleich und Gebäudeautomation").clicked(){
                    e.view=4;
                    e.drawing=false;
                }
                // SAN-01
                wasser=ui.add_enabled(!e.pending(),Button::new(if w < 740. { "Trinkwasser" } else { "Trinkwassernetz" })).on_hover_text("Druckverlust, Fließweg und ungünstigste Entnahmestelle").on_disabled_hover_text("Zuerst das Netz übernehmen oder den Entwurf verwerfen.").clicked();
                ui.separator();ui.label(txt(format!("{} Punkte   ·   {} Strecken   ·   {:.2} m   ·   {} zu prüfen",e.draft.points.len(),e.draft.links.len(),q.length,q.errors.len())));
                ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                    undo=ui.add_enabled(!e.previous.is_empty(),Button::new("Zurück")).clicked();
                });
            });
            if e.view==4{e.draft.betrieb_ui(ui,h,&q,&self.book);}else if e.view==3{e.route_view(ui,w,h,&self.doc,&self.book);}else{ui.horizontal(|ui|{
                ui.allocate_ui_with_layout(vec2(w-330.,h),Layout::top_down(Align::Min),|ui|{
                    if e.view==2{e.schema(ui,&q,h,&self.book)}else{e.map(ui,h,&self.doc,&self.book,&q)}
                });
                ui.allocate_ui_with_layout(vec2(316.,h),Layout::top_down(Align::Min),|ui|{
                    ScrollArea::vertical().id_salt("nets.props").max_height(h).auto_shrink([false,false]).show(ui,|ui|e.inspect(ui,&self.doc,&self.book,&q));
                });
            });}
            ui.separator();
            ui.add(Label::new(txt(if !e.info.is_empty(){&e.info}else if e.view==3{"Nur eingefügte Wege und vorgemerkte Anfragen kommen ins Netz. Das Tragwerk bleibt unverändert."}else{"Entwurf · Leitungen direkt zwischen den gesetzten Punkten. Für Bögen und Abzweige eigene Punkte setzen."})).truncate()).on_hover_text(&e.info);
            ui.horizontal(|ui|{
                publish=button(ui,215.,"Schema und Listen sichern",false).clicked();
                ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                    let preview=e.view==3&&e.coord.proposed();
                    ok=ui.add_enabled_ui(e.pending()&&!preview,|ui|button(ui,178.,"Netz übernehmen",true)).inner.on_disabled_hover_text(if preview{"Zuerst den gewählten Weg einfügen oder die Varianten verwerfen."}else{"Der Entwurf enthält noch keine Änderungen."}).clicked();
                    close=button(ui,154.,if e.pending(){"Entwurf verwerfen"}else{"Schließen"},false).clicked();
                });
            });
            if undo{if let Some(prior)=e.previous.pop(){e.draft=prior;e.selected=None;e.info.clear();}}else{e.remember(old);}
            if publish{
                if let Err(err)=e.draft.validate(){e.info=err;}
                else if let Some(p)=rfd::FileDialog::new().set_title("Zielordner für das Netzschema").pick_folder(){
                    e.info=match ausgabe::save_folder(&p,"Netzentwurf",e.draft.files(&e.draft.analyze(&self.doc,&self.book),&self.book)){Ok(path)=>format!("Gesichert in {}",path.display()),Err(err)=>err};
                }
            }
        });
        if wasser {
            self.run_entry_action(crate::einstieg::Action::Trinkwassernetz);
            c.request_repaint();
            return;
        }
        if ok {
            match self.finish_network(&e) {
                Ok(()) => {
                    self.note("Leitungsnetz im Projekt übernommen.", false);
                    return;
                }
                Err(err) => e.info = err,
            }
        }
        if !close && (!modal.should_close() || e.pending()) {
            self.network = e;
        }
    }
}
