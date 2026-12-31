use super::route::{evaluate, Resultat};
use super::*;
const LIGHT: Color32 = Color32::from_rgb(241, 249, 250);

fn count(hits: &[Hit]) -> String {
    let n = hits.iter().filter(|h| h.hard).count();
    let m = hits.len() - n;
    format!(
        "{n} {}   ·   {m} {}",
        if n == 1 { "Konflikt" } else { "Konflikte" },
        if m == 1 { "Nähefall" } else { "Nähefälle" }
    )
}
fn meters(v: f64) -> String {
    format!("{v:.2}").replace('.', ",")
}
fn size(q: [f64; 2]) -> String {
    format!("{:.0} × {:.0} mm", q[0], q[1])
}
fn location(p: Pt, z: f64) -> String {
    format!("X {}   Y {}   Z {} m", meters(p.x), meters(p.y), meters(z))
}
fn style(h: &Hit) -> Color32 {
    if h.hard {
        RED
    } else {
        ORANGE
    }
}
fn way_color(w: &Way) -> Color32 {
    if w.title == "B" {
        INDIGO
    } else {
        TEAL
    }
}
fn network_pair(ui: &mut Ui, g: &Network, c: &mut Config, d: &Doc, b: &Book) {
    let before = (c.from, c.to);
    for pass in 0..2 {
        let id = if pass == 0 { c.from } else { c.to };
        let shown = g.points.get(&id).map_or_else(
            || "Punkt wählen".into(),
            |n| format!("{}  ·  {}", n.id, n.name),
        );
        ui.horizontal(|ui| {
            ui.add_sized(
                vec2(38., 22.),
                Label::new(txt(if pass == 0 { "Start" } else { "Ziel" })),
            );
            ComboBox::from_id_salt(("coord", pass))
                .width(ui.available_width() - 2.)
                .selected_text(shown)
                .show_ui(ui, |ui| {
                    for (&id, n) in &g.points {
                        if pass == 1
                            && (c.from == id
                                || g.points
                                    .get(&c.from)
                                    .is_some_and(|s| s.group != n.group || s.s != n.s))
                        {
                            continue;
                        }
                        let key = if pass == 0 { &mut c.from } else { &mut c.to };
                        ui.selectable_value(
                            key,
                            id,
                            format!("{id} · {}   {}", n.name, n.group_name()),
                        );
                    }
                });
        });
        if pass == 0 && before.0 != c.from {
            c.to = g
                .points
                .values()
                .find(|n| {
                    c.from != n.id
                        && g.points
                            .get(&c.from)
                            .is_some_and(|s| s.group == n.group && s.s == n.s)
                })
                .map_or(0, |n| n.id);
        }
    }
    c.connect_pair(g);
    if before != (c.from, c.to) {
        c.zone(g, d, b)
    }
}
impl State {
    fn diagram(
        &mut self,
        ui: &mut Ui,
        h: f32,
        g: &Network,
        d: &Doc,
        b: &Book,
        axis: Edge,
        hits: &[Hit],
        stale: bool,
    ) {
        let (r, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click_and_drag());
        let p = ui.painter_at(r);
        let c = self.cfg;
        p.rect_filled(r, 7., PAPER);
        let to = |pt: Pt| pos2(pt.x as f32, pt.y as f32);
        let mut bounds = Rect::from_two_pos(to(c.lo), to(c.hi));
        bounds.extend_with(to(axis.a));
        bounds.extend_with(to(axis.b));
        let s = ((r.width() - 56.) / (bounds.width().max(0.5)))
            .min((r.height() - 42.) / (bounds.height().max(0.5)))
            .max(0.00001);
        let origin = r.center() - bounds.center().to_vec2() * s;
        let draw = |pt: Pt| origin + to(pt).to_vec2() * s;
        let snap = |q: Pos2| {
            let v = (q - origin) / s;
            Pt::new(
                (v.x as f64 * 20.).round() / 20.,
                (v.y as f64 * 20.).round() / 20.,
            )
        };
        let zone = Rect::from_two_pos(draw(c.lo), draw(c.hi));
        p.rect_filled(zone, 0., LIGHT);
        p.rect_stroke(zone, 0., Stroke::new(1_f32, TEAL), StrokeKind::Outside);
        let ix = g.points[&c.from].ix;
        if let Some(plan) = floor(d, b, ix) {
            for w in plan.items.iter().filter(|w| w.kind == Kind::Wall) {
                let stroke = Stroke::new(
                    (w.thick as f32 * s).clamp(2., 22.),
                    Color32::from_rgb(153, 170, 184),
                );
                p.line_segment([draw(w.a), draw(w.b)], stroke);
            }
            for w in plan.items.iter().filter(|w| w.kind.is_opening()) {
                if let Some(host) = find(plan, w.host) {
                    p.line_segment(
                        [draw(w.a), draw(w.b)],
                        Stroke::new((host.thick as f32 * s).clamp(2., 22.), WHITE),
                    );
                    p.line_segment([draw(w.a), draw(w.b)], Stroke::new(1_f32, SUB));
                }
            }
        }
        for v in &b.volumes.bodies {
            for (&a, &t) in v.ring.iter().zip(v.ring.iter().cycle().skip(1)) {
                p.line_segment([draw(a), draw(t)], Stroke::new(1.5_f32, ORANGE));
            }
        }
        for l in g.links.values().filter(|l| Some(l.id) != c.link) {
            let (a, t) = (&g.points[&l.a], &g.points[&l.b]);
            if a.ix == ix || t.ix == ix {
                p.line_segment(
                    [draw(a.p), draw(t.p)],
                    Stroke::new(2_f32, a.s.color().gamma_multiply(0.57)),
                );
            }
        }
        let line = [draw(axis.a), draw(axis.b)];
        p.line_segment(
            line,
            Stroke::new(
                (2. * s * c.radius() as f32).clamp(6., 30.),
                Color32::from_rgba_unmultiplied(205, 125, 62, 47),
            ),
        );
        p.extend(Shape::dashed_line(&line, Stroke::new(2_f32, SUB), 7., 4.));
        if let Some(study) = self.study.as_mut().filter(|_| !stale) {
            if let Some(way) = study.ways.get_mut(self.index) {
                #[cfg(test)]
                {
                    self.test_handle = way.via.first().copied().map(draw);
                }
                if response.drag_started() {
                    self.drag = ui.input(|i| i.pointer.press_origin()).and_then(|pos| {
                        way.via
                            .iter()
                            .enumerate()
                            .map(|(i, &pt)| (i, draw(pt).distance(pos)))
                            .filter(|(_, r)| *r <= 15.)
                            .min_by(|a, b| a.1.total_cmp(&b.1))
                            .map(|(i, _)| i)
                    });
                }
                if response.dragged() || response.drag_stopped() {
                    if let (Some(k), Some(pos)) = (self.drag, response.interact_pointer_pos()) {
                        if let Some(v) = way.via.get_mut(k) {
                            *v = snap(pos);
                            way.manual = true
                        }
                    }
                }
                if response.drag_stopped() {
                    self.drag = None
                }
                if let Some(pos) = response
                    .interact_pointer_pos()
                    .filter(|_| response.clicked())
                {
                    if self.manual {
                        if way.via.len() < 64 {
                            way.via.push(snap(pos));
                            way.manual = true
                        } else {
                            self.message = "Maximal 64 Wegpunkte.".into()
                        }
                    } else if let Some(i) = hits.iter().position(|v| draw(v.p).distance(pos) < 14.)
                    {
                        self.finding = i
                    }
                }
            }
            for (i, w) in study
                .ways
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != self.index)
                .chain(
                    study
                        .ways
                        .iter()
                        .enumerate()
                        .filter(|(i, _)| *i == self.index),
                )
            {
                let path = std::iter::once(axis.a)
                    .chain(w.via.iter().copied())
                    .chain(std::iter::once(axis.b))
                    .map(draw)
                    .collect::<Vec<_>>();
                let col = way_color(w);
                if i == self.index {
                    p.add(Shape::line(
                        path.clone(),
                        Stroke::new(
                            (2. * s * c.radius() as f32).clamp(8., 30.),
                            col.gamma_multiply(0.13),
                        ),
                    ));
                    p.add(Shape::line(path, Stroke::new(3.2_f32, col)));
                    let q = evaluate(&w.via, axis, c, g, d, b);
                    for hit in &q.hits {
                        p.circle_stroke(draw(hit.p), 8., Stroke::new(2_f32, style(hit)));
                    }
                    for &pt in &w.via {
                        let at = draw(pt);
                        p.circle_filled(at, 6., WHITE);
                        p.circle_stroke(at, 6., Stroke::new(2.5_f32, col));
                    }
                } else {
                    p.extend(Shape::dashed_line(&path, Stroke::new(2.5_f32, col), 8., 3.));
                }
                if let Some(&pt) = w.via.first() {
                    let at = draw(pt) + vec2(12., if pt.y < axis.a.y { -13. } else { 13. });
                    p.text(at, Align2::LEFT_CENTER, &w.title, sem(12.), col);
                }
            }
        }
        for (i, hit) in hits.iter().enumerate() {
            let at = draw(hit.p);
            let col = style(hit);
            if i == self.finding {
                p.circle_stroke(at, 13., Stroke::new(1.5_f32, col));
            }
            p.circle_filled(at, 9., col);
            p.text(
                at,
                Align2::CENTER_CENTER,
                (i + 1).to_string(),
                sem(11.),
                WHITE,
            );
        }
        for (at, label) in [(line[0], "S"), (line[1], "Z")] {
            p.circle_filled(at, 10., NAVY);
            p.text(at, Align2::CENTER_CENTER, label, sem(11.), WHITE);
        }
        if let Some(pt) = response.hover_pos() {
            if let Some(hit) = hits.iter().find(|v| draw(v.p).distance(pt) < 13.) {
                response.on_hover_text(format!("{}   {}", hit.title, location(hit.p, hit.z)));
            } else if self.manual {
                p.circle_stroke(draw(snap(pt)), 5., Stroke::new(1.5_f32, TEAL));
            }
        }
    }
    fn variant(&mut self, ui: &mut Ui, axis: Edge, q: &Resultat, existing: bool) -> bool {
        let mut accept = false;
        let first = if let Some(err) = &q.error {
            txt(err).color(RED)
        } else {
            let delta = meters(q.length - axis.length());
            txt(format!(
                "{} m   ·   +{} m   ·   {} Bögen   ·   {}",
                meters(q.length),
                delta,
                q.bends,
                count(&q.hits)
            ))
            .color(if q.free() { TEAL } else { RED })
        };
        ui.add(Label::new(first).truncate());
        ui.horizontal(|ui| {
            let same = existing && q.bends == 0;
            accept = ui
                .add_enabled_ui(q.free() && !same, |ui| {
                    button(ui, 144., "Weg einfügen", true)
                })
                .inner
                .clicked();
            if button(ui, 110., "Verwerfen", false).clicked() {
                self.reject()
            }
            if let Some(w) = self.study.as_mut().and_then(|s| s.ways.get_mut(self.index)) {
                if w.manual {
                    if ui
                        .add_enabled(!w.via.is_empty(), Button::new("Punkt zurück"))
                        .clicked()
                    {
                        w.via.pop();
                    }
                    ui.toggle_value(&mut self.manual, "Punkte setzen");
                }
            }
        });
        accept
    }
}
enum Action {
    None,
    Search(bool),
    Accept,
    Request(Inquiry),
    Remove(usize),
}
fn panel(ui: &mut Ui, state: &mut State, action: &mut Action, g: &Network, d: &Doc, b: &Book) {
    let c = &mut state.cfg;
    network_pair(ui, g, c, d, b);
    let Ok(axis) = c.axis(g, b) else {
        ui.label(txt("Zwei Punkte desselben Strangs wählen.").color(RED));
        return;
    };
    ui.label(txt(format!(
        "{}   ·   {}   ·   {} m",
        g.points[&c.from].group_name(),
        size(c.size),
        meters(axis.length())
    )));
    ui.horizontal(|ui| {
        ui.label(txt("Reserve in mm"));
        ui.add(
            DragValue::new(&mut c.tray)
                .prefix("Netz ")
                .range(0.0..=2000.),
        );
        ui.add(
            DragValue::new(&mut c.part)
                .prefix("Bau ")
                .range(0.0..=2000.),
        );
    });
    ui.collapsing("Freigabezone und Priorität", |ui| {
        ui.label(txt("Koordinaten in Metern, einschließlich Reserven"));
        for (name, p) in [("Von", &mut c.lo), ("Bis ", &mut c.hi)] {
            ui.horizontal(|ui| {
                ui.label(txt(name));
                ui.add(
                    DragValue::new(&mut p.x)
                        .speed(0.05)
                        .range(-100000.0..=100000.)
                        .prefix("X "),
                );
                ui.add(
                    DragValue::new(&mut p.y)
                        .speed(0.05)
                        .range(-100000.0..=100000.)
                        .prefix("Y "),
                );
            });
        }
        ui.horizontal(|ui| {
            ui.selectable_value(&mut c.priority, 0, "Kurzer Weg");
            ui.selectable_value(&mut c.priority, 1, "Wenige Bögen");
        });
        if ui.button("Zone auf Grundriss setzen").clicked() {
            c.zone(g, d, b)
        }
    });
    ui.horizontal(|ui| {
        if button(ui, 144., "Wege berechnen", true).clicked() {
            *action = Action::Search(false)
        }
        if button(ui, 123., "Manuell", false).clicked() {
            *action = Action::Search(true)
        }
    });
    ui.separator();
    let modell = koerper::Modell::direkt(d, b);
    let hits = befunde(axis, *c, g, d, b, true, &modell);
    if !modell.luecken.is_empty() {
        ui.collapsing(format!("Nicht vollständig geprüft · {}", modell.luecken.len()), |ui| {
            for l in &modell.luecken { ui.label(txt(l)); }
        });
    }
    ui.label(bold("Direkte Strecke", 15.));
    ui.label(txt(count(&hits)));
    if !hits.is_empty() {
        state.finding = state.finding.min(hits.len() - 1);
        ui.horizontal_wrapped(|ui| {
            for (i, h) in hits.iter().enumerate().take(40) {
                if ui
                    .selectable_label(
                        i == state.finding,
                        bold((i + 1).to_string(), 13.).color(style(h)),
                    )
                    .on_hover_text(&h.title)
                    .clicked()
                {
                    state.finding = i
                }
            }
        });
        if hits.len() > 40 {
            ui.add(
                DragValue::new(&mut state.finding)
                    .range(0..=hits.len() - 1)
                    .prefix("Index "),
            );
        }
        let hit = &hits[state.finding];
        ui.label(
            bold(
                format!(
                    "{}   ·   {}",
                    hit.title,
                    if hit.hard {
                        "Kollision"
                    } else {
                        "Reserve verletzt"
                    }
                ),
                13.,
            )
            .color(style(hit)),
        );
        ui.label(txt(location(hit.p, hit.z)));
        if let Some(ist) = hit.abstand {
            let mass = format!("Lichter Abstand {:.1} mm · Reserve {:.1} mm", ist * 1000., c.tray + c.part);
            ui.label(txt(mass.replace('.', ",")));
        }
        if let Some(inquiry) = Inquiry::new(*c, hit) {
            ui.label(txt(format!(
                "Anfrage   {}   ·   Tiefe {:.0} mm",
                size(inquiry.size),
                inquiry.depth * 1000.
            )));
            if ui
                .add_enabled(
                    !g.inquiries.contains(&inquiry),
                    Button::new("Anfrage vormerken"),
                )
                .on_hover_text("Anfrage lokal vormerken. Das Bauteil bleibt unverändert.")
                .clicked()
            {
                *action = Action::Request(inquiry)
            }
        } else if !hit.hard {
            ui.label(txt("Nur die Reserve ist betroffen. Verlauf prüfen."));
        } else if c.link.is_none() {
            ui.label(txt(
                "Eine Anfrage ist nur an einer bestehenden Strecke möglich.",
            ));
        } else {
            ui.label(txt(
                "Verlauf ändern. Hier ist keine rechtwinklige Anfrage möglich.",
            ));
        }
    }
    if let Some(way) = state
        .study
        .as_ref()
        .filter(|s| s.cfg == *c && s.g == *g && s.b == *b && s.d == *d)
        .and_then(|s| s.ways.get(state.index))
    {
        let q = evaluate(&way.via, axis, *c, g, d, b);
        if !q.hits.is_empty() {
            ui.separator();
            ui.label(bold(format!("Offen im Weg {}", way.title), 14.));
            for hit in q.hits.iter().take(40) {
                ui.label(
                    txt(format!(
                        "{}   ·   {}",
                        hit.title,
                        if hit.hard {
                            "Kollision"
                        } else {
                            "Reserve verletzt"
                        }
                    ))
                    .color(style(hit)),
                );
                ui.label(txt(location(hit.p, hit.z)));
            }
        }
        ui.collapsing("Verlauf und Höhen", |ui| {
            ui.label(txt(format!("Start   {}", location(axis.a, axis.z0))));
            for (i, &(p, z)) in q.points.iter().enumerate() {
                ui.label(txt(format!("{}   {}", i + 1, location(p, z))));
            }
            ui.label(txt(format!("Ziel   {}", location(axis.b, axis.z1))));
        });
    }
    if !g.inquiries.is_empty() {
        ui.separator();
        ui.label(bold("Lokale Anfragen", 14.));
        for (i, r) in g.inquiries.iter().enumerate() {
            ui.push_id(i, |ui| {
                let ok = r.current(g, d, b);
                ui.label(bold(format!("{} · Strecke {}", r.label, r.link), 12.));
                ui.label(
                    txt(format!(
                        "{}   ·   {}",
                        size(r.size),
                        if ok {
                            "Entscheidung offen"
                        } else {
                            "Bezug geändert"
                        }
                    ))
                    .color(if ok { TEAL } else { RED }),
                );
                ui.label(txt(location(r.p, r.z)));
                if ui.small_button("Anfrage entfernen").clicked() {
                    *action = Action::Remove(i)
                }
            });
        }
    }
    ui.separator();
    ui.label(txt("Lokale Wegsuche mit geraden Abschnitten. Öffnungsfüllungen gelten als belegt. Fremdmodelle fließen nur über übernommene Bauteile ein."));
}
impl Editor {
    pub(in crate::netze) fn route_view(&mut self, ui: &mut Ui, w: f32, h: f32, d: &Doc, b: &Book) {
        let st = &mut self.coord;
        if st
            .study
            .as_ref()
            .is_some_and(|s| s.cfg == st.cfg && (s.d != *d || s.b != *b || s.g != self.draft))
            && self
                .base
                .as_ref()
                .is_some_and(|(_, old)| old.network == b.network && old.meta.uid == b.meta.uid)
        {
            if let Err(reason) = self.draft.update(d, b) {
                self.info = reason;
                return;
            }
            self.base = Some((d.clone(), b.clone()));
            self.info = match st.refresh(&self.draft, d, b) {
                Ok(()) => {
                    "Modell geändert. Wege neu berechnet. Verlauf und Reserven erneut prüfen."
                        .into()
                }
                Err(reason) => reason,
            };
        }
        let g = &self.draft;
        if !st.initialized {
            st.pick(g, d, b, self.selected)
        }
        if g.points.len() < 2 {
            st.initialized = false;
            ui.allocate_ui(vec2(w,h),|ui|{
                ui.label(bold("Zwei Anschlüsse im selben Strang setzen",18.));
                ui.label(txt("Im Grundriss Start und Ziel anlegen oder ein Beispiel öffnen. Für eine offene Verbindung die automatische Verbindung ausschalten."));
                if ui.button("Zum Grundriss").clicked(){self.view=0;}
            });
            return;
        }
        let mut action = Action::None;
        let stale = st.stale(g, d, b);
        let c = st.cfg;
        let old_model = self
            .base
            .as_ref()
            .is_some_and(|(doc, book)| doc != d || book != b);
        ui.horizontal(|ui| {
            let top = Layout::top_down(Align::Min);
            ui.allocate_ui_with_layout(vec2(w - 330., h), top, |ui| {
                let Ok(axis) = c.axis(g,b) else {
                    ui.label(txt("Start und Ziel wählen."));
                    return;
                };
                let hits = findings(axis,c,g,d,b);
                ui.horizontal(|ui| {
                    if let Some(study) = st.study.as_ref().filter(|_| !stale) {
                        for (i,v) in study.ways.iter().enumerate() {
                            let q = evaluate(&v.via,axis,c,g,d,b);
                            let name = if v.manual && v.title != "Manuell" {
                                format!("{} · bearbeitet",v.title)
                            } else {
                                v.title.clone()
                            };
                            let text = format!("{name}   {} m",meters(q.length));
                            let label = bold(text,13.).color(way_color(v));
                            let details = format!("{} Bögen   ·   +{} m   ·   {}",
                                q.bends,meters(q.length-axis.length()),count(&q.hits));
                            if ui.selectable_label(i == st.index,label).on_hover_text(details).clicked() {
                                st.index = i;
                                st.drag = None;
                                st.manual = false;
                            }
                        }
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center),|ui| {
                        let hint = if st.manual {"Punkte setzen"} else {"Griffe ziehen"};
                        let level = b.level_name(g.points[&c.from].ix);
                        ui.add(Label::new(txt(format!("{level}   ·   {hint}"))).truncate());
                    });
                });
                st.diagram(ui,(h-100.).max(135.),g,d,b,axis,&hits,stale);
                if stale || old_model {
                    ui.label(txt("Modell oder Vorgaben geändert. Bitte neu berechnen.").color(RED));
                } else if let Some(v) = st.study.as_ref().and_then(|s| s.ways.get(st.index)) {
                    let q = evaluate(&v.via,axis,c,g,d,b);
                    if st.variant(ui,axis,&q,c.link.is_some()) {
                        action = Action::Accept
                    }
                } else {
                    ui.label(txt(if st.message.is_empty() {
                        "Direktweg mit Reserven. Varianten berechnen oder einen Weg selbst zeichnen."
                    } else {
                        &st.message
                    }));
                }
            });
            ui.allocate_ui_with_layout(vec2(316.,h), top, |ui| {
                ScrollArea::vertical()
                    .id_salt("network.routes")
                    .max_height(h)
                    .auto_shrink([false,false])
                    .show(ui, |ui| panel(ui,st,&mut action,g,d,b));
            });
        });
        match action {
            Action::Search(manual) => {
                if old_model {
                    if self.base.as_ref().is_none_or(|(_, old)| {
                        old.network != b.network || old.meta.uid != b.meta.uid
                    }) {
                        self.info =
                            "Netz im Projekt geändert. Entwurf schließen und neu öffnen.".into();
                        return;
                    }
                    if let Err(reason) = self.draft.update(d, b) {
                        self.info = reason;
                        return;
                    }
                    self.base = Some((d.clone(), b.clone()));
                }
                self.info = match st.search(&self.draft, d, b, manual) {
                    Ok(()) => {
                        if st.message.is_empty() {
                            String::new()
                        } else {
                            st.message.clone()
                        }
                    }
                    Err(err) => err,
                };
            }
            Action::Accept => {
                match st.stage(&self.draft, d, b) {
                    Err(err) => self.info = err,
                    Ok(next) => {
                        self.draft = next;
                        self.selected = Some(c.to);
                        self.view = 0;
                        self.coord = State::default();
                        self.info="Weg im Netzentwurf. Mit „Netz übernehmen“ wird er im Projekt gespeichert.".into();
                    }
                }
            }
            Action::Request(r) => {
                self.draft.inquiries.push(r);
                st.study = None;
                self.info="Anfrage im Entwurf vorgemerkt. Keine Änderung am Tragwerk. Entscheidung offen.".into();
            }
            Action::Remove(i) => {
                self.draft.inquiries.remove(i);
                st.study = None;
                self.info = "Anfrage aus dem Entwurf entfernt.".into()
            }
            Action::None => {}
        }
    }
}
