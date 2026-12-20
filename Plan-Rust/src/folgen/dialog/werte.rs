use super::*;
fn line(ui: &mut Ui, title: &str, old: Option<String>, now: Option<String>) {
    let different = old != now && old.is_some();
    let w = ui.available_width();
    ui.horizontal(|ui| {
        ui.add_sized(
            vec2((w * 0.39).min(168.), 19.),
            Label::new(txt(title).size(13.).color(INK)).truncate(),
        )
        .on_hover_text(title);
        let text = match (old, now) {
            (Some(a), Some(b)) if a != b => format!("{a} → {b}"),
            (_, Some(b)) => b,
            (Some(a), None) => format!("{a} → entfällt"),
            _ => "–".into(),
        };
        ui.label(bold(text, 13.).color(if different { TEAL } else { INK }));
    });
}
fn value(ui: &mut Ui, r: &Pair, name: &str, f: impl Fn(&State) -> String) {
    line(ui, name, r.old().map(&f), r.current.as_ref().map(f))
}
fn location<'a>(ui: &mut Ui, r: &'a Pair, selected: &mut Option<u32>) {
    let s = r.shown();
    if let Some((_, g)) = &s.at.group {
        ui.label(txt(g));
    }
    value(ui, r, "Geschoss", |a| {
        format!("{} · {} m", a.at.name, n(a.at.z, 3))
    });
    value(ui, r, "Länge", |a| {
        format!("{} mm", mm(a.shape.wall.a.dist(a.shape.wall.b)))
    });
    value(ui, r, "Wandhöhe", |a| {
        format!("{} mm", mm(a.shape.wall.height))
    });
    value(ui, r, "Dicke", |a| format!("{} mm", mm(a.shape.wall.thick)));
    value(ui, r, "Achse A", |a| {
        format!("{} / {} m", n(a.shape.wall.a.x, 3), n(a.shape.wall.a.y, 3))
    });
    value(ui, r, "Achse B", |a| {
        format!("{} / {} m", n(a.shape.wall.b.x, 3), n(a.shape.wall.b.y, 3))
    });
    let mut keys = BTreeMap::<String, u32>::new();
    for a in [r.old(), r.current.as_ref()].into_iter().flatten() {
        for o in &a.shape.holes {
            keys.insert(o.key.clone(), o.item.id);
        }
    }
    if !keys.is_empty() {
        ui.separator();
        let k = keys
            .iter()
            .find(|(_, id)| **id == selected.unwrap_or(0))
            .or_else(|| keys.iter().next())
            .unwrap();
        let mut chosen = k.0.clone();
        ui.horizontal(|ui| {
            ui.label(bold("Öffnung", 15.));
            if keys.len() == 1 {
                ui.label(bold(format!("#{}", k.1), 15.).color(TEAL));
            } else {
                ComboBox::from_id_salt("Öffnungswahl")
                    .selected_text(format!("#{}", k.1))
                    .show_ui(ui, |ui| {
                        for (token, id) in &keys {
                            ui.selectable_value(&mut chosen, token.clone(), format!("#{id}"));
                        }
                    });
            }
        });
        *selected = keys.get(&chosen).copied();
        let find_opening = |a: &'a State| a.shape.holes.iter().find(|o| o.key == chosen);
        let x = r.old().and_then(&find_opening);
        let y = r.current.as_ref().and_then(find_opening);
        let mut row = |name: &str, f: fn(&Opening) -> f64| {
            line(
                ui,
                name,
                x.map(|o| format!("{} mm", mm(f(o)))),
                y.map(|o| format!("{} mm", mm(f(o)))),
            )
        };
        row("A bis links", |o| o.range[0]);
        row("A bis rechts", |o| o.range[1]);
        row("Breite", |o| o.item.a.dist(o.item.b));
        row("Höhe", |o| o.item.height);
        row("Brüstung", |o| o.item.sill);
        for (i, title) in [
            "Rahmenrücksprung",
            "Rahmentiefe",
            "Fuge",
            "Überdämmung",
            "Vorsprung",
        ]
        .into_iter()
        .enumerate()
        {
            let val = |o: &Opening| o.finish.map(|f| format!("{} mm", n(f[i] as f64, 1)));
            let (a, b) = (x.and_then(val), y.and_then(val));
            if a.is_some() || b.is_some() {
                line(ui, title, a, b);
            }
        }
    }
    ui.separator();
    ui.label(bold("Wandanschlüsse", 15.));
    for (i, t) in ["Anfang A", "Ende B"].into_iter().enumerate() {
        value(ui, r, t, |a| {
            let v = &a.at.adjoining[i];
            if v.is_empty() {
                "frei".into()
            } else {
                v.iter()
                    .map(|(id, _)| format!("#{id}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            }
        })
    }
    if r.change.joints {
        ui.label(bold("Gehrung oder Plattenrand geändert", 13.).color(TEAL));
    }
    if r.calculated && !r.change.net && r.old().is_some() {
        ui.label(txt(
            "Wandkörper neu berechnet. Die Nettofläche bleibt gleich.",
        ));
    }
    ui.label(txt(format!("Dauerhafter Bezug    {}", s.wall)));
}
fn volumes(ui: &mut Ui, r: &Pair) {
    value(ui, r, "Brutto", |a| format!("{} m²", n(a.gross, 4)));
    value(ui, r, "Öffnungen", |a| {
        format!("{} m²", n(a.deductions, 4))
    });
    value(ui, r, "Netto", |a| format!("{} m²", n(a.net, 4)));
    ui.label(txt("Bezugsfläche auf der Wandachse, ohne Übermessung. Die folgenden Schichten enthalten Anschlüsse und Laibungen."));
    ui.separator();
    let mut items = BTreeSet::new();
    for a in [r.current.as_ref(), r.old()].into_iter().flatten() {
        for item in &a.prices {
            if !items.insert(item.key.as_str()) {
                continue;
            }
            let old = r
                .old()
                .and_then(|s| s.prices.iter().find(|v| item.key == v.key));
            let today = r
                .current
                .as_ref()
                .and_then(|s| s.prices.iter().find(|v| item.key == v.key));
            ui.label(bold(
                if item.opening {
                    format!("{} #{}", item.label, item.id)
                } else {
                    format!("{}   ·   {} mm", item.label, n(item.mm, 1))
                },
                14.,
            ));
            let qty = |p: &Position| {
                if p.opening {
                    format!("{} m²", n(p.area, 4))
                } else {
                    format!("{} m³", n(p.volume, 5))
                }
            };
            line(
                ui,
                if item.opening {
                    "Öffnungsfläche"
                } else {
                    "Volumen"
                },
                old.map(qty),
                today.map(qty),
            );
            if old
                .into_iter()
                .chain(today)
                .any(|p| p.rate.unit.is_some() || p.rate.threshold > 0.)
            {
                let cost = |v: &Position| {
                    v.charge.map_or("Preis offen".into(), |x| {
                        format!("{} {}", n(x, 2), v.rate.currency)
                    })
                };
                let bill = |p: &Position| {
                    format!(
                        "{} {}",
                        n(p.billed, 4),
                        if p.opening { "Stk." } else { "m³" }
                    )
                };
                line(ui, "Abrechnung", old.map(bill), today.map(bill));
                line(ui, "Betrag", old.map(cost), today.map(cost));
                if let Some(q) = item.rate.unit {
                    ui.label(txt(format!(
                        "{} {}   ·   {}   ·   {}",
                        n(q, 2),
                        item.rate.currency,
                        item.rate.source,
                        item.rate.date
                    )));
                }
                if item.rate.threshold > 0. && !item.opening && !item.edge {
                    ui.label(txt(format!(
                        "Übermessung bis {} m²",
                        n(item.rate.threshold, 3)
                    )));
                }
            } else {
                ui.label(txt("Kein Einheitspreis hinterlegt."));
            }
            ui.separator();
        }
    }
    if !r.shown().shape.saved {
        ui.label(txt(
            "Entwurfsaufbau. Schichten vor der Ausgabe am Wanddetail bestätigen.",
        ));
    }
}
fn pages(ui: &mut Ui, r: &Pair, open: &mut Option<Drawing>) {
    let s = r.shown();
    ui.label(txt(
        "Planinhalt öffnen und prüfen. Archivierte Ausgaben bleiben unverändert.",
    ));
    if s.drawings.is_empty() {
        ui.label(bold("Keine zugeordneten Planinhalte", 15.));
    }
    for v in &s.drawings {
        ui.separator();
        ui.label(bold(
            format!("{}   ·   {}   ·   {}", v.nr, v.index, v.label),
            14.,
        ));
        let old = r
            .old()
            .and_then(|a| a.drawings.iter().find(|b| b.nr == v.nr && b.slot == v.slot));
        let msg = if r.current.is_none() {
            "Entfernte Wand. Planbezug prüfen."
        } else if !v.direct {
            "Sichtbarkeit im Schnitt oder in der Ansicht prüfen."
        } else if old.is_none() {
            "Noch ohne Vergleichsstand."
        } else if old != Some(v) {
            "Planinhalt oder Layout geändert."
        } else if r.change.documents {
            "Bauteil geändert. Planinhalt prüfen."
        } else {
            "Für diese Wand unverändert."
        };
        ui.label(txt(msg));
        if r.current.is_some()
            && ui
                .push_id((v.page, v.slot), |ui| {
                    ui.button("Planinhalt öffnen").clicked()
                })
                .inner
        {
            *open = Some(v.clone());
        }
    }
    if let Some(a) = r.old().filter(|_| r.current.is_some()) {
        for v in a
            .drawings
            .iter()
            .filter(|d| !s.drawings.iter().any(|q| q.nr == d.nr && q.slot == d.slot))
        {
            ui.label(txt(format!(
                "Früher    {}   ·   {}   ·   Bezug entfällt",
                v.nr, v.label
            )));
        }
    }
    ui.separator();
    ui.label(bold("Ausgaben und Berechnungen", 14.));
    if r.calculated || r.current.is_none() {
        ui.label(txt("Wandgeometrie, Mengenblatt und IFC bei der nächsten Ausgabe aus dem neuen Stand erzeugen. Projektweite Analysen separat prüfen."));
    } else if r.repriced {
        ui.label(txt("Kostenauszug aktualisieren. Geometrie unverändert."));
    } else {
        ui.label(txt("Mengen aus dem bestätigten Wandstand."));
    }
}
pub(super) fn detail(
    ui: &mut Ui,
    r: &Pair,
    tab: &mut u8,
    selected: &mut Option<u32>,
    open: &mut Option<Drawing>,
) {
    ui.horizontal(|ui| {
        for (i, t) in ["Lage", "Mengen & Kosten", "Planbezüge"]
            .into_iter()
            .enumerate()
        {
            ui.selectable_value(tab, i as u8, t);
        }
    });
    let h = ui.available_height();
    ScrollArea::vertical()
        .id_salt(("Wandprüfung", r.key.as_str(), *tab))
        .max_height(h)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_width((ui.available_width() - 10.).max(60.));
            ui.label(
                bold(
                    format!("Wand #{}    ·    {}", r.shown().id(), r.title()),
                    16.,
                )
                .color(if r.dirty() { TEAL } else { INK }),
            );
            match *tab {
                0 => location(ui, r, selected),
                1 => volumes(ui, r),
                _ => pages(ui, r, open),
            }
        });
}
