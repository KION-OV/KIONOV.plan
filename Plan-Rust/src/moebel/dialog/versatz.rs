use super::*;
use std::time::{Duration, Instant};
impl Plan {
    pub(crate) fn show_reflow(&mut self, change: Reflow) {
        if change.is_empty() {
            return;
        }
        self.follow_cabinet_positions(&change, false);
        self.note(change.summary(false), !change.blocked.is_empty());
        self.furnishing.recent = Some((self.revision.epoch(), Instant::now(), change));
    }
    pub(crate) fn furniture_marks(&self, p: &Painter, ix: usize, origin: Pos2, k: f32) {
        self.draw_cabinet_focus(p, ix, origin, k);
        let Some((epoch, start, v)) = &self.furnishing.recent else {
            return;
        };
        if *epoch != self.revision.epoch() {
            return;
        }
        if let Some(time) = Duration::from_secs(8).checked_sub(start.elapsed()) {
            v.overlay(p, &self.book, ix, |a| {
                origin + vec2(a.x as f32, a.y as f32) * k
            });
            p.ctx().request_repaint_after(time);
        }
    }
}
impl Reflow {
    pub(super) fn overlay(&self, p: &Painter, book: &Book, ix: usize, pos: impl Fn(Pt) -> Pos2) {
        let draw = |f: &Piece, color: Color32| {
            p.add(Shape::closed_line(
                f.ring().map(&pos).to_vec(),
                Stroke::new(2_f32, color),
            ));
        };
        let clip = p.clip_rect().shrink(8.);
        let mut lengths = Vec::new();
        let mut hovered = None;
        let pointer = p.ctx().pointer_hover_pos().filter(|pt| clip.contains(*pt));
        for (a, b) in &self.moves {
            if a.ix(book) != Some(ix) {
                continue;
            }
            draw(a, SUB);
            draw(b, TEAL);
            let start = pos(a.centre);
            let end = pos(b.centre);
            p.arrow(start, end - start, Stroke::new(2_f32, TEAL));
            if clip.contains(end) {
                let mm = (a.centre.dist(b.centre) * 1000.).round() as u64;
                lengths.push(mm);
                if pointer.is_some_and(|pt| pt.distance(end) < 12.) {
                    hovered = Some(format!("{} · {mm} mm", a.name()));
                }
            }
        }
        if !lengths.is_empty() {
            let label = hovered.unwrap_or_else(|| movement_label(&mut lengths));
            let galley = p.layout_no_wrap(label, crate::app::sem(12.), WHITE);
            let size = galley.size();
            let axis = book.section.map(|s| (pos(s.a), pos(s.b)));
            for corner in [
                clip.left_bottom() - vec2(0., size.y),
                clip.left_top(),
                clip.right_bottom() - size,
                clip.right_top() - vec2(size.x, 0.),
            ] {
                let bounds = Rect::from_min_size(corner, size);
                if !clip.expand(1.).contains_rect(bounds) {
                    continue;
                }
                if let Some((a, b)) = axis {
                    let v = b - a;
                    let midpoint = bounds.center() - a;
                    let clearance = (midpoint.x * v.y - midpoint.y * v.x).abs();
                    if clearance
                        <= (size.x * v.y.abs() + size.y * v.x.abs()) * 0.5 + 16. * v.length()
                    {
                        continue;
                    }
                }
                p.rect_filled(bounds.expand(3.), 3., TEAL);
                p.galley(corner, galley, WHITE);
                break;
            }
        }
        for (a, _) in &self.blocked {
            if a.ix(book) == Some(ix) {
                draw(a, RED);
                p.circle_filled(pos(a.centre), 8., RED);
                p.text(
                    pos(a.centre),
                    Align2::CENTER_CENTER,
                    "!",
                    crate::app::sem(13.),
                    WHITE,
                );
            }
        }
    }
}
fn movement_label(mm: &mut [u64]) -> String {
    mm.sort_unstable();
    let mut groups = Vec::new();
    for group in mm.chunk_by(|a, b| a == b) {
        groups.push(if group.len() == 1 {
            format!("{} mm", group[0])
        } else {
            format!("{} × {} mm", group.len(), group[0])
        });
        if groups.len() > 3 {
            return format!("{} Möbel verschoben", mm.len());
        }
    }
    groups.join(" · ")
}
#[test]
fn hanghaus_verschiebungen_gruppiert() {
    assert_eq!(movement_label(&mut [400, 400, 400]), "3 × 400 mm");
    assert_eq!(movement_label(&mut [525, 402]), "402 mm · 525 mm");
    assert_eq!(movement_label(&mut [1, 2, 3, 4]), "4 Möbel verschoben");
}
impl Panel {
    pub(super) fn repair_bar(&mut self, ui: &mut Ui, p: &mut Plan) {
        let Some((epoch, ix, v)) = self.solution.take() else {
            return;
        };
        if epoch != p.revision.epoch() || ix != p.book.index() {
            self.notify(Err("Plan geändert. Stellplätze erneut prüfen.".into()));
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(bold(
                format!("{} verschiebbar · {} offen", v.moves.len(), v.blocked.len()),
                14.,
            ));
            if !v.moves.is_empty()
                && ui
                    .add(
                        Button::new(RichText::new("Umstellen").color(WHITE))
                            .fill(crate::app::HAUPT),
                    )
                    .clicked()
            {
                let mut out = p.book.clone();
                let result = v
                    .apply(&mut out, false)
                    .and_then(|_| p.set_pieces(out.volumes.furniture));
                if result.is_ok() {
                    self.notify(Ok(v.summary(false)));
                    p.show_reflow(v);
                } else {
                    self.notify(result.map(|_| String::new()))
                }
            } else if ui.button("Abbrechen").clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                if let Some((f, _)) = v.blocked.first() {
                    self.selected = Some(f.id.clone());
                }
                self.notify(Ok("Stellplätze unverändert.".into()))
            } else {
                self.solution = Some((epoch, ix, v))
            }
        });
    }
}
