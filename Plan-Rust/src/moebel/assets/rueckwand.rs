//! Stöße sitzen auf der Mitte einer Korpustrennwand. Gespeichert wird
//! die Trennwandnummer von links, nie eine vom Schrank losgelöste X-Koordinate.
use super::*;
#[cfg(test)]
mod tests;
use eframe::egui::{Button, Ui};
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Back {
    #[default]
    Whole,
    Each,
    After(Vec<u8>),
}

#[derive(Debug, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Request {
    Einteilig,
    JeSpalte,
    Nach(Vec<u8>),
    Garnica,
    Wisa,
}

fn axis(widths: &[f64; 10], n: usize, t: f64) -> f64 {
    widths[..n].iter().sum::<f64>() + (n as f64 + 0.5) * t
}

impl Back {
    pub(super) fn whole(&self) -> bool {
        matches!(self, Self::Whole)
    }
    pub(super) fn check(&self, len: usize) -> Result<(), String> {
        let valid = match self {
            Self::Whole => true,
            Self::Each => len > 0,
            Self::After(ids) => {
                !ids.is_empty()
                    && ids.iter().all(|&n| n > 0 && usize::from(n) < len)
                    && ids.windows(2).all(|p| p[0] < p[1])
            }
        };
        if valid {
            Ok(())
        } else {
            Err("Rückwand nur an vorhandenen Trennwänden von links nach rechts teilen.".into())
        }
    }
    fn has(&self, n: usize) -> bool {
        match self {
            Self::Whole => false,
            Self::Each => true,
            Self::After(ids) => ids.contains(&(n as u8)),
        }
    }
    pub(super) fn mirror(&mut self, len: usize) {
        if let Self::After(ids) = self {
            ids.reverse();
            for id in ids {
                *id = len as u8 - *id;
            }
        }
    }
    // Der Stoß bleibt auf der rechten Seite der bisherigen linken Spalte.
    pub(super) fn insert(&mut self, at: usize) {
        if let Self::After(ids) = self {
            for id in ids {
                if usize::from(*id) > at {
                    *id += 1;
                }
            }
        }
    }
    pub(super) fn remove(&mut self, at: usize, len: usize) {
        if let Self::After(ids) = self {
            for id in ids.iter_mut() {
                if usize::from(*id) > at {
                    *id -= 1;
                }
            }
            ids.retain(|&id| id > 0 && usize::from(id) < len);
            ids.dedup();
            if ids.is_empty() {
                *self = Self::Whole;
            }
        }
    }
    pub(super) fn panels(
        &self,
        widths: &[f64; 10],
        len: usize,
        w: f64,
        t: f64,
        mut emit: impl FnMut(usize, f64, f64),
    ) {
        let mut start = 0.;
        let mut first = 1;
        for n in 1..len {
            if self.has(n) {
                let x = axis(widths, n, t);
                emit(first, start, x);
                start = x;
                first = n + 1;
            }
        }
        emit(if first == 1 { 0 } else { first }, start, w)
    }
}

// Erst die kleinste Zahl der Stöße, dann die geringste größte Plattenbreite.
// Bei maximal zehn Spalten kommen höchstens 512 Teilungen in Frage.
fn fit(a: &Asset, [w, d, h]: [f64; 3], garnica: bool) -> Result<Back, String> {
    let n = a.bays.len();
    if !(1..=10).contains(&n) {
        return Err("Schrankspalten prüfen.".into());
    }
    let (_, t, low, high) = a.inside(w, d, h);
    let widths = a.widths(w, t).map_err(|e| e.message(false))?;
    let (limit, _) = werkstatt::back_format(garnica, low, high, a.boards.back(t))?;
    let mut best = None;
    for mask in 0u16..(1 << (n - 1)) {
        let mut left = 0.;
        let mut widest = 0;
        for i in 1..=n {
            if i < n && mask & (1 << (i - 1)) == 0 {
                continue;
            }
            let right = if i < n { axis(&widths, i, t) } else { w };
            let mm = werkstatt::work_mm(right) - werkstatt::work_mm(left);
            widest = widest.max(mm).max((right - left - 1e-8).ceil() as i32);
            left = right;
        }
        if widest <= limit {
            let key = (mask.count_ones(), widest, mask);
            best = Some(best.map_or(key, |prev| std::cmp::min(prev, key)));
        }
    }
    let (_, _, mask) = best.ok_or_else(|| {
        format!(
            "Kein Stoß auf einer Trennwand ermöglicht höchstens {limit} mm Breite. Spalten prüfen."
        )
    })?;
    Ok(if mask == 0 {
        Back::Whole
    } else {
        Back::After(
            (1..n)
                .filter(|i| mask & (1 << (i - 1)) != 0)
                .map(|i| i as u8)
                .collect(),
        )
    })
}

impl Asset {
    pub(super) fn set_back(&mut self, request: Request, size: [f64; 3]) -> Result<(), String> {
        let next = match request {
            Request::Einteilig => Back::Whole,
            Request::JeSpalte => Back::Each,
            Request::Nach(ids) => Back::After(ids),
            Request::Garnica => fit(self, size, true)?,
            Request::Wisa => fit(self, size, false)?,
        };
        next.check(self.bays.len())?;
        self.back = next;
        Ok(())
    }
    pub(super) fn back_label(&self, [w, d, h]: [f64; 3], it: bool) -> String {
        let (_, t, _, _) = self.inside(w, d, h);
        let Ok(widths) = self.widths(w, t) else {
            return String::new();
        };
        let mut spans = Vec::new();
        let mut joints = Vec::new();
        self.back
            .panels(&widths, self.bays.len(), w, t, |first, l, r| {
                spans.push(format!("{:.2}", r - l).replace('.', ","));
                if first > 1 {
                    joints.push((first - 1).to_string())
                }
            });
        let name = if it { "Schienale" } else { "Rückwand" };
        let joint = if joints.is_empty() {
            String::new()
        } else if it {
            format!(" · giunto dopo colonna {}", joints.join(", "))
        } else {
            format!(" · Stoß nach Spalte {}", joints.join(", "))
        };
        format!("{name} · {} mm{joint}", spans.join(" + "))
    }
}

pub(super) fn panel(ui: &mut Ui, a: &mut Asset, size: [f64; 3]) {
    if a.bays.len() < 2 {
        return;
    }
    ui.horizontal_wrapped(|ui| {
        ui.menu_button("Rückwand teilen", |ui| {
            if ui.button("Einteilig").clicked() {
                a.back = Back::Whole;
                ui.close_menu();
            }
            if ui.button("Je Spalte").clicked() {
                a.back = Back::Each;
                ui.close_menu();
            }
            ui.separator();
            ui.small("Nach Format · 10 mm Rand");
            for (garnica, label) in [(true, "Für Garnica"), (false, "Für WISA")] {
                match fit(a, size, garnica) {
                    Ok(next) => {
                        if ui
                            .button(label)
                            .on_hover_text("Wenige Stöße auf Trennwänden. Material separat wählen.")
                            .clicked()
                        {
                            a.back = next;
                            ui.close_menu();
                        }
                    }
                    Err(e) => {
                        ui.add_enabled(false, Button::new(label))
                            .on_disabled_hover_text(e);
                    }
                }
            }
        });
        ui.small("Nach Spalte");
        for i in 1..a.bays.len() {
            if ui
                .selectable_label(a.back.has(i), i.to_string())
                .on_hover_text("Stoß auf der Mitte der Trennwand")
                .clicked()
            {
                let ids: Vec<_> = (1..a.bays.len())
                    .filter(|&j| a.back.has(j) != (j == i))
                    .map(|j| j as u8)
                    .collect();
                let _ = a.set_back(
                    if ids.is_empty() {
                        Request::Einteilig
                    } else {
                        Request::Nach(ids)
                    },
                    size,
                );
            }
        }
    });
    if !a.back.whole() {
        ui.small(a.back_label(size, false));
    }
}
