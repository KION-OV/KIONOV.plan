use super::*;
use crate::app::{bold, TEAL};
use eframe::egui::{ComboBox, DragValue, Slider, Ui};
use std::ops::RangeInclusive;

impl Form {
    pub(super) fn controls(
        self,
    ) -> (
        &'static str,
        RangeInclusive<u8>,
        &'static str,
        RangeInclusive<u16>,
    ) {
        match self {
            Case | WallUnit => ("", 1..=12, "Sockel", 2..=32),
            Lounge | Daybed => ("Polster", 1..=8, "Füße", 5..=42),
            Chaise => ("Sitzplätze", 2..=8, "Füße", 5..=34),
            Island => ("Sitzplätze", 3..=8, "Füße", 5..=34),
            SlatChair | Shell => ("Rückenstäbe", 1..=12, "Sitzhöhe", 35..=76),
            Stool => ("Beine", 3..=6, "Sitzstärke", 5..=87),
            CoffeeTable | Oval => ("Beine", 3..=6, "Plattenstärke", 3..=22),
            Pedestal => ("Säulen", 1..=4, "Plattenstärke", 3..=22),
            Trestle => ("Wangen", 2..=5, "Plattenstärke", 3..=22),
            Group | Banquette => ("Stühle je Reihe", 1..=8, "Tischhöhe", 60..=92),
            Office => ("Arbeitsplätze", 1..=6, "Tischhöhe", 60..=92),
            ReturnDesk => ("Schubladen", 1..=8, "Tischhöhe", 60..=92),
            Study => ("Aufsatzfächer", 1..=8, "Tischhöhe", 35..=70),
            Upholstered | Timber => ("Kopfsegmente", 1..=12, "Bodenfreiheit", 5..=40),
            Bunk => ("Sprossen", 3..=10, "Bodenfreiheit", 5..=26),
            SlatBench => ("Latten", 2..=12, "Sitzstärke", 5..=38),
            CushionBench => ("Polster", 1..=8, "Sitzstärke", 5..=52),
            Hall => ("Haken", 1..=12, "Sitzhöhe", 14..=40),
        }
    }
}

fn column(ui: &mut Ui, a: &mut Asset, selected: &mut usize, opened: &mut bool, mm: [f64; 3]) {
    ui.horizontal_wrapped(|ui| {
        ui.label(bold("Spalte", 13.));
        for i in 0..a.bays.len() {
            if ui
                .selectable_label(*selected == i, (i + 1).to_string())
                .clicked()
            {
                *selected = i;
            }
        }
        if ui
            .add_enabled(a.bays.len() < 10, eframe::egui::Button::new("+"))
            .on_hover_text("Spalte duplizieren")
            .clicked()
        {
            *selected = BayLayout::KopieRechts.apply(a, *selected).unwrap();
        }
        if ui
            .add_enabled(a.bays.len() > 1, eframe::egui::Button::new("−"))
            .on_hover_text("Spalte entfernen")
            .clicked()
        {
            *selected = BayLayout::Entfernen.apply(a, *selected).unwrap();
        }
        ui.menu_button("…", |ui| {
            for (label, op) in [
                ("Spalte spiegeln", BayLayout::Spiegeln),
                ("Ganzen Schrank spiegeln", BayLayout::SchrankSpiegeln),
                ("Spiegelkopie links", BayLayout::SpiegelLinks),
                ("Spiegelkopie rechts", BayLayout::SpiegelRechts),
                ("Kopie links", BayLayout::KopieLinks),
                ("Kopie rechts", BayLayout::KopieRechts),
                ("Leere Spalte links", BayLayout::LeerLinks),
                ("Leere Spalte rechts", BayLayout::LeerRechts),
            ] {
                if ui
                    .add_enabled(
                        op.allowed(*selected, a.bays.len()),
                        eframe::egui::Button::new(label),
                    )
                    .clicked()
                {
                    *selected = op.apply(a, *selected).unwrap();
                    ui.close_menu();
                }
            }
        })
        .response
        .on_hover_text("Spiegeln und Spalten einfügen");
    });
    let count = a.bays.len();
    let (w, d, h) = (mm[0], mm[1], mm[2]);
    let (_, t, low, high) = a.inside(w, d, h);
    if count > 1 || a.bays[*selected].fixed_mm.is_some() {
        let current = a.widths(w, t).ok().map(|widths| widths[*selected]);
        let compact = ui.available_width() < 315.;
        ui.horizontal_wrapped(|ui| {
            let bay = &mut a.bays[*selected];
            let mut fixed = bay.fixed_mm.is_some();
            if ui
                .checkbox(&mut fixed, "Fest")
                .on_hover_text(
                    "Lichte Breite in ganzen mm fixieren. Beim Lösen gilt der vorige Anteil.",
                )
                .changed()
            {
                bay.fixed_mm = fixed.then(|| current.unwrap_or(50.).round() as u16);
            }
            if let Some(mm) = &mut bay.fixed_mm {
                ui.add(DragValue::new(mm).range(50..=12000).suffix(" mm"));
                ui.label("licht");
            } else {
                ui.add(
                    DragValue::new(&mut bay.weight)
                        .range(20..=400)
                        .prefix("Anteil "),
                )
                .on_hover_text("Anteil am freien Platz zwischen den festen Spalten");
                if let Some(width) = current {
                    let unit = if compact { "mm" } else { "mm licht" };
                    ui.label(format!("{width:.1} {unit}").replace('.', ","))
                        .on_hover_text("Lichte Breite zwischen den Platten");
                }
            }
            for (s, k) in [("←", -1), ("→", 1)] {
                let target = *selected as i32 + k;
                let button = eframe::egui::Button::new(s);
                if ui
                    .add_enabled(
                        (0..count as i32).contains(&target),
                        if compact { button.small() } else { button },
                    )
                    .on_hover_text("Spalte verschieben")
                    .clicked()
                {
                    let op = if k < 0 {
                        BayLayout::NachLinks
                    } else {
                        BayLayout::NachRechts
                    };
                    *selected = op.apply(a, *selected).unwrap();
                }
            }
        });
    }
    let b = &mut a.bays[*selected];
    ui.horizontal_wrapped(|ui| {
        let old = b.front;
        let n = b.rows();
        ComboBox::from_id_salt("front")
            .width(134.)
            .selected_text(old.title())
            .show_ui(ui, |ui| {
                for front in [
                    Front::Open,
                    Front::Left,
                    Front::Right,
                    Front::Drawers,
                    Front::Rail,
                ] {
                    let loses_rows = (front == Front::Drawers) != (old == Front::Drawers)
                        && (!b.drawers.is_empty() || !b.setbacks.is_empty());
                    ui.add_enabled_ui(!loses_rows, |ui| {
                        ui.selectable_value(&mut b.front, front, front.title());
                    })
                    .response
                    .on_disabled_hover_text("Zuerst eigene Werte der Einzelteile zurücksetzen");
                }
            });
        if b.front != old {
            // Beim Anschlagwechsel bleiben alle Fachhöhen erhalten.
            if b.front == Front::Drawers || old == Front::Drawers {
                b.stack = None;
                b.divide(n);
            }
            *opened = b.doors() || b.front == Front::Drawers;
        }
        if b.doors() || b.front == Front::Drawers || b.stack.is_some() {
            ui.toggle_value(opened, "Geöffnet");
        }
    });
    let drawers = b.front == Front::Drawers;
    if b.doors() {
        ui.add(
            Slider::new(&mut b.angle, 10..=90)
                .suffix("°")
                .text("Öffnungswinkel"),
        );
    }
    let ((lo, hi), block) = b.zones(low, high, t);
    let mut n = b.rows();
    ui.horizontal_wrapped(|ui| {
        ui.label(if drawers { "Schubladen" } else { "Regalböden" });
        let min = (usize::from(drawers) + b.stops.iter().filter(|s| s.pinned()).count())
            .max(b.min_rows(drawers));
        if ui
            .add(DragValue::new(&mut n).range(min..=12))
            .on_hover_text("Feste Höhen bleiben erhalten")
            .changed()
        {
            Stop::resize(&mut b.stops, n - usize::from(drawers), hi - lo);
            *opened = b.doors();
        }
        if ui
            .small_button("Gleich verteilen")
            .on_hover_text("Alle Höhen dieser Teilung auf relativ setzen")
            .clicked()
        {
            b.divide(n);
            *opened = b.doors();
        }
    });
    if !drawers {
        let mut mixed = b.stack.is_some();
        if ui
            .add_enabled(
                b.drawers.is_empty(),
                eframe::egui::Checkbox::new(&mut mixed, "Schubladenblock"),
            )
            .on_disabled_hover_text("Zuerst individuelle Schubladen zurücksetzen")
            .changed()
        {
            b.stack = mixed.then(|| Stack {
                above: false,
                percent: 35,
                stops: vec![Stop::Ratio(500)],
            });
        }
        let min_rows = b.min_rows(true);
        if let Some(stack) = &mut b.stack {
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut stack.above, false, "Unten");
                ui.selectable_value(&mut stack.above, true, "Oben");
                let mut n = stack.stops.len() + 1;
                let min = (1 + stack.stops.iter().filter(|s| s.pinned()).count()).max(min_rows);
                if ui.add(DragValue::new(&mut n).range(min..=12)).changed() {
                    if let Some((lo, hi)) = block {
                        Stop::resize(&mut stack.stops, n - 1, hi - lo);
                    }
                }
                ui.label("Schubladen");
                if ui
                    .small_button("Gleich verteilen")
                    .on_hover_text("Fugen auf relativ setzen")
                    .clicked()
                {
                    stack.stops = Bay::new(Front::Drawers, n).stops;
                }
            });
            ui.add(
                Slider::new(&mut stack.percent, 10..=80)
                    .suffix(" %")
                    .text("Blockhöhe"),
            );
        }
    }
    if b.counts() != (0, 0) {
        ui.push_id(("Teile", *selected), |ui| {
            let count = b.drawers.len() + b.setbacks.len();
            let label = if count == 0 {
                "Einzelteile".into()
            } else {
                format!("Einzelteile · {count} angepasst")
            };
            eframe::egui::CollapsingHeader::new(label)
                .id_salt("Aufteilung")
                .show(ui, |ui| {
                    einzelteile::panel(
                        ui,
                        b,
                        d,
                        a.boards.shelf_depth(d, t),
                        opened,
                        reihen::Space {
                            t,
                            low,
                            high,
                            shelf: a.boards.shelf(t),
                        },
                    );
                });
        });
    }
    if drawers || b.stack.is_some() {
        let travel = d * f64::from(b.pull) / 100.;
        ui.add_enabled(
            b.adjustable_travel(),
            Slider::new(&mut b.pull, 10..=90)
                .suffix(" %")
                .text("Auszugsweg"),
        )
        .on_hover_text(format!("{travel:.0} mm · Anteil der Korpustiefe"));
    }
    if b.doors() || drawers || b.stack.is_some() {
        ui.add(
            Slider::new(&mut b.handle, 5..=95)
                .suffix(" %")
                .text("Griffhöhe"),
        );
        ui.horizontal_wrapped(|ui| {
            let mut selected = b.grip.unwrap_or(Grip::Auto);
            ComboBox::from_id_salt("Griffform")
                .width(112.)
                .selected_text(selected.label(false))
                .show_ui(ui, |ui| {
                    for kind in [Grip::Auto, Grip::Waagrecht, Grip::Senkrecht, Grip::Knopf] {
                        ui.selectable_value(&mut selected, kind, kind.label(false));
                    }
                })
                .response
                .on_hover_text("Griffform für die Fronten dieser Spalte");
            b.grip = (selected != Grip::Auto).then_some(selected);
            let mut custom = b.grip_x.is_some();
            if ui.checkbox(&mut custom, "Griff versetzen").changed() {
                b.grip_x = custom.then_some(50);
            }
        });
        if let Some(x) = &mut b.grip_x {
            ui.add(Slider::new(x, 5..=95).suffix(" %").text("Von links"))
                .on_hover_text("Position im freien Bereich der Front, von vorne betrachtet");
        }
    }
    let ((lo, hi), block) = b.zones(low, high, t);
    if let (Some(stack), Some((start, end))) = (&mut b.stack, block) {
        positions(ui, &mut stack.stops, end - start, "Fugen im Block", t, true);
    }
    if positions(
        ui,
        &mut b.stops,
        hi - lo,
        if drawers { "Fugen" } else { "Bodenachsen" },
        a.boards.shelf(t),
        drawers,
    ) && b.doors()
    {
        *opened = true;
    }
}
fn positions(
    ui: &mut Ui,
    stops: &mut [Stop],
    height: f64,
    title: &str,
    t: f64,
    drawers: bool,
) -> bool {
    let mut changed = false;
    if !stops.is_empty() {
        ui.label(bold(format!("{title} · {height:.0} mm"), 12.).color(TEAL));
        ui.push_id(title, |ui| {
            for (i, s) in stops.iter_mut().enumerate() {
                let old = *s;
                let z = s.z(height);
                let mode = match s {
                    Stop::Ratio(_) => 0,
                    Stop::Bottom { .. } => 1,
                    Stop::Top { .. } => 2,
                };
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!("{}", i + 1));
                    for (n, label, tip) in [
                        (0, "Relativ", "Position wächst mit der Höhe"),
                        (1, "Unten", "Fester Abstand zur Unterkante"),
                        (2, "Oben", "Fester Abstand zur Oberkante"),
                    ] {
                        if ui
                            .selectable_label(mode == n, label)
                            .on_hover_text(tip)
                            .clicked()
                            && n != mode
                        {
                            *s = match n {
                                1 => Stop::Bottom {
                                    mm: z.round() as u16,
                                },
                                2 => Stop::Top {
                                    top_mm: (height - z).round() as u16,
                                },
                                _ => {
                                    Stop::Ratio((1000. * z / height).round().clamp(1., 999.) as u16)
                                }
                            };
                        }
                    }
                    match s {
                        Stop::Ratio(v) => {
                            let mut pc = f64::from(*v) / 10.;
                            if ui
                                .add(
                                    DragValue::new(&mut pc)
                                        .speed(0.1)
                                        .range(0.1..=99.9)
                                        .fixed_decimals(1)
                                        .suffix(" %"),
                                )
                                .on_hover_text(format!("{z:.1} mm ab Unterkante"))
                                .changed()
                            {
                                *v = (10. * pc).round() as u16;
                            }
                        }
                        Stop::Bottom { mm: v } | Stop::Top { top_mm: v } => {
                            ui.add(DragValue::new(v).range(1..=12000).suffix(" mm"));
                        }
                    }
                });
                changed |= *s != old;
            }
        });
        if !Stop::valid(stops, height, t, drawers) {
            let min = Stop::minimum(height, t, drawers).ceil();
            ui.colored_label(
                crate::app::RED,
                format!("Reihenfolge prüfen · Abstand mindestens {min:.0} mm"),
            );
        }
    }
    changed
}

pub(super) fn edit(ui: &mut Ui, f: &mut Piece, selected: &mut usize, opened: &mut bool) {
    let a = f.asset.as_mut().unwrap();
    let form = a.spec().unwrap().form;
    ui.spacing_mut().slider_width = (ui.available_width() - 156.).clamp(80., 225.);
    ui.horizontal_wrapped(|ui| {
        for (i, key) in ["B", "T", "H"].iter().enumerate() {
            let mut mm = f.size[i] * 1000.;
            if ui
                .add(
                    DragValue::new(&mut mm)
                        .range(100.0..=12000.)
                        .fixed_decimals(0)
                        .prefix(format!("{key} ")),
                )
                .changed()
            {
                f.size[i] = mm / 1000.;
            }
        }
        ui.label("mm");
    });
    let (label, counts, level, heights) = form.controls();
    if a.bays.is_empty() {
        ui.add(Slider::new(&mut a.count, counts).text(label));
        let side = match form {
            Chaise => "Liegefläche",
            Bunk => "Leiter",
            ReturnDesk => "Container",
            Daybed => "Kopfpolster",
            Banquette => "Bank",
            _ => "",
        };
        if !side.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.label(side);
                ui.selectable_value(
                    &mut a.reverse,
                    false,
                    if form == Banquette { "Hinten" } else { "Links" },
                );
                ui.selectable_value(
                    &mut a.reverse,
                    true,
                    if form == Banquette { "Vorne" } else { "Rechts" },
                );
            });
        }
    } else {
        column(ui, a, selected, opened, f.size.map(|v| v * 1000.));
    }
    ui.add(Slider::new(&mut a.lift, heights).suffix(" %").text(level))
        .on_hover_text(format!(
            "{:.0} mm der Gesamthöhe",
            f.size[2] * 10. * f64::from(a.lift)
        ));
    ui.separator();
    for (i, (mat, label)) in [
        (&mut f.finish, "Fläche"),
        (&mut a.frame, "Konstruktion"),
        (&mut a.accent, "Akzent"),
    ]
    .into_iter()
    .enumerate()
    {
        if i == 2
            && (matches!(
                form,
                SlatChair | Shell | Stool | Oval | Pedestal | Trestle | SlatBench | CushionBench
            ) || (form == Lounge && a.count == 1)
                || (!a.bays.is_empty()
                    && a.bays
                        .iter()
                        .all(|b| b.front == Front::Open && b.stack.is_none())))
        {
            continue;
        }
        ui.horizontal_wrapped(|ui| {
            let [r, g, b] = mat.data().1;
            let (rect, _) =
                ui.allocate_exact_size(eframe::egui::vec2(16., 16.), eframe::egui::Sense::hover());
            ui.painter()
                .circle_filled(rect.center(), 8., Color32::from_rgb(r, g, b));
            ComboBox::from_id_salt(i)
                .width(122.)
                .selected_text(mat.data().0)
                .show_ui(ui, |ui| {
                    for &option in Finish::ALL {
                        ui.selectable_value(mat, option, option.data().0);
                    }
                });
            ui.label(label);
        });
    }
}
