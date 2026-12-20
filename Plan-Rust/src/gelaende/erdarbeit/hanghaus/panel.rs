use super::*;
use crate::app::{bold, INK, PAPER, RED, SUB, TEAL, WHITE};
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Stroke, Ui};
use std::sync::Arc;
fn fmt(x: f64) -> String {
    format!("{x:.2}").replace('.', ",")
}

#[derive(Clone)]
pub(super) struct Trial {
    pub(super) uid: String,
    pub(super) epoch: u64,
    pub(super) site: Site,
}
impl Trial {
    pub(super) fn create(p: &Plan, cm: i16) -> R<Self> {
        if p.book.site.hill_cm().is_none() {
            return Err("Geänderte Geländedaten zuerst prüfen.".into());
        }
        let site = p.book.site.hill_variant(cm)?;
        Ok(Self {
            uid: p.book.meta.uid.clone(),
            epoch: p.revision.epoch(),
            site,
        })
    }
    pub(super) fn apply(&self, p: &mut Plan) -> R<()> {
        if self.uid != p.book.meta.uid
            || self.epoch != p.revision.epoch()
            || p.job.is_some()
            || p.proposal.is_some()
            || p.book.site.land.is_none()
            || self.site.land != p.book.site.land
        {
            return Err("Modell geändert. Vorschlag neu berechnen.".into());
        }
        let mut b = p.book.clone();
        b.site = self.site.clone();
        b.site.validate()?;
        p.try_commit_all(p.doc.clone(), b, false)?;
        p.view.renderer.invalidate();
        p.section.cache = None;
        p.out.local = None;
        p.out.last_folder.clear();
        p.note(
            "Gelände übernommen. Strg+Z nimmt die Änderung zurück.",
            false,
        );
        Ok(())
    }
}

fn section(ui: &mut Ui, site: &Site) -> R<()> {
    let t = site.land.as_ref().ok_or("Bestand fehlt.")?;
    let Some(Target::Points(design)) = site.work.as_ref().map(|w| &w.design) else {
        return Err("Planung fehlt.".into());
    };
    let tin = survey_tin()?;
    let mut profile = Vec::new();
    for q in design.points.iter().filter(|v| v.p.x == 12.) {
        profile.push((
            q.p.y,
            t.height(tin, q.p).ok_or("Geländeschnitt unvollständig.")?,
            q.z,
        ));
    }
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 102.), egui::Sense::hover());
    let pen = ui.painter();
    pen.rect_filled(r, 6., PAPER);
    let at = |y: f64, z: f64| {
        pos2(
            r.left() + 10. + (y as f32 + 10.) / 30. * (r.width() - 20.),
            r.top() + 19. + (641.4 - z) as f32 * 18.,
        )
    };
    let label = |y, z, text: &str| {
        pen.text(
            at(y, z),
            Align2::CENTER_CENTER,
            text,
            FontId::proportional(12.),
            INK,
        );
    };
    let eg = site.datum;
    let house = egui::Rect::from_two_pos(at(2., eg), at(8., eg + 1.25));
    pen.rect_filled(house, 2., INK);
    pen.text(
        house.center(),
        Align2::CENTER_CENTER,
        "EG",
        FontId::proportional(11.),
        WHITE,
    );
    for s in profile.windows(2) {
        let [(a, z, g), (b, h, k)] = [s[0], s[1]];
        pen.line_segment([at(a, z), at(b, h)], Stroke::new(1.7_f32, SUB));
        pen.line_segment([at(a, g), at(b, k)], Stroke::new(2.5_f32, TEAL));
    }
    label(-7., 641.9, "Straße");
    label(12., 641.4, "Terrasse");
    label(17., 637.7, "Garten");
    Ok(())
}

#[derive(Clone)]
struct State {
    uid: String,
    epoch: u64,
    cm: i16,
    preview: Option<Arc<Trial>>,
    error: String,
    balanced: bool,
}
impl Plan {
    pub(crate) fn hill_panel(&mut self, ui: &mut Ui) -> bool {
        if !self.perspective || self.sel.is_some() || self.proposal.is_some() {
            return false;
        }
        let Some(level) = self.book.site.hill_cm() else {
            if self.book.site.land.is_some() && ui.button("Gelände in 3D bearbeiten").clicked() {
                self.open_terrain_tools();
            }
            return false;
        };
        let tab = egui::Id::new(("Hanghaus-Details", &self.book.meta.uid));
        let mut levels = ui.data_mut(|d| d.get_temp::<bool>(tab)).unwrap_or(false);
        ui.horizontal(|ui| {
            ui.selectable_value(&mut levels, false, "Grundstück");
            ui.selectable_value(&mut levels, true, "Geschosse");
        });
        ui.separator();
        ui.data_mut(|d| d.insert_temp(tab, levels));
        if levels {
            return false;
        }
        ui.spacing_mut().item_spacing = vec2(8., 7.);
        let id = egui::Id::new("Hanghaus-Variante");
        let mut s = ui
            .data_mut(|d| d.get_temp::<State>(id))
            .filter(|s| s.epoch == self.revision.epoch() && s.uid == self.book.meta.uid)
            .unwrap_or_else(|| State {
                uid: self.book.meta.uid.clone(),
                epoch: self.revision.epoch(),
                cm: level,
                preview: None,
                error: String::new(),
                balanced: false,
            });
        if let Err(e) = s.draw(ui, self) {
            s.error = e
        }
        if !s.error.is_empty() {
            ui.colored_label(RED, &s.error);
        }
        ui.data_mut(|d| d.insert_temp(id, s));
        true
    }
}
impl State {
    fn draw(&mut self, ui: &mut Ui, p: &mut Plan) -> R<()> {
        ui.horizontal_wrapped(|ui| {
            ui.label(bold("Höhenlage", 17.));
            for (name, angle) in [("Zufahrt", -2.87_f32), ("Garten", 0.57_f32)] {
                if ui.button(name).clicked() {
                    p.view.yaw = angle;
                    p.view.pitch = 0.59;
                    p.view.pan = [0.; 2];
                    p.view.zoom = 1.;
                    p.view.single = false;
                    p.view.target = None;
                }
            }
        });
        ui.colored_label(SUB, "H1 · 900 m² · synthetische Daten");
        if self.preview.is_none()
            && ui
                .add_sized(
                    [ui.available_width(), 32.],
                    egui::Button::new(bold("Gelände in 3D bearbeiten", 14.).color(WHITE)).fill(INK),
                )
                .clicked()
        {
            p.open_terrain_tools();
            return Ok(());
        }
        let site = &p.book.site;
        if let Some(w) = site.work.as_ref().filter(|w| w.forms.is_some()) {
            ui.label("Geländeformen übernommen");
            ui.label(format!(
                "Abtrag {:.2} m³ · Auftrag {:.2} m³",
                w.totals.cut, w.totals.fill
            ));
            ui.label("Die Baugrube ist eine separate Phase im 3D-Editor.");
            if ui.button("Höhenlinien und Erdmengen").clicked() {
                p.open_earthwork("");
            }
            return Ok(());
        }
        let cm = site.hill_cm().ok_or("Gelände bitte neu öffnen.")?;
        if p.book
            .house
            .as_ref()
            .is_none_or(|h| h.datum.offset.abs() > 1e-7 || h.datum.ground != 1)
        {
            return Err("Höhenbezug des Hauses geändert. Anschlüsse im Gelände prüfen.".into());
        }
        ui.horizontal(|ui| {
            ui.label("EG zu 640 m");
            let changed = ui
                .add(
                    egui::DragValue::new(&mut self.cm)
                        .suffix(" cm")
                        .range(-40..=40),
                )
                .changed();
            if ui.button("+30 cm").clicked() {
                self.cm = 30;
            }
            if changed
                || self
                    .preview
                    .as_ref()
                    .is_some_and(|t| t.site.hill_cm() != Some(self.cm))
            {
                self.preview = None;
                self.error.clear();
                self.balanced = false;
            }
        });
        let mut request = None;
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(self.cm != cm, egui::Button::new("Höhe prüfen"))
                .clicked()
            {
                request = Some(false)
            }
            if ui.button("Saldo minimieren").clicked() {
                request = Some(true)
            }
        });
        if let Some(balance) = request {
            self.preview = None;
            self.error.clear();
            self.balanced = balance;
            if balance {
                self.cm = site.balance_height()?;
            }
            if self.cm == cm {
                return Err("Diese Höhe ist bereits eingestellt.".into());
            }
            self.preview = Some(Arc::new(Trial::create(p, self.cm)?));
        }
        let trial = self.preview.clone();
        let next = trial.as_ref().map_or(site, |t| &t.site);
        let before = site.masses()?;
        let after = next.masses()?;
        if let Some(t) = trial.as_ref() {
            ui.separator();
            ui.label(
                bold(
                    if self.balanced {
                        "Vorschlag · kleinster Erdsaldo"
                    } else {
                        "Vorschau · neue Höhenlage"
                    },
                    14.,
                )
                .color(TEAL),
            );
            ui.label(format!(
                "EG {} → {} m   ·   Gelände und Beläge folgen. Straße und Bestand bleiben fest.",
                fmt(site.datum),
                fmt(next.datum)
            ));
            let mut apply = false;
            let mut discard = false;
            ui.horizontal_wrapped(|ui| {
                apply = ui
                    .add(
                        egui::Button::new(bold("Höhe übernehmen", 13.).color(WHITE))
                            .fill(INK)
                            .min_size(vec2(141., 32.)),
                    )
                    .clicked();
                discard = ui.button("Verwerfen").clicked();
            });
            if apply {
                t.apply(p)?;
                self.preview = None;
                return Ok(());
            }
            if discard {
                self.preview = None;
                self.cm = cm;
                self.error.clear();
                return Ok(());
            }
        }
        let road = |x| -> R<f64> {
            let t = survey()?;
            t.height(survey_tin()?, Pt::new(x, -10.))
                .ok_or("Straße fehlt.".into())
        };
        let slope = |s: &Site, z: f64, len: f64| 100. * (s.datum - 0.04 - z) / len;
        let drive = road(-5.)?;
        let foot = road(9.325)?;
        let line = |ui: &mut Ui, name: &str, a: f64, b: f64| {
            ui.label(name);
            ui.label(fmt(a));
            if trial.is_some() {
                ui.colored_label(TEAL, fmt(b));
            }
            ui.end_row();
        };
        egui::Grid::new("Höhenlage")
            .striped(true)
            .spacing(vec2(11., 6.))
            .show(ui, |ui| {
                ui.strong("H1");
                ui.strong("Modell");
                if trial.is_some() {
                    ui.strong("Neu");
                }
                ui.end_row();
                line(ui, "EG ±0,00 · m", site.datum, next.datum);
                line(
                    ui,
                    "Zufahrt · %",
                    slope(site, drive, 8.),
                    slope(next, drive, 8.),
                );
                line(
                    ui,
                    "Zugang · %",
                    slope(site, foot, 12.),
                    slope(next, foot, 12.),
                );
                line(
                    ui,
                    "Terrasse außen · m",
                    site.datum - 0.11,
                    next.datum - 0.11,
                );
                line(ui, "Abtrag · m³", before.cut, after.cut);
                line(ui, "Auftrag · m³", before.fill, after.fill);
                line(ui, "Saldo · m³", before.surplus, after.surplus);
            });
        ui.colored_label(SUB, "Abtrag minus Auftrag · ohne Baugrube");
        if slope(next, drive, 8.) < 0. {
            ui.colored_label(
                Color32::from_rgb(145, 71, 7),
                "Zufahrt fällt zum Tor. Entwässerung prüfen.",
            );
        }
        ui.add_space(3.);
        ui.label(bold("Geländeprofil · X = 12 m", 14.));
        section(ui, next)?;
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(SUB, "Bestand");
            ui.colored_label(TEAL, "Planung");
            ui.small("überhöht");
        });
        ui.separator();
        if ui
            .button("Höhenlinien und Erdmengen")
            .on_hover_text("Öffnet den übernommenen Modellstand.")
            .clicked()
        {
            p.open_earthwork("");
        }
        ui.collapsing("Kontrollmaße und Annahmen",|ui|{
        ui.label("25 Messpunkte, 80 Planungspunkte. Vier getrennte Kontrollen. Abweichung = Netz minus Kontrolle.");
        if let Ok(rows)=survey().and_then(|b|check_points(b,CHECKS)){
            for v in rows{ui.label(format!("{}   {:+.1} mm",v.id,v.error_mm()));}
        }
        ui.label("Feste Anschlusspositionen des Beispiels. Nach Änderungen am Haus neu prüfen. Keine Entwässerungs- oder Standsicherheitsberechnung.");
    });
        Ok(())
    }
}
