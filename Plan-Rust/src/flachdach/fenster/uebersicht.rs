//! Kopfzeile und Liste: nächster Schritt, Befunde, Dämmung, Anschlusshöhe,
//! Notwege und Anstau mit Rechenweg.
use super::*;
use crate::app::{GUT, SUB, WARNUNG};
use crate::flachdach::ergebnis::{mm, prozent, rechenweg};
use crate::trinkwasser::block::Stufe;

/// Wert mit Einheit. Ein fehlender Wert ist offen, nicht null.
fn wert(v: Option<f64>, stellen: usize, einheit: &str) -> String {
    v.map_or("offen".to_string(), |v| format!("{} {einheit}", zahl(v, stellen)))
}

pub(super) fn kopf(ui: &mut Ui, c: &Context, u: &Umfeld, e: &Editor) -> Option<Tat> {
    let mut tat = None;
    ui.horizontal(|ui| {
        ui.label(crate::bereich::titel(c, "Flachdachgefälle"));
        let liste = daecher(u.book);
        let jetzt = liste.iter().find(|d| d.id == e.dach).map_or("", |d| d.name.as_str());
        if liste.len() > 1 {
            ComboBox::from_id_salt("flachdach-dach").selected_text(jetzt).show_ui(ui, |ui| {
                for d in liste {
                    if ui.selectable_label(d.id == e.dach, &d.name).clicked() && d.id != e.dach {
                        tat = Some(Tat::Dach(d.id.clone()));
                    }
                }
            });
        } else {
            ui.label(txt(jetzt).size(14.));
        }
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
    if let Some(x) = e.bild.as_ref().and_then(Bild::gezeigt) {
        let k = &x.stand.keil;
        ui.horizontal_wrapped(|ui| {
            ui.label(bold(format!("Dämmung {} bis {} mm, {} m³", mm(k.kleinste), mm(k.groesste), zahl(x.netto.volumen, 2)), 13.));
            ui.separator();
            match x.anstau() {
                Some((h, v)) => ui.label(bold(format!("Anstau bis {} mm, {} m³", mm(h), zahl(v, 2)), 13.)),
                None => ui.label(bold("Notweg fehlt", 13.).color(RED)),
            };
            ui.separator();
            let warnungen = x.meldungen.iter().filter(|m| m.stufe == Stufe::Warnung).count();
            if warnungen > 0 {
                let text = if warnungen == 1 { "1 Warnung".to_string() } else { format!("{warnungen} Warnungen") };
                ui.label(bold(text, 13.).color(RED));
                ui.separator();
            }
            match x.offen() {
                0 => ui.label(bold("Keine Angabe offen", 13.).color(if warnungen > 0 { INK } else { GUT })),
                1 => ui.label(bold("1 Angabe offen", 13.).color(WARNUNG)),
                n => ui.label(bold(format!("{n} Angaben offen"), 13.).color(WARNUNG)),
            };
            ui.separator();
            ui.label(txt("Entwurf ohne Nachweis"));
        });
    }
    tat
}

fn abschnitt(ui: &mut Ui, text: &str) {
    ui.add_space(12.);
    ui.label(bold(text, 14.));
}
fn zeile(ui: &mut Ui, name: &str, wert: &str) {
    ui.horizontal(|ui| {
        ui.label(txt(name).size(13.));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let farbe = if wert == "offen" { WARNUNG } else { INK };
            ui.label(txt(wert).size(13.).color(farbe));
        });
    });
}

pub(super) fn zeigen(ui: &mut Ui, u: &Umfeld, e: &Editor) -> Option<Tat> {
    let mut tat = None;
    let d = super::super::dach(u.book, &e.dach).ok()?;
    let oeffne = |f: Formular| Some(Tat::Formular(Box::new(f)));
    let entfernen = |ui: &mut Ui| {
        let v = Vorgang::Entfernen { dach: e.dach.clone() };
        ui.button("Gefälledämmung entfernen …").clicked().then(|| Tat::Formular(Box::new(Formular::Entfernen(v, "Gefälledämmung und Notwege".into()))))
    };
    let Some(g) = finden(u.book, &e.dach) else {
        ui.label(txt(format!("{} hat eine gleichmäßig dicke Dämmung.", d.name)).size(14.).color(INK));
        if !flach(d) {
            ui.label(txt("Eine Gefälledämmung braucht ein Dach bis 5° Neigung mit flachem Dachaufbau.").size(13.));
            return tat;
        }
        if d.ablaeufe.is_empty() {
            ui.label(txt("Zuerst einen Ablauf setzen: Rechtsklick auf das Dach, „Ablauf hier setzen“.").size(13.).color(WARNUNG));
            return tat;
        }
        if ui.add(knopf("Gefälle anlegen …", true)).clicked() {
            tat = oeffne(Formular::gefaelle(None));
        }
        return tat;
    };
    let x = match &e.bild {
        Some(Bild { bisher: Some(Ok(x)), .. }) => x,
        Some(Bild { bisher: Some(Err(f)), .. }) => {
            ui.label(txt(f.as_str()).size(14.).color(RED));
            ui.label(txt("Bis dahin zeigen alle Ansichten die gleichmäßig dicke Dämmung.").size(13.));
            ui.horizontal_wrapped(|ui| {
                if ui.button("Gefälle ändern …").clicked() {
                    tat = oeffne(Formular::gefaelle(Some(g)));
                }
                tat = tat.take().or(entfernen(ui));
            });
            return tat;
        }
        _ => return tat,
    };
    let k = &x.stand.keil;

    // Genau ein hervorgehobener nächster Schritt.
    if d.attika.is_some() && g.notwege.is_empty() {
        ui.label(txt("Ein Notweg für verschlossene Abläufe fehlt noch.").size(14.).color(INK));
        if ui.add(knopf("Notweg setzen …", true)).clicked() {
            tat = oeffne(Formular::notweg(None));
        }
    }

    if !x.meldungen.is_empty() {
        abschnitt(ui, &format!("Befunde {}", x.meldungen.len()));
        for m in &x.meldungen {
            let farbe = match m.stufe {
                Stufe::Offen => WARNUNG,
                Stufe::Warnung => RED,
                Stufe::Hinweis => SUB,
            };
            ui.label(txt(format!("{} · {}", m.stufe.name(), m.text)).size(13.).color(farbe));
        }
    }

    abschnitt(ui, "Gefälledämmung");
    zeile(ui, "Gefälle je Dachfläche", &prozent(g.gefaelle));
    zeile(ui, "Gefälle in der Kehle", &prozent(g.gefaelle / std::f64::consts::SQRT_2));
    zeile(ui, "Dicke am Ablauf", &format!("{} mm", mm(k.kleinste)));
    zeile(ui, "Größte Dicke", &format!("{} mm", mm(k.groesste)));
    zeile(ui, "Mittlere Dicke", &format!("{} mm", zahl(x.netto.mittlere() * 1000., 1)));
    zeile(ui, "Fläche und Volumen", &format!("{} m² · {} m³", zahl(x.netto.grund, 2), zahl(x.netto.volumen, 3)));
    if x.ablaeufe.len() > 1 {
        for (n, f) in x.ablaeufe.iter().zip(&x.stand.stau.gebiete) {
            zeile(ui, &format!("Teilfläche {n}"), &format!("{} m²", zahl(f.grund, 2)));
        }
    }
    if let (Some(h), Some(a)) = (x.anschluss, x.ueber_abdichtung) {
        abschnitt(ui, "Höhe gegen die Attika");
        zeile(ui, "Am höchsten Randpunkt über Belag", &format!("{} mm", mm(h)));
        zeile(ui, "Am höchsten Randpunkt über Abdichtung", &format!("{} mm", mm(a)));
        zeile(ui, "Mindestwert nach Eingabe", &wert(g.angaben.wert("anschluss"), 0, "mm"));
    }
    if ui.button("Gefälle und Angaben ändern …").clicked() {
        tat = oeffne(Formular::gefaelle(Some(g)));
    }

    abschnitt(ui, "Notwege");
    if g.notwege.is_empty() {
        ui.label(txt(if d.attika.is_some() { "Noch kein Notweg gesetzt." } else { "Das Wasser läuft über den freien Dachrand ab." }));
    }
    for w in &g.notwege {
        ui.push_id(&w.id, |ui| {
            let an = e.auswahl.as_deref() == Some(w.id.as_str());
            if ui.selectable_label(an, bold(w.name.as_str(), 13.5)).clicked() {
                tat = Some(Tat::Waehlen((!an).then(|| w.id.clone())));
            }
            ui.label(txt(ansicht::wegtext(w)).size(13.));
            zeile(ui, "Abflussleistung", &wert(w.angaben.wert("leistung"), 2, "l/s"));
            zeile(ui, "Druckhöhe bei dieser Leistung", &wert(w.angaben.wert("druckhoehe"), 0, "mm"));
            ui.horizontal_wrapped(|ui| {
                if ui.button("Ändern …").clicked() {
                    tat = oeffne(Formular::notweg(Some(w)));
                }
                if ui.button("Entfernen …").clicked() {
                    let v = Vorgang::NotwegEntfernen { dach: e.dach.clone(), id: w.id.clone() };
                    tat = oeffne(Formular::Entfernen(v, w.name.clone()));
                }
            });
            ui.add_space(6.);
        });
    }
    if !g.notwege.is_empty() && ui.button("Weiterer Notweg …").clicked() {
        tat = oeffne(Formular::notweg(None));
    }

    if !x.stand.stau.becken.is_empty() {
        abschnitt(ui, "Anstau bei verschlossenen Abläufen");
        for b in &x.stand.stau.becken {
            ui.label(bold(x.becken_name(b), 13.));
            for z in rechenweg(x, g, b) {
                ui.label(txt(z).size(13.));
            }
            ui.add_space(4.);
        }
        ui.label(txt("Kies ist in der Wassermenge nicht abgezogen.").size(12.));
    }

    abschnitt(ui, "Weiter");
    ui.label(txt("Der Anstau steht bei den Tragangaben zum Ablesen. Last und Nachweis gehören zum Tragwerk. Die Dachentwässerung teilt die Dachfläche weiter nach dem nächsten Ablauf."));
    ui.horizontal_wrapped(|ui| {
        if ui.button("Dachentwässerung öffnen").clicked() {
            tat = Some(Tat::Entwaesserung);
        }
        tat = tat.take().or(entfernen(ui));
    });
    tat
}
