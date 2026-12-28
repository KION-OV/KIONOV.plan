//! Kopfzeile und Spalte: offene Punkte und Balkone je Ebene.
use super::*;
use crate::app::{GUT, SUB, WARNUNG};
use crate::erschliessung::fenster::formular::abschnitt;

pub(super) fn kopf(ui: &mut Ui, c: &Context, u: &Umfeld, e: &Editor) -> Option<Tat> {
    let mut tat = None;
    ui.horizontal(|ui| {
        ui.label(crate::bereich::titel(c, "Balkone, Loggien und Terrassen"));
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
    let Some(b) = &e.bild else { return tat };
    ui.horizontal_wrapped(|ui| {
        let liste = &u.book.balkone.liste;
        let flaeche: f64 = liste.values().map(|b| b.angabe.flaeche()).sum();
        ui.label(bold(format!("Bauteile {} · {} m²", liste.len(), zahl(flaeche, 2)), 13.));
        ui.separator();
        match b.befunde.len() {
            0 => ui.label(bold("Keine offenen Punkte", 13.).color(GUT)),
            1 => ui.label(bold("1 offener Punkt", 13.).color(WARNUNG)),
            n => ui.label(bold(format!("{n} offene Punkte"), 13.).color(WARNUNG)),
        };
        ui.separator();
        ui.label(txt("Prüfung der Geometrie, kein Nachweis"));
    });
    tat
}

pub(super) fn zeigen(ui: &mut Ui, u: &Umfeld, e: &Editor) -> Option<Tat> {
    let bild = e.bild.as_ref()?;
    let b = u.book;
    let mut tat = None;
    if b.house.is_none() {
        ui.label(txt("Ein Balkon braucht ein Geschoss. Im Grundriss zuerst ein Geschoss anlegen.").size(14.));
    } else if ui.add(knopf("Neuer Balkon …", b.balkone.is_empty())).clicked() {
        tat = Some(Tat::Formular(Box::new(Formular::neu(e.ebene))));
    }
    for i in (0..b.house.as_ref().map_or(0, |h| h.levels.len())).rev() {
        if b.balkone.auf(i).next().is_none() {
            continue;
        }
        abschnitt(ui, &crate::erschliessung::geschoss(b, i));
        for x in b.balkone.auf(i) {
            let k = x.kennung();
            let gewaehlt = e.wahl == Some(k);
            ui.push_id(("balkon", k), |ui| {
                if ui.add(SelectableLabel::new(gewaehlt, bold(x.titel(), 14.))).clicked() {
                    tat = Some(Tat::Waehlen((!gewaehlt).then_some(k)));
                }
                // Die Liste bleibt kurz, alle Werte zeigt der gewählte Balkon.
                if gewaehlt {
                    kennwerte(ui, u.doc, b, x);
                } else {
                    let a = &x.angabe;
                    ui.label(txt(format!("{} · {} m²", a.art.titel(), zahl(a.flaeche(), 2))).color(SUB));
                }
                for o in bild.befunde.iter().filter(|o| o.balkon == k) {
                    ui.label(txt(format!("{}.", o.text)).size(13.).color(WARNUNG));
                }
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Ändern …").clicked() {
                        tat = Some(Tat::Formular(Box::new(Formular::vorhanden(x))));
                    }
                    if ui.button("Entfernen …").clicked() {
                        tat = Some(Tat::Formular(Box::new(Formular::entfernen(x))));
                    }
                });
            });
            ui.add_space(6.);
        }
    }
    tat
}

/// Maße und abgeleitete Werte eines Balkons.
pub(super) fn kennwerte(ui: &mut Ui, doc: &Doc, book: &Book, b: &Balkon) {
    for (name, wert) in befund::werte(doc, book, b) {
        ui.label(txt(format!("{name}: {wert}")).color(SUB));
    }
}
