//! Rechenregeln im Fenster: Profil wählen, Quelle, Stand und Beleg jeder Regel
//! lesen, eigenes Profil als Kopie anlegen und ändern.
use super::profil::{eingebaut, Beleg, Posten, Profil, Profilart};
use super::Auftrag;
use crate::app::{bold, txt, INK, SUB, WARNUNG};
use crate::detail::Book;
use eframe::egui::*;

#[derive(Default)]
pub(super) struct Eingabe {
    name: String,
    quelle: String,
    stand: String,
    /// Regel, deren Wert gerade eingegeben wird.
    posten: Option<Posten>,
    wert: String,
    fundstelle: String,
}
impl Eingabe {
    /// Nach dem Übernehmen sind die Felder wieder frei.
    pub fn uebernommen(&mut self, a: &Auftrag) {
        if matches!(a, Auftrag::ProfilAnlegen { .. } | Auftrag::ProfilRegel { .. }) {
            *self = Self::default();
        }
    }
}

/// Freier Schlüssel für ein eigenes Profil.
fn freier_schluessel(book: &Book) -> String {
    (1..).map(|n| format!("eigen-{n}")).find(|k| book.einheiten.finde_profil(k).is_none()).unwrap_or_default()
}

fn farbe(b: Beleg) -> Color32 {
    if b.zu_pruefen() {
        WARNUNG
    } else {
        SUB
    }
}

pub(super) fn zeigen(ui: &mut Ui, book: &Book, w: &mut Eingabe, sofort: &mut Option<Auftrag>) {
    for art in [Profilart::Wohnflaeche, Profilart::Grundflaeche] {
        let p = book.einheiten.profil(art);
        ui.label(bold(art.titel(), 13.).color(SUB));
        ComboBox::from_id_salt(("einheiten.profil", art.titel())).width(320.).selected_text(txt(p.name.as_str())).show_ui(ui, |ui| {
            for x in eingebaut().iter().chain(book.einheiten.profile.values()).filter(|x| x.art == art) {
                if ui.selectable_label(x.schluessel == p.schluessel, txt(x.name.as_str())).clicked()
                    && x.schluessel != p.schluessel
                {
                    *sofort = Some(Auftrag::ProfilWaehlen { profil: x.schluessel.clone() });
                }
            }
        });
        ui.label(txt(format!("Quelle: {}", p.quelle)));
        ui.label(txt(format!("Stand: {}", p.stand)));
        let eigen = book.einheiten.profile.contains_key(&p.schluessel);
        regeln(ui, p, eigen, w, sofort);
        for g in &p.grundsaetze {
            ui.label(txt(g.text.as_str()).size(11.5).color(INK));
            ui.label(txt(format!("{} · {}", g.beleg.titel(), g.fundstelle)).size(11.).color(farbe(g.beleg)));
        }
        if eigen && ui.button(txt("Eigenes Profil entfernen")).clicked() {
            *sofort = Some(Auftrag::ProfilEntfernen { profil: p.schluessel.clone() });
        }
        ui.separator();
    }
    kopie(ui, book, w, sofort);
}

fn regeln(ui: &mut Ui, p: &Profil, eigen: bool, w: &mut Eingabe, sofort: &mut Option<Auftrag>) {
    let zeilen: Vec<Posten> = Posten::ALLE.iter().copied().filter(|x| x.fuer(p.art)).collect();
    Grid::new(("einheiten.regeln", &p.schluessel)).num_columns(3).striped(true).show(ui, |ui| {
        for posten in zeilen {
            let r = p.regel(posten);
            let name = txt(posten.titel()).size(11.5);
            if eigen {
                if ui.selectable_label(w.posten == Some(posten), name).on_hover_text("Wert ändern").clicked() {
                    w.posten = Some(posten);
                    // Anteile stehen in Prozent, Höhen, Querschnitt und Faktor unverändert.
                    w.wert = r.wert.map_or_else(String::new, |v| super::zahl(v * faktor(posten), 2));
                    w.fundstelle = r.fundstelle.clone();
                }
            } else {
                ui.label(name);
            }
            let hoechstens = r.hoechstens.map_or_else(String::new, |h| format!(", höchstens {} %", super::zahl(h * 100., 0)));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(txt(format!("{}{hoechstens}", r.anzeige(posten))).size(11.5))
            });
            ui.label(txt(r.beleg.titel()).size(11.).color(farbe(r.beleg))).on_hover_text(if r.fundstelle.is_empty() {
                "Keine Fundstelle"
            } else {
                r.fundstelle.as_str()
            });
            ui.end_row();
        }
    });
    let Some(posten) = w.posten.filter(|x| eigen && x.fuer(p.art)) else { return };
    ui.label(bold(posten.titel(), 12.).color(SUB));
    ui.horizontal(|ui| {
        let einheit = match posten.einheit() {
            "" if posten == Posten::Zuschlag => "Faktor",
            "" => "%",
            e => e,
        };
        ui.add(TextEdit::singleline(&mut w.wert).hint_text("offen").desired_width(70.));
        ui.label(txt(einheit).color(SUB));
        ui.add(TextEdit::singleline(&mut w.fundstelle).hint_text("Fundstelle").desired_width(190.));
        let text = w.wert.trim().replace(',', ".");
        let wert = if text.is_empty() { Ok(None) } else { text.parse::<f64>().map(|v| Some(v / faktor(posten))) };
        match wert {
            Ok(wert) => {
                if ui.button(txt("Regel übernehmen")).clicked() {
                    *sofort = Some(Auftrag::ProfilRegel {
                        profil: p.schluessel.clone(),
                        posten,
                        wert,
                        fundstelle: w.fundstelle.clone(),
                    });
                }
            }
            Err(_) => {
                ui.label(txt("Zahl eingeben oder leer lassen.").color(WARNUNG));
            }
        }
    });
}

/// Anzeige je gespeicherter Einheit: Anteile in Prozent.
fn faktor(p: Posten) -> f64 {
    if p.einheit().is_empty() && p != Posten::Zuschlag {
        100.
    } else {
        1.
    }
}

fn kopie(ui: &mut Ui, book: &Book, w: &mut Eingabe, sofort: &mut Option<Auftrag>) {
    ui.label(bold("Eigenes Profil anlegen", 13.).color(SUB));
    ui.label(txt("Die Regeln beginnen als Kopie. Danach jeden Wert mit Fundstelle ändern oder offen lassen.").color(SUB));
    for (feld, hinweis) in [
        (&mut w.name, "Name des Profils"),
        (&mut w.quelle, "Quelle, etwa Vertrag oder Verordnung"),
        (&mut w.stand, "Stand, etwa Ausgabe oder Datum"),
    ] {
        ui.add(TextEdit::singleline(feld).hint_text(hinweis).desired_width(320.));
    }
    let voll = [&w.name, &w.quelle, &w.stand].iter().all(|t| !t.trim().is_empty());
    ui.horizontal(|ui| {
        for (art, text) in [(Profilart::Wohnflaeche, "Wohnfläche kopieren"), (Profilart::Grundflaeche, "Grundflächen kopieren")] {
            let knopf = ui.add_enabled(voll, Button::new(txt(text)));
            if knopf.on_disabled_hover_text("Name, Quelle und Stand angeben.").clicked() {
                *sofort = Some(Auftrag::ProfilAnlegen {
                    vorlage: book.einheiten.profil(art).schluessel.clone(),
                    schluessel: freier_schluessel(book),
                    name: w.name.clone(),
                    quelle: w.quelle.clone(),
                    stand: w.stand.clone(),
                });
            }
        }
    });
}
