//! LUE-05 · Ansicht „Druckverlust“: alle Stränge im Überblick, die Wege des
//! gewählten Strangs und die Teilstrecken eines Wegs. Der gewählte Weg ist im
//! Grundriss hervorgehoben.
use super::aufbau::{pname, sname};
use super::auftrag::Kanalauftrag;
use super::auswertung::{Auslasszeile, Auswertung};
use super::eingabe::laeufe;
use super::fenster::{befunde, status, zelle, Kanalbild, Kanalfenster, Tat, Wahl};
use super::*;
use crate::app::{bold, txt};
use eframe::egui::*;

pub(super) fn ansicht(
    ui: &mut Ui,
    f: &Kanalfenster,
    b: &Kanalbild,
    w: &Auswertung,
    taten: &mut Vec<Tat>,
) {
    ui.label(bold("Alle Stränge", 13.5));
    straenge(ui, f, b, taten);
    ui.add_space(6.);
    ui.label(bold("Wege ab Gerät", 13.5));
    wege(ui, f, b, w, taten);
    match f.wegziel(w).and_then(|id| w.auslass(id)) {
        Some(a) => {
            ui.add_space(6.);
            teilstrecken(ui, b, w, a, taten);
        }
        None => {
            ui.label(txt(
                "Einen Auslass wählen. Sein Weg erscheint hier und im Grundriss.",
            ));
        }
    }
    befunde(
        ui,
        &w.netz.befunde,
        "Alle Wege sind gerechnet, die Mengenbilanz geht auf.",
        taten,
    );
}

/// Zu- und Abluft bleiben getrennt. Jede Zeile ist ein eigener Strang.
fn straenge(ui: &mut Ui, f: &Kanalfenster, b: &Kanalbild, taten: &mut Vec<Tat>) {
    ScrollArea::horizontal()
        .id_salt("verlust-straenge-rolle")
        .show(ui, |ui| {
            Grid::new("verlust-straenge")
                .striped(true)
                .num_columns(6)
                .spacing([14., 5.])
                .show(ui, |ui| {
                    for t in [
                        "Strang",
                        "Luftart",
                        "Luft m³/h",
                        "Ungünstigster Auslass",
                        "Verlust Pa",
                        "Status",
                    ] {
                        ui.label(txt(t).strong());
                    }
                    ui.end_row();
                    for w in &b.alle {
                        let an = w.strang == f.strang;
                        if ui.selectable_label(an, &w.strang).clicked() {
                            taten.push(Tat::Strang(w.strang.clone()));
                        }
                        ui.label(if w.zuluft { "Zuluft" } else { "Abluft" });
                        zelle(ui, w.netz.menge, None, 1);
                        let ziel = w.netz.punkt.and_then(|p| w.auslass(p));
                        ui.label(ziel.map_or("–", |a| a.name.as_str()));
                        zelle(ui, w.netz.druck, None, 2);
                        let grund = w.netz.befunde.iter().find(|b| b.offen);
                        let offen = w.netz.druck.is_none();
                        status(
                            ui,
                            offen.then(|| grund.map_or("offen", |b| b.text.as_str())),
                        );
                        ui.end_row();
                    }
                });
        });
    // Angaben zu Strängen, die es im Leitungsnetz nicht mehr gibt.
    let k = &b.luft.kanaele;
    let verwaist: std::collections::BTreeSet<&String> = k
        .dichten
        .keys()
        .chain(k.zaehigkeiten.keys())
        .chain(k.anlagen.keys())
        .filter(|s| b.lage.netz(s).is_none())
        .collect();
    for s in verwaist {
        ui.horizontal_wrapped(|ui| {
            ui.label(txt(format!(
                "Der Strang {s} fehlt im Leitungsnetz. Seine Angaben bleiben erhalten, bis sie entfernt werden."
            )));
            if ui.button("Strangangaben entfernen").clicked() {
                taten.push(Tat::Vormerken(Kanalauftrag::StrangLeeren {
                    strang: s.clone(),
                }));
            }
        });
    }
}

fn wege(ui: &mut Ui, f: &Kanalfenster, b: &Kanalbild, w: &Auswertung, taten: &mut Vec<Tat>) {
    if w.auslaesse.is_empty() {
        ui.label(txt("Dieser Strang hat noch keinen Auslass."));
        return;
    }
    ScrollArea::horizontal()
        .id_salt("verlust-wege-rolle")
        .show(ui, |ui| {
            Grid::new("verlust-wege")
                .striped(true)
                .num_columns(8)
                .spacing([14., 5.])
                .show(ui, |ui| {
                    for t in [
                        "Weg zu",
                        "Raum",
                        "Geschoss",
                        "Luft m³/h",
                        "Verlust Pa",
                        "weniger als der ungünstigste Pa",
                        "",
                        "Status",
                    ] {
                        ui.label(txt(t).strong());
                    }
                    ui.end_row();
                    for z in &w.auslaesse {
                        let alt = b.bisher.as_ref().and_then(|b| b.auslass(z.id));
                        let an = f.wegziel(w) == Some(z.id);
                        if ui
                            .selectable_label(an, format!("Weg {} · {}", z.id, z.name))
                            .on_hover_text("Weg im Grundriss zeigen")
                            .clicked()
                        {
                            taten.push(Tat::Waehlen(Wahl::Auslass(z.id)));
                        }
                        ui.label(z.raum.as_deref().unwrap_or("kein Raum"));
                        ui.label(&z.geschoss);
                        zelle(ui, z.menge, alt.map(|a| a.menge), 1);
                        zelle(ui, z.verlust, alt.map(|a| a.verlust), 2);
                        let abstand = w.netz.druck.zip(z.verlust).map(|(g, v)| g - v);
                        zelle(ui, abstand, None, 2);
                        if w.netz.punkt == Some(z.id) {
                            ui.label(bold("ungünstigster", 12.));
                        } else {
                            ui.label("");
                        }
                        status(ui, z.offen.as_deref());
                        ui.end_row();
                    }
                });
        });
}

fn teilstrecken(
    ui: &mut Ui,
    b: &Kanalbild,
    w: &Auswertung,
    a: &Auslasszeile,
    taten: &mut Vec<Tat>,
) {
    ui.label(bold(format!("Weg bis {}", a.name), 13.5));
    ScrollArea::horizontal()
        .id_salt("verlust-strecken-rolle")
        .show(ui, |ui| {
            Grid::new("verlust-strecken")
                .striped(true)
                .num_columns(10)
                .spacing([14., 5.])
                .show(ui, |ui| {
                    for t in [
                        "Strecke",
                        "Länge m",
                        "Luft m³/h",
                        "v m/s",
                        "Re",
                        "λ",
                        "Reibung Pa",
                        "Einzel Pa",
                        "Summe ab Gerät Pa",
                        "Status",
                    ] {
                        ui.label(txt(t).strong());
                    }
                    ui.end_row();
                    let mut summe = Some(0.);
                    for z in a.weg.iter().filter_map(|id| w.strecke(*id)) {
                        if ui
                            .link(format!("{} · Angaben", z.id))
                            .on_hover_text("Angaben dieser Strecke öffnen")
                            .clicked()
                        {
                            taten.push(Tat::Reiter(super::fenster::Reiter::Kanaele));
                            taten.push(Tat::Waehlen(Wahl::Strecke(z.id)));
                        }
                        zelle(ui, Some(z.laenge), None, 2);
                        zelle(ui, z.menge, None, 1);
                        zelle(ui, z.v, None, 2);
                        zelle(ui, z.reynolds, None, 0);
                        zelle(ui, z.lambda, None, 4);
                        zelle(ui, z.reibung, None, 2);
                        zelle(ui, z.einzel, None, 2);
                        // Ab der ersten offenen Strecke bleibt die Summe offen.
                        summe = summe.zip(z.gesamt).map(|(s, dp)| s + dp);
                        zelle(ui, summe, None, 2);
                        status(ui, z.offen.as_deref());
                        ui.end_row();
                    }
                });
        });
    // Mit Bauteil oder Drosselorgan endet der Weg erst dahinter.
    let am_auslass = w.abgleich.zeilen.iter().find(|z| z.id == a.id);
    if let Some(z) = am_auslass.filter(|z| z.bauteil.is_some() || z.bereich.is_some()) {
        ui.label(format!(
            "Dazu am Auslass {} Pa und offenes Drosselorgan {} Pa. Weg insgesamt {} Pa.",
            fest(z.bauteil.unwrap_or(0.), 2),
            fest(z.bereich.map_or(0., |b| b[0]), 2),
            z.weg.map_or_else(|| "offen".to_string(), |v| fest(v, 2))
        ));
    }
    ui.label(txt(
        "Re und λ erscheinen, wenn die Reibung aus der Rauheit folgt.",
    ));
    let mut schritte = vec!["unguenstig".to_string(), format!("weg_{}", pname(a.id))];
    for id in &a.weg {
        for art in ["reibungszahl", "druck"] {
            schritte.push(format!("{art}_{}", sname(*id)));
        }
    }
    for art in ["bauteil", "drossel"] {
        schritte.push(format!("{art}_{}", pname(a.id)));
    }
    laeufe(ui, b, "Zwischenwerte dieses Wegs", &schritte);
}
