//! Auswahl und Liste benutzen dieselben Zonen wie der Analysegrundriss.
use super::*;

pub(super) fn raumliste(ui: &mut Ui, e: &mut Editor, hoehe: f32) {
    let passt = |name: &str, nutzung: &str, suche: &str| {
        suche.is_empty() || name.to_lowercase().contains(suche) || nutzung.to_lowercase().contains(suche)
    };
    ui.horizontal(|ui| {
        ui.label(bold("Räume", 14.));
        let feldbreite = (ui.available_width() - 115.).clamp(72., 175.);
        if ui.add(
            TextEdit::singleline(&mut e.suche)
                .desired_width(feldbreite)
                .hint_text("Name oder Nutzung"),
        ).changed() {
            e.sichtbar = None;
        }
        if !e.suche.is_empty() && ui.small_button("×").clicked() {
            e.suche.clear();
            e.sichtbar = None;
        }
        let text = e.suche.trim().to_lowercase();
        if e.model.zones.get(e.choice).is_some_and(|z| !passt(&z.name, &z.usage, &text)) {
            if ui.small_button(bold("Auswahl", 11.).color(crate::app::WARNUNG))
                .on_hover_text("Der gewählte Raum liegt außerhalb des Filters. Filter löschen und zur Auswahl springen.")
                .clicked()
            {
                e.suche.clear();
                e.sichtbar = None;
            }
        } else if ui.available_width() > 200. {
            ui.label(txt("Alle Geschosse · Planmodell"));
        }
    });
    let text = e.suche.trim().to_lowercase();
    let liste: Vec<_> = e
        .model
        .zones
        .iter()
        .enumerate()
        .filter(|(_, z)| passt(&z.name, &z.usage, &text))
        .collect();
    if liste.is_empty() {
        ui.label(txt(
            "Keine passenden Räume. Filter oder Zonengrenzen prüfen.",
        ));
        return;
    }
    let spalten = |ui: &mut Ui, werte: [&str; 4], aktiv: bool, kopf: bool| {
        let (r, a) = ui.allocate_exact_size(
            vec2(ui.available_width(), 24.),
            if kopf { Sense::hover() } else { Sense::click() },
        );
        let p = ui.painter();
        if aktiv || kopf || a.hovered() {
            p.rect_filled(r, 0, if aktiv { SOFT } else { PAPER });
        }
        let breit = r.width() > 540.;
        let name_w = if breit {
            r.width() * 0.43
        } else {
            (r.width() - 165.).max(60.)
        };
        let x = [0., name_w, r.width() - 164., r.width() - 82., r.width()];
        for (i, s) in werte.iter().enumerate() {
            if i == 1 && !breit {
                continue;
            }
            let mut cell = r;
            cell.min.x += x[i];
            cell.max.x = r.left() + x[i + 1];
            let (pos, align) = if i < 2 {
                (cell.left_center() + vec2(4., 0.), Align2::LEFT_CENTER)
            } else {
                (cell.right_center() - vec2(6., 0.), Align2::RIGHT_CENTER)
            };
            p.with_clip_rect(cell.intersect(ui.clip_rect())).text(
                pos,
                align,
                s,
                if aktiv || kopf {
                    sem(12.)
                } else {
                    FontId::proportional(13.)
                },
                if aktiv { TEAL } else { NAVY },
            );
        }
        if !kopf {
            a.widget_info(|| {
                WidgetInfo::selected(WidgetType::SelectableLabel, true, aktiv, werte[0])
            });
        }
        a
    };
    ui.spacing_mut().item_spacing.y = 0.;
    spalten(ui, ["Raum", "Nutzung", "Boden [m²]", "Luft [m³]"], false, true);
    let mut scroll = ScrollArea::vertical()
        .id_salt("Analyseliste")
        .max_height(hoehe)
        .auto_shrink([false, false]);
    if e.sichtbar != Some(e.choice) {
        e.sichtbar = Some(e.choice);
        if let Some(ix) = liste.iter().position(|(i, _)| *i == e.choice) {
            scroll = scroll.vertical_scroll_offset(crate::rahmen::zeilensprung(
                ix,
                liste.len(),
                hoehe,
                24.,
            ));
        }
    }
    let mut gewaehlt = None;
    scroll.show_rows(ui, 24., liste.len(), |ui, range| {
        for j in range {
            let (i, z) = liste[j];
            if spalten(
                ui,
                [&z.name, &z.usage, &dec(z.area, 2), &dec(z.volume, 2)],
                i == e.choice,
                false,
            )
            .on_hover_text(format!(
                "{} · {}\n{} m² Bodenfläche · {} m³ Luftvolumen",
                z.name, z.usage, dec(z.area, 2), dec(z.volume, 2),
            ))
            .clicked()
            {
                gewaehlt = Some(i);
            }
        }
    });
    if let Some(i) = gewaehlt {
        e.waehle_zone(i);
    }
}

/// Aus der echten Wand- bzw. Öffnungszuordnung den ersten angrenzenden Raum wählen.
impl Editor {
    pub(crate) fn am_objekt(&mut self, id: u32) {
        if let Some(f) = self
            .model
            .faces
            .iter()
            .find(|f| f.wall == id || f.openings.iter().any(|o| o.id == id))
        {
            self.choice = f.from;
            self.floor = self.model.zones[f.from].floor;
        }
    }
    pub(crate) fn beispielvergleich(&mut self) -> Result<(), String> {
        self.tab = 1;
        self.draft = Settings::example();
        self.calculate()
    }

    pub(crate) fn raumkennung(&self) -> Option<String> {
        self.model.zones.get(self.choice).map(|z| z.id.clone())
    }
    pub(crate) fn raum_waehlen(&mut self, id: &str) -> bool {
        self.model.zones.iter().position(|z| z.id == id)
            .is_some_and(|i| self.waehle_zone(i))
    }
}

impl Editor {
    pub(crate) fn baum(&mut self, ui: &mut Ui) {
        ui.label(bold("Geschosse und Zonen", 13.).color(WHITE));
        let Some((_, book)) = &self.base else { return };
        let mut gewaehlt = None;
        let wahl = (self.floor, self.choice);
        // Nur beim Wechsel folgen. Danach kann das Geschoss von Hand
        // geschlossen werden, ohne dass es im nächsten Bild wieder aufgeht.
        let folgen = self.baumwahl != Some(wahl);
        for g in 0..book.house.as_ref().map_or(1, |h| h.levels.len()) {
            let aktiv = self.floor == g;
            let name = book.level_name(g);
            let prefix = format!("{name} · ");
            let farbe = if aktiv { crate::app::AQUA } else { WHITE };
            let gruppe = CollapsingHeader::new(bold(name, 13.).color(farbe))
                .id_salt(("Zonen", &book.meta.uid, g))
                .default_open(aktiv)
                .open((aktiv && folgen).then_some(true))
                .show(ui, |ui| {
                    for (i, z) in self
                        .model
                        .zones
                        .iter()
                        .enumerate()
                        .filter(|(_, z)| z.floor == g)
                    {
                        let an = aktiv && self.choice == i;
                        let kurz = z.name.strip_prefix(&prefix).unwrap_or(&z.name);
                        let a = ui.selectable_label(an, kurz);
                        if an && folgen {
                            a.scroll_to_me(Some(Align::Center));
                        }
                        if a.on_hover_text(format!(
                            "{} · {}\n{} m² Bodenfläche · {} m³ Luftvolumen",
                            z.name, z.usage, dec(z.area, 2), dec(z.volume, 2),
                        ))
                            .clicked()
                        {
                            gewaehlt = Some(i);
                        }
                    }
                });
            if aktiv && gruppe.fully_open() {
                self.baumwahl = Some(wahl);
            }
        }
        if let Some(i) = gewaehlt {
            if self.waehle_zone(i) {
                if self.tab > 2 && !self.ist_bauphysik() {
                    self.tab = 0;
                }
            }
        }
    }
}

pub(super) fn extrafenster(c: &Context, e: &mut Editor, titel: &str) {
    if !e.liste_frei {
        return;
    }
    c.show_viewport_immediate(
        ViewportId::from_hash_of("PLAN-Zonen"),
        crate::rahmen::monitor::Fenster::Raeume.starten(
            c,
            format!("{titel} · Räume"),
            [820., 610.],
        ),
        |ctx, klasse| {
            if crate::rahmen::monitor::Fenster::Raeume.andocken(ctx, klasse) {
                e.liste_frei = false;
                return;
            }
            CentralPanel::default()
                .frame(Frame::new().fill(WHITE).inner_margin(10))
                .show(ctx, |ui| {
                    crate::rahmen::arbeitsraum::leiste(ui, titel, "Planmodell", |ui| {
                        if ui.button("Andocken").clicked() {
                            e.liste_frei = false;
                        }
                    });
                    raumliste(ui, e, (ui.available_height() - 64.).max(80.));
                });
        },
    );
}

/// Lokale Bezugsflächen bewusst getrennt vom Gebäudevergleich.
pub(super) fn raumbezug(ui: &mut Ui, e: &mut Editor) {
    let Some(z) = e.model.zones.get(e.choice).filter(|z| z.floor == e.floor) else {
        return;
    };
    ui.add_space(12.);
    crate::rahmen::arbeitsraum::leiste(ui, "Bezugsflächen", &z.name, |ui| {
        if ui.button("Zur Zone").clicked() {
            e.tab = 0;
        }
    });
    ui.label(
        bold(
            format!("{} · {} · {} m²", z.name, z.usage, dec(z.area, 2)),
            13.,
        )
        .color(TEAL),
    );
    ui.label(txt("Planmodell · Wandachsen. Die Eingaben rechts gelten für das Gebäude. Bauteile im Plan öffnen, um die Geometrie zu ändern."));
    let frei = !e.pending();
    Grid::new("Zone im Vergleich")
        .striped(true)
        .min_col_width(56.)
        .spacing([14., 5.])
        .show(ui, |ui| {
            for s in ["Objekt", "Grenze", "Brutto [m²]", "Opak [m²]", "Winkel"] {
                ui.label(bold(s, 12.));
            }
            ui.end_row();
            for f in e.model.faces.iter().filter(|f| f.from == e.choice) {
                let mut objekt = |ui: &mut Ui, id, titel: String| {
                    if ui
                        .add_enabled(frei, Button::new(titel))
                        .on_disabled_hover_text("Entwurf zuerst übernehmen oder verwerfen.")
                        .on_hover_text("Im Modell bearbeiten")
                        .clicked()
                    {
                        e.zeige = Some((z.floor, id));
                    }
                };
                objekt(ui, f.wall, format!("W{}", f.wall));
                ui.add_sized(
                    [116., 20.],
                    Label::new(f.to.map_or("außen", |i| e.model.zones[i].name.as_str())).truncate(),
                );
                ui.label(dec(f.gross, 2));
                ui.label(dec(f.opaque, 2));
                ui.label(format!("{}°", dec(f.plan_angle_deg, 0)));
                ui.end_row();
                for o in &f.openings {
                    objekt(ui, o.id, format!("{} {}", crate::app::name(o.kind), o.id));
                    ui.label(format!("in W{}", f.wall));
                    ui.label(dec(o.area, 2));
                    ui.end_row();
                }
            }
        });
}
