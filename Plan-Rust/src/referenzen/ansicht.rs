use super::*;
pub(super) const AMBER: Color32 = Color32::from_rgb(182, 90, 20);
pub(super) const PLUS: Color32 = Color32::from_rgb(0, 128, 114);
pub(super) const MINUS: Color32 = Color32::from_rgb(179, 60, 78);
pub(super) const OLD: Color32 = Color32::from_rgb(91, 113, 159);
pub(super) fn tint(flags: u8) -> Color32 {
    if flags & NEW != 0 {
        PLUS
    } else if flags & GONE != 0 {
        MINUS
    } else if flags & MODIFIED != 0 {
        AMBER
    } else {
        SUB
    }
}
pub(super) fn visible(flags: u8, filter: u8) -> bool {
    filter == 0 || flags & filter != 0
}
impl Editor {
    pub(super) fn layers(&self) -> (Vec<(Vec<[V; 3]>, [f64; 3])>, Vec<String>) {
        let mut layers = Vec::new();
        let mut ids = Vec::new();
        let mut push = |i: usize, id: &str, flags: u8| {
            let Some(obj) = self.models[i].as_ref().and_then(|m| m.records.get(id)) else {
                return;
            };
            let focus = self.selection == id;
            if obj.tri.is_empty() || self.view.solo && !focus || !visible(flags, self.view.filter) {
                return;
            }
            if !self.view.solo
                && (obj.class == "IFCSPACE"
                    || self.view.flat
                        && matches!(obj.class.as_str(), "IFCROOF" | "IFCSLAB" | "IFCCOVERING"))
            {
                return;
            }
            let both = self.view.layer == 0 && self.models.iter().all(Option::is_some);
            if self.view.layer != 0 && self.view.layer != i + 1 {
                return;
            }
            if both
                && i == 0
                && flags & (GONE | LOCATION | FORM) == 0
                && self.models[1]
                    .as_ref()
                    .is_some_and(|m| m.records.get(id).is_some_and(|o| !o.tri.is_empty()))
            {
                return;
            }
            let transform = self.settings.alignment(i);
            let color = if flags & NEW != 0 {
                [37., 194., 164.]
            } else if flags & GONE != 0 {
                [221., 93., 110.]
            } else if flags & MODIFIED != 0 && i == 0 {
                [116., 146., 204.]
            } else if flags & MODIFIED != 0 {
                [252., 162., 55.]
            } else if i == 0 && !both {
                [183., 205., 241.]
            } else {
                [218., 228., 236.]
            };
            let color = if focus {
                color
            } else if self.view.solo || self.selection.is_empty() {
                color
            } else {
                color.map(|c| c * 0.86 + 22.)
            };
            let tri = obj
                .tri
                .iter()
                .map(|t| t.map(|p| transform.map(p)))
                .collect();
            ids.push(id.to_owned());
            layers.push((tri, color));
        };
        if self.rows.is_empty() {
            for i in [1, 0] {
                if let Some(model) = &self.models[i] {
                    for key in model.records.keys() {
                        push(i, key, 0)
                    }
                }
            }
        } else {
            for row in &self.rows {
                push(1, &row.guid, row.flags);
                push(0, &row.guid, row.flags);
            }
        }
        (layers, ids)
    }
    fn make_image(&self, c: &Context, size: [usize; 2]) -> ImageCache {
        let (layers, ids) = self.layers();
        let [w, h] = size;
        let angles = if self.view.flat {
            [0., std::f64::consts::FRAC_PI_2, self.view.zoom]
        } else {
            [self.view.yaw, self.view.pitch, self.view.zoom]
        };
        let (mut color, pixels) =
            crate::ifc_modell::reference_image(layers, angles, self.view.pan, w, h);
        if !self.selection.is_empty() {
            let selected = |pos: usize| ids.get(pixels[pos] as usize) == Some(&self.selection);
            for y in 1..h - 1 {
                for x in 1..w - 1 {
                    let i = y * w + x;
                    if !selected(i) && [i - 1, i + 1, i - w, i + w].iter().any(|&p| selected(p)) {
                        color.pixels[i] = INK;
                    }
                }
            }
        }
        let texture = c.load_texture("IFC Vergleich", color, TextureOptions::LINEAR);
        ImageCache {
            view: self.view.clone(),
            selected: self.selection.clone(),
            size,
            texture,
            pixels,
            ids,
        }
    }
    pub(super) fn model_ui(&mut self, ui: &mut Ui, height: f32) {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.view.flat, true, "Plan");
            ui.selectable_value(&mut self.view.flat, false, "3D");
            ui.separator();
            for (i, label) in ["Überlagern", "A", "B"].iter().enumerate() {
                ui.selectable_value(&mut self.view.layer, i, *label);
            }
            if ui.small_button("Einpassen").clicked() {
                self.view.pan = Vec2::ZERO;
                self.view.zoom = 1.;
            }
        });
        let (r, response) = ui.allocate_exact_size(
            vec2(ui.available_width(), (height - 62.).max(95.)),
            Sense::click_and_drag(),
        );
        let p = ui.painter_at(r);
        let size = [
            r.width().round().clamp(2., 1200.) as usize,
            r.height().round().clamp(2., 950.) as usize,
        ];
        if response.dragged() {
            let d = response.drag_delta();
            if self.view.flat
                || response.dragged_by(PointerButton::Secondary)
                || ui.input(|i| i.modifiers.shift)
            {
                self.view.pan += vec2(d.x / r.width(), d.y / r.height());
            } else {
                self.view.yaw -= d.x as f64 * 0.008;
                self.view.pitch = (self.view.pitch + d.y as f64 * 0.008).clamp(0.06, 1.56);
            }
        }
        if response.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            self.view.zoom = (self.view.zoom * (scroll as f64 * 0.004).exp()).clamp(0.4, 25.);
        }
        if self
            .image
            .as_ref()
            .is_none_or(|x| x.view != self.view || x.size != size || x.selected != self.selection)
        {
            self.image = Some(self.make_image(ui.ctx(), size));
        }
        let cache = self.image.as_ref().unwrap();
        p.image(
            cache.texture.id(),
            r,
            Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
            WHITE,
        );
        if cache.ids.is_empty() {
            p.text(
                r.center(),
                Align2::CENTER_CENTER,
                if self.job.is_some() {
                    "IFC wird geprüft …"
                } else if self.models.iter().all(Option::is_none) {
                    "Lokale IFC-Datei auswählen"
                } else {
                    "Für diesen Filter ist kein Körper sichtbar."
                },
                sem(14.),
                SUB,
            );
        }
        if let Some(q) = response
            .interact_pointer_pos()
            .filter(|_| response.clicked())
        {
            let pos = (q - r.min) / r.size();
            let x = (pos.x * size[0] as f32) as usize;
            let y = (pos.y * size[1] as f32) as usize;
            if let Some(id) = cache
                .pixels
                .get(y * size[0] + x)
                .and_then(|k| cache.ids.get(*k as usize))
            {
                self.selection = id.clone();
                if self.tab < 3 {
                    self.tab = 1;
                }
            }
        }
        p.text(
            r.left_top() + vec2(12., 14.),
            Align2::LEFT_CENTER,
            if self.view.flat {
                "Draufsicht · Norden oben"
            } else {
                "Ziehen dreht · Umschalt verschiebt"
            },
            sem(11.5),
            SUB,
        );
        p.text(
            r.right_top() + vec2(-10., 14.),
            Align2::RIGHT_CENTER,
            format!("{:.0} %", self.view.zoom * 100.),
            sem(11.5),
            SUB,
        );
        if let Some(src) = &self.settings.sources[self.slot] {
            let mm = 1000. * src.alignment.residual(2);
            if (self.demo || self.tab == 0) && src.alignment.registered {
                p.text(
                    r.left_bottom() + vec2(12., -14.),
                    Align2::LEFT_BOTTOM,
                    format!(
                        "Prüfpunkt {}   ·   {:.2} mm",
                        if self.slot == 0 { "A" } else { "B" },
                        mm
                    )
                    .replace('.', ","),
                    sem(12.),
                    if mm > self.settings.tolerance_mm {
                        AMBER
                    } else {
                        TEAL
                    },
                );
            }
        }
        ui.horizontal(|ui| {
            for (color, label) in [
                (OLD, "Bestand A"),
                (AMBER, "Geändert"),
                (PLUS, "Neu"),
                (MINUS, "Entfallen"),
            ] {
                ui.label(bold(format!("● {label}"), 12.).color(color));
            }
        });
    }
}
