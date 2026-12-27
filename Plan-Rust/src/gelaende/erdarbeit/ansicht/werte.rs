use super::*;
use crate::app::{bold, txt, INK, NAVY, RED, SUB, TEAL};
use bilanz::{area, balance, mass, z};
use eframe::egui::*;
fn fact(ui: &mut Ui, title: &str, v: impl Into<String>, ink: Color32) {
    let label = v.into();
    ui.horizontal(|ui| {
        ui.label(txt(title).size(13.5).color(SUB));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add(Label::new(bold(&label, 14.).color(ink)).truncate())
                .on_hover_text(&label);
        });
    });
}
fn line(ui: &mut Ui, v: impl Into<String>) {
    ui.label(txt(v.into()).size(13.).color(SUB));
}
fn title(ui: &mut Ui, v: &str) {
    ui.label(bold(v, 15.).color(NAVY));
}
fn input(ui: &mut Ui, tag: &str, s: &mut String, unit: &str) {
    ui.horizontal(|ui| {
        ui.add_sized(vec2(112., 27.), Label::new(txt(tag).size(13.5)).truncate())
            .on_hover_text(tag);
        ui.add_sized(
            vec2((ui.available_width() - 42.).clamp(109., 184.), 27.),
            TextEdit::singleline(s).char_limit(26),
        );
        ui.label(txt(unit).size(13.).color(SUB));
    });
}
fn quantity(ui: &mut Ui, t: Totals) {
    fact(ui, "Vergleichsfläche", area(t.common), INK);
    fact(ui, "Abtrag", mass(t.cut), karte::RUST);
    fact(ui, "Auftrag", mass(t.fill), TEAL);
    fact(
        ui,
        "Bilanz",
        balance(t),
        if t.surplus < -0.0005 {
            karte::RUST
        } else {
            TEAL
        },
    );
    if partial(t) {
        ui.label(bold("Fehlende Überdeckung", 14.).color(RED));
        fact(ui, "Nur Bestand", area(t.outside_before), RED);
        fact(ui, "Nur Planung", area(t.outside_after), RED);
        line(
            ui,
            "Am Rand wird keine Höhe ergänzt. Diese Flächen zählen nicht zur Bilanz.",
        );
    }
    fact(ui, "Min. Änderung", z(t.min_rise), INK);
    fact(ui, "Max. Änderung", z(t.max_rise), INK);
    line(ui,"Höhenänderung = Ziel − Bestand. Die Mengen enthalten keine Zuschläge für Verdichten, Lockern oder ungeeigneten Boden.");
}
fn slope(ui: &mut Ui, g: Grade) {
    fact(ui, "Höhe", z(g.z), TEAL);
    fact(
        ui,
        "Bezugspunkt",
        format!("X {}   Y {} m", plain(g.x), plain(g.y)),
        INK,
    );
    fact(
        ui,
        "Neigung",
        format!("X {} %   Y {} %", plain(g.sx), plain(g.sy)),
        INK,
    );
}
fn input_points(ui: &mut Ui, t: &Terrain) {
    line(
        ui,
        format!(
            "{}  ·  {} Punkte, {} Bruchlinien, {} Grenzpunkte",
            t.source,
            t.points.len(),
            t.breaks.len(),
            t.limits.len()
        ),
    );
    ui.collapsing("Punkte und Grenzen", |ui| {
        let target = |i: usize| t.points[i].code.clone();
        line(
            ui,
            format!(
                "Grenze · {}",
                t.limits
                    .iter()
                    .copied()
                    .map(target)
                    .collect::<Vec<_>>()
                    .join(" → ")
            ),
        );
        for &[a, b] in &t.breaks {
            line(ui, format!("Bruchlinie · {} bis {}", target(a), target(b)))
        }
        for n in &t.points {
            line(
                ui,
                format!(
                    "{}  ·  X {}   Y {}   Z {}",
                    n.code,
                    plain(n.p.x),
                    plain(n.p.y),
                    plain(n.z)
                ),
            );
        }
    });
}
impl Pad {
    pub(super) fn pick(&mut self, second: bool) {
        let Some(path) = rfd::FileDialog::new()
            .set_title(if second {
                "Zielgelände wählen"
            } else {
                "Bestand wählen"
            })
            .add_filter(
                "Gelände",
                &[&["csv"], einlesen::ENDUNGEN.as_slice()].concat(),
            )
            .pick_file()
        else {
            return;
        };
        if let Err(e) = self.read(second, &path) {
            self.error = e
        }
    }
    fn prompt(&mut self, ui: &mut Ui, p: &mut Plan) {
        title(ui, "Planum aus Vorgaben");
        if self.form.stock.is_none() {
            line(ui,"Zuerst den Bestand festlegen. Danach lässt sich die Zielhöhe aus den Erdmengen berechnen.");
            ui.horizontal(|ui| {
                if ui.button("Datei öffnen …").clicked() {
                    self.pick(false)
                }
                if ui.button("Keil verwenden").clicked() {
                    if let Err(e) = self.example() {
                        self.error = e
                    }
                }
            });
        }
        if let Some(q) = &self.proposal {
            line(ui, &q.task);
            ui.separator();
            title(ui, "Bisher");
            slope(ui, q.initial);
            ui.separator();
            title(
                ui,
                if q.balance {
                    "Vorschlag für gleiche Mengen"
                } else {
                    "Vorgegebene Höhe"
                },
            );
            slope(ui, q.request);
            if let Some((c, _)) = &self.proposal_image {
                let t = c.result.totals;
                fact(ui, "Abtrag", mass(t.cut), karte::RUST);
                fact(ui, "Auftrag", mass(t.fill), TEAL);
                if q.balance {
                    line(ui,"Der Kern teilt den Überschuss bei vorgegebenem Gefälle durch die gemeinsame Fläche und verschiebt die Höhe genau um diesen Betrag.");
                }
            }
            line(ui,"Wechsle auf der Karte zwischen Bisher und Vorschlag. Als Planum lässt sich der Entwurf weiter anpassen.");
            return;
        }
        line(ui,"Bezugshöhe vorgeben oder gleiche Erdmengen verlangen. X und Y gelten für die in Metern eingestellten Bezugskoordinaten.");
        ui.add_enabled(
            !self.reading,
            TextEdit::multiline(&mut self.task)
                .desired_rows(4)
                .desired_width(ui.available_width())
                .char_limit(480)
                .hint_text(auftrag::EXAMPLE),
        );
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(!self.reading, Button::new("Beispieltext"))
                .clicked()
            {
                self.task = auftrag::EXAMPLE.into()
            }
            if ui
                .add_enabled(
                    !self.reading && p.dictation.is_none(),
                    Button::new(if self.reading {
                        "Hört zu …"
                    } else {
                        "Diktieren"
                    }),
                )
                .clicked()
            {
                p.dictate(ui.ctx());
                self.reading = p.dictation.is_some()
            }
        });
        ui.separator();
        line(ui, "Beispiele");
        line(ui, auftrag::EXAMPLE);
        line(ui, "Planum auf 129,15 m mit X 1,5 % und Y 0 %");
        line(ui, "Pianifica terreno in pareggio, X 2 %, Y −1 %");
        line(ui,"Diese Maßaufträge wertet der lokale Rechenkern direkt aus. Es gibt keinen Modellaufruf.");
    }
    fn review(&self, ui: &mut Ui) {
        let Some(s) = self.confirm.as_ref() else {
            return;
        };
        let Some(q) = s.work.as_ref() else {
            title(ui, "Erdarbeiten entfernen");
            if self.base.work.as_ref().is_some_and(|w| w.forms.is_some()) {
                ui.colored_label(RED, "Auch Planungspunkte, Bruchkanten, Höhenkorrekturen, Böschungen, Mauern, Gruben und Bohrprofile werden entfernt.");
            }
            line(ui,"Das geplante Gelände und seine Massenbilanz entfallen. Die Höhen des Bestands und seine Grundstücksgrenzen bleiben erhalten.");
            if let Some(w) = &self.base.work {
                quantity(ui, w.totals)
            }
            return;
        };
        let t = s.land.as_ref().unwrap();
        title(
            ui,
            if self.base.work.is_some() {
                "Planung ersetzen"
            } else {
                "Erdarbeiten übernehmen"
            },
        );
        if self.base.land.as_ref() != Some(t) {
            if let Some(u) = &self.base.land {
                line(ui, format!("Bisherige Messfläche · {}", u.source));
                ui.label(bold("Bestand wird ersetzt", 14.).color(RED));
            }
        }
        fact(ui, "Bestand", &t.source, INK);
        fact(
            ui,
            "Ziel",
            match &q.design {
                Target::Plane(_) => "Planum".to_owned(),
                Target::Points(n) => n.source.clone(),
            },
            INK,
        );
        quantity(ui, q.totals);
        if let Some(old) = &self.base.work {
            ui.separator();
            title(ui, "Seit der letzten Übernahme");
            fact(ui, "Δ Abtrag", mass(q.totals.cut - old.totals.cut), INK);
            fact(ui, "Δ Auftrag", mass(q.totals.fill - old.totals.fill), INK);
        }
        if let Some(orig) = &q.origin {
            ui.separator();
            title(ui, "Bearbeiteter Auftrag");
            line(ui, &orig.task);
            slope(ui, orig.request);
        }
        ui.separator();
        match &q.design {
            Target::Plane(g) => {
                title(ui, "Geplante Oberfläche");
                slope(ui, *g)
            }
            Target::Points(p) => input_points(ui, p),
        }
        fact(ui, "Projekt ±0,00", z(s.datum), INK);
        fact(
            ui,
            "In 3D",
            if !s.show_land {
                "Ausgeblendet"
            } else if q.design_3d {
                "Planung"
            } else {
                "Bestand"
            },
            INK,
        );
        fact(
            ui,
            "Höhenlinien",
            if q.lines { z(q.interval) } else { "Aus".into() },
            INK,
        );
        fact(
            ui,
            "Nachweis",
            format!("SHA-256 · {}…", &q.source[..12]),
            INK,
        );
        line(ui,"Die Übernahme ändert die Standortdaten. Das Gebäude und seine Geschosse behalten ihre absoluten lokalen Koordinaten.");
    }
    fn edit(&mut self, ui: &mut Ui, narrow: bool) {
        let before = self.form.clone();
        if narrow {
            ui.horizontal_wrapped(|ui| {
                if ui.button("Bestand öffnen …").clicked() {
                    self.pick(false)
                }
                if ui
                    .add_enabled(
                        self.form.second.is_none() && self.form.stock.is_some(),
                        Button::new("Auftrag eingeben"),
                    )
                    .clicked()
                {
                    self.ask = true;
                    self.error.clear();
                    self.info.clear();
                }
            });
        }
        if let Some(t) = self.form.stock.as_ref() {
            title(ui, "Bestand");
            input_points(ui, t);
            ui.collapsing("Unabhängige Höhenkontrolle", |ui| {
                ui.label("CSV · K;ID;X;Y;Z in lokalen Metern. Getrennte Kontrollpunkte verwenden.");
                if ui.button("Kontrollpunkte öffnen …").clicked() {
                    if let Some(path) = rfd::FileDialog::new()
                        .set_title("Kontrollpunkte für den Bestand")
                        .add_filter("Lokale Höhenkontrolle", &["csv"])
                        .pick_file()
                    {
                        self.controls = Some(read_local(&path).and_then(|s| hanghaus::check_points(t, &s)));
                    }
                }
                match &self.controls {
                    Some(Ok(rows)) => {
                        let max = rows.iter().map(|r| r.error_mm().abs()).fold(0., f64::max);
                        ui.label(bold(format!("{} Punkte · maximal {max:.1} mm", rows.len()), 14.));
                        ui.label("Netz minus Kontrollhöhe · nur in dieser Ansicht");
                        for row in rows {
                            ui.label(format!("{}   {:.3} − {:.3} m   {:+.1} mm", row.id, row.calculated, row.measured, row.error_mm()));
                        }
                    }
                    Some(Err(e)) => { ui.colored_label(RED, e); }
                    None => {}
                }
            });
        } else {
            title(ui, "Vom Aufmaß zur Bilanz");
            line(ui,"Lade die Messpunkte des Bestands oder probiere das Werkzeug mit einem 12 × 8 m großen Grundstück aus.");
            ui.separator();
            title(ui, "Gelände-CSV in Metern");
            line(ui,"Für jeden Punkt die Kennung und X, Y, Z angeben. Die letzte Zeile beschreibt die Grenze.");
            ui.monospace("P;A;0;0;127,5\nP;B;12;0;130,5\nP;C;12;8;130,5\nP;D;0;8;127,5\nG;A;B;C;D");
            line(ui,"B;A;C ergänzt bei Bedarf eine Bruchlinie. Bis zu 4.000 Punkte je Gelände. Auch LandXML, DXF, XYZ und ASC sind möglich. Die Höhe steigt nach oben, X nach rechts und Y nach unten.");
            return;
        }
        ui.separator();
        ui.horizontal(|ui| {
            title(ui, "Planung");
            if self.form.second.is_some() && ui.button("Zum Planum").clicked() {
                self.form.second = None;
                self.fit()
            }
            if ui.button("Zweites Gelände …").clicked() {
                self.pick(true)
            }
        });
        if let Some(t) = &self.form.second {
            ui.push_id("planum-punkte", |ui| input_points(ui, t));
        } else {
            for (i, key) in [
                "Bezug X",
                "Bezug Y",
                "Höhe am Punkt",
                "Neigung X",
                "Neigung Y",
            ]
            .into_iter()
            .enumerate()
            {
                ui.push_id(("ziel", i), |ui| {
                    input(
                        ui,
                        key,
                        &mut self.form.plane[i],
                        if i < 3 { "m" } else { "%" },
                    )
                });
            }
            line(ui, "Positive Werte steigen nach rechts (X) und unten (Y).");
            if let Some(q) = &self.form.source {
                let changed = self.form.plane != strings(q.request);
                line(
                    ui,
                    if changed {
                        "Auftrag von Hand korrigiert"
                    } else {
                        "Auftrag in den Entwurf übernommen"
                    },
                );
            }
        }
        if self
            .form
            .stock
            .as_ref()
            .is_some_and(|t| t.source == "Keil · Bestand.csv")
        {
            if ui.button("Teilfläche ausprobieren").clicked() {
                if let Err(e) = self.partial() {
                    self.error = e
                }
            }
        }
        ui.separator();
        title(ui, "Bezug und Anzeige");
        input(ui, "Projekt ±0,00", &mut self.form.datum, "m");
        if narrow {
            ui.checkbox(&mut self.form.lines, "Höhenlinien");
        }
        if self.form.lines {
            input(ui, "Linienabstand", &mut self.form.levels, "m")
        }
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut self.form.show, "In 3D");
            ui.add_enabled_ui(self.form.show, |ui| {
                ui.selectable_value(&mut self.form.design_3d, false, "Bestand in 3D");
                ui.selectable_value(&mut self.form.design_3d, true, "Ziel in 3D");
            });
        });
        if before != self.form {
            self.recalc()
        }
        if let Some(c) = &self.calc {
            ui.separator();
            title(ui, "Erdmengen");
            quantity(ui, c.result.totals);
            fact(ui, "Teilflächen", c.result.pieces.len().to_string(), INK);
        }
    }
    pub(super) fn panel(&mut self, ui: &mut Ui, p: &mut Plan, w: f32, h: f32, narrow: bool) {
        ui.set_width(w);
        ui.set_min_height(h);
        let token = if self.confirm.is_some() {
            "Massen bestätigen"
        } else if self.proposal.is_some() {
            "Planum bestätigen"
        } else if self.ask {
            "Planum vorschlagen"
        } else {
            "Gelände bearbeiten"
        };
        ScrollArea::vertical()
            .id_salt(token)
            .min_scrolled_height(80.)
            .max_height(h - 3.)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_width((w - 19.).max(230.));
                if self.confirm.is_some() {
                    self.review(ui)
                } else if self.ask {
                    self.prompt(ui, p)
                } else {
                    self.edit(ui, narrow)
                }
                ui.add_space(12.);
            });
    }
}
