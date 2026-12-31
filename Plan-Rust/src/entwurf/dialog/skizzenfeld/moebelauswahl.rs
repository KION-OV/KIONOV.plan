//! Die Auswahl bleibt am Raumnamen gebunden. Eine Umbenennung oder
//! doppelte Bezeichnung erfordert eine neue Zuordnung in der Vorschau.
use super::*;
use std::collections::BTreeMap;

#[derive(Clone, Default, PartialEq)]
pub(super) enum Auswahl {
    #[default]
    Ohne,
    Alle,
    NachRaum(BTreeMap<String, Vec<String>>),
}
impl Auswahl {
    pub(super) fn aktiv(&self) -> bool {
        !matches!(self, Self::Ohne)
    }
    pub(super) fn gezielt(namen: &[String], wunsch: Vec<(String, Vec<String>)>) -> R<Self> {
        let mut auswahl = BTreeMap::new();
        if wunsch.is_empty() {
            return Err("Räume für die Einrichtung auswählen.".into());
        }
        for (raum, teile) in wunsch {
            if raum.trim().is_empty() {
                return Err("Raum für die Einrichtung nennen.".into());
            }
            let mut passend = namen
                .iter()
                .filter(|name| name.to_lowercase() == raum.to_lowercase());
            let name = passend.next().ok_or_else(|| {
                format!(
                    "Welcher Raum ist mit „{}“ gemeint? Name und Nummer aus der Zeichnung angeben.",
                    raum.chars().take(48).collect::<String>()
                )
            })?;
            if passend.next().is_some() || auswahl.contains_key(name) {
                return Err(format!(
                    "„{name}“ mehrfach genannt. Räume einzeln benennen."
                ));
            }
            let teile = teile
                .iter()
                .map(|name| {
                    Plan::skizzenmoebel()
                        .find(|art| art.to_lowercase() == name.trim().to_lowercase())
                        .map(str::to_owned)
                        .ok_or_else(|| {
                            format!(
                                "„{}“ fehlt im Möbelkatalog. Möbel für {raum} wählen.",
                                name.chars().take(46).collect::<String>()
                            )
                        })
                })
                .collect::<R<Vec<_>>>()?;
            auswahl.insert(name.clone(), teile);
        }
        Ok(Self::NachRaum(auswahl))
    }
    pub(super) fn text(&self) -> String {
        match self {
            Self::Ohne => "Keine neue Einrichtung".to_owned(),
            Self::Alle => "Benannte Räume nach Nutzung einrichten".to_owned(),
            Self::NachRaum(l) => l
                .iter()
                .map(|(raum, teile)| {
                    format!(
                        "{raum} · {}",
                        if teile.is_empty() {
                            "nach Nutzung".to_string()
                        } else {
                            teile.join(", ")
                        }
                    )
                })
                .collect::<Vec<_>>()
                .join("\n"),
        }
    }
    pub(super) fn waehlen(&mut self, ui: &mut Ui, s: &Sketch) {
        if s.labels.is_empty() && !self.aktiv() {
            return;
        }
        ui.separator();
        let mut an = self.aktiv();
        if ui
            .checkbox(&mut an, "Einrichtung mit dem Entwurf prüfen")
            .changed()
        {
            *self = if an { Self::Alle } else { Self::Ohne };
        }
        if !an {
            return;
        }
        if s.labels.is_empty() {
            ui.small("Zuerst die Räume aufteilen oder direkt mit „Raum“ benennen.");
            return;
        }
        let namen: Vec<_> = s.labels.iter().map(|(_, n)| n.clone()).collect();
        let mut einzeln = matches!(self, Self::NachRaum(_));
        if ui
            .checkbox(&mut einzeln, "Räume und Möbel selbst wählen")
            .changed()
        {
            *self = if einzeln {
                Self::NachRaum(BTreeMap::new())
            } else {
                Self::Alle
            };
        }
        let Self::NachRaum(gewaehlt) = self else {
            ui.small("Möbel nach Raumnutzung. Vorhandene Einrichtung bleibt erhalten.");
            return;
        };
        let fehlt = gewaehlt
            .keys()
            .filter(|n| !namen.contains(n))
            .cloned()
            .collect::<Vec<_>>();
        for n in fehlt {
            ui.colored_label(RED, format!("Raum „{n}“ fehlt."));
            if ui.button(format!("Eintrag „{n}“ entfernen")).clicked() {
                gewaehlt.remove(&n);
            }
        }
        for (i, name) in namen.iter().enumerate() {
            ui.push_id(("skizze_ausstattung", i), |ui| {
                let mut wahl = gewaehlt.contains_key(name);
                if ui.checkbox(&mut wahl, name.as_str()).changed() {
                    if wahl {
                        gewaehlt.insert(name.clone(), vec![]);
                    } else {
                        gewaehlt.remove(name);
                    }
                }
                if let Some(teile) = gewaehlt.get_mut(name) {
                    ui.indent("auswahl", |ui| {
                        if teile.is_empty() {
                            ui.small("Nach Nutzung einrichten");
                        }
                        let mut weg = None;
                        for (k, teil) in teile.iter().enumerate() {
                            ui.horizontal_wrapped(|ui| {
                                if ui
                                    .small_button("−")
                                    .on_hover_text("Aus der Auswahl nehmen")
                                    .clicked()
                                {
                                    weg = Some(k);
                                }
                                ui.label(teil);
                            });
                        }
                        if let Some(k) = weg {
                            teile.remove(k);
                        }
                        ui.menu_button("Möbel hinzufügen", |ui| {
                            for art in Plan::skizzenmoebel() {
                                if ui.button(art).clicked() {
                                    teile.push(art.to_owned());
                                    ui.close_menu();
                                }
                            }
                        });
                    });
                }
            });
        }
        ui.small("Eine leere Möbelliste verwendet die Raumnutzung. Für mehrere gleiche Stücke den Eintrag wiederholt wählen.");
    }
    pub(super) fn auftrag(&self, s: &Sketch) -> R<Vec<(Pt, Vec<String>)>> {
        let v = s.placement()?;
        if s.labels.is_empty() {
            return Err("Zur Einrichtung die Räume zuerst aufteilen oder einzeln benennen.".into());
        }
        let mut ziel = Vec::new();
        match self {
            Self::Ohne => return Err("Keine Einrichtung ausgewählt.".into()),
            Self::Alle => ziel.extend(s.labels.iter().map(|(ort, _)| (v.world(*ort), vec![]))),
            Self::NachRaum(m) => {
                let namen = s.labels.iter().map(|(_, n)| n.clone()).collect::<Vec<_>>();
                let _ = Self::gezielt(&namen, m.clone().into_iter().collect())?;
                for (ort, n) in &s.labels {
                    if let Some(teile) = m.get(n) {
                        ziel.push((v.world(*ort), teile.clone()));
                    }
                }
            }
        }
        Ok(ziel)
    }
}
