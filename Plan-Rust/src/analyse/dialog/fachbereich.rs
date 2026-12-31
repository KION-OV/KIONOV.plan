//! Fachformulare und PLAN arbeiten mit denselben Raumkennungen. Die Reihenfolge
//! der Listen und die Bezeichnungen der Räume sind keine Identität.
use super::*;

const GETEILT: f32 = 1320.;

#[derive(Default)]
pub(super) struct Ansicht {
    pub(super) karte: planbild::Ausschnitt,
    zu: bool,
    pub(super) solo: bool,
    pub(super) im_plan: bool,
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

    /// Für den Wechsel in die Zeichnung bleibt der Fachentwurf im selben
    /// Editor. Ein Geschosswechsel ist keine Änderung des Modells.
    pub(crate) fn bauphysik_im_modell(&mut self) -> bool {
        let e = &self.analysis;
        if !e.ist_bauphysik()
            || e.fach
                .as_ref()
                .is_none_or(|f| f.vorschau() || f.sperre().is_some())
        {
            return false;
        }
        let Some(z) = e
            .model
            .zones
            .get(e.choice)
            .filter(|z| Some(z.id.as_str()) == self.bauphysik_raum())
        else {
            return false;
        };
        let id = self.bauphysik_oeffnung();
        if let Some(id) = id {
            let token = self.book.identity.part("item", id);
            if !e
                .model
                .faces
                .iter()
                .filter(|f| f.from == e.choice)
                .any(|f| f.openings.iter().any(|o| o.id == id && o.token == token))
            {
                return false;
            }
        }
        let ebene = z.floor;
        if !self.objekt_zeigen(ebene, id, true) {
            return false;
        }
        if id.is_none() {
            self.perspective = false;
            self.fit = true;
        }
        self.analysis.open = false;
        self.analysis.fachansicht.im_plan = true;
        true
    }

    /// Markierung nur im aktuellen Grundriss, nie in einer Ausgabe oder in
    /// einer nachträglich geänderten Revision.
    pub(crate) fn bauphysik_markieren(&self, p: &Painter, o: Pos2, skala: f32) {
        let e = &self.analysis;
        if e.open || !e.fachansicht.im_plan || self.sel.is_some() {
            return;
        }
        let Some(z) = e.model.zones.get(e.choice) else {
            return;
        };
        if z.floor == self.book.index() && self.bauphysik_raum() == Some(z.id.as_str()) {
            let punkte = z
                .contour
                .iter()
                .map(|q| o + vec2(q.x as f32, q.y as f32) * skala)
                .collect();
            p.add(Shape::closed_line(punkte, Stroke::new(2.5_f32, TEAL)));
        }
    }

    pub(crate) fn open_bauphysik(&mut self) {
        let aus_analyse = self.analysis.open;
        self.open_analysis();
        // Bei zwei Seiten einer Innentür entscheidet die gespeicherte
        // Raumseite, sofern der Benutzer keinen anderen Raum gewählt hat.
        let am_objekt = self.sel.is_some_and(|id| {
            let flaechen = &self.analysis.model.faces;
            flaechen.iter().any(|f| f.wall == id)
                || flaechen
                    .iter()
                    .filter(|f| f.openings.iter().any(|o| o.id == id))
                    .take(2)
                    .count()
                    == 1
        });
        self.analysis
            .fach_oeffnen(aus_analyse || am_objekt, self.sel);
    }
}

impl Editor {
    pub(crate) fn bauphysikansicht(&self, p: &Plan) -> Option<Bauphysikansicht> {
        let f = self.fach.as_deref()?;
        if !self.ist_bauphysik() || f.vorschau() || f.sperre().is_some() {
            return None;
        }
        let raum = f.raum(p)?.to_owned();
        if self.model.zones.get(self.choice)?.id != raum {
            return None;
        }
        let oeffnung = if let Some(id) = f.oeffnung() {
            let (wand, o) = self
                .model
                .faces
                .iter()
                .filter(|f| f.from == self.choice)
                .find_map(|f| f.openings.iter().find(|o| o.id == id).map(|o| (f.wall, o)))?;
            Some((wand, id, o.token.clone()))
        } else {
            None
        };
        let (variante, verfahren, seite, linie) = f.ort()?;
        Some(Bauphysikansicht {
            projekt: p.book.meta.uid.clone(),
            modell: self.model.fingerprint.clone(),
            auswahl: (p.book.index(), p.sel),
            raum,
            oeffnung,
            variante,
            verfahren,
            seite,
            linie,
            grundriss: !self.fachansicht.zu,
            solo: self.fachansicht.solo,
            anteil: self.fachansicht.anteil,
            lage: self.fachansicht.karte.lage(),
        })
    }

    pub(crate) fn bauphysik_zurueck(
        &mut self,
        ort: &Bauphysikansicht,
        auswahl: (usize, Option<u32>),
    ) -> bool {
        // Nur beim Eintritt in einen neuen Fachbereich. Ein bereits geladener
        // Entwurf darf auch bei identischem Projekt nicht überschrieben werden.
        if !self.ist_bauphysik()
            || self.anderungen()
            || self.fach.as_ref().is_some_and(|f| f.geladen())
            || ort.auswahl != auswahl
            || self
                .base
                .as_ref()
                .is_none_or(|(_, b)| b.meta.uid != ort.projekt)
            || self.model.fingerprint != ort.modell
        {
            return false;
        }
        let Some(i) = self.model.zones.iter().position(|z| z.id == ort.raum) else {
            return false;
        };
        if let Some((wand, id, token)) = &ort.oeffnung {
            if !self
                .model
                .faces
                .iter()
                .filter(|f| f.from == i && f.wall == *wand)
                .any(|f| f.openings.iter().any(|o| o.id == *id && &o.token == token))
            {
                return false;
            }
        }
        if !self
            .fach
            .get_or_insert_with(Default::default)
            .ort_setzen(ort)
        {
            return false;
        }
        self.floor = self.model.zones[i].floor;
        self.choice = i;
        self.fachansicht.zu = !ort.grundriss;
        self.fachansicht.solo = ort.solo;
        self.fachansicht.anteil = ort.anteil.filter(|v| (0.10..=0.75).contains(v));
        self.fachansicht
            .karte
            .wiederherstellen(&ort.lage, self.floor, i);
        true
    }

    pub(crate) fn fachstand(&self) -> bool {
        self.fach.is_some()
    }

    pub(super) fn modellknopf(&self, p: &Plan, ui: &mut Ui) -> bool {
        let Some(f) = &self.fach else { return false };
        if f.raum(p).is_none() {
            return false;
        }
        let grund = f.sperre().or_else(|| {
            f.vorschau()
                .then_some("Die Fenstervorschau zuerst übernehmen oder verwerfen.")
        });
        ui.add_enabled(grund.is_none(), Button::new("Im Plan zeigen"))
            .on_disabled_hover_text(grund.unwrap_or_default())
            .on_hover_text("Raum oder Öffnung im Modell hervorheben. Die Eingaben bleiben offen. Modelländerungen machen den Entwurf ungültig.")
            .clicked()
    }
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

    /// Der Sprung folgt derselben bestätigten Schachtöffnung wie die
    /// Flächenbilanz. Eine offene Eingabe hat Vorrang vor dem Raumwechsel.
    pub(crate) fn schachtgeschoss(&mut self, id: u32, oben: bool) -> bool {
        let Some(ziel) = self
            .model
            .schaechte
            .iter()
            .find(|a| a.schacht == id && a.raum == self.choice)
            .and_then(|a| if oben { a.oben } else { a.unten })
        else {
            return false;
        };
        if !self.waehle_zone(ziel) {
            return false;
        }
        self.fachansicht
            .karte
            .wiederherstellen(&Kartenlage::Raum, self.floor, ziel);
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
        let schacht = self
            .model
            .schaechte
            .iter()
            .filter(|a| a.raum == self.choice);
        let boden = z.area - schacht.clone().map(|a| a.bodenloch()).sum::<f64>();
        let info = format!(
            "{} · Boden {} m² · Luft {} m³",
            b.level_name(self.floor),
            dec(boden.max(0.), 2),
            dec(z.volume, 2)
        );
        let vorschau = f.vorschau();
        let titel = if vorschau {
            "Grundriss vor der Änderung"
        } else {
            "Grundriss"
        };
        crate::rahmen::arbeitsraum::leiste(ui, titel, "", |ui| {
            self.fachansicht.karte.leiste(ui);
        });
        ui.horizontal(|ui| {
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
                    ui.label(bold(format!("{typ}{id} · W{wand}"), 13.).color(crate::app::WARNUNG))
                        .on_hover_text(&o.token);
                }
            }
            ui.add(Label::new(bold(&z.name, 14.).color(TEAL)).truncate())
                .on_hover_text(&z.name);
        });
        ui.label(txt(info)).on_hover_text(
            "Boden nach Abzug der Treppen- und Schachtöffnungen. Für das Luftvolumen zählen die lichte Höhe und die zusätzlichen Schachtwände.",
        );
        let vorher = ui.cursor().top();
        let mut ziel = None;
        if self
            .model
            .treppen
            .iter()
            .any(|t| t.unten == self.choice || t.oben == self.choice)
        {
            ui.menu_button("Offene Treppe · Nachbarraum", |ui| {
                ui.set_max_width(380.);
                ui.label(txt(
                    "Gemeinsame Öffnung der beiden Räume. Der Luftstrom ist gesondert anzugeben.",
                ));
                ui.separator();
                for t in &self.model.treppen {
                    let (seite, i) = if t.unten == self.choice {
                        ("Oben", t.oben)
                    } else if t.oben == self.choice {
                        ("Unten", t.unten)
                    } else {
                        continue;
                    };
                    let ort = &self.model.zones[i];
                    let text = format!("{seite} · {} · {} m²", ort.name, dec(t.flaeche, 3));
                    if ui
                        .add_enabled(f.sperre().is_none(), Button::new(text))
                        .on_disabled_hover_text(f.sperre().unwrap_or_default())
                        .clicked()
                    {
                        ziel = Some(i);
                        ui.close_menu();
                    }
                }
            });
        }
        let mut schachtwechsel = None;
        if schacht.clone().next().is_some() {
            ui.menu_button("Schacht · Nachbarraum", |ui| {
                ui.set_max_width(380.);
                ui.label(txt("Die Öffnung fehlt auf beiden Seiten der Decke. Der Luftstrom ist gesondert anzugeben."));
                for a in schacht {
                    ui.separator();
                    let name = b.erschliessung.schaechte.get(&a.schacht)
                        .map_or_else(|| format!("SC-{:02}", a.schacht), |s| s.titel());
                    ui.strong(name);
                    ui.label(format!("{} m² Öffnung · {} m³ zusätzliche Schachtwände",
                        dec(a.flaeche, 4), dec(a.wand, 4)));
                    for (seite, oben, i) in [("Oben", true, a.oben), ("Unten", false, a.unten)] {
                        let Some(i) = i else {continue};
                        let name = &self.model.zones[i].name;
                        if ui.add_enabled(f.sperre().is_none(), Button::new(format!("{seite} · {name}")))
                            .on_disabled_hover_text(f.sperre().unwrap_or_default()).clicked() {
                            schachtwechsel = Some((a.schacht, oben));
                            ui.close_menu();
                        }
                    }
                }
            });
        }
        let h = h - (ui.cursor().top() - vorher);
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
        if let Some((id, oben)) = schachtwechsel {
            if self.schachtgeschoss(id, oben) {
                ui.ctx().request_repaint();
            }
        } else if let Some(i) = ziel {
            if self.waehle_zone(i) {
                ui.ctx().request_repaint();
            }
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
                .vline(r.center().x, r.y_range(), Stroke::new(1.5_f32, farbe));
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
