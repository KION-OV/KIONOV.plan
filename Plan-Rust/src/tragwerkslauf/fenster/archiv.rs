//! Historische Tragwerksläufe aus RECH-01. Das Öffnen eines Belegs ändert
//! weder die aktiven Annahmen noch den Status einer Rechnung.
use super::{falltitel, R, RED, WARNUNG, ZEILE};
use crate::detail::Book;
use crate::rechnung::{Ablage, Lauf, Rechenstand};
use crate::tragwerkslauf::beleg::FACH;
use eframe::egui::*;

impl crate::app::Plan {
    /// Für die native Fensterprobe am frisch erzeugten BIM-20-Wohnhaus.
    /// Derselbe Rechen- und Speicherweg wie bei manueller Bedienung.
    pub(crate) fn tragwerksarchiv_probe(&mut self) -> R<()> {
        let (modell, _) = self.tragbild()?;
        let a = crate::tragwerkslauf::modell::probe(&modell, false);
        self.tragwerkslauf_starten(a, None)?;
        self.tragwerkslauf_abwarten()?;
        self.traglauf_ablegen(true)?;
        self.traglauf_laden()?;
        self.tragwerkslauf_oeffnen();
        self.tragwerkslauf.reiter = super::Reiter::Archiv;
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Inhalt {
    Bilanz,
    Werte,
    Eingaben,
}

pub(super) struct Ansicht {
    projekt: String,
    quelle: Ablage,
    auswahl: Ablage,
    laeufe: R<Vec<Lauf>>,
    index: usize,
    inhalt: Inhalt,
    achse: usize,
    suche: String,
    nur_auswahl: bool,
    treffer: Vec<String>,
}

impl Ansicht {
    fn lesen(b: &Book) -> Self {
        let laeufe = Rechenstand::aus_projekt(b, FACH).map(|s| s.archiv);
        let index = laeufe.as_ref().map_or(0, |v| v.len().saturating_sub(1));
        Self {
            projekt: b.meta.uid.clone(),
            quelle: b.rechenarchiv.clone(),
            auswahl: b.rechenstaende.clone(),
            laeufe,
            index,
            inhalt: Inhalt::Bilanz,
            achse: 2,
            suche: String::new(),
            nur_auswahl: false,
            treffer: Vec::new(),
        }
    }
}

fn titel(i: usize, l: &Lauf) -> String {
    let kurz = l.id.get(..10).unwrap_or(&l.id);
    let kraft = l
        .werte
        .get("G/reaktion/Fz")
        .map_or(String::new(), |(v, u)| {
            format!(" · G · Auflager Fz {:.3} {u}", v).replace('.', ",")
        });
    format!("Lauf {}{kraft} · {kurz}", i + 1)
}

/// Im Archiv zählen die Resultierenden des gespeicherten Laufs. Eine neue
/// Modellrechnung oder die Summe gerundeter Tabellenwerte wäre hier falsch.
fn lastbilanz(ui: &mut Ui, l: &Lauf, faelle: &[String], achse: &mut usize, unten: f32) {
    if faelle.is_empty() {
        ui.label("Dieser Beleg enthält keine Lastbilanz.");
        return;
    }
    let achsen = ["Fx", "Fy", "Fz", "Mx", "My", "Mz"];
    ui.horizontal_wrapped(|ui| {
        for (i, name) in achsen.iter().enumerate() {
            ui.selectable_value(achse, i, *name);
        }
    });
    let name = achsen[*achse];
    let einheit = if *achse < 3 { "kN" } else { "kNm" };
    ui.label(
        super::txt(format!(
            "{name} in {einheit} · {} Lastfälle · globale Achsen · Momente um den Ursprung",
            faelle.len()
        ))
        .color(super::SUB),
    );
    // Die Anfangshöhe des Fensters begrenzt die Tabelle sonst auch auf einem
    // großen Bildschirm. Nur ganze Zeilen vorsehen, den Rest lokal rollen.
    let zeile = 22.;
    let max_zeilen = ((unten - ui.cursor().min.y) / (zeile + 2.)).floor().max(3.);
    let hoch = (zeile + 2.) * max_zeilen.min(faelle.len() as f32 + 1.);
    let gesamt = (ui.available_width() - 15.).max(382.);
    ScrollArea::both()
        .id_salt(("tragwerk.archiv.bilanz", &l.id))
        .max_height(hoch)
        .min_scrolled_height(hoch)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.spacing_mut().interact_size.y = zeile;
            let spalte = ((gesamt - 148.) / 3.).max(82.).floor();
            let zelle = |ui: &mut Ui, text: &str, detail: &str, links: bool, kopf: bool| {
                let breite = if links {
                    gesamt - 24. - 3. * spalte
                } else {
                    spalte
                };
                let lage = if links {
                    Layout::left_to_right(Align::Center)
                } else {
                    Layout::right_to_left(Align::Center)
                };
                ui.allocate_ui_with_layout(vec2(breite, zeile), lage, |ui| {
                    ui.set_min_size(vec2(breite, zeile));
                    let text = if kopf {
                        super::bold(text, 13.).color(super::SUB)
                    } else {
                        RichText::new(text)
                    };
                    ui.add(Label::new(text).truncate()).on_hover_text(detail);
                });
            };
            Grid::new("tragwerk.archiv.summen")
                .striped(true)
                .min_row_height(zeile)
                .spacing([8., 2.])
                .show(ui, |ui| {
                    zelle(ui, "Lastfall", "Lastfall oder Kombination", true, true);
                    zelle(ui, "Last", "Summe der aufgebrachten Lasten", false, true);
                    zelle(ui, "Auflager", "Summe der Auflagerreaktionen", false, true);
                    zelle(
                        ui,
                        "Rest",
                        "Last und Auflager mit Vorzeichen addiert",
                        false,
                        true,
                    );
                    ui.end_row();
                    for fall in faelle {
                        zelle(ui, fall, &falltitel(fall), true, false);
                        let lese = |art: &str| {
                            let (v, u) = l.werte.get(&format!("{fall}/{art}/{name}"))?;
                            (u == einheit).then_some(*v)
                        };
                        let last = lese("last");
                        let lager = lese("reaktion");
                        let rest = last.zip(lager).map(|(a, b)| a + b);
                        for wert in [last, lager, rest] {
                            if let Some(v) = wert {
                                let text = if v != 0. && v.abs() < 0.001 {
                                    format!("{v:.2e}")
                                } else {
                                    format!("{v:.3}")
                                };
                                zelle(
                                    ui,
                                    &text.replace('.', ","),
                                    &format!("{v} {einheit}").replace('.', ","),
                                    false,
                                    false,
                                );
                            } else {
                                zelle(
                                    ui,
                                    "–",
                                    "Wert fehlt oder Einheit stimmt nicht überein",
                                    false,
                                    false,
                                );
                            }
                        }
                        ui.end_row();
                    }
                });
        });
}

pub(super) fn zeigen(
    ui: &mut Ui,
    cache: &mut Option<Ansicht>,
    b: &Book,
    aktuell: Option<&str>,
    bauteil: &str,
    hoehe: f32,
) {
    // Die vielen Knotenwerte nur beim Öffnen oder bei Änderungen einlesen.
    let neu = cache.as_ref().is_none_or(|a| {
        a.projekt != b.meta.uid || a.quelle != b.rechenarchiv || a.auswahl != b.rechenstaende
    });
    if neu {
        *cache = Some(Ansicht::lesen(b));
    }
    let Some(a) = cache else { return };
    let laeufe = match &a.laeufe {
        Ok(v) if v.is_empty() => {
            ui.label("Unter Ergebnis kannst du den ersten Lauf im Projekt speichern.");
            return;
        }
        Ok(v) => v,
        Err(e) => {
            ui.colored_label(RED, e);
            return;
        }
    };
    let vorher = a.index;
    let unten = ui.cursor().min.y + hoehe;
    ComboBox::from_id_salt("tragwerk.archiv.lauf")
        .selected_text(titel(a.index, &laeufe[a.index]))
        .width(ui.available_width())
        .show_ui(ui, |ui| {
            for (i, l) in laeufe.iter().enumerate().rev() {
                ui.selectable_value(&mut a.index, i, titel(i, l));
            }
        });
    let l = &laeufe[a.index];
    if aktuell == Some(l.id.as_str()) {
        ui.label("Der Beleg gehört zum aktuell geladenen Ergebnis.");
    } else {
        ui.colored_label(
            WARNUNG,
            "Historischer Beleg · keine Aussage zum aktuellen Modell.",
        );
    }
    let hinweise = l
        .warnungen
        .iter()
        .filter(|h| h.as_str() != super::HINWEIS && !h.starts_with("Fachwerte in "));
    for hinweis in hinweise.clone().take(2) {
        let kurz = hinweis
            .strip_prefix("Zuordnung nur nach Wanddicke · ")
            .map(|liste| {
                let n = liste.split(", ").count();
                let wort = if n == 1 { "Wand" } else { "Wände" };
                format!("{n} {wort} · Tragfunktion nur aus der Wanddicke abgeleitet")
            });
        ui.add(
            Label::new(RichText::new(kurz.as_deref().unwrap_or(hinweis)).color(WARNUNG)).truncate(),
        )
        .on_hover_text(hinweis);
    }
    let anzahl = hinweise.count();
    let mut details = "Methode, Modellstand und Prüfwerte".to_owned();
    if anzahl > 2 {
        details.push_str(&format!(" · alle {anzahl} Hinweise"));
    }
    CollapsingHeader::new(details)
        .id_salt("tragwerk.archiv.details")
        .show(ui, |ui| {
            ScrollArea::vertical()
                .id_salt("tragwerk.archiv.beleg")
                .max_height(105.)
                .show(ui, |ui| {
                    ui.label(format!(
                        "{} · {} v{}",
                        l.programmversion, l.methode.name, l.methode.version
                    ));
                    ui.label(format!("{} · {}", l.regel.regelwerk, l.regel.stand));
                    if let Some(h) = &l.fachmodell {
                        ui.label(format!("Projekt {} · {}", h.objekt, h.stand));
                    }
                    ui.label(format!("Eingaben · {}", l.eingabe_hash));
                    ui.label(format!("Lauf · {}", l.id));
                    for h in &l.warnungen {
                        ui.small(h);
                    }
                });
        });
    let bisher = a.inhalt;
    let mut filtern = neu || vorher != a.index;
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(&mut a.inhalt, Inhalt::Bilanz, "Lastbilanz");
        ui.selectable_value(&mut a.inhalt, Inhalt::Werte, "Ergebnisse");
        ui.selectable_value(&mut a.inhalt, Inhalt::Eingaben, "Eingaben und Quellen");
        if !bauteil.is_empty() && ui.button("Auswahl suchen").on_hover_text(bauteil).clicked() {
            if a.inhalt == Inhalt::Bilanz {
                a.inhalt = Inhalt::Werte;
            }
            a.suche = bauteil.into();
            a.nur_auswahl = true;
            filtern = true;
        }
        if a.inhalt != Inhalt::Bilanz && !a.suche.is_empty() && ui.button("Alle").clicked() {
            a.suche.clear();
            a.nur_auswahl = false;
            filtern = true;
        }
    });
    filtern |= bisher != a.inhalt;
    if a.inhalt == Inhalt::Bilanz {
        if filtern {
            a.treffer = l
                .werte
                .keys()
                .filter_map(|id| id.strip_suffix("/reaktion/Fz").map(str::to_owned))
                .collect();
        }
        lastbilanz(ui, l, &a.treffer, &mut a.achse, unten);
        return;
    }
    if ui
        .add(
            TextEdit::singleline(&mut a.suche)
                .hint_text("Bauteil, Lastfall oder Größe suchen, z. B. G/reaktion/Fz")
                .desired_width(f32::INFINITY),
        )
        .changed()
    {
        a.nur_auswahl = false;
        filtern = true;
    }
    if filtern {
        let q = a.suche.trim().to_lowercase();
        let passt = |id: &&String| {
            if !a.nur_auswahl {
                return q.is_empty() || id.to_lowercase().contains(&q);
            }
            // Ein Klick auf Wand 1 darf keine Werte von Wand 10 liefern.
            // Bei Versatzarmen kann das Bauteil auch das Anschlussziel sein.
            id.match_indices(&a.suche).any(|(i, s)| {
                let rest = &id[i + s.len()..];
                (i == 0 || id[..i].ends_with('/'))
                    && (rest.is_empty() || rest.starts_with(['/', '#']))
            })
        };
        a.treffer = if a.inhalt == Inhalt::Eingaben {
            l.eingaben.keys().filter(passt).cloned().collect()
        } else {
            l.werte.keys().filter(passt).cloned().collect()
        };
    }
    ui.small(format!(
        "{} Einträge · Für den vollständigen Beleg auf eine Zeile zeigen.",
        a.treffer.len()
    ));
    let hoch = (unten - ui.cursor().min.y).max(ZEILE * 3.).min(820.);
    let mut liste = ScrollArea::vertical()
        .id_salt("tragwerk.archiv.werte")
        .min_scrolled_height(hoch)
        .max_height(hoch)
        .auto_shrink([false, true]);
    if filtern {
        liste = liste.vertical_scroll_offset(0.);
    }
    liste.show_rows(ui, ZEILE, a.treffer.len(), |ui, bereich| {
        for id in &a.treffer[bereich] {
            let (v, u, quelle) = if a.inhalt == Inhalt::Eingaben {
                let w = &l.eingaben[id];
                (
                    w.wert,
                    &w.einheit,
                    format!("\nQuelle · {} · {}", w.herkunft.objekt, w.herkunft.stand),
                )
            } else {
                let (v, u) = &l.werte[id];
                (*v, u, String::new())
            };
            let wert = v.to_string().replace('.', ",");
            let zeile = format!("{wert} {u} · {id}");
            ui.add_sized([ui.available_width(), ZEILE], Label::new(&zeile).truncate())
                .on_hover_text(format!("{zeile}{quelle}"));
        }
    });
}
