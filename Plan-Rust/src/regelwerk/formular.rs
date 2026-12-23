//! Eingabefelder für einen [`Vorgang`]. Das Formular bearbeitet den Vorgang
//! selbst, damit Oberfläche und Agent dieselbe Fachoperation auslösen.
use super::*;
use crate::app::txt;
use crate::rechnung::Akteur;
use eframe::egui::{vec2, Grid, TextEdit, Ui};

pub(super) fn einfrieren() -> Vorgang {
    Vorgang::Einfrieren {
        bezeichnung: String::new(),
        datum: crate::ausgabe::calendar(),
        durch: Akteur::Person {
            name: String::new(),
        },
    }
}
pub(super) fn pruefen(p: &RuleProfile) -> Vorgang {
    Vorgang::Pruefen {
        kennung: p.kennung.clone(),
        fassung: p.fassung.clone(),
        person: String::new(),
        datum: crate::ausgabe::calendar(),
        faelle: String::new(),
    }
}
pub(super) fn freigeben(s: &Regelstand) -> Vorgang {
    Vorgang::Freigeben {
        stand: s.nummer,
        person: String::new(),
        rolle: String::new(),
        datum: crate::ausgabe::calendar(),
        vermerk: String::new(),
    }
}
pub(super) fn widerrufen(s: &Regelstand) -> Vorgang {
    Vorgang::Widerrufen {
        stand: s.nummer,
        person: String::new(),
        datum: crate::ausgabe::calendar(),
        grund: String::new(),
    }
}

/// Überschrift und Beschriftung der Hauptaktion.
pub(super) fn titel(v: &Vorgang) -> (String, &'static str) {
    match v {
        Vorgang::Bezug { .. } => ("Projektbezug".into(), "Übernehmen"),
        Vorgang::Pruefen {
            kennung, fassung, ..
        } => (
            format!("Prüfung vermerken · {kennung} · {fassung}"),
            "Prüfung vermerken",
        ),
        Vorgang::Einfrieren { .. } => ("Regelstand einfrieren".into(), "Regelstand einfrieren"),
        Vorgang::Freigeben { stand, .. } => (
            format!("Regelstand {stand} fachlich freigeben"),
            "Fachlich freigeben",
        ),
        Vorgang::Widerrufen { stand, .. } => (
            format!("Freigabe von Regelstand {stand} widerrufen"),
            "Freigabe widerrufen",
        ),
        Vorgang::Aufnehmen { .. }
        | Vorgang::Entfernen { .. }
        | Vorgang::Waehlen { .. }
        | Vorgang::Abwaehlen { .. } => ("Regelprofil".into(), "Übernehmen"),
    }
}

fn feld(ui: &mut Ui, name: &str, wert: &mut String, max: usize, hinweis: &str) {
    let label = ui.label(txt(name).size(14.));
    ui.add(
        TextEdit::singleline(wert)
            .char_limit(max)
            .desired_width(360.)
            .hint_text(hinweis),
    )
    .labelled_by(label.id);
    ui.end_row();
}

pub(super) fn felder(ui: &mut Ui, v: &mut Vorgang) {
    const TAG: &str = "JJJJ-MM-TT";
    Grid::new("regel-formular")
        .num_columns(2)
        .spacing(vec2(16., 8.))
        .show(ui, |ui| match v {
            Vorgang::Bezug { bezug } => {
                let g = &mut bezug.gebiet;
                feld(ui, "Land", &mut g.land, 96, "Länderkürzel, z. B. IT");
                feld(ui, "Region", &mut g.region, 96, "wie im Profil geschrieben");
                feld(ui, "Gemeinde", &mut g.gemeinde, 96, "optional");
                feld(
                    ui,
                    "Grundstück",
                    &mut g.grundstueck,
                    96,
                    "optional · Kennung",
                );
                feld(ui, "Stichtag", &mut bezug.stichtag, 10, TAG);
            }
            Vorgang::Pruefen {
                person,
                datum,
                faelle,
                ..
            } => {
                feld(ui, "Geprüft durch", person, 96, "Vor- und Nachname");
                feld(ui, "Datum", datum, 10, TAG);
                feld(
                    ui,
                    "Prüffälle",
                    faelle,
                    220,
                    "Verweis auf die geprüften Fälle",
                );
            }
            Vorgang::Einfrieren {
                bezeichnung,
                datum,
                durch,
            } => {
                if let Akteur::Person { name } = durch {
                    feld(ui, "Festgehalten durch", name, 96, "Vor- und Nachname");
                }
                feld(ui, "Datum", datum, 10, TAG);
                feld(ui, "Bezeichnung", bezeichnung, 120, "optional · Anlass");
            }
            Vorgang::Freigeben {
                person,
                rolle,
                datum,
                vermerk,
                ..
            } => {
                feld(ui, "Freigabe durch", person, 96, "Vor- und Nachname");
                feld(ui, "Rolle", rolle, 96, "fachliche Zuständigkeit");
                feld(ui, "Datum", datum, 10, TAG);
                feld(ui, "Vermerk", vermerk, 240, "optional");
            }
            Vorgang::Widerrufen {
                person,
                datum,
                grund,
                ..
            } => {
                feld(ui, "Widerruf durch", person, 96, "Vor- und Nachname");
                feld(ui, "Datum", datum, 10, TAG);
                feld(ui, "Grund", grund, 240, "erforderlich");
            }
            Vorgang::Aufnehmen { .. }
            | Vorgang::Entfernen { .. }
            | Vorgang::Waehlen { .. }
            | Vorgang::Abwaehlen { .. } => {}
        });
}
