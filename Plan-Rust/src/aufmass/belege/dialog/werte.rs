use super::*;
fn color(s: State) -> Color32 {
    match s {
        State::Measured | State::Confirmed => TEAL,
        State::Agent => Color32::from_rgb(90, 72, 157),
        State::Open => Color32::from_rgb(144, 80, 10),
        State::Derived => INK,
    }
}
impl Editor {
    pub(super) fn table(&mut self, ui: &mut Ui, p: &Plan, h: f32) {
        let wide = ui.available_width() > 522.;
        ui.add_enabled_ui(!self.pending(), |ui| {
            let w = (ui.available_width() - 12.).max(330.);
            let widths = if wide {
                [w * 0.24, w * 0.19, w * 0.235, w * 0.335]
            } else {
                [w * 0.31, w * 0.25, 0., w * 0.44]
            };
            let start = |i: usize| 6. + widths[..i].iter().sum::<f32>();
            let (r, _) = ui.allocate_exact_size(vec2(w, 18.), Sense::hover());
            for (i, name) in ["Eigenschaft", "Plan", "Angabe", "Herkunft"]
                .iter()
                .enumerate()
            {
                if widths[i] > 0. {
                    ui.painter().text(
                        r.left_center() + vec2(start(i), 0.),
                        Align2::LEFT_CENTER,
                        *name,
                        crate::app::sem(12.),
                        SUB,
                    );
                }
            }
            ui.spacing_mut().item_spacing.y = 0.;
            ScrollArea::vertical()
                .id_salt(("Quellenliste", self.id))
                .max_height(h - 24.)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for (k, b) in self.data.iter().enumerate() {
                        let r = Reading::new(b, p.book.sources.latest(b));
                        let active = self.focus == k;
                        let (rect, response) = ui.allocate_exact_size(vec2(w, 30.), Sense::click());
                        if response.clicked() {
                            self.focus = k;
                            self.detail = true;
                            self.note.clear();
                            self.log = false
                        }
                        if !ui.is_rect_visible(rect) {
                            continue;
                        }
                        let painter = ui.painter();
                        let bg = if active {
                            SOFT
                        } else if response.hovered() || response.has_focus() {
                            Color32::from_rgb(241, 246, 250)
                        } else {
                            Color32::WHITE
                        };
                        painter.rect_filled(rect, 3., bg);
                        if active || response.has_focus() {
                            painter.rect_filled(
                                Rect::from_min_size(rect.min, vec2(3., rect.height())),
                                2.,
                                TEAL,
                            );
                        }
                        let tag = if r.stale {
                            "Stand prüfen"
                        } else {
                            r.state.label()
                        };
                        let tag_ink = color(if r.stale { State::Open } else { r.state });
                        let text = [
                            b.name().to_owned(),
                            b.value.show(),
                            r.source.clone(),
                            tag.to_owned(),
                        ];
                        let line = format!(
                            "{} · {} · {}\n{}\n{}",
                            text[0], text[1], text[3], text[2], r.warning
                        );
                        response.widget_info(|| {
                            WidgetInfo::selected(WidgetType::Button, true, active, &line)
                        });
                        response.on_hover_text(line);
                        for (idx, t) in text.iter().enumerate() {
                            if widths[idx] <= 0. {
                                continue;
                            }
                            let r = Rect::from_min_size(
                                rect.min + vec2(start(idx), 0.),
                                vec2(widths[idx] - 6., rect.height()),
                            );
                            let mut font = if active || idx == 0 {
                                crate::app::sem(12.5)
                            } else {
                                FontId::proportional(12.5)
                            };
                            let ink = if idx == 3 { tag_ink } else { INK };
                            let size = painter
                                .layout_no_wrap(t.clone(), font.clone(), ink)
                                .size()
                                .x;
                            if size > r.width() {
                                font.size = (font.size * r.width() / size).max(10.);
                            }
                            painter
                                .with_clip_rect(r.intersect(painter.clip_rect()))
                                .text(r.left_center(), Align2::LEFT_CENTER, t, font, ink);
                        }
                    }
                });
        });
    }
    pub(super) fn inspect(&mut self, ui: &mut Ui, p: &Plan) {
        let q = self.current();
        let r = Reading::new(q, p.book.sources.latest(q));
        ui.label(bold(r.state.label(), 14.).color(color(r.state)));
        if !r.warning.is_empty() {
            ui.label(txt(&r.warning).size(13.).color(RED));
        }
        ui.add_space(5.);
        ui.label(txt(r.info()).size(13.).color(INK));
        if let Some(t) = vorschlag::proposed(q, p) {
            ui.separator();
            ui.label(bold(t, 13.).color(color(State::Agent)));
        }
        ui.separator();
        fine(ui, format!("Dauerhafter Bezug   {}", q.subject.key));
        let [a, b, x, y, z] = q.location.map(|v| decimal(v as f64 / 1e6, 4));
        fine(
            ui,
            format!("Projektachsen in m\nA   {a} / {b}      B   {x} / {y}\nUnterkante   {z} m"),
        );
        if q.field == Property::Net && q.subject.kind == Kind::Wall {
            fine(ui,"Achsfläche abzüglich der Öffnungen. Materialmengen enthalten zusätzlich die Anschlussgeometrie.");
        }
    }
    pub(super) fn history(&mut self, ui: &mut Ui, p: &Plan) {
        let basis = self.current();
        let rows = p.book.sources.lineage(basis);
        if rows.is_empty() {
            fine(
                ui,
                "Keine manuell oder im Detailauftrag ergänzten Belege zu diesem Wert.",
            )
        }
        for x in rows {
            ui.label(bold(
                format!("Beleg {}   ·   {}", x.seq, x.action.label()),
                13.,
            ));
            if &x.basis != basis {
                ui.label(txt("Früherer Stand").color(RED));
            }
            ui.label(txt(&x.note).size(13.).color(INK));
            ui.label(txt(x.action.description(&x.basis)).size(13.).color(INK));
            fine(
                ui,
                format!("Planwert bei der Prüfung   {}", x.basis.value.show()),
            );
            if let Some(o) = &x.basis.observation {
                fine(
                    ui,
                    format!(
                        "{} · {} ± {} mm · {}",
                        o.id,
                        decimal(o.measured_mm, 3),
                        decimal(o.sigma_mm, 3),
                        o.evidence
                    ),
                )
            }
            ui.collapsing(format!("Prüfsumme Beleg {}", x.seq), |ui| {
                fine(ui, &x.digest)
            });
            ui.separator();
        }
        if let Some(o) = &basis.observation {
            fine(
                ui,
                format!(
                    "Feldbuch heute   {} · {} ± {} mm\n{}",
                    o.id,
                    decimal(o.measured_mm, 3),
                    decimal(o.sigma_mm, 3),
                    o.evidence
                ),
            );
        }
    }
}
pub(super) fn edit(ui: &mut Ui, e: &mut Edit) {
    let mutable = Edit::eligible(&e.basis);
    let measure = e.basis.field.allows_distance();
    let reject = e.previous.is_some() || e.basis.observation.is_some();
    let prior = e.mode;
    ComboBox::from_id_salt(("Aktion", e.basis.subject.id))
        .width(ui.available_width().min(300.))
        .selected_text(e.mode.title())
        .show_ui(ui, |ui| {
            for m in [
                Mode::Observe,
                Mode::Change,
                Mode::Confirm,
                Mode::Assume,
                Mode::Reject,
            ] {
                if m == Mode::Change && !mutable
                    || m == Mode::Observe && !measure
                    || m == Mode::Reject && !reject
                {
                    continue;
                }
                ui.selectable_value(&mut e.mode, m, m.title());
            }
        });
    if prior != e.mode {
        // Ein Widerruf erfordert einen Grund, eine Bestätigung einen Beleg.
        e.note.clear()
    }
    if e.distance() {
        ui.horizontal(|ui| {
            for m in [Gauge::Laser, Gauge::Tape] {
                ui.selectable_value(&mut e.instrument, m, m.label());
            }
        });
        ui.columns(2, |cols| {
            fine(&mut cols[0], "Messwert in mm");
            numeric(&mut cols[0], &mut e.mm);
            fine(&mut cols[1], "Unsicherheit ± mm");
            numeric(&mut cols[1], &mut e.uncertainty);
        });
    }
    ui.add_space(5.);
    ui.label(bold(
        match e.mode {
            Mode::Assume => "Was ist noch ungeklärt?",
            Mode::Reject => "Grund für die Zurückweisung",
            _ => "Quelle oder Protokoll",
        },
        13.,
    ));
    ui.add(
        TextEdit::multiline(&mut e.note)
            .char_limit(400)
            .desired_width(f32::INFINITY)
            .desired_rows(2)
            .hint_text("z. B. Raum 03 · Maßblatt 2 · Strecke A–B"),
    );
    e.note = e.note.replace(['\n', '\r'], " ");
    let text=match e.mode{
        Mode::Assume=>"Planwert bleibt ungeklärt. Keine Messung oder Bestätigung.",
        Mode::Reject=>"Zurückgewiesen wird nur die Aussage zu dieser Eigenschaft. Ursprüngliches Feldbuch, Geometrie und frühere Belege bleiben erhalten.",
        Mode::Observe=>"Zusätzlicher Messbeleg. Der Plan und das ursprüngliche Feldbuch bleiben erhalten.",
        Mode::Confirm=>"Bestätigt den heutigen Planwert mit diesem Beleg. Eine Freigabe zur Fertigung braucht die Kontrolle vor Ort.",
        Mode::Change if e.basis.field==Property::Length=>"A bleibt fest. B bewegt sich entlang der Achse. Verbundene Anschlüsse in der Vorschau prüfen.",
        Mode::Change=>"Nur das gewählte Bauteilmaß und abhängige Geometrie werden geändert.",
    };
    fine(ui, text);
}
fn numeric(ui: &mut Ui, n: &mut f64) {
    ui.add_sized(
        [ui.available_width(), 27.],
        DragValue::new(n)
            .speed(0.1)
            .max_decimals(3)
            .custom_formatter(|n, _| decimal(n, 3))
            .custom_parser(|s| {
                s.trim()
                    .replace(',', ".")
                    .parse::<f64>()
                    .ok()
                    .filter(|v| v.is_finite())
            }),
    );
}
pub(super) fn review(ui: &mut Ui, q: &Preview) {
    ui.label(bold(q.entry.action.label(), 14.).color(TEAL));
    ui.label(txt(&q.entry.note).size(13.).color(INK));
    ui.label(
        txt(q.entry.action.description(&q.entry.basis))
            .size(13.)
            .color(INK),
    );
    ui.separator();
    if q.changes.is_empty() {
        ui.label(bold("Geometrie unverändert", 14.));
    } else {
        ui.label(bold(
            format!("Betroffene Bauteile   {}", q.changes.len()),
            14.,
        ));
        for change in &q.changes {
            ui.label(txt(change.description()).size(13.).color(INK));
            ui.add_space(4.);
        }
    }
    if q.entry.basis.observation.is_some() {
        fine(ui, "Das ursprüngliche Maß im Feldbuch bleibt erhalten.");
        if matches!(
            q.entry.action,
            verlauf::Evidence::Adopt { .. } | verlauf::Evidence::Reject
        ) {
            ui.label(bold("Diese Strecke zählt danach nicht mehr als unabhängige Kontrolle. Für die erneute Prüfung einen eigenen Beleg aufnehmen.",13.).color(RED));
        }
    }
}
