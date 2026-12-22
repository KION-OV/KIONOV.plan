//! DET-01 · Anzeige der offenen Detailaufträge in der Auftragsleiste und
//! am geöffneten Bauteil. Jede Schaltfläche ruft dieselbe Fachoperation auf
//! wie der Agent.
use super::{Auftrag, Befehl, Durch};
use crate::app::{bold, txt, Plan, EDGE, GUT, INK, SUB, TEAL, WARNUNG};
use eframe::egui::*;

enum Wahl {
    Oeffnen(u32, crate::detail::Cut),
    Erledigt(u32, String),
}

fn zeile(ui: &mut Ui, o: &Auftrag, ebene: &str, lage: Option<&str>, oeffnen: &str, wahl: &mut Option<Wahl>) {
    Frame::new()
        .stroke(Stroke::new(1f32, EDGE))
        .corner_radius(9)
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(bold(o.kennung(), 13.).color(INK));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(txt(ebene).size(12.).color(SUB));
                });
            });
            let gruende = o.gruende();
            for g in gruende.iter().take(3) {
                ui.label(txt(g).size(12.).color(SUB));
            }
            if gruende.len() > 3 {
                ui.label(txt(format!("und {} weitere Merkmale", gruende.len() - 3)).size(12.).color(SUB));
            }
            let stand = format!(
                "Stand {} · Revision {} → {}{}",
                &o.stand()[..8],
                o.ausgang_revision,
                o.revision,
                if o.aenderungen > 1 { format!(" · {} Änderungen", o.aenderungen) } else { String::new() }
            );
            ui.label(txt(stand).size(12.).color(SUB));
            match o.aktueller_vorschlag() {
                Some(v) => {
                    ui.label(txt(format!("Vorschlag zu diesem Stand: {}", v.text)).size(12.).color(GUT));
                }
                None if o.veraltet > 0 => {
                    ui.label(
                        txt(format!("Älterer Vorschlag verworfen ({}) · Modell hat sich geändert", o.veraltet))
                            .size(12.)
                            .color(WARNUNG),
                    );
                }
                None => {}
            }
            if let Some(l) = lage.filter(|_| o.aktueller_vorschlag().is_none()) {
                ui.label(txt(l).size(12.).color(TEAL));
            }
            ui.horizontal(|ui| {
                if crate::detail_ui::button(ui, 140., oeffnen, true).clicked() {
                    *wahl = Some(Wahl::Oeffnen(o.teil, o.anschluss.cut()));
                }
                if crate::detail_ui::button(ui, 100., "Geprüft", false)
                    .on_hover_text("Der aktuelle Stand wird zum neuen Ausgang. Am Detail ändert sich nichts.")
                    .clicked()
                {
                    *wahl = Some(Wahl::Erledigt(o.teil, o.anschluss.name().into()));
                }
            });
        });
    ui.add_space(4.);
}

impl Plan {
    fn detailauftrag_waehlen(&mut self, wahl: Option<Wahl>) {
        match wahl {
            Some(Wahl::Oeffnen(id, cut)) => {
                self.open_detail(id);
                if self.ng.open && self.ng.id == id {
                    self.ng.view(cut);
                    self.ng.agenda = false;
                }
            }
            Some(Wahl::Erledigt(teil, anschluss)) => {
                let befehl = Befehl::Erledigt { teil, anschluss, durch: Durch::Hand };
                match self.detailauftrag(&befehl) {
                    Ok(t) => self.note(t, false),
                    Err(e) => self.note(e, true),
                }
            }
            None => {}
        }
    }

    /// Anzahl offener Detailaufträge nach Modelländerungen.
    pub(crate) fn detailauftraege_offen(&self) -> usize {
        self.book.detailauftraege.offen.len()
    }

    /// Abschnitt „Nach Änderung prüfen“ in der Liste der Detailaufträge.
    pub(crate) fn detailauftraege_liste(&mut self, ui: &mut Ui) {
        let offen = self.book.detailauftraege.offen.clone();
        ui.horizontal(|ui| {
            ui.label(bold("Nach Änderung prüfen", 14.));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(txt(format!("{} offen", offen.len())).color(if offen.is_empty() { SUB } else { TEAL }));
            });
        });
        if offen.is_empty() {
            ui.label(txt("Keine Anschlüsse betroffen. Ändert sich eine Wand, ein Fenster oder die Decke, erscheinen die betroffenen Details hier."));
            ui.separator();
            return;
        }
        ui.label(txt("Nur geänderte Anschlüsse. Das Modell ändert kein Detail selbst."));
        let mut wahl = None;
        ScrollArea::vertical()
            .id_salt("Detailaufträge nach Änderung")
            .max_height(260.)
            .show(ui, |ui| {
                for o in &offen {
                    let ebene = self.book.level_name(o.ebene);
                    zeile(ui, o, &ebene, self.hintergrund_lage(o.teil), "Detail öffnen", &mut wahl);
                }
            });
        ui.separator();
        self.detailauftrag_waehlen(wahl);
    }

    /// Offene Aufträge des gerade geöffneten Bauteils in der Detailansicht.
    pub(crate) fn detailauftraege_am_bauteil(&mut self, ui: &mut Ui, id: u32) {
        let liste: Vec<_> = self.book.detailauftraege.fuer(id).cloned().collect();
        if liste.is_empty() {
            return;
        }
        ui.label(bold(format!("Nach Änderung prüfen · {}", liste.len()), 13.).color(WARNUNG));
        let mut wahl = None;
        for o in &liste {
            let ebene = self.book.level_name(o.ebene);
            zeile(ui, o, &ebene, self.hintergrund_lage(o.teil), "Anschluss zeigen", &mut wahl);
        }
        self.detailauftrag_waehlen(wahl);
    }
}
