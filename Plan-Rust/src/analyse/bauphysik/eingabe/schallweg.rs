//! A gap spectrum belongs to one source and one receiving room. The
//! pressure difference is supplied per octave, never inferred from width
//! or from the moisture model of a construction joint.
use bp::engine::acoustic::{Bypass, Contact};
use bp::model::Lang;
use eframe::egui::{ComboBox, Ui};
use std::collections::BTreeSet;

fn bezeichnung(sp: Lang, schluessel: &str) -> String {
    format!("{} · {schluessel}", sp.t("Fuge", "Giunto"))
}

/// Prefill only the direction and the contact. No band starts at zero dB.
pub(in crate::analyse::bauphysik) fn neu(sp: Lang, k: &Contact, wege: &[Bypass]) -> Option<Bypass> {
    let ort = k.key.trim();
    if ort.is_empty() || k.receiver.is_empty() || k.sender.as_ref() == Some(&k.receiver) {
        return None;
    }
    let de = bezeichnung(Lang::De, ort);
    let it = bezeichnung(Lang::It, ort);
    if wege.iter().any(|q| {
        q.sender == k.sender
            && q.receiver == k.receiver
            && (q.route.trim() == de || q.route.trim() == it)
    }) {
        return None;
    }
    Some(Bypass {
        receiver: k.receiver.clone(),
        sender: k.sender.clone(),
        route: bezeichnung(sp, ort),
        ..Default::default()
    })
}

pub(super) fn eingabe(
    sp: Lang,
    ui: &mut Ui,
    empfang: &str,
    kontakte: &[Contact],
    wege: &mut Vec<Bypass>,
    label: impl Fn(&Contact) -> String,
) {
    if !kontakte.iter().any(|k| k.receiver == empfang) {
        return;
    }
    ComboBox::from_id_salt(("fugenweg", empfang))
        .width(ui.available_width())
        .selected_text(sp.t(
            "Fugenweg am Trennbauteil ergänzen",
            "Aggiungi il giunto di un elemento divisorio",
        ))
        .show_ui(ui, |ui| {
            let mut gezeigt = BTreeSet::new();
            for k in kontakte {
                if k.receiver != empfang || !gezeigt.insert((&k.sender, &k.key)) {
                    continue;
                }
                let weg = neu(sp, k, wege);
                if ui
                    .add_enabled(weg.is_some(), eframe::egui::Button::new(label(k)).wrap())
                    .on_disabled_hover_text(sp.t(
                        "Diesen Fugenweg gibt es bereits.",
                        "Percorso del giunto già presente.",
                    ))
                    .on_hover_text(&k.key)
                    .clicked()
                {
                    if let Some(q) = weg {
                        wege.push(q);
                    }
                    ui.close_menu();
                }
            }
        });
    ui.small(sp.t(
        "Für eine Fuge die Quelle und die Pegeldifferenz D je Oktave für diese Richtung eintragen. Im Bauteil bereits enthaltene Beiträge weglassen. Nach Änderungen den Bauteilbezug prüfen.",
        "Per un giunto indicare la fonte e la differenza di livello D per ottava nella direzione scelta. Escludere i contributi già compresi nell’elemento. Dopo le modifiche verificare il riferimento all’elemento."
    ));
}
