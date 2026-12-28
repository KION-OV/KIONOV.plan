//! Bedienung der Giebelöffnungen: Rechtsklick auf eine Außenwand unter dem
//! Dach. „Fenster im Giebel einsetzen“ setzt ein Fenster an die Stelle des
//! Klicks und öffnet das Fenster mit den Maßen. Jede Übernahme läuft über
//! [`Aenderung::Giebel`] und ist ein Schritt für Strg+Z.
use super::giebel::{self, Giebelart, Giebeloeffnung};
use super::*;
use crate::app::{bold, txt, Plan, RED, SUB, TEAL};
use crate::kontext::punkt;
use eframe::egui::*;

/// Zustand des Fensters. Der Entwurf gilt erst nach „Übernehmen“.
pub(crate) struct Dialog {
    /// Gespeicherter Stand, auf dem der Entwurf beruht.
    pub basis: Giebeloeffnung,
    pub entwurf: Giebeloeffnung,
    /// Letzte Prüfung mit Entwurf und Modellstand.
    pruefung: Option<(Giebeloeffnung, u64, Result<(), String>)>,
}

enum Wahl {
    Uebernehmen,
    Verwerfen,
    Entfernen,
}

/// Eingabe in Millimetern für einen Wert in Metern.
fn mm(ui: &mut Ui, titel: &str, wert: &mut f64, von: f64, bis: f64) {
    ui.label(txt(titel));
    let mut v = *wert * 1000.;
    let feld = DragValue::new(&mut v).speed(5.).range(von * 1000.0..=bis * 1000.).max_decimals(0).suffix(" mm");
    if ui.add(feld).changed() {
        *wert = v / 1000.;
    }
    ui.end_row();
}
fn knopf(ui: &mut Ui, an: bool, label: &str) -> bool {
    let r = ui.add_enabled(an, Button::new(label).min_size(vec2(0., 36.)));
    #[cfg(test)]
    ui.ctx().data_mut(|d| d.insert_temp(Id::new(("Giebel", label)), r.rect));
    r.clicked()
}

impl Plan {
    /// Einträge im Rechtsklickmenü einer Wand.
    pub(crate) fn giebel_menue(&mut self, ui: &mut Ui, wand: u32, p: Pt) {
        let Some(k) = giebel::giebel_an(&self.doc, &self.book, wand) else { return };
        for e in &k.fenster {
            if punkt(ui, &format!("{} …", e.oeffnung.name), "") {
                self.giebel_oeffnen(&e.oeffnung.id);
            }
        }
        // Über einer Traufwand ist kein Platz, dort bleibt der Eintrag weg.
        let platz = giebel::vorschlag(&self.doc, &self.book, wand, p).is_some();
        if platz && punkt(ui, "Fenster im Giebel einsetzen", "") {
            self.giebel_einsetzen(wand, p);
        }
    }
    pub(crate) fn giebel_einsetzen(&mut self, wand: u32, p: Pt) {
        let Some(o) = giebel::vorschlag(&self.doc, &self.book, wand, p) else {
            return self.note("Über dieser Wand ist kein Platz für ein Fenster von mindestens 40 × 40 cm.", true);
        };
        let r = self.dach_setzen(Aenderung::Giebel { dach: o.dach.clone(), oeffnung: o });
        if r.is_ok() {
            if let Some(id) = giebel::alle(&self.book).last().map(|o| o.id.clone()) {
                self.giebel_oeffnen(&id);
            }
        }
        self.dach_melden(r);
    }
    pub(crate) fn giebel_oeffnen(&mut self, id: &str) {
        self.rahmen.dach.giebel = giebel::alle(&self.book)
            .iter()
            .find(|o| o.id == id)
            .map(|o| Dialog { basis: o.clone(), entwurf: o.clone(), pruefung: None });
    }

    /// Fenster „Giebelfenster“. Einmal je Bild.
    pub(crate) fn giebel_fenster(&mut self, c: &Context) {
        let Some(mut g) = self.rahmen.dach.giebel.take() else { return };
        // Rücknahme oder Agent haben den gespeicherten Stand geändert.
        let Some(jetzt) = giebel::alle(&self.book).iter().find(|o| o.id == g.basis.id) else { return };
        if *jetzt != g.basis {
            g.basis = jetzt.clone();
            g.entwurf = jetzt.clone();
        }
        let stand = self.revision.epoch();
        if !g.pruefung.as_ref().is_some_and(|(o, s, _)| *o == g.entwurf && *s == stand) {
            let a = Aenderung::Giebel { dach: g.entwurf.dach.clone(), oeffnung: g.entwurf.clone() };
            g.pruefung = Some((g.entwurf.clone(), stand, self.dach_pruefen(a).map(|_| ())));
        }
        let ergebnis = g.pruefung.as_ref().map_or(Ok(()), |p| p.2.clone());
        let dach = daecher(&self.book).iter().find(|d| d.id == g.basis.dach).map_or(String::new(), |d| d.name.clone());
        let mut offen = true;
        let mut wahl = None;
        Window::new(g.basis.name.clone())
            .id(Id::new("giebelfenster"))
            .open(&mut offen)
            .default_width(360.)
            .resizable(false)
            .collapsible(false)
            .show(c, |ui| {
                let e = &mut g.entwurf;
                ui.label(txt(format!("Wand #{} · {dach}", e.wand)).color(SUB));
                ui.add_space(6.);
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut e.art, Giebelart::Fenster, "Fenster");
                    ui.selectable_value(&mut e.art, Giebelart::Oeffnung, "Offene Öffnung");
                });
                ui.add_space(6.);
                Grid::new("giebelmasse").num_columns(2).spacing([16., 6.]).show(ui, |ui| {
                    ui.label(txt("Name"));
                    ui.add(TextEdit::singleline(&mut e.name).desired_width(180.));
                    ui.end_row();
                    mm(ui, "Mitte ab Wandanfang", &mut e.mitte, -1., 200.);
                    mm(ui, "Unterkante über Fußboden", &mut e.unten, 0., 100.);
                    mm(ui, "Breite", &mut e.breite, 0.2, 6.);
                    mm(ui, "Höhe", &mut e.hoehe, 0.2, 4.);
                    mm(ui, "Sturzhöhe bis Dachunterseite", &mut e.sturz, 0., 1.);
                });
                ui.add_space(8.);
                match &ergebnis {
                    Ok(()) => ui.label(bold("Öffnung und Sturz liegen ganz im Giebel.", 13.).color(TEAL)),
                    Err(e) => ui.label(bold(e.as_str(), 13.).color(RED)),
                };
                ui.label(txt("Die Sturzhöhe ist ein Entwurfsmaß und keine Bemessung.").color(SUB));
                ui.add_space(8.);
                let geaendert = g.entwurf != g.basis;
                ui.horizontal(|ui| {
                    if knopf(ui, geaendert && ergebnis.is_ok(), "Übernehmen") {
                        wahl = Some(Wahl::Uebernehmen);
                    }
                    if knopf(ui, geaendert, "Verwerfen") {
                        wahl = Some(Wahl::Verwerfen);
                    }
                    if knopf(ui, true, "Entfernen") {
                        wahl = Some(Wahl::Entfernen);
                    }
                });
                ui.label(txt("Nach dem Übernehmen nimmt Strg+Z den Schritt zurück.").color(SUB));
            });
        let (dach, id) = (g.basis.dach.clone(), g.basis.id.clone());
        let auftrag = match wahl {
            Some(Wahl::Uebernehmen) => Some(Aenderung::Giebel { dach, oeffnung: g.entwurf.clone() }),
            Some(Wahl::Entfernen) => Some(Aenderung::GiebelEntfernen { dach, id }),
            Some(Wahl::Verwerfen) => {
                g.entwurf = g.basis.clone();
                None
            }
            None => None,
        };
        if offen {
            self.rahmen.dach.giebel = Some(g);
        }
        if let Some(a) = auftrag {
            let r = self.dach_setzen(a);
            self.dach_melden(r);
        }
    }
}
