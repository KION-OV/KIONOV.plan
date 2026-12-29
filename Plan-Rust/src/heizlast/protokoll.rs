//! Rechenstand eines Raums im Fenster „Heizlast je Raum“.
use super::fenster::Bild;
use super::*;
use crate::app::txt;
use eframe::egui::*;

/// Eingaben, Zwischenwerte und Kennung der Läufe hinter der Raumbilanz.
pub(super) fn rechenstand(ui: &mut Ui, b: &Bild, key: &str) {
    let Some(z) = b.bilanz.raum(key).filter(|z| z.erfasst && !z.unbeheizt) else {
        return;
    };
    // Kurznamen des Rechenstands durch die Bauteilnamen ersetzen.
    let klar = |t: &str| {
        z.teile.iter().fold(t.to_string(), |text, t| {
            text.replace(&t.angaben.kurz, &t.angaben.name)
        })
    };
    CollapsingHeader::new("Rechenstand dieses Raums")
        .id_salt("heizlast-rechenstand")
        .show(ui, |ui| {
            let mut schritte = [("Hülle", "huelle"), ("Luft", "luft"), ("Summe", "raum")]
                .map(|(titel, s)| (titel, format!("{s}_{}", z.kurz)))
                .to_vec();
            // HEI-02
            if let Some(d) = &z.deckung {
                schritte.extend(d.flaechen.iter().map(|f| (f.name.as_str(), f.schritt.clone())));
                schritte.push(("Deckung", format!("deckung_{}", z.kurz)));
            }
            for (titel, name) in &schritte {
                let Some(l) = b.stand.ergebnisse.get(name).and_then(|e| e.gueltig()) else {
                    ui.label(txt(format!("{titel} · kein gültiges Ergebnis")));
                    continue;
                };
                ui.label(txt(format!(
                    "{titel} · {} v{} · {} {} · {} · Lauf {}",
                    l.methode.name,
                    l.methode.version,
                    l.regel.regelwerk,
                    l.regel.stand,
                    l.programmversion,
                    l.id.chars().take(12).collect::<String>()
                )));
                ScrollArea::horizontal()
                    .id_salt(("heizlast-lauf", name))
                    .show(ui, |ui| {
                        Grid::new(("heizlast-lauf-tabelle", name))
                            .striped(true)
                            .num_columns(3)
                            .show(ui, |ui| {
                                for (k, e) in &l.eingaben {
                                    ui.label(txt(klar(ohne_raum(k)))).on_hover_text(k);
                                    ui.label(format!("{} {}", zahl(e.wert, 4), e.einheit));
                                    ui.label(txt(&e.herkunft.stand))
                                        .on_hover_text(&e.herkunft.objekt);
                                    ui.end_row();
                                }
                                for (k, (v, einheit)) in &l.zwischenwerte {
                                    ui.label(txt(format!("Zwischenwert {}", klar(k))));
                                    ui.label(format!("{} {einheit}", zahl(*v, 4)));
                                    ui.end_row();
                                }
                            });
                    });
            }
        });
}

/// Der Raum steht schon in der Überschrift.
fn ohne_raum(key: &str) -> &str {
    key.split_once('/')
        .filter(|(raum, _)| raum.starts_with('r'))
        .map_or(key, |(_, rest)| rest)
}
