//! LUE-07 · Ansicht „Abgleich“: nötige Drosselung und Restabweichung je
//! Auslass, dazu die Eingabe von Auslassbauteil und Drosselorgan.
use super::aufbau::pname;
use super::auftrag::Kanalauftrag;
use super::auswertung::Auswertung;
use super::eingabe::{feld, laeufe, oder_leer, pflicht, zahl_lesen, Felder};
use super::fenster::{befunde, status, zelle, Kanalbild, Kanalfenster, Tat, Wahl};
use super::*;
use crate::app::{bold, txt, RED};
use eframe::egui::*;

impl Felder {
    /// Gespeicherte Angaben eines Auslasses in die Felder legen.
    pub(super) fn auslassteile_laden(&mut self, t: Option<&Auslassteil>) {
        let b = t.and_then(|t| t.bauteil.as_ref());
        self.bauteil = b.map_or_else(Default::default, |b| {
            [b.name.clone(), glatt(b.druck), glatt(b.menge)]
        });
        let d = t.and_then(|t| t.drossel.as_ref());
        self.drossel = d.map_or_else(Default::default, |d| {
            [
                d.name.clone(),
                glatt(d.offen),
                glatt(d.voll),
                glatt(d.menge),
                oder_leer(d.gewaehlt),
            ]
        });
    }
    pub(super) fn auslassverlust(&self, punkt: u32) -> R<Kanalauftrag> {
        let [name, druck, menge] = &self.bauteil;
        Ok(Kanalauftrag::Auslassverlust {
            punkt,
            name: name.trim().into(),
            druck: pflicht(druck, "Druckverlust")?,
            menge: pflicht(menge, "Luftmenge zum Druckverlust")?,
            quelle: self.quelle()?,
        })
    }
    pub(super) fn drosselorgan(&self, punkt: u32) -> R<Kanalauftrag> {
        let [name, offen, voll, menge, gewaehlt] = &self.drossel;
        Ok(Kanalauftrag::Drossel {
            punkt,
            name: name.trim().into(),
            offen: pflicht(offen, "Druckverlust offen")?,
            voll: pflicht(voll, "Druckverlust geschlossen")?,
            menge: pflicht(menge, "Luftmenge zum Drosselorgan")?,
            gewaehlt: zahl_lesen(gewaehlt, "Einstellung")?,
            quelle: self.quelle()?,
        })
    }
}

pub(super) fn ansicht(
    ui: &mut Ui,
    f: &mut Kanalfenster,
    b: &Kanalbild,
    w: &Auswertung,
    taten: &mut Vec<Tat>,
) {
    toleranz(ui, &mut f.felder, b, &w.strang, taten);
    ui.add_space(6.);
    ui.label(bold("Drosselung je Auslass", 13.5));
    tabelle(ui, f, b, w, taten);
    let bewertet: Vec<bool> = w
        .abgleich
        .zeilen
        .iter()
        .filter_map(|z| z.abgleichbar)
        .collect();
    if !bewertet.is_empty() {
        let gut = bewertet.iter().filter(|g| **g).count();
        ui.label(txt(format!(
            "{gut} von {} Auslässen mit Luft sind abgleichbar.",
            bewertet.len()
        )));
    }
    befunde(
        ui,
        &w.abgleich.befunde,
        "Alle Auslässe sind abgleichbar und halten die zulässige Abweichung ein.",
        taten,
    );
    ui.separator();
    if let Some(Wahl::Auslass(id)) = f.wahl {
        editor(ui, &mut f.felder, b, id, taten);
    } else {
        ui.label(txt(
            "Einen Auslass wählen, um Druckverlust und Drosselorgan einzugeben.",
        ));
        if let Some(e) = &f.felder.fehler {
            ui.label(txt(e).color(RED));
        }
    }
    let mut schritte = vec!["unguenstig".to_string()];
    let ziel = f.wegziel(w);
    for z in w.abgleich.zeilen.iter().filter(|z| Some(z.id) == ziel) {
        for art in ["bauteil", "drossel", "weg", "abgleich"] {
            schritte.push(format!("{art}_{}", pname(z.id)));
        }
    }
    laeufe(ui, b, "Zwischenwerte zum Abgleich", &schritte);
}

fn toleranz(ui: &mut Ui, f: &mut Felder, b: &Kanalbild, strang: &str, taten: &mut Vec<Tat>) {
    let da = b
        .luft
        .kanaele
        .anlagen
        .get(strang)
        .and_then(|a| a.toleranz.as_ref());
    ui.horizontal_wrapped(|ui| {
        ui.label("Zulässige Abweichung Pa");
        feld(ui, &mut f.toleranz, "Abweichung", 90.);
        if ui.button("Abweichung vormerken").clicked() {
            let a = pflicht(&f.toleranz, "Zulässige Abweichung").and_then(|v| {
                Ok(Kanalauftrag::Abweichung {
                    strang: strang.into(),
                    wert: Some(v),
                    quelle: f.quelle()?,
                })
            });
            f.senden(a, taten);
        }
        if ui
            .add_enabled(da.is_some(), Button::new("Abweichung entfernen"))
            .clicked()
        {
            let a = Kanalauftrag::Abweichung {
                strang: strang.into(),
                wert: None,
                quelle: None,
            };
            f.senden(Ok(a), taten);
        }
        ui.label(txt(
            da.map_or_else(|| "keine Angabe".into(), |a| a.beleg.stand())
        ));
    });
}

fn tabelle(ui: &mut Ui, f: &Kanalfenster, b: &Kanalbild, w: &Auswertung, taten: &mut Vec<Tat>) {
    if w.abgleich.zeilen.is_empty() {
        ui.label(txt("Dieser Strang hat noch keinen Auslass."));
        return;
    }
    ScrollArea::horizontal()
        .id_salt("abgleich-rolle")
        .show(ui, |ui| {
            Grid::new("abgleich-tabelle")
                .striped(true)
                .num_columns(9)
                .spacing([14., 5.])
                .show(ui, |ui| {
                    for t in [
                        "Auslass",
                        "Luft m³/h",
                        "Auslassverlust Pa",
                        "Weg Pa",
                        "Drosselung nötig Pa",
                        "Bereich Pa",
                        "eingestellt Pa",
                        "Restabweichung Pa",
                        "Status",
                    ] {
                        ui.label(txt(t).strong());
                    }
                    ui.end_row();
                    for z in &w.abgleich.zeilen {
                        let alt = b
                            .bisher
                            .as_ref()
                            .and_then(|b| b.abgleich.zeilen.iter().find(|a| a.id == z.id));
                        let an = f.wegziel(w) == Some(z.id);
                        if ui
                            .selectable_label(an, format!("Auslass {} · {}", z.id, z.name))
                            .on_hover_text("Weg im Grundriss zeigen und Angaben öffnen")
                            .clicked()
                        {
                            taten.push(Tat::Waehlen(Wahl::Auslass(z.id)));
                        }
                        zelle(ui, z.menge, alt.map(|a| a.menge), 1);
                        zelle(ui, z.bauteil, alt.map(|a| a.bauteil), 2);
                        zelle(ui, z.weg, alt.map(|a| a.weg), 2);
                        zelle(ui, z.noetig, alt.map(|a| a.noetig), 2);
                        ui.label(z.bereich.map_or_else(
                            || "–".to_string(),
                            |[a, e]| format!("{} bis {}", fest(a, 2), fest(e, 2)),
                        ));
                        zelle(ui, z.eingestellt, alt.map(|a| a.eingestellt), 2);
                        zelle(ui, z.rest, alt.map(|a| a.rest), 2);
                        status(ui, z.offen.as_deref());
                        ui.end_row();
                    }
                });
        });
}

fn editor(ui: &mut Ui, f: &mut Felder, b: &Kanalbild, id: u32, taten: &mut Vec<Tat>) {
    let k = &b.luft.kanaele;
    f.auslass_laden(id, k);
    let punkt = b.lage.auslass(id);
    let t = k.auslassteile.get(&id);
    ui.label(bold(
        punkt.map_or_else(|| format!("Auslass {id} fehlt"), |p| p.name.clone()),
        14.,
    ));
    ui.label(txt(
        "Druckverluste aus dem Datenblatt mit der Luftmenge, für die sie gelten. Bei anderer Luftmenge rechnet das Programm mit ihrem Quadrat um. Quelle und Stand stehen oben.",
    ));
    let eigen = t.and_then(|t| t.bauteil.as_ref());
    ui.horizontal_wrapped(|ui| {
        ui.label("Auslass");
        feld(ui, &mut f.bauteil[0], "Bauteil", 160.);
        feld(ui, &mut f.bauteil[1], "Druckverlust Pa", 110.);
        ui.label("bei");
        feld(ui, &mut f.bauteil[2], "Luft m³/h", 90.);
        if ui
            .add_enabled(punkt.is_some(), Button::new("Auslassverlust vormerken"))
            .clicked()
        {
            let a = f.auslassverlust(id);
            f.senden(a, taten);
        }
        if ui
            .add_enabled(eigen.is_some(), Button::new("Auslassverlust entfernen"))
            .clicked()
        {
            f.senden(
                Ok(Kanalauftrag::AuslassverlustEntfernen { punkt: id }),
                taten,
            );
        }
        ui.label(txt(
            eigen.map_or_else(|| "keine Angabe".into(), |a| a.beleg.stand())
        ));
    });
    let eigen = t.and_then(|t| t.drossel.as_ref());
    ui.horizontal_wrapped(|ui| {
        ui.label("Drosselung");
        feld(ui, &mut f.drossel[0], "Drosselorgan", 160.);
        feld(ui, &mut f.drossel[1], "offen Pa", 80.);
        feld(ui, &mut f.drossel[2], "geschlossen Pa", 110.);
        ui.label("bei");
        feld(ui, &mut f.drossel[3], "bei m³/h", 80.);
        feld(ui, &mut f.drossel[4], "gewählt Pa, sonst beste", 160.);
        if ui
            .add_enabled(punkt.is_some(), Button::new("Drosselorgan vormerken"))
            .clicked()
        {
            let a = f.drosselorgan(id);
            f.senden(a, taten);
        }
        if ui
            .add_enabled(eigen.is_some(), Button::new("Drosselorgan entfernen"))
            .clicked()
        {
            f.senden(Ok(Kanalauftrag::DrosselEntfernen { punkt: id }), taten);
        }
        ui.label(txt(
            eigen.map_or_else(|| "keine Angabe".into(), |a| a.beleg.stand())
        ));
    });
    if let Some(e) = &f.fehler {
        ui.label(txt(e).color(RED));
    }
}
