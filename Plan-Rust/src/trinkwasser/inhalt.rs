//! Tabellen des Fensters: Teilstrecken, Entnahmestellen und Rohre, jeweils
//! mit Einheit, Quelle und Stand.
use super::bericht::zahl;
use super::fenster::{Bild, Fenster, Tat};
use super::netz::Befundart;
use super::*;
use crate::app::{bold, sem, txt, GUT, INK, SUB, WARNUNG};
use eframe::egui::*;
use std::collections::BTreeSet;

/// Mehr Zeilen stehen vollständig im Bericht.
pub(crate) const ZEILEN: usize = 300;

/// Rechtsbündiger Text in fester Spaltenbreite.
pub(crate) fn rechts(ui: &mut Ui, breite: f32, text: &str, farbe: Color32, kopf: bool) {
    let (r, a) = ui.allocate_exact_size(vec2(breite, 20.), Sense::hover());
    let schrift = if kopf {
        sem(12.)
    } else {
        FontId::proportional(13.)
    };
    ui.painter()
        .text(r.right_center(), Align2::RIGHT_CENTER, text, schrift, farbe);
    a.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, text));
}
/// Ein offener Wert ist ein Strich, nie eine Null.
pub(crate) fn wert(ui: &mut Ui, breite: f32, v: Option<f64>, stellen: usize) {
    match v {
        Some(v) => rechts(ui, breite, &zahl(v, stellen), INK, false),
        None => rechts(ui, breite, "–", WARNUNG, false),
    }
}
pub(crate) fn kopf(ui: &mut Ui, links: &[&str], zahlen: &[(&str, f32)]) {
    for t in links {
        ui.label(bold(*t, 12.));
    }
    for (t, breite) in zahlen {
        rechts(ui, *breite, t, INK, true);
    }
    ui.end_row();
}
pub(crate) fn gekuerzt(ui: &mut Ui, anzahl: usize) {
    if anzahl > ZEILEN {
        ui.label(txt(format!(
            "{} weitere Zeilen stehen im Bericht.",
            anzahl - ZEILEN
        )));
    }
}
pub(crate) fn kurz(t: &str, max: usize) -> String {
    if t.chars().count() <= max {
        t.to_owned()
    } else {
        t.chars().take(max - 1).chain(['…']).collect()
    }
}

/// Stand einer Strecke in Worten. Die Farbe wiederholt ihn nur.
fn streckenstand(a: &Auswertung, unbelegt: &BTreeSet<u32>, id: u32) -> (&'static str, Color32) {
    let betrifft = |art: Befundart| {
        let mut b = a.ordnung.befunde.iter();
        b.any(|b| b.art == art && b.strecken.contains(&id))
    };
    if betrifft(Befundart::Ring) {
        ("Ring", WARNUNG)
    } else if betrifft(Befundart::OffenesEnde) {
        ("offenes Ende", WARNUNG)
    } else if a.lauf(&format!("strecke_{id}")).is_none() {
        ("ungeklärt", WARNUNG)
    } else if unbelegt.contains(&id) {
        ("Quelle fehlt", WARNUNG)
    } else {
        ("belegt", GUT)
    }
}

pub(super) fn strecken(ui: &mut Ui, f: &Fenster, b: &Bild, a: &Auswertung, taten: &mut Vec<Tat>) {
    let im_weg: BTreeSet<u32> = f
        .ziel(a)
        .map(|id| a.ordnung.weg(&a.netz, id).into_iter().collect())
        .unwrap_or_default();
    let unbelegt = a.unbelegt(&b.kennwerte);
    ui.label(txt(
        "Reibung, Einzelwiderstände, Geräte und Summe in kPa. Fett steht der Weg im Grundriss.",
    ));
    Grid::new("trinkwasser.strecken")
        .striped(true)
        .min_col_width(20.)
        .spacing(vec2(8., 4.))
        .show(ui, |ui| {
            kopf(
                ui,
                &["Strecke", "Stand"],
                &[
                    ("m", 44.),
                    ("l/h", 48.),
                    ("m/s", 38.),
                    ("Pa/m", 44.),
                    ("Reibung", 52.),
                    ("Einzel", 44.),
                    ("Geräte", 44.),
                    ("Summe", 48.),
                ],
            );
            for (id, s) in a.netz.strecken.iter().take(ZEILEN) {
                let name = format!("{id} · {} > {}", s.von, s.nach);
                let name = if im_weg.contains(id) {
                    bold(name, 13.)
                } else {
                    RichText::new(name)
                };
                if ui.selectable_label(f.strecke == Some(*id), name).clicked() {
                    taten.push(Tat::Strecke(*id));
                }
                let (stand, farbe) = streckenstand(a, &unbelegt, *id);
                let r = ui.label(txt(stand).color(farbe));
                let schritt = format!("strecke_{id}");
                if let Some(e) = a.fehler(&schritt) {
                    r.on_hover_text(e);
                }
                let menge = a
                    .lauf(&format!("durchfluss_{id}"))
                    .and_then(|l| l.wert("durchfluss"))
                    .map(|v| v * 1000.);
                let lauf = a.lauf(&schritt);
                let zwischen = |n: &str| lauf.and_then(|l| l.zwischenwerte.get(n)).map(|(v, _)| *v);
                let druck = |n: &str| lauf.and_then(|l| l.wert(n)).map(|v| v / 1000.);
                wert(ui, 44., Some(s.laenge), 2);
                wert(ui, 48., menge, 0);
                wert(ui, 38., zwischen("geschwindigkeit"), 2);
                wert(ui, 44., zwischen("druckgefaelle"), 0);
                wert(ui, 52., druck("reibung"), 2);
                wert(ui, 44., druck("einzel"), 2);
                wert(ui, 44., druck("geraete"), 2);
                wert(ui, 48., druck("verlust"), 2);
                ui.end_row();
            }
        });
    gekuerzt(ui, a.netz.strecken.len());
}

fn quelltext(ui: &mut Ui, q: Option<&Quelle>) {
    match q {
        Some(q) => ui
            .label(txt(kurz(&q.titel, 22)).color(INK))
            .on_hover_text(q.kurz()),
        None => ui.label(txt("fehlt").color(WARNUNG)),
    };
}

pub(super) fn entnahmen(ui: &mut Ui, f: &Fenster, b: &Bild, a: &Auswertung, taten: &mut Vec<Tat>) {
    let angaben = b
        .kennwerte
        .straenge
        .get(&a.netz.strang)
        .map(|s| &s.entnahmen);
    if a.netz.entnahmen().next().is_none() {
        ui.label(txt(
            "Noch keine Entnahmestelle. Sie entsteht im Bereich Leitungsnetze.",
        ));
        return;
    }
    Grid::new("trinkwasser.entnahmen")
        .striped(true)
        .min_col_width(20.)
        .spacing(vec2(10., 4.))
        .show(ui, |ui| {
            for t in ["Entnahmestelle", "Ebene"] {
                ui.label(bold(t, 12.));
            }
            rechts(ui, 48., "l/h", INK, true);
            rechts(ui, 54., "Gleichz.", INK, true);
            ui.label(bold("Quelle", 12.));
            rechts(ui, 70., "Mindest kPa", INK, true);
            ui.label(bold("Quelle", 12.));
            ui.end_row();
            for (id, p) in a.netz.entnahmen().take(ZEILEN) {
                let name = format!("{id} · {}", kurz(&p.name, 24));
                if ui.selectable_label(f.entnahme == Some(id), name).clicked() {
                    taten.push(Tat::Entnahme(Some(id)));
                }
                ui.label(&p.ebene).on_hover_text(match &p.raum {
                    Some(r) => r.as_str(),
                    None => "Kein Raum zugeordnet",
                });
                let e = angaben.and_then(|s| s.get(&id));
                wert(ui, 48., p.menge, 0);
                wert(ui, 54., Some(p.gleichzeitigkeit), 2);
                let beleg = e.and_then(|e| e.durchfluss.as_ref()).filter(|b| b.passt(p));
                quelltext(ui, beleg.map(|b| &b.quelle));
                let mindest = e.and_then(|e| e.mindestdruck.as_ref());
                wert(ui, 70., mindest.map(|d| d.wert / 1000.), 1);
                quelltext(ui, mindest.map(|d| &d.quelle));
                ui.end_row();
            }
        });
    gekuerzt(ui, a.netz.entnahmen().count());
}

pub(super) fn rohre(ui: &mut Ui, f: &Fenster, b: &Bild, taten: &mut Vec<Tat>) {
    ui.label(txt(
        "Kennlinien kommen aus einer belegten Quelle, etwa dem Datenblatt. PLAN schlägt keine Werte vor.",
    ));
    if !b.kennwerte.rohre.is_empty() {
        Grid::new("trinkwasser.rohre")
            .striped(true)
            .min_col_width(20.)
            .spacing(vec2(12., 4.))
            .show(ui, |ui| {
                for t in ["Kennung", "Bezeichnung"] {
                    ui.label(bold(t, 12.));
                }
                rechts(ui, 58., "Innen mm", INK, true);
                rechts(ui, 96., "Kennlinie l/h", INK, true);
                ui.label(bold("Quelle", 12.));
                ui.end_row();
                for (k, r) in b.kennwerte.rohre.iter().take(ZEILEN) {
                    let an = f.rohr.as_ref() == Some(k);
                    if ui.selectable_label(an, k).clicked() {
                        taten.push(Tat::Rohr(Some(k.clone())));
                    }
                    ui.label(kurz(&r.bezeichnung, 28));
                    wert(ui, 58., Some(r.innen), 1);
                    let grenzen = match (r.kennlinie.first(), r.kennlinie.last()) {
                        (Some(x), Some(y)) => {
                            format!("{} bis {}", zahl(x.menge, 0), zahl(y.menge, 0))
                        }
                        _ => "–".into(),
                    };
                    rechts(ui, 96., &grenzen, SUB, false);
                    quelltext(ui, Some(&r.quelle));
                    ui.end_row();
                }
            });
        gekuerzt(ui, b.kennwerte.rohre.len());
    }
    if f.rohr.is_some() && ui.button("Neues Rohr").clicked() {
        taten.push(Tat::Rohr(None));
    }
}
