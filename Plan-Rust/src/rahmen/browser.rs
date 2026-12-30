//! Projektbrowser links unten: Geschosse, Ansichten, Schnitte, Pläne und
//! Listen. Jeder Eintrag führt in das vorhandene Werkzeug. Grundriss, 3D und
//! Schnitt stehen als Reiter über der Zeichenfläche und hier nicht doppelt.
use super::*;
use crate::einstieg::Action;

/// Eine Browserzeile. Liefert true beim Klick.
fn zeile(ui: &mut Ui, text: &str, rechts: &str, aktiv: bool, markiert: bool) -> bool {
    let (r, a) = ui.allocate_exact_size(vec2(ui.available_width(), 26.), Sense::click());
    let p = ui.painter();
    if aktiv || a.hovered() {
        p.rect_filled(r, 6, if aktiv { SOFT } else { PAPER });
    }
    let farbe = if aktiv { TEAL } else { INK };
    let schrift = if aktiv { sem(12.5) } else { FontId::proportional(12.5) };
    let platz = r.width() - 22. - 9. * rechts.chars().count() as f32;
    let galley = p.layout(text.to_owned(), schrift, farbe, platz.max(40.));
    p.galley(pos2(r.left() + 12., r.center().y - galley.size().y * 0.5), galley, farbe);
    if !rechts.is_empty() {
        p.text(r.right_center() - vec2(8., 0.), Align2::RIGHT_CENTER, rechts, sem(11.), SUB);
    }
    if markiert {
        p.circle_filled(r.left_center() + vec2(5., 0.), 2.5, WARNUNG);
    }
    a.widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, true, aktiv, text));
    a.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

/// Liste der Geschosse von oben nach unten mit Höhenlage.
pub(crate) fn geschosse(h: &crate::gebaeude::House) -> Vec<(usize, String, String)> {
    (0..h.levels.len())
        .rev()
        .map(|j| (j, h.name(j), crate::gebaeude::elevation(h.z(j))))
        .collect()
}

impl Plan {
    /// Aufklappbare Gruppe. Liefert true, wenn der Inhalt sichtbar ist.
    fn browsergruppe(&mut self, ui: &mut Ui, titel: &'static str) -> bool {
        let offen = !self.rahmen.zu.contains(titel);
        let (r, a) = ui.allocate_exact_size(vec2(ui.available_width(), 22.), Sense::click());
        let p = ui.painter();
        p.text(r.left_center() + vec2(4., 1.), Align2::LEFT_CENTER, titel, sem(10.5), SUB);
        p.text(
            r.right_center() - vec2(6., 0.),
            Align2::RIGHT_CENTER,
            if offen { "–" } else { "+" },
            sem(12.),
            SUB,
        );
        if a
            .on_hover_text(if offen { "Zuklappen" } else { "Aufklappen" })
            .clicked()
        {
            if offen {
                self.rahmen.zu.insert(titel);
            } else {
                self.rahmen.zu.remove(titel);
            }
        }
        offen
    }

    pub(super) fn projektbrowser(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.y = 1.;
        let frei = self.proposal.is_none() && self.job.is_none();
        if self.browsergruppe(ui, "GESCHOSSE") {
            crate::entwurf::toggle(ui, &self.book);
            if let Some(h) = &self.book.house {
                let aktiv = h.active;
                let mut wahl = None;
                for (j, name, hoehe) in geschosse(h) {
                    if zeile(ui, &name, &hoehe, j == aktiv, false) {
                        wahl = Some(j);
                    }
                }
                if let Some(j) = wahl.filter(|j| *j != aktiv && frei) {
                    self.switch_floor(j);
                }
                // BIM-11: Teilgeschosse des aktiven Geschosses und Einstieg für Lufträume.
                self.teilgeschoss_browser(ui, frei);
                self.brandschutz_browser(ui, frei); // BRA-01
                self.einheiten_browser(ui, frei); // BIM-34
                self.listen_browser(ui, frei); // PLN-08
                self.leistungen_browser(ui, frei); // PLN-09
                self.fortschreibung_browser(ui, frei); // PLN-10
                // Umbrechen statt die Spalte zu verbreitern.
                ui.horizontal_wrapped(|ui| {
                    ui.add_space(6.);
                    if ui
                        .add_enabled(frei, Button::new(txt("Anordnen …")).frame(false))
                        .on_hover_text("Geschosse einfügen, entfernen und Höhen ändern")
                        .clicked()
                    {
                        self.edit_stack();
                    }
                    if frei {
                        self.build_house_menu(ui);
                    }
                });
            } else {
                ui.horizontal_wrapped(|ui| {
                    ui.add_space(6.);
                    ui.add_enabled_ui(frei, |ui| self.level_picker(ui));
                });
                self.einheiten_browser(ui, frei); // BIM-34
                self.listen_browser(ui, frei); // PLN-08
                self.leistungen_browser(ui, frei); // PLN-09
                self.fortschreibung_browser(ui, frei); // PLN-10
            }
            ui.add_space(4.);
        }
        if self.browsergruppe(ui, "ANSICHTEN") {
            if zeile(ui, "Perspektive und Rendering …", "", self.studio.open, false) && frei {
                self.run_entry_action(Action::Render);
            }
            let detail = self.sel.is_some_and(|id| find(&self.doc, id).is_some());
            if zeile(ui, "Detail der Auswahl", "D", false, false) && frei {
                if detail {
                    self.run_entry_action(Action::Detail)
                } else {
                    self.note("Für ein Detail zuerst eine Wand, ein Fenster oder eine Tür wählen.", false)
                }
            }
            ui.add_space(4.);
        }
        if self.browsergruppe(ui, "SCHNITTE") {
            let linien: Vec<_> = self
                .book
                .section_lines
                .iter()
                .map(|(n, a)| (n.clone(), *a))
                .collect();
            if linien.is_empty() {
                // Eingerückt und innerhalb der Spalte umbrechen.
                ui.horizontal(|ui| {
                    ui.add_space(10.);
                    ui.add(Label::new(txt("Noch keine gespeicherte Schnittlinie")).wrap());
                });
            }
            for (name, achse) in linien {
                let aktiv = self.section.panes.section_visible() && self.book.section == Some(achse);
                if zeile(ui, &name, "", aktiv, false) && frei {
                    if !self.section.panes.section_visible() {
                        self.split_section();
                    }
                    self.set_axis(achse);
                }
            }
            ui.add_space(4.);
        }
        if self.browsergruppe(ui, "PLÄNE") {
            if zeile(ui, "Planbuch …", "", self.sheets.open, false) && frei {
                self.run_entry_action(Action::Sheets);
            }
            if zeile(ui, "Übergabepakete …", "", self.uebergabe.open, false) && frei {
                self.run_entry_action(Action::Uebergabe); // PLN-12, KOD-07
            }
            if zeile(ui, "PDF, IFC und Listen …", "P", false, false) && frei {
                self.run_entry_action(Action::Output);
            }
            ui.add_space(4.);
        }
        if self.browsergruppe(ui, "LISTEN") {
            let offen = self.book.rooms.pending() > 0;
            if zeile(ui, "Raumbuch …", "", self.rooms.open, offen) && frei {
                self.run_entry_action(Action::Rooms);
            }
            if zeile(ui, "Bauteiltypen …", "", self.types.open, false) && frei {
                self.run_entry_action(Action::Types);
            }
            // REG-01
            if zeile(ui, "Dachentwässerung …", "", self.entwaesserung.open, false) && frei {
                self.run_entry_action(Action::Entwaesserung);
            }
            // SAN-06
            if zeile(ui, "Strangschema …", "", self.strangschema.open, false) && frei {
                self.run_entry_action(Action::Strangschema);
            }
            // BIM-25
            if zeile(ui, "Flachdachgefälle …", "", self.flachdach.open, false) && frei {
                self.run_entry_action(Action::Flachdach);
            }
            // BIM-13
            if zeile(ui, "Traufe und Attika …", "", self.dachrand.open, false) && frei {
                self.run_entry_action(Action::Dachrand);
            }
            // BIM-23
            if zeile(ui, "Gründach …", "", self.gruendach.open, false) && frei {
                self.run_entry_action(Action::Gruendach);
            }
            // BIM-22
            if zeile(ui, "Solaranlage …", "", self.solar.open, false) && frei {
                self.run_entry_action(Action::Solaranlage);
            }
            // BIM-24
            if zeile(ui, "Dachfenster und Einbauten …", "", self.dacheinbau.open, false) && frei {
                self.run_entry_action(Action::Dacheinbauten);
            }
            // BIM-38
            if zeile(ui, "Vordächer und Wintergärten …", "", self.vorbau.open, false) && frei {
                self.run_entry_action(Action::Vorbauten);
            }
            // BIM-26
            if zeile(ui, "Dachsicherheit …", "", self.dachsicherheit.open, false) && frei {
                self.run_entry_action(Action::Dachsicherheit);
            }
            // BIM-40
            if zeile(ui, "Häuser und Fugen …", "", self.hausgruppe.open, false) && frei {
                self.run_entry_action(Action::Haeuser);
            }
            // LIVE-04
            if zeile(ui, "Entscheidungen …", "", self.entscheidungen.open, false) && frei {
                self.run_entry_action(Action::Entscheidungen);
            }
            // BIM-16
            if zeile(ui, "Erschließung …", "", self.erschliessung.open, false) && frei {
                self.run_entry_action(Action::Erschliessung);
            }
            // BIM-35
            if zeile(ui, "Raum- und Geschosstypen …", "", self.raumtypen.open, false) && frei {
                self.run_entry_action(Action::Raumtypen);
            }
            // BIM-42
            if zeile(ui, "Hallen und Tiefgaragen …", "", self.halle.open, false) && frei {
                self.run_entry_action(Action::Hallenbau);
            }
            // BIM-32
            if zeile(ui, "Balkone …", "", self.balkone.open, false) && frei {
                self.run_entry_action(Action::Balkone);
            }
            // LAND-10
            if zeile(ui, "Leitungen & Hausanschlüsse …", "", self.aussenleitungen.open, false) && frei {
                self.run_entry_action(Action::Aussenleitungen);
            }
            // KOD-04
            if zeile(ui, "Stände vergleichen …", "", self.staende.open, false) && frei {
                self.run_entry_action(Action::Staende);
            }
            // KOD-05
            if zeile(ui, "Kollisionen & Wartungsräume …", "", self.kollision.open, false) && frei {
                self.run_entry_action(Action::Kollisionen);
            }
            // KI-16
            if zeile(ui, "Offenliste …", "", self.offenliste.open, false) && frei {
                self.run_entry_action(Action::Offenliste);
            }
            // BIM-37
            if zeile(ui, "Kellerabdichtung …", "", self.keller.open, false) && frei {
                self.run_entry_action(Action::Keller);
            }
            // BIM-37
            if zeile(ui, "Schornstein …", "", self.schornstein.open, false) && frei {
                self.run_entry_action(Action::Schornstein);
            }
            // HEI-03
            if zeile(ui, "Fußbodenheizung …", "", self.fussbodenheizung.open, false) && frei {
                self.run_entry_action(Action::Fussbodenheizung);
            }
            // ENT-04
            if zeile(ui, "Papierplan …", "", self.papierplan.open, false) && frei {
                self.run_entry_action(Action::Papierplan);
            }
            // KI-08
            if zeile(ui, "Entwurf aus Text …", "", self.textentwurf.open, false) && frei {
                self.run_entry_action(Action::Textentwurf);
            }
            // BIM-46
            if zeile(ui, "Wandformen …", "", self.wandformen.open, false) && frei {
                self.run_entry_action(Action::Wandformen);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn geschosse_stehen_von_oben_nach_unten() {
        let (_, book) = crate::wohnhaus::project().unwrap();
        let h = book.house.as_ref().unwrap();
        let liste = super::geschosse(h);
        assert_eq!(liste.len(), h.levels.len());
        assert_eq!(liste.first().unwrap().0, h.levels.len() - 1);
        assert_eq!(liste.last().unwrap().0, 0);
        assert!(liste.iter().all(|(j, name, _)| *name == h.name(*j)));
    }
}
