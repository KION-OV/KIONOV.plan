//! Eigenschaften einer Tür: Platz für Tor und Tasche sowie Angaben mit Quelle.
//! Jede Eingabe wird als [`Auftrag`] der Öffnung ausgeführt.
use super::pruefung::{laenge, pruefe, Befund};
use super::{besonders, raumbedarf, Angabe, Angabenart, Raumbedarf};
use crate::app::{bold, txt, Plan, RED, SUB};
use crate::kern::Item;
use crate::oeffnung::{Auftrag, Ausstattung, Fluegelart};
use eframe::egui::*;
use std::sync::Arc;

/// Befund zum aktuellen Stand. Er wird nur nach einer Änderung neu berechnet.
fn befund(ui: &Ui, p: &Plan, id: u32) -> Arc<Option<Befund>> {
    let key = Id::new("tuer-befund");
    let stand = (id, p.revision.epoch(), p.revision.current());
    if let Some((s, b)) = ui.data(|d| d.get_temp::<((u32, u64, u64), Arc<Option<Befund>>)>(key)) {
        if s == stand {
            return b;
        }
    }
    let b = Arc::new(pruefe(&p.doc, &p.book, id));
    ui.data_mut(|d| d.insert_temp(key, (stand, b.clone())));
    b
}

/// Textfeld, das erst nach der Eingabe einen Wert liefert.
fn zeile(ui: &mut Ui, key: Id, wert: &str, hinweis: &str) -> Option<String> {
    let mut t = ui.data(|d| d.get_temp::<String>(key)).unwrap_or_else(|| wert.to_owned());
    let r = ui.add(TextEdit::singleline(&mut t).hint_text(hinweis).desired_width(ui.available_width() - 6.));
    if r.has_focus() || r.changed() {
        ui.data_mut(|d| d.insert_temp(key, t.clone()));
    }
    if r.lost_focus() {
        ui.data_mut(|d| d.remove::<String>(key));
        let t = t.trim().to_owned();
        return (t != wert).then_some(t);
    }
    None
}

fn meter(ui: &mut Ui, key: Id, wert: f64) -> Option<f64> {
    let mut v = ui.data(|d| d.get_temp::<f64>(key)).unwrap_or(wert * 1000.);
    let r = ui.add(DragValue::new(&mut v).speed(1.).range(0.0..=5000.).max_decimals(1).suffix(" mm"));
    if r.dragged() || r.has_focus() {
        ui.data_mut(|d| d.insert_temp(key, v));
        return None;
    }
    ui.data_mut(|d| d.remove::<f64>(key));
    ((v / 1000. - wert).abs() > 1e-9).then_some(v / 1000.)
}

impl Plan {
    /// Abschnitt „Tür und Tor“ in den Eigenschaften einer ausgestatteten Öffnung.
    pub(crate) fn tuer_eigenschaften(&mut self, ui: &mut Ui, item: &Item, a: &Ausstattung, auftraege: &mut Vec<Auftrag>) {
        let id = item.id;
        if let Some(art) = besonders(a).filter(|f| raumbedarf(*f).is_some()) {
            ui.add_space(4.);
            ui.label(bold("Platzbedarf", 12.));
            self.raumbedarf(ui, id, art, a.tuer.raumbedarf.as_ref(), auftraege);
            if let Some(b) = &*befund(ui, self, id) {
                for h in &b.hinweise {
                    ui.label(txt(h).color(RED));
                }
                if let Some(o) = &b.offen {
                    ui.label(txt(o).color(SUB));
                }
                if b.hinweise.is_empty() && b.offen.is_none() {
                    ui.label(txt("Der Platz reicht.").color(SUB));
                }
                Grid::new(("tuer-platz", id)).num_columns(3).spacing([10., 2.]).show(ui, |ui| {
                    for m in &b.masse {
                        ui.label(txt(m.name));
                        ui.label(txt(format!("vorhanden {}", m.vorhanden.map_or("offen".into(), laenge))));
                        ui.label(txt(format!("gebraucht {}", laenge(m.gebraucht))));
                        ui.end_row();
                    }
                });
            }
        }
        ui.add_space(4.);
        CollapsingHeader::new(bold("Beschlag, Schließung und Schutz", 12.))
            .id_salt(("tuer-angaben", id))
            .default_open(!a.tuer.angaben.is_empty())
            .show(ui, |ui| {
                for art in Angabenart::ALLE {
                    self.angabe(ui, id, art, a.tuer.angaben.get(&art), auftraege);
                }
                ui.label(txt("Eine Angabe zählt erst mit Quelle. Leeren entfernt sie.").color(SUB));
            });
    }

    fn angabe(&mut self, ui: &mut Ui, id: u32, art: Angabenart, ist: Option<&Angabe>, auftraege: &mut Vec<Auftrag>) {
        // Der erste der beiden Texte wartet, bis auch der zweite da ist.
        let halb = Id::new(("tuer-halb", id, art.titel()));
        let offen = ui.data(|d| d.get_temp::<[String; 2]>(halb));
        let werte = offen
            .clone()
            .unwrap_or_else(|| ist.map_or_else(Default::default, |a| [a.wert.clone(), a.quelle.clone()]));
        ui.label(txt(art.titel()));
        let wert = zeile(ui, Id::new(("tuer-wert", id, art.titel())), &werte[0], art.beispiel());
        let quelle = zeile(ui, Id::new(("tuer-quelle", id, art.titel())), &werte[1], "Quelle, etwa Datenblatt mit Datum");
        if wert.is_none() && quelle.is_none() {
            if offen.is_some() {
                ui.label(txt("Wert und Quelle eintragen, dann wird die Angabe gespeichert.").color(SUB));
            }
            return;
        }
        let neu = [wert.unwrap_or_else(|| werte[0].clone()), quelle.unwrap_or_else(|| werte[1].clone())];
        ui.data_mut(|d| d.remove::<[String; 2]>(halb));
        match (neu[0].is_empty(), neu[1].is_empty()) {
            (true, _) if ist.is_some() => auftraege.push(Auftrag::Angabe { id, art, angabe: None }),
            (true, true) => {}
            (false, false) => {
                let [wert, quelle] = neu;
                auftraege.push(Auftrag::Angabe { id, art, angabe: Some(Angabe { wert, quelle }) });
            }
            _ => ui.data_mut(|d| d.insert_temp(halb, neu)),
        }
    }

    fn raumbedarf(&mut self, ui: &mut Ui, id: u32, art: Fluegelart, ist: Option<&Raumbedarf>, auftraege: &mut Vec<Auftrag>) {
        let Some(r) = ist else {
            if ui.button("Beispielwerte eintragen").clicked() {
                auftraege.push(Auftrag::Raumbedarf { id, raumbedarf: raumbedarf(art) });
            }
            return;
        };
        let namen = match art {
            Fluegelart::Tasche => ["", "Zuschlag zur Flügelbreite", "Kleinste Wanddicke"],
            Fluegelart::Roll => ["Höhe über dem Sturz", "Je Seite", "Tiefe des Kastens"],
            _ => ["Höhe über dem Sturz", "Je Seite", "Zuschlag zur Torhöhe"],
        };
        let mut neu = r.clone();
        let mut geaendert = false;
        Grid::new(("tuer-bedarf", id)).num_columns(2).spacing([10., 2.]).show(ui, |ui| {
            for (k, wert) in [&mut neu.sturz, &mut neu.seite, &mut neu.tiefe].into_iter().enumerate() {
                if namen[k].is_empty() {
                    continue;
                }
                ui.label(txt(namen[k]));
                if let Some(v) = meter(ui, Id::new(("tuer-bedarf", id, k)), *wert) {
                    *wert = v;
                    geaendert = true;
                }
                ui.end_row();
            }
            ui.label(txt("Quelle"));
            if let Some(q) = zeile(ui, Id::new(("tuer-bedarf-quelle", id)), &r.quelle, "Quelle").filter(|q| !q.is_empty()) {
                neu.quelle = q;
                geaendert = true;
            }
            ui.end_row();
        });
        if geaendert {
            auftraege.push(Auftrag::Raumbedarf { id, raumbedarf: Some(neu) });
        }
    }
}
