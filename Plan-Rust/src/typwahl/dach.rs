//! BIM-13 · Dachtypen in der Typwahl. Name, Gesamtdicke und
//! Schnittvorschau wie bei Wandtypen. Die Schichten stammen aus dem Katalog
//! des Dachwerkzeugs (`baukoerper::dach::TYPEN`).
use super::liste::schnitt;
use crate::{
    app::txt,
    baukoerper::dach::{Dachtyp, TYPEN},
    kern::Kind,
    typen::zeichnen::Eintrag,
};
use eframe::egui::*;

fn eintrag(t: &Dachtyp) -> Eintrag {
    Eintrag {
        id: 0,
        name: t.name.into(),
        // Schichtvorschau wie beim Wandtyp.
        kind: Kind::Wall,
        mm: [t.dicke() * 1000., 0., 0.],
        schichten: t.schichten.iter().map(|(n, d)| (n.to_string(), *d)).collect(),
    }
}

/// Dachtyp für das Dachwerkzeug wählen.
pub(crate) fn dachtyp(ui: &mut Ui, typ: &mut String) {
    let jetzt = Dachtyp::finden(typ).unwrap_or(&TYPEN[0]);
    ui.label(txt("Dachtyp"));
    ComboBox::from_id_salt("Dachtyp")
        .width(196.)
        .selected_text(format!("{} · {:.0} mm", jetzt.name, jetzt.dicke() * 1000.))
        .show_ui(ui, |ui| {
            for t in TYPEN {
                ui.horizontal(|ui| {
                    if ui
                        .selectable_label(t.key == jetzt.key, format!("{} · {:.0} mm{}", t.name, t.dicke() * 1000., if t.flach { " · flach" } else { "" }))
                        .clicked()
                    {
                        *typ = t.key.into();
                    }
                    schnitt(ui, Some(&eintrag(t)), vec2(64., 18.));
                });
            }
        });
    schnitt(ui, Some(&eintrag(jetzt)), vec2(64., 20.));
}
