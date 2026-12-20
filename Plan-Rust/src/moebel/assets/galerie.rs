use super::katalog::GROUPS;
use super::*;
use crate::app::{bold, INK, RED, SUB, TEAL, WHITE};
use eframe::egui::*;
use std::collections::HashMap;
pub(in crate::moebel) enum Outcome {
    Stay,
    Workshop,
    Back,
    Apply(Piece),
}
pub(in crate::moebel) struct Gallery {
    pub(in crate::moebel) piece: Piece,
    editing: bool,
    epoch: u64,
    pub(in crate::moebel) message: String,
    filter: String,
    group: usize,
    pub(super) bay: usize,
    pub(super) opened: bool,
    pub(super) boards_open: bool,
    yaw: f32,
    pitch: f32,
    thumbs: HashMap<usize, TextureHandle>,
    preview: Option<(Piece, Option<usize>, [f32; 2], TextureHandle)>,
}
fn texture(
    ui: &Ui,
    f: &Piece,
    opened: Option<usize>,
    yaw: f32,
    pitch: f32,
    w: u32,
    h: u32,
) -> TextureHandle {
    let image = vorschau::render(f, opened, yaw, pitch, w, h);
    ui.ctx().load_texture(
        "Möbel",
        ColorImage::from_rgba_unmultiplied([w as usize, h as usize], image.as_raw()),
        TextureOptions::LINEAR,
    )
}
impl Gallery {
    pub(in crate::moebel) fn new(source: Option<Piece>, epoch: u64) -> Self {
        let editing = source.is_some();
        let piece = source.unwrap_or_else(|| {
            Piece::preset(ALL.iter().find(|s| s.key == "N09").unwrap(), String::new())
        });
        Self {
            piece,
            editing,
            epoch,
            message: String::new(),
            group: 0,
            filter: String::new(),
            bay: 0,
            opened: false,
            boards_open: false,
            yaw: 0.54,
            pitch: 0.39,
            thumbs: HashMap::new(),
            preview: None,
        }
    }
    fn select(&mut self, s: &Spec) {
        self.piece.asset = Some(Box::new(Asset::new(s)));
        self.piece.finish = s.finish;
        self.piece.size = s.mm.map(|v| v as f64 / 1000.);
        self.piece.family = s.family;
        self.bay = 0;
        self.opened = false;
        self.boards_open = false;
        self.message.clear();
    }
    pub(super) fn view(&mut self, ui: &mut Ui, height: f32) {
        let (r, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::drag());
        if let Some(a) = self.piece.asset.as_ref() {
            let [w, d, h] = self.piece.size.map(|v| 1000. * v);
            let (_, t, _, _) = a.inside(w, d, h);
            if a.widths(w, t).is_err() {
                ui.painter().text(
                    r.center(),
                    Align2::CENTER_CENTER,
                    "Teilung prüfen",
                    FontId::proportional(14.),
                    RED,
                );
                return;
            }
        }
        if response.dragged() {
            self.yaw += response.drag_delta().x * 0.012;
            self.pitch = (self.pitch + response.drag_delta().y * 0.008).clamp(0.03, 1.53);
        }
        response
            .on_hover_cursor(CursorIcon::Grab)
            .on_hover_text("Ziehen zum Drehen");
        let open = self.opened.then_some(self.bay);
        let camera = [self.yaw, self.pitch];
        if self
            .preview
            .as_ref()
            .is_none_or(|(f, o, a, _)| *f != self.piece || *o != open || *a != camera)
        {
            self.preview = Some((
                self.piece.clone(),
                open,
                camera,
                texture(ui, &self.piece, open, self.yaw, self.pitch, 624, 376),
            ));
        }
        ui.painter()
            .rect_filled(r, 6., Color32::from_rgb(245, 247, 247));
        let p = &self.preview.as_ref().unwrap().3;
        let size = p.size_vec2() * (r.width() / 624.).min(r.height() / 376.);
        ui.painter().image(
            p.id(),
            Rect::from_center_size(r.center(), size),
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            WHITE,
        );
    }
    fn cards(&mut self, ui: &mut Ui, height: f32, items: &[usize]) {
        if items.is_empty() {
            ui.label("Keine passenden Möbel");
            return;
        }
        let width = (ui.available_width() - 12.).max(130.);
        let cols = (width / 165.).floor().max(1.) as usize;
        let card = (width / cols as f32 - 8.).min(220.);
        let rows = items.len().div_ceil(cols);
        ScrollArea::vertical()
            .id_salt(("möbelkarten", self.group, &self.filter))
            .max_height(height)
            .show_rows(ui, 166., rows, |ui, range| {
                for row in range {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.;
                        for &index in items.chunks(cols).nth(row).unwrap() {
                            let s = &ALL[index];
                            let (r, resp) =
                                ui.allocate_exact_size(vec2(card, 166.), Sense::click());
                            let active = self.piece.asset.as_ref().unwrap().key == s.key;
                            if resp
                                .clone()
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .clicked()
                                && !active
                            {
                                self.select(s);
                            }
                            if !ui.is_rect_visible(r) {
                                continue;
                            }
                            let t = self.thumbs.entry(index).or_insert_with(|| {
                                texture(
                                    ui,
                                    &Piece::preset(s, String::new()),
                                    None,
                                    0.56,
                                    0.43,
                                    264,
                                    168,
                                )
                            });
                            let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
                            p.rect_filled(r, 7., WHITE);
                            let cover =
                                Rect::from_min_size(r.min + vec2(2., 2.), vec2(card - 4., 112.));
                            p.rect_filled(cover, 5., Color32::from_rgb(245, 247, 247));
                            let size =
                                t.size_vec2() * (cover.width() / 264.).min(cover.height() / 168.);
                            p.image(
                                t.id(),
                                Rect::from_center_size(cover.center(), size),
                                Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                                WHITE,
                            );
                            p.text(
                                r.min + vec2(9., 124.),
                                Align2::LEFT_CENTER,
                                s.name,
                                crate::app::sem(12.),
                                if active { TEAL } else { INK },
                            );
                            let [w, d, h] = s.mm;
                            p.text(
                                r.min + vec2(9., 146.),
                                Align2::LEFT_CENTER,
                                format!("{w} × {d} × {h}"),
                                FontId::proportional(11.),
                                SUB,
                            );
                            if active || resp.hovered() {
                                p.rect_stroke(
                                    r,
                                    7.,
                                    Stroke::new(if active { 2_f32 } else { 1_f32 }, TEAL),
                                    StrokeKind::Inside,
                                );
                            }
                        }
                    });
                }
            });
    }
    pub(in crate::moebel) fn show(&mut self, ui: &mut Ui, size: Vec2, epoch: u64) -> Outcome {
        let mut outcome = Outcome::Stay;
        let top = ui.cursor().min.y;
        ui.horizontal_wrapped(|ui| {
            if ui.button("‹ Zurück").clicked() {
                outcome = Outcome::Back;
            }
            ui.label(bold("3D-Bibliothek", 18.));
            ui.add(
                TextEdit::singleline(&mut self.filter)
                    .desired_width(162.)
                    .hint_text("Möbel suchen"),
            );
            ComboBox::from_id_salt("gruppe")
                .selected_text(GROUPS[self.group])
                .show_ui(ui, |ui| {
                    for (i, &g) in GROUPS.iter().enumerate() {
                        ui.selectable_value(&mut self.group, i, g);
                    }
                });
            ui.label(format!("{} Modelle", ALL.len()));
        });
        let q = self.filter.to_lowercase();
        let mut items: Vec<_> = ALL
            .iter()
            .enumerate()
            .filter(|(_, s)| {
                if self.group > 0 && GROUPS[self.group] != s.group {
                    return false;
                }
                let mut tags = format!(
                    "{} {} {} {} {} {}",
                    s.key,
                    s.name,
                    s.group,
                    s.terms,
                    s.frame.data().0,
                    s.finish.data().0
                )
                .to_lowercase();
                if s.layout.contains('D')
                    || matches!(s.key, "N11" | "K05" | "R05")
                    || s.form == ReturnDesk
                {
                    tags.push_str(" schubladen auszüge");
                }
                if !s.layout.is_empty() {
                    tags.push_str(" regalböden schrank");
                }
                q.split_whitespace().all(|word| tags.contains(word))
            })
            .map(|(i, _)| i)
            .collect();
        if self.group == 0 && q.is_empty() {
            let picks = [
                "N09", "S06", "E01", "B01", "R09", "C01", "A01", "F01", "K05", "T01", "B12", "N08",
            ];
            items.sort_by_key(|i| {
                picks
                    .iter()
                    .position(|k| *k == ALL[*i].key)
                    .unwrap_or(picks.len())
            });
        }
        ui.separator();
        let right = (size.x * 0.36).clamp(302., 455.);
        let height = (size.y - (ui.cursor().min.y - top) - 10.).max(225.);
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                vec2(size.x - right - 16., height),
                Layout::top_down(Align::Min),
                |ui| {
                    self.cards(ui, height, &items);
                },
            );
            ui.allocate_ui_with_layout(vec2(right, height), Layout::top_down(Align::Min), |ui| {
                ui.set_width(right);
                ui.horizontal_wrapped(|ui| {
                    ui.label(bold(self.piece.name(), 16.));
                    let spec = self.piece.asset.as_ref().unwrap().spec().unwrap();
                    ui.label(RichText::new(spec.key).color(SUB));
                    if ui.small_button("Zurücksetzen").clicked() {
                        self.select(spec);
                    }
                    self.plates_button(ui);
                });
                self.view(ui, (height * 0.34).min(256.));
                let issue = self
                    .piece
                    .asset
                    .as_ref()
                    .unwrap()
                    .validate(&self.piece)
                    .err();
                ui.horizontal_wrapped(|ui| {
                    let label = if self.editing {
                        "Übernehmen"
                    } else {
                        "Im Plan platzieren"
                    };
                    if ui
                        .add_enabled(
                            issue.is_none(),
                            Button::new(bold(label, 13.).color(WHITE))
                                .fill(crate::app::HAUPT)
                                .min_size(vec2(141., 30.)),
                        )
                        .clicked()
                    {
                        if self.epoch != epoch {
                            self.message = "Plan geändert. Auswahl neu öffnen.".into();
                        } else {
                            outcome = Outcome::Apply(self.piece.clone());
                        }
                    }
                    if ui.button("Front").clicked() {
                        self.yaw = 0.;
                        self.pitch = 0.03;
                    }
                    if ui.button("3D").clicked() {
                        self.yaw = 0.54;
                        self.pitch = 0.39;
                    }
                });
                if let Some(msg) = issue {
                    ui.colored_label(RED, msg);
                }
                let remaining = (top + size.y - ui.cursor().min.y - 8.).max(60.);
                ScrollArea::vertical()
                    .id_salt((
                        "parameter",
                        self.boards_open,
                        &self.piece.id,
                        &self.piece.asset.as_ref().unwrap().key,
                    ))
                    .max_height(remaining)
                    .show(ui, |ui| {
                        if !self.message.is_empty() {
                            ui.colored_label(RED, &self.message);
                        }
                        if self.boards_open {
                            if platten::panel(ui, &mut self.piece) {
                                outcome = Outcome::Workshop;
                            }
                        } else {
                            parameter::edit(ui, &mut self.piece, &mut self.bay, &mut self.opened);
                        }
                    });
            });
        });
        outcome
    }
}
