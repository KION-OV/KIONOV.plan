//! Freiräume eingeben und Anschlussmaße prüfen, im Aufbau der Detailansicht.
//! Die Werte unter der Eingabe sind die Vorschau vor dem Übernehmen.
use super::{aus, einbau, zahl, Befehl, Befundart, Freiraum, Hoehenlage, Schnitt, R};
use crate::{
    app::{bold, txt, INK, RED, SUB, WARNUNG},
    detail::{Basis, Book, Cut, Spec},
    detail_ui::button,
    detailauftrag::Anschluss,
    oeffnung::Seite,
};
use eframe::egui::*;

/// Angefangene Eingabe eines Fensters. Ein anderer gespeicherter Stand,
/// etwa nach einer Rücknahme, verwirft sie.
#[derive(Clone)]
struct Eingabe {
    stand: Option<Freiraum>,
    felder: [String; 5],
    quelle: String,
}
impl Eingabe {
    fn neu(stand: Option<&Freiraum>) -> Self {
        let f = stand.cloned().unwrap_or_default();
        Self {
            stand: stand.cloned(),
            felder: f.felder().map(|(_, w, _)| w.map_or_else(String::new, |v| v.to_string().replace('.', ","))),
            quelle: f.quelle,
        }
    }
    fn lesen(&self) -> R<Freiraum> {
        let mut w = [None; 5];
        for (ziel, text) in w.iter_mut().zip(&self.felder) {
            let text = text.trim();
            if !text.is_empty() {
                let v = text.replace(',', ".").parse::<f64>();
                *ziel = Some(v.map_err(|_| format!("„{text}“ ist kein Maß in Millimetern."))?);
            }
        }
        let [fuge_seitlich, fuge_oben, fuge_unten, anschlag_seitlich, anschlag_oben] = w;
        let quelle = self.quelle.trim().to_owned();
        let f = Freiraum { fuge_seitlich, fuge_oben, fuge_unten, anschlag_seitlich, anschlag_oben, quelle };
        f.pruefe()?;
        Ok(f)
    }
}

fn anschluss(cut: Cut) -> Option<Anschluss> {
    match cut {
        Cut::Sill => Some(Anschluss::Fensterbank),
        Cut::Jamb => Some(Anschluss::Laibung),
        Cut::Head => Some(Anschluss::Sturz),
        Cut::Base | Cut::Slab => None,
    }
}

fn zeile(ui: &mut Ui, name: &str, wert: String) {
    ui.horizontal(|ui| {
        ui.label(txt(name));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(bold(wert, 12.));
        });
    });
}

fn masse(ui: &mut Ui, t: &Schnitt, lage: Hoehenlage) {
    for h in &t.hoehen {
        let name = format!("{}{}", h.art.titel(), if h.annahme { " (Annahme)" } else { "" });
        zeile(ui, &name, crate::gebaeude::elevation(lage.projekt(h.mm)));
    }
    if let (Some(erste), Anschluss::Fensterbank) = (t.hoehen.first(), t.anschluss) {
        let ueber = format!("{} mm", zahl(lage.ueber_rohdecke(erste.mm)));
        zeile(ui, "Brüstung über Rohdecke", ueber);
    }
    // Links und rechts unterscheiden sich nur bei einer schrägen Laibung.
    for k in t.kanten.iter().filter(|k| k.seite == Some(Seite::Rechts) && k.bis[1] > 0. && k.von[0] != k.bis[0]) {
        zeile(ui, &format!("{} ab Rohbau", k.art.titel()), format!("{} mm", zahl(k.bis[1])));
    }
}

/// Abschnitt „Freiräume am Stock“. Liefert den Befehl, sobald die Person ihn
/// auslöst. Mit offenem Detailentwurf ist nur die Vorschau möglich.
pub(crate) fn abschnitt(ui: &mut Ui, book: &Book, b: &Basis, s: &Spec, cut: Cut, entwurf: bool) -> Option<Befehl> {
    let a = anschluss(cut)?;
    let gespeichert = book.freiraeume.zu(b.id);
    let key = Id::new(("freiraum", b.id));
    let mut e = ui
        .data(|d| d.get_temp::<Eingabe>(key))
        .filter(|e| e.stand.as_ref() == gespeichert)
        .unwrap_or_else(|| Eingabe::neu(gespeichert));
    let vorgabe = einbau(b, s, book, None);
    let vorgaben = [
        vorgabe.fuge_seitlich,
        vorgabe.fuge_oben,
        vorgabe.fuge_unten,
        vorgabe.anschlag_seitlich,
        vorgabe.anschlag_oben,
    ];
    let namen = Freiraum::default().felder().map(|f| f.0);

    ui.add_space(3.);
    ui.label(bold("Freiräume am Stock", 14.));
    ui.label(txt("In mm. Ein leeres Feld übernimmt das graue Maß aus Fenstertyp oder Aufbau."));
    for i in (0..namen.len()).step_by(2) {
        ui.columns(2, |cols| {
            for (ui, i) in cols.iter_mut().zip(i..(i + 2).min(namen.len())) {
                ui.spacing_mut().item_spacing.y = 3.;
                ui.label(txt(namen[i]));
                let feld = TextEdit::singleline(&mut e.felder[i])
                    .id_salt(("freiraum", b.id, i))
                    .hint_text(zahl(vorgaben[i].mm));
                ui.add_sized(vec2(ui.available_width(), 27.), feld)
                    .on_hover_text(format!("Ohne Eingabe aus: {}", vorgaben[i].herkunft.titel()));
            }
        });
    }
    ui.label(txt("Quelle"));
    let quelle = TextEdit::singleline(&mut e.quelle)
        .id_salt(("freiraum-quelle", b.id))
        .hint_text("etwa Aufmaß oder Einbauanleitung");
    ui.add_sized(vec2(ui.available_width(), 27.), quelle);

    let mut befehl = None;
    let daten = e.lesen().and_then(|f| {
        let frei = (!f.leer()).then_some(&f);
        let daten = aus(b, s, book, frei)?;
        Ok((f, daten))
    });
    match daten {
        Err(text) => {
            ui.label(txt(text).color(RED));
        }
        Ok((f, daten)) => {
            let geaendert = f != gespeichert.cloned().unwrap_or_default();
            if entwurf && geaendert {
                ui.label(txt("Zuerst den offenen Detailentwurf übernehmen oder verwerfen.").color(WARNUNG));
            }
            ui.horizontal(|ui| {
                let setzen = ui.add_enabled_ui(geaendert && !f.leer() && !entwurf, |ui| {
                    button(ui, 120., "Übernehmen", true).clicked()
                });
                if setzen.inner {
                    befehl = Some(Befehl::Setzen { teil: b.id, freiraum: f.clone() });
                }
                let zurueck = ui.add_enabled_ui(gespeichert.is_some() && !entwurf, |ui| {
                    button(ui, 120., "Zurücksetzen", false).clicked()
                });
                if zurueck.inner {
                    befehl = Some(Befehl::Zuruecksetzen { teil: b.id });
                }
            });
            if let Some(t) = daten.schnitt(a) {
                let titel = if geaendert { "Anschlussmaße · Vorschau" } else { "Anschlussmaße" };
                ui.label(bold(titel, 13.));
                masse(ui, t, Hoehenlage::neu(book, b.id, s));
                for f in &t.befunde {
                    let (vor, farbe) = match f.art {
                        Befundart::Konflikt => ("Konflikt", RED),
                        Befundart::Ungeklaert => ("Offen", WARNUNG),
                        Befundart::Hinweis => ("Hinweis", SUB),
                    };
                    ui.horizontal_wrapped(|ui| {
                        ui.label(bold(vor, 12.).color(farbe));
                        ui.label(txt(&f.text).color(INK));
                    });
                }
            }
        }
    }
    ui.data_mut(|d| {
        if befehl.is_some() {
            d.remove::<Eingabe>(key);
        } else {
            d.insert_temp(key, e);
        }
    });
    befehl
}
