//! Gemeinsame Statuszeile. Die früheren Fachmenüs Bauteil, Ändern und
//! Bibliothek entfallen mit UX-03: Bauteile stehen in der Werkzeugpalette,
//! Änderungen am Rechtsklick und in der Eigenschaftenspalte, Listen im
//! Projektbrowser. Alles Seltene findet die Befehlssuche (Strg+K).
use crate::app::*;
use eframe::egui::*;

fn strich(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(9., 20.), Sense::hover());
    ui.painter()
        .vline(r.center().x, r.y_range(), Stroke::new(1f32, EDGE));
}

impl Plan {
    /// Dieselbe Zeile in allen Bereichen. Links der Projektstand, rechts die
    /// Zeicheneinstellungen des Grundrisses.
    pub(crate) fn statuszeile(&mut self, c: &Context) {
        let plan = !self.perspective
            && !self.tech.open
            && !self.tragwerk.open // STR-12
            && !self.out.open
            && !self.st.open
            && !self.ng.open
            && !self.section.open
            && !crate::bereich::offen(c);
        TopBottomPanel::bottom("status")
            .frame(
                Frame::new()
                    .fill(PAPER)
                    .inner_margin(Margin::symmetric(16, 0))
                    .stroke(Stroke::new(1.0_f32, EDGE)),
            )
            .exact_height(34.)
            .show(c, |ui| {
                ui.horizontal_centered(|ui| {
                    let breit = ui.available_width();
                    let offen = self.dirty_label();
                    let datei = self.files.project_path().is_some();
                    let gesichert = self.files.revision().is_some() && !offen;
                    let stand = self
                        .files
                        .revision()
                        .map_or_else(|| "Entwurf".to_string(), |r| format!("Rev. {}", r.number));
                    let (r, _) = ui.allocate_exact_size(vec2(8., 20.), Sense::hover());
                    ui.painter()
                        .circle_filled(r.center(), 3.5, if gesichert { GUT } else { WARNUNG });
                    if breit > 1120. {
                        ui.add(Label::new(txt(&self.title)).truncate());
                    }
                    ui.label(txt(format!(
                        "{stand}  ·  {}",
                        if gesichert && self.analysis.fachstand() {
                            "Modell gespeichert"
                        } else if gesichert {
                            "gespeichert"
                        } else if offen || !datei {
                            "nicht gespeichert"
                        } else {
                            "ohne Dateirevision"
                        }
                    )));
                    if self.analysis.fachstand() && !self.analysis.open && !self.tech.open
                        && !self.tragwerk.open && !self.ng.open && !self.section.open
                        && !self.out.open && !self.st.open && !crate::bereich::offen(c) {
                        let hinweis = if self.bauphysik_raum().is_some() {
                            "Den offenen Entwurf mit seinen Eingaben wieder anzeigen."
                        } else {
                            "Modell geändert. Vor der Berechnung den Entwurf prüfen."
                        };
                        if ui.small_button("Zur Bauphysik").on_hover_text(hinweis).clicked() {
                            self.fach_wechsel(c, 2);
                        }
                    }
                    self.kennzahlen_schalter(ui); // LIVE-01
                    self.agentenzeile(ui); // KI-15
                    if let Some(fach) = self.files.fachmodell_text() {
                        strich(ui);
                        ui.label(bold(fach, 12.));
                    }
                    if breit > 980. && datei {
                        strich(ui);
                        ui.label(txt("Lokale Datei")).on_hover_text(
                            "Das Projekt liegt auf diesem Rechner. Es wird nichts übertragen.",
                        );
                    }
                    if plan {
                        self.status_plan(ui, breit);
                    }
                });
            });
    }
    fn status_plan(&mut self, ui: &mut Ui, breit: f32) {
        strich(ui);
        ui.label(txt(format!(
            "X {:.3}   Y {:.3} m",
            self.cursor.x, self.cursor.y
        )));
        if self.eingabe_aktiv() {
            strich(ui);
            let zweite = &self.masse.zweite;
            ui.label(bold(
                format!(
                    "{}{}{zweite}   Enter",
                    self.dist,
                    if zweite.is_empty() { "" } else { "  |  " }
                ),
                13.,
            ));
        } else if breit > 860. {
            let hint = if self.proposal.is_some() {
                "Vorschlag rechts prüfen"
            } else if self.anchor.is_some() {
                "Nächster Punkt oder Maß  ·  Esc beendet"
            } else if self.tool == Tool::Select {
                ""
            } else if self.tool == Tool::Pan {
                "Zeichnung mit der Maus verschieben"
            } else if self.tool.needs_end() {
                "Ersten Punkt setzen  ·  Umschalt für Achsen"
            } else {
                "Position anklicken  ·  Esc beendet"
            };
            if !hint.is_empty() && breit > 1060. {
                strich(ui);
                ui.label(txt(hint));
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if breit > 700. {
                if crate::bedienung::key(ui, 28., 26., "fit", "", false, false)
                    .on_hover_text("Alles einpassen   Pos1")
                    .clicked()
                {
                    self.fit = true
                }
                for (symbol, text, f) in [
                    ("plus", "Vergrößern", 1.3),
                    ("minus", "Verkleinern", 1. / 1.3),
                ] {
                    if crate::bedienung::key(ui, 28., 26., symbol, "", false, false)
                        .on_hover_text(text)
                        .clicked()
                    {
                        self.scale = (self.scale * f).clamp(0.0005, 5000.)
                    }
                }
                strich(ui);
            }
            ComboBox::from_id_salt("raster")
                .width(106.)
                .selected_text(if self.grid > 0. {
                    format!("Raster  {:.0} cm", self.grid * 100.)
                } else {
                    "Kein Raster".into()
                })
                .show_ui(ui, |ui| {
                    for v in [0., 0.01, 0.05, 0.1, 0.25, 0.5, 1.] {
                        ui.selectable_value(
                            &mut self.grid,
                            v,
                            if v == 0. {
                                "Aus".into()
                            } else {
                                format!("{:.0} cm", 100. * v)
                            },
                        );
                    }
                });
            ui.toggle_value(&mut self.ortho, "Orthogonal")
                .on_hover_text("F8 oder Umschalt");
            ui.toggle_value(&mut self.snap, "Fang")
                .on_hover_text("Alt setzt den Fang kurz aus");
        });
    }
}
