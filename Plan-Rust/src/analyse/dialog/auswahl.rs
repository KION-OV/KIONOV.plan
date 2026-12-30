//! Auswahl und Liste benutzen dieselben Zonen wie der Analysegrundriss.
use super::*;

pub(super) fn raumliste(ui: &mut Ui, e: &mut Editor, hoehe: f32) {
    ui.horizontal(|ui| {
        ui.label(bold("Räume", 14.));
        ui.add(
            TextEdit::singleline(&mut e.suche)
                .desired_width(175.)
                .hint_text("Name oder Nutzung"),
        );
        if !e.suche.is_empty() && ui.small_button("×").clicked() {
            e.suche.clear();
        }
        if ui.available_width() > 200. {
            ui.label(txt("Alle Geschosse · Planmodell"));
        }
    });
    let text = e.suche.trim().to_lowercase();
    let liste: Vec<_> = e
        .model
        .zones
        .iter()
        .enumerate()
        .filter(|(_, z)| {
            text.is_empty()
                || z.name.to_lowercase().contains(&text)
                || z.usage.to_lowercase().contains(&text)
        })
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
    spalten(ui, ["Raum", "Nutzung", "A [m²]", "V [m³]"], false, true);
    let mut scroll = ScrollArea::vertical()
        .id_salt("Analyseliste")
        .max_height(hoehe)
        .auto_shrink([false, false]);
    if e.sichtbar != Some(e.choice) {
        e.sichtbar = Some(e.choice);
        if let Some(ix) = liste.iter().position(|(i, _)| *i == e.choice) {
            scroll = scroll.vertical_scroll_offset((24. * ix as f32 - hoehe * 0.5 + 12.).max(0.));
        }
    }
    scroll.show_rows(ui, 24., liste.len(), |ui, range| {
        for j in range {
            let (i, z) = liste[j];
            if spalten(
                ui,
                [&z.name, &z.usage, &dec(z.area, 2), &dec(z.volume, 2)],
                i == e.choice,
                false,
            )
            .on_hover_text(&z.name)
            .clicked()
            {
                e.floor = z.floor;
                e.choice = i;
            }
        }
    });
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

    pub(crate) fn raum_waehlen(&mut self, id: &str) -> bool {
        if let Some((i, z)) = self
            .model
            .zones
            .iter()
            .enumerate()
            .find(|(_, z)| z.id == id)
        {
            self.choice = i;
            self.floor = z.floor;
            return true;
        }
        false
    }
}
