//! Einzelne Auszüge erben unberührte Felder von der Spalte.
//! Nummern zählen innerhalb der jeweiligen Gruppe immer von unten.
use super::*;
use crate::app::{bold, TEAL};
use eframe::egui::{ComboBox, DragValue, Ui};

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Drawer {
    pub(super) pull: Option<u16>,
    pub(super) height: Option<u16>,
    pub(super) style: Option<Grip>,
    // 0 = automatisch zentrieren, None = seitliche Vorgabe der Spalte.
    pub(super) x: Option<u16>,
}
impl Drawer {
    fn valid(self) -> bool {
        self != Self::default()
            && self.pull.is_none_or(|v| (10..=90).contains(&v))
            && self.height.is_none_or(|v| (5..=95).contains(&v))
            && self.x.is_none_or(|v| v == 0 || (5..=95).contains(&v))
    }
    pub(super) fn travel(self, b: &Bay) -> u16 {
        self.pull.unwrap_or(b.pull)
    }
    pub(super) fn height(self, b: &Bay) -> u16 {
        self.height.unwrap_or(b.handle)
    }
    pub(super) fn style(self, b: &Bay) -> Option<Grip> {
        self.style.or(b.grip).filter(|s| *s != Grip::Auto)
    }
    pub(super) fn x(self, b: &Bay) -> Option<u16> {
        self.x.or(b.grip_x).filter(|&x| x != 0)
    }
}
impl Bay {
    pub(super) fn drawer(&self, n: u8) -> Drawer {
        self.drawers.get(&n).copied().unwrap_or_default()
    }
    pub(super) fn setback(&self, n: u8) -> u16 {
        self.setbacks.get(&n).copied().unwrap_or_default()
    }
    pub(super) fn set_drawer(&mut self, n: u8, settings: Drawer) {
        if settings == Drawer::default() {
            self.drawers.remove(&n);
        } else {
            self.drawers.insert(n, settings);
        }
    }
    pub(super) fn set_setback(&mut self, n: u8, mm: u16) {
        if mm == 0 {
            self.setbacks.remove(&n);
        } else {
            self.setbacks.insert(n, mm);
        }
    }
    pub(super) fn check_parts(&self, depth: f64) -> Result<(), String> {
        let (s, k) = self.counts();
        if self
            .drawers
            .iter()
            .any(|(&n, row)| n == 0 || n as usize > k || !row.valid())
        {
            return Err(
                "Individuelle Schublade prüfen oder zuerst auf Spaltenwerte zurücksetzen.".into(),
            );
        }
        if self
            .setbacks
            .iter()
            .any(|(&n, &mm)| n == 0 || n as usize > s || mm == 0 || f64::from(mm) + 20. > depth)
        {
            return Err(
                "Regalboden und Rücksprung prüfen. Mindestens 20 mm Bodentiefe belassen.".into(),
            );
        }
        Ok(())
    }
    pub(super) fn min_rows(&self, drawers: bool) -> usize {
        if drawers {
            self.drawers.keys().next_back()
        } else {
            self.setbacks.keys().next_back()
        }
        .copied()
        .unwrap_or(0) as usize
    }
    pub(super) fn adjustable_travel(&self) -> bool {
        self.drawers.values().filter(|v| v.pull.is_some()).count() < self.counts().1
    }
}

fn percent(ui: &mut Ui, label: &str, value: &mut Option<u16>, parent: u16, min: u16) {
    ui.horizontal_wrapped(|ui| {
        let mut current = value.map_or(parent, |v| if v == 0 { 50 } else { v });
        ui.label(label);
        if ui
            .add(
                DragValue::new(&mut current)
                    .range(min..=100 - min)
                    .suffix(" %"),
            )
            .changed()
        {
            *value = Some(current);
        }
        if value.is_some() {
            if ui.small_button("Wie Spalte").clicked() {
                *value = None;
            }
        } else {
            ui.small("Spalte");
        }
    });
}

fn drawer(ui: &mut Ui, b: &mut Bay, n: u8, depth: f64) {
    let mut row = b.drawer(n);
    let initial = row;
    ui.horizontal_wrapped(|ui| {
        ui.label("Griff");
        let text = match row.style {
            Some(s) => s.label(false).to_owned(),
            None => format!("Spalte · {}", b.grip.unwrap_or(Grip::Auto).label(false)),
        };
        ComboBox::from_id_salt("Griff")
            .selected_text(text)
            .width(160.)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut row.style, None, "Wie Spalte");
                for s in [Grip::Auto, Grip::Waagrecht, Grip::Senkrecht, Grip::Knopf] {
                    ui.selectable_value(&mut row.style, Some(s), s.label(false));
                }
            });
    });
    percent(ui, "Griffhöhe", &mut row.height, b.handle, 5);
    percent(ui, "Von links", &mut row.x, b.grip_x.unwrap_or(50), 5);
    percent(ui, "Auszugsweg", &mut row.pull, b.pull, 10);
    ui.horizontal_wrapped(|ui| {
        ui.small(format!(
            "Auszug {:.0} mm",
            f64::from(row.travel(b)) * depth / 100.
        ));
        if row != Drawer::default() && ui.small_button("Alles wie Spalte").clicked() {
            row = Drawer::default();
        }
    });
    if initial != row {
        b.set_drawer(n, row);
    }
}

pub(super) fn panel(
    ui: &mut Ui,
    b: &mut Bay,
    d: f64,
    depth: f64,
    opened: &mut bool,
    space: reihen::Space,
) {
    let (s, k) = b.counts();
    if s + k == 0 {
        return;
    }
    let id = ui.id().with("Einzelteil");
    let mut selected = ui
        .data(|data| data.get_temp::<(bool, u8)>(id))
        .unwrap_or((k > 0, 1));
    edit(ui, b, d, depth, opened, &mut selected, space);
    ui.data_mut(|data| data.insert_temp(id, selected));
}
pub(super) fn edit(
    ui: &mut Ui,
    b: &mut Bay,
    d: f64,
    depth: f64,
    opened: &mut bool,
    current: &mut (bool, u8),
    space: reihen::Space,
) {
    let (s, k) = b.counts();
    if s + k == 0 {
        return;
    }
    let mut selected = *current;
    if selected.1 as usize > if selected.0 { k } else { s } {
        selected = (k > 0, 1);
    }
    if reihen::menu(ui, b, space, &mut selected, opened) {
        *current = selected;
        return;
    }
    for (drawers, count, title) in [(true, k, "Schublade"), (false, s, "Regalboden")] {
        if count == 0 {
            continue;
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(bold(title, 13.).color(TEAL));
            for n in 1..=count as u8 {
                let custom = if drawers {
                    b.drawers.contains_key(&n)
                } else {
                    b.setbacks.contains_key(&n)
                };
                let name = if custom {
                    format!("{n}•")
                } else {
                    n.to_string()
                };
                if ui
                    .selectable_value(&mut selected, (drawers, n), name)
                    .clicked()
                {
                    *opened = drawers || b.doors();
                }
            }
        });
    }
    *current = selected;
    let (drawers, n) = selected;
    ui.push_id(selected, |ui| {
        if drawers {
            let old = b.drawer(n);
            drawer(ui, b, n, d);
            if old != b.drawer(n) {
                *opened = true;
            }
        } else {
            let mut mm = b.setback(n);
            ui.horizontal_wrapped(|ui| {
                ui.label("Rücksprung");
                ui.add(
                    DragValue::new(&mut mm)
                        .range(0..=(depth - 20.).max(0.) as u16)
                        .suffix(" mm"),
                )
                .on_hover_text("Abstand hinter der Vorderkante des Standardbodens");
                if mm != 0 && ui.small_button("Zurücksetzen").clicked() {
                    mm = 0;
                }
            });
            ui.small(format!("Bodentiefe {:.1} mm", depth - f64::from(mm)));
            if mm != b.setback(n) {
                b.set_setback(n, mm);
                *opened = b.doors();
            }
        }
    });
}
