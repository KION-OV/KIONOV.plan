//! BIM-11 · Auswahl per Klick auf die Kante und Griffe an den Ecken der
//! Kontur. Das Ziehen eines Griffs endet als ein Auftrag `kontur`.
use super::{Auftrag, Ziel};
use crate::app::{Plan, Tool, TEAL, WHITE};
use crate::kern::Pt;
use eframe::egui::*;

/// Fangweite eines Griffs und der Kante in Bildpunkten.
const GRIFF: f32 = 11.;
const KANTE: f32 = 6.;

fn abstand(p: Pt, a: Pt, b: Pt) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let l = dx * dx + dy * dy;
    let t = if l < 1e-18 { 0. } else { (((p.x - a.x) * dx + (p.y - a.y) * dy) / l).clamp(0., 1.) };
    ((p.x - a.x - t * dx).powi(2) + (p.y - a.y - t * dy).powi(2)).sqrt()
}

/// Kontur mit verschobener Ecke `i`. Ein achsparalleles Rechteck bleibt
/// eines: Die beiden Nachbarecken wandern mit.
pub(crate) fn ziehen(k: &[Pt], i: usize, nach: Pt) -> Vec<Pt> {
    let n = k.len();
    let mut out = k.to_vec();
    if i >= n {
        return out;
    }
    let alt = k[i];
    let rechteck = n == 4
        && (0..4).all(|j| {
            let (a, b) = (k[j], k[(j + 1) % 4]);
            (a.x - b.x).abs() < 1e-9 || (a.y - b.y).abs() < 1e-9
        });
    out[i] = nach;
    if rechteck {
        for j in [(i + 3) % 4, (i + 1) % 4] {
            if (k[j].x - alt.x).abs() < 1e-9 {
                out[j].x = nach.x;
            } else {
                out[j].y = nach.y;
            }
        }
    }
    out
}

impl Plan {
    /// Kontur des Ziels, wenn es im aktiven Geschoss zu sehen ist.
    pub(crate) fn teilgeschoss_kontur_von(&self, z: Ziel) -> Option<(String, Vec<Pt>)> {
        let e = self.book.index();
        let m = &self.book.teilebenen;
        match z {
            Ziel::Teil(id) => m.teile.get(&id).filter(|t| t.ebene == e).map(|t| (t.kennung(), t.kontur.clone())),
            Ziel::Bereich(id) => m
                .bereiche
                .get(&id)
                .filter(|b| b.ebene <= e && e <= b.bis)
                .map(|b| (b.kennung(), b.kontur.clone())),
        }
    }

    /// Halbebene oder Bereich, dessen Kante am Punkt liegt.
    pub(crate) fn teilgeschoss_an_kante(&self, q: Pt) -> Option<Ziel> {
        let tol = (KANTE / self.scale.max(1e-3)) as f64;
        let e = self.book.index();
        let m = &self.book.teilebenen;
        let nah = |k: &[Pt]| (0..k.len()).any(|i| abstand(q, k[i], k[(i + 1) % k.len()]) <= tol);
        m.teile_auf(e)
            .find(|t| nah(&t.kontur))
            .map(|t| Ziel::Teil(t.id))
            .or_else(|| {
                m.bereiche
                    .values()
                    .find(|b| b.ebene <= e && e <= b.bis && nah(&b.kontur))
                    .map(|b| Ziel::Bereich(b.id))
            })
    }

    /// Wählt eine Halbebene oder einen Bereich und meldet die Bedienung.
    pub(crate) fn teilgeschoss_waehlen(&mut self, z: Option<Ziel>) {
        self.teilg.griff = None;
        self.teilg.wahl = z.filter(|z| self.teilgeschoss_kontur_von(*z).is_some());
        if let Some((kennung, _)) = self.teilg.wahl.and_then(|z| self.teilgeschoss_kontur_von(z)) {
            // Der Klick auf die Kante meint den Bereich, nicht die Decke darunter.
            self.decke.gewaehlt = None;
            self.decke.fenster = false;
            self.note(
                format!("{kennung} gewählt · Griffe ziehen ändert die Kontur · Entf entfernt · Rechtsklick für mehr"),
                false,
            );
        }
    }

    /// Auswahl und Griffe im Auswahlwerkzeug. `bauteil` sagt, ob am Zeiger
    /// ein Bauteil liegt. Dann hat das Bauteil Vorrang. Liefert `true`,
    /// wenn die Eingabe verbraucht ist.
    pub(crate) fn teilgeschoss_wahl(&mut self, ui: &Ui, resp: &Response, q: Pt, bauteil: bool) -> bool {
        if self.tool != Tool::Select || self.perspective {
            self.teilg.wahl = None;
            self.teilg.griff = None;
            return false;
        }
        let aktuell = self.teilg.wahl.and_then(|z| self.teilgeschoss_kontur_von(z).map(|(_, k)| (z, k)));
        if aktuell.is_none() {
            self.teilg.wahl = None;
            self.teilg.griff = None;
        }
        if let Some((z, k)) = aktuell {
            if resp.drag_started_by(PointerButton::Primary) {
                // Der Zug beginnt erst nach einigen Bildpunkten. Der Griff
                // zählt deshalb vom Druckpunkt aus.
                let tol = (GRIFF / self.scale.max(1e-3)) as f64;
                let weg = ui.input(|i| i.pointer.press_origin().zip(i.pointer.interact_pos()));
                let start = weg.map_or(q, |(a, b)| {
                    Pt::new(q.x + ((a.x - b.x) / self.scale) as f64, q.y + ((a.y - b.y) / self.scale) as f64)
                });
                self.teilg.griff = k
                    .iter()
                    .enumerate()
                    .map(|(i, p)| (i, p.dist(start)))
                    .filter(|(_, d)| *d <= tol)
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|(i, _)| (i, k[i]));
            }
            if let Some((i, _)) = self.teilg.griff {
                if resp.dragged_by(PointerButton::Primary) {
                    self.teilg.griff = Some((i, q));
                }
                if resp.drag_stopped() {
                    if let Some((i, p)) = self.teilg.griff.take() {
                        if p.dist(k[i]) > 1e-6 {
                            self.teilgeschoss_auftrag(Auftrag::Kontur { ziel: z, kontur: ziehen(&k, i, p) });
                        }
                    }
                }
                return true;
            }
            if !ui.ctx().wants_keyboard_input() {
                if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Delete)) {
                    self.teilg.wahl = None;
                    self.teilgeschoss_auftrag(Auftrag::Entfernen { ziel: z });
                    return true;
                }
                if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
                    self.teilg.wahl = None;
                    return true;
                }
            }
        }
        if resp.clicked() {
            let treffer = if bauteil { None } else { self.teilgeschoss_an_kante(q) };
            if treffer != self.teilg.wahl {
                self.teilgeschoss_waehlen(treffer);
            }
            return treffer.is_some();
        }
        false
    }

    /// Gewählte Kontur mit Griffen, beim Ziehen die neue Lage.
    pub(crate) fn teilgeschoss_griffe_zeichnen(&self, p: &Painter, map: &dyn Fn(Pt) -> Pos2) {
        let Some((_, k)) = self.teilg.wahl.and_then(|z| self.teilgeschoss_kontur_von(z)) else {
            return;
        };
        let k = match self.teilg.griff {
            Some((i, nach)) => ziehen(&k, i, nach),
            None => k,
        };
        let ring: Vec<Pos2> = k.iter().map(|a| map(*a)).collect();
        p.add(Shape::closed_line(ring.clone(), Stroke::new(2.4f32, TEAL)));
        for (i, at) in ring.iter().enumerate() {
            let zieht = self.teilg.griff.is_some_and(|(j, _)| j == i);
            let r = Rect::from_center_size(*at, Vec2::splat(if zieht { 10. } else { 8. }));
            p.rect(r, 1, if zieht { TEAL } else { WHITE }, Stroke::new(1.6f32, TEAL), StrokeKind::Middle);
        }
        if let Some((i, nach)) = self.teilg.griff {
            let (a, b) = (k[(i + k.len() - 1) % k.len()], k[(i + 1) % k.len()]);
            let text = format!("{:.2} · {:.2} m", nach.dist(a), nach.dist(b)).replace('.', ",");
            crate::flaeche::tag(p, p.clip_rect(), map(nach) + vec2(14., 16.), &text, TEAL);
        }
    }
}
