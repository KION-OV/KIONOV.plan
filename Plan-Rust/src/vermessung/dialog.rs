use super::*;
use crate::{
    app::{bold, sem, txt, Plan, EDGE, INK, PAPER, RED, SUB, TEAL},
    detail_ui::button,
};
use eframe::egui::*;
use std::io::Read;

#[derive(Default)]
pub(crate) struct Editor {
    pub(crate) open: bool,
    saved: Option<System>,
    draft: System,
    tab: usize,
    rows: String,
    original: String,
    cursor: P,
    reverse: bool,
    index: usize,
    note: String,
    bad: bool,
    reviewing: bool,
    removing: bool,
    example: bool,
}
fn number(x: f64, places: usize) -> String {
    let v = if x.abs() < 0.5 * 10_f64.powi(-(places as i32)) {
        0.
    } else {
        x
    };
    format!("{v:.places$}").replace('.', ",")
}
fn edit(ui: &mut Ui, n: &mut f64, d: usize, speed: f64, unit: &str) -> bool {
    ui.add(
        DragValue::new(n)
            .fixed_decimals(d)
            .speed(speed)
            .suffix(unit)
            .custom_formatter(move |v, _| number(v, d))
            .custom_parser(parse_decimal),
    )
    .changed()
}
fn format3([a, b, c]: P) -> String {
    format!(
        "{}   /   {}   /   {}",
        number(a, 3),
        number(b, 3),
        number(c, 3)
    )
}
fn value(ui: &mut Ui, title: &str, v: &mut String, n: usize, hint: &str) -> bool {
    ui.label(txt(title));
    ui.add(
        TextEdit::singleline(v)
            .desired_width(f32::INFINITY)
            .char_limit(n)
            .hint_text(hint),
    )
    .changed()
}
fn diagram(ui: &mut Ui, g: &System, size: f32) {
    let (a, _) = ui.allocate_exact_size(vec2(ui.available_width(), size), Sense::hover());
    let p = ui.painter_at(a);
    p.rect_filled(a, 8, PAPER);
    let mid = a.center();
    let r = a.height().min(a.width()) * 0.36;
    p.circle_stroke(mid, r, Stroke::new(1f32, EDGE));
    for n in 0..36 {
        let d = std::f32::consts::TAU * n as f32 / 36.;
        let u = vec2(d.sin(), -d.cos());
        p.line_segment(
            [mid + u * (r - 5.), mid + u * r],
            Stroke::new(if n % 9 == 0 { 2f32 } else { 1f32 }, EDGE),
        );
    }
    let draw = |deg: f64, len: f32, color: Color32, title: &str, offset: f32| {
        let (s, c) = deg.to_radians().sin_cos();
        let v = vec2(s as f32, -(c as f32));
        let side = vec2(-v.y, v.x);
        let tip = mid + v * (r * len);
        p.line_segment([mid, tip], Stroke::new(1.9f32, color));
        p.add(Shape::convex_polygon(
            vec![tip, tip - v * 9. + side * 3.4, tip - v * 9. - side * 3.4],
            color,
            Stroke::NONE,
        ));
        let label = tip + side * offset + v * if title == "P" { 11. } else { 1. };
        p.text(label, Align2::CENTER_CENTER, title, sem(12.), color);
    };
    let rot = g.placement.angle;
    draw(0., 1., SUB, "P", 0.);
    draw(rot, 0.84, INK, "G", -12.);
    if let Some(t) = g.convergence {
        draw(rot + t, 0.59, TEAL, "N", 12.)
    }

    p.circle_filled(mid, 3., INK);
    ui.horizontal_wrapped(|ui| {
        ui.label(bold("P  Projekt", 12.).color(SUB));
        ui.label(bold("G  Gitter", 12.));
        ui.label(
            bold(
                if g.convergence.is_some() {
                    "N  Geografisch"
                } else {
                    "N  Unbekannt"
                },
                12.,
            )
            .color(TEAL),
        );
    });
}
fn notes(ui: &mut Ui, g: &System) {
    for role in [Role::Tie, Role::Control] {
        let (n, d, h) = g.residuals(role);
        let label = if role == Role::Tie {
            "Passpunkte"
        } else {
            "Kontrollpunkte"
        };
        if n > 0 {
            ui.label(bold(format!("{label} · {n}"), 14.));
            ui.label(txt(format!(
                "Maximum   Lage {} mm   /   Höhe {} mm",
                number(d, 1),
                number(h, 1)
            )));
        } else if role == Role::Control {
            ui.label(bold("Kein unabhängiger Kontrollpunkt", 13.).color(RED));
        }
    }
    if g.exact_ifc() {
        ui.label(txt("IFC4 · Kartenbezug in Metern mit IfcMapConversion."));
    } else {
        ui.colored_label(RED,"IFC4 bleibt lokal. Faktor nur für X/Y. Der Bezug steht in den Projekteigenschaften und im Vermessungsbericht.");
    }
}
impl Editor {
    pub(crate) fn pending(&self) -> bool {
        self.open
            && (self.removing
                || self.rows != self.original
                || self
                    .saved
                    .as_ref()
                    .map_or_else(|| self.draft != System::default(), |s| s != &self.draft))
    }
    fn sync(&mut self) -> Result<()> {
        let v = parse_pairs(&self.rows)?;
        self.draft.pairs = v;
        Ok(())
    }
    fn apply_pairs(&mut self) -> Result<()> {
        self.sync()?;
        self.draft.recalculate()?;
        if self.example {
            self.draft.source = Source::Example
        }
        self.tab = 0;
        self.note =
            "Lage aus Passpunkten berechnet. Kontrollpunkte wurden separat ausgewertet.".into();
        self.bad = false;
        Ok(())
    }
    fn ready(&mut self) -> Result<()> {
        if self.removing {
            return Ok(());
        }
        self.sync()?;
        self.draft.validate()
    }
    fn load_sample(&mut self) {
        self.draft = System::example();
        self.rows = self.draft.csv();
        self.tab = 0;
        self.index = 0;
        self.example = true;
        self.note =
            "Synthetische Messreihe. Für ein reales Bauvorhaben die eigene Vermessung eintragen."
                .into();
        self.bad = false;
    }
    fn read_points(&mut self) -> Result<()> {
        let Some(file) = rfd::FileDialog::new()
            .add_filter("Punktliste", &["csv", "txt"])
            .pick_file()
        else {
            return Ok(());
        };
        let m = std::fs::symlink_metadata(&file).map_err(|e| e.to_string())?;
        if !m.is_file() || m.len() > 1024 * 1024 {
            return Err("Eine lokale UTF-8-Datei bis 1 MiB auswählen.".into());
        }
        let mut s = String::new();
        std::fs::File::open(&file)
            .map_err(|e| e.to_string())?
            .take(1024 * 1024 + 1)
            .read_to_string(&mut s)
            .map_err(|e| e.to_string())?;
        let v = parse_pairs(&s)?;
        if v.is_empty() {
            return Err("Die Datei enthält keine Pass- oder Kontrollpunkte.".into());
        }
        self.index = 0;
        self.rows = s;
        self.draft.pairs = v;
        self.note =
            "Punktliste gelesen. Lage neu berechnen oder den bestehenden Bezug vergleichen.".into();
        self.bad = false;
        Ok(())
    }
    fn export(&mut self) -> Result<()> {
        self.ready()?;
        let files = self.draft.report()?;
        let Some(folder) = rfd::FileDialog::new()
            .set_title("Zielordner für die Vermessung")
            .pick_folder()
        else {
            return Ok(());
        };
        let path = crate::ausgabe::save_folder(&folder, "Vermessung", files)?;
        self.note = format!("Vermessung lokal gespeichert · {}", path.display());
        self.bad = false;
        Ok(())
    }
    fn params(&mut self, ui: &mut Ui) {
        let s = &mut self.draft;
        ui.label(bold("Landeskoordinaten in Metern", 16.));
        let labels = value(
            ui,
            "Projiziertes Koordinatensystem",
            &mut s.crs,
            96,
            "Kennung aus dem Vermessungsplan",
        ) | value(ui, "Höhenbezug", &mut s.height, 96, "Höhensystem und Bezug")
            | value(
                ui,
                "Quelle und Stand",
                &mut s.evidence,
                180,
                "Messprotokoll, Stand und Bezugspunkt",
            );
        ui.add_space(6.);
        let mut changed = false;
        ui.label(bold("Derselbe Punkt in beiden Systemen", 14.));
        Grid::new("Ursprung")
            .min_col_width(74.)
            .spacing(vec2(12., 6.))
            .show(ui, |ui| {
                for i in 0..3 {
                    ui.label(txt(["X  rechts", "Y  unten", "Z  oben"][i]));
                    changed |= edit(ui, &mut s.placement.local[i], 4, 0.01, "");
                    ui.label(txt(["Ost E", "Nord N", "Höhe H"][i]));
                    changed |= edit(ui, &mut s.placement.grid[i], 4, 0.01, "");
                    ui.end_row();
                }
            });
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.label(txt("X-Achse ab Gitterost gegen Uhrzeigersinn"));
            changed |= edit(ui, &mut s.placement.angle, 6, 0.01, "°")
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(txt("Horizontaler Faktor · lokal ins Gitter"));
            changed |= edit(ui, &mut s.placement.scale, 9, 0.000001, "");
        });
        let mut north = s.convergence.is_some();
        if ui
            .checkbox(&mut north, "Geografische Nordrichtung bekannt")
            .changed()
        {
            s.convergence = north.then_some(0.)
        }
        if let Some(t) = &mut s.convergence {
            ui.horizontal_wrapped(|ui| {
                ui.label(txt("Ab Gitternord im Uhrzeigersinn"));
                edit(ui, t, 6, 0.01, "°");
            });
        }
        if changed {
            s.source = Source::Manual;
            self.note.clear();
            self.bad = false
        }
        if labels && self.example {
            s.source = Source::Manual;
            self.example = false
        }
        if self.draft.source == Source::Ties {
            ui.label(txt("Stand aus Passpunkten. Die Bearbeitung der Transformation wechselt auf manuelle Eingabe."));
        }
        ui.add_space(6.);
        ui.label(txt(
            "Geografische Länge und Breite werden hier nicht umgerechnet.",
        ));
    }
    fn checker(&mut self, ui: &mut Ui) {
        let g = &self.draft;
        diagram(ui, g, 174.);
        ui.separator();
        ui.label(bold("Lokaler Nullpunkt → E / N / H", 14.));
        ui.label(txt(format3(g.placement.map([0.; 3]))));
        if let Some(t) = g.true_north() {
            ui.label(txt(format!(
                "Geografisch Nord · {}° ab Projektnord",
                number(t[0].atan2(t[1]).to_degrees(), 5)
            )));
        }
        ui.add_space(5.);
        notes(ui, g);
        if matches!(g.source, Source::Example) {
            ui.colored_label(TEAL, "Synthetisches Beispiel");
        }
    }
    fn points(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            if ui.button("CSV einlesen …").clicked() {
                if let Err(e) = self.read_points() {
                    self.note = e;
                    self.bad = true
                }
            }
            if ui.button("Bezug berechnen").clicked() {
                if let Err(e) = self.apply_pairs() {
                    self.note = e;
                    self.bad = true
                }
            }
            if ui.button("Mit aktuellem Bezug prüfen").clicked() {
                match self.sync() {
                    Ok(()) => {
                        self.note = "Abweichungen mit den aktuellen Bezugswerten berechnet.".into();
                        self.bad = false;
                        self.tab = 2;
                    }
                    Err(e) => {
                        self.note = e;
                        self.bad = true
                    }
                }
            }
        });
        ui.label(txt("Eine Zeile pro Punkt. Die Rolle ist Pass oder Kontrolle. Für die Berechnung mindestens zwei Passpunkte verwenden."));
        ui.label(bold(COLUMNS, 13.).color(TEAL));
        ui.add(
            TextEdit::multiline(&mut self.rows)
                .desired_width(f32::INFINITY)
                .desired_rows(9)
                .char_limit(1024 * 1024)
                .hint_text("P1;Pass;0;0;0;670000;5160000;262"),
        );
        if let Err(e) = parse_pairs(&self.rows) {
            ui.colored_label(RED, e);
        }
    }
    fn differences(&mut self, ui: &mut Ui) {
        let g = &self.draft;
        ui.label(bold("Berechnet abzüglich beobachtet · mm", 15.));
        ui.label(txt("Die Kontrollpunkte sind von der Berechnung des Bezugs ausgeschlossen. Die zulässigen Abweichungen legt die Vermessungsaufgabe fest."));
        let n = g.pairs.len();
        if n == 0 {
            ui.label("Keine Vergleichspunkte. Unter „Punktliste“ eintragen.");
            return;
        }
        self.index = self.index.min(n - 1);
        let begin = (self.index / 40) * 40;
        if n > 40 {
            ui.horizontal(|ui| {
                if ui.add_enabled(begin > 0, Button::new("Zurück")).clicked() {
                    self.index = begin.saturating_sub(40)
                }
                ui.label(txt(format!("{}–{} / {n}", begin + 1, (begin + 40).min(n))));
                if ui
                    .add_enabled(begin + 40 < n, Button::new("Weiter"))
                    .clicked()
                {
                    self.index = begin + 40
                }
            });
        }
        ScrollArea::horizontal().id_salt("Deltas").show(ui, |ui| {
            Grid::new("Messpunktabweichungen")
                .striped(true)
                .min_col_width(68.)
                .spacing(vec2(12., 6.))
                .show(ui, |ui| {
                    for s in ["Punkt", "Rolle", "Δ Ost", "Δ Nord", "Lage", "Δ Höhe"] {
                        ui.label(bold(s, 13.));
                    }
                    ui.end_row();
                    for q in g.pairs.iter().skip(begin).take(40) {
                        let [e, n, h] = g.placement.relative(q);
                        ui.label(&q.name);
                        ui.label(
                            txt(if q.role == Role::Tie {
                                "Pass"
                            } else {
                                "Kontrolle"
                            })
                            .color(if q.role == Role::Tie {
                                SUB
                            } else {
                                TEAL
                            }),
                        );
                        for x in [e, n, e.hypot(n), h] {
                            ui.label(number(x, 2));
                        }
                        ui.end_row();
                    }
                });
        });
        ui.separator();
        notes(ui, g);
    }
    fn calc(&mut self, ui: &mut Ui) {
        let tr = self.draft.placement;
        ui.label(bold("Punkt in das andere System übertragen", 16.));
        ui.horizontal(|ui| {
            if ui
                .selectable_label(!self.reverse, "Lokal → Gitter")
                .clicked()
                && self.reverse
            {
                self.cursor = tr.inverse(self.cursor);
                self.reverse = false;
            }
            if ui
                .selectable_label(self.reverse, "Gitter → Lokal")
                .clicked()
                && !self.reverse
            {
                self.cursor = tr.map(self.cursor);
                self.reverse = true;
            }
        });
        let input = ["X rechts", "Y unten", "Z oben"];
        let grid = ["Ost", "Nord", "Höhe"];
        let (from, to) = if self.reverse {
            (grid, input)
        } else {
            (input, grid)
        };
        Grid::new("Koordinatenrechner")
            .num_columns(2)
            .spacing(vec2(18., 6.))
            .show(ui, |ui| {
                for (i, label) in from.iter().enumerate() {
                    ui.label(txt(*label));
                    edit(ui, &mut self.cursor[i], 5, 0.001, " m");
                    ui.end_row();
                }
            });
        if tr.validate().is_err() || !valid(self.cursor, if self.reverse { 1e8 } else { 1e7 }) {
            ui.colored_label(RED, "Bezug und Punkt prüfen.");
            return;
        }
        let q = if self.reverse {
            tr.inverse(self.cursor)
        } else {
            tr.map(self.cursor)
        };
        ui.add_space(10.);
        ui.label(bold("Ergebnis in Metern", 15.));
        for (i, label) in to.iter().enumerate() {
            ui.label(bold(format!("{label}   {}", number(q[i], 5)), 15.).color(TEAL));
        }
        if ui.button("Ergebnis kopieren").clicked() {
            ui.ctx().copy_text(q.map(|v| number(v, 6)).join(";"))
        }
        ui.label(txt(
            "Dieser Rechner verändert weder den Plan noch die Vermessung.",
        ));
    }
}
fn delta(ui: &mut Ui, a: &System, b: Option<&System>) {
    let label = |s: &System| {
        [
            s.crs.clone(),
            s.height.clone(),
            number(s.placement.map([0.; 3])[0], 3),
            number(s.placement.map([0.; 3])[1], 3),
            number(s.placement.map([0.; 3])[2], 3),
            format!("{}°", number(s.placement.angle, 6)),
            number(s.placement.scale, 9),
            s.convergence
                .map(|d| format!("{}°", number(d, 6)))
                .unwrap_or_else(|| "Unbekannt".into()),
            format!("{} Punkte", s.pairs.len()),
        ]
    };
    let after = label(a);
    let before = b.map(label);
    let w = ui.available_width();
    ui.horizontal(|ui| {
        ui.add_sized(
            vec2(122., 18.),
            Label::new(bold("Vermessung", 13.).color(SUB)),
        );
        for title in ["Bisher", "Nach Übernahme"] {
            ui.add_sized(
                vec2((w - 155.) * 0.5, 18.),
                Label::new(bold(title, 13.).color(SUB)),
            );
        }
    });
    for (i, s) in [
        "System",
        "Höhenbezug",
        "Nullpunkt E",
        "Nullpunkt N",
        "Nullpunkt H",
        "X ab Ost",
        "Faktor XY",
        "Nordabweichung",
        "Vermessung",
    ]
    .iter()
    .enumerate()
    {
        ui.horizontal(|ui| {
            ui.add_sized(vec2(122., 20.), Label::new(txt(*s)));
            let old = before.as_ref().map(|q| q[i].as_str()).unwrap_or("–");
            ui.add_sized(vec2((w - 155.) * 0.5, 20.), Label::new(txt(old)).wrap());
            ui.add_sized(
                vec2((w - 155.) * 0.5, 20.),
                Label::new(bold(&after[i], 13.).color(if old == after[i] { INK } else { TEAL }))
                    .wrap(),
            );
        });
    }
}
impl Editor {
    fn warning(&mut self, err: String) {
        self.note = err;
        self.bad = true
    }
    fn new(saved: Option<System>) -> Self {
        let draft = saved.clone().unwrap_or_default();
        let original = draft.csv();
        let example = draft.source == Source::Example;
        Self {
            open: true,
            saved,
            draft,
            rows: original.clone(),
            original,
            example,
            ..Default::default()
        }
    }
    fn body(&mut self, ui: &mut Ui, w: f32, h: f32) {
        let wide = w >= 915.;
        ui.horizontal_wrapped(|ui|{
            for(i,s)in ["Bezug","Punktliste","Abweichungen","Umrechnen"].into_iter().enumerate(){
                if ui.selectable_label(i==self.tab,bold(s,13.)).clicked(){
                    let result=if self.tab==1{self.sync()}else{Ok(())};
                    if let Err(e)=result{self.warning(e)}else{self.tab=i;self.note.clear();self.bad=false;}
                }
            }
            if ui.button("Beispiel").on_hover_text("Ersetzt die noch nicht übernommenen Eingaben durch eine synthetische Vermessung.").clicked(){self.load_sample()}
        });
        ui.separator();
        if self.tab == 0 && wide {
            ui.horizontal_top(|ui| {
                ui.set_max_height(h);
                let left = w - 380.;
                ui.allocate_ui_with_layout(vec2(left, h), Layout::top_down(Align::Min), |ui| {
                    ui.set_width(left);
                    ScrollArea::vertical()
                        .id_salt("Landesbezug")
                        .max_height(h)
                        .auto_shrink([false, false])
                        .show(ui, |ui| self.params(ui))
                });
                let (r, _) = ui.allocate_exact_size(vec2(1., h), Sense::hover());
                ui.painter().rect_filled(r, 0, EDGE);
                ui.allocate_ui_with_layout(vec2(350., h), Layout::top_down(Align::Min), |ui| {
                    ui.set_width(350.);
                    ScrollArea::vertical()
                        .id_salt("Nordrichtung")
                        .max_height(h)
                        .auto_shrink([false, false])
                        .show(ui, |ui| self.checker(ui))
                });
            });
        } else {
            ScrollArea::vertical()
                .id_salt(("Vermessung", self.tab))
                .max_height(h)
                .auto_shrink([false, false])
                .show(ui, |ui| match self.tab {
                    0 => {
                        self.params(ui);
                        ui.separator();
                        self.checker(ui)
                    }
                    1 => self.points(ui),
                    2 => self.differences(ui),
                    _ => self.calc(ui),
                });
        }
    }
    fn review(&mut self, ui: &mut Ui, h: f32) {
        ScrollArea::vertical().id_salt("Vermessung prüfen").max_height(h+40.).auto_shrink([false,false]).show(ui,|ui|{
            if self.removing{
                ui.label(bold("Vermessungsbezug aus dem Projekt entfernen",17.).color(RED));
                if let Some(s)=&self.saved{
                    ui.label(format!("{} · {} · {} Pass- und Kontrollpunkte",s.crs,s.height,s.pairs.len()));
                }
                ui.label(txt("Die lokalen Koordinaten bleiben erhalten. Künftige Ausgaben enthalten keinen Vermessungsbezug mehr. Die Originaldateien bleiben bestehen."));
            }else{
                ui.label(bold("Projektbezug prüfen",17.));
                ui.label(txt("Nullpunkt in der Reihenfolge Ost, Nord und Höhe in Metern. Lokale Geometrie, Maße und Höhen ändern sich nicht."));
                delta(ui,&self.draft,self.saved.as_ref());
                ui.separator();ui.label(txt(format!("Quelle   {}",self.draft.evidence)));
                notes(ui,&self.draft);
                if self.draft.source==Source::Example{ui.colored_label(TEAL,"Synthetisches Beispiel für eine Übung.");}
            }
        });
    }
}
impl Plan {
    pub(crate) fn open_coordinates(&mut self) {
        if self.proposal.is_some() || self.job.is_some() {
            self.note("Zuerst den Planungsauftrag abschließen.", false);
            return;
        }
        self.survey_frame = Editor::new(self.book.coordinates.clone())
    }
    pub(crate) fn coordinates_ui(&mut self, c: &Context) {
        let mut e = std::mem::take(&mut self.survey_frame);
        let mut close = false;
        let mut save = false;
        let modal = crate::bereich::show(c, eframe::egui::Id::new("Georeferenzierung"), |ui| {
                let w = crate::bereich::breite(c, 520.);
                let h = crate::bereich::hoehe(c, eframe::egui::Id::new("Georeferenzierung"), 224., 200.);
                ui.set_width(w);
                ui.set_max_height(h + 178.);
                ui.horizontal(|ui| {
                    ui.label(crate::bereich::titel(c, "Vermessung"));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if !e.reviewing {
                            if ui.button("Bericht sichern …").clicked() {
                                if let Err(m) = e.export() {
                                    e.warning(m)
                                }
                            }
                            if e.saved.is_some() && ui.button("Bezug entfernen").clicked() {
                                e.removing = true;
                                e.reviewing = true;
                                e.note.clear()
                            }
                        } else {
                            ui.label(txt("Grundstück   /   Höhen und Orientierung"));
                        }
                    });
                });
                ui.separator();
                if e.reviewing {
                    e.review(ui, h)
                } else {
                    e.body(ui, w, h)
                }
                ui.separator();
                let text = if e.note.is_empty() {
                    "Die Koordinaten bleiben lokal. Kein automatischer Wechsel des Bezugssystems."
                } else {
                    e.note.as_str()
                };
                ui.add(Label::new(txt(text).color(if e.bad { RED } else { SUB })).truncate())
                    .on_hover_text(text);
                ui.horizontal(|ui| {
                    if e.reviewing && button(ui, 104., "Zurück", false).clicked() {
                        e.reviewing = false;
                        e.removing = false;
                        e.note.clear();
                        e.bad = false;
                    }
                    if button(
                        ui,
                        121.,
                        if e.pending() {
                            "Verwerfen"
                        } else {
                            "Schließen"
                        },
                        false,
                    )
                    .clicked()
                    {
                        close = true;
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if e.reviewing {
                            if button(
                                ui,
                                193.,
                                if e.removing {
                                    "Bezug entfernen"
                                } else {
                                    "Bezug übernehmen"
                                },
                                true,
                            )
                            .clicked()
                            {
                                save = true
                            }
                        } else if ui
                            .add_enabled_ui(e.pending(), |ui| {
                                button(ui, 176., "Bezug prüfen", true)
                            })
                            .inner
                            .clicked()
                        {
                            match e.ready() {
                                Ok(()) => {
                                    e.reviewing = true;
                                    e.note.clear();
                                    e.bad = false
                                }
                                Err(err) => e.warning(err),
                            }
                        }
                    });
                });
            });
        if save {
            let target = if e.removing {
                None
            } else {
                Some(e.draft.clone())
            };
            match self.apply_coordinates(&e.saved, target) {
                Ok(()) => {
                    self.note(
                        if e.removing {
                            "Vermessungsbezug entfernt."
                        } else {
                            "Vermessungsbezug übernommen."
                        },
                        false,
                    );
                    close = true
                }
                Err(err) => e.warning(err),
            }
        }
        if !close && modal.should_close() {
            if e.reviewing {
                e.removing = false;
                e.reviewing = false
            } else if e.pending() {
                e.warning("Bitte erst prüfen oder verwerfen.".into())
            } else {
                close = true
            }
        }
        if !close {
            self.survey_frame = e
        }
    }
}
pub(crate) fn screen(p: &mut Plan, index: usize) {
    p.camera = Default::default();
    p.site = Default::default();
    p.open_coordinates();
    p.survey_frame.load_sample();
    p.survey_frame.tab = if index == 22 { 2 } else { 0 };
    p.survey_frame.reviewing = index == 23;
}
