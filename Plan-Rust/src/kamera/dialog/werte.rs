use super::*;
const PARAMETERS: [&str; 8] = [
    "Brennweite x · px",
    "Brennweite y · px",
    "Hauptpunkt x · px",
    "Hauptpunkt y · px",
    "Radial k1",
    "Radial k2",
    "Tangential p1",
    "Tangential p2",
];
fn values(l: Lens) -> [f64; 8] {
    [l.fx, l.fy, l.cx, l.cy, l.k1, l.k2, l.p1, l.p2]
}
fn controls(ui: &mut Ui, l: &mut Lens) {
    let before = l.size;
    ui.label(bold("Orientierte Bildgröße", 15.));
    ui.horizontal_wrapped(|ui| {
        ui.label(txt("Breite"));
        ui.add(
            DragValue::new(&mut l.size[0])
                .range(64..=20000)
                .suffix(" px"),
        );
        ui.label(txt("Höhe"));
        ui.add(
            DragValue::new(&mut l.size[1])
                .range(64..=20000)
                .suffix(" px"),
        );
    });
    if before != l.size
        && *l
            == (Lens {
                size: l.size,
                ..Lens::pinhole(before)
            })
    {
        *l = Lens::pinhole(l.size)
    }
    ui.add_space(6.);
    Grid::new("Manuelle Optik")
        .min_col_width(85.)
        .spacing(vec2(12., 6.))
        .show(ui, |ui| {
            let refs = [
                &mut l.fx, &mut l.fy, &mut l.cx, &mut l.cy, &mut l.k1, &mut l.k2, &mut l.p1,
                &mut l.p2,
            ];
            for (i, x) in refs.into_iter().enumerate() {
                let d = if i < 4 { 3 } else { 6 };
                ui.label(txt(PARAMETERS[i]));
                ui.add(
                    DragValue::new(x)
                        .speed(if i < 4 { 0.1 } else { 0.0001 })
                        .fixed_decimals(d)
                        .custom_formatter(move |v, _| number(v, d))
                        .custom_parser(parse),
                );
                ui.end_row();
            }
        });
    if ui.button("Verzeichnung auf null setzen").clicked() {
        l.k1 = 0.;
        l.k2 = 0.;
        l.p1 = 0.;
        l.p2 = 0.
    }
}
fn source(p: &Profile) -> &'static str {
    match p.origin {
        Origin::Example => "Beispiel",
        Origin::Measured => "Aus Messfeld",
        Origin::Manual => "Von Hand",
    }
}
impl Editor {
    fn measurements(&mut self, ui: &mut Ui, p: &Profile) {
        if p.origin == Origin::Manual {
            ui.label(bold("Manuelle Eingabe", 14.));
            ui.label(txt("Keine unabhängige Bildkontrolle. Angaben des Objektivs mit der verwendeten Kamera und Auflösung vergleichen."));
            return;
        }
        let Ok(q) = quality(p.lens, &p.samples) else {
            return;
        };
        let count = p.samples.len();
        if self.mode == Mode::Field && self.images.len() >= count {
            let discarded = self.images.len() - count + self.errors.len();
            ui.label(bold(
                format!("{count} Bilder verwendet · {discarded} ausgelassen"),
                14.,
            ));
        } else {
            ui.label(bold(format!("{count} geprüfte Bilder"), 14.));
        }
        ui.label(txt(format!(
            "{} Anpassung · RMS {} px",
            q.train,
            number(q.rms, 3)
        )));
        ui.label(txt(format!(
            "{} Kontrollen · p95 {} px · max. {} px",
            q.hold,
            number(q.p95, 3),
            number(q.worst, 3)
        )));
        if p.origin == Origin::Example {
            ui.label(bold("Übung · für Bestandsfotos gesperrt", 13.).color(TEAL));
        }
    }
    fn comparison(&mut self, ui: &mut Ui, p: &Profile) {
        let prior = self.saved.current();
        ui.horizontal_wrapped(|ui| {
            ui.label(bold(
                format!("{} × {} px", p.lens.size[0], p.lens.size[1]),
                15.,
            ));
            ui.label(txt(source(p)));
        });
        if let Some(old) = prior {
            ui.label(txt(format!(
                "Aktiv · {} · {} × {}",
                old.label, old.lens.size[0], old.lens.size[1]
            )));
        }
        if let Some(i) = self.saved.named(&p.label) {
            if self.saved.items[i] != *p {
                ui.label(
                    bold(
                        format!("Ersetzt „{}“ samt Messnachweis.", self.saved.items[i].label),
                        13.,
                    )
                    .color(RED),
                );
                if Some(i) != prior.map(|_| self.saved.active) {
                    ui.label(txt("Vergleich mit dem zu ersetzenden Profil."));
                }
            }
        }
        let before = self
            .saved
            .named(&p.label)
            .and_then(|i| self.saved.items.get(i))
            .or(prior)
            .map(|p| values(p.lens));
        self.measurements(ui, p);
        ui.add_space(4.);
        Grid::new("Optikvergleich")
            .num_columns(3)
            .min_col_width(64.)
            .spacing(vec2(9., 3.))
            .striped(true)
            .show(ui, |ui| {
                for t in ["Parameter", "Bisher", "Auswahl"] {
                    ui.label(bold(t, 12.).color(SUB));
                }
                ui.end_row();
                for (i, v) in values(p.lens).into_iter().enumerate() {
                    let d = if i < 4 { 2 } else { 5 };
                    ui.label(txt(PARAMETERS[i]));
                    ui.label(txt(before
                        .map(|a| number(a[i], d))
                        .unwrap_or_else(|| "–".into())));
                    ui.label(bold(number(v, d), 13.).color(TEAL));
                    ui.end_row();
                }
            });
        if self.mode == Mode::Saved {
            if let Some(s) = p.spacing_mm {
                ui.label(txt(format!("Punktabstand {} mm", number(s, 2))));
            }
            if !p.samples.is_empty() {
                ui.collapsing("Bildnachweise", |ui| {
                    for f in &p.samples {
                        ui.label(bold(&f.photo.name, 13.));
                        ui.horizontal(|ui| {
                            ui.label(txt(format!("SHA-256 · {}…", &f.photo.digest[..16])));
                            if ui.small_button("Kopieren").clicked() {
                                ui.ctx().copy_text(f.photo.digest.clone())
                            }
                        });
                    }
                });
            }
        }
    }
    pub(super) fn values_view(&mut self, ui: &mut Ui, h: f32) {
        ScrollArea::vertical().id_salt(("Kamerawerte",self.tab)).max_height(h).auto_shrink([false,false]).show(ui,|ui|{
            if self.mode==Mode::Field{
                ui.label(bold("Kamera und Aufnahmemodus",14.));
                if ui.add(TextEdit::singleline(&mut self.name).desired_width(f32::INFINITY).char_limit(80).hint_text("z. B. Hauptkamera · 1×")).changed(){self.changed=true;}
                ui.horizontal(|ui|{
                    ui.label(txt("Punktabstand"));
                    if ui.add_enabled(!self.example,DragValue::new(&mut self.spacing).speed(0.1).range(1.0..=500.).fixed_decimals(2).custom_formatter(|n,_|number(n,2)).custom_parser(parse).suffix(" mm")).changed(){
                        self.reset_result();
                    }
                });
                ui.separator();
            }
            if self.mode==Mode::Saved{
                if let Some(a)=self.saved.items.get(self.selected){
                    ui.label(bold(&a.label,16.));
                }
            }
            if let Some(p)=self.proposal(){
                self.comparison(ui,&p);
            }else{
                ui.label(bold("Aufnahme prüfen",15.));
                if !self.images.is_empty(){
                    let n=self.images.iter().filter(|x|x.active&&x.error.is_empty()).count();
                    ui.label(bold(format!("{n} von {} Fotos ausgewählt",self.images.len()),14.).color(if n>=5{TEAL}else{RED}));
                    ui.label(txt("Je Foto fließen 37 der 48 Punkte in die Berechnung ein. 11 Punkte bleiben als Kontrolle zurück."));
                    if n<5{ui.label(txt("Mindestens fünf geeignete Fotos mit derselben Auflösung auswählen."));}
                }else{
                    ui.label(txt("1   Messfeld in Originalgröße auf A4 drucken. Den Abstand auf dem Papier prüfen."));
                    ui.label(txt("2   Fünf bis 24 Aufnahmen derselben Optik laden und die Markierungen vergleichen."));
                    ui.label(txt("3   Profil berechnen und Kontrollwerte vor der Übernahme prüfen."));
                    ui.label(txt("JPEG, PNG oder HEIC mit lokalem FFmpeg."));
                }
            }
            ui.add_space(5.);
            ui.label(txt("Für den Maßstab des Gebäudes ist ein separates Kontrollmaß nötig."));
        });
    }
    pub(super) fn options(&mut self, ui: &mut Ui, h: f32) {
        ScrollArea::vertical()
            .id_salt("Kameraoptionen")
            .max_height(h)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if self.mode == Mode::Manual {
                    let old = self.manual;
                    ui.label(bold("Bezeichnung", 14.));
                    if ui
                        .add(
                            TextEdit::singleline(&mut self.manual_name)
                                .desired_width(f32::INFINITY)
                                .char_limit(80),
                        )
                        .changed()
                    {
                        self.changed = true;
                    }
                    controls(ui, &mut self.manual);
                    if old != self.manual {
                        self.changed = true
                    }
                } else {
                    ui.label(bold("Im Projekt gespeichert", 15.));
                    for (i, p) in self.saved.items.iter().enumerate() {
                        if ui
                            .selectable_label(
                                i == self.selected,
                                format!(
                                    "{}  {}",
                                    p.label,
                                    if self.saved.active == i {
                                        "· Aktiv"
                                    } else {
                                        ""
                                    }
                                ),
                            )
                            .clicked()
                        {
                            self.selected = i
                        }
                        ui.label(txt(format!(
                            "{} · {} × {} px",
                            source(p),
                            p.lens.size[0],
                            p.lens.size[1]
                        )));
                    }
                    if let Some(p) = self
                        .saved
                        .items
                        .get(self.selected)
                        .filter(|p| p.origin != Origin::Example)
                    {
                        ui.separator();
                        if ui.button("Als manuelle Kopie öffnen").clicked() {
                            self.manual = p.lens;
                            self.manual_name =
                                format!("{} · Kopie", p.label.chars().take(71).collect::<String>());
                            self.mode = Mode::Manual;
                            self.changed = true;
                        }
                    }
                }
            });
    }
}
