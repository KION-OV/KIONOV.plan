//! Eigenschaften des Bildes. Sämtliche Werte sind ohne Agenten erreichbar.
use super::*;
use bildkern::{
    licht::{Plaster, Roof, Site, Trim},
    Role,
};
fn field(ui: &mut Ui, name: &str, x: &mut f32, min: f32, max: f32, unit: &str, decimals: usize) {
    ui.horizontal(|ui| {
        ui.add_sized(
            [100., 28.],
            egui::Label::new(txt(name).size(13.5)).halign(Align::Min),
        );
        ui.spacing_mut().slider_width = (ui.available_width() - 113.).clamp(85., 225.);
        ui.add(
            egui::Slider::new(x, min..=max)
                .fixed_decimals(decimals)
                .suffix(unit)
                .clamping(egui::SliderClamping::Edits),
        );
    });
}
pub(super) fn swatch(ui: &mut Ui, name: &str, rgb: [u8; 3], on: bool) -> bool {
    let w = (if ui.max_rect().width() > 510. {
        145.0_f32
    } else {
        141.0_f32
    })
    .min(ui.max_rect().width());
    let (r, response) = ui.allocate_exact_size(vec2(w, 34.), Sense::click());
    if ui.is_rect_visible(r) {
        let paint = ui.painter();
        let col = if on { TEAL } else { EDGE };
        let bg = if on {
            Color32::from_rgb(230, 247, 249)
        } else if response.hovered() {
            PAPER
        } else {
            WHITE
        };
        paint.rect(
            r,
            6,
            bg,
            Stroke::new(if on { 1.6_f32 } else { 1.0_f32 }, col),
            egui::StrokeKind::Inside,
        );
        let sample = Rect::from_center_size(r.left_center() + vec2(18., 0.), vec2(22., 22.));
        let [red, g, b] = rgb;
        paint.rect(
            sample,
            4,
            Color32::from_rgb(red, g, b),
            Stroke::new(0.7_f32, Color32::from_black_alpha(25)),
            egui::StrokeKind::Inside,
        );
        paint.text(
            r.left_center() + vec2(37., 0.),
            Align2::LEFT_CENTER,
            name,
            crate::app::sem(13.),
            if on { TEAL } else { INK },
        );
    }
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}
fn diff(r: &Recipe) -> Vec<(&'static str, String)> {
    vec![
        ("Fassade", r.paint.plaster.label().into()),
        ("Dach", r.paint.roof.label().into()),
        ("Rahmen", r.paint.trim.label().into()),
        ("Umgebung", r.paint.site.label().into()),
        ("Licht", r.sky.label().into()),
        (
            "Fensterlicht",
            format!("{:.1} %", r.paint.window_warmth * 100.),
        ),
        ("Sonnenhöhe", format!("{:.2}°", r.elevation)),
        ("Sonnenrichtung", format!("{:.2}°", r.sun)),
        ("Belichtung", format!("{:+.2} EV", r.ev)),
        (
            "Projektion",
            if r.camera.foot.is_some() {
                "Standpunkt".into()
            } else {
                r.camera.lens.label().into()
            },
        ),
        ("Blick", format!("{:.2}°", r.camera.yaw)),
        ("Neigung", format!("{:.2}°", r.camera.pitch)),
        ("Augenhöhe", format!("{:.2} m", r.camera.eye)),
        ("Brennweite", format!("{:.1} mm", r.camera.mm)),
        ("Zoom", format!("{:.2}×", r.camera.zoom)),
        ("Versatz X", format!("{:.2} %", r.camera.pan[0] * 100.)),
        ("Versatz Y", format!("{:.2} %", r.camera.pan[1] * 100.)),
        ("Geländehöhe", format!("{:.2} m", r.grade)),
        (
            "Seitenverhältnis",
            format!("{} ∶ {}", r.ratio[0], r.ratio[1]),
        ),
    ]
}
fn changes(ui: &mut Ui, o: &Offer, r: &Recipe) {
    if let Some(id) = o.field {
        let material = |x: Recipe| x.paint.surfaces.get(id).unwrap_or(x.paint.plaster).label();
        let [a, b, v] = [o.before, o.after, *r].map(material);
        ui.label(bold(format!("Fläche {id}  ·  {a} → {v}"), 14.).color(TEAL));
        if b != v {
            help(ui, format!("Von Hand geändert. Vorschlag war {b}."))
        }
        if let Some(b) = o.band {
            let [w, h] = b.size();
            help(
                ui,
                format!(
                    "Teilfläche {w:.3} × {h:.3} m · Höhe {:.3} bis {:.3} m",
                    b.level[0], b.level[1]
                )
                .replace('.', ","),
            );
        }
        help(
            ui,
            "Der übrige Putz und alle weiteren Bildeinstellungen bleiben wie zuvor.",
        );
    }
    for (((field, b), (_, q)), (_, v)) in
        diff(&o.before).into_iter().zip(diff(&o.after)).zip(diff(r))
    {
        if b == q && b == v {
            continue;
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(txt(field).size(13.5).color(SUB));
            ui.label(bold(format!("{b} → {v}"), 13.5).color(if b == v { SUB } else { TEAL }));
        });
        if q != v {
            help(ui, format!("Von Hand geändert. Vorschlag war {q}."))
        }
    }
}
impl Session {
    fn optics(&mut self, ui: &mut Ui) {
        let lock = self.offer.as_ref().is_some_and(|o| o.fixed);
        if lock {
            help(ui,"Kamera für diesen Vorschlag gesperrt. Zum Ändern den Vorschlag übernehmen oder verwerfen.")
        }
        let before = self.recipe;
        ui.add_enabled_ui(!lock,|ui|{
            let indoor=self.recipe.camera.foot.is_some();
            title(ui,if indoor{"Kamera im Grundriss"}else{"Blick auf das Gebäude"});
            ui.horizontal_wrapped(|ui|{
                for lens in Lens::ALL {
                    if switch(ui,lens.label(),!indoor&&self.recipe.camera.lens==lens){
                        if indoor{self.recipe.camera=self.origin.camera;}
                        self.recipe.camera.foot=None;
                        self.recipe.camera.lens=lens;
                    }
                }
                if switch(ui,"Standpunkt",indoor)&&!indoor {
                    let level=self.source.book.house.as_ref().map_or(0,|h| h.active);
                    self.set_position(level)
                }
            });
            let positioned=self.recipe.camera.foot.is_some();
            if positioned{
                self.position_ui(ui);
            }else{
                help(ui,match self.recipe.camera.lens{
                    Lens::Straight=>"Senkrechte Kanten bleiben lotrecht. Die Höhe bezieht sich auf den Boden der Szene.",
                    Lens::Aerial=>"Die Kamera blickt schräg auf das Gebäude. Am Bild ziehen, um die Neigung zu verändern.",
                    Lens::Parallel=>"Gleiche Längen bleiben bei gleicher Richtung gleich groß."
                });
            }
            ui.add_space(5.);
            let cam=&mut self.recipe.camera;
            field(ui,"Blickwinkel",&mut cam.yaw,-180.,180.,"°",1);
            if cam.lens==Lens::Straight {
                let max=if positioned{self.map.as_ref().map_or(8.,|m|(m.clear-0.045).clamp(0.16,8.))}else{8.};
                field(ui,"Augenhöhe",&mut cam.eye,0.15,max," m",2)
            }else{field(ui,"Neigung",&mut cam.pitch,0.,89.99,"°",1)}
            if cam.lens!=Lens::Parallel{field(ui,"Brennweite",&mut cam.mm,18.,140.," mm",0)}
            ui.add_space(8.);
            title(ui,"Bildausschnitt");
            field(ui,"Zoom",&mut cam.zoom,0.3,12.,"×",2);
            field(ui,"Horizontal",&mut cam.pan[0],-1.,1.,"",2);
            field(ui,"Vertikal",&mut cam.pan[1],-1.,1.,"",2);
            if action(ui,"Ausgangsblick",163.,true,false){*cam=self.origin.camera}
        });
        if self.recipe.camera.foot.is_some() && self.offer.is_none() {
            self.fixed = true
        }
        self.edit(before, ui.input(|s| s.pointer.primary_down()));
        ui.add_space(7.);
        self.mark_button(ui);
    }
    pub(super) fn mark_button(&mut self, ui: &mut Ui) {
        if self.offer.is_some() {
            return;
        }
        let allowed = self.preview.status(&self.recipe)
            && self
                .preview
                .latest
                .as_ref()
                .is_some_and(|b| b.key.q != Quality::Motion);
        if action(ui, "Blick für Vergleich merken", 245., allowed, false) {
            self.keep_before();
            self.compare = Compare::After;
            self.final_mode = false;
            self.info =
                "Vergleichsbild gemerkt. Die Trennlinie lässt sich im Bild verschieben.".into();
        }
        if self.preview.pinned.is_some() && ui.button("Vergleich entfernen").clicked() {
            self.compare = Compare::After;
            self.preview.pinned = None;
        }
    }
    fn materials(&mut self, ui: &mut Ui, small: bool) {
        if self.field_tools(ui, small) {
            return;
        }
        let before = self.recipe;
        title(ui, "Licht");
        ui.horizontal_wrapped(|ui| {
            for l in Light::ALL {
                if switch(ui, l.label(), l == self.recipe.sky) {
                    self.recipe.mood(l)
                }
            }
        });
        let r = &mut self.recipe;
        field(ui, "Richtung", &mut r.sun, -180., 180., "°", 0);
        field(ui, "Sonnenhöhe", &mut r.elevation, 1., 89.99, "°", 0);
        field(ui, "Belichtung", &mut r.ev, -3., 3., " EV", 1);
        let mut glow = r.paint.window_warmth * 100.;
        field(ui, "Fensterlicht", &mut glow, 0., 100., " %", 0);
        if glow != 100. * r.paint.window_warmth {
            r.paint.window_warmth = glow / 100.
        }
        macro_rules! materials {
            ($name:expr,$opts:ty,$attr:ident,$role:expr) => {
                ui.add_space(7.);
                title(ui, $name);
                ui.horizontal_wrapped(|ui| {
                    for v in <$opts>::ALL {
                        let mut p = r.paint;
                        p.$attr = v;
                        if swatch(ui, v.label(), p.srgb($role), v == r.paint.$attr) {
                            r.paint.$attr = v
                        }
                    }
                });
            };
        }
        materials!("Fassade", Plaster, plaster, Role::Wall);
        materials!("Fensterrahmen", Trim, trim, Role::Frame);
        materials!("Dach", Roof, roof, Role::Roof);
        ui.add_space(7.);
        title(ui, "Umgebung");
        if self.scene.as_ref().is_some_and(|s| s.m.has_site) {
            help(
                ui,
                "Das modellierte Gelände bestimmt den Boden und die Außenansicht.",
            );
        } else {
            ui.horizontal_wrapped(|ui| {
                for v in Site::ALL {
                    if switch(ui, v.label(), v == r.paint.site) {
                        r.paint.site = v
                    }
                }
            });
            let z = self.origin.grade;
            field(ui, "Bodenhöhe", &mut r.grade, z - 6., z + 6., " m", 2);
            if r.paint.site == Site::Park {
                help(ui,"Bergpanorama, Bäume und Spiegelungen sind frei erfunden. Sie dienen nur der Visualisierung.");
            }
        }
        self.edit(before, ui.input(|s| s.pointer.primary_down()));
        ui.add_space(7.);
        help(
            ui,
            "Die Auswahl gilt nur für das Bild. Schichten und Mengen bleiben erhalten.",
        );
        self.mark_button(ui);
    }
    fn agent_ui(&mut self, ui: &mut Ui, p: &mut Plan, small: bool) {
        if let Some(o) = &self.offer {
            title(ui, "Bildänderungen prüfen");
            help(
                ui,
                format!(
                    "{}  ·  {}",
                    o.by,
                    if o.fixed {
                        "Kamera fixiert"
                    } else {
                        "Kamera freigegeben"
                    }
                ),
            );
            ui.add(egui::Label::new(txt(&o.task).size(14.)).wrap());
            ui.separator();
            changes(ui, o, &self.recipe);
            ui.add_space(6.);
            help(ui,"Die Werte rechts vom Pfeil werden für das Bild übernommen. Am Gebäude ändert sich nichts.");
            let fixed = o.fixed;
            if self.recipe != o.after && ui.button("Ersten Vorschlag wiederherstellen").clicked() {
                self.recipe = o.after;
                self.touch(false);
                if self.preview.pinned.is_some() {
                    self.compare = Compare::Split
                }
            }
            ui.horizontal_wrapped(|ui| {
                if action(ui, "Licht und Material", 169., true, false) {
                    self.panel = Panel::Finish;
                }
                if !fixed && action(ui, "Kamera", 99., true, false) {
                    self.panel = Panel::Camera;
                }
                if small && action(ui, "Bild prüfen", 126., true, true) {
                    self.side = false
                }
            });
            return;
        }
        if self.remote.open() {
            let pkt = self.packet();
            let res = self.remote.show(ui, &p.konto, pkt);
            if let Err(e) = res {
                self.error = e;
                self.remote.cancel()
            }
            if ui
                .button(if self.remote.running() {
                    "Übertragung abbrechen"
                } else {
                    "Zurück zum Auftrag"
                })
                .clicked()
            {
                self.remote.cancel();
            }
            return;
        }
        if self.finish.field.is_some() {
            title(ui, &self.area_name());
            help(ui,"Die KI wählt nur den Belag der markierten Fläche. Kamera, Licht und andere Oberflächen bleiben gleich.");
            if self.order.is_none() && !self.voice && ui.button("Ganzes Bild gestalten").clicked() {
                let r = self.select_field(None);
                self.check(r)
            }
        } else {
            title(ui, "Bild gestalten lassen");
            help(
                ui,
                "Beschreibe die gewünschte Wirkung. Du prüfst die Variante vor der Übernahme.",
            );
            if !self.recipe.paint.surfaces.is_empty() {
                help(ui, "Die einzeln gestalteten Wandflächen bleiben erhalten.")
            }
        }
        if let Some(j) = &self.order {
            ui.label(txt(&self.task).size(14.));
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(txt(format!("Lokale KI  ·  {} s", j.start.elapsed().as_secs())).size(14.));
            });
            if action(ui, "Auftrag abbrechen", 180., true, false) {
                self.order = None;
                self.info = "Auftrag abgebrochen. Die Antwort wird verworfen.".into()
            }
            return;
        }
        if self.voice {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Ich höre zu …");
            });
            if ui.button("Diktat abbrechen").clicked() {
                p.dictation = None;
                self.voice = false;
            }
            return;
        }
        ui.add(
            egui::TextEdit::multiline(&mut self.task)
                .desired_width(f32::INFINITY)
                .desired_rows(5)
                .font(egui::FontId::proportional(15.))
                .hint_text(if self.finish.field.is_some() {
                    "Nur diese Wand in Lärche …"
                } else {
                    "Zum Beispiel Lärche am Abend, warme Fenster, gleiche Perspektive …"
                }),
        );
        ui.horizontal_wrapped(|ui| {
            if ui.button("Beispiel einsetzen").clicked() {
                self.task = if self.finish.field.is_some() {
                    auftrag::PANEL_EXAMPLE
                } else {
                    auftrag::EXAMPLE
                }
                .into()
            }
            if ui
                .add_enabled(
                    p.dictation.is_none() && p.job.is_none(),
                    Button::new("Diktieren"),
                )
                .clicked()
            {
                p.dictate(ui.ctx());
                self.voice = p.dictation.is_some();
            }
        });
        if self.finish.field.is_some() {
            self.fixed = true;
        } else if self.recipe.camera.foot.is_some() {
            self.fixed = true;
            help(ui, "Der eigene Standpunkt bleibt für den Auftrag fixiert.");
        } else {
            ui.checkbox(&mut self.fixed, "Kamera und Bildausschnitt fixieren");
        }
        let allowed = self.preview.status(&self.recipe)
            && auftrag::check_task(&self.task).is_ok()
            && !self.stale;
        ui.add_space(4.);
        ui.horizontal_wrapped(|ui| {
            if action(ui, "Lokale KI", 131., allowed, true) {
                let res = self.assign(ui.ctx(), p);
                self.check(res);
            }
            if action(ui, "Mit ChatGPT …", 156., allowed, false) {
                let res = self
                    .packet()
                    .and_then(|packet| self.remote.stage(&p.konto, packet));
                self.check(res);
            }
        });
        if self.preview.paused {
            help(ui, "Vorschau fortsetzen, um die Variante zu vergleichen.")
        }
        help(ui,"Lokal bleibt der Auftrag auf dem Gerät. Bei ChatGPT siehst du vor dem Senden den Text samt Bildwerten. Es werden keine Bilder oder Pläne angehängt.");
        ui.add_space(6.);
        if let Some(o) = &self.accepted {
            ui.collapsing("Letzte übernommene Variante", |ui| {
                help(ui, &o.by);
                ui.label(txt(&o.task).size(14.));
                changes(ui, o, &self.recipe);
            });
        }
        ui.separator();
        title(ui, "Bild mit KI entrauschen");
        help(ui,"Cycles berechnet Licht und Reflexionen. Ein lokales neuronales Netz reduziert das Rauschen mithilfe von Farben und Flächennormalen.");
        if action(ui, "Zur KI-Entrauschung", 210., true, false) {
            self.engine = Route::Neural;
            self.panel = Panel::File;
        }
    }
    fn output_ui(&mut self, ui: &mut Ui) {
        let adapter = self
            .scene
            .as_ref()
            .and_then(|s| s.adapter.as_ref())
            .map(|a| a.adapter.clone());
        title(ui, "Bild berechnen");
        for (engine, desc) in [
            (Route::Gpu, "Schnell mit direktem Licht und Schatten"),
            (Route::Cpu, "Lokale Alternative ohne Grafikkarte"),
            (
                Route::Neural,
                "Indirektes Licht, Spiegelungen und neuronale Entrauschung in Blender",
            ),
            (
                Route::Cycles,
                "Mehrfachreflexionen in Blender ohne Entrauschung",
            ),
        ] {
            if engine == Route::Gpu && adapter.is_none() {
                continue;
            }
            let b = ui.radio_value(
                &mut self.engine,
                engine,
                txt(engine.label()).size(14.5).color(INK),
            );
            b.on_hover_text(desc);
            if self.engine == engine {
                ui.indent("weg", |ui| help(ui, desc));
            }
        }
        ui.add_space(7.);
        title(ui, "Format");
        let before = self.recipe;
        ui.add_enabled_ui(self.offer.is_none(), |ui| {
            ui.horizontal_wrapped(|ui| {
                for ratio in [[16, 9], [16, 10], [3, 2], [4, 5], [1, 1]] {
                    let [a, b] = ratio;
                    if switch(ui, &format!("{a}:{b}"), self.recipe.ratio == ratio) {
                        self.recipe.ratio = ratio
                    }
                }
            });
        });
        self.edit(before, false);
        ui.horizontal_wrapped(|ui| {
            for n in [1280, 1920, 2560, 3840] {
                if switch(ui, &n.to_string(), self.size == n) {
                    self.size = n
                }
            }
        });
        if let Ok([w, h]) = self.recipe.dimensions(self.size) {
            help(ui, format!("{w} × {h} Pixel  ·  PNG und Bildrezept"));
        }
        if self.engine.path_tracing() {
            ui.add(egui::Slider::new(&mut self.samples, 4..=128).text("Abtastungen pro Pixel"));
            help(ui,"Läuft im Hintergrund mit vier CPU-Threads. Bei hoher Auflösung kann es einige Minuten dauern.");
        } else {
            ui.checkbox(&mut self.detail, "Feine Kanten und weichere Schatten");
        }
        ui.add_space(8.);
        if let Some(a) = adapter {
            if ui
                .checkbox(&mut self.hardware, "GPU für die schnelle Vorschau")
                .changed()
            {
                self.preview.paused = false;
                self.preview.fail = None;
            }
            help(ui, a);
        }
        ui.separator();
        if self.final_view.is_some() && self.offer.is_none() {
            if action(ui, "Renderbild ansehen", 208., true, false) {
                self.final_mode = true;
                self.side = false
            }
        }
        let allowed = self.order.is_none()
            && self.offer.is_none()
            && !self.remote.open()
            && !self.voice
            && self.output.is_none()
            && self.scene.is_some()
            && !self.stale;
        if action(ui, "Bildrezept öffnen …", 206., allowed, false) {
            if let Some(file) = rfd::FileDialog::new()
                .add_filter("KIONOV-Bildrezept", &["kbild"])
                .pick_file()
            {
                let result = self.load(&file);
                self.check(result)
            }
        }
        if action(ui, "Blender-Szene sichern …", 234., allowed, false) {
            if let Some(dir) = rfd::FileDialog::new()
                .set_title("Ordner für Blender-Szene")
                .pick_folder()
            {
                let res = self.start_final(ui.ctx(), Some(dir));
                self.check(res);
            }
        }
        help(ui,"Für Cycles und die Szene muss Blender lokal installiert sein. KIONOV berechnet die Vorschau selbst.");
        if let Some(path) = &self.exported {
            ui.add(
                egui::Label::new(
                    txt(format!("Gesichert in {}", path.display()))
                        .size(13.5)
                        .color(TEAL),
                )
                .wrap(),
            );
        }
        if let Some(s) = &self.scene {
            ui.collapsing("Geometrie und Herkunft", |ui| {
                ui.label(
                    txt(format!(
                        "{} Dreiecke · {} entartete Dreiecke übersprungen",
                        s.m.faces.len(),
                        s.m.skipped
                    ))
                    .size(13.),
                );
                ui.add(egui::Label::new(txt(format!("SHA-256 · {}", s.hash)).size(12.)).wrap());
                if let Some(rec) = self
                    .final_view
                    .as_ref()
                    .and_then(|r| r.image.card.cycles.as_ref())
                {
                    help(
                        ui,
                        format!(
                            "Blender {} · {} Projektionen · größte Abweichung {:.5} px",
                            rec.version, rec.corners, rec.max_pixel_error
                        ),
                    );
                }
            });
        }
    }
    pub(super) fn side_ui(&mut self, ui: &mut Ui, p: &mut Plan, w: f32, h: f32, small: bool) {
        ui.allocate_ui_with_layout(vec2(w, h), Layout::top_down(Align::Min), |ui| {
            ui.set_width(w);
            egui::ScrollArea::vertical()
                .id_salt((
                    "Bildwerte",
                    self.panel as u8,
                    self.offer.is_some(),
                    self.remote.open(),
                ))
                .max_height(h)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_width((w - 19.).max(272.));
                    ui.spacing_mut().item_spacing = vec2(6., 6.);
                    match self.panel {
                        Panel::Camera => self.optics(ui),
                        Panel::Finish => self.materials(ui, small),
                        Panel::Agent => self.agent_ui(ui, p, small),
                        Panel::File => self.output_ui(ui),
                    }
                    ui.add_space(10.);
                });
        });
    }
}
