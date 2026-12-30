//! Fachformulare und PLAN arbeiten mit denselben Raumkennungen. Die Reihenfolge
//! der Listen und die Bezeichnungen der Räume sind keine Identität.
use super::*;

const GETEILT: f32 = 1320.;

#[derive(Default)]
pub(super) struct Ansicht {
    zu: bool,
    pub(super) solo: bool,
    anteil: Option<f32>,
}

impl Ansicht {
    pub(super) fn schalter(&mut self, ui: &mut Ui, w: f32) {
        if w >= GETEILT {
            if ui.selectable_label(!self.zu, "Grundriss").clicked() {
                self.zu = !self.zu;
            }
        } else {
            ui.toggle_value(&mut self.solo, "Grundriss")
                .on_hover_text("Zwischen Grundriss und Berechnung wechseln");
        }
    }
}

impl Plan {
    pub(crate) fn bauphysik_raum(&self) -> Option<&str> {
        self.analysis.fach.as_ref()?.raum(self)
    }

    pub(crate) fn bauphysik_oeffnung(&self) -> Option<u32> {
        self.bauphysik_raum()?;
        self.analysis.fach.as_ref()?.oeffnung()
    }

    pub(crate) fn open_bauphysik(&mut self) {
        let aus_analyse = self.analysis.open;
        self.open_analysis();
        let am_objekt = self.sel.is_some_and(|id| {
            self.analysis
                .model
                .faces
                .iter()
                .any(|f| f.wall == id || f.openings.iter().any(|o| o.id == id))
        });
        self.analysis
            .fach_oeffnen(aus_analyse || am_objekt, self.sel);
    }
}

impl Editor {
    pub(crate) fn ist_bauphysik(&self) -> bool {
        self.open && (self.tab == BAUPHYSIK || self.fach.is_some())
    }

    pub(super) fn fach_oeffnen(&mut self, auswahl: bool, objekt: Option<u32>) {
        if self.anderungen() {
            self.error =
                "Bitte die Energieeingaben vor dem Wechsel übernehmen oder verwerfen.".into();
            return;
        }
        self.tab = BAUPHYSIK;
        if self.fach.is_none() {
            self.fach = Some(Default::default());
            // Ohne explizite Auswahl gilt der zuletzt gespeicherte Fachbezug.
            if auswahl && self.waehle_zone(self.choice) {
                // Die ausdrückliche Raumwahl hat Vorrang vor der Markierung
                // eines Fensters in einem anderen Raum oder Geschoss.
                let oeffnung = self
                    .model
                    .faces
                    .iter()
                    .filter(|f| f.from == self.choice)
                    .find_map(|f| {
                        f.openings
                            .iter()
                            .find(|o| Some(o.id) == objekt)
                            .map(|o| (f.wall, o))
                    });
                if let (Some((wand, o)), Some(f)) = (oeffnung, &mut self.fach) {
                    if let Err(grund) =
                        f.am_plan(&self.model.zones[self.choice].id, wand, o.id, &o.token)
                    {
                        self.error = grund;
                    }
                }
            }
        }
    }

    pub(super) fn waehle_zone(&mut self, i: usize) -> bool {
        let Some(z) = self.model.zones.get(i) else {
            return false;
        };
        if let Some(f) = &mut self.fach {
            if let Err(grund) = f.waehlen(&z.id) {
                self.error = grund;
                return false;
            }
            self.error.clear();
        }
        self.floor = z.floor;
        self.choice = i;
        true
    }

    fn fachformular(&mut self, p: &mut Plan, ui: &mut Ui, h: f32) -> bool {
        let f = self.fach.get_or_insert_with(Default::default);
        let geladen = f.geladen();
        let ende = f.zeigen(p, ui, h);
        if geladen && !f.geladen() {
            // Nach der ausdrücklichen Rücknahme eines veralteten Entwurfs
            // müssen Baum, Raumliste und Grundriss zur neuen Revision gehören.
            let mut aktuell = Self::start(&p.doc, &p.book);
            aktuell.fachansicht = std::mem::take(&mut self.fachansicht);
            aktuell.liste_frei = self.liste_frei;
            aktuell.fach_oeffnen(false, None);
            *self = aktuell;
            ui.ctx().request_repaint();
            return false;
        }
        if f.minimieren() {
            self.open = false;
        }
        // Auch die Auswahl im Formular, eine geladene Studie und die letzte
        // gespeicherte Öffnung müssen im Baum und im Zweitfenster sichtbar sein.
        if let Some(id) = f.raum(p) {
            if let Some(i) = self.model.zones.iter().position(|z| z.id == id) {
                if i != self.choice {
                    self.suche.clear();
                    self.error.clear();
                }
                self.choice = i;
                self.floor = self.model.zones[i].floor;
            } else {
                self.error = "Dieser Raum ist im aktuellen PLAN-Modell nicht zugeordnet.".into();
            }
        }
        ende
    }

    fn raumansicht(&mut self, ui: &mut Ui, h: f32) {
        let Some((_, b)) = &self.base else { return };
        let Some(z) = self.model.zones.get(self.choice) else {
            return;
        };
        let f = self.fach.as_deref().unwrap();
        let info = format!(
            "{} · {} m² · {} m³",
            b.level_name(self.floor),
            dec(z.area, 2),
            dec(z.volume, 2)
        );
        let vorschau = f.vorschau();
        let titel = if vorschau {
            "Grundriss vor der Änderung"
        } else {
            "Grundriss"
        };
        crate::rahmen::arbeitsraum::leiste(ui, titel, "", |ui| {
            if let Some(id) = f.oeffnung() {
                if let Some((wand, o)) = self
                    .model
                    .faces
                    .iter()
                    .filter(|f| f.from == self.choice)
                    .find_map(|f| f.openings.iter().find(|o| o.id == id).map(|o| (f.wall, o)))
                {
                    let typ = if o.kind == crate::kern::Kind::Window {
                        "F"
                    } else {
                        "T"
                    };
                    ui.label(bold(format!("{typ}{id} · W{wand}"), 13.).color(GOLD))
                        .on_hover_text(&o.token);
                }
            }
        });
        ui.add(Label::new(bold(&z.name, 14.).color(TEAL)).truncate())
            .on_hover_text(&z.name);
        ui.label(txt(info));
        let liste = if self.liste_frei {
            0.
        } else {
            (h * 0.32).clamp(86., 490.)
        };
        let frei = if self.liste_frei {
            h - 92.
        } else {
            h - liste - 158.
        };
        diagram(ui, self, frei.max(163.));
        if !self.liste_frei {
            ui.separator();
            auswahl::raumliste(ui, self, liste);
        }
    }

    pub(super) fn fach_zeigen(&mut self, p: &mut Plan, ui: &mut Ui, w: f32, h: f32) -> bool {
        if w < GETEILT {
            if self.fachansicht.solo && self.fach.as_ref().and_then(|f| f.raum(p)).is_some() {
                if ui.button("Zurück zur Berechnung").clicked() {
                    self.fachansicht.solo = false;
                }
                self.raumansicht(ui, h);
                return false;
            }
            return self.fachformular(p, ui, h);
        }
        if self.fachansicht.zu {
            return self.fachformular(p, ui, h);
        }
        let griff = 8.;
        let verfuegbar = w - 2. * ui.spacing().item_spacing.x - griff;
        let rechts = (verfuegbar * self.fachansicht.anteil.unwrap_or(0.35))
            .clamp(354., (verfuegbar - 884.).max(354.));
        let links = verfuegbar - rechts;
        ui.horizontal_top(|ui| {
            let layout = Layout::top_down(Align::Min);
            let ende = ui
                .allocate_ui_with_layout(vec2(links, h), layout.clone(), |ui| {
                    ui.set_width(links);
                    self.fachformular(p, ui, h)
                })
                .inner;
            if ende || !self.open || self.fach.as_ref().and_then(|f| f.raum(p)).is_none() {
                return ende;
            }
            let (r, a) = ui.allocate_exact_size(vec2(griff, h), Sense::drag());
            let a = a
                .on_hover_cursor(CursorIcon::ResizeHorizontal)
                .on_hover_text("Breite ziehen · Doppelklick für die Standardaufteilung");
            let farbe = if a.hovered() || a.dragged() {
                TEAL
            } else {
                EDGE
            };
            ui.painter()
                .vline(r.center().x, r.y_range(), Stroke::new(1.5, farbe));
            if a.double_clicked() {
                self.fachansicht.anteil = None;
            } else if a.dragged() {
                self.fachansicht.anteil =
                    Some(((rechts - a.drag_delta().x) / verfuegbar).clamp(0.10, 0.75));
            }
            ui.allocate_ui_with_layout(vec2(rechts, h), layout, |ui| {
                ui.set_width(rechts);
                self.raumansicht(ui, h);
            });
            ende
        })
        .inner
    }
}
