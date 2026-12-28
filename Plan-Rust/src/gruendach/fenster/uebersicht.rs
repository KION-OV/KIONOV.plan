//! Kopfzeile und Liste: nächster Schritt, Flächen, Lasten, Höhe gegen die
//! Attika, Durchdringungen und offene Stellen.
use super::*;
use crate::app::{GUT, SUB, WARNUNG};
use crate::gruendach::ergebnis::zahl;
use crate::trinkwasser::block::Stufe;

/// Wert mit Einheit. Ein fehlender Wert ist offen, nicht null.
fn wert(v: Option<f64>, stellen: usize, einheit: &str) -> String {
    v.map_or("offen".to_string(), |v| format!("{} {einheit}", zahl(v, stellen)))
}

pub(super) fn kopf(ui: &mut Ui, c: &Context, u: &Umfeld, e: &Editor) -> Option<Tat> {
    let mut tat = None;
    ui.horizontal(|ui| {
        ui.label(crate::bereich::titel(c, "Gründach"));
        let liste = daecher(u.book);
        let jetzt = liste.iter().find(|d| d.id == e.dach).map_or("", |d| d.name.as_str());
        if liste.len() > 1 {
            ComboBox::from_id_salt("gruendach-dach").selected_text(jetzt).show_ui(ui, |ui| {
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
        ui.horizontal_wrapped(|ui| {
            ui.label(bold(format!("Begrünt {} m² von {} m²", zahl(x.gruen, 2), zahl(x.gesamt, 2)), 13.));
            ui.separator();
            ui.label(bold(format!("Eigenlast wassergesättigt {}", wert(x.last(true), 2, "kN")), 13.));
            ui.separator();
            match x.offen() {
                0 => ui.label(bold("Keine Angabe offen", 13.).color(GUT)),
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
    let leer = Gruendach::neu(&e.dach);
    let g = finden(u.book, &e.dach).unwrap_or(&leer);
    let oeffne = |f: Formular| Some(Tat::Formular(Box::new(f)));

    // Genau ein hervorgehobener nächster Schritt.
    if g.felder.is_empty() {
        ui.label(txt(format!("{} ist noch nicht begrünt.", d.name)).size(14.).color(INK));
        if ui.add(knopf("Begrünung anlegen …", true)).clicked() {
            tat = oeffne(Formular::neues_feld(d, g));
        }
    } else if g.angaben.wert("rand").is_none() || (!d.ablaeufe.is_empty() && g.angaben.wert("ablauf").is_none()) {
        ui.label(txt("Die Breite der freien Streifen fehlt noch.").size(14.).color(INK));
        if ui.add(knopf("Streifen eintragen …", true)).clicked() {
            tat = oeffne(Formular::angaben(d, g));
        }
    }
    let Some(Bild { bisher: Some(Ok(x)), .. }) = &e.bild else {
        if let Some(Bild { bisher: Some(Err(f)), .. }) = &e.bild {
            ui.label(txt(f.as_str()).size(14.).color(RED));
        }
        return tat;
    };

    if !g.felder.is_empty() {
        abschnitt(ui, "Begrünte Flächen");
    }
    for (f, w) in g.felder.iter().zip(&x.felder) {
        ui.push_id(&f.id, |ui| {
            let an = e.auswahl.as_deref() == Some(f.id.as_str());
            let titel = format!("{} · {}", f.name, f.art.name());
            if ui.selectable_label(an, bold(titel, 13.5)).clicked() {
                tat = Some(Tat::Waehlen((!an).then(|| f.id.clone())));
            }
            zeile(ui, "Fläche im Grundriss", &wert(Some(w.grund), 2, "m²"));
            zeile(ui, "Aufbauhöhe", &wert(Some(w.dicke * 1000.), 0, "mm"));
            for l in &w.lagen {
                zeile(ui, &format!("   {} {} mm", l.name, zahl(l.mm, 0)), &wert(Some(l.volumen), 3, "m³"));
            }
            zeile(ui, "Eigenlast trocken", &wert(w.trocken, 2, "kN"));
            zeile(ui, "Eigenlast wassergesättigt", &wert(w.nass, 2, "kN"));
            // Nötig ist die Rückhaltung nur am Retentionsdach. Sonst stünde
            // hier „offen“, obwohl keine Angabe fehlt.
            if w.rueckhaltung.is_some() || w.art == Art::Retention {
                zeile(ui, "Rückhaltung", &wert(w.rueckhaltung, 2, "m³"));
            }
            if let (Some(s), Some(p)) = (w.schwellen, f.schwellen) {
                let text = format!("{} Stück alle {} m · {} m", s.anzahl, zahl(p.abstand, 2), zahl(s.laenge, 2));
                zeile(ui, "Schubschwellen", &text);
                zeile(ui, "Hangabtrieb ohne Reibung", &wert(s.hangabtrieb, 2, "kN/m"));
            }
            ui.horizontal_wrapped(|ui| {
                if ui.button("Ändern …").clicked() {
                    tat = oeffne(Formular::feld(d, f));
                }
                if ui.button("Entfernen …").clicked() {
                    let v = Vorgang::FeldEntfernen { dach: e.dach.clone(), id: f.id.clone() };
                    tat = oeffne(Formular::Entfernen(v, f.name.clone()));
                }
            });
            ui.add_space(6.);
        });
    }
    if !g.felder.is_empty() && ui.button("Weitere Fläche …").clicked() {
        tat = oeffne(Formular::neues_feld(d, g));
    }

    abschnitt(ui, "Streifen, Rand und Kies");
    let breite = |k: &str| wert(g.angaben.wert(k), 2, "m");
    zeile(ui, "Streifen am Dachrand", &breite("rand"));
    if !d.ablaeufe.is_empty() {
        zeile(ui, "Streifen um Abläufe", &breite("ablauf"));
    }
    if !g.durchdringungen.is_empty() || !d.gauben.is_empty() || x.aufteilung.fremd.iter().any(|x| x.einbau) {
        zeile(ui, "Streifen um Durchdringungen und Gauben", &breite("durchdringung"));
    }
    zeile(ui, "Kiesstreifen", &format!("{} m² · {} m³", zahl(x.kies, 2), zahl(x.kies_volumen, 3)));
    zeile(ui, "Eigenlast Kies wassergesättigt", &wert(x.kies_nass, 2, "kN"));
    if let Some(a) = x.attika {
        zeile(ui, "Attika über Aufbau", &wert(Some(a * 100.), 1, "cm"));
    }
    if x.dachkante > 0. {
        let text = g.rand.map_or("offen".into(), |r| format!("{} × {} mm · {} m", zahl(r.breite, 1), zahl(r.hoehe, 0), zahl(x.dachkante, 2)));
        zeile(ui, "Randprofil", &text);
    }
    if x.gaube > 0. {
        zeile(ui, "Fläche der Gauben", &wert(Some(x.gaube), 2, "m²"));
    }
    if ui.button("Angaben ändern …").clicked() {
        tat = oeffne(Formular::angaben(d, g));
    }

    abschnitt(ui, "Durchdringungen");
    for q in &g.durchdringungen {
        ui.push_id(&q.id, |ui| {
            zeile(ui, &q.name, &format!("{} × {} m", zahl(q.breite, 2), zahl(q.tiefe, 2)));
            ui.horizontal_wrapped(|ui| {
                if ui.button("Ändern …").clicked() {
                    tat = oeffne(Formular::durchdringung(Some(q)));
                }
                if ui.button("Entfernen …").clicked() {
                    let v = Vorgang::DurchdringungEntfernen { dach: e.dach.clone(), id: q.id.clone() };
                    tat = oeffne(Formular::Entfernen(v, q.name.clone()));
                }
            });
        });
    }
    if ui.button("Durchdringung setzen …").clicked() {
        tat = oeffne(Formular::durchdringung(None));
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

    abschnitt(ui, "Weiter");
    ui.label(txt("Beiwerte und Rückhaltung gehen in die Dachentwässerung ein. Die Eigenlast steht im Tragwerk als Auflast bereit, geprüft wird sie dort."));
    ui.horizontal_wrapped(|ui| {
        if ui.button("Dachentwässerung öffnen").clicked() {
            tat = Some(Tat::Entwaesserung);
        }
        if ui.button("Begrünung entfernen …").clicked() {
            tat = oeffne(Formular::Entfernen(Vorgang::Entfernen { dach: e.dach.clone() }, "Begrünung".into()));
        }
    });
    tat
}
