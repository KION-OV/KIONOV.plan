//! Temporärer Vergleich. Der Sprachdialog misst immer den aktuellen Modellstand.
use super::*;
#[cfg(test)]
mod tests;
use crate::schichten::wandform::{Aenderung, Fehler, Koerper, Profil, Quad};

pub(super) fn unavailable(it: bool) -> String {
    if it {
        "Controlla i giunti e i vani della parete."
    } else {
        "Wandstöße und Öffnungen prüfen. Keine eindeutige Fläche."
    }
    .into()
}

pub(super) fn answer([left, right]: [f64; 2], it: bool) -> String {
    let area = |n: f64| format!("{n:.2}").replace('.', ",");
    let (a, b) = (area(left), area(right));
    match (it, a == b) {
        (false, true) => format!("Netto je Seite {a} Quadratmeter ohne Laibungen."),
        (true, true) => format!("Superficie netta per lato {a} metri quadrati senza imbotti."),
        (false, false) => {
            format!("Netto von A nach B ohne Laibungen. Links {a}, rechts {b} Quadratmeter.")
        }
        (true, false) => format!(
            "Superficie netta da A a B senza imbotti. A sinistra {a}, a destra {b} metri quadrati."
        ),
    }
}

pub(super) struct Preview {
    profile: Profil,
    epoch: u64,
    edit: Aenderung,
    angle: f32,
}

impl Plan {
    fn wall_profile(&self, id: u32) -> Option<Profil> {
        let doc = self.book.plan(&self.doc, id);
        let wall = doc.items.iter().find(|i| i.id == id)?;
        Profil::lesen(doc, &self.book, wall)
    }

    pub(super) fn wall_preview(&mut self, c: &Context, start: bool) {
        let Some(id) = self.live.target.as_ref().map(|t| t.base.wall) else {
            self.live.talk.preview = None;
            return;
        };
        let it = self.live.talk.italian;
        let epoch = self.revision.epoch();
        let mut state = if start {
            self.live.talk.preview = None;
            let Some(profile) = self.wall_profile(id) else {
                self.live.error = unavailable(it);
                return;
            };
            Box::new(Preview {
                profile,
                epoch,
                edit: Default::default(),
                angle: 0.43,
            })
        } else if let Some(old) = self.live.talk.preview.take() {
            old
        } else {
            return;
        };
        if state.profile.id != id
            || (state.epoch != epoch && self.wall_profile(id).as_ref() != Some(&state.profile))
        {
            self.live.talk.note(
                if it {
                    "Parete cambiata. Riapri la variante."
                } else {
                    "Wand geändert. Variante neu öffnen."
                }
                .into(),
            );
            return;
        }
        state.epoch = epoch;
        let mut open = true;
        let title = if it {
            format!("Forma parete · #{id}")
        } else {
            format!("Wandform · #{id}")
        };
        Window::new(title)
            .id(Id::new("wandform_3d"))
            .open(&mut open)
            .default_width(510.)
            .min_width(290.)
            .max_height((c.screen_rect().height() - 110.).max(210.))
            .vscroll(true)
            .show(c, |ui| state.show(ui, it));
        if open {
            self.live.talk.preview = Some(state);
        }
    }
}

impl Preview {
    fn show(&mut self, ui: &mut Ui, it: bool) {
        let tr = |de, ita| if it { ita } else { de };
        let profile = &self.profile;
        ui.colored_label(
            TEAL,
            tr(
                "Studie · Modell bleibt unverändert",
                "Studio · modello invariato",
            ),
        );
        ui.label(answer(profile.net, it));
        ui.separator();
        let openings = profile.oeffnungen().count();
        let edit = &mut self.edit;
        ui.horizontal_wrapped(|ui| {
            ui.strong(tr("Variante", "Variante"));
            ui.small(format!(
                "{} {:.0} mm · A → B {:.0} mm",
                tr("Höhe", "Altezza"),
                profile.height * 1000.,
                profile.length * 1000.
            ));
            if ui.small_button(tr("Zurücksetzen", "Ripristina")).clicked() {
                *edit = Default::default();
            }
        });
        let input = |ui: &mut Ui, v: &mut i32, prefix: &str, limit: i32, unit: &str| {
            ui.add(
                DragValue::new(v)
                    .speed(1.)
                    .prefix(prefix)
                    .suffix(unit)
                    .range(-limit..=limit),
            );
        };
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Höhenänderung", "Variazione di quota"));
            input(ui, &mut edit.rise[0], "A ", 10000, " mm");
            input(ui, &mut edit.rise[1], "B ", 10000, " mm");
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Neigung nach rechts", "Inclinazione a destra"));
            input(ui, &mut edit.lean, "", 500, " mm/m");
        });
        if openings > 0 {
            ui.horizontal_wrapped(|ui| {
                ui.label(tr(
                    "Rechts je Öffnung erweitern",
                    "Allarga ogni vano sul lato destro",
                ));
                input(ui, &mut edit.splay[0], "← A ", 1000, " mm");
                input(ui, &mut edit.splay[1], "B → ", 1000, " mm");
            });
        }
        let body = match profile.variante(*edit) {
            Ok(m) => m,
            Err(e) => {
                let msg = match e {
                    Fehler::Kopf => {
                        tr("Wandhöhe am Stoß prüfen.", "Verifica la quota al giunto.").into()
                    }
                    Fehler::Oeffnung(id) => format!(
                        "{} #{id} · {}",
                        tr("Öffnung", "Vano"),
                        tr(
                            "Breite, Abstand und Oberkante prüfen.",
                            "Controlla larghezza, distanza e quota superiore."
                        )
                    ),
                };
                ui.colored_label(RED, msg);
                return;
            }
        };
        draw(ui, &body, &mut self.angle, it);
        ui.horizontal_wrapped(|ui| {
            ui.strong(tr("Netto", "Netta"));
            ui.label(format!(
                "{} {:.3} m²   {} {:.3} m²",
                tr("Links", "Sinistra"),
                body.net[0],
                tr("Rechts", "Destra"),
                body.net[1]
            ));
        });
        ui.small(format!(
            "{} {:.3} / {:.3} m²  ·  {} {:.3} m³",
            tr("Brutto", "Lorda"),
            body.gross[0],
            body.gross[1],
            tr("Volumen", "Volume"),
            body.volume
        ));
        if let Some(gap) = body.clearance {
            ui.small(format!(
                "{} {:.1} mm",
                tr(
                    "Kleinster Abstand zur Oberkante",
                    "Distanza minima dalla sommità"
                ),
                gap * 1000.
            ));
            for (id, width) in profile.oeffnungen().take(6) {
                ui.small(format!(
                    "#{id}  ·  {} {:.1} / {:.1} mm",
                    tr("Breite links / rechts", "Larghezza sinistra / destra"),
                    width * 1000.,
                    width * 1000. + f64::from(edit.splay.iter().sum::<i32>())
                ));
            }
            if openings > 6 {
                ui.small(format!("+ {}", openings - 6));
            }
        }
        ui.small(tr(
            "Ohne Rahmen, Laibungsbeläge und Plattenrand. Kein Dachabgleich.",
            "Senza telai, rivestimenti degli imbotti e bordo solaio. Tetto non verificato.",
        ));
    }
}

fn draw(ui: &mut Ui, m: &Koerper, angle: &mut f32, it: bool) {
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width().max(1.), 190.), Sense::drag());
    if response.dragged() {
        *angle += response.drag_delta().x * 0.012;
    }
    response
        .on_hover_cursor(CursorIcon::Grab)
        .on_hover_text(if it {
            "Trascina per ruotare"
        } else {
            "Ziehen zum Drehen"
        });
    let (s, c) = angle.sin_cos();
    let project = |[x, y, z]: [f64; 3]| {
        let (x, y, z) = (x as f32, y as f32, z as f32);
        vec2(c * x - s * y, -0.947 * z + 0.32 * (s * x + c * y))
    };
    let mut bounds = Rect::NOTHING;
    for &p in m.edges.iter().flatten() {
        bounds.extend_with(project(p).to_pos2());
    }
    let scale = ((rect.width() - 20.).max(1.) / bounds.width())
        .min((rect.height() - 20.) / bounds.height());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 5., Color32::from_rgb(240, 245, 245));
    let visible = |q: &Quad| {
        let [p, u, v, _] = q.map(project);
        let a = u - p;
        let b = v - p;
        a.x * b.y - a.y * b.x > 0.
    };
    // Ein gemeinsames Netz vermeidet helle Antialiasing-Fugen zwischen
    // koplanaren Streifen oberhalb und unterhalb einer Öffnung.
    let mut mesh = Mesh::default();
    let mut face = |q: &Quad, color: Color32| {
        if !visible(q) {
            return;
        }
        let points = q.map(|p| rect.center() + (project(p) - bounds.center().to_vec2()) * scale);
        let i = mesh.vertices.len() as u32;
        for p in points {
            mesh.colored_vertex(p, color);
        }
        mesh.add_triangle(i, i + 1, i + 2);
        mesh.add_triangle(i, i + 2, i + 3);
    };
    for q in &m.reveals {
        face(q, Color32::from_rgb(196, 140, 79));
    }
    for q in &m.edges {
        face(q, Color32::from_rgb(116, 154, 158));
    }
    for q in &m.sides[0] {
        face(q, Color32::from_rgb(40, 84, 99));
    }
    for q in &m.sides[1] {
        face(q, TEAL);
    }
    painter.add(Shape::mesh(mesh));
    let side = if m.sides[1].first().is_some_and(visible) {
        if it {
            "Destra"
        } else {
            "Rechts"
        }
    } else if it {
        "Sinistra"
    } else {
        "Links"
    };
    painter.text(
        rect.left_top() + vec2(8., 6.),
        Align2::LEFT_TOP,
        side,
        FontId::proportional(12.),
        Color32::from_rgb(57, 84, 91),
    );
}
