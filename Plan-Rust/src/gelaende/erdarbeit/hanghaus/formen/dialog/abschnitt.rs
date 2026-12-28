use super::*;
use eframe::egui::Color32;
use std::fmt::Write as _;

pub(super) fn outline_controls(ui: &mut Ui, p: &mut Pit, corner: &mut usize) {
    if p.outline.is_empty() {
        ui.label("Mitte oder Ecke ziehen.");
        xy(ui, &mut p.center, "M");
        number(ui, "Sohlbreite", &mut p.width, 0.25, 24., " m");
        number(ui, "Sohllänge", &mut p.length, 0.25, 24., " m");
        if ui.button("In freie Kontur umwandeln").clicked() {
            p.outline = p.ring();
            *corner = 0;
        }
    } else {
        *corner = (*corner).min(p.outline.len() - 1);
        ui.label(format!(
            "{} Ecken · Sohle {:.2} m²",
            p.outline.len(),
            platte::flaeche(&p.outline)
        ));
        ui.horizontal_wrapped(|ui| {
            ui.label("Ecke");
            egui::ComboBox::from_id_salt("Sohlenecke")
                .selected_text(format!("{}", *corner + 1))
                .show_ui(ui, |ui| {
                    for i in 0..p.outline.len() {
                        ui.selectable_value(corner, i, (i + 1).to_string());
                    }
                });
        });
        xy(ui, &mut p.outline[*corner], "");
        ui.horizontal_wrapped(|ui| {
            if p.outline.len() < 64 && ui.button("Ecke einfügen").clicked() {
                let j = (*corner + 1) % p.outline.len();
                let q = (p.outline[*corner] + p.outline[j]) * 0.5;
                p.kante_teilen(*corner);
                *corner += 1;
                p.outline.insert(*corner, q);
            }
            if p.outline.len() > 3 && ui.button("Ecke entfernen").clicked() {
                p.outline.remove(*corner);
                p.ecke_entfernt(*corner);
                *corner = (*corner).min(p.outline.len() - 1);
            }
        });
        p.resize_bounds();
    }
    ui.horizontal_wrapped(|ui| {
        ui.label("Bauphase");
        ui.add(egui::DragValue::new(&mut p.phase).range(1..=16));
    });
}
impl Editor {
    pub(in crate::gelaende::erdarbeit::hanghaus::formen) fn start_outline(&mut self) {
        self.drawing = Some(Vec::new());
        self.erdbau.ziel = None;
        self.placing = false;
        self.original_view = false;
        self.excavation = false;
        self.tool = Tool::Pit;
        self.drag = None;
        self.hint.clear();
    }
    pub(in crate::gelaende::erdarbeit::hanghaus::formen) fn finish_outline(&mut self) -> R<()> {
        let points = self.drawing.as_ref().ok_or("Kontur fehlt.")?;
        if points.len() < 3 || points.len() > 64 {
            return Err("3 bis 64 Eckpunkte setzen.".into());
        }
        platte::pruefe(points).map_err(|s| s.replace("Platte", "Grube"))?;
        let t = &self.current.surface;
        if !terrain::enclosed(points, &t.plot()) {
            return Err("Kontur innerhalb des Grundstücks zeichnen.".into());
        }
        let mut pit = Pit {
            outline: points.clone(),
            depth: 1.5,
            run: 0.5,
            phase: self
                .params
                .pit
                .iter()
                .map(|q| q.phase)
                .max()
                .unwrap_or(0)
                .saturating_add(1)
                .min(16),
            ..Pit::default()
        };
        pit.resize_bounds();
        let top = t
            .height(&self.current.tin, pit.center)
            .or_else(|| t.height(&self.current.tin, points[0]))
            .ok_or("Kein Höhenbezug auf der Sohle.")?;
        pit.reference = Some((top * 1000.).round() / 1000.);
        self.item = self.params.pit.len();
        self.params.pit.push(pit);
        self.drawing = None;
        self.corner = 0;
        self.excavation = true;
        Ok(())
    }
    pub(super) fn drawing_panel(&mut self, ui: &mut Ui) {
        if let Some(ziel) = self.erdbau.ziel {
            return self.erdbau_zeichnen(ui, ziel);
        }
        ui.label(bold("Freie Sohle", 19.));
        ui.label(
            "Ecken nacheinander auf dem Gelände anklicken. Zum Abschluss die Kontur schließen.",
        );
        let pts = self.drawing.as_mut().unwrap();
        ui.label(format!("{} / 64 Ecken", pts.len()));
        if let Some(p) = pts.last_mut() {
            xy(ui, p, "Zuletzt");
        }
        if ui
            .add_enabled(!pts.is_empty(), egui::Button::new("Letzte Ecke zurück"))
            .clicked()
        {
            pts.pop();
        }
        if ui
            .add_enabled(pts.len() >= 3, egui::Button::new("Kontur schließen"))
            .clicked()
        {
            if let Err(e) = self.finish_outline() {
                self.hint = e;
            }
        }
        if ui.button("Zeichnen abbrechen").clicked() {
            self.drawing = None;
            self.hint.clear();
        }
        if !self.hint.is_empty() {
            ui.colored_label(RED, &self.hint);
        }
    }

    pub(super) fn phase_controls(&mut self, ui: &mut Ui) {
        ui.label(bold("Bauphasen", 19.));
        ui.label("Die Zahl an jeder Grube legt die Reihenfolge fest. Angezeigt wird der Stand nach der gewählten Phase.");
        if self.params.pit.is_empty() {
            ui.label("Zuerst eine Baugrube zeichnen.");
            return;
        }
        for (i, p) in self.params.pit.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.label(format!("Grube {} · Phase", i + 1));
                ui.add(egui::DragValue::new(&mut p.phase).range(1..=16));
            });
        }
        let phases = self.params.phasen();
        if !phases.contains(&self.phase) {
            self.phase = *phases.first().unwrap();
        }
        ui.horizontal_wrapped(|ui| {
            for &id in &phases {
                if ui
                    .selectable_value(&mut self.phase, id, format!("Phase {id}"))
                    .clicked()
                {
                    self.original_view = false;
                    self.excavation = true;
                }
            }
        });
        let id = self.phase;
        if self.error.is_empty() {
            if let Some(b) = self.current.bills.iter().find(|b| b.phase == id) {
                ui.label(bold(format!("Neu ausgehoben   {:.2} m³", b.volume), 16.).color(TEAL));
                for (s, m) in &b.materials {
                    ui.label(format!("{s}   {m:.2} m³"));
                }
                let sum = self
                    .current
                    .bills
                    .iter()
                    .filter(|q| q.phase <= id)
                    .map(|q| q.volume)
                    .sum::<f64>();
                ui.label(format!("Bisher ausgehoben   {sum:.2} m³"));
                ui.label(format!("Vorrat nach Phase   {:.2} m³", b.stored));
            }
        }
        ui.separator();
        ui.small("Mengen ohne Bodenklasse und Zufuhr");
        let mut flow = self.params.flows.get(&id).cloned().unwrap_or_default();
        number(ui, "Wiedereinbau", &mut flow.reuse, 0., 1e9, " m³");
        number(ui, "Abfuhr", &mut flow.haul, 0., 1e9, " m³");
        number(ui, "Zufuhr", &mut flow.supply, 0., 1e9, " m³");
        if ui.button("Mengen zurücksetzen").clicked() {
            flow = Default::default();
        }
        if flow == phasen::Flow::default() {
            self.params.flows.remove(&id);
        } else {
            self.params.flows.insert(id, flow);
        }
        ui.small("Mengenplanung ohne Auflockerungsfaktor. Zufuhr wird separat verbucht. Wiedereinbau ändert die Grubengeometrie nicht.");
        self.klassen_panel(ui);
    }

    pub(super) fn layer_controls(&mut self, ui: &mut Ui) {
        ui.label(bold("Schichtmodell", 19.));
        ui.label(&self.current.soil.info);
        ui.horizontal_wrapped(|ui| {
            let ist = (self.section, self.erdbau.bohrschnitt);
            for (wahl, name) in [
                ((false, false), "Körper"),
                ((true, false), "Profilschnitt"),
                ((false, true), "Bohrschnitt"),
            ] {
                if ui.selectable_label(ist == wahl, name).clicked() {
                    (self.section, self.erdbau.bohrschnitt) = wahl;
                }
            }
        });
        if self.erdbau.bohrschnitt {
            self.bohrschnitt_panel(ui);
            return;
        }
        if self.section {
            if self.current.bills.len() > 1 {
                ui.horizontal_wrapped(|ui| {
                    for b in &self.current.bills {
                        ui.selectable_value(&mut self.phase, b.phase, format!("Phase {}", b.phase));
                    }
                });
            }
            let (o, w, _, _) = bounds(&self.current.surface);
            ui.add(
                egui::Slider::new(&mut self.section_x, o[0] - w * 0.5..=o[0] + w * 0.5)
                    .text("X in m"),
            );
        }
        for (name, [r, g, b]) in &self.current.soil.colors {
            ui.horizontal_wrapped(|ui| {
                let (swatch, _) =
                    ui.allocate_exact_size(egui::vec2(23., 13.), egui::Sense::hover());
                ui.painter()
                    .rect_filled(swatch, 2., Color32::from_rgb(*r, *g, *b));
                ui.label(name);
            });
        }
        ui.small("Die farbigen Schichten sind interpoliert. Weiße Bereiche ohne Modell bleiben ungeklärt.");
        for (i, b) in self.params.bores.iter().enumerate() {
            ui.label(format!("B{} · {} · {}", i + 1, b.source, b.date));
        }
    }
    pub(super) fn stability_controls(&mut self, ui: &mut Ui) {
        ui.label(bold("Standsicherheit", 19.));
        ui.label("Lokale Böschungsprüfung · Fachprüfung offen");
        if self.params.pit.is_empty() {
            ui.label("Zuerst eine Grube anlegen.");
            return;
        }
        self.item = self.item.min(self.params.pit.len() - 1);
        ui.horizontal_wrapped(|ui| {
            for i in 0..self.params.pit.len() {
                ui.selectable_value(&mut self.item, i, format!("Grube {}", i + 1));
            }
        });
        let p = &mut self.params.pit[self.item];
        self.phase = p.phase;
        ui.label(format!("Phase {} · Ausladung {:.2} m je m", p.phase, p.run));
        ui.small("Bohrprofile und örtliche Wasserstände sind keine automatischen Scherparameter oder Porenwasserdrücke.");
        if let Some(input) = p.proof.as_mut() {
            input.controls(ui);
            if ui.button("Ansatz entfernen").clicked() {
                p.proof = None;
            } else if let Some(input) = &p.proof {
                ui.separator();
                input.show(ui, p);
            }
        } else if ui.button("Kennwerte erfassen").clicked() {
            p.proof = Some(Default::default());
        }
    }
    pub(in crate::gelaende::erdarbeit::hanghaus::formen) fn record(&self) -> String {
        let mut s=format!("KIONOV.plan · Erdarbeiten\n{} · Modellrevision {}\n{} · Vorentwurf · Fachprüfung offen\n",self.source,self.epoch,if self.pending(){"Vorschau"}else{"Projektstand"});
        for (idx, b) in self.params.bores.iter().enumerate() {
            let _ = writeln!(
                s,
                "\nB{} · X {:.3} / Y {:.3} m · {} · {}",
                idx + 1,
                b.at.x,
                b.at.y,
                b.source,
                b.date
            );
            for (name, z) in &b.layers {
                let _ = writeln!(s, "{name} bis {z:.3} m unter Bestand");
            }
            let _ = writeln!(
                s,
                "Grundwasser {}",
                b.water
                    .map(|z| format!("{z:.3} m unter Bestand"))
                    .unwrap_or_else(|| "unbekannt".into())
            );
        }
        let _=writeln!(s,"\n{}\nMaterialzuordnung aus interpolierten Schichten. Außerhalb des Modells unbekannt.",self.current.soil.info);
        for b in &self.current.bills {
            let _ = writeln!(s, "\nPhase {} · neuer Aushub {:.3} m³", b.phase, b.volume);
            for (name, m) in &b.materials {
                let _ = writeln!(s, "{name}   {m:.3} m³");
            }
            let _ = writeln!(
                s,
                "{} · Restvorrat {:.3} m³",
                self.params
                    .flows
                    .get(&b.phase)
                    .cloned()
                    .unwrap_or_default()
                    .describe(),
                b.stored
            );
        }
        for (i, p) in self.params.pit.iter().enumerate() {
            let _ = writeln!(s, "\nGrube {} · {}", i + 1, p.describe(self.base.datum));
            if let Some(q) = &p.proof {
                let _ = writeln!(s, "{}", q.report(p));
            }
        }
        s.push_str(&self.erdbau_blatt());
        s.push_str("\nKeine Prüfung der Gesamtstabilität, des Verbaus oder der Stützmauern. Unabhängige Fachprüfung ausstehend.\n");
        s
    }
    pub(super) fn report_button(&mut self, ui: &mut Ui) {
        if ui
            .add_enabled(
                self.error.is_empty() && !self.params.pit.is_empty() && self.drawing.is_none(),
                egui::Button::new("Prüfblatt speichern"),
            )
            .clicked()
        {
            if let Some(path) = rfd::FileDialog::new()
                .set_file_name("Erdarbeiten.txt")
                .add_filter("Text", &["txt"])
                .save_file()
            {
                self.hint = match write_local(&path, &self.record()) {
                    Ok(()) => "Prüfblatt lokal gespeichert.".into(),
                    Err(e) => e,
                };
            }
        }
        if !self.hint.is_empty() {
            ui.colored_label(SUB, &self.hint);
        }
    }
}
