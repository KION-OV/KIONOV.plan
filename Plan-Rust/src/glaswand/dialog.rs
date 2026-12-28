//! Rechtsklick auf eine Wand, „Glastrennwand …“. Das Fenster bearbeitet einen
//! Entwurf und zeigt seine Mengen sofort. „Übernehmen“ schreibt ihn über
//! [`Auftrag`] als einen Schritt in das Projekt.
use super::{ansicht, raster, Auftrag, Glaswand};
use crate::app::{bold, txt, Plan, RED, SUB};
use crate::fassade::Ausrichtung;
use crate::kern::{Item, Kind};
use crate::tuer::{Angabe, Angabenart};
use eframe::egui::*;

#[derive(Default)]
pub(crate) struct Werkzeug {
    wand: Option<u32>,
    /// Gespeicherter Stand, auf dem der Entwurf beruht. Leer bei einer Wand
    /// ohne Raster.
    basis: Option<Glaswand>,
    entwurf: Glaswand,
    /// Neue Angabe: Art, Wert und Quelle.
    angabe: Option<(Angabenart, String, String)>,
    /// Kennwerte zum zuletzt gezeigten Entwurf.
    ergebnis: Option<((u64, u64), Glaswand, Result<String, String>)>,
}

fn mm(ui: &mut Ui, name: &str, wert: &mut f64, von: f64, bis: f64) {
    ui.label(txt(name));
    let mut v = *wert * 1000.;
    let feld = DragValue::new(&mut v).speed(1.).range(von * 1000.0..=bis * 1000.).max_decimals(1).suffix(" mm");
    if ui.add(feld).changed() {
        *wert = v / 1000.;
    }
    ui.end_row();
}

impl Plan {
    pub(crate) fn glaswand_oeffnen(&mut self, wand: u32) {
        let basis = self.book.glaswaende.zu(wand).cloned();
        let entwurf = basis.clone().unwrap_or_default();
        self.glaswand = Werkzeug { wand: Some(wand), basis, entwurf, ..Werkzeug::default() };
    }

    /// Mengen des Entwurfs, ohne den Projektstand zu ändern.
    fn glaswand_entwurf(&self, wand: u32, g: &Glaswand) -> Result<String, String> {
        let (d, neu, _) = Auftrag::alles(wand, g).anwenden(&self.doc, &self.book)?;
        let mut book = self.book.clone();
        book.glaswaende = neu;
        let w: &Item = d.items.iter().find(|w| w.id == wand).ok_or("Die Wand fehlt.")?;
        let r = raster(&d, &book, w).ok_or("Das Raster ist für diese Wand nicht möglich.")?;
        Ok(ansicht::kurz(&r.mengen()))
    }

    /// Fenster „Glastrennwand“. Einmal je Bild.
    pub(crate) fn glaswand_fenster(&mut self, c: &Context) {
        let Some(wand) = self.glaswand.wand else { return };
        if !self.doc.items.iter().any(|w| w.id == wand && w.kind == Kind::Wall) {
            self.glaswand = Werkzeug::default();
            return;
        }
        // Rücknahme oder Agent haben den gespeicherten Stand geändert.
        let jetzt = self.book.glaswaende.zu(wand).cloned();
        if jetzt != self.glaswand.basis {
            self.glaswand.entwurf = jetzt.clone().unwrap_or_default();
            self.glaswand.basis = jetzt;
        }
        let mut g = self.glaswand.entwurf.clone();
        let stand = (self.revision.epoch(), self.revision.current());
        if self.glaswand.ergebnis.as_ref().is_none_or(|(s, e, _)| *s != stand || *e != g) {
            self.glaswand.ergebnis = Some((stand, g.clone(), self.glaswand_entwurf(wand, &g)));
        }
        let ergebnis = self.glaswand.ergebnis.as_ref().map(|e| e.2.clone()).unwrap_or(Err(String::new()));
        let neu = self.glaswand.basis.is_none();
        let mut angabe = self.glaswand.angabe.clone();
        let mut offen = true;
        let mut auftrag = None;
        Window::new(format!("Glastrennwand · Wand {wand}{}", if neu { " (Entwurf)" } else { "" }))
            .id(Id::new("glaswand"))
            .open(&mut offen)
            .default_width(400.)
            .collapsible(false)
            .show(c, |ui| {
                Grid::new("glaswand-raster").num_columns(2).show(ui, |ui| {
                    mm(ui, "Pfostenabstand", &mut g.raster, 0.2, 6.);
                    ui.label(txt("Felder"));
                    ComboBox::from_id_salt("glaswand-ausrichtung").selected_text(g.ausrichtung.label()).show_ui(ui, |ui| {
                        for a in Ausrichtung::ALLE {
                            ui.selectable_value(&mut g.ausrichtung, a, a.label());
                        }
                    });
                    ui.end_row();
                    mm(ui, "Profil, Ansichtsbreite", &mut g.profil[0], 0.01, 0.3);
                    mm(ui, "Profil, Tiefe", &mut g.profil[1], 0.05, 0.5);
                    mm(ui, "Glasdicke", &mut g.glas, 0.004, 0.1);
                });
                ui.label(txt("Zusatzriegel, Achshöhe über dem Boden"));
                let mut weg = None;
                ui.horizontal_wrapped(|ui| {
                    for (k, z) in g.riegel.iter_mut().enumerate() {
                        let mut v = *z * 1000.;
                        if ui.add(DragValue::new(&mut v).speed(1.).range(0.0..=20_000.).suffix(" mm")).changed() {
                            *z = v / 1000.;
                        }
                        if ui.small_button("×").on_hover_text("Riegel entfernen").clicked() {
                            weg = Some(k);
                        }
                    }
                    if ui.button("Riegel hinzufügen").clicked() {
                        g.riegel.push(1.);
                    }
                });
                if let Some(k) = weg {
                    g.riegel.remove(k);
                }
                ui.add_space(6.);
                match &ergebnis {
                    Ok(t) => ui.label(txt(t)),
                    Err(e) => ui.label(txt(e).color(RED)),
                };
                if neu {
                    ui.label(txt("Vorgaben sind Beispielwerte ohne Herstellerbezug. Die Wand wird so dick wie das Profil tief ist.").color(SUB));
                }
                ui.add_space(6.);
                ui.horizontal(|ui| {
                    let geaendert = self.glaswand.basis.as_ref() != Some(&g);
                    if ui.add_enabled(ergebnis.is_ok() && geaendert, Button::new("Übernehmen")).clicked() {
                        auftrag = Some(Auftrag::alles(wand, &g));
                    }
                    if !neu && ui.button("Glasraster entfernen").clicked() {
                        auftrag = Some(Auftrag::Entfernen { wand });
                    }
                });
                if neu {
                    return;
                }
                ui.add_space(6.);
                ui.label(bold("Angaben mit Quelle", 12.));
                for (art, a) in &g.angaben {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(txt(format!("{}: {} · {}", art.titel(), a.wert, a.quelle)));
                        if ui.small_button("×").on_hover_text("Angabe entfernen").clicked() {
                            auftrag = Some(Auftrag::Angabe { wand, art: *art, angabe: None });
                        }
                    });
                }
                let (mut art, mut wert, mut quelle) =
                    angabe.clone().unwrap_or((Angabenart::Verglasung, String::new(), String::new()));
                ComboBox::from_id_salt("glaswand-angabe").selected_text(art.titel()).show_ui(ui, |ui| {
                    for a in Angabenart::ALLE {
                        ui.selectable_value(&mut art, a, a.titel());
                    }
                });
                ui.add(TextEdit::singleline(&mut wert).hint_text(art.beispiel()));
                ui.add(TextEdit::singleline(&mut quelle).hint_text("Quelle, etwa Datenblatt mit Datum"));
                let voll = !wert.trim().is_empty() && !quelle.trim().is_empty();
                angabe = Some((art, wert.clone(), quelle.clone()));
                if ui.add_enabled(voll, Button::new("Angabe speichern")).clicked() {
                    let (wert, quelle) = (wert.trim().to_owned(), quelle.trim().to_owned());
                    auftrag = Some(Auftrag::Angabe { wand, art, angabe: Some(Angabe { wert, quelle }) });
                    angabe = None;
                }
            });
        self.glaswand.entwurf = g;
        self.glaswand.angabe = angabe;
        if !offen {
            self.glaswand = Werkzeug::default();
        }
        if let Some(a) = auftrag {
            if let Err(e) = a.ausfuehren(self) {
                self.note(e, true);
            }
        }
    }
}
