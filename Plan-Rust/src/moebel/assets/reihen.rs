//! Gezielte Änderungen an genau einer Reihe. Die gespeicherten Höhenbezüge
//! der übrigen Böden und Fugen bleiben beim Umnummerieren unverändert.
use super::*;
use eframe::egui::{Button, Ui};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Kind {
    Schublade,
    Boden,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Action {
    Oben,
    Unten,
    KopieOben,
    KopieUnten,
    Entfernen,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Edit {
    pub(super) teil: Kind,
    pub(super) nr: u8,
    pub(super) aktion: Action,
}
#[derive(Clone, Copy)]
pub(super) struct Space {
    pub(super) t: f64,
    pub(super) low: f64,
    pub(super) high: f64,
    pub(super) shelf: f64,
}
use Action::*;
fn msg(it: bool, de: &'static str, italian: &'static str) -> &'static str {
    if it {
        italian
    } else {
        de
    }
}
impl Action {
    fn above(self) -> bool {
        matches!(self, Oben | KopieOben)
    }
    fn copy(self) -> bool {
        matches!(self, KopieOben | KopieUnten)
    }
    fn label(self, it: bool) -> &'static str {
        match self {
            Oben => msg(it, "Darüber einfügen", "Inserisci sopra"),
            Unten => msg(it, "Darunter einfügen", "Inserisci sotto"),
            KopieOben => msg(it, "Darüber kopieren", "Copia sopra"),
            KopieUnten => msg(it, "Darunter kopieren", "Copia sotto"),
            Entfernen => msg(it, "Teil entfernen", "Elimina elemento"),
        }
    }
}

fn shift<T: Copy>(map: &mut BTreeMap<u8, T>, index: u8, op: Action) {
    let target = index + u8::from(op.above());
    let original = map.get(&index).copied();
    let mut tail = map.split_off(&target);
    if op == Entfernen {
        tail.remove(&target);
        map.extend(tail.into_iter().map(|(n, item)| (n - 1, item)));
    } else {
        map.extend(tail.into_iter().map(|(n, item)| (n + 1, item)));
        if op.copy() {
            if let Some(item) = original {
                map.insert(target, item);
            }
        }
    }
}

impl Edit {
    pub(super) fn new((drawer, nr): (bool, u8), aktion: Action) -> Self {
        Self {
            teil: if drawer { Kind::Schublade } else { Kind::Boden },
            nr,
            aktion,
        }
    }
    pub(super) fn title(self, it: bool) -> String {
        let noun = match self.teil {
            Kind::Schublade => msg(it, "Schublade", "Cassetto"),
            Kind::Boden => msg(it, "Regalboden", "Ripiano"),
        };
        format!("{noun} {} · {}", self.nr, self.aktion.label(it))
    }
    pub(super) fn selection(self) -> Option<(bool, u8)> {
        (self.aktion != Entfernen).then(|| {
            (
                self.teil == Kind::Schublade,
                self.nr + u8::from(self.aktion.above()),
            )
        })
    }
    pub(super) fn apply(self, b: &mut Bay, space: Space, it: bool) -> Result<(), String> {
        let drawer = self.teil == Kind::Schublade;
        let (s, k) = b.counts();
        let count = if drawer { k } else { s };
        let n = usize::from(self.nr);
        if n == 0 || n > count {
            return Err(msg(it, "Teil nicht vorhanden.", "Elemento assente.").into());
        }
        let Space {
            t,
            low,
            high,
            shelf,
        } = space;
        let ((lo, hi), block) = b.zones(low, high, t);
        let (stops, span, thick) = if drawer && b.front != Front::Drawers {
            let (bottom, top) = block.ok_or("Schubladenblock fehlt.")?;
            (&mut b.stack.as_mut().unwrap().stops, top - bottom, t)
        } else {
            (&mut b.stops, hi - lo, shelf)
        };
        let mut next = stops.clone();
        if self.aktion == Entfernen {
            let i = if drawer {
                if count == 1 {
                    return Err(msg(
                        it,
                        "Die letzte Schublade über die Spaltenaufteilung ändern.",
                        "Modifica l’ultimo cassetto nella colonna.",
                    )
                    .into());
                }
                // Bevorzugt die obere Fuge lösen. Nie eine fixierte Fuge entfernen.
                std::iter::once(n - 1)
                    .chain(n.checked_sub(2))
                    .find(|&i| stops.get(i).is_some_and(|s| !s.pinned()))
                    .ok_or(msg(
                        it,
                        "Zuerst eine benachbarte Fuge auf Relativ stellen.",
                        "Imposta prima una fuga adiacente su Relativo.",
                    ))?
            } else {
                n - 1
            };
            next.remove(i);
        } else {
            if count >= 12 {
                return Err(msg(
                    it,
                    "Maximal zwölf Teile je Gruppe.",
                    "Massimo dodici elementi per gruppo.",
                )
                .into());
            }
            // Ein Auszug wird geteilt. Bei Böden wird das benachbarte Fach halbiert.
            let i = n - 1 + usize::from(!drawer && self.aktion.above());
            let start = if i == 0 { 0. } else { stops[i - 1].z(span) };
            let end = stops.get(i).map_or(span, |s| s.z(span));
            let ratio = ((start + end) * 500. / span).round() as u16;
            next.insert(i, Stop::Ratio(ratio));
        }
        if !Stop::valid(&next, span, thick, drawer) {
            return Err(msg(
                it,
                "Zu wenig Platz. Höhen und feste Abstände prüfen.",
                "Spazio insufficiente. Verifica quote e distanze fisse.",
            )
            .into());
        }
        *stops = next;
        if drawer {
            shift(&mut b.drawers, self.nr, self.aktion)
        } else {
            shift(&mut b.setbacks, self.nr, self.aktion)
        }
        Ok(())
    }
}

pub(super) fn menu(
    ui: &mut Ui,
    b: &mut Bay,
    space: Space,
    row: &mut (bool, u8),
    opened: &mut bool,
) -> bool {
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        ui.menu_button("Teil ändern", |ui| {
            ui.small(if row.0 {
                "Auszug halbieren"
            } else {
                "Nachbarfach halbieren"
            });
            for op in [Oben, Unten, KopieOben, KopieUnten, Entfernen] {
                if op == Entfernen {
                    ui.separator();
                }
                let edit = Edit::new(*row, op);
                let mut next = b.clone();
                let result = edit.apply(&mut next, space, false);
                let mut button = ui.add_enabled(result.is_ok(), Button::new(op.label(false)));
                if let Err(e) = result {
                    button = button.on_disabled_hover_text(e);
                } else if op == Entfernen && row.0 {
                    button = button.on_hover_text(
                        "Obere freie Fuge entfernen, sonst die untere. Feste Fugen bleiben.",
                    );
                }
                if button.clicked() {
                    *b = next;
                    let (s, d) = b.counts();
                    *row = edit.selection().unwrap_or_else(|| {
                        let count = if row.0 { d } else { s };
                        if count == 0 {
                            (d > 0, 1)
                        } else {
                            (row.0, row.1.min(count as u8))
                        }
                    });
                    *opened = row.0 || b.doors();
                    changed = true;
                    ui.close_menu();
                    break;
                }
            }
        });
        ui.small("Von unten · • eigener Wert");
    });
    changed
}
