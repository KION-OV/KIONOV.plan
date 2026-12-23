//! Eingabemasken für Versorgung, Teilstrecke, Entnahmestelle und Rohr. Jeder
//! Kennwert steht mit Einheit neben seiner Quelle.
use super::ergebnis::netzsprung;
use super::felder::{Felder, Quellfelder, Teil, Wertfeld, Ziel};
use super::fenster::{Bild, Fenster, Tat};
use super::*;
use crate::app::{bold, txt, RED, WARNUNG};
use eframe::egui::*;

fn feld(ui: &mut Ui, text: &mut String, hinweis: &str, breite: f32) {
    ui.add(
        TextEdit::singleline(text)
            .hint_text(hinweis)
            .desired_width(breite),
    );
}
fn quellenfelder(ui: &mut Ui, q: &mut Quellfelder, letzte: Option<&Quelle>) {
    ui.horizontal_wrapped(|ui| {
        ui.label(txt("Quelle"));
        feld(ui, &mut q.titel, "etwa Datenblatt", 184.);
        feld(ui, &mut q.stand, "Stand", 108.);
        feld(ui, &mut q.fundstelle, "Fundstelle", 92.);
        if let Some(l) = letzte.filter(|_| q.leer()) {
            if ui.button("Letzte Quelle").on_hover_text(l.kurz()).clicked() {
                *q = Quellfelder::von(l);
            }
        }
    });
}
fn wertzeile(ui: &mut Ui, name: &str, einheit: &str, w: &mut Wertfeld, letzte: Option<&Quelle>) {
    ui.horizontal(|ui| {
        ui.label(bold(name, 12.5));
        feld(ui, &mut w.wert, "offen", 76.);
        ui.label(einheit);
    });
    quellenfelder(ui, &mut w.quelle, letzte);
    ui.add_space(4.);
}

/// Fehlermeldung, „Vormerken“ und „Zurücksetzen“ unter jeder Maske.
fn abschluss(ui: &mut Ui, f: &mut Felder, b: &Bild, a: &Auswertung, taten: &mut Vec<Tat>) {
    if let Some(e) = &f.fehler {
        ui.label(txt(e).color(RED));
    }
    let neu = f.geaendert();
    ui.horizontal(|ui| {
        if ui
            .add_enabled(neu, Button::new("Vormerken"))
            .on_hover_text("Prüfen und in die Vorschau legen. Der Plan bleibt unverändert.")
            .on_disabled_hover_text("Noch keine Angabe geändert.")
            .clicked()
        {
            match f.vorgaenge(&b.kennwerte, &a.netz) {
                Ok(v) => taten.push(Tat::Vormerken(v)),
                Err(e) => f.fehler = Some(e),
            }
        }
        if ui.add_enabled(neu, Button::new("Zurücksetzen")).clicked() {
            taten.push(Tat::Zuruecksetzen);
        }
    });
}

pub(super) fn versorgung(
    ui: &mut Ui,
    f: &mut Fenster,
    b: &Bild,
    a: &Auswertung,
    taten: &mut Vec<Tat>,
) {
    let f = &mut f.felder;
    f.laden(&Ziel::Versorgung(a.netz.strang), &b.kennwerte, &a.netz);
    ui.label(txt(match a.ordnung.uebergabe {
        Some(id) => format!("Fließdruck auf Höhe der Übergabe an Punkt {id}."),
        None => "Die Übergabe ist im Leitungsnetz nicht eindeutig.".into(),
    }));
    let letzte = f.letzte.clone();
    let i = &mut f.inhalt;
    wertzeile(ui, "Versorgungsdruck", "kPa", &mut i.druck, letzte.as_ref());
    wertzeile(ui, "Dichte", "kg/m³", &mut i.dichte, letzte.as_ref());
    abschluss(ui, f, b, a, taten);
}

pub(super) fn entnahme(
    ui: &mut Ui,
    f: &mut Fenster,
    b: &Bild,
    a: &Auswertung,
    taten: &mut Vec<Tat>,
) {
    let gewaehlt = f
        .entnahme
        .and_then(|id| a.netz.punkte.get(&id).map(|p| (id, p)))
        .filter(|(_, p)| p.art == Punktart::Entnahme);
    let Some((id, p)) = gewaehlt else {
        ui.label(txt(
            "Eine Entnahmestelle wählen, um Durchfluss und Mindestfließdruck einzugeben.",
        ));
        return;
    };
    ui.separator();
    let f = &mut f.felder;
    f.laden(&Ziel::Entnahme(a.netz.strang, id), &b.kennwerte, &a.netz);
    ui.horizontal_wrapped(|ui| {
        ui.label(bold(format!("Entnahmestelle {id} · {}", p.name), 14.));
        netzsprung(ui, id, taten);
    });
    // Ein Beleg für andere Werte wird genannt, aber nicht übernommen.
    let alt = b
        .kennwerte
        .straenge
        .get(&a.netz.strang)
        .and_then(|s| s.entnahmen.get(&id))
        .and_then(|e| e.durchfluss.as_ref())
        .filter(|d| !d.passt(p));
    if let Some(d) = alt {
        ui.label(
            txt(format!(
                "Die Quelle „{}“ gilt für {} l/h und passt nicht mehr zum Leitungsnetz.",
                d.quelle.kurz(),
                felder::eingabetext(d.menge)
            ))
            .color(WARNUNG),
        );
    }
    let letzte = f.letzte.clone();
    let i = &mut f.inhalt;
    ui.horizontal(|ui| {
        ui.label(bold("Durchfluss", 12.5));
        feld(ui, &mut i.menge.wert, "offen", 76.);
        ui.label("l/h");
        ui.label(bold("Gleichzeitigkeit", 12.5));
        feld(ui, &mut i.gleichzeitigkeit, "0 bis 1", 64.);
    });
    quellenfelder(ui, &mut i.menge.quelle, letzte.as_ref());
    ui.label(txt(
        "Beide Werte stehen auch im Leitungsnetz. Die Quelle gilt für beide.",
    ));
    ui.add_space(4.);
    wertzeile(
        ui,
        "Mindestfließdruck",
        "kPa",
        &mut i.druck,
        letzte.as_ref(),
    );
    if !b.objekte.is_empty() || i.objekt.is_some() {
        ui.horizontal(|ui| {
            ui.label(bold("Sanitärobjekt", 12.5));
            let name = match &i.objekt {
                None => "nicht zugeordnet",
                Some(o) => b
                    .objekte
                    .iter()
                    .find(|(k, _, _)| k == o)
                    .map_or("Objekt entfernt", |(_, n, _)| n.as_str()),
            };
            ComboBox::from_id_salt("trinkwasser.objekt")
                .selected_text(name)
                .width(210.)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut i.objekt, None, "nicht zugeordnet");
                    for (k, n, ix) in &b.objekte {
                        if *ix == p.geschoss {
                            ui.selectable_value(&mut i.objekt, Some(k.clone()), n);
                        }
                    }
                });
        });
    }
    abschluss(ui, f, b, a, taten);
}

pub(super) fn strecke(
    ui: &mut Ui,
    f: &mut Fenster,
    b: &Bild,
    a: &Auswertung,
    taten: &mut Vec<Tat>,
) {
    let gewaehlt = f
        .strecke
        .and_then(|id| a.netz.strecken.get(&id).map(|s| (id, s)));
    let Some((id, s)) = gewaehlt else {
        ui.label(txt(
            "Eine Teilstrecke wählen, um Rohr, Einzelwiderstände und Geräte einzugeben.",
        ));
        return;
    };
    ui.separator();
    let f = &mut f.felder;
    f.laden(&Ziel::Strecke(a.netz.strang, id), &b.kennwerte, &a.netz);
    ui.label(bold(format!("Strecke {id} · {} > {}", s.von, s.nach), 14.));
    let letzte = f.letzte.clone();
    let i = &mut f.inhalt;
    ui.horizontal_wrapped(|ui| {
        ui.label(bold("Rohr", 12.5));
        ComboBox::from_id_salt("trinkwasser.rohrwahl")
            .selected_text(i.rohr.as_deref().unwrap_or("ungeklärt"))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut i.rohr, None, "ungeklärt");
                for (k, r) in &b.kennwerte.rohre {
                    let text = format!("{k} · {}", r.bezeichnung);
                    ui.selectable_value(&mut i.rohr, Some(k.clone()), text);
                }
            });
        ui.label(txt(format!(
            "gezeichnet {} mm",
            felder::eingabetext(s.nennmass)
        )));
        if b.kennwerte.rohre.is_empty() {
            ui.label(txt("Zuerst unter Rohre eine Kennlinie anlegen.").color(WARNUNG));
        }
    });
    teile(
        ui,
        "Einzelwiderstände",
        ["Beiwert ζ", "Anzahl"],
        "Widerstand ergänzen",
        &mut i.widerstaende,
        letzte.as_ref(),
    );
    teile(
        ui,
        "Geräte",
        ["l/h", "kPa"],
        "Gerät ergänzen",
        &mut i.geraete,
        letzte.as_ref(),
    );
    abschluss(ui, f, b, a, taten);
}

/// Liste aus Bezeichnung, zwei Werten und eigener Quelle.
fn teile(
    ui: &mut Ui,
    titel: &str,
    werte: [&str; 2],
    neu: &str,
    liste: &mut Vec<Teil>,
    letzte: Option<&Quelle>,
) {
    ui.add_space(4.);
    ui.label(bold(titel, 12.5));
    let mut weg = None;
    for (n, t) in liste.iter_mut().enumerate() {
        ui.push_id((titel, n), |ui| {
            ui.horizontal_wrapped(|ui| {
                feld(ui, &mut t.bezeichnung, "Bezeichnung", 150.);
                for (w, einheit) in t.werte.iter_mut().zip(werte) {
                    feld(ui, w, "offen", 56.);
                    ui.label(einheit);
                }
                if ui.button("Entfernen").clicked() {
                    weg = Some(n);
                }
            });
            quellenfelder(ui, &mut t.quelle, letzte);
        });
    }
    if let Some(n) = weg {
        liste.remove(n);
    }
    if ui.button(neu).clicked() {
        liste.push(Teil::default());
    }
}

pub(super) fn rohr(ui: &mut Ui, f: &mut Fenster, b: &Bild, a: &Auswertung, taten: &mut Vec<Tat>) {
    ui.separator();
    // Ein inzwischen entferntes Rohr ist keine Auswahl mehr.
    let kennung = f.rohr.clone().filter(|k| b.kennwerte.rohre.contains_key(k));
    let f = &mut f.felder;
    f.laden(&Ziel::Rohr(kennung.clone()), &b.kennwerte, &a.netz);
    let letzte = f.letzte.clone();
    let geaendert = f.geaendert();
    let i = &mut f.inhalt;
    ui.horizontal_wrapped(|ui| match &kennung {
        Some(k) => {
            ui.label(bold(format!("Rohr {k}"), 14.));
            if ui
                .add_enabled(!geaendert, Button::new("Rohr entfernen"))
                .on_hover_text("Nur möglich, solange keine Strecke das Rohr verwendet.")
                .clicked()
            {
                taten.push(Tat::Vormerken(vec![Vorgang::RohrEntfernen {
                    kennung: k.clone(),
                }]));
            }
        }
        None => {
            ui.label(bold("Neues Rohr", 14.));
            feld(ui, &mut i.kennung, "Kennung", 110.);
        }
    });
    ui.horizontal_wrapped(|ui| {
        feld(ui, &mut i.bezeichnung, "Bezeichnung", 210.);
        ui.label(bold("Innen", 12.5));
        feld(ui, &mut i.innen, "offen", 60.);
        ui.label("mm");
    });
    ui.add_space(4.);
    ui.label(bold("Kennlinie", 12.5));
    let mut weg = None;
    Grid::new("trinkwasser.kennlinie")
        .num_columns(3)
        .spacing(vec2(10., 4.))
        .show(ui, |ui| {
            ui.label(txt("Durchfluss l/h"));
            ui.label(txt("Druckverlust Pa/m"));
            ui.end_row();
            for (n, p) in i.linie.iter_mut().enumerate() {
                for t in p.iter_mut() {
                    feld(ui, t, "offen", 92.);
                }
                if ui
                    .button("Entfernen")
                    .on_hover_text("Diesen Punkt der Kennlinie entfernen")
                    .clicked()
                {
                    weg = Some(n);
                }
                ui.end_row();
            }
        });
    if let Some(n) = weg {
        i.linie.remove(n);
    }
    if ui.button("Punkt ergänzen").clicked() {
        i.linie.push(Default::default());
    }
    ui.label(txt(
        "Zwischen den Punkten wird linear interpoliert, außerhalb nie gerechnet.",
    ));
    quellenfelder(ui, &mut i.quelle, letzte.as_ref());
    abschluss(ui, f, b, a, taten);
}
