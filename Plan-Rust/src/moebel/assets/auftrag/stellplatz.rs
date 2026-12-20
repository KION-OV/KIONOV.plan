//! Relative Befehle in den lokalen Möbelachsen. Alle Versätze gelten vor
//! der Drehung, die Drehachse geht durch den neuen Mittelpunkt.
use super::*;

pub(super) fn hint(it: bool) -> String {
    tr(
        it,
        "Stellplatz angeben, z. B. „Dieses Möbel 20 cm nach links“.",
        "Indica la posizione, ad esempio “Questo mobile 20 cm a sinistra”.",
    )
    .into()
}

pub(super) fn verb(line: &str) -> (&str, &str) {
    let line = line
        .strip_prefix("bitte ")
        .or_else(|| line.strip_prefix("per favore "))
        .unwrap_or(line);
    if let Some((v, rest)) = line.split_once(' ') {
        if rest.starts_with("diese spalte ") || rest.starts_with("questa colonna ") {
            return ("", line);
        }
        if matches!(
            v,
            "verschiebe" | "schiebe" | "drehe" | "dreh" | "sposta" | "ruota"
        ) {
            for article in ["den ", "die ", "das ", "la ", "il ", "lo ", "l'"] {
                if let Some(s) = rest.strip_prefix(article) {
                    return (v, s);
                }
            }
            return (v, rest);
        }
    }
    ("", line)
}
pub(super) fn compatible(verb: &str, [x, y, r]: [i32; 3]) -> bool {
    match verb {
        "" => true,
        "drehe" | "dreh" | "ruota" => r != 0 && x == 0 && y == 0,
        _ => x != 0 || y != 0,
    }
}
pub(super) fn split(rest: &str) -> Option<(&str, &str)> {
    // „Schlafen 1“ gehört zum Raum. Nur ein vollständiger Auftrag beendet ihn.
    for i in std::iter::once(0).chain(rest.match_indices(' ').map(|(i, _)| i + 1)) {
        if parse(&rest[i..]).is_some() {
            return Some((rest[..i].trim_end(), &rest[i..]));
        }
    }
    None
}
fn number(s: &str) -> Option<i32> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok().filter(|n| (1..=12000).contains(n))
}
fn part(text: &str) -> Option<(usize, i32)> {
    let text = text
        .strip_prefix("um ")
        .or_else(|| text.strip_prefix("di "))
        .unwrap_or(text);
    let i = text.find(|c: char| !c.is_ascii_digit())?;
    let n = number(&text[..i])?;
    let (unit, direction) = text[i..].trim_start().split_once(' ')?;
    let v = match unit {
        "mm" | "millimeter" | "millimetri" => n,
        "cm" | "zentimeter" | "centimetri" => n * 10,
        "m" | "meter" | "metri" | "metro" => n * 1000,
        "grad" | "gradi" if n <= 359 => {
            return match direction {
                "nach rechts" | "im uhrzeigersinn" | "rechts" | "a destra" | "in senso orario" => {
                    Some((2, n))
                }
                "nach links"
                | "gegen den uhrzeigersinn"
                | "links"
                | "a sinistra"
                | "in senso antiorario" => Some((2, -n)),
                _ => None,
            }
        }
        _ => return None,
    };
    if v > 12000 {
        return None;
    }
    match direction {
        "nach links" | "links" | "a sinistra" => Some((0, -v)),
        "nach rechts" | "rechts" | "a destra" => Some((0, v)),
        "nach vorne" | "nach vorn" | "vor" | "in avanti" | "avanti" => Some((1, v)),
        "nach hinten" | "zurück" | "indietro" => Some((1, -v)),
        _ => None,
    }
}
pub(super) fn parse(text: &str) -> Option<[i32; 3]> {
    let mut delta = [0; 3];
    for clause in text.split(" und ").flat_map(|s| s.split(" e ")) {
        let (axis, v) = part(clause)?;
        if delta[axis] != 0 || delta[2] != 0 {
            return None;
        }
        delta[axis] = v;
    }
    Some(delta)
}
pub(super) fn change(delta: [i32; 3]) -> Change {
    Change {
        stellplatz: Some(delta),
        ..Default::default()
    }
}
pub(super) fn shift(piece: &mut Piece, [x, y, r]: [i32; 3]) {
    let a = piece.axis();
    piece.centre = piece.centre + a * (f64::from(x) / 1000.) + normal(a) * (f64::from(y) / 1000.);
    if r != 0 {
        piece.angle = (piece.angle + f64::from(r).to_radians()).rem_euclid(std::f64::consts::TAU);
    }
    piece.automatic = false;
}
impl Target {
    pub(super) fn check_position(&self, p: &Plan, next: &Piece) -> R<()> {
        if self.piece.centre == next.centre && self.piece.angle == next.angle {
            return Ok(());
        }
        p.with_cabinet_room(&self.piece, self.it, |room, d, b| {
            let items = &b.volumes.furniture;
            if let Err(reason) = room.check(next, d, b, items, false) {
                if let Some(hit) = room.opening_conflict(next, d, b, items) {
                    return Err(hit.message(self.it));
                }
                return Err(if self.it {
                    "Posizione fuori dal locale o spazio insufficiente.".into()
                } else {
                    reason.into()
                });
            }
            Ok(())
        })
    }
    pub(super) fn position(&self) -> String {
        let f = &self.piece;
        let [w, d, h] = f.size.map(|n| n * 1000.);
        format!(
            "{} · {w:.0} × {d:.0} × {h:.0} mm · {} X {:.0} / Y {:.0} mm · {:.1}°",
            f.name(),
            tr(self.it, "Mitte", "Centro"),
            f.centre.x * 1000.,
            f.centre.y * 1000.,
            f.angle.to_degrees().rem_euclid(360.)
        )
    }
    pub(super) fn relocate(&self, p: &mut Plan, delta: [i32; 3]) -> R<String> {
        let mut next = self.piece.clone();
        shift(&mut next, delta);
        self.store(p, next, self.column)?;
        let mut parts = vec![self.name()];
        for (n, unit, pos, neg) in [
            (
                delta[0],
                "mm",
                tr(self.it, "rechts", "a destra"),
                tr(self.it, "links", "a sinistra"),
            ),
            (
                delta[1],
                "mm",
                tr(self.it, "vor", "avanti"),
                tr(self.it, "zurück", "indietro"),
            ),
            (
                delta[2],
                "°",
                tr(self.it, "im Uhrzeigersinn", "in senso orario"),
                tr(self.it, "gegen den Uhrzeigersinn", "in senso antiorario"),
            ),
        ] {
            if n != 0 {
                parts.push(format!(
                    "{} {unit} {}",
                    n.abs(),
                    if n > 0 { pos } else { neg }
                ));
            }
        }
        Ok(parts.join(" · "))
    }
}

use crate::app::{RED, TEAL};
use eframe::egui::{vec2, DragValue, Sense, Ui};

pub(super) struct Panel {
    distance: i32,
    degrees: i32,
    floor: Option<(u64, Vec<Pt>, Vec<[Pt; 4]>)>,
}
impl Default for Panel {
    fn default() -> Self {
        Self {
            distance: 100,
            degrees: 90,
            floor: None,
        }
    }
}
impl Panel {
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        p: &Plan,
        old: &Piece,
        f: &mut Piece,
        invalid: bool,
    ) {
        ui.small(format!(
            "Mitte X {:.0} / Y {:.0} mm · {:.1}°",
            f.centre.x * 1000.,
            f.centre.y * 1000.,
            f.angle.to_degrees().rem_euclid(360.)
        ));
        ui.horizontal_wrapped(|ui| {
            ui.add(
                DragValue::new(&mut self.distance)
                    .range(1..=12000)
                    .suffix(" mm"),
            );
            ui.spacing_mut().item_spacing.x = 3.;
            let mm = self.distance;
            for (name, delta) in [
                ("Links", [-mm, 0, 0]),
                ("Rechts", [mm, 0, 0]),
                ("Vor", [0, mm, 0]),
                ("Zurück", [0, -mm, 0]),
            ] {
                if ui
                    .small_button(name)
                    .on_hover_text("Blick auf die Möbelfront · Pfeil zeigt nach vorn")
                    .clicked()
                {
                    shift(f, delta);
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.add(DragValue::new(&mut self.degrees).range(1..=359).suffix("°"));
            for (name, sign) in [("Links drehen", -1), ("Rechts drehen", 1)] {
                if ui.button(name).clicked() {
                    shift(f, [0, 0, sign * self.degrees]);
                }
            }
        });
        if (f.centre != old.centre || f.angle != old.angle || f.automatic != old.automatic)
            && ui.small_button("Stellplatz zurücksetzen").clicked()
        {
            f.centre = old.centre;
            f.angle = old.angle;
            f.automatic = old.automatic;
        }
        let epoch = p.revision.epoch();
        if self.floor.as_ref().is_none_or(|(e, _, _)| *e != epoch) {
            self.floor = p
                .with_cabinet_room(old, false, |room, _, b| {
                    let others = b
                        .volumes
                        .furniture
                        .iter()
                        .filter(|o| {
                            o.level == old.level && o.id != old.id && room.contains(o.centre)
                        })
                        .map(Piece::ring)
                        .collect();
                    Ok((epoch, room.room.punkte.clone(), others))
                })
                .ok();
        }
        if let Some((_, room, others)) = &self.floor {
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 120.), Sense::hover());
            let mut min = f.centre;
            let mut max = f.centre;
            for pt in room.iter().copied().chain(f.ring()) {
                min.x = min.x.min(pt.x);
                min.y = min.y.min(pt.y);
                max.x = max.x.max(pt.x);
                max.y = max.y.max(pt.y);
            }
            let scale = ((r.width() - 16.) / (max.x - min.x) as f32)
                .min((r.height() - 16.) / (max.y - min.y) as f32)
                .max(0.01);
            let xy = |pt: Pt| {
                let v = pt - (min + max) * 0.5;
                r.center() + vec2(v.x as f32, v.y as f32) * scale
            };
            let pen = ui.painter_at(r);
            pen.rect_filled(r, 5., Color32::from_rgb(245, 247, 247));
            pen.add(Shape::closed_line(
                room.iter().copied().map(xy).collect(),
                Stroke::new(1.3_f32, Color32::from_gray(111)),
            ));
            for ring in others {
                pen.add(Shape::convex_polygon(
                    ring.map(xy).to_vec(),
                    Color32::from_gray(210),
                    Stroke::NONE,
                ));
            }
            pen.add(Shape::closed_line(
                old.ring().map(xy).to_vec(),
                Stroke::new(1_f32, Color32::from_gray(130)),
            ));
            let col = if invalid { RED } else { TEAL };
            let ring = f.ring().map(xy);
            pen.add(Shape::convex_polygon(
                ring.to_vec(),
                col.gamma_multiply(0.2),
                Stroke::new(1_f32, col),
            ));
            pen.line_segment([ring[2], ring[3]], Stroke::new(3_f32, col));
            let front = normal(f.axis());
            pen.arrow(
                xy(f.centre),
                vec2(front.x as f32, front.y as f32) * 14.,
                Stroke::new(1.4_f32, col),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn schrank_stellplatz_achsen() {
        assert_eq!(
            parse("20 cm nach links und 8mm nach vorn und 15 grad im uhrzeigersinn"),
            Some([-200, 8, 15])
        );
        assert_eq!(
            parse("di 3 cm a destra e 100 mm indietro e 45 gradi in senso antiorario"),
            Some([30, -100, -45])
        );
        for bad in [
            "0 cm links",
            "20 nach links",
            "90 grad",
            "200 cm nach links und 3 cm nach rechts",
            "45 grad nach links und 1 cm vor",
            "3 cm links oder rechts",
            "-1 mm vor",
            "2 5 cm vor",
            "1 cm links?",
            "360 grad rechts",
            "999999 m links",
        ] {
            assert_eq!(parse(bad), None, "{bad}");
        }
        for spec in ALL {
            let mut f = Piece::preset(spec, "test".into());
            f.angle = std::f64::consts::FRAC_PI_2;
            let old = f.clone();
            shift(&mut f, [-20, 150, -90]);
            assert!(f.centre.dist(old.centre + Pt::new(-0.15, -0.02)) < 1e-8);
            assert!(f.angle.abs() < 1e-8);
            assert_eq!(old.asset, f.asset);
        }
    }
    #[test]
    fn schrank_stellplatz_hanghaus() -> R<()> {
        let c = eframe::egui::Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.furniture_demo()?;
        let f = p
            .book
            .volumes
            .furniture
            .iter()
            .find(|f| f.name() == "Sessel Fjord")
            .ok_or("Kein Sessel")?
            .clone();
        let before = p.book.volumes.furniture.clone();
        let pick = Pick::surface(&f, f.centre);
        let name = p.select_cabinet_pick(Some(pick.clone()), false).unwrap();
        assert!(!name.contains("Spalte"));
        for line in [
            "Dieser Sessel 4 Schubladen",
            "Diese Bank 20 cm vor",
            "Drehe diesen Sessel 2 cm vor",
            "Dieser Sessel Spalte 1 Maße",
            "Dieser Sessel 90 Grad?",
        ] {
            assert!(
                matches!(
                    p.cabinet_task_at(line, true, Some(pick.clone())),
                    Some(Task::Done(Err(_)))
                ),
                "{line}"
            );
        }
        let Some(Task::Astra(t)) = p.cabinet_task_at(
            "Schiebe diesen Sessel um 10 cm nach vorne.",
            true,
            Some(pick.clone()),
        ) else {
            panic!()
        };
        assert!(!t.payload().contains("Sessel"));
        assert!(t.apply(&mut p, change([0, -100, 0])).is_err());
        let mut extra = change([0, 100, 0]);
        extra.boeden = Some(1);
        assert!(t.apply(&mut p, extra).is_err());
        assert_eq!(before, p.book.volumes.furniture);
        for clause in [
            "10 cm nach vorne",
            "20 cm nach links",
            "10 cm nach rechts",
            "90 Grad nach rechts",
            "5 cm nach links und 15 Grad im Uhrzeigersinn",
        ] {
            let line = format!("Sessel im EG Wohnen {clause}");
            let Some(Task::Done(out)) = p.cabinet_task(&line, false) else {
                panic!("{line}")
            };
            if clause.starts_with("5 cm") {
                assert!(out.unwrap_err().contains("Raumkante"));
                assert_eq!(before, p.book.volumes.furniture);
                assert!(p.cabinet_step().is_none());
            } else {
                out?;
                assert_ne!(before, p.book.volumes.furniture);
                assert!(t.valid(&p).is_err());
                assert_eq!(p.cabinet_step().unwrap().1, 0);
                p.undo_cabinet(false)?;
                assert_eq!(before, p.book.volumes.furniture);
            }
        }
        let Some(Task::Done(out)) = p.cabinet_task_at(
            "Sposta questa poltrona di 20 cm a sinistra",
            false,
            Some(pick),
        ) else {
            panic!()
        };
        assert!(out?.contains("200 mm a sinistra"));
        let moved = p
            .book
            .volumes
            .furniture
            .iter()
            .find(|o| o.id == f.id)
            .unwrap();
        assert!(moved.centre.dist(f.centre - f.axis() * 0.2) < 1e-8);
        assert!(!moved.automatic);
        let saved = serde_json::to_string(moved).unwrap();
        assert_eq!(&serde_json::from_str::<Piece>(&saved).unwrap(), moved);
        Ok(())
    }
}
