//! Eingabefelder im Fenster „Heizlast je Raum“.
use super::*;
use crate::app::{bold, txt, RED, SUB, TEAL, WARNUNG};
use crate::heizlast::bilanz::Raumzeile;
use eframe::egui::*;

pub(super) fn feld(ui: &mut Ui, text: &mut String, hinweis: &str, breite: f32) {
    ui.add(
        TextEdit::singleline(text)
            .hint_text(hinweis)
            .desired_width(breite),
    );
}

pub(in crate::heizlast) fn quelle_editor(ui: &mut Ui, f: &mut Felder) {
    ui.label(bold("Quelle der nächsten Eingaben", 13.));
    ui.horizontal_wrapped(|ui| {
        ui.label("Quelle");
        feld(ui, &mut f.titel, "etwa Projektvorgabe", 210.);
        ui.label("Stand");
        feld(ui, &mut f.stand, "Datum oder Index", 130.);
    });
}

pub(in crate::heizlast) fn projekt_editor(
    ui: &mut Ui,
    f: &mut Felder,
    b: &Bild,
    taten: &mut Vec<Tat>,
) {
    let fehlt = b.heizung.projekt.len() < Groesse::PROJEKT.len();
    CollapsingHeader::new("Werte für das ganze Projekt")
        .id_salt("heizlast-projekt")
        .default_open(fehlt)
        .show(ui, |ui| {
            for (i, g) in Groesse::PROJEKT.into_iter().enumerate() {
                let alt = b.heizung.projekt.get(&g);
                ui.horizontal_wrapped(|ui| {
                    ui.label(g.name());
                    feld(ui, &mut f.projekt[i].text, "offen", 70.);
                    ui.label(g.einheit());
                    if ui.button("Vormerken").clicked() {
                        let a = gebraucht(&f.projekt[i].text, g).and_then(|wert| {
                            Ok(Auftrag::Projektwert {
                                groesse: g,
                                wert,
                                quelle: f.quelle()?,
                            })
                        });
                        f.senden(a, taten);
                    }
                    if alt.is_some() && ui.button("Entfernen").clicked() {
                        f.senden(Ok(Auftrag::ProjektwertEntfernen { groesse: g }), taten);
                    }
                    match alt {
                        Some(k) => ui.label(txt(k.stand())),
                        None => ui.label(txt("offen").color(WARNUNG)),
                    };
                });
            }
            ui.label(txt(
                "Der Übergangswiderstand gilt für Innenwände, deren Baustoffe im Wandaufbau hinterlegt sind.",
            ));
        });
}

pub(in crate::heizlast) fn raum_editor(
    ui: &mut Ui,
    f: &mut Felder,
    b: &Bild,
    key: &str,
    taten: &mut Vec<Tat>,
) {
    let Some(zeile) = b.bilanz.raum(key) else {
        return;
    };
    ui.label(bold(&zeile.name, 14.));
    let Some(zone) = b.modell.zone(key) else {
        verwaist(ui, f, b, key, taten);
        return;
    };
    ui.label(txt(format!(
        "{} m² · lichte Höhe {} m · Volumen {} m³",
        zahl(zone.flaeche, 2),
        zahl(zone.hoehe, 2),
        zahl(zone.volumen, 2)
    )));
    for t in &zeile.offen {
        if zeile.erfasst && !zeile.unbeheizt {
            ui.label(txt(format!("Offen · {t}")).color(WARNUNG));
        }
    }
    for t in &zeile.hinweise {
        ui.label(txt(t));
    }
    angaben(ui, f, b, zeile, taten);
    if !zeile.unbeheizt {
        super::heizflaeche::flaechen_editor(ui, f, b, zeile, taten); // HEI-02
    }
    ui.add_space(6.);
    teile(ui, f, b, zeile);
    bauteil(ui, f, b, taten);
}

fn angaben(ui: &mut Ui, f: &mut Felder, b: &Bild, z: &Raumzeile, taten: &mut Vec<Tat>) {
    ui.horizontal_wrapped(|ui| {
        ui.label("Raumtemperatur");
        feld(ui, &mut f.temperatur.text, "offen", 70.);
        ui.label("°C");
        if ui.button("Temperatur vormerken").clicked() {
            let a = f.temperatur_auftrag(b, &z.key);
            f.senden(a, taten);
        }
        let mut unbeheizt = z.unbeheizt;
        if ui
            .checkbox(&mut unbeheizt, "unbeheizt")
            .on_hover_text(
                "Der Raum erhält keine Heizlast. Seine Temperatur zählt für die Nachbarn.",
            )
            .changed()
        {
            let raum = z.key.clone();
            f.senden(Ok(Auftrag::Beheizung { raum, unbeheizt }), taten);
        }
    });
    if !z.unbeheizt {
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut f.mengen, false, "Luftwechsel");
            ui.selectable_value(&mut f.mengen, true, "Luftmengen aus der Lüftung");
        });
        ui.horizontal_wrapped(|ui| {
            if f.mengen {
                ui.label("Zulufttemperatur");
                feld(ui, &mut f.zulufttemperatur.text, "offen", 70.);
                ui.label("°C");
                ui.label("Undichtheiten");
            } else {
                ui.label("Luftwechsel mit Außenluft");
            }
            feld(ui, &mut f.luftwechsel.text, "offen", 70.);
            ui.label("1/h");
            if ui.button("Luft vormerken").clicked() {
                let a = f.luft_auftrag(b, &z.key);
                f.senden(a, taten);
            }
        });
    }
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut f.alle, "auch für alle Räume ohne eigene Angabe")
            .on_hover_text("Gilt für Raumtemperatur und Luftwechsel.");
        if ui
            .add_enabled(z.erfasst, Button::new("Raum leeren"))
            .clicked()
        {
            let raum = z.key.clone();
            f.senden(Ok(Auftrag::RaumLeeren { raum }), taten);
        }
    });
}

fn teile(ui: &mut Ui, f: &mut Felder, b: &Bild, z: &Raumzeile) {
    ui.label(bold("Wärmeströme nach Bauteil und Luft", 13.));
    let wert = |v: Option<f64>, n: usize| v.map_or_else(|| "–".to_string(), |v| zahl(v, n));
    let mut neu = None;
    ScrollArea::horizontal()
        .id_salt("heizlast-teile-scroll")
        .show(ui, |ui| {
            Grid::new("heizlast-teile")
                .striped(true)
                .num_columns(7)
                .spacing([12., 4.])
                .show(ui, |ui| {
                    for t in [
                        "Bauteil",
                        "Gegenseite",
                        "m²",
                        "U W/(m²K)",
                        "ΔT K",
                        "W",
                        "Quelle",
                    ] {
                        ui.label(txt(t).strong());
                    }
                    ui.end_row();
                    for t in &z.teile {
                        let a = &t.angaben;
                        let an = f.bauteil.as_ref() == Some(&a.key);
                        if ui.selectable_label(an, &a.name).clicked() {
                            neu = Some(a.key.clone());
                        }
                        ui.label(&a.gegenseite).on_hover_text(&a.gegen_herkunft);
                        ui.label(zahl(a.flaeche, 2));
                        ui.label(wert(t.u, 3));
                        ui.label(wert(t.dt, 1));
                        ui.label(bold(wert(t.phi, 1), 12.5));
                        if a.offen.is_empty() {
                            ui.label(txt(&a.u_herkunft));
                        } else {
                            ui.label(txt(a.offen.join(", ")).color(WARNUNG));
                        }
                        ui.end_row();
                    }
                    for l in &z.stroeme {
                        ui.label(&l.name)
                            .on_hover_text(format!("{} m³/h", wert(l.strom, 1)));
                        ui.label(txt("zuströmende Luft"));
                        ui.label("");
                        ui.label("");
                        ui.label(wert(l.dt, 1));
                        ui.label(bold(wert(l.phi, 1), 12.5));
                        ui.label(txt(&l.herkunft));
                        ui.end_row();
                    }
                    for (name, v) in [("Hülle", z.huelle), ("Luft", z.luft), ("Summe", z.summe)] {
                        ui.label(bold(name, 12.5));
                        for _ in 0..4 {
                            ui.label("");
                        }
                        ui.label(bold(wert(v, 1), 12.5).color(TEAL));
                        ui.label("");
                        ui.end_row();
                    }
                });
        });
    if neu.is_some() {
        f.bauteil = neu;
        f.bauteil_laden(&b.heizung, true);
    }
}

fn bauteil(ui: &mut Ui, f: &mut Felder, b: &Bild, taten: &mut Vec<Tat>) {
    let Some(key) = f.bauteil.clone() else {
        ui.label(txt(
            "Ein Bauteil in der Tabelle wählen, um U-Wert oder Gegenseite zu belegen.",
        ));
        return;
    };
    let Some(t) = b.modell.teile(&key).next() else {
        f.bauteil = None;
        return;
    };
    ui.add_space(4.);
    ui.label(bold(t.name(), 13.));
    if ohne_aufbau(t) {
        ui.horizontal_wrapped(|ui| {
            ui.label("U-Wert");
            feld(ui, &mut f.u.text, "offen", 70.);
            ui.label("W/(m²K)");
            if ui.button("U-Wert vormerken").clicked() {
                let a = f.u_auftrag(b, &key);
                f.senden(a, taten);
            }
            ui.checkbox(&mut f.gleiche, "auch für alle offenen Bauteile dieser Art");
        });
    } else {
        ui.label(txt(
            "Der U-Wert folgt aus dem hinterlegten Aufbau. Ändern lässt er sich am Bauteil.",
        ));
    }
    if !matches!(t.nach, Nach::Zone(_)) {
        ui.horizontal_wrapped(|ui| {
            ui.label("Eigene Temperatur der Gegenseite");
            // Für Dachraum und Untergeschosswand gibt es keinen Projektwert.
            let hinweis = match t.nach {
                Nach::Dachraum | Nach::Untergeschoss | Nach::Nachbarhaus => "offen",
                _ => "Projektwert",
            };
            feld(ui, &mut f.gegen.text, hinweis, 90.);
            ui.label("°C");
            if ui
                .button("Gegenseite vormerken")
                .on_hover_text(
                    "Etwa für einen Dachraum, eine Kellerwand oder ein beheiztes Nachbargebäude.",
                )
                .clicked()
            {
                let a = f.gegen_auftrag(b, &key);
                f.senden(a, taten);
            }
            ui.checkbox(
                &mut f.gleiche_seite,
                "auch für alle gleichen Bauteile ohne eigene Gegenseite",
            );
        });
    }
    if b.heizung.bauteile.contains_key(&key) && ui.button("Eingaben am Bauteil entfernen").clicked()
    {
        f.senden(Ok(Auftrag::BauteilLeeren { bauteil: key }), taten);
    }
}

fn verwaist(ui: &mut Ui, f: &mut Felder, b: &Bild, key: &str, taten: &mut Vec<Tat>) {
    ui.label(
        txt("Dieser Raum ist im Modell nicht mehr vorhanden. Seine Eingaben bleiben erhalten, bis sie zugeordnet oder entfernt sind.")
            .color(RED),
    );
    ui.horizontal_wrapped(|ui| {
        let titel = f
            .ersatz
            .as_deref()
            .and_then(|k| b.modell.zone(k))
            .map_or_else(|| "Neuer Raum …".to_string(), |z| z.name.clone());
        ComboBox::from_id_salt("heizlast-ersatz")
            .width(220.)
            .selected_text(titel)
            .show_ui(ui, |ui| {
                for z in &b.modell.zonen {
                    if !b.heizung.raeume.contains_key(&z.key) {
                        ui.selectable_value(&mut f.ersatz, Some(z.key.clone()), &z.name);
                    }
                }
            });
        let ziel = f.ersatz.clone();
        if ui
            .add_enabled(ziel.is_some(), Button::new("Zuordnen"))
            .clicked()
        {
            if let Some(neu) = ziel {
                let alt = key.to_owned();
                f.senden(Ok(Auftrag::RaumZuordnen { alt, neu }), taten);
            }
        }
        if ui.button("Eingaben entfernen").clicked() {
            f.senden(Ok(Auftrag::RaumLeeren { raum: key.into() }), taten);
        }
    });
    ui.label(txt("Bauteile sind davon nicht betroffen.").color(SUB));
}
