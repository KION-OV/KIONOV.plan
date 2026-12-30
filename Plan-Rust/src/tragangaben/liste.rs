//! Liste vor der Übergabe unter „Baustelle → Fachmodule → KIONOV.struct“:
//! ungeklärte Bauteile mit Sprung und gemeinsamer Angabe für mehrere Teile.
use super::ansicht::Eingabe;
use super::auftrag::Zahlen;
use super::bauteile::{bauteile, Bauteil, Ziel};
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
    fokus: Option<String>,
    fokus_gewechselt: bool,
    geschoss: Option<usize>,
    nur_waende: bool,
    typ: String,
    rolle: Option<bool>,
    bestaetigung: Option<(Auftrag, Vec<super::Angabe>)>,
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
        self.bestaetigung = None;
    }

    // Die Markierung im Plan ist kein Auftrag zur Sammeländerung.
    pub(crate) fn fokus(&mut self, key: Option<String>) {
        self.fokus_gewechselt = self.fokus != key;
        self.fokus = key;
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
        ui.horizontal_wrapped(|ui|{
            ComboBox::from_id_salt("Traggeschoss").selected_text(self.geschoss.map_or_else(||"Alle Geschosse".to_owned(),|ix|book.level_name(ix))).show_ui(ui,|ui|{
                ui.selectable_value(&mut self.geschoss,None,"Alle Geschosse");
                for ix in 0..book.house.as_ref().map_or(1,|h|h.levels.len()) {
                    ui.selectable_value(&mut self.geschoss,Some(ix),book.level_name(ix));
                }
            });
            ui.checkbox(&mut self.nur_waende,"Nur Wände");
            if self.nur_waende {
                ui.add(TextEdit::singleline(&mut self.typ).hint_text("Wandtyp").desired_width(140.));
            }
            ui.checkbox(&mut self.alle, "Auch geklärte Bauteile zeigen");
            if self.alle {
                ComboBox::from_id_salt("Tragrolle").selected_text(match self.rolle{None=>"Alle Rollen",Some(true)=>"tragend",Some(false)=>"nicht tragend"}).show_ui(ui,|ui|{
                    ui.selectable_value(&mut self.rolle,None,"Alle Rollen");
                    ui.selectable_value(&mut self.rolle,Some(true),"tragend");
                    ui.selectable_value(&mut self.rolle,Some(false),"nicht tragend");
                });
            }
        });
        let typ=self.typ.trim().to_lowercase();
        let alle = self.alle;
        let zeilen: Vec<&Bauteil> = teile
            .iter()
            .filter(|t| self.geschoss.is_none_or(|ix|ix==t.ebene))
            .filter(|t| !self.nur_waende || matches!(t.ziel,Ziel::Wand(id) if typ.is_empty() || book.types.label(id).is_some_and(|s|s.to_lowercase().contains(&typ))))
            .filter(|t| if alle {self.rolle.is_none_or(|rolle|angaben.zu(&t.key).is_some_and(|a|a.tragend==rolle))}else{angaben.zu(&t.key).is_none()})
            .collect();
        // Gewählt bleibt nur, was die Liste auch zeigt.
        self.wahl.retain(|k| zeilen.iter().any(|t| t.key == *k));
        let position = self.fokus.as_ref().and_then(|k| zeilen.iter().position(|t| t.key == *k));
        if self.fokus.is_some() && position.is_none() {
            ui.label(txt("Die ausgewählte Wand ist ausgefiltert.").color(WARNUNG));
        }
        if zeilen.is_empty() {
            ui.label(txt("Keine Bauteile für diesen Filter."));
        } else {
            let mut rollen = ScrollArea::vertical().id_salt("tragangaben.liste").max_height(190.);
            if let Some(ix) = position.filter(|_| self.fokus_gewechselt) {
                rollen = rollen.vertical_scroll_offset(ix as f32 * (ZEILE + ui.spacing().item_spacing.y));
            }
            rollen.show_rows(ui, ZEILE, zeilen.len(), |ui, sichtbar| {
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
                if ui.button("Alle ungeklärten Treffer wählen").clicked() {
                    self.wahl = zeilen.iter().filter(|t|angaben.zu(&t.key).is_none()).map(|t| t.key.clone()).collect();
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
        } else {
            self.bestaetigung = None;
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
        // Eine Bestätigung gilt ausschließlich für die sichtbaren bisherigen Angaben.
        let vorher: Vec<_> = self.wahl.iter()
            .filter_map(|key| book.tragangaben.zu(key).cloned()).collect();
        let belegt = vorher.len();
        if !self.bestaetigung.as_ref().is_some_and(|(a, alt)| a == &auftrag && alt == &vorher) {
            self.bestaetigung = None;
        }
        if belegt > 0 {
            let mut ok = self.bestaetigung.is_some();
            if ui.checkbox(&mut ok, format!("{belegt} vorhandene Angaben ersetzen oder lösen")).changed() {
                self.bestaetigung = ok.then(|| (auftrag.clone(), vorher));
            }
        }
        ui.add_enabled(
            vorschau.is_ok() && (belegt == 0 || self.bestaetigung.is_some()),
            Button::new("Tragangaben übernehmen"),
        )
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
            let aktiv = self.fokus.as_ref() == Some(&t.key);
            let zeigen = ui.selectable_label(aktiv, if aktiv { "Im Plan" } else { "Zeigen" }).clicked();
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
