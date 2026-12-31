//! Positionsmarke im Stab und in den Verläufen. An Lastsprüngen bleiben
//! die beiden Seiten derselben Stelle einzeln anwählbar.
use super::*;

pub(super) fn id(m: &Modell, teil: &str) -> Id {
    Id::new(("Stabstelle", &m.pruefwert, teil))
}

pub(super) fn waehlen(ui: &mut Ui, v: &Verlauf, teil: &str, fall: usize, id: Id) -> Option<usize> {
    let ende = v.stationen.len().checked_sub(1)?;
    let mut ix = ui
        .data(|d| d.get_temp::<usize>(id))
        .unwrap_or(ende / 2)
        .min(ende);
    ui.horizontal_wrapped(|ui| {
        ui.label(bold(format!("{}  ·  {}", kennung(teil), FAELLE[fall]), 14.));
        if ui
            .add_enabled(ix > 0, Button::new("←"))
            .on_hover_text("Vorige Station")
            .clicked()
        {
            ix -= 1;
        }
        if ui
            .add_enabled(ix < ende, Button::new("→"))
            .on_hover_text("Nächste Station")
            .clicked()
        {
            ix += 1;
        }
        let s = &v.stationen[ix];
        let seite = if ix > 0 && v.stationen[ix - 1].x == s.x {
            " · rechts"
        } else if ix < ende && v.stationen[ix + 1].x == s.x {
            " · links"
        } else {
            ""
        };
        ui.label(bold(format!("x = {} m{seite}", zahl(s.x, 3)), 13.).color(TEAL));
        ui.label(txt(format!("L = {} m", zahl(v.laenge(), 3))));
    });
    ui.data_mut(|d| d.insert_temp(id, ix));
    Some(ix)
}

pub(super) fn markieren(
    ui: &mut Ui,
    antwort: &Response,
    innen: Rect,
    v: &Verlauf,
    id: Id,
    ix: usize,
    y: f32,
) {
    let lang = v.laenge().max(1e-6);
    let ort = |x: f64| innen.left() + (x / lang) as f32 * innen.width();
    let x = ort(v.stationen[ix].x);
    let p = ui.painter_at(antwort.rect);
    p.vline(x, innen.y_range(), Stroke::new(1.3f32, TEAL));
    p.circle(pos2(x, y), 4., WHITE, Stroke::new(2.0f32, TEAL));
    if antwort.clicked() || antwort.dragged() {
        if let Some(pos) = antwort.interact_pointer_pos() {
            if let Some((j, _)) = v.stationen.iter().enumerate().min_by(|(_, a), (_, b)| {
                (ort(a.x) - pos.x)
                    .abs()
                    .total_cmp(&(ort(b.x) - pos.x).abs())
            }) {
                ui.data_mut(|d| d.insert_temp(id, j));
                ui.ctx().request_repaint();
            }
        }
    }
}

pub(super) fn stab(ui: &mut Ui, v: &Verlauf, id: Id, ix: usize, lager: &[f64]) {
    let (r, a) = ui.allocate_exact_size(vec2(ui.available_width(), 42.), Sense::click_and_drag());
    let innen = r.shrink2(vec2(10., 4.));
    let p = ui.painter_at(r);
    let y = innen.center().y;
    p.rect_filled(r, 2, PAPER);
    p.hline(innen.x_range(), y, Stroke::new(5.0f32, NAVY));
    for x in lager {
        let q = pos2(
            innen.left() + (*x / v.laenge().max(1e-6)) as f32 * innen.width(),
            y + 2.,
        );
        p.add(Shape::convex_polygon(
            vec![q, q + vec2(-6., 9.), q + vec2(6., 9.)],
            NAVY,
            Stroke::NONE,
        ));
    }
    markieren(ui, &a, innen, v, id, ix, y);
    a.on_hover_text("Auf den Stab klicken oder ziehen, um die berechnete Station zu wählen.");
}

impl Editor {
    pub(crate) fn baum(&mut self, ui: &mut Ui, book: &Book, revision: [u64; 2]) {
        ui.label(bold("Stabmodell", 14.).color(WHITE));
        if self.ueberholt(revision) {
            ui.label("Aktualisierung läuft …");
            return;
        }
        let Some((_, Ok(Some(modelle)))) = &self.stand else {
            return;
        };
        let mut geschosse = BTreeMap::<usize, std::collections::BTreeSet<&str>>::new();
        for m in modelle {
            geschosse
                .entry(m.geschoss)
                .or_default()
                .extend(m.bauteile());
        }
        for (ix, teile) in geschosse {
            let aktiv = teile.contains(self.bauteil.as_str());
            CollapsingHeader::new(format!("{} · {}", book.level_name(ix), teile.len()))
                .id_salt(("System", ix))
                .default_open(aktiv)
                .show(ui, |ui| {
                    for b in teile {
                        if ui
                            .add_enabled(
                                self.formular.is_none(),
                                SelectableLabel::new(self.bauteil == b, kennung(b)),
                            )
                            .clicked()
                        {
                            self.bauteil = b.into();
                        }
                    }
                });
        }
    }
}

fn index(ui: &Ui, key: Id, v: &Verlauf) -> usize {
    let ende = v.stationen.len().saturating_sub(1);
    ui.data(|d| d.get_temp::<usize>(key))
        .unwrap_or(ende / 2)
        .min(ende)
}

pub(super) fn tabelle(ui: &mut Ui, m: &Modell, teil: &str, fall: usize, h: f32) {
    let Some(v) = m
        .werte()
        .and_then(|w| w.verlaeufe.get(teil))
        .filter(|v| !v.stationen.is_empty())
    else {
        return;
    };
    let key = id(m, teil);
    let ix = index(ui, key, v);
    let traeger = m.auflagerstellen.contains_key(teil);
    let g = if traeger { TRAEGER } else { STUETZE };
    crate::rahmen::arbeitsraum::leiste(ui, "Stationen", FAELLE[fall], |ui| {
        if ui
            .button("Stelle merken")
            .on_hover_text("Station mit Lastfall für dieses Bauteil merken")
            .clicked()
        {
            ui.data_mut(|d| d.insert_temp(key.with("Vergleich"), (ix, fall)));
        }
    });
    let hoch = (h - 66.).max(78.);
    let scroll = ScrollArea::vertical()
        .id_salt("Stationen")
        .max_height(hoch)
        .auto_shrink([false, false]);
    let reihe = |ui: &mut Ui, werte: [String; 5], aktiv: bool, kopf: bool| {
        let (r, a) = ui.allocate_exact_size(
            vec2(ui.available_width(), 23.),
            if kopf { Sense::hover() } else { Sense::click() },
        );
        let p = ui.painter();
        if aktiv || kopf || a.hovered() {
            p.rect_filled(r, 0, if aktiv { SOFT } else { PAPER });
        }
        for (j, text) in werte.iter().enumerate() {
            let x = r.left() + r.width() * (j + 1) as f32 / 5.;
            let z = Rect::from_min_max(pos2(x - r.width() / 5., r.top()), pos2(x, r.bottom()));
            p.with_clip_rect(z.intersect(ui.clip_rect())).text(
                pos2(x - 6., r.center().y),
                Align2::RIGHT_CENTER,
                text,
                if aktiv || kopf {
                    sem(12.)
                } else {
                    FontId::proportional(12.)
                },
                if aktiv { TEAL } else { INK },
            );
        }
        a
    };
    let namen = if traeger {
        ["x [m]", "V [kN]", "M [kNm]", "w [mm]", "N [kN]"]
    } else {
        ["x [m]", "N [kN]", "M₁ [kNm]", "M₂ [kNm]", "w [mm]"]
    };
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.;
        reihe(ui, namen.map(String::from), false, true);
        // Die erste Messung eines Bereichs kann noch in der alten Fenstergröße
        // stattfinden. Erst der sichtbare Scrollbereich bestätigt den Sprung.
        // Bei identischem Ausschnitt bleibt manuelles Scrollen unberührt.
        let ort = ui.make_persistent_id(("Station im Blick", ui.ctx().viewport_id()));
        let stand = key.with((ix, hoch.round() as i32, ui.available_width().round() as i32));
        let sprung = ui.data(|d| d.get_temp::<Id>(ort)) != Some(stand);
        let y = crate::rahmen::zeilensprung(ix, v.stationen.len(), hoch, 23.);
        let scroll = if sprung {
            scroll.vertical_scroll_offset(y)
        } else {
            scroll
        };
        let sichtbar = scroll.show_rows(ui, 23., v.stationen.len(), |ui, bereich| {
            for j in bereich {
                let s = &v.stationen[j];
                let seite = if j > 0 && s.x == v.stationen[j - 1].x {
                    "+"
                } else if v.stationen.get(j + 1).is_some_and(|n| s.x == n.x) {
                    "−"
                } else {
                    ""
                };
                let zellen = std::array::from_fn(|k| {
                    if k == 0 {
                        format!("{}{seite}", zahl(s.x, 3))
                    } else {
                        zahl((g[k - 1].2)(&s.werte[fall]), 2)
                    }
                });
                if reihe(ui, zellen, ix == j, false).clicked() {
                    ui.data_mut(|d| d.insert_temp(key, j));
                    ui.ctx().request_repaint();
                }
            }
        });
        if sprung && ui.is_visible() && !ui.is_sizing_pass() {
            let oben = ix as f32 * 23. - sichtbar.state.offset.y;
            if oben >= -0.5 && oben + 23. <= sichtbar.inner_rect.height() + 0.5 {
                ui.data_mut(|d| d.insert_temp(ort, stand));
            }
        }
    });
}

pub(super) fn vergleich(ui: &mut Ui, m: &Modell, teil: &str, fall: usize) {
    let Some(v) = m
        .werte()
        .and_then(|w| w.verlaeufe.get(teil))
        .filter(|v| !v.stationen.is_empty())
    else {
        return;
    };
    let key = id(m, teil);
    let ix = index(ui, key, v);
    let s = &v.stationen[ix];
    let beschriftung = |j: usize| {
        let x = v.stationen[j].x;
        let seite = if j > 0 && v.stationen[j - 1].x == x {
            " · rechts"
        } else if v.stationen.get(j + 1).is_some_and(|s| s.x == x) {
            " · links"
        } else {
            ""
        };
        format!("{} m{seite}", zahl(x, 3))
    };
    let merk = key.with("Vergleich");
    let alt = ui
        .data(|d| d.get_temp::<(usize, usize)>(merk))
        .filter(|(j, f)| *j < v.stationen.len() && *f < FAELLE.len());
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        ui.label(bold(format!("{} · x = {}", kennung(teil), beschriftung(ix)), 14.).color(TEAL));
        if ui.button("Stelle merken").clicked() {
            ui.data_mut(|d| d.insert_temp(merk, (ix, fall)));
        }
        if alt.is_some() && ui.small_button("Lösen").clicked() {
            ui.data_mut(|d| d.remove::<(usize, usize)>(merk));
        }
    });
    ui.label(txt(format!(
        "{} · L = {} m",
        FAELLE[fall],
        zahl(v.laenge(), 3)
    )));
    if let Some((j, f)) = alt {
        ui.label(txt(format!(
            "Gemerkt · {} · x = {}",
            FAELLE[f],
            beschriftung(j)
        )));
    }
    Grid::new("Stabvergleich")
        .striped(true)
        .spacing([14., 4.])
        .show(ui, |ui| {
            for s in ["Größe", "Auswahl", "Gemerkt", "Differenz"] {
                ui.label(bold(s, 12.));
            }
            ui.end_row();
            for (name, einheit, wert, _) in if m.auflagerstellen.contains_key(teil) {
                TRAEGER
            } else {
                STUETZE
            } {
                let a = wert(&s.werte[fall]);
                ui.label(format!("{name} [{einheit}]"));
                ui.label(zahl(a, 2));
                if let Some((j, f)) = alt {
                    let b = wert(&v.stationen[j].werte[f]);
                    ui.label(zahl(b, 2));
                    ui.label(zahl(a - b, 2));
                } else {
                    ui.label("–");
                    ui.label("–");
                }
                ui.end_row();
            }
        });
}
