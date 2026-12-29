//! DET-06 · Entscheidung je Gruppe im Fenster „Fensterdetails“, Bereich
//! Prüfung. Übernommen wird erst mit „Auswahl übernehmen“.
use super::{lagen, namen, passende_auswahl, Gruppe, Gruppenlage, Vorschlag, Wahl, QUELLE_ZEICHEN};
use crate::{
    anschlussdetail::fenster::merke,
    app::{bold, txt, Plan, RED, SUB, TEAL, WARNUNG},
    detail::{Book, Cut},
};
use eframe::egui::*;
use std::collections::BTreeSet;

/// Wo die Person eine Gruppe im Bauteil korrigiert.
pub(crate) enum Bearbeiten {
    /// Maße im Detailstudio, am passenden Schnitt.
    Masse(u32, Cut),
    /// Angaben im Fenster „Anschluss ausarbeiten“.
    Angaben(u32),
}

/// Änderungen einer Gruppe über alle Fenster, je Merkmal eine Zeile.
fn werte(serie: &[Vorschlag], g: Gruppe, book: &Book) -> Vec<String> {
    let mut out: Vec<(String, [BTreeSet<String>; 2])> = Vec::new();
    for [name, alt, neu] in serie.iter().flat_map(|v| v.zeilen(g, book)) {
        let i = out.iter().position(|(n, _)| *n == name).unwrap_or_else(|| {
            out.push((name, Default::default()));
            out.len() - 1
        });
        out[i].1[0].insert(alt);
        out[i].1[1].insert(neu);
    }
    let text = |s: &BTreeSet<String>| {
        let mut t = s.iter().take(3).cloned().collect::<Vec<_>>().join(" / ");
        if s.len() > 3 {
            t.push_str(" / …");
        }
        t
    };
    out.iter().map(|(n, [a, b])| format!("{n} {} → {}", text(a), text(b))).collect()
}

fn hinweis(l: &Gruppenlage) -> Option<(String, Color32)> {
    if l.ueberholt {
        return Some(("Nach der Entscheidung geändert. Bitte neu prüfen.".into(), WARNUNG));
    }
    let (_, warum) = l.haengt.as_ref()?;
    match l.wahl {
        Wahl::Uebernehmen => Some((warum.clone(), RED)),
        Wahl::Offen => Some((warum.clone(), SUB)),
        Wahl::Zurueckweisen => None,
    }
}

impl Plan {
    /// Höhe des Bereichs, damit die Liste der Fenster darüber Platz behält.
    pub(crate) fn seriengruppen_hoehe(&self, bild: f32) -> f32 {
        let c = &self.campaign;
        let n = lagen(&c.gruppen.entscheide, &c.gruppen.vorschlaege(&self.ng.drafts, &c.chosen)).len();
        if n == 0 {
            0.
        } else {
            (n as f32 * 56. + 72.).min(bild * 0.36)
        }
    }

    pub(crate) fn seriengruppen(&mut self, ui: &mut Ui, hoehe: f32) -> Option<Bearbeiten> {
        let c = &self.campaign;
        let serie = c.gruppen.vorschlaege(&self.ng.drafts, &c.chosen);
        let lagen = lagen(&c.gruppen.entscheide, &serie);
        let erstes = serie.first().map(Vorschlag::id)?;
        if lagen.is_empty() {
            return None;
        }
        let texte: Vec<Vec<String>> = lagen.iter().map(|l| werte(&serie, l.gruppe, &self.book)).collect();
        drop(serie);
        let gezeigt = c.expanded;
        let (mut bearbeiten, mut entscheidung, mut anpassen) = (None, None, false);
        let gruppen = &mut self.campaign.gruppen;
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(bold("Gruppen der Serie", 14.));
            ui.label(txt("Jede Gruppe gilt für alle markierten Fenster."));
            if lagen.iter().all(|l| l.gruppe != Gruppe::Abdichtung) {
                let teil = gezeigt.filter(|id| self.ng.drafts.contains_key(id)).unwrap_or(erstes);
                let knopf = ui.button("Abdichtung ergänzen").on_hover_text(format!("Bänder und Dämmung für F-{teil:02} vorschlagen"));
                if merke(knopf, "Abdichtung ergänzen").clicked() {
                    bearbeiten = Some(Bearbeiten::Angaben(teil));
                }
            }
        });
        ScrollArea::vertical().id_salt("seriengruppen").max_height((hoehe - 72.).max(60.)).show(ui, |ui| {
            for (l, werte) in lagen.iter().zip(&texte) {
                let (g, titel) = (l.gruppe, l.gruppe.titel());
                ui.horizontal(|ui| {
                    ui.label(bold(titel, 13.).color(TEAL));
                    ui.label(txt(format!("{} Fenster", l.fenster.len())).color(SUB));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        for (wahl, text) in [(Wahl::Zurueckweisen, "Zurückweisen"), (Wahl::Uebernehmen, "Übernehmen")] {
                            let r = ui.selectable_label(l.wahl == wahl, text);
                            if merke(r, &format!("{titel} {text}")).clicked() {
                                entscheidung = Some((l, if l.wahl == wahl { Wahl::Offen } else { wahl }));
                            }
                        }
                        let r = ui.button("Im Bauteil ändern").on_hover_text("Vorschlag im Bauteil korrigieren");
                        if merke(r, &format!("{titel} ändern")).clicked() {
                            let teil = gezeigt.filter(|id| l.fenster.contains(id)).or(l.fenster.first().copied());
                            bearbeiten = teil.map(|id| match g {
                                Gruppe::Lage | Gruppe::Daemmanschluss => Bearbeiten::Masse(id, Cut::Jamb),
                                Gruppe::Fensterbank => Bearbeiten::Masse(id, Cut::Sill),
                                Gruppe::Abdichtung => Bearbeiten::Angaben(id),
                            });
                        }
                        let kurz = Label::new(txt(werte.join(", "))).truncate();
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            ui.add(kurz).on_hover_text(werte.join("\n"));
                        });
                    });
                });
                let e = gruppen.entscheide.entry(g).or_default();
                match l.wahl {
                    Wahl::Uebernehmen => {
                        ui.horizontal(|ui| {
                            ui.label(txt("Quelle"));
                            let feld = TextEdit::singleline(&mut e.quelle)
                                .char_limit(QUELLE_ZEICHEN)
                                .desired_width(420.)
                                .hint_text("Dokument, Abschnitt, Stand");
                            merke(ui.add(feld), &format!("{titel} Quelle"));
                        });
                    }
                    Wahl::Zurueckweisen => {
                        ui.horizontal(|ui| {
                            ui.label(txt("Grund"));
                            let feld = TextEdit::singleline(&mut e.grund).char_limit(200).desired_width(420.);
                            merke(ui.add(feld.hint_text("freiwillig")), &format!("{titel} Grund"));
                        });
                    }
                    Wahl::Offen => {}
                }
                if let Some((text, farbe)) = hinweis(l) {
                    ui.label(txt(text).color(farbe));
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label(txt("Geprüft von"));
            let feld = TextEdit::singleline(&mut gruppen.name).char_limit(80).desired_width(180.);
            merke(ui.add(feld.hint_text("Name")), "Geprüft von");
            if lagen.iter().any(|l| l.wahl == Wahl::Uebernehmen && l.haengt.is_some()) {
                let gut = passende_auswahl(&lagen);
                let text = if gut.is_empty() {
                    "Abhängige Gruppen offen lassen".to_owned()
                } else {
                    format!("Passende Auswahl: {}", namen(&gut))
                };
                if merke(ui.button(text), "Passende Auswahl").clicked() {
                    anpassen = true;
                }
            }
        });
        if let Some((l, wahl)) = entscheidung {
            gruppen.entscheiden(l, wahl);
        }
        if anpassen {
            gruppen.anpassen(&lagen);
        }
        if entscheidung.is_some() || anpassen {
            self.campaign.message.clear();
        }
        bearbeiten
    }
}
