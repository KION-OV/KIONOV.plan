//! Kopfzeile und Spalte: nächster Schritt, gewählte Stelle und alle Einbauten
//! mit Abständen, Gründen und offenen Angaben.
use super::*;
use crate::app::{GUT, SUB, WARNUNG};
use crate::baukoerper::uid;
use crate::dacheinbau::ansicht::kennwerte;

pub(super) fn kopf(ui: &mut Ui, c: &Context, u: &Umfeld, e: &Editor) -> Option<Tat> {
    let mut tat = None;
    ui.horizontal(|ui| {
        ui.label(crate::bereich::titel(c, "Dachfenster und Einbauten"));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.add(knopf("Schließen", false)).clicked() {
                tat = Some(Tat::Schliessen);
            }
            if u.zurueck
                && ui
                    .add(knopf("Rückgängig", false))
                    .on_hover_text("Letzte Änderung aus diesem Bereich zurücknehmen (Strg+Z)")
                    .clicked()
            {
                tat = Some(Tat::Zurueck);
            }
        });
    });
    let Some(a) = e.bild.as_ref().map(Bild::gezeigt).filter(|a| !a.is_empty()) else {
        return tat;
    };
    ui.horizontal_wrapped(|ui| {
        ui.label(bold(einbauten(a.len()), 13.));
        ui.separator();
        let offen: f64 = a.iter().filter(|s| s.gueltig()).map(|s| s.flaeche).sum();
        ui.label(bold(format!("Öffnungen {} m²", zahl(offen, 2)), 13.));
        ui.separator();
        match a.iter().filter(|s| !s.gueltig()).count() {
            0 => ui.label(bold("Alle Einbauten passen", 13.).color(GUT)),
            n => ui.label(bold(format!("{} ungültig", einbauten(n)), 13.).color(RED)),
        };
        ui.separator();
        ui.label(txt("Ohne Nachweis"));
    });
    tat
}

fn einbauten(n: usize) -> String {
    if n == 1 {
        "1 Einbau".into()
    } else {
        format!("{n} Einbauten")
    }
}
fn abschnitt(ui: &mut Ui, text: &str) {
    ui.add_space(12.);
    ui.label(bold(text, 16.));
}

pub(super) fn zeigen(ui: &mut Ui, u: &Umfeld, e: &Editor) -> Option<Tat> {
    let bild = e.bild.as_ref()?;
    let mut tat = None;
    let mut formular = |f: Formular| tat = Some(Tat::Formular(Box::new(f)));
    if let Auswahl::Ort(dach, ort) = &e.auswahl {
        let Some((_, neigung)) = bild.dach_bei(*ort) else { return None };
        ui.label(bold("Gewählte Stelle", 16.));
        let name = daecher(u.book).iter().find(|d| d.id == *dach).map_or("", |d| d.name.as_str());
        ui.label(txt(format!("{name} · Neigung {}°", zahl(neigung, 1))).size(14.).color(INK));
        ui.label(txt(format!("Mitte {} / {} m im Grundriss", zahl(ort.x, 2), zahl(ort.y, 2))));
        ui.horizontal_wrapped(|ui| {
            for (i, art) in Art::ALLE.into_iter().filter(|a| a.passt(neigung)).enumerate() {
                if ui.add(knopf(&format!("{} einsetzen …", art.titel()), i == 0)).clicked() {
                    formular(Formular::frisch(uid(), u.book, art, Some((dach.clone(), *ort))));
                }
            }
        });
    } else if bild.bisher.is_empty() {
        ui.label(txt("Eine Stelle auf dem Dach anklicken und die Art des Einbaus wählen.").size(14.).color(INK));
    }
    if bild.bisher.is_empty() {
        return tat;
    }
    abschnitt(ui, "Einbauten");
    let mut wahl = None;
    for s in bild.bisher.iter() {
        let x = &s.einbau;
        let gewaehlt = matches!(&e.auswahl, Auswahl::Einbau(id) if *id == x.id);
        ui.push_id(("dacheinbau", &x.id), |ui| {
            ui.horizontal(|ui| {
                if ui.add(SelectableLabel::new(gewaehlt, bold(x.name.as_str(), 14.))).clicked() {
                    wahl = Some(if gewaehlt { Auswahl::Nichts } else { Auswahl::Einbau(x.id.clone()) });
                }
                ui.label(txt(x.art.titel()));
            });
            ergebnis(ui, s);
            if gewaehlt {
                quellen(ui, x);
            }
            // BIM-37: Diese Öffnung gehört zum Schornstein.
            if s.gefuehrt {
                ui.label(txt("Folgt dem Schornstein. Dort ändern oder entfernen.").color(SUB));
                return;
            }
            ui.horizontal_wrapped(|ui| {
                if ui.button("Ändern …").clicked() {
                    formular(Formular::einbau(x));
                }
                if ui.button("Entfernen …").clicked() {
                    formular(Formular::entfernen(x));
                }
            });
        });
        ui.add_space(6.);
    }
    if !matches!(e.auswahl, Auswahl::Ort(..)) {
        ui.label(txt("Für einen neuen Einbau eine freie Stelle auf dem Dach anklicken."));
    }
    tat.or(wahl.map(Tat::Waehlen))
}

/// Kennwerte, Gründe und offene Angaben eines Einbaus.
pub(super) fn ergebnis(ui: &mut Ui, s: &Stand) {
    for g in &s.gruende {
        ui.label(txt(format!("Ungültig: {g}")).size(13.).color(RED));
    }
    for t in kennwerte(s) {
        ui.label(txt(t));
    }
    for o in &s.offen {
        ui.label(txt(format!("Offen: {o}")).color(WARNUNG));
    }
}

/// Belegte Angaben des gewählten Einbaus mit ihrer Herkunft.
fn quellen(ui: &mut Ui, e: &Einbau) {
    if let Some(a) = &e.abstand {
        ui.label(txt(format!("Mindestabstand {} m · Quelle: {}", komma(a.meter), a.beleg.text())));
    }
    if let Some(p) = &e.produkt {
        ui.label(txt(format!("{} · Quelle: {}", p.text(), p.beleg.text())));
    }
}
