//! Reiter „Warmwasser“ im Fenster Trinkwassernetz: Bedarf und Erwärmung je
//! Nutzungseinheit, Wasserinhalt je Entnahmestelle, Befunde, Rechenweg und
//! die Eingabemaske.
use super::editor::feld;
use super::fenster::{Bild, Fenster, Reiter, Tat};
use super::inhalt::{gekuerzt, kopf, kurz, rechts, wert, ZEILEN};
use super::maske::{Eintrag, Maske};
use super::warmwasser::{Ergebnis, ARTEN, EINHEIT, WASSER};
use super::*;
use crate::app::{bold, txt, GUT, RED, WARNUNG};
use eframe::egui::*;

#[derive(Default)]
pub(super) struct Zustand {
    pub maske: Maske,
    /// Gewählte Nutzungseinheit. Ohne Wahl geht es um den ganzen Strang.
    pub einheit: Option<String>,
    /// Name einer neuen Nutzungseinheit.
    pub neu: String,
    /// SAN-03: Angaben nur für die gewählte Strecke bearbeiten.
    pub einzeln: bool,
}

fn arten() -> Vec<Eintrag> {
    ARTEN
        .iter()
        .map(|(k, n)| (k.to_string(), n.to_string()))
        .collect()
}

pub(super) fn warmwasser(
    ui: &mut Ui,
    f: &mut Fenster,
    b: &Bild,
    a: &Auswertung,
    taten: &mut Vec<Tat>,
) {
    let warm = b.kennwerte.warm.get(&a.netz.strang);
    match b.warm.get(&a.netz.strang) {
        Some(e) => ergebnisse(ui, f, a, e, taten),
        None => {
            ui.label(txt(
                "Dieser Strang führt noch kein Warmwasser. Mit den ersten Angaben gilt die Übergabe als Anschluss am Erwärmer.",
            ));
        }
    }
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        ui.label(bold("Eingaben", 13.));
        let an = f.warm.einheit.is_none();
        if ui.selectable_label(an, "Ganzer Strang").clicked() && !an {
            taten.push(Tat::Einheit(None));
        }
        for name in warm.iter().flat_map(|w| w.einheiten.keys()) {
            let an = f.warm.einheit.as_ref() == Some(name);
            if ui.selectable_label(an, kurz(name, 24)).clicked() && !an {
                taten.push(Tat::Einheit(Some(name.clone())));
            }
        }
        // BIM-34: Gemeinsame Einheiten des Projekts, die hier noch fehlen.
        for name in &b.gemeinsame {
            if warm.is_some_and(|w| w.einheiten.contains_key(name)) || f.warm.einheit.as_ref() == Some(name) {
                continue;
            }
            if ui.button(format!("+ {}", kurz(name, 24))).on_hover_text("Nutzungseinheit aus dem Projekt übernehmen").clicked() {
                taten.push(Tat::Einheit(Some(name.clone())));
            }
        }
        feld(ui, &mut f.warm.neu, "Neue Nutzungseinheit", 180.);
        let name = f.warm.neu.trim().to_string();
        if ui
            .add_enabled(!name.is_empty(), Button::new("Anlegen"))
            .on_disabled_hover_text("Zuerst einen Namen eingeben.")
            .clicked()
        {
            taten.push(Tat::Einheit(Some(name)));
        }
    });
    let strang = a.netz.strang;
    let auswahl = [("art", arten())];
    match f.warm.einheit.clone() {
        None => {
            let alt = warm.map(|w| &w.wasser);
            let m = &mut f.warm.maske;
            m.laden(&format!("warm/{strang}"), &WASSER, alt);
            ui.label(txt(
                "Einen gemeinsamen Erwärmer nur wählen, wenn er alle Nutzungseinheiten versorgt. Heizleistung, Anteil und Verlust gelten dann für ihn.",
            ));
            m.zeigen(ui, &WASSER, &auswahl, &[]);
        }
        Some(name) => {
            let alt = warm.and_then(|w| w.einheiten.get(&name));
            let frei = !f.warm.maske.geaendert();
            let weg = Button::new("Nutzungseinheit entfernen");
            if alt.is_some() && ui.add_enabled(frei, weg).clicked() {
                taten.push(Tat::Vormerken(vec![Vorgang::Nutzungseinheit {
                    strang,
                    name: name.clone(),
                    angabe: None,
                }]));
            }
            ui.label(bold(kurz(&name, 60), 14.));
            let punkte: Vec<Eintrag> = a
                .netz
                .entnahmen()
                .map(|(id, p)| (id.to_string(), format!("{id} · {} · {}", p.name, p.ebene)))
                .collect();
            let m = &mut f.warm.maske;
            m.laden(&format!("warm/{strang}/{name}"), &EINHEIT, alt);
            ui.label(txt(
                "Beginn als Uhrzeit in Stunden, etwa 7,5 für 7:30 Uhr. Der Zapfplan gilt für jeden Tag.",
            ));
            m.zeigen(ui, &EINHEIT, &auswahl, &punkte);
        }
    }
}

/// „Vormerken“ und „Zurücksetzen“ für den gezeigten Reiter.
pub(super) fn abschluss(ui: &mut Ui, f: &mut Fenster, a: &Auswertung, taten: &mut Vec<Tat>) {
    let strang = a.netz.strang;
    if f.reiter == Reiter::Zirkulation {
        return kreisansicht::abschluss(ui, f, a, taten);
    }
    let vorgang = match f.warm.einheit.clone() {
        None => f
            .warm
            .maske
            .knoepfe(ui, &WASSER)
            .map(|angabe| Vorgang::Warmwasser { strang, angabe }),
        Some(name) => f
            .warm
            .maske
            .knoepfe(ui, &EINHEIT)
            .map(|angabe| Vorgang::Nutzungseinheit {
                strang,
                name,
                angabe: Some(angabe),
            }),
    };
    if let Some(v) = vorgang {
        taten.push(Tat::Vormerken(vec![v]));
    }
}

fn ergebnisse(ui: &mut Ui, f: &mut Fenster, a: &Auswertung, e: &Ergebnis, taten: &mut Vec<Tat>) {
    if !e.namen.is_empty() {
        ui.label(bold("Bedarf und Erwärmung", 13.));
        einheiten(ui, e);
        ui.label(txt(
            "Die Spitze ist die größte Leistung gleichzeitiger Zapfungen. Speicher und Leistung sind eine Vorbemessung.",
        ));
    }
    ui.add_space(6.);
    ui.label(bold("Wasserinhalt bis zur Entnahme", 13.));
    leitungen(ui, f, a, e, taten);
    let gewaehlt = f.entnahme.or(f.strecke);
    if let Some(id) = nachweis::befunde(ui, &e.meldungen, gewaehlt) {
        taten.push(sprung(a, id));
    }
    if let Some(s) = &e.stand {
        CollapsingHeader::new("Rechenweg")
            .id_salt("warmwasser.rechenweg")
            .show(ui, |ui| {
                nachweis::rechenweg(ui, s, "warmwasser", &|k| e.titel(k));
            });
    }
}
/// Ein Befund gehört zu einer Entnahmestelle oder zu einer Strecke.
pub(super) fn sprung(a: &Auswertung, id: u32) -> Tat {
    if a.netz.strecken.contains_key(&id) {
        Tat::Strecke(id)
    } else {
        Tat::Entnahme(Some(id))
    }
}

fn einheiten(ui: &mut Ui, e: &Ergebnis) {
    Grid::new("warmwasser.einheiten")
        .striped(true)
        .min_col_width(20.)
        .spacing(vec2(9., 4.))
        .show(ui, |ui| {
            kopf(
                ui,
                &["Nutzungseinheit"],
                &[
                    ("kWh je Tag", 74.),
                    ("Spitze kW", 66.),
                    ("Spitze l/h", 66.),
                    ("Heizung kW", 76.),
                    ("Speicher l", 70.),
                ],
            );
            let mut zeile = |name: &str, nr: &str| {
                let v = |s: &str| e.wert(s);
                ui.label(name);
                wert(ui, 74., v(&format!("bedarf-{nr}.tagesbedarf")), 2);
                let spitze = v(&format!("bedarf-{nr}.spitzenleistung"));
                wert(ui, 66., spitze.map(|p| p / 1000.), 2);
                let menge = v(&format!("bedarf-{nr}.spitzendurchfluss"));
                wert(ui, 66., menge.map(|q| q * 1000.), 0);
                let leistung = v(&format!("erzeugung-{nr}.leistung"));
                wert(ui, 76., leistung.map(|p| p / 1000.), 2);
                match v(&format!("erzeugung-{nr}.speicher")) {
                    // Im Durchfluss gibt es keinen Speicher.
                    Some(s) if s == 0. => rechts(ui, 70., "ohne", GUT, false),
                    s => wert(ui, 70., s, 0),
                }
                ui.end_row();
            };
            for (i, name) in e.namen.iter().enumerate().take(ZEILEN) {
                zeile(&kurz(name, 28), &format!("{i:02}"));
            }
            zeile("Alle Nutzungseinheiten", "alle");
        });
    gekuerzt(ui, e.namen.len());
}

fn leitungen(ui: &mut Ui, f: &Fenster, a: &Auswertung, e: &Ergebnis, taten: &mut Vec<Tat>) {
    Grid::new("warmwasser.leitungen")
        .striped(true)
        .min_col_width(20.)
        .spacing(vec2(9., 4.))
        .show(ui, |ui| {
            kopf(
                ui,
                &["Entnahmestelle", "Zirkulation"],
                &[("Weg m", 54.), ("Inhalt l", 58.), ("Ausstoß s", 66.)],
            );
            for (id, p) in a.netz.entnahmen().take(ZEILEN) {
                let name = format!("{id} · {}", kurz(&p.name, 24));
                if ui.selectable_label(f.entnahme == Some(id), name).clicked() {
                    taten.push(Tat::Entnahme(Some(id)));
                }
                let (text, farbe) = match e.wert(&format!("grenze_{id}.reserve")) {
                    Some(r) if r < 0. => ("nötig", RED),
                    Some(_) => ("nicht nötig", GUT),
                    None => ("ungeklärt", WARNUNG),
                };
                ui.label(txt(text).color(farbe));
                wert(ui, 54., e.wert(&format!("inhalt_{id}.leitungsweg")), 2);
                wert(ui, 58., e.wert(&format!("inhalt_{id}.inhalt")), 2);
                let zeit = e
                    .stand
                    .as_ref()
                    .and_then(|s| s.ergebnisse.get(&format!("inhalt_{id}")))
                    .and_then(|x| x.gueltig())
                    .and_then(|l| l.zwischenwerte.get("ausstosszeit"))
                    .map(|v| v.0 * 60.);
                wert(ui, 66., zeit, 0);
                ui.end_row();
            }
        });
    gekuerzt(ui, a.netz.entnahmen().count());
}

/// Abschnitt im Bericht. Leer ohne Warmwasser.
pub(super) fn bericht(a: &Auswertung, b: &Book) -> String {
    let k = &b.trinkwasser;
    let Some(e) = warmwasser::auswerten(&a.netz, &a.ordnung, k, &b.meta.revision) else {
        return String::new();
    };
    let mut t = format!("Warmwasser · {}\n", a.netz.name);
    for (i, name) in e.namen.iter().enumerate() {
        t.push_str(&format!("bedarf-{i:02} und erzeugung-{i:02}: {name}\n"));
    }
    t.push_str(&nachweis::text(e.stand.as_ref(), &e.meldungen));
    t.push('\n');
    t
}
