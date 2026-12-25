//! Eingaben für Standort, Schnee und Wind im Lastansatz.
use super::*;
use crate::lastmanager::eingabe::{belegfeld, optional, text, warnung};
use eframe::egui::Ui;

const RICHTUNG: [&str; 4] = ["+X", "−X", "+Y", "−Y"];

impl Eingabe {
    pub(crate) fn zeigen(&mut self, ui: &mut Ui, p: &Plan, s: &System, land: &str) {
        text(ui, "Standort", &mut self.ort);
        optional(ui, "Höhe über NN", &mut self.hoehe, " m");
        optional(ui, "Gelände im Modell, z", &mut self.boden, " m");
        ui.horizontal_wrapped(|ui| {
            if ui.button("Dächer aus PLAN lesen").clicked() {
                self.grenzen = self.aus_plan(p, s).join("\n");
            }
            ui.label(format!("{} Dachflächen", self.daecher.len()));
        });
        for zeile in self.grenzen.lines() {
            warnung(ui, zeile);
        }
        let mut ein = self.schnee.is_some();
        if ui.checkbox(&mut ein, "Schnee ansetzen").changed() {
            self.schnee = ein.then(Default::default);
        }
        if let Some(w) = &mut self.schnee {
            ui.indent("schnee", |ui| {
                belegfeld(ui, "Schneelastkarte und örtliche Vorgabe", &mut w.beleg);
                if land == "DE" {
                    text(ui, "Schneelastzone (1, 1a, 2, 2a, 3)", &mut w.zone);
                } else {
                    optional(ui, "Ce", &mut w.ce, "");
                    optional(ui, "Ct", &mut w.ct, "");
                }
                optional(ui, "sk am Boden", &mut w.sk, " kN/m²");
                for d in &self.daecher {
                    let f = w.daecher.entry(d.id.clone()).or_default();
                    ui.push_id(&d.id, |ui| {
                        ui.strong(&d.name);
                        ui.checkbox(&mut f.halt, "Schnee kann nicht abgleiten");
                        if land != "DE" {
                            optional(ui, "Formbeiwert μ", &mut f.mu, "");
                            optional(ui, "Formbeiwert einseitig", &mut f.asym, "");
                        }
                        text(ui, "Beleg zur Dachform", &mut f.beleg);
                    });
                }
            });
        }
        let mut ein = self.wind.is_some();
        if ui.checkbox(&mut ein, "Wind ansetzen").changed() {
            self.wind = ein.then(Default::default);
        }
        let Some(w) = &mut self.wind else { return };
        // Fertige Druckbeiwerte sind nur für DE hinterlegt.
        if land != "DE" {
            w.projekt = true;
        }
        ui.indent("wind", |ui| {
            belegfeld(
                ui,
                "Windzone, Geländekategorie und Windprofil",
                &mut w.beleg,
            );
            belegfeld(
                ui,
                "Grenzen für Torsion, Reibung und Dynamik",
                &mut w.grenzen,
            );
            belegfeld(ui, "Öffnungen und Innendruck", &mut w.innenbeleg);
            if land == "DE" {
                ui.checkbox(&mut w.projekt, "Eigene Druckbeiwerte");
            }
            if !w.projekt {
                optional(ui, "Lasteinflussfläche", &mut w.wirksam, " m²");
            }
            for (r, lage) in w.richtung.iter_mut().enumerate() {
                ui.collapsing(format!("Wind nach {}", RICHTUNG[r]), |ui| {
                    if lage.profil.is_some() {
                        ui.label("Das Windprofil liefert qp für jede Höhe.");
                    } else {
                        optional(ui, "qp außen", &mut lage.qp, " kN/m²");
                        optional(ui, "qp innen", &mut lage.qi, " kN/m²");
                    }
                    optional(ui, "Bezugshöhe innen", &mut lage.zi, " m");
                    optional(ui, "cpi untere Stellung", &mut lage.innen[0], "");
                    optional(ui, "cpi obere Stellung", &mut lage.innen[1], "");
                    text(ui, "Beleg", &mut lage.beleg);
                    if w.projekt {
                        tafeln(ui, &self.daecher, &mut lage.varianten);
                    } else {
                        lage.varianten.clear();
                    }
                });
            }
        });
    }
}
fn tafeln(ui: &mut Ui, daecher: &[Dach], varianten: &mut Vec<wind::Variante>) {
    let mut weg = None;
    for (i, v) in varianten.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            text(ui, "Druckverteilung", &mut v.name);
            v.werte.retain(|id, _| daecher.iter().any(|d| &d.id == id));
            for d in daecher {
                let tafel = v.werte.entry(d.id.clone()).or_default();
                ui.collapsing(&d.name, |ui| {
                    for (k, zone) in wind::ZONEN.iter().enumerate() {
                        optional(ui, &format!("cpe {zone}"), &mut tafel.cpe[k], "");
                    }
                    optional(ui, "cpe unter dem Überstand", &mut tafel.unterseite, "");
                });
            }
            if ui.small_button("Druckverteilung entfernen").clicked() {
                weg = Some(i);
            }
        });
    }
    if let Some(i) = weg {
        varianten.remove(i);
    }
    if varianten.len() < 12 && ui.button("Druckverteilung hinzufügen").clicked() {
        varianten.push(wind::Variante {
            name: format!("Verteilung {}", varianten.len() + 1),
            ..Default::default()
        });
    }
}
