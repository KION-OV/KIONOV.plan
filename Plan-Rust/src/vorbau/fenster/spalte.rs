//! Kopfzeile und Spalte: nächster Schritt, gewählte Wand und alle Vorbauten
//! mit Mengen, Gründen und offenen Angaben.
use super::*;
use crate::app::{GUT, WARNUNG};
use crate::baukoerper::uid;
use crate::vorbau::ansicht::kennwerte;

pub(super) fn kopf(ui: &mut Ui, c: &Context, u: &Umfeld, e: &Editor) -> Option<Tat> {
    let mut tat = None;
    ui.horizontal(|ui| {
        ui.label(crate::bereich::titel(c, "Vordächer und Wintergärten"));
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
        ui.label(bold(anzahl(a.len()), 13.));
        ui.separator();
        let dach: f64 = a.iter().filter(|s| s.gueltig()).filter_map(|s| s.werte).map(|w| w.dach).sum();
        ui.label(bold(format!("Dachflächen {} m²", zahl(dach, 2)), 13.));
        ui.separator();
        match a.iter().filter(|s| !s.gueltig()).count() {
            0 => ui.label(bold("Alles passt zum Plan", 13.).color(GUT)),
            n => ui.label(bold(format!("{} ungültig", anzahl(n)), 13.).color(RED)),
        };
        ui.separator();
        ui.label(txt("Ohne Nachweis"));
    });
    tat
}

fn anzahl(n: usize) -> String {
    if n == 1 {
        "1 Vorbau".into()
    } else {
        format!("{n} Vorbauten")
    }
}
fn abschnitt(ui: &mut Ui, text: &str) {
    ui.add_space(12.);
    ui.label(bold(text, 16.));
}

pub(super) fn zeigen(ui: &mut Ui, u: &Umfeld, e: &Editor) -> Option<Tat> {
    let bild = e.bild.as_ref()?;
    let mut tat = None;
    let mut fehler = None;
    if let Auswahl::Wand(s) = &e.auswahl {
        ui.label(bold("Gewählte Wand", 16.));
        if let Some(f) = Flucht::neu(u.doc, u.book, s.wand, s.seite) {
            let t = format!("Wand {} · {} m lang, {} m hoch", s.wand, zahl(f.laenge, 2), zahl(f.hoehe, 2));
            ui.label(txt(t).size(14.).color(INK));
            ui.label(txt(format!("Mitte {} m ab Wandanfang. Der Pfeil zeigt nach außen.", zahl(s.mitte, 2))));
        }
        ui.horizontal_wrapped(|ui| {
            for (art, text) in [(Art::Vordach, "Vordach ansetzen …"), (Art::Wintergarten, "Wintergarten anbauen …")] {
                if ui.add(knopf(text, art == Art::Vordach)).clicked() {
                    tat = Some(Tat::Formular(Box::new(Formular::frisch(uid(), u.book, art, Some(*s)))));
                }
            }
        });
    } else if bild.bisher.is_empty() {
        let t = "Neben die Wand klicken, auf der Seite, auf der der Vorbau entstehen soll.";
        ui.label(txt(t).size(14.).color(INK));
    }
    if bild.bisher.is_empty() {
        return tat;
    }
    abschnitt(ui, "Vordächer und Wintergärten");
    let mut wahl = None;
    for s in bild.bisher.iter() {
        let gewaehlt = matches!(&e.auswahl, Auswahl::Vorbau(id) if *id == s.id);
        ui.push_id(("vorbau", &s.id), |ui| {
            ui.horizontal(|ui| {
                if ui.add(SelectableLabel::new(gewaehlt, bold(s.name.as_str(), 14.))).clicked() {
                    wahl = Some(if gewaehlt { Auswahl::Nichts } else { Auswahl::Vorbau(s.id.clone()) });
                }
                let ort = s.ebene.map_or("ohne Wand".into(), |ix| u.book.level_name(ix).to_string());
                ui.label(txt(format!("{} · {ort}", s.art.titel())));
            });
            ergebnis(ui, u.book, s);
            if gewaehlt {
                quellen(ui, u.book, &s.id);
            }
            ui.horizontal_wrapped(|ui| {
                if ui.button("Ändern …").clicked() {
                    match Formular::vorhanden(u.doc, u.book, &s.id) {
                        Ok(f) => tat = Some(Tat::Formular(Box::new(f))),
                        Err(f) => fehler = Some(f),
                    }
                }
                if ui.button("Entfernen …").clicked() {
                    tat = Some(Tat::Formular(Box::new(Formular::entfernen(&s.id, &s.name))));
                }
            });
            // Ein beschädigter Wintergarten nennt den Grund direkt darüber.
            if let Some(f) = fehler.take() {
                ui.label(txt(f).color(RED));
            }
        });
        ui.add_space(6.);
    }
    if !matches!(e.auswahl, Auswahl::Wand(_)) {
        ui.label(txt("Für einen neuen Vorbau neben eine Wand klicken."));
    }
    tat.or(wahl.map(Tat::Waehlen))
}

/// Kennwerte, Gründe und offene Angaben eines Vorbaus.
pub(super) fn ergebnis(ui: &mut Ui, book: &Book, s: &Stand) {
    for g in &s.gruende {
        ui.label(txt(format!("Ungültig: {g}")).size(13.).color(RED));
    }
    for t in kennwerte(book, s) {
        ui.label(txt(t));
    }
    for h in &s.hinweise {
        ui.label(txt(format!("Hinweis: {h}")).color(WARNUNG));
    }
    for o in &s.offen {
        ui.label(txt(format!("Offen: {o}")).color(WARNUNG));
    }
}

/// Belegte Angaben des gewählten Vorbaus mit ihrer Herkunft.
fn quellen(ui: &mut Ui, book: &Book, id: &str) {
    let v = &book.vorbauten;
    let w = v.wintergarten(id);
    if let Some(p) = w.and_then(|w| w.produkt.as_ref()) {
        ui.label(txt(format!("{} · Quelle: {}", p.text(), p.beleg.text())));
    }
    let last = v.vordach(id).and_then(|x| x.eigenlast.as_ref()).or(w.and_then(|w| w.eigenlast.as_ref()));
    if let Some(l) = last {
        ui.label(txt(format!("Eigenlast {} kN/m² · Quelle: {}", komma(l.wert), l.beleg.text())));
    }
}
