use super::{auftrag, netz, Konto, Plan};
use crate::app::{bold, txt, EDGE, INK, PAPER, RED, SUB, TEAL, WHITE};
use eframe::egui::{
    self, vec2, Align, Button, ComboBox, Context, Frame, Id, Label, Layout, Modal, RichText,
    ScrollArea, Ui,
};
fn modal(name: &'static str) -> Modal {
    Modal::new(Id::new(name)).frame(
        Frame::new()
            .fill(WHITE)
            .inner_margin(21)
            .corner_radius(14)
            .stroke((1., EDGE)),
    )
}
fn primary(ui: &mut Ui, label: &str) -> bool {
    ui.add(
        Button::new(bold(label, 13.).color(WHITE))
            .fill(crate::app::HAUPT)
            .corner_radius(9)
            .min_size(vec2(120., 34.)),
    )
    .clicked()
}
fn head(ui: &mut Ui, title: &str) -> bool {
    let mut close = false;
    ui.horizontal(|ui| {
        ui.label(bold(title, 21.));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            close = ui.button("Schließen").on_hover_text("Esc").clicked();
        });
    });
    ui.add_space(5.);
    close
}
fn code(ui: &mut Ui, src: &str) {
    Frame::new()
        .fill(PAPER)
        .inner_margin(10)
        .corner_radius(9)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.add(
                Label::new(RichText::new(src).monospace().size(12.).color(INK))
                    .wrap()
                    .selectable(true),
            );
        });
}
fn policy(ui: &mut Ui) {
    ui.label(txt("Aufträge zählen gegen deinen ChatGPT-Plan. Je nach Kontoeinstellung können zusätzliche Credits verwendet werden. Es gibt keinen Wechsel auf eine separat bezahlte API."));
    if ui.link("Nutzung und Limits in ChatGPT öffnen ↗").clicked() {
        let _ = webbrowser::open(netz::USAGE);
    }
}
impl Konto {
    pub(super) fn details(&mut self, ui: &mut Ui) {
        ui.label(bold("Planungsassistent", 15.));
        ui.horizontal(|ui| {
            if ui
                .selectable_label(!self.remote, "Planungs-KI aus")
                .clicked()
            {
                self.remote = false
            }
            let ok = self.verified().is_some();
            if ui
                .add_enabled(ok, egui::SelectableLabel::new(self.remote, "ChatGPT"))
                .on_disabled_hover_text("Zuerst ein Kontomodell mit dem Testauftrag prüfen.")
                .clicked()
            {
                self.remote = true
            }
        });
        ui.label(txt(if self.remote{"Vor jeder Übermittlung prüfst du den Ausschnitt. Die Modelländerung braucht eine eigene Freigabe."}
            else{"Maßbefehle bleiben auf dem Gerät. Die Zeichnung lässt sich jederzeit von Hand bearbeiten."}));
        ui.add_space(5.);
        ui.separator();
        ui.add_space(4.);
        ui.label(bold("ChatGPT-Konto", 15.));
        let current = self.profile().cloned();
        if let Some(profile) = current {
            let mut selected = self.index;
            ui.horizontal_wrapped(|ui| {
                ComboBox::from_id_salt("konto-auswahl")
                    .width(222.)
                    .selected_text(format!("{} · {}", self.index + 1, profile.name))
                    .show_ui(ui, |ui| {
                        for (n, item) in self.profiles.iter().enumerate() {
                            ui.selectable_value(&mut selected, n, format!("{} · {}", n + 1, item.name));
                        }
                    });
                ui.label(
                    bold(
                        if profile.allowed {
                            "Plannutzung erlaubt"
                        } else if profile.logged_in {
                            "Plannutzung fehlt"
                        } else {
                            "Abgemeldet"
                        },
                        13.,
                    )
                    .color(if profile.allowed { TEAL } else { SUB }),
                );
            });
            if selected != self.index {
                self.index = selected;
                self.reset();
                return;
            }
            ui.horizontal_wrapped(|ui| {
                if ui
                    .button(if profile.logged_in {
                        "Erneut autorisieren"
                    } else {
                        "Anmelden"
                    })
                    .clicked()
                {
                    self.login(Some(profile.key.clone()))
                }
                if ui.button("Anderes Konto").clicked() {
                    self.login(None)
                }
                if profile.logged_in && ui.button("Abmelden").clicked() {
                    self.signout(profile.key.clone())
                }
                if ui.button("Neu laden").clicked() {
                    self.reload()
                }
            });
            if self.profiles.len() > 1 && profile.allowed {
                ui.horizontal_wrapped(|ui| {
                    let n = self.index + 1;
                    if profile.astra {
                        ui.colored_label(TEAL, format!("KI-Agent · Konto {n}"));
                        if ui.button("Auswahl aufheben").clicked() {
                            self.choose_astra(profile.key.clone(), false);
                        }
                    } else if ui.button(format!("Konto {n} für den KI-Agenten merken"))
                        .on_hover_text("Nur auf diesem Gerät. Das Gespräch startet separat.")
                        .clicked()
                    {
                        self.choose_astra(profile.key.clone(), true);
                    }
                });
            }
            if profile.allowed {
                ui.add_space(4.);
                ui.separator();
                ui.add_space(3.);
                ui.label(bold("Modell aus deinem Konto", 15.));
                ui.horizontal_wrapped(|ui| {
                    if !self.models.is_empty() {
                        let mut pick = self.selected;
                        ComboBox::from_id_salt("konto-modelle")
                            .width(238.)
                            .selected_text(&self.models[self.selected].name)
                            .show_ui(ui, |ui| {
                                for (i, m) in self.models.iter().enumerate() {
                                    ui.selectable_value(&mut pick, i, &m.name)
                                        .on_hover_text(&m.slug);
                                }
                            });
                        if pick != self.selected {
                            self.remote = false;
                            self.passed = None;
                            self.receipt = None;
                            self.note = None;
                            self.selected = pick
                        }
                    }
                    if ui
                        .button(if self.models.is_empty() {
                            "Modelle abrufen"
                        } else {
                            "Liste aktualisieren"
                        })
                        .clicked()
                    {
                        self.fetch(profile.key.clone())
                    }
                });
                if let Some((key, m)) = self.picked() {
                    ui.label(txt(format!("{}   ·   Test ohne Projektdaten", m.slug)));
                    ui.label("Ein synthetisches Fenster soll 125 mm nach rechts rücken. Der CAD-Kern prüft den Vorschlag an einer Kopie.");
                    ui.collapsing("Testdaten und Anweisung ansehen", |ui| {
                        if let Ok((rules, text)) = auftrag::test_input() {
                            code(ui, &text);
                            code(ui, &rules);
                        }
                    });
                    if self.verified().is_some() {
                        if let Some(receipt) = &self.receipt {
                            ui.label(bold("ChatGPT-Test bestanden · 125 mm", 14.).color(TEAL));
                            ui.label(format!(
                                "Antwortmodell · {}",
                                receipt.model.as_deref().unwrap_or("nicht gemeldet")
                            ));
                            if let Some((a, b)) = receipt.tokens {
                                ui.label(format!(
                                    "Testauftrag · {a} Eingabetokens · {b} Ausgabetokens"
                                ));
                            } else {
                                ui.label("Keine Tokenzahlen für den Test gemeldet.");
                            }
                            ui.small(
                                "Restkontingent und mögliche Credits zeigt ChatGPT unter Nutzung.",
                            );
                        }
                        if !self.remote && primary(ui, "ChatGPT für die Planungs-KI wählen") {
                            self.remote = true
                        } else if self.remote {
                            ui.label(
                                bold("ChatGPT ist für die Planungs-KI aktiv.", 13.).color(TEAL),
                            );
                        }
                    } else if primary(ui, "Testauftrag an ChatGPT senden") {
                        self.verify(key, m.slug)
                    }
                }
            }
        } else {
            ui.label("1. Im Browser anmelden und die Nutzung deines ChatGPT-Plans erlauben.");
            ui.label("2. Kontomodelle abrufen und ein Modell wählen.");
            ui.label("3. Den Test mit einem synthetischen Fenster freigeben. Erst danach kannst du ChatGPT für CAD-Aufträge aktivieren.");
            ui.small(
                "Lokale Grundrissvarianten und Maßbefehle verbrauchen kein ChatGPT-Kontingent.",
            );
            if self.loaded {
                if primary(ui, "Mit ChatGPT anmelden") {
                    self.login(None)
                }
            } else if self.work.is_none() && ui.button("Kontospeicher erneut prüfen").clicked() {
                self.reload()
            }
        }
        ui.add_space(5.);
        ui.separator();
        policy(ui);
    }
    pub(super) fn dialog(&mut self, c: &Context) {
        let size = c.screen_rect().size();
        let resp = modal("einstellungen-konto").show(c, |ui| {
            ui.set_width((size.x - 76.).clamp(280., 564.));
            ui.spacing_mut().item_spacing.y = 7.;
            ui.label(txt("Einstellungen"));
            let close = head(ui, "KI und Konto");
            ScrollArea::vertical()
                .id_salt("konto-inhalt")
                .max_height((size.y - 245.).max(176.))
                .show(ui, |ui| {
                    ui.add_enabled_ui(self.work.is_none() && !self.running(), |ui| {
                        if self.configured(){self.settings(ui)}else{self.details(ui)}
                    });
                });
            if let Some(t) = &self.work {
                ui.separator();
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(txt(t.progress));
                    if t.can_cancel && ui.button("Abbrechen").clicked() {
                        t.cancel.stop()
                    }
                });
            } else if self.running() {
                ui.label(txt(
                    "Zuerst den laufenden Planungsauftrag abschließen oder abbrechen.",
                ));
            } else if let Some((text, err)) = &self.note {
                ui.add_space(3.);
                ui.label(bold(text, 13.).color(if *err { RED } else { TEAL }));
            }
            close
        });
        if resp.inner || resp.should_close() {
            self.open = false
        }
    }
}
impl Plan {
    pub(super) fn consent(&mut self, c: &Context) {
        let Some(p) = &self.konto.pending else { return };
        let size = c.screen_rect().size();
        let mut send = false;
        let resp=modal("einmalige-chatgpt-freigabe").show(c,|ui|{
            ui.set_width((size.x-76.).clamp(280.,630.));
            ui.spacing_mut().item_spacing.y=7.;
            if let Some(server)=&p.server{ui.label(format!("{} · {} · {}",server.label(),server.base,server.model));}else{ui.label(txt(format!("ChatGPT   ·   {}   ·   {}",self.konto.profile().map_or("",|p|&p.name),p.model.name)));}
            let mut close=head(ui,"Übermittlung prüfen");
            let info=if p.group.is_some(){"Nur Anzahl und Auftrag"}else if p.source.is_some() && p.focus{"Ausgewählter Ausschnitt"}else{"CAD-Kontext und Auftrag"};
            ui.label(bold(format!("{info}   ·   {} Byte Nutzdaten",p.payload.len()),14.));
            ScrollArea::vertical().id_salt("chatgpt-ausschnitt").max_height((size.y-330.).max(120.)).show(ui,|ui|{
                ui.label("Dieser Inhalt geht einmalig an den angezeigten Anbieter. Bitte prüfe auch eigene Texte und Maße.");
                code(ui,&p.payload);
                ui.collapsing("Mitgesendete Werkzeuganweisung",|ui|code(ui,&p.rules));
                if p.server.is_none(){ui.label(txt(format!("Modell {}   ·   Streaming   ·   store = false",p.model.slug)));}
            });
            ui.separator();if p.server.is_none(){policy(ui);}
            ui.add_space(6.);
            ui.horizontal_wrapped(|ui|{
                send=primary(ui,if p.server.is_some(){"Einmal an Modell senden"}else{"Einmal an ChatGPT senden"});
                close|=ui.button("Zurück zum Bearbeiten").clicked();
            });
            close
        });
        if resp.inner || resp.should_close() {
            self.konto.pending = None
        } else if send {
            if let Err(e) = self.send_confirmed(c) {
                self.note(e, true)
            }
        }
    }
}
