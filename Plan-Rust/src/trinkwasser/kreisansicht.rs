//! Reiter „Zirkulation“: Rücklauf und Pumpe, Temperaturen je Strecke, Stränge
//! im Vergleich, Befunde, Rechenweg und Eingabemaske.
use super::bericht::zahl;
use super::fenster::{Bild, Fenster, Tat};
use super::inhalt::{gekuerzt, kopf, wert, ZEILEN};
use super::kreis::{titel, Ergebnis, KREIS, STRECKE};
use super::maske::Eintrag;
use super::warmansicht::sprung;
use super::*;
use crate::app::{bold, txt, WARNUNG};
use eframe::egui::*;

/// Strecke, deren Abweichung bearbeitet wird. Sonst gilt der ganze Strang.
fn einzeln(f: &Fenster, a: &Auswertung) -> Option<u32> {
    f.strecke
        .filter(|id| f.warm.einzeln && a.netz.strecken.contains_key(id))
}

pub(super) fn zirkulation(
    ui: &mut Ui,
    f: &mut Fenster,
    b: &Bild,
    a: &Auswertung,
    taten: &mut Vec<Tat>,
) {
    let strang = a.netz.strang;
    match b.kreise.get(&strang) {
        Some(e) => ergebnisse(ui, f, a, e, taten),
        None => {
            ui.label(txt(
                "Noch keine Strecke mit Rücklauf. Der Reiter Warmwasser zeigt, an welchen Entnahmestellen die Zirkulation nötig ist.",
            ));
        }
    }
    ui.separator();
    let wahl = einzeln(f, a);
    ui.horizontal_wrapped(|ui| {
        ui.label(bold("Eingaben", 13.));
        if ui
            .selectable_label(wahl.is_none(), "Ganzer Strang")
            .clicked()
            && wahl.is_some()
        {
            taten.push(Tat::Kreisstrecke(false));
        }
        if let Some(id) = f.strecke {
            let name = format!("Nur Strecke {id}");
            if ui.selectable_label(wahl.is_some(), name).clicked() && wahl.is_none() {
                taten.push(Tat::Kreisstrecke(true));
            }
        }
    });
    let warm = b.kennwerte.warm.get(&strang);
    let rohre: Vec<Eintrag> = b
        .kennwerte
        .rohre
        .iter()
        .map(|(k, r)| (k.clone(), format!("{k} · {}", r.bezeichnung)))
        .collect();
    if rohre.is_empty() {
        ui.label(txt("Zuerst unter Rohre eine Kennlinie für den Rücklauf anlegen.").color(WARNUNG));
    }
    let auswahl = [("rohr", rohre)];
    let m = &mut f.warm.maske;
    match wahl {
        None => {
            m.laden(&format!("kreis/{strang}"), &KREIS, warm.map(|w| &w.kreis));
            ui.label(txt(
                "Temperatur und Stoffwerte des Wassers stehen im Reiter Warmwasser. Der Rücklauf liegt neben dem Vorlauf, solange keine eigene Länge eingetragen ist.",
            ));
            let strecken: Vec<Eintrag> = a
                .netz
                .strecken
                .iter()
                .map(|(id, s)| {
                    let laenge = zahl(s.laenge, 2);
                    let name = format!("Strecke {id} · {} > {} · {laenge} m", s.von, s.nach);
                    (id.to_string(), name)
                })
                .collect();
            m.zeigen(ui, &KREIS, &auswahl, &strecken);
        }
        Some(id) => {
            let alt = warm.and_then(|w| w.strecken.get(&id));
            m.laden(&format!("kreis/{strang}/{id}"), &STRECKE, alt);
            ui.label(txt("Offene Felder übernehmen den Wert des ganzen Strangs."));
            m.zeigen(ui, &STRECKE, &auswahl, &[]);
        }
    }
}

pub(super) fn abschluss(ui: &mut Ui, f: &mut Fenster, a: &Auswertung, taten: &mut Vec<Tat>) {
    let strang = a.netz.strang;
    let vorgang = match einzeln(f, a) {
        None => {
            let neu = f.warm.maske.knoepfe(ui, &KREIS);
            neu.map(|angabe| Vorgang::Zirkulation { strang, angabe })
        }
        Some(strecke) => {
            let neu = f.warm.maske.knoepfe(ui, &STRECKE);
            neu.map(|angabe| Vorgang::Zirkulationsstrecke {
                strang,
                strecke,
                angabe,
            })
        }
    };
    if let Some(v) = vorgang {
        taten.push(Tat::Vormerken(vec![v]));
    }
}

fn ergebnisse(ui: &mut Ui, f: &Fenster, a: &Auswertung, e: &Ergebnis, taten: &mut Vec<Tat>) {
    ui.label(bold("Umlauf ohne Zapfung", 13.));
    let mal = |bezug: &str, faktor: f64| e.wert(bezug).map(|v| v * faktor);
    let text = |v: Option<f64>, stellen: usize| match v {
        Some(v) => zahl(v, stellen),
        None => "–".to_string(),
    };
    ui.label(bold(
        format!(
            "{} l/h · Rücklauf {} °C · Verlust {} W · Pumpe {} kPa",
            text(mal("umlauf.volumenstrom", 1000.), 0),
            text(mal("bilanz.ruecklauftemperatur", 1.), 1),
            text(mal("bilanz.verlustleistung", 1.), 0),
            text(mal("pumpe.foerderdruck", 0.001), 2)
        ),
        14.,
    ));
    Grid::new("zirkulation.strecken")
        .striped(true)
        .min_col_width(20.)
        .spacing(vec2(9., 4.))
        .show(ui, |ui| {
            kopf(
                ui,
                &["Strecke"],
                &[
                    ("l/h", 48.),
                    ("Vorlauf °C", 70.),
                    ("Rücklauf °C", 78.),
                    ("Verlust W", 64.),
                    ("Druck kPa", 66.),
                ],
            );
            for id in e.baum.strecken.iter().take(ZEILEN) {
                let s = &a.netz.strecken[id];
                let name = format!("{id} · {} > {}", s.von, s.nach);
                if ui.selectable_label(f.strecke == Some(*id), name).clicked() {
                    taten.push(Tat::Strecke(*id));
                }
                wert(ui, 48., mal(&format!("strom_{id}.volumenstrom"), 1000.), 1);
                wert(ui, 70., mal(&format!("vorlauf_{id}.temperatur"), 1.), 2);
                wert(ui, 78., mal(&format!("ruecklauf_{id}.temperatur"), 1.), 2);
                let hin = e.wert(&format!("vorlauf_{id}.waerme"));
                let zurueck = e.wert(&format!("ruecklauf_{id}.waerme"));
                wert(ui, 64., hin.zip(zurueck).map(|(a, b)| a + b), 1);
                wert(ui, 66., mal(&format!("druck_{id}.verlust"), 0.001), 3);
                ui.end_row();
            }
        });
    gekuerzt(ui, e.baum.strecken.len());
    ui.add_space(6.);
    ui.label(bold("Stränge im Vergleich", 13.));
    Grid::new("zirkulation.straenge")
        .striped(true)
        .min_col_width(20.)
        .spacing(vec2(9., 4.))
        .show(ui, |ui| {
            kopf(
                ui,
                &["Strangende"],
                &[("Abfall K", 60.), ("Druck kPa", 66.), ("Drosseln kPa", 86.)],
            );
            let heiss = erwaermer(e);
            for (punkt, s) in e.baum.enden.iter().take(ZEILEN) {
                let name = format!("{punkt} · {}", a.netz.punkte[punkt].name);
                if ui.selectable_label(f.strecke == Some(*s), name).clicked() {
                    taten.push(Tat::Strecke(*s));
                }
                let ende = e.wert(&format!("vorlauf_{s}.temperatur"));
                wert(ui, 60., heiss.zip(ende).map(|(h, t)| h - t), 2);
                wert(ui, 66., mal(&format!("strang_{punkt}.verlust"), 0.001), 3);
                let drossel = e.zwischenwert("pumpe", &format!("drosselung_{punkt}"));
                wert(ui, 86., drossel.map(|p| p / 1000.), 3);
                ui.end_row();
            }
        });
    ui.label(txt(
        "Abfall vom Erwärmer bis zum Strangende. Ein Strang mit Drosselung braucht dort ein Regulierventil.",
    ));
    if let Some(id) = nachweis::befunde(ui, &e.meldungen, f.strecke) {
        taten.push(sprung(a, id));
    }
    if let Some(s) = &e.stand {
        CollapsingHeader::new("Rechenweg")
            .id_salt("zirkulation.rechenweg")
            .show(ui, |ui| {
                nachweis::rechenweg(ui, s, "zirkulation", &titel);
            });
    }
}
/// Temperatur am Erwärmer aus Rücklauf und Abfall desselben Laufs.
fn erwaermer(e: &Ergebnis) -> Option<f64> {
    let abfall = e.zwischenwert("bilanz", "temperaturabfall")?;
    Some(e.wert("bilanz.ruecklauftemperatur")? + abfall)
}

/// Abschnitt im Bericht. Leer ohne Zirkulation.
pub(super) fn bericht(a: &Auswertung, b: &Book) -> String {
    let k = &b.trinkwasser;
    let Some(e) = kreis::auswerten(&a.netz, &a.ordnung, k, &b.meta.revision) else {
        return String::new();
    };
    let mut t = format!("Zirkulation · {}\n", a.netz.name);
    t.push_str(&nachweis::text(e.stand.as_ref(), &e.meldungen));
    t.push('\n');
    t
}
