//! Liste vor der Übergabe unter „Baustelle → Fachmodule → KIONOV.struct“:
//! ungeklärte Bauteile mit Sprung und gemeinsamer Angabe für mehrere Teile.
use super::ansicht::Eingabe;
use super::auftrag::Zahlen;
use super::bauteile::{bauteile, Bauteil};
use super::{titel, Auftrag};
use crate::app::{txt, GUT, RED, SUB, WARNUNG};
use crate::detail::Book;
use crate::kern::Doc;
use eframe::egui::*;
use std::collections::BTreeSet;

/// STRUCT liest die Angaben noch nicht. Der Satz entfällt mit dem Leser dort.
const HINWEIS: &str = "KIONOV.struct übernimmt diese Angaben noch nicht automatisch. Dort die Zuordnung danach von Hand eintragen.";
const ZEILE: f32 = 26.;

/// Sitzungszustand der Liste.
#[derive(Default)]
pub(crate) struct Liste {
    /// Auch geklärte Bauteile zeigen, um eine Angabe zu ändern.
    pub(super) alle: bool,
    pub(super) wahl: BTreeSet<String>,
    pub(super) eingabe: Eingabe,
}

/// Was nach dem Zeichnen zu tun ist.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Wunsch {
    Zeigen(String),
    Uebernehmen(Auftrag),
}

impl Liste {
    /// Nach dem Übernehmen beginnt die nächste Auswahl leer. Quelle und Stand
    /// bleiben stehen.
    pub(crate) fn uebernommen(&mut self) {
        self.wahl.clear();
    }

    pub(crate) fn zeigen(&mut self, ui: &mut Ui, doc: &Doc, book: &Book) -> Option<Wunsch> {
        let teile = bauteile(doc, book);
        let angaben = &book.tragangaben;
        let zahlen = Zahlen::aus(&teile, angaben);
        let mut wunsch = None;
        ui.separator();
        ui.strong("Tragangaben vor der Übergabe");
        ui.label(txt(zahlen.text()).color(if zahlen.offen == 0 { GUT } else { WARNUNG }));
        ui.label(txt(HINWEIS).color(SUB));
        // BIM-22: Belegte Eigenlast der Solaranlage, nur zum Ablesen.
        for t in crate::solar::eigenlasten(book).into_iter().chain(crate::gruendach::eigenlasten(book)) {
            ui.label(txt(t).color(SUB));
        }
        // BIM-25: Anstau auf Flachdächern, nur zum Ablesen.
        for t in crate::flachdach::anstautexte(book) {
            ui.label(txt(t).color(SUB));
        }
        // BIM-32: Lage und Lasten der Balkone, nur zum Ablesen.
        for t in crate::balkon::lastzeilen(book) {
            ui.label(txt(t).color(SUB));
        }
        ui.checkbox(&mut self.alle, "Auch geklärte Bauteile zeigen");
        let alle = self.alle;
        let zeilen: Vec<&Bauteil> = teile
            .iter()
            .filter(|t| alle || angaben.zu(&t.key).is_none())
            .collect();
        // Gewählt bleibt nur, was die Liste auch zeigt.
        self.wahl.retain(|k| zeilen.iter().any(|t| t.key == *k));
        if zeilen.is_empty() {
            ui.label(txt("Zu jedem Bauteil gibt es eine belegte Angabe."));
        } else {
            ScrollArea::vertical()
                .id_salt("tragangaben.liste")
                .max_height(190.)
                .show_rows(ui, ZEILE, zeilen.len(), |ui, sichtbar| {
                    // Rechts bleibt Platz für den Rollbalken.
                    let rand = Margin {
                        right: 14,
                        ..Margin::ZERO
                    };
                    Frame::new().inner_margin(rand).show(ui, |ui| {
                        for t in &zeilen[sichtbar] {
                            if self.zeile(ui, book, t) {
                                wunsch = Some(Wunsch::Zeigen(t.key.clone()));
                            }
                        }
                    });
                });
            ui.horizontal_wrapped(|ui| {
                if ui.button("Alle gezeigten wählen").clicked() {
                    self.wahl = zeilen.iter().map(|t| t.key.clone()).collect();
                }
                if ui
                    .add_enabled(!self.wahl.is_empty(), Button::new("Auswahl aufheben"))
                    .clicked()
                {
                    self.wahl.clear();
                }
            });
        }
        if !self.wahl.is_empty() {
            if let Some(a) = self.angabe(ui, &teile, book) {
                wunsch = Some(Wunsch::Uebernehmen(a));
            }
        }
        ui.separator();
        wunsch
    }

    /// Eingabe für die gewählten Bauteile mit Vorher und Nachher.
    fn angabe(&mut self, ui: &mut Ui, teile: &[Bauteil], book: &Book) -> Option<Auftrag> {
        ui.label(txt(match self.wahl.len() {
            1 => "Angabe für 1 Bauteil".to_owned(),
            n => format!("Angabe für {n} Bauteile"),
        }));
        self.eingabe.felder(ui);
        let auftrag = self.eingabe.auftrag(self.wahl.iter().cloned().collect());
        let vorschau = auftrag.vorschau(teile, &book.tragangaben);
        match &vorschau {
            Ok(v) => {
                ui.label(txt(format!("Vorher: {}", v.vorher.text())));
                ui.label(txt(format!("Nachher: {}", v.nachher.text())));
            }
            Err(e) => {
                ui.label(txt(e.as_str()).color(RED));
            }
        }
        ui.add_enabled(vorschau.is_ok(), Button::new("Tragangaben übernehmen"))
            .clicked()
            .then_some(auftrag)
    }

    /// Eine Zeile. `true`, wenn der Sprung gewünscht ist.
    fn zeile(&mut self, ui: &mut Ui, book: &Book, t: &Bauteil) -> bool {
        let angabe = book.tragangaben.zu(&t.key);
        let geplant = if t.geplant && angabe.is_none() {
            " · tragend geplant, ohne Beleg"
        } else {
            ""
        };
        let text = format!(
            "{} · {} · {}{geplant}",
            book.level_name(t.ebene),
            t.titel,
            titel(angabe)
        );
        ui.horizontal(|ui| {
            ui.set_height(ZEILE);
            // Schmale Fenster kürzen den Text, der Hinweis zeigt ihn ganz.
            ui.style_mut().wrap_mode = Some(TextWrapMode::Truncate);
            let zeigen = ui.button("Zeigen").clicked();
            let mut an = self.wahl.contains(&t.key);
            let r = ui.checkbox(&mut an, text.as_str());
            if r.changed() {
                if an {
                    self.wahl.insert(t.key.clone());
                } else {
                    self.wahl.remove(&t.key);
                }
            }
            let mut hinweis = text.clone();
            if let Some(s) = &t.stab {
                hinweis += &format!("\n{}", s.text()); // BIM-36
            }
            if let Some(a) = angabe {
                hinweis += &format!("\n{}", a.herkunft());
            }
            r.on_hover_text(hinweis);
            zeigen
        })
        .inner
    }
}
