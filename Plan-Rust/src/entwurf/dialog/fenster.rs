//! Dieselbe Fenstergeometrie in der Variante, im Grundriss und in der 3D-Vorschau.
use super::*;
use crate::raum::werkstueck::Piece;

pub(super) struct Viewport {
    pub(super) spatial: bool,
    pub(super) window: Option<usize>,
    pub(super) piece: Option<Piece>,
    camera: [f32; 5],
    ab_eg: bool,
}
impl Default for Viewport {
    fn default() -> Self {
        Self {
            spatial: false,
            window: None,
            piece: None,
            camera: [0.68, 0.64, 1., 0., 0.],
            ab_eg: false,
        }
    }
}
impl Viewport {
    pub(super) fn pick(&mut self, n: Option<usize>) {
        if self.window != n {
            self.window = n;
            self.piece = None;
        }
    }
    pub(super) fn orbit(&mut self, ui: &mut Ui, m: &Proposal) {
        self.hausansicht(ui, m, false);
    }
    pub(super) fn hausansicht(&mut self, ui: &mut Ui, m: &Proposal, ab_eg: bool) {
        if self.ab_eg != ab_eg {
            self.piece = None;
            self.ab_eg = ab_eg;
        }
        let size = ui.available_size();
        if size.x < 40. || size.y < 40. {
            return;
        }
        let (r, response) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
        if response.dragged() {
            let d = ui.input(|i| i.pointer.delta());
            self.camera[0] += d.x * 0.008;
            self.camera[1] = (self.camera[1] + d.y * 0.008).clamp(0.05, 1.54);
        }
        if response.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            self.camera[2] = (self.camera[2] * (scroll * 0.002).exp()).clamp(0.4, 4.);
        }
        if response.double_clicked() {
            self.camera = Self::default().camera;
        }
        let piece = self.piece.get_or_insert_with(|| {
            let focus = self
                .window
                .and_then(|n| m.doc.items.iter().filter(|v| v.kind == Kind::Window).nth(n))
                .map(|v| v.id);
            Piece::concept(ui.ctx(), &m.doc, &m.book, focus, ab_eg)
        });
        let pen = ui.painter_at(r);
        piece.paint(&pen, r, self.camera, &[]);
        let mode = if piece.hardware() { "GPU" } else { "CPU" };
        pen.text(
            r.left_bottom() + vec2(8., -6.),
            Align2::LEFT_BOTTOM,
            format!("{mode}   ·   Ziehen dreht   ·   Mausrad zoomt   ·   Doppelklick setzt zurück"),
            FontId::proportional(12.),
            SUB,
        );
    }
}
impl Studio {
    pub(super) fn window_fields(&mut self, ui: &mut Ui, p: &Plan) -> R<()> {
        let Some(f) = &self.floor else { return Ok(()) };
        if f.windows.is_empty() {
            return Ok(());
        }
        let mut pick = self.view.window;
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("EntwurfFenster")
                .selected_text(
                    pick.map_or("Fenster wählen".into(), |n| format!("Fenster {}", n + 1)),
                )
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut pick, None, "Alle Fenster");
                    for (n, (wall, _, w)) in f.windows.iter().enumerate() {
                        ui.selectable_value(
                            &mut pick,
                            Some(n),
                            format!("F{}   ·   Wand {wall}   ·   {w:.2} m", n + 1),
                        );
                    }
                });
            if pick.is_none() {
                let area: f64 = f
                    .windows
                    .iter()
                    .enumerate()
                    .map(|(i, (_, _, w))| w * f.window_z.get(i).map_or(1.5, |z| z[1]))
                    .sum();
                ui.label(format!(
                    "{} Fenster   ·   {area:.2} m² Öffnungen",
                    f.windows.len()
                ));
                if !self.view.spatial {
                    ui.small("Im Plan anklicken, um Maße zu ändern.");
                }
            }
        });
        self.view.pick(pick);
        let Some(n) = pick else { return Ok(()) };
        let review = &self.variants[self.chosen].review;
        let (host, mut at, mut width) = f.windows[n];
        let [mut sill, mut height] = f.window_z.get(n).copied().unwrap_or([0.9, 1.5]);
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            ui.label(bold(format!("Wand {host}"), 14.).color(TEAL));
            for (name, v) in [
                ("Mitte", &mut at),
                ("Breite", &mut width),
                ("Brüstung", &mut sill),
                ("Höhe", &mut height),
            ] {
                ui.horizontal(|ui| {
                    ui.label(name);
                    changed |= ui
                        .add(
                            egui::DragValue::new(v)
                                .speed(0.005)
                                .fixed_decimals(3)
                                .suffix(" m"),
                        )
                        .changed();
                });
            }
        });
        ui.small(format!(
            "Mitte ab Achsanfang   ·   Oberkante {:.3} m   ·   Fläche {:.2} m²",
            height + sill,
            width * height
        ));
        if let Some(room) = review.window_room[n].and_then(|i| review.metrics.get(i)) {
            ui.horizontal_wrapped(|ui| {
                ui.label(bold(&room.name, 14.).color(TEAL));
                ui.label(format!(
                    "{:.2} m²   ·   Fensteranteil {:.1} %",
                    room.area, room.share
                ));
                if let Some(goal) = review.share_goal {
                    let delta = (goal - room.share) * room.area / 100.;
                    let suggested = ((f.windows[n].2
                        + delta / f.window_z.get(n).map_or(1.5, |z| z[1]))
                        * 1000.)
                        .round()
                        / 1000.;
                    if (suggested - f.windows[n].2).abs() > 0.00051
                        && (1.0..=3.0).contains(&suggested)
                    {
                        if ui
                            .button(format!("{goal:.1} % mit {suggested:.3} m prüfen"))
                            .clicked()
                        {
                            width = suggested;
                            changed = true;
                        }
                    } else {
                        ui.small(format!("Ziel {goal:.1} %"));
                    }
                }
            });
        }
        if changed {
            let mut next = f.clone();
            next.windows[n] = (host, at, width);
            if next.window_z.is_empty() {
                next.window_z = vec![[0.9, 1.5]; next.windows.len()];
            }
            next.window_z[n] = [sill, height];
            self.correct_checked(p, next, Some(n))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn entwurf_fenster_vom_text_bis_zum_modell() -> R<()> {
        let mut p = Plan::new(&Context::default());
        p.replace(Doc::default(), "Wohnhaus");
        p.open_concept();
        let mut s = std::mem::take(&mut p.concept);
        s.brief = format!(
            "{}, Fensteranteil 22 %, Brüstung 60 cm, Fensterhöhe 1,80 m",
            varianten::EXAMPLE
        );
        s.local(&p, 12., 9.)?;
        assert_eq!(s.variants.len(), 3);
        let first = s.proposal.as_ref().unwrap().doc.clone();
        let best = &s.variants[0].review;
        let living = best.metrics.iter().find(|r| r.name == "Wohnen").unwrap();
        assert_eq!(living.windows, "Süd");
        assert_eq!(best.doors, "West");
        assert!(living.neighbors.contains(&"Küche".to_owned()));
        if let Some(dir) = std::env::var_os("KIONOV_ENT_FENSTER") {
            let m = s.proposal.as_ref().unwrap();
            let path = std::path::PathBuf::from(dir);
            let file = (1..1000)
                .map(|i| path.join(format!("Wohnhaus-Sued-{i:02}.kplan")))
                .find(|f| !f.exists() && !f.with_extension("png").exists())
                .unwrap();
            crate::modellkern::save(&file, &m.doc, &m.book, None)?;
            let (doc, b, _) = crate::modellkern::load(&file)?;
            assert_eq!(doc, m.doc);
            assert_eq!(b.rooms, m.book.rooms);
            let image = crate::raum::gebaeude(&doc, &b, None, 0.68, 0.64, 1280, 800, 0., true);
            let pixels = image
                .pixels
                .iter()
                .flat_map(|p| p.to_array())
                .collect::<Vec<_>>();
            image::save_buffer(
                file.with_extension("png"),
                &pixels,
                1280,
                800,
                image::ColorType::Rgba8,
            )
            .map_err(|e| e.to_string())?;
            println!(
                "{} · Wohnen {:.2} m² · Öffnung {:.2} % · {:?}",
                file.display(),
                living.area,
                living.share,
                best.issues
            );
        }
        assert!(s.variants[0]
            .review
            .metrics
            .iter()
            .any(|r| (r.share - 22.).abs() < 0.1));
        for n in 0..3 {
            s.change(&p, n)?;
            let m = s.proposal.as_ref().unwrap();
            let windows: Vec<_> = m
                .doc
                .items
                .iter()
                .filter(|v| v.kind == Kind::Window)
                .collect();
            assert_eq!(windows.len(), 5);
            assert!(windows.iter().all(|v| v.sill == 0.6 && v.height == 1.8));
        }
        s.change(&p, 1)?;
        let old = s.proposal.as_ref().unwrap().doc.clone();
        let mut next = s.floor.clone().unwrap();
        let id = old
            .items
            .iter()
            .find(|i| i.kind == Kind::Window)
            .unwrap()
            .id;
        let original = next.windows[0];
        next.window_z[0] = [0.75, 1.65];
        next.windows[0].2 -= 0.10;
        next.windows[0].1 += 0.05;
        s.correct_checked(&p, next.clone(), Some(0))?;
        let neighbour = next
            .windows
            .iter()
            .enumerate()
            .find(|(i, w)| *i > 0 && w.0 == original.0);
        if let Some((j, other)) = neighbour {
            let mut swapped = next.clone();
            swapped.windows[0] = *other;
            swapped.windows[j] = next.windows[0];
            assert!(s
                .correct_checked(&p, swapped, Some(0))
                .unwrap_err()
                .contains("Raumwechsel"));
        }
        for (sill, h, at) in [
            (1.4, 1.65, original.1),
            (0., 0.1, original.1),
            (0.5, 1.7, 0.),
        ] {
            let mut bad = next.clone();
            bad.window_z[0] = [sill, h];
            bad.windows[0].1 = at;
            assert!(s.correct(&p, bad).is_err());
        }
        assert_eq!(s.floor.as_ref().unwrap(), &next);
        let mut bad = next.clone();
        bad.window_z.pop();
        assert!(s.correct(&p, bad).is_err());
        s.change(&p, 0)?;
        assert_eq!(s.proposal.as_ref().unwrap().doc, first);
        s.change(&p, 1)?;
        let model = s.proposal.take().unwrap();
        assert_eq!(
            model
                .doc
                .items
                .iter()
                .zip(&old.items)
                .filter(|(a, b)| a != b)
                .count(),
            1
        );
        let window = model.doc.items.iter().find(|v| v.id == id).unwrap();
        assert_eq!((window.sill, window.height), (0.75, 1.65));
        assert!((window.a.dist(window.b) - original.2 + 0.10).abs() < 1e-6);
        let render = |d: &Doc| {
            crate::raum::gebaeude(d, &model.book, None, 0.65, 0.9, 512, 384, 0., true).pixels
        };
        assert_ne!(render(&old), render(&model.doc));
        assert!(p.doc.items.is_empty());
        model.apply(&mut p)?;
        let applied = p.doc.clone();
        assert!(p.apply_step(false)? && p.doc.items.is_empty());
        assert!(p.apply_step(true)?);
        assert_eq!(p.doc, applied);
        if let Some(dir) = std::env::var_os("KIONOV_ENT_FENSTER") {
            let path = std::path::PathBuf::from(dir);
            let file = (1..1000)
                .map(|i| path.join(format!("Wohnhaus-Fenster-{i:02}.kplan")))
                .find(|f| !f.exists())
                .unwrap();
            crate::modellkern::save(&file, &p.doc, &p.book, None)?;
            let (doc, b, _) = crate::modellkern::load(&file)?;
            assert_eq!(doc, p.doc);
            assert_eq!(b.rooms, p.book.rooms);
            println!("{}", file.display());
        }
        Ok(())
    }
    #[test]
    fn entwurf_fenster_einheiten_und_grenzen() {
        let parse =
            |params: &str| varianten::Brief::parse(&format!("{}, {params}", varianten::EXAMPLE));
        for text in [
            "Fensteranteil 20",
            "Fensteranteil 101%",
            "Brüstung 90",
            "Fensterhöhe 30 cm, Fensterhöhe 1 m",
            "Brüstung 1,40 m, Fensterhöhe 150 cm",
        ] {
            assert!(parse(text).is_err(), "{text}");
        }
        let b = parse("Brüstung 650mm, Fensterhöhe 160cm, Fensteranteil 18,5%").unwrap();
        assert_eq!(
            (b.sill, b.height, b.share),
            (Some(0.65), Some(1.6), Some(18.5))
        );
    }
}
