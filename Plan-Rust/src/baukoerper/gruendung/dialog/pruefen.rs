use super::*;
fn delta(ui: &mut Ui, a: &str, b: &str, t: &str) {
    if a == b {
        return;
    }
    ui.horizontal_wrapped(|ui| {
        ui.label(txt(t).color(SUB).size(13.));
        ui.label(txt(a).size(13.));
        ui.label(txt("→").color(SUB));
        ui.label(bold(b, 13.).color(TEAL));
    });
}
fn line(ui: &mut Ui, t: &str, b: impl Into<String>) {
    ui.horizontal_wrapped(|ui| {
        ui.label(txt(t).color(SUB).size(13.));
        ui.label(bold(b.into(), 13.));
    });
}
fn show_diffs(ui: &mut Ui, a: &Footing, b: &Footing, book: &Book) {
    delta(ui, &a.label, &b.label, "Name");
    let base = |q: &Footing| q.base.resolve(book).map(|d| d.title).unwrap_or_default();
    if a.base != b.base {
        delta(ui, &base(a), &base(b), "Bezug")
    }
    let host = |q: &Footing| {
        q.tie.as_ref().map_or_else(
            || "Frei".into(),
            |u| {
                format!(
                    "Wand #{} · {} / {} / {}",
                    u.number,
                    mm(u.start),
                    mm(u.end),
                    mm(u.side)
                )
            },
        )
    };
    delta(ui, &host(a), &host(b), "Anfang / Ende / quer");
    if a.a != b.a {
        delta(ui, &xy(a.a), &xy(b.a), "A")
    }
    if a.b != b.b {
        delta(ui, &xy(a.b), &xy(b.b), "B")
    }
    for (title, x, y) in [
        ("Breite", a.width, b.width),
        ("Höhe", a.depth, b.depth),
        ("Abstand unter Bezug", a.drop, b.drop),
    ] {
        delta(ui, &mm(x), &mm(y), title);
    }
    for s in &a.steps {
        if !b.steps.iter().any(|q| (q.at - s.at).abs() < EPS) {
            line(
                ui,
                &format!("Stufe bei {} entfernen", mm(s.at)),
                mm(s.depth),
            )
        }
    }
    for s in &b.steps {
        if let Some(old) = a.steps.iter().find(|q| (q.at - s.at).abs() < EPS) {
            delta(
                ui,
                &mm(old.depth),
                &mm(s.depth),
                &format!("Höhe ab {}", mm(s.at)),
            )
        } else {
            line(ui, &format!("Neue Stufe ab {}", mm(s.at)), mm(s.depth))
        }
    }
}
fn assigned(ui: &mut Ui, o: &Order) {
    hint(ui, o.by.as_deref().unwrap_or("Direkte Eingabe"));
    ui.label(txt(&o.task).size(13.));
    ui.add_space(3.);
    ui.label(bold("Maße aus dem Auftrag", 13.));
    hint(ui, o.explain());
}
fn overview(ui: &mut Ui, area: f64, plates: f64) {
    line(ui, "Fundamente", vol(area));
    line(ui, "Bodenplatten", vol(plates));
    line(ui, "Beton gesamt", vol(area + plates));
}
impl Pad {
    pub(super) fn check_list(&mut self, ui: &mut Ui, p: &Plan) {
        let Some(q) = &self.receipt else { return };
        title(ui, "Ins Projekt übernehmen");
        let delta_v = q.total - q.prior + q.new_plate;
        line(
            ui,
            "Volumenänderung im Modell",
            format!("{:+.4} m³", delta_v).replace('.', ","),
        );
        overview(ui, q.total, q.marked);
        hint(
            ui,
            "Zugeordnete Bestandsplatten zählen in der Bauteilliste bereits mit.",
        );
        if p.book.volumes.footings.section != q.draft.data.section {
            let key = |v: &Set| {
                v.section.map_or_else(
                    || "Automatisch".into(),
                    |[a, b]| format!("{} – {}", xy(a), xy(b)),
                )
            };
            delta(
                ui,
                &key(&p.book.volumes.footings),
                &key(&q.draft.data),
                "Schnitt A–A",
            );
        }
        let mut focus = None;
        for (t, z, content, new) in &q.plates {
            ui.separator();
            title(ui, t);
            line(
                ui,
                if *new {
                    "Neue Bodenplatte"
                } else {
                    "Vorhandene Platte zuordnen"
                },
                vol(*content),
            );
            line(ui, "Unterkante", height(*z));
        }
        for removed in &q.detached {
            ui.separator();
            line(ui, "Zuordnung lösen", removed.clone());
            hint(ui, "Die Platte bleibt erhalten.")
        }
        for f in &q.removed {
            ui.separator();
            ui.label(bold(format!("{} löschen", f.label), 14.).color(RED));
            line(ui, "Bisher", vol(f.volume()))
        }
        for row in &q.rows {
            let f = &row.item;
            ui.separator();
            let ix = self.draft.data.items.iter().position(|v| v.id == f.id);
            let mode = if row.previous.is_some() {
                "ändern"
            } else {
                "ergänzen"
            };
            if ui
                .selectable_label(
                    ix == self.selected,
                    bold(format!("{} · {}", f.label, mode), 14.),
                )
                .clicked()
            {
                focus = ix
            }
            if let Some(prev) = row.previous.as_ref() {
                show_diffs(ui, prev, f, &self.backing)
            } else {
                line(ui, "Bezug", row.parent.clone());
                if let Some(w) = &f.tie {
                    line(
                        ui,
                        &format!("Wand #{}", w.number),
                        format!("{} / {} / {}", mm(w.start), mm(w.end), mm(w.side)),
                    )
                }
                line(ui, "A / B", format!("{} / {}", xy(f.a), xy(f.b)));
                line(
                    ui,
                    "Länge × Breite",
                    format!("{} × {}", mm(f.length()), mm(f.width)),
                );
                line(ui, "Höhe", mm(f.depth));
                for s in &f.steps {
                    line(ui, &format!("Ab {}", mm(s.at)), mm(s.depth))
                }
            }
            line(
                ui,
                "Oberkante / tiefste Sohle",
                format!("{} / {}", height(row.z), height(row.bottom)),
            );
            line(
                ui,
                "Beton",
                format!("{}  ({:+.4} m³)", vol(row.volume), row.difference).replace('.', ","),
            );
            if let Some(o) = self.orders.iter().find(|q| q.after.id == f.id) {
                assigned(ui, o);
                if f != &o.after {
                    ui.label(bold("Manuell korrigiert", 13.));
                    show_diffs(ui, &o.after, f, &self.backing)
                }
            }
        }
        ui.separator();
        hint(ui,"Geometrie und Mengen prüfen. Vor der Ausführung sind Baugrund, Tragfähigkeit und Bewehrung fachlich zu bemessen.");
        if let Some(index) = focus {
            self.selected = Some(index);
            self.view = View::Long;
            self.previous = false;
            self.side = false
        }
    }
    pub(super) fn agent(&mut self, ui: &mut Ui, p: &mut Plan) {
        if self.remote.open() {
            let q = self.packet(p);
            if let Err(e) = self.remote.show(ui, &p.konto, q) {
                self.error = e;
                self.remote.cancel()
            }
            return;
        }
        if let Some(o) = &self.offer {
            title(ui, &o.after.label);
            assigned(ui, o);
            ui.separator();
            title(ui, "Vorgeschlagene Änderung");
            show_diffs(ui, &o.before, &o.after, &self.backing);
            delta(ui, &vol(o.before.volume()), &vol(o.after.volume()), "Beton");
            hint(ui,"Im Entwurf kannst du alle Werte korrigieren. Den gemeinsamen Modellstand prüfst du danach.");
            return;
        }
        if !self.locked() {
            self.selector(ui)
        }
        let Ok(current) = self.active().cloned() else {
            hint(
                ui,
                "Wähle im Grundriss das gewünschte Fundament oder zeichne es zuerst.",
            );
            if button(ui, 172., "Zum Zeichnen", false).clicked() {
                self.page = Page::Draw;
                self.view = View::Plan
            }
            return;
        };
        if let Some(j) = &self.job {
            title(ui, "Maßangaben zuordnen");
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(txt(format!(
                    "Lokales Modell · {} s",
                    j.begin.elapsed().as_secs()
                )));
            });
            hint(ui, "Der Plan bleibt während der Prüfung unverändert.");
            return;
        }
        title(ui, "Auftrag für das Fundament");
        hint(
            ui,
            format!(
                "{} × {} · Höhe {} · {} Stufen",
                mm(current.length()),
                mm(current.width),
                mm(current.depth),
                current.steps.len()
            ),
        );
        if ui
            .add_enabled(
                !self.voice,
                TextEdit::multiline(&mut self.task)
                    .desired_rows(5)
                    .desired_width(f32::INFINITY)
                    .hint_text(auftrag::EXAMPLE),
            )
            .changed()
        {
            self.clear()
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(!self.voice, Button::new("Beispiel"))
                .clicked()
            {
                self.task = auftrag::EXAMPLE.into();
                self.clear()
            }
            if ui
                .add_enabled(!self.voice, Button::new("Freier Text"))
                .clicked()
            {
                self.task = auftrag::LIVE.into();
                self.clear()
            }
            if ui
                .add_enabled(
                    !self.voice && p.dictation.is_none(),
                    Button::new(if self.voice {
                        "Hört zu …"
                    } else {
                        "Diktieren"
                    }),
                )
                .clicked()
            {
                p.dictate(ui.ctx());
                self.voice = p.dictation.is_some()
            }
        });
        ui.separator();
        hint(ui,"Die KI ordnet Zahlen aus dem Auftrag zu. Alle Maße brauchen eine Einheit. Die Gesamthöhe ab einer Station ersetzt die Höhe dort. Weitere vorhandene Stufen bleiben bestehen.");
        ui.add_enabled_ui(!self.voice, |ui| {
            if button(ui, 187., "Lokale KI beauftragen", true).clicked() {
                if let Err(e) = self.local(p, ui.ctx()) {
                    self.error = e
                }
            }
            if self.job.is_none() && button(ui, 206., "ChatGPT-Freigabe prüfen", false).clicked() {
                self.clear();
                if let Err(e) = self.packet(p).and_then(|d| self.remote.stage(&p.konto, d)) {
                    self.error = e
                }
            }
            if self.job.is_none() && button(ui, 155., "Direkt zuordnen", false).clicked() {
                if let Err(e) =
                    Order::direct(&self.task, current.clone()).and_then(|q| self.receive(q))
                {
                    self.error = e
                }
            }
        });
    }
}
