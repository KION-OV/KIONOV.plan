//! BIM-36 · Eingabe der Dachform: Auswahl und Maße in der Infoleiste für das
//! nächste Dach, Maße und Sparrenlage im Rechtsklickmenü für ein vorhandenes.
use super::*;
use crate::app::{txt, Plan};
use eframe::egui::{ComboBox, DragValue, Id, Response, Ui};

/// Achsabstände im Menü. Andere Werte setzt der Fachauftrag.
const ABSTAENDE: [f64; 8] = [0.5, 0.6, 0.625, 0.7, 0.75, 0.8, 0.9, 1.];

/// Lage der Bedienelemente für die Tests mit Zeigerereignissen.
fn geklickt(ui: &Ui, name: &str, r: Response) -> bool {
    #[cfg(test)]
    ui.ctx().data_mut(|d| d.insert_temp(Id::new(("Dachform", name)), r.rect));
    let _ = (ui, name);
    r.clicked()
}
/// Länge oder Winkel. 0 bedeutet bei einem neuen Dach „Vorschlag“.
fn zahl(ui: &mut Ui, titel: &str, wert: &mut Option<f64>, max: f64, einheit: &'static str, neu: bool) {
    ui.label(txt(titel));
    let mut v = wert.unwrap_or(0.);
    let (stellen, schritt) = if einheit == "°" { (1, 0.5) } else { (2, 0.01) };
    let unten = if neu { 0. } else { 0.1 };
    let feld = DragValue::new(&mut v).speed(schritt).range(unten..=max).custom_formatter(move |v, _| {
        if neu && v <= 0. {
            "Vorschlag".into()
        } else {
            format!("{v:.stellen$}{einheit}").replace('.', ",")
        }
    });
    let feld = feld.custom_parser(|s| s.trim().trim_end_matches(['m', '°', ' ']).replace(',', ".").parse().ok());
    if ui.add_sized([78., 26.], feld).changed() {
        *wert = (v > 0.).then_some(v);
    }
}

/// Eingabefelder einer Dachform. `neu` gilt für das nächste Dach, dort darf
/// ein Maß offen bleiben.
fn felder(ui: &mut Ui, form: Form, m: &mut Formmasse, neu: bool) {
    match form {
        Form::Krueppelwalm => zahl(ui, "Walm ab", &mut m.hoehe, 30., " m", neu),
        Form::Mansard => {
            zahl(ui, "Knick", &mut m.hoehe, 15., " m", neu);
            zahl(ui, "Neigung oben", &mut m.oben, 65., "°", neu);
            let mut giebel = m.giebel.unwrap_or(true);
            if ui.checkbox(&mut giebel, "Giebel").on_hover_text("Aus: Das Mansarddach ist ringsum abgewalmt.").changed() {
                m.giebel = Some(giebel);
            }
        }
        Form::Shed => {
            ui.label(txt("Sheds"));
            let mut n = m.sheds.unwrap_or(0);
            let feld = DragValue::new(&mut n).speed(0.05).range(if neu { 0 } else { 2 }..=8);
            let feld = feld.custom_formatter(|v, _| if v < 1. { "Vorschlag".into() } else { format!("{v:.0}") });
            if ui.add_sized([78., 26.], feld).changed() {
                m.sheds = (n > 0).then_some(n.max(2));
            }
            ui.label(txt("Glas"));
            for r in Richtung::ALLE {
                let kurz = match r {
                    Richtung::Oben => "oben",
                    Richtung::Rechts => "rechts",
                    Richtung::Unten => "unten",
                    Richtung::Links => "links",
                };
                if ui.selectable_label(m.richtung == Some(r), kurz).on_hover_text(format!("Glasflächen zeigen {}", r.titel())).clicked() {
                    m.richtung = if neu && m.richtung == Some(r) { None } else { Some(r) };
                }
            }
        }
        _ => {}
    }
}

impl Plan {
    /// Dachform und ihre Maße für das nächste Dach.
    pub(super) fn formwahl(&self, ui: &mut Ui, v: &mut vorgang::Vorgabe) {
        ui.label(txt("Dachform"));
        let mut wahl = v.form;
        // Hoch genug, damit alle Formen ohne Scrollen sichtbar sind.
        let liste = ComboBox::from_id_salt("Dachform").width(150.).height(340.).selected_text(v.form.titel()).show_ui(ui, |ui| {
            for f in Form::ALLE {
                let r = ui.selectable_label(wahl == f, f.titel());
                if geklickt(ui, f.titel(), r) {
                    wahl = f;
                }
            }
        });
        geklickt(ui, "Liste", liste.response);
        if wahl != v.form {
            v.neigung = wahl.neigung_nach(v.form, v.neigung);
            if (v.ueberstand - v.form.startueberstand()).abs() < 1e-9 {
                v.ueberstand = wahl.startueberstand();
            }
            v.masse = Formmasse::default();
            // Ziegel auf 2 % Gefälle passen nicht, Kies auf 35° auch nicht.
            let flach = Dachtyp::finden(&v.typ).is_some_and(|t| t.flach);
            if flach != (wahl == Form::Flach) || wahl == Form::Tonne {
                v.typ = typ_fuer(wahl, self.book.house.is_some()).into();
            }
            v.form = wahl;
        }
        felder(ui, v.form, &mut v.masse, true);
    }

    /// Maße der Dachform und Sparrenlage im Rechtsklickmenü.
    pub(super) fn kontext_form(&mut self, ui: &mut Ui, d: &Dach) {
        let alt = d.formmasse();
        if alt != Formmasse::default() {
            ui.menu_button("Maße der Dachform", |ui| {
                // Die Eingabe bleibt im Menü, bis sie übernommen wird.
                let id = Id::new(("Formmasse", &d.id));
                let stand = ui.data(|x| x.get_temp::<(Formmasse, Formmasse)>(id));
                let mut m = stand.filter(|s| s.0 == alt).map_or(alt, |s| s.1);
                felder(ui, d.form, &mut m, false);
                ui.data_mut(|x| x.insert_temp(id, (alt, m)));
                if ui.add_enabled(m != alt, eframe::egui::Button::new("Übernehmen")).clicked() {
                    let r = self.dach_setzen(Aenderung::Formmasse { dach: d.id.clone(), masse: m });
                    self.dach_melden(r);
                    ui.data_mut(|x| x.remove::<(Formmasse, Formmasse)>(id));
                    ui.close_menu();
                }
            });
        }
        self.kontext_shedglas(ui, d);
        if d.form == Form::Flach {
            return;
        }
        let jetzt = sparren::lage(&self.book, &d.id).map(|s| s.abstand);
        let menue = ui.menu_button("Sparrenlage", |ui| {
            ui.label(txt("Größter Achsabstand"));
            let wahl = std::iter::once(None).chain(ABSTAENDE.map(Some));
            for a in wahl {
                let text = a.map_or("Keine Sparrenlage".into(), |a| format!("{:.1} cm", a * 100.).replace(".0 ", " ").replace('.', ","));
                let r = ui.selectable_label(jetzt == a, text.as_str());
                if geklickt(ui, &text, r) && jetzt != a {
                    let r = self.dach_setzen(Aenderung::Sparren { dach: d.id.clone(), abstand: a });
                    self.dach_melden(r);
                    ui.close_menu();
                }
            }
        });
        geklickt(ui, "Sparrenlage", menue.response);
    }
}
