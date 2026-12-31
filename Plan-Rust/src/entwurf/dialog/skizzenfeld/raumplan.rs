//! ENT-03 · Innenaufteilung und Flächenkontrolle an der Vorschau.
use super::*;
use crate::entwurf::skizze::zugang::{verbindungen, Verbindung};

#[derive(Default)]
pub(super) struct Eingabe {
    auftrag: String,
    untereinander: bool,
    vergleichen: bool,
    innentuer: Option<f64>,
    pub(super) ersetzen: bool,
}
impl Eingabe {
    pub(super) fn zeigen(
        &mut self,
        ui: &mut Ui,
        skizze: &mut Sketch,
        p: &Plan,
        plot: Option<&Plot>,
    ) -> R<bool> {
        if !skizze.locked || skizze.room {
            self.ersetzen = false;
            return Ok(false);
        }
        ui.separator();
        ui.label(bold("Innen aufteilen", 15.));
        ui.small("Räume in Reihenfolge nennen. Fehlende Sollflächen teilen sich den Rest.");
        ui.add(
            egui::TextEdit::singleline(&mut self.auftrag)
                .hint_text("Küche 12 m², Bad 6 m², Wohnen")
                .desired_width(f32::INFINITY),
        );
        ui.horizontal_wrapped(|ui|{
            if ui.selectable_label(!self.vergleichen&&!self.untereinander,"Von links").clicked(){self.vergleichen=false; self.untereinander=false;}
            if ui.selectable_label(!self.vergleichen&&self.untereinander,"Von oben").clicked(){self.vergleichen=false; self.untereinander=true;}
            if ui.selectable_label(self.vergleichen,"Beide prüfen").on_hover_text("Die Richtung mit der kleineren relativen Abweichung von den Sollflächen vorschlagen").clicked(){self.vergleichen=true;}
        });
        let mut mit = self.innentuer.is_some();
        if ui
            .checkbox(&mut mit, "Räume durch Türen verbinden")
            .changed()
        {
            self.innentuer = mit.then_some(0.90);
        }
        if let Some(b) = &mut self.innentuer {
            number(ui, "Türbreite in m", b, 0.30..=8.);
            ui.small(
                "Die Türen liegen mittig in den Trennwänden. Öffnungsrichtung und Lage prüfen.",
            );
        }
        let vorhanden = skizze.mit_innenausbau();
        if vorhanden {
            ui.checkbox(
                &mut self.ersetzen,
                "Innenwände, Öffnungen innen und Raumnamen der Skizze ersetzen",
            );
            ui.small("Die Außenkontur, ihre Öffnungen und der Gebäudebestand bleiben erhalten.");
        }
        if !ui
            .add_enabled(
                !vorhanden || self.ersetzen,
                egui::Button::new("Aufteilung vorschlagen"),
            )
            .clicked()
        {
            return Ok(false);
        }
        let auftrag = varianten::Brief::parse(&self.auftrag)?;
        if auftrag.entry.is_some()
            || auftrag.share.is_some()
            || auftrag.height.is_some()
            || auftrag.clearance.is_some()
            || auftrag.sill.is_some()
            || auftrag
                .rooms
                .iter()
                .any(|r| r.side.is_some() || r.near.is_some())
        {
            return Err(
                "Für die Raumfolge nur Namen und Sollflächen angeben. Die Fassade ist fixiert."
                    .into(),
            );
        }
        let liste: Vec<_> = auftrag
            .rooms
            .into_iter()
            .map(|r| (r.name, r.area))
            .collect();
        let entwurf = if self.vergleichen {
            skizze.vergleichen(&liste, self.innentuer, self.ersetzen)?
        } else {
            skizze.aufteilung(&liste, self.untereinander, self.innentuer, self.ersetzen)?
        };
        entwurf.prepare(p, None, plot)?;
        *skizze = entwurf;
        self.ersetzen = false;
        Ok(true)
    }
}

fn dezimal(x: f64) -> String {
    format!("{:.2}", if x.abs() < 0.005 { 0. } else { x }).replace('.', ",")
}
struct Zeile {
    name: String,
    soll: f64,
    ist: f64,
    innen: bool,
    verbindung: Verbindung,
}
pub(super) struct Bilanz {
    raeume: Vec<Zeile>,
    schmal: Vec<(usize, f64)>,
}

impl Bilanz {
    pub(super) fn neu(s: &Sketch, d: &Doc, b: &Book, ix: usize) -> Self {
        let raeume = crate::raeume::im_projekt(d, b, ix);
        let namen = crate::raumdaten::stamps(b, ix, &raeume);
        let wege = verbindungen(d, &raeume);
        let raeume = raeume
            .iter()
            .zip(namen)
            .zip(wege)
            .map(|((r, stempel), verbindung)| Zeile {
                name: if stempel.info.name.is_empty() {
                    stempel.info.number
                } else {
                    stempel.info.name
                },
                soll: stempel.info.target,
                ist: r.flaeche,
                innen: r.innen,
                verbindung,
            })
            .collect();
        // Hinweis zur Lesbarkeit kleiner Zeichnungen. Ersetzt keine Fachprüfung.
        let schmal = s
            .lines
            .cuts
            .iter()
            .enumerate()
            .filter_map(|(j, &(nr, _, w, fenster))| {
                if fenster {
                    return None;
                }
                let e = s.lines.edges().nth(nr)?;
                let breite = w * s.wandmass(e).ok()?;
                (breite < 0.6 - 1e-8).then_some((j, breite))
            })
            .collect();
        Self { raeume, schmal }
    }

    pub(super) fn kopf(&self, ui: &mut Ui, geschoss: &str) {
        let n = self.raeume.len();
        let flaeche = dezimal(self.raeume.iter().map(|r| r.ist).sum());
        ui.label(format!(
            "{geschoss} · {n} {} · {flaeche} m²",
            if n == 1 { "Raum" } else { "Räume" }
        ));
    }

    pub(super) fn zeigen(&self, ui: &mut Ui) -> Option<usize> {
        let mut praezisieren = None;
        for &(j, wert) in &self.schmal {
            ui.colored_label(
                RED,
                format!("Tür {} · nur {} m breit", j + 1, dezimal(wert)),
            );
            if ui.button(format!("Öffnung {} prüfen", j + 1)).clicked() {
                praezisieren = Some(j)
            }
        }
        let ziele = self.raeume.iter().any(|r| r.soll > 0.);
        egui::CollapsingHeader::new("Raumflächen in m²")
            .default_open(ziele || self.raeume.len() <= 6)
            .show(ui, |ui| {
                egui::Grid::new("SkizzeRaumflaechen")
                    .min_col_width(12.)
                    .max_col_width(104.)
                    .spacing([8., 3.])
                    .striped(true)
                    .show(ui, |ui| {
                        ui.strong("Raum");
                        if ziele {
                            ui.strong("Soll");
                        }
                        ui.strong("Ist");
                        if ziele {
                            ui.strong("Δ");
                        }
                        ui.end_row();
                        for r in &self.raeume {
                            ui.label(&r.name);
                            if ziele {
                                ui.label(if r.soll > 0. {
                                    dezimal(r.soll)
                                } else {
                                    "–".into()
                                });
                            }
                            ui.label(dezimal(r.ist));
                            if ziele {
                                let wert = if r.soll > 0. {
                                    dezimal(r.ist - r.soll)
                                } else {
                                    "–".into()
                                };
                                ui.label(wert);
                            }
                            ui.end_row();
                        }
                    });
                if self.raeume.iter().any(|r| !r.innen) {
                    ui.colored_label(
                        RED,
                        "Fläche teils über Wandachsen ermittelt. Raumkontur prüfen.",
                    );
                }
            });
        if self.raeume.len() > 1 {
            for (art, hinweis) in [
                (Verbindung::KeineTuer, "Keine Tür an der Raumgrenze"),
                (Verbindung::NurInnen, "Nur Innentüren verbunden"),
            ] {
                let offen = self
                    .raeume
                    .iter()
                    .filter(|r| r.verbindung == art)
                    .map(|r| r.name.as_str())
                    .collect::<Vec<_>>();
                if !offen.is_empty() {
                    ui.label(format!("{hinweis} bei {}. Zugang prüfen.",offen.join(", ")))
                        .on_hover_text("Die Vorschau verfolgt Türen auf diesem Geschoss bis zu einer Tür mit nur einer erkannten Raumseite. Offene Durchgänge und Treppen gesondert prüfen.");
                }
            }
        }
        praezisieren
    }
}
