use super::zeichnung::Box2;
use super::*;
pub(super) struct Picker {
    pub room: usize,
    pub wall: usize,
    pub page: Page,
    pub cut: usize,
    pub fields: bool,
    pub custom: bool,
    pub a: Option<[f64; 2]>,
    pub issue: String,
    pub photo: Option<Box<bild::ansicht::Editor>>,
}
impl Default for Picker {
    fn default() -> Self {
        Self {
            room: 0,
            wall: 0,
            page: Page::Plan,
            cut: 0,
            fields: false,
            custom: false,
            a: None,
            issue: String::new(),
            photo: None,
        }
    }
}
fn field(ui: &mut Ui, label: &str, value: &mut f64, lo: f64, hi: f64, k: f64, unit: &str) {
    ui.horizontal(|ui| {
        ui.label(txt(label).size(14.));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let mut display = *value * k;
            let response = ui.add_sized(
                vec2(122., 27.),
                egui::DragValue::new(&mut display)
                    .range(lo..=hi)
                    .speed(if k == 1. { 0.01 } else { 1. })
                    .custom_parser(|s| s.trim().replace(',', ".").parse::<f64>().ok())
                    .custom_formatter(move |x, _| if k == 1. { dist(x) } else { format!("{x:.0}") })
                    .suffix(unit),
            );
            if response.changed() && display.is_finite() {
                *value = display / k
            }
        });
    });
}
fn dim(ui: &mut Ui, label: &str, v: &mut f64, lo: f64, hi: f64) {
    field(ui, label, v, lo, hi, 1000., " mm")
}
impl Picker {
    pub fn new(e: &Edit) -> Self {
        let mut v = Self::default();
        v.room = e
            .recipe
            .rooms
            .iter()
            .position(|q| q.keep)
            .unwrap_or_default();
        v.wall = e.data.rooms[v.room]
            .walls
            .iter()
            .position(|w| !w.gaps.is_empty())
            .unwrap_or_default();
        v
    }
    fn stop(&mut self) {
        self.a = None;
        self.custom = false;
        self.issue.clear()
    }
    fn select(&mut self, i: usize, j: usize) {
        self.room = i;
        self.wall = j;
        self.cut = 0;
        self.stop();
    }
    pub fn reset(&mut self, e: &mut Edit) {
        let keep = e.recipe.rooms[self.room].keep;
        e.recipe.rooms[self.room] = Choice::new(
            self.room,
            &e.data.rooms[self.room],
            e.recipe.transform.scale,
        );
        e.recipe.rooms[self.room].keep = keep;
        self.cut = 0;
        self.stop();
    }
    pub fn hint(&self, e: &Edit) -> String {
        if !self.issue.is_empty() {
            return self.issue.clone();
        }
        let v = &e.recipe.rooms[self.room];
        let r = &e.data.rooms[self.room];
        if let Err(q) = v.axes(r, &e.recipe.transform) {
            return q;
        }
        if self.custom {
            return if self.a.is_none() {
                "Erste Ecke der neuen Öffnung in der Wandansicht wählen."
            } else {
                "Gegenüberliegende Ecke wählen. Die Maße lassen sich anschließend ändern."
            }
            .into();
        }
        match self.page{
            Page::Plan=>"Türkis zeigt die gemessene Innenseite. Eine Wand oder ihre Nummer anklicken, um sie zu bearbeiten.".into(),
            Page::Profile=>"Orange zeigt offene Lücken. Rote Punkte liegen im Ausschnitt oder über der Wand.".into(),
            Page::Site=>format!("Bezugspunkt im Scan    {} / {} m    ·    Z {} m    ·    Höhe des Geschosses {} m",dist(e.recipe.transform.origin[0]),dist(e.recipe.transform.origin[1]),dist(r.floor),dist(height(&e.start.book))),
        }
    }
    fn header(&mut self, ui: &mut Ui, e: &mut Edit, narrow: bool) {
        ui.horizontal(|ui| {
            ui.label(bold("Bestand", 19.));
            if !narrow {
                ui.separator();
            }
            for (p, s) in [
                (Page::Plan, "Grundriss"),
                (Page::Profile, "Wandansicht"),
                (Page::Site, "Lage"),
            ] {
                if ui.selectable_value(&mut self.page, p, s).changed() {
                    self.stop();
                    self.fields = false
                }
            }
            if narrow {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.selectable_value(&mut self.fields, true, "Maße");
                    ui.selectable_value(&mut self.fields, false, "Bild");
                });
            }
        });
        ui.separator();
        ui.horizontal(|ui| {
            let mut i = self.room;
            egui::ComboBox::from_id_salt("Bereich im Scan")
                .width(if narrow { 132. } else { 175. })
                .selected_text(format!(
                    "Bereich {} / {}",
                    self.room + 1,
                    e.data.rooms.len()
                ))
                .show_ui(ui, |ui| {
                    for (k, q) in e.recipe.rooms.iter().enumerate() {
                        ui.selectable_value(&mut i, k, format!("{}  ·  {}", k + 1, q.name));
                    }
                });
            if i != self.room {
                self.select(i, 0)
            }
            let r = &e.data.rooms[i];
            let q = &mut e.recipe.rooms[i];
            if self.page != Page::Site {
                let mut j = self.wall;
                egui::ComboBox::from_id_salt("Wand im Scan")
                    .width(125.)
                    .selected_text(format!("Wand {} / {}", j + 1, r.walls.len()))
                    .show_ui(ui, |ui| {
                        for (k, a) in r.walls.iter().enumerate() {
                            ui.selectable_value(
                                &mut j,
                                k,
                                format!(
                                    "Wand {}   ·   {} m{}",
                                    k + 1,
                                    dist(a.length()),
                                    if !a.gaps.is_empty() {
                                        "   ·   Lücke"
                                    } else {
                                        ""
                                    }
                                ),
                            );
                        }
                    });
                if j != self.wall {
                    self.select(i, j)
                }
                if ui.small_button("‹").on_hover_text("Vorige Wand").clicked() {
                    self.select(i, (j + r.walls.len() - 1) % r.walls.len());
                }
                if ui.small_button("›").on_hover_text("Nächste Wand").clicked() {
                    self.select(i, (j + 1) % r.walls.len());
                }
            }
            ui.checkbox(&mut q.keep, "Aufnehmen");
            if !narrow {
                let n = q
                    .walls
                    .iter()
                    .flat_map(|w| &w.cuts)
                    .filter(|v| v.label == Class::Open)
                    .count();
                short(
                    ui,
                    format!(
                        "{} Wände    ·    {} Lücken offen    ·    {} m Höhe",
                        r.walls.len(),
                        n,
                        dist(r.height)
                    ),
                    SUB,
                );
            }
        });
        ui.add_space(6.);
    }
    fn overview(&mut self, ui: &mut Ui, e: &mut Edit) {
        let i = self.room;
        let j = self.wall;
        let r = &e.data.rooms[i];
        let t = &e.recipe.transform;
        let q = &mut e.recipe.rooms[i];
        let f = &r.walls[j];
        ui.label(bold(
            format!("Wand {}   ·   Fläche {}", j + 1, f.plane.face),
            16.,
        ));
        ui.label(txt(format!(
            "{} m innen    ·    {} Punkte",
            dist(f.length() * t.scale),
            f.plane.support
        )));
        let v = &mut q.walls[j];
        if ui.checkbox(&mut v.create, "Wand zeichnen").changed() && !v.create {
            q.slab = false;
            q.ceiling = false
        }
        dim(ui, "Wandstärke", &mut v.thick, 30., 1800.);
        if ui
            .button("Für alle Wände im Bereich")
            .on_hover_text("Diese Wandstärke auf alle Wände im aktuellen Bereich übertragen")
            .clicked()
        {
            let w = v.thick;
            for q in &mut q.walls {
                q.thick = w;
            }
        }
        short(ui, "Stärke und Material bleiben Annahmen.", SUB);
        if ui.button("Öffnungen bearbeiten").clicked() {
            self.page = Page::Profile;
            self.fields = false
        }
        ui.separator();
        ui.label(bold("Innenkante korrigieren", 14.));
        let v = &mut q.walls[j];
        dim(ui, "Anfang ΔX", &mut v.offset.x, -2000., 2000.);
        dim(ui, "Anfang ΔY", &mut v.offset.y, -2000., 2000.);
        if !r.closed && j == r.walls.len() - 1 {
            dim(ui, "Ende ΔX", &mut q.end.x, -2000., 2000.);
            dim(ui, "Ende ΔY", &mut q.end.y, -2000., 2000.);
        }
        if ui.button("Ecke wie im Scan").clicked() {
            v.offset = Pt::default();
        }
        ui.label(txt("Eine gemeinsame Ecke ändert beide angrenzenden Wände. X nach rechts, Y nach unten.").size(12.5).color(SUB));
        let p = e.proof.face(f.plane.face);
        match q.axes(r, t) {
            Ok((adj, axes)) => {
                let [a, b] = axes[j];
                let axis = (b - a) * (1. / a.dist(b).max(1e-12));
                let span = [
                    dot(t.map(adj.walls[j].a) - a, axis),
                    dot(t.map(adj.walls[j].b) - a, axis),
                ];
                let (p95, high) = vergleich::plane_error(
                    span,
                    a,
                    b,
                    q.walls[j].thick,
                    q.height,
                    height(&e.start.book),
                    t,
                    p,
                    f,
                );
                ui.separator();
                ui.label(bold("Abstand zum Wandmodell", 14.));
                ui.label(
                    txt(format!("P95 {}   ·   Max. {}", measure(p95), measure(high))).size(13.),
                );
                let shift = f.tilt() * f.height * 1000.;
                ui.label(
                    txt(format!(
                        "Messfläche am Kopf {:+.1} mm aus dem Lot. Die Modellwand steht lotrecht.",
                        shift
                    )
                    .replace('.', ","))
                    .size(12.5)
                    .color(if shift.abs() > 20. { RED } else { SUB }),
                );
            }
            Err(err) => {
                ui.colored_label(RED, err);
            }
        }
    }
    fn place(&mut self, ui: &mut Ui, e: &mut Edit) {
        let r = &e.data.rooms[self.room];
        let t = &mut e.recipe.transform;
        let q = &mut e.recipe.rooms[self.room];
        let target = height(&e.start.book);
        ui.label(bold("Lage im Projekt", 16.));
        ui.label(
            txt(format!(
                "{}    ·    {} m",
                e.start.book.level_name(e.start.book.index()),
                dist(target)
            ))
            .size(14.),
        );
        if t.aligned {
            ui.label(txt("Die Lage folgt dem geprüften Scanbezug. Bei einem Wechsel den Abgleich erneut prüfen.").size(13.).color(SUB));
            if ui.button("Eigene Lage angeben").clicked() {
                t.aligned = false;
            }
        } else {
            ui.label(
                txt("Punkt am weißen Ring setzen. Der Raum bleibt im aktiven Geschoss.")
                    .size(13.)
                    .color(SUB),
            );
            field(ui, "Projekt X", &mut t.at.x, -100000., 100000., 1., " m");
            field(ui, "Projekt Y", &mut t.at.y, -100000., 100000., 1., " m");
            field(ui, "Drehung", &mut t.angle, -360., 360., 1., " °");
            field(ui, "Z-Versatz", &mut t.z, -1e9, 1e9, 1., " m");
            if ui.button("Boden auf Geschosshöhe").clicked() {
                t.z = target - r.floor;
            }
            if e.data.frame != Frame::Station && ui.button("Scanbezug wiederherstellen").clicked() {
                if let Ok(v) =
                    Transform::for_plan(&e.start.doc, &e.start.book, &e.data.frame, &e.data.rooms)
                {
                    *t = v;
                }
            }
        }
        let dz = r.floor + t.z - target;
        ui.label(
            txt(format!("Höhenversatz {} mm", delta(dz * 1000.))).color(if dz.abs() > 0.02 {
                RED
            } else {
                TEAL
            }),
        );
        ui.separator();
        ui.label(bold("Raum und Platten", 15.));
        ui.add(
            egui::TextEdit::singleline(&mut q.name)
                .char_limit(38)
                .desired_width(ui.available_width()),
        );
        dim(ui, "Lichte Höhe", &mut q.height, 300., 100000.);
        if r.closed && q.walls.iter().all(|w| w.create) {
            ui.checkbox(&mut q.slab, "Bodenplatte");
            if q.slab {
                dim(ui, "Stärke Boden", &mut q.lower, 20., 3000.);
            }
            ui.checkbox(&mut q.ceiling, "Deckenplatte");
            if q.ceiling {
                dim(ui, "Stärke Decke", &mut q.upper, 20., 3000.);
            }
            if r.base.is_none() || r.ceiling.is_none() {
                ui.colored_label(
                    RED,
                    "Flächenbeleg für Boden oder Decke fehlt. Höhe manuell prüfen.",
                );
            }
            ui.label(
                txt("Platten folgen der Innenkontur. Die Dicke wird angenommen.")
                    .color(SUB)
                    .size(12.5),
            );
        } else {
            ui.label(txt("Offener Wandzug. Keine ergänzten Platten.").color(SUB));
        }
    }
    fn profile(&mut self, ui: &mut Ui, e: &mut Edit, narrow: bool) {
        let i = self.room;
        let j = self.wall;
        let t = &e.recipe.transform;
        let r = &e.data.rooms[i];
        let w = &r.walls[j];
        let q = &mut e.recipe.rooms[i];
        let adj = q.adjusted(r, t).ok();
        let s = &mut q.walls[j];
        let n = s.cuts.len();
        ui.horizontal_wrapped(|ui| {
            ui.label(bold(format!("Wand {}", j + 1), 16.));
            if n > 0 {
                egui::ComboBox::from_id_salt("Wandlücken")
                    .width(125.)
                    .selected_text(format!("Lücke {} / {n}", self.cut + 1))
                    .show_ui(ui, |ui| {
                        for (k, a) in s.cuts.iter().enumerate() {
                            ui.selectable_value(
                                &mut self.cut,
                                k,
                                format!("{}  ·  {}", k + 1, a.label.label()),
                            );
                        }
                    });
            }
        });
        if ui
            .button(if self.custom {
                "Zeichnen abbrechen"
            } else {
                "Zwei Ecken setzen"
            })
            .clicked()
        {
            self.custom = !self.custom;
            self.a = None;
            self.fields = false;
        }
        if n == 0 {
            ui.label(
                txt("Keine eindeutig begrenzte Lücke. Zeichne eine Öffnung in die Wandansicht.")
                    .color(SUB),
            );
            return;
        }
        self.cut = self.cut.min(n - 1);
        let c = &mut s.cuts[self.cut];
        let source = c.source.and_then(|k| w.gaps.get(k));
        if let Some(g) = source {
            let u = if g.door() {
                "Bodengleich"
            } else {
                "Beidseitig begrenzt"
            };
            ui.label(
                txt(format!("{u}   ·   Raster {:.0} mm", mm(g.step)))
                    .size(13.)
                    .color(SUB),
            );
        } else {
            ui.label(
                txt("Von Hand eingezeichnet. Kein eigener Flankennachweis.")
                    .size(13.)
                    .color(RED),
            );
        }
        ui.horizontal_wrapped(|ui| {
            for a in [Class::Window, Class::Door, Class::Blocked, Class::Open] {
                if ui.selectable_label(c.label == a, a.label()).clicked() {
                    c.switch_class(a, Cut::sill_pair(source));
                }
            }
        });
        if ui.button("Mit Bild prüfen").clicked() {
            self.photo = Some(Box::new(bild::ansicht::Editor::new(
                [i, j, self.cut],
                c,
                source,
            )));
            self.a = None;
            self.custom = false;
        }
        if let Some(q) = c.picture.as_ref() {
            ui.label(txt(q.note(c)).size(13.).color(TEAL));
        }
        if c.label == Class::Blocked {
            ui.label(txt("Die Stelle bleibt ohne Öffnung. Ursache vor Ort prüfen.").color(SUB));
        } else {
            dim(ui, "Ab linker Ecke", &mut c.start, 0., 1e7);
            dim(ui, "Breite", &mut c.width, 10., 100000.);
            if c.label != Class::Door {
                dim(ui, "Brüstung", &mut c.sill, 0., 100000.);
            }
            dim(ui, "Höhe", &mut c.height, 10., 100000.);
        }
        if c.label == Class::Open {
            ui.label(txt("Ungeklärt. Keine Öffnung im Modell.").color(SUB));
        }
        let mut remove = false;
        if let Some(g) = source {
            if ui.button("Messwerte wiederherstellen").clicked() {
                let k = c.source.unwrap();
                *c = Cut::new(k, g, t.scale);
            }
            let rows = g.evidence.map(|x| {
                x.map(|p| p.row.to_string())
                    .unwrap_or_else(|| "Boden".into())
            });
            ui.label(bold("Flanken im Original", 14.));
            ui.label(
                txt(format!(
                    "Links {}   ·   Rechts {}\nUnten {}   ·   Oben {}",
                    rows[0], rows[1], rows[2], rows[3]
                ))
                .size(13.),
            );
            ui.label(
                txt(format!(
                    "Anzahl der Stützpunkte   {} / {} / {} / {}",
                    g.support[0], g.support[1], g.support[2], g.support[3]
                ))
                .size(12.)
                .color(SUB),
            );
        } else if ui.button("Eigene Lücke entfernen").clicked() {
            remove = true
        }
        if let Some(kind) = c.label.kind() {
            let d = adj.as_ref().map_or(w, |r| &r.walls[j]);
            let [a, b] = c.points(d, t, s.thick);
            let item = Item {
                a,
                b,
                kind,
                sill: c.sill,
                height: c.height,
                ..Default::default()
            };
            let floor = height(&e.start.book);
            let points = e.proof.face(w.plane.face);
            let conflicts = vergleich::blocked(&item, floor, t, points);
            ui.label(
                bold(format!("Messpunkte in der Öffnung    {conflicts}"), 13.)
                    .color(if conflicts > 0 { RED } else { TEAL }),
            );
            if let Some(g) = source {
                let [l, r, b, h] = vergleich::delta(w, r, t, g, &item, floor);
                ui.label(
                    txt(format!(
                        "Abstand zur abgeleiteten Kante in mm\nL {}    R {}    U {}    O {}",
                        delta(l),
                        delta(r),
                        delta(b),
                        delta(h)
                    ))
                    .size(12.5)
                    .color(SUB),
                );
            }
        }
        if remove {
            s.cuts.remove(self.cut);
            self.cut = self.cut.saturating_sub(1);
        }
        if narrow && ui.button("Im Bild prüfen").clicked() {
            self.fields = false;
        }
    }
    fn image(&mut self, ui: &mut Ui, e: &mut Edit, p: &Plan, w: f32, h: f32, narrow: bool) {
        let i = self.room;
        let j = self.wall;
        let r = &e.data.rooms[i];
        let f = &r.walls[j];
        let t = &e.recipe.transform;
        match self.page {
            Page::Plan => {
                if let Some(k) = floor(ui, w, h, e, i, j) {
                    let again = j == k;
                    self.select(i, k);
                    if again || narrow {
                        self.page = Page::Profile
                    }
                }
            }
            Page::Site => {
                if let Some(k) = site(ui, w, h, e, p, i) {
                    self.select(k, 0)
                }
            }
            Page::Profile => {
                let q = &e.recipe.rooms[i];
                let s = &q.walls[j];
                let projected = q.adjusted(r, t).ok();
                let new = projected.as_ref().map_or(f, |v| &v.walls[j]);
                let cuts = s
                    .cuts
                    .iter()
                    .enumerate()
                    .map(|(index, c)| {
                        let [a, b] = c.points(new, t, s.thick);
                        let item = Item {
                            a,
                            b,
                            sill: c.sill,
                            height: c.height,
                            ..Default::default()
                        };
                        Box2 {
                            bounds: vergleich::project(f, r, t, &item, height(&e.start.book)),
                            class: c.label,
                            active: index == self.cut,
                        }
                    })
                    .collect::<Vec<_>>();
                let at = side(
                    ui,
                    w,
                    h,
                    r,
                    j,
                    e.proof.face(f.plane.face),
                    t,
                    &cuts,
                    q.height,
                    self.a,
                    self.custom,
                );
                if let Some([x, z]) = at {
                    if self.custom {
                        if let Some([first, second]) = self.a.take() {
                            let low = m(second.min(z));
                            let bottom = if low < 0.035 { 0. } else { low };
                            let width = m((first - x).abs());
                            let high = m(second.max(z)) - bottom;
                            if width < 0.05 || high < 0.05 {
                                self.issue =
                                    "Für eine Öffnung die beiden Ecken weiter auseinander setzen."
                                        .into();
                                return;
                            }
                            let list = &mut e.recipe.rooms[i].walls[j].cuts;
                            if list.len() >= 200 {
                                self.issue =
                                    "Für diese Wand sind höchstens 200 Lücken möglich.".into();
                                return;
                            }
                            list.push(Cut {
                                label: Class::Open,
                                source: None,
                                picture: None,
                                start: m(first.min(x)),
                                width,
                                sill: bottom,
                                height: high,
                            });
                            self.cut = list.len() - 1;
                            self.stop();
                            self.fields = narrow;
                        } else {
                            self.a = Some([x, z]);
                            self.issue.clear();
                        }
                    } else if let Some(k) = cuts.iter().position(|v| {
                        x >= v.bounds[0] - 0.05
                            && x <= v.bounds[1] + 0.05
                            && z >= v.bounds[2] - 0.05
                            && z <= v.bounds[3] + 0.05
                    }) {
                        self.cut = k;
                        self.fields = narrow;
                    }
                }
            }
        }
    }
    pub fn draw(&mut self, ui: &mut Ui, e: &mut Edit, p: &Plan, w: f32, h: f32) -> bool {
        let narrow = w < 874.;
        let before = e.recipe.clone();
        self.header(ui, e, narrow);
        let full = (h - 24.).max(146.);
        let side = if narrow {
            w
        } else {
            (w * 0.34).clamp(335., 410.)
        };
        let digit = if self.page == Page::Profile {
            1
        } else if self.page == Page::Site {
            2
        } else {
            0
        };
        ui.horizontal_top(|ui| {
            if !narrow || !self.fields {
                let area = if narrow { w } else { w - side - 15. };
                ui.allocate_ui_with_layout(vec2(area, full), Layout::top_down(Align::Min), |ui| {
                    ui.set_width(area);
                    ui.set_height(full);
                    self.image(ui, e, p, area, full, narrow);
                });
            }
            if !narrow || self.fields {
                let side = side.min(ui.available_width());
                ui.allocate_ui_with_layout(vec2(side, full), Layout::top_down(Align::Min), |ui| {
                    ui.set_width(side);
                    ui.set_height(full);
                    ScrollArea::vertical()
                        .id_salt(("Befundwerte", digit, self.room, self.wall))
                        .max_height(full)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.set_width((side - 14.).max(164.));
                            match self.page {
                                Page::Site => self.place(ui, e),
                                Page::Plan => self.overview(ui, e),
                                Page::Profile => self.profile(ui, e, narrow),
                            }
                        });
                });
            }
        });
        before != e.recipe
    }
}
