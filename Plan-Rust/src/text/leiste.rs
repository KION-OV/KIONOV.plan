//! Infoleiste und Rechtsklickmenü für Texte.
use super::{bedienung::Modus, mm_zu_m, Auftrag, Ausrichtung, Text, GROESSEN};
use crate::app::{bold, txt, Plan, EDGE, TEAL};
use crate::kern::Pt;
use eframe::egui::*;

fn trenner(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(11., 22.), Sense::hover());
    ui.painter().vline(r.center().x, r.y_range(), Stroke::new(1f32, EDGE));
}
fn mm(v: f64) -> String {
    format!("{v:.1} mm").replace(".0 mm", " mm").replace('.', ",")
}

/// Größe, Ausrichtung und Rahmen. Liefert den geänderten Wert.
fn stil(ui: &mut Ui, groesse: f64, a: Ausrichtung, rahmen: bool) -> Option<(f64, Ausrichtung, bool)> {
    let (mut g, mut aus, mut r) = (groesse, a, rahmen);
    ui.label(txt("Größe"));
    ComboBox::from_id_salt("cad14-groesse")
        .width(74.)
        .selected_text(mm(g))
        .show_ui(ui, |ui| {
            for v in GROESSEN {
                ui.selectable_value(&mut g, v, mm(v));
            }
        })
        .response
        .on_hover_text("Schriftgröße auf dem gedruckten Plan");
    trenner(ui);
    for v in Ausrichtung::ALLE {
        if ui.selectable_label(aus == v, v.titel()).on_hover_text("Ausrichtung").clicked() {
            aus = v;
        }
    }
    trenner(ui);
    ui.toggle_value(&mut r, "Rahmen");
    ((g, aus, r) != (groesse, a, rahmen)).then_some((g, aus, r))
}

impl Plan {
    fn text_aendern(&mut self, id: u32, f: impl FnOnce(&mut Text, f64)) {
        let Some(mut t) = self.book.texte.get(id).cloned() else {
            return;
        };
        f(&mut t, mm_zu_m(self.book.meta.scale));
        if self.book.texte.get(id) == Some(&t) {
            return;
        }
        if let Err(e) = (Auftrag::Aendern { id, text: t }).ausfuehren(self) {
            self.note(e, true);
        }
    }

    /// Hinweislinie ein- oder ausschalten. Ein freier Text zeigt zunächst
    /// schräg nach links unten, eine Beschriftung auf ihr Bauteil.
    fn text_hinweis_umschalten(&mut self, id: u32) {
        self.text_aendern(id, |t, f| {
            t.hinweis = match (t.hinweis, t.bezug) {
                (Some(_), _) => None,
                (None, Some(_)) => Some(Pt::default()),
                (None, None) => Some(t.pos + Pt::new(-8. * f, 8. * f)),
            }
        });
    }

    /// Infoleiste beim Textwerkzeug oder bei gewähltem Text.
    pub(crate) fn text_leiste(&mut self, ui: &mut Ui) {
        if self.text_aktiv() {
            for m in Modus::ALLE {
                if ui.selectable_label(self.text.modus == m, m.titel()).on_hover_text(m.hinweis()).clicked() {
                    self.text_modus(m);
                }
            }
            trenner(ui);
            let s = self.text.stil;
            if let Some((g, a, r)) = stil(ui, s.groesse, s.ausrichtung, s.rahmen) {
                self.text.stil.groesse = g;
                self.text.stil.ausrichtung = a;
                self.text.stil.rahmen = r;
                // Auch der gerade bearbeitete Text übernimmt die Vorgabe.
                if let Some(e) = self.text.editor.as_mut() {
                    e.text.groesse = g;
                    e.text.ausrichtung = a;
                    e.text.rahmen = r;
                }
            }
            if self.text.modus == Modus::Etikett {
                trenner(ui);
                let mut l = self.text.mit_linie();
                if ui.toggle_value(&mut l, "Hinweislinie").clicked() {
                    self.text.linie_setzen(l);
                }
            }
            return;
        }
        let Some(id) = self.text.gewaehlt else {
            return;
        };
        let Some(t) = self.book.texte.get(id).cloned() else {
            return;
        };
        let name = if t.bezug.is_some() { "Beschriftung" } else { "Text" };
        ui.label(bold(format!("{name} {id}"), 13.).color(TEAL));
        trenner(ui);
        if let Some((g, a, r)) = stil(ui, t.groesse, t.ausrichtung, t.rahmen) {
            self.text_aendern(id, |t, _| {
                t.groesse = g;
                t.ausrichtung = a;
                t.rahmen = r;
            });
        }
        trenner(ui);
        let mut l = t.hinweis.is_some();
        if ui.toggle_value(&mut l, "Hinweislinie").clicked() {
            self.text_hinweis_umschalten(id);
        }
        trenner(ui);
        ui.label(txt("Drehung"));
        let mut g = self.text.drehen.unwrap_or(t.drehung);
        let r = ui.add_sized(
            [62., 24.],
            DragValue::new(&mut g).speed(1.).range(-360.0..=360.0).suffix("°").max_decimals(1),
        );
        if r.dragged() {
            self.text.drehen = Some(g);
        } else if r.drag_stopped() || r.changed() {
            self.text.drehen = None;
            if let Err(e) = (Auftrag::Drehen { id, grad: g }).ausfuehren(self) {
                self.note(e, true);
            }
        }
        if t.bezug.is_none() {
            trenner(ui);
            if ui.button("Bearbeiten").on_hover_text("Doppelklick oder Enter").clicked() {
                self.text_bearbeiten(id);
            }
        }
    }

    /// Rechtsklickmenü auf einem Text.
    pub(crate) fn kontext_text(&mut self, ui: &mut Ui, id: u32) {
        use crate::kontext::punkt;
        let Some(t) = self.book.texte.get(id).cloned() else {
            ui.close_menu();
            return;
        };
        ui.add_space(2.);
        let name = if t.bezug.is_some() { "Beschriftung" } else { "Text" };
        ui.label(bold(format!("{name} {id}"), 12.5).color(crate::app::SUB));
        ui.separator();
        if t.bezug.is_none() && punkt(ui, "Bearbeiten", "Doppelklick") {
            self.text_bearbeiten(id);
        }
        ui.menu_button("Größe", |ui| {
            for v in GROESSEN {
                if ui.selectable_label(t.groesse == v, mm(v)).clicked() {
                    self.text_aendern(id, |t, _| t.groesse = v);
                    ui.close_menu();
                }
            }
        });
        if punkt(ui, if t.rahmen { "Rahmen entfernen" } else { "Rahmen" }, "") {
            self.text_aendern(id, |t, _| t.rahmen = !t.rahmen);
        }
        if punkt(ui, if t.hinweis.is_some() { "Hinweislinie entfernen" } else { "Hinweislinie" }, "") {
            self.text_hinweis_umschalten(id);
        }
        if punkt(ui, "Um 90° drehen", "") {
            if let Err(e) = (Auftrag::Drehen { id, grad: t.drehung + 90. }).ausfuehren(self) {
                self.note(e, true);
            }
        }
        if punkt(ui, "Kopieren", "") {
            let f = mm_zu_m(self.book.meta.scale) * t.groesse * 2.;
            match (Auftrag::Kopieren { id, um: Pt::new(f, f) }).ausfuehren(self) {
                Ok(neu) => self.text.gewaehlt = Some(neu),
                Err(e) => self.note(e, true),
            }
        }
        ui.separator();
        if punkt(ui, "Löschen", "Entf") {
            if let Err(e) = (Auftrag::Loeschen { id }).ausfuehren(self) {
                self.note(e, true);
            }
            self.text.gewaehlt = None;
        }
    }
}
