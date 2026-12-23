//! Rechenstand eines Raums im Fenster „Luftmengen“.
use super::fenster::Bild;
use super::*;
use crate::app::txt;
use crate::rechnung::Zustand;
use eframe::egui::*;

/// Eingaben, Zwischenwerte und Kennung des Laufs hinter der Raumbilanz.
pub(super) fn rechenstand(ui: &mut Ui, b: &Bild, key: &str) {
    let Some(schritt) = b.bilanz.raum(key).and_then(|z| z.schritt.as_ref()) else {
        return;
    };
    CollapsingHeader::new("Rechenstand dieses Raums")
        .id_salt("luft-rechenstand")
        .show(ui, |ui| {
            let Some(e) = b.stand.ergebnisse.get(schritt) else {
                return;
            };
            let Some(l) = e.gueltig() else {
                if let Zustand::Fehler { .. } = &e.zustand {
                    ui.label(txt(
                        "Kein gültiges Ergebnis. Der Grund steht bei den Befunden.",
                    ));
                }
                return;
            };
            ui.label(txt(format!(
                "{} v{} · {} {} · {} · Lauf {}",
                l.methode.name,
                l.methode.version,
                l.regel.regelwerk,
                l.regel.stand,
                l.programmversion,
                l.id.chars().take(12).collect::<String>()
            )));
            ui.label(txt("Mengen stehen hier als m³ je Stunde Bezugszeit."));
            Grid::new("luft-eingaben")
                .striped(true)
                .num_columns(3)
                .show(ui, |ui| {
                    for (k, e) in &l.eingaben {
                        ui.label(txt(bezeichnung(k))).on_hover_text(k);
                        ui.label(format!("{} {}", zahl(e.wert), e.einheit));
                        ui.label(txt(&e.herkunft.stand))
                            .on_hover_text(&e.herkunft.objekt);
                        ui.end_row();
                    }
                    for (k, (v, einheit)) in &l.zwischenwerte {
                        ui.label(txt(format!("Zwischenwert {}", bezeichnung(k))))
                            .on_hover_text(k);
                        ui.label(format!("{} {einheit}", saldo(*v)));
                        ui.end_row();
                    }
                });
        });
}

/// Eingabeschlüssel des Rechenstands lesbar machen.
fn bezeichnung(key: &str) -> String {
    let teile: Vec<&str> = key.split(['/', '.', '_']).collect();
    let weg = teile.iter().find_map(|t| {
        t.strip_prefix('w')
            .filter(|n| n.len() >= 5)?
            .parse::<u32>()
            .ok()
    });
    let raum = match key.rsplit('/').next().unwrap_or(key) {
        "bezug" => "Bezugszeit",
        "da" => "Raum im Modell",
        "zu" => "Zuluft",
        "ab" => "Abluft",
        "flaeche" => "Raumfläche",
        "flaeche_zu" => "Raumfläche bei Eingabe der Zuluft",
        "flaeche_ab" => "Raumfläche bei Eingabe der Abluft",
        _ => key,
    };
    match weg {
        None => raum.into(),
        Some(id) if teile.contains(&"passt") => format!("Ü{id} passt zum Modell"),
        Some(id) if teile.contains(&"von") => format!("Ü{id} Anfangsraum"),
        Some(id) if teile.contains(&"nach") => format!("Ü{id} Endraum"),
        Some(id) if teile.contains(&"menge") => format!("Ü{id} belegte Menge"),
        Some(id) if teile.contains(&"hinaus") => format!("Ü{id} aus dem Raum"),
        Some(id) => format!("Ü{id} ermittelte Menge"),
    }
}
