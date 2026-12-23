//! Kopfzeile mit Projektbezug und Freigabestand sowie das Eingabeformular.
use super::*;

pub(super) fn kopf(ui: &mut Ui, c: &Context, rw: &Regelwerk, e: &mut Editor) -> bool {
    let mut zu = false;
    let frei = e.formular.is_none();
    ui.horizontal(|ui| {
        ui.label(crate::bereich::titel(c, "Regelprofile"));
        ui.add_space(8.);
        for (r, name) in [
            (Reiter::Profile, format!("Profile {}", rw.profile.len())),
            (
                Reiter::Staende,
                format!("Eingefrorene Stände {}", rw.staende.len()),
            ),
        ] {
            let text = bold(name, 14.).color(INK);
            if ui
                .add_enabled(frei, SelectableLabel::new(e.reiter == r, text))
                .clicked()
            {
                e.reiter = r;
                e.fehler.clear();
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            zu = ui.add(knopf("Schließen", false)).clicked();
        });
    });
    ui.horizontal_wrapped(|ui| {
        ui.label(txt(rw.bezug.text()).size(14.).color(INK));
        if ui.add_enabled(frei, Button::new("Ändern …")).clicked() {
            e.beginnen(Vorgang::Bezug {
                bezug: rw.bezug.clone(),
            });
        }
        ui.separator();
        match rw.aktuell() {
            None => {
                ui.label(txt("Noch kein Regelstand eingefroren"));
            }
            Some(s) => {
                let (text, farbe) = zustand(s);
                ui.label(bold(format!("Regelstand {} · {text}", s.nummer), 13.).color(farbe));
                if rw.abweichend() {
                    ui.label(
                        txt("Auswahl oder Projektbezug weicht vom eingefrorenen Stand ab")
                            .color(WARNUNG),
                    );
                }
            }
        }
    });
    zu
}

pub(super) fn formular_ui(ui: &mut Ui, h: f32, rw: &Regelwerk, e: &mut Editor) -> Option<Vorgang> {
    let mut v = e.formular.clone()?;
    let (titel, aktion) = formular::titel(&v);
    let mut out = None;
    ScrollArea::vertical()
        .id_salt("regel-formular")
        .max_height((h - 60.).max(150.))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.label(bold(titel, 18.));
            ui.add_space(8.);
            formular::felder(ui, &mut v);
            ui.add_space(8.);
            if matches!(v, Vorgang::Einfrieren { .. }) {
                let auswahl = rw.auswahl_profile();
                ui.label(bold("Wird festgehalten", 15.));
                for p in &auswahl {
                    ui.label(RichText::new(format!("{} · {}", p.schluessel(), p.titel)).size(14.));
                }
                if let Some(s) = rw.aktuell() {
                    ui.label(txt(format!("Gegenüber Regelstand {}", s.nummer)));
                    for z in unterschiede(&s.profile, &auswahl) {
                        ui.label(txt(z).color(TEAL));
                    }
                }
                ui.add_space(6.);
                let offen = sperren(&auswahl, &rw.bezug);
                if !offen.is_empty() {
                    ui.label(txt(
                        "Einfrieren ist auch mit offenen Punkten möglich. Die Freigabe bleibt dann gesperrt.",
                    ));
                }
                sperrliste(ui, &offen, true);
            }
        });
    // Dieselbe Fachoperation wie bei der Übernahme, hier nur als Vorschau.
    let vorschau = v.anwenden(rw);
    match &vorschau {
        Ok((_, text)) => ui.label(txt(format!("Vorschau: {text}")).color(TEAL)),
        Err(f) => ui.label(txt(f.as_str()).color(WARNUNG)),
    };
    let mut ende = false;
    ui.horizontal_wrapped(|ui| {
        if e.verwerfen {
            ui.label(bold("Eingaben verwerfen?", 14.).color(RED));
            ende = ui.add(knopf("Verwerfen", false)).clicked();
            if ui.add(knopf("Weiter bearbeiten", true)).clicked() {
                e.verwerfen = false;
            }
            return;
        }
        ende = ui.add(knopf("Abbrechen", false)).clicked();
        if ui
            .add_enabled(vorschau.is_ok(), knopf(aktion, true))
            .clicked()
        {
            out = Some(v.clone());
        }
    });
    if ende {
        e.beenden();
    } else {
        e.formular = Some(v);
    }
    out
}
