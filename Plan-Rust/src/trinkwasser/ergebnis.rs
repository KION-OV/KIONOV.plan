//! Reiter „Ergebnis“ und Vorschau: ungünstigste Entnahmestelle, Weg, offene
//! Angaben und der Vergleich aller Entnahmestellen.
use super::bericht::{kette, zahl};
use super::fenster::{Bild, Fenster, Tat};
use super::inhalt::{gekuerzt, kopf, kurz, rechts, wert, ZEILEN};
use super::netz::Befundart;
use super::*;
use crate::app::{bold, txt, EDGE, GUT, HAUPT, INK, RED, SOFT, TEAL, WARNUNG, WHITE};
use eframe::egui::*;
use std::collections::BTreeSet;

/// Mehr Änderungen fasst die Vorschau in einer Zeile zusammen.
const TEXTE: usize = 4;

/// Kurzes Urteil über den Strang. Belegt heißt nicht fachlich freigegeben.
pub(super) fn urteil(a: &Auswertung) -> (String, Color32) {
    if a.vollstaendig() {
        return ("Alle Eingaben belegt".into(), GUT);
    }
    let ring = a.ordnung.befunde.iter().any(|b| b.art == Befundart::Ring);
    let text = if ring {
        "Ungeklärt · Ring im Netz".to_string()
    } else {
        format!("Ungeklärt · {} offen", a.offen.len())
    };
    (text, WARNUNG)
}

pub(super) fn vorschau(ui: &mut Ui, b: &Bild, moeglich: bool, taten: &mut Vec<Tat>) {
    Frame::new()
        .fill(SOFT)
        .stroke(Stroke::new(1_f32, EDGE))
        .corner_radius(6)
        .inner_margin(8)
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(bold("Vorschau · noch nicht übernommen", 13.));
                let knopf = Button::new(RichText::new("Übernehmen").color(WHITE)).fill(HAUPT);
                if ui.add_enabled(moeglich, knopf).clicked() {
                    taten.push(Tat::Uebernehmen);
                }
                if ui.button("Verwerfen").clicked() {
                    taten.push(Tat::Verwerfen);
                }
            });
            let mehr = b.texte.len().saturating_sub(TEXTE);
            let mut text = b.texte[..b.texte.len() - mehr].join(" · ");
            if mehr > 0 {
                text.push_str(&format!(" · {mehr} weitere"));
            }
            ui.label(txt(text)).on_hover_text(b.texte.join("\n"));
            for t in b.folgen.iter().take(3) {
                ui.label(txt(t));
            }
        });
    ui.add_space(4.);
}

pub(super) fn ergebnis(
    ui: &mut Ui,
    f: &Fenster,
    b: &Bild,
    a: &Auswertung,
    ix: usize,
    taten: &mut Vec<Tat>,
) {
    let letzte = a.unguenstigste();
    ui.label(bold("Ungünstigste Entnahmestelle", 13.));
    match &letzte {
        Some(z) => {
            let p = &a.netz.punkte[&z.punkt];
            ui.label(bold(
                format!("Punkt {} · {} · {}", z.punkt, p.name, p.ebene),
                16.,
            ));
            ui.horizontal_wrapped(|ui| {
                let farbe = if z.reserve < 0. { RED } else { TEAL };
                ui.label(
                    bold(format!("Reserve {} kPa", zahl(z.reserve / 1000., 2)), 15.).color(farbe),
                );
                if !a.vollstaendig() {
                    ui.label(txt("Vorläufig, Angaben sind ungeklärt.").color(WARNUNG));
                }
            });
        }
        None => {
            ui.label(bold("Ungeklärt", 16.).color(WARNUNG));
            ui.label(txt(
                "Der Vergleich entsteht erst, wenn alle Entnahmestellen gerechnet sind.",
            ));
        }
    }
    if let Some(id) = f.ziel(a) {
        weg(ui, a, id, ix, letzte.map(|z| z.punkt), taten);
    }
    offenes(ui, b, a);
    vergleich(ui, f, a, taten);
    ui.add_space(6.);
    ui.horizontal_wrapped(|ui| {
        if ui
            .button("Bericht kopieren")
            .on_hover_text("Ergebnis, Weg, Quellen und offene Angaben als Text")
            .clicked()
        {
            let stand = if b.texte.is_empty() {
                ""
            } else {
                "Vorschau, noch nicht übernommen\n"
            };
            ui.ctx().copy_text(format!("{stand}{}", bericht::text(a)));
        }
        ui.label(txt(format!("Eingabestand r{}", b.kennwerte.revision)));
    });
    ui.label(txt(
        "Reserve ist Fließdruck minus Mindestfließdruck. Gerechnet wird mit festen Durchflüssen. Das Ergebnis ist keine Bemessung und keine fachliche Freigabe.",
    ));
}

/// Weg zur gezeigten Entnahmestelle, wie ihn der Grundriss hervorhebt.
fn weg(ui: &mut Ui, a: &Auswertung, id: u32, ix: usize, letzte: Option<u32>, taten: &mut Vec<Tat>) {
    let strecken = a.ordnung.weg(&a.netz, id);
    let laenge: f64 = strecken.iter().map(|s| a.netz.strecken[s].laenge).sum();
    ui.label(txt(format!(
        "Weg im Grundriss: Punkte {} · {} m",
        kette(&a.ordnung.wegpunkte(&a.netz, id)),
        zahl(laenge, 2)
    )));
    ui.horizontal_wrapped(|ui| {
        let p = &a.netz.punkte[&id];
        if p.geschoss != ix && ui.button(format!("{} zeigen", p.ebene)).clicked() {
            taten.push(Tat::Geschoss(p.geschoss));
        }
        if letzte.is_some_and(|z| z != id) && ui.button("Ungünstigste zeigen").clicked() {
            taten.push(Tat::Entnahme(None));
        }
        netzsprung(ui, id, taten);
    });
}
pub(super) fn netzsprung(ui: &mut Ui, id: u32, taten: &mut Vec<Tat>) {
    if ui
        .button("Im Leitungsnetz zeigen")
        .on_hover_text("Punkte, Lage und Strecken im Bereich Leitungsnetze bearbeiten")
        .clicked()
    {
        taten.push(Tat::Netz(Some(id)));
    }
}

/// Alles, was für ein belegtes Ergebnis fehlt, dazu weitere Hinweise.
fn offenes(ui: &mut Ui, b: &Bild, a: &Auswertung) {
    ui.add_space(6.);
    let (text, farbe) = urteil(a);
    ui.label(bold(text, 13.).color(farbe));
    let ring = a.ordnung.befunde.iter().any(|b| b.art == Befundart::Ring);
    if ring {
        ui.label(txt(
            "Ringe werden nicht gerechnet. Der Grundriss zeigt sie gestrichelt.",
        ));
    }
    for t in a.offen.iter().take(40) {
        ui.label(txt(format!("• {t}")).color(INK));
    }
    if a.offen.len() > 40 {
        ui.label(txt(format!("{} weitere im Bericht", a.offen.len() - 40)));
    }
    let hinweise: Vec<&String> = a.hinweise.iter().chain(&b.meldungen).collect();
    if !hinweise.is_empty() {
        CollapsingHeader::new(format!("Hinweise ({})", hinweise.len()))
            .id_salt("trinkwasser.hinweise")
            .default_open(hinweise.len() < 4)
            .show(ui, |ui| {
                for t in hinweise.iter().take(ZEILEN) {
                    ui.label(txt(format!("• {t}")));
                }
            });
    }
}

fn vergleich(ui: &mut Ui, f: &Fenster, a: &Auswertung, taten: &mut Vec<Tat>) {
    ui.add_space(6.);
    ui.label(bold("Entnahmestellen im Vergleich · Drücke in kPa", 13.));
    let zeilen = a.zeilen();
    let gerechnet: BTreeSet<u32> = zeilen.iter().map(|z| z.punkt).collect();
    let ziel = f.ziel(a);
    Grid::new("trinkwasser.vergleich")
        .striped(true)
        .min_col_width(20.)
        .spacing(vec2(9., 4.))
        .show(ui, |ui| {
            kopf(
                ui,
                &["Entnahmestelle", "Ebene"],
                &[
                    ("Weg m", 52.),
                    ("Verlust", 56.),
                    ("Höhe", 52.),
                    ("Fließdruck", 70.),
                    ("Reserve", 58.),
                ],
            );
            let offen = a
                .netz
                .entnahmen()
                .map(|(id, _)| id)
                .filter(|id| !gerechnet.contains(id));
            let alle = zeilen.iter().map(|z| z.punkt).chain(offen);
            for (i, id) in alle.enumerate().take(ZEILEN) {
                let p = &a.netz.punkte[&id];
                let name = format!("{id} · {}", kurz(&p.name, 24));
                if ui.selectable_label(ziel == Some(id), name).clicked() {
                    taten.push(Tat::Entnahme(Some(id)));
                }
                ui.label(&p.ebene);
                if let Some(z) = zeilen.get(i) {
                    wert(ui, 52., Some(z.weglaenge), 2);
                    wert(ui, 56., Some(z.verlust / 1000.), 2);
                    wert(ui, 52., Some(z.hoehendruck / 1000.), 2);
                    wert(ui, 70., Some(z.fliessdruck / 1000.), 2);
                    let farbe = if z.reserve < 0. { RED } else { INK };
                    rechts(ui, 58., &zahl(z.reserve / 1000., 2), farbe, false);
                } else {
                    for breite in [52., 56., 52.] {
                        wert(ui, breite, None, 0);
                    }
                    rechts(ui, 70., "ungeklärt", WARNUNG, false);
                    wert(ui, 58., None, 0);
                }
                ui.end_row();
            }
        });
    gekuerzt(ui, a.netz.entnahmen().count());
}
