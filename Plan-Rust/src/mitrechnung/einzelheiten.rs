//! LIVE-01 · Inhalt des Fensters über der Kennzahlenleiste.
use super::{
    anzeige::{self, einordnung},
    dienst::{Dienst, Lage},
    leiste::Feld,
    Fach, Meldung, Stufe,
};
use crate::app::*;
use eframe::egui::*;

/// Längere Listen werden gekürzt. Die übrige Zahl steht darunter.
const HOECHSTENS: usize = 60;
type Ort = (usize, u32);

pub(super) fn zeigen(ui: &mut Ui, d: &Dienst, feld: Feld, revision: [u64; 2]) -> Option<Ort> {
    ui.spacing_mut().item_spacing.y = 5.;
    match feld {
        Feld::Fach(f) => fach(ui, d, f, revision),
        Feld::Hinweise => hinweise(ui, d, revision),
    }
}
fn umbrechen(ui: &mut Ui, t: impl Into<WidgetText>) {
    ui.add(Label::new(t).wrap());
}
fn abschnitt(ui: &mut Ui, titel: &str) {
    ui.add_space(6.);
    ui.label(bold(titel, 13.));
}
fn liste(ui: &mut Ui, titel: &str, zeilen: &[String]) {
    if zeilen.is_empty() {
        return;
    }
    abschnitt(ui, titel);
    for z in zeilen.iter().take(HOECHSTENS) {
        umbrechen(ui, txt(format!("·  {z}")).color(INK));
    }
    weitere(ui, zeilen.len());
}
fn weitere(ui: &mut Ui, anzahl: usize) {
    if anzahl > HOECHSTENS {
        ui.label(txt(format!("und {} weitere", anzahl - HOECHSTENS)));
    }
}

fn fach(ui: &mut Ui, d: &Dienst, f: Fach, revision: [u64; 2]) -> Option<Ort> {
    umbrechen(ui, txt(anzeige::frage(f)));
    let lage = d.lage(f, revision);
    if lage == Lage::Fehler {
        umbrechen(ui, txt(d.fehler(f).unwrap_or("Die Rechnung ist gescheitert.")).color(RED));
    }
    let mut ziel = None;
    if let Some(s) = d.zwischen(f, revision) {
        abschnitt(ui, "Erste Prüfung des heutigen Stands");
        for k in &s.werte {
            ui.label(txt(format!("{}: {}", k.name, anzeige::wert(k))).color(INK));
        }
        if s.meldungen.is_empty() {
            ui.label(txt("Bisher ist nichts aufgefallen."));
        }
        ziel = ui.push_id("erste", |ui| meldungsliste(ui, &s.meldungen)).inner;
        ui.separator();
    }
    let Some(e) = d.ergebnis(f) else {
        if lage != Lage::Fehler {
            ui.label(txt("Die erste Rechnung läuft."));
        }
        return ziel;
    };
    let s = &e.stand;
    let gilt = lage == Lage::Aktuell;
    match lage {
        Lage::Aktuell => umbrechen(ui, txt(einordnung(f, s))),
        Lage::Fehler => umbrechen(ui, txt("Diese Angaben gehören zu einem früheren Stand des Modells.").color(WARNUNG)),
        _ => umbrechen(
            ui,
            txt("Das Modell hat sich geändert. Diese Angaben gehören zum vorherigen Stand, die neue Rechnung läuft.")
                .color(WARNUNG),
        ),
    }
    let vorher = d.vorher(f).filter(|_| gilt);
    if !s.werte.is_empty() {
        ui.add_space(4.);
        // Im Raster bekäme der Name sonst nur die kleinste Spaltenbreite.
        let breite = (ui.available_width() - 180.).clamp(120., 260.);
        Grid::new(("kennzahlen.werte", f)).num_columns(3).spacing([14., 4.]).show(ui, |ui| {
            for (i, k) in s.werte.iter().enumerate() {
                let farbe = if gilt { INK } else { SUB };
                ui.scope(|ui| {
                    ui.set_width(breite);
                    ui.add(Label::new(txt(&k.name)).wrap());
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(bold(anzeige::wert(k), if i == 0 { 15. } else { 13. }).color(farbe))
                });
                ui.label(txt(anzeige::aenderung(k, vorher).unwrap_or_default()).color(TEAL));
                ui.end_row();
            }
        });
    }
    if let Some(v) = vorher.filter(|v| s.werte.iter().any(|k| anzeige::aenderung(k, Some(v)).is_some())) {
        ui.label(txt(format!("Änderung {}", anzeige::bezug(v))));
        if v.offen != s.offen.len() {
            // Ein neuer Preis vergrößert die Summe, ohne dass teurer gebaut wird.
            umbrechen(
                ui,
                txt(format!(
                    "Auch der Umfang der Rechnung hat sich geändert. Vorher: {}. Jetzt: {}.",
                    anzeige::angaben(v.offen),
                    anzeige::angaben(s.offen.len())
                )),
            );
        }
    }
    // PLN-10: Budget und letzter Kostenstand.
    if let Some(a) = s.abstand.as_ref().filter(|a| !a.saetze.is_empty()) {
        abschnitt(ui, "Budget und letzter Stand");
        for (i, t) in a.saetze.iter().enumerate() {
            let farbe = if !gilt { SUB } else if a.warnt && i == 0 { WARNUNG } else { INK };
            umbrechen(ui, txt(t).color(farbe));
        }
    }
    if !s.meldungen.is_empty() {
        abschnitt(ui, "Hinweise");
        ziel = meldungsliste(ui, &s.meldungen).or(ziel);
    }
    liste(ui, "Das fehlt noch", &s.offen);
    liste(ui, "Damit wurde gerechnet", &s.annahmen);
    ui.add_space(4.);
    ui.label(txt(format!("Rechenzeit {} s", anzeige::zahl(e.dauer.as_secs_f64(), 2))));
    ziel
}

fn meldungsliste(ui: &mut Ui, meldungen: &[Meldung]) -> Option<Ort> {
    let mut m: Vec<&Meldung> = meldungen.iter().collect();
    m.sort_by(|a, b| b.stufe.cmp(&a.stufe));
    let mut ziel = None;
    for (i, m) in m.iter().take(HOECHSTENS).enumerate() {
        ziel = meldung(ui, i, m, None).or(ziel);
    }
    weitere(ui, m.len());
    ziel
}
fn hinweise(ui: &mut Ui, d: &Dienst, revision: [u64; 2]) -> Option<Ort> {
    for f in anzeige::FAECHER {
        if d.lage(f, revision) == Lage::Fehler {
            let grund = d.fehler(f).unwrap_or("Die Rechnung ist gescheitert.");
            umbrechen(ui, txt(format!("{}: {grund}", anzeige::fachname(f))).color(RED));
        }
    }
    let alle = anzeige::meldungen(d, revision);
    if alle.is_empty() {
        let t = if d.fertig(revision) { "Zurzeit gibt es keine Hinweise." } else { "Die Prüfung läuft." };
        ui.label(txt(t));
        return None;
    }
    let mut ziel = None;
    for (i, (f, alt, m)) in alle.iter().take(HOECHSTENS).enumerate() {
        let herkunft = if *alt { format!("{} · alter Stand", anzeige::fachname(*f)) } else { anzeige::fachname(*f).into() };
        ziel = meldung(ui, i, m, Some(&herkunft)).or(ziel);
    }
    weitere(ui, alle.len());
    ziel
}

fn meldung(ui: &mut Ui, nr: usize, m: &Meldung, herkunft: Option<&str>) -> Option<Ort> {
    let (stufe, farbe) = match m.stufe {
        Stufe::Problem => ("Problem", RED),
        Stufe::Warnung => ("Warnung", WARNUNG),
        Stufe::Info => ("Hinweis", SUB),
    };
    let mut ziel = None;
    ui.push_id(("meldung", nr), |ui| {
        ui.horizontal(|ui| {
            ui.label(bold(stufe, 12.).color(farbe));
            if let Some(h) = herkunft {
                ui.label(txt(h));
            }
            if let Some(ort) = m.ort {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .button(txt("Bauteil zeigen").color(TEAL))
                        .on_hover_text("Im Grundriss auswählen")
                        .clicked()
                    {
                        ziel = Some(ort);
                    }
                });
            }
        });
        umbrechen(ui, txt(&m.text).color(INK));
        if let Some(r) = &m.rat {
            umbrechen(ui, txt(format!("Das hilft: {r}")));
        }
        ui.add_space(3.);
    });
    ziel
}
