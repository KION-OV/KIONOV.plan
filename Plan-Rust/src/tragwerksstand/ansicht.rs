//! STR-13 · Stand, Freigaben, Annahmen und Import als Fläche. Den Platz im
//! Fenster vergibt der Arbeitsbereich Tragwerk aus STR-12.
use super::*;
use crate::app::{bold, txt, GUT, RED, WARNUNG};
use ::tragwerk::sicherung::Lage;
use eframe::egui::*;

enum Formular {
    Freigeben(String, Pruefvermerk),
    Widerrufen(usize, Widerruf),
}
/// Zustand der Fläche. Beim Wechsel des Projekts zurücksetzen.
#[derive(Default)]
pub(crate) struct Ansicht {
    modell: Modellpruefung,
    formular: Option<Formular>,
    einlesen: Option<Einlesen>,
    system_ersetzen: bool,
    meldung: Option<(String, bool)>,
}
fn feld(ui: &mut Ui, name: &str, wert: &mut String, hinweis: &str) {
    let l = ui.label(txt(name));
    ui.add(
        TextEdit::singleline(wert)
            .desired_width(320.)
            .hint_text(hinweis),
    )
    .labelled_by(l.id);
    ui.end_row();
}
impl Ansicht {
    pub(crate) fn mit_lauf(v: Einlesen) -> Self {
        Self {
            einlesen: Some(v),
            ..Default::default()
        }
    }
    /// Zeigt die Vorschau eines gewählten Entwurfs. Übernommen ist er noch nicht.
    pub fn datei(&mut self, p: &Plan, datei: &[u8]) {
        match p.tragwerk_entwurf_lesen(datei, &AtomicBool::new(false)) {
            Ok(v) => (self.einlesen, self.meldung) = (Some(v), None),
            Err(e) => (self.einlesen, self.meldung) = (None, Some((e, true))),
        }
    }
    fn melden(&mut self, r: R<()>, ok: &str) {
        self.meldung = Some(match r {
            Ok(()) => (ok.into(), false),
            Err(e) => (e, true),
        });
    }
    pub fn zeigen(&mut self, ui: &mut Ui, p: &mut Plan) {
        if let Some((t, fehler)) = &self.meldung {
            ui.colored_label(if *fehler { RED } else { GUT }, t);
        }
        if self.einlesen.is_some() {
            return self.vorschau(ui, p);
        }
        if self.formular.is_some() {
            return self.eingabe(ui, p);
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(bold("Tragwerksstand", 17.));
            if p.book
                .tragannahmen
                .as_ref()
                .is_some_and(|a| a.ergebnis.is_some())
                && ui
                    .button("Gesamtmodell prüfen …")
                    .on_hover_text(
                        "Den gespeicherten Gebäudelauf als bearbeitbares System vorbereiten.",
                    )
                    .clicked()
            {
                match p.tragwerk_lauf_vorschau() {
                    Ok(v) => *self = Self::mit_lauf(v),
                    Err(e) => self.meldung = Some((e, true)),
                }
            }
            if ui.button("Entwurf einlesen …").clicked() {
                let wahl = rfd::FileDialog::new()
                    .add_filter("Entwurf aus STRUCT, REBAR oder TIMBER", &["json"])
                    .pick_file();
                if let Some(pfad) = wahl {
                    match std::fs::read(&pfad) {
                        Ok(b) => self.datei(p, &b),
                        Err(e) => self.meldung = Some((e.to_string(), true)),
                    }
                }
            }
        });
        let modell = self.modell.wert(&p.doc, &p.book).map(str::to_owned);
        let t = &p.book.tragwerksstand;
        match &t.stand {
            None => {
                ui.label("Im Projekt liegt noch kein Tragwerksstand.");
            }
            Some(s) => {
                let aktuell = modell.as_deref() == Ok(s.modell.as_str());
                ui.label(format!("Fassung {} · {}", s.nummer, s.revision));
                if let Some(q) = &s.umfang.aus_plan_lauf {
                    ui.label(format!(
                        "Grundlage · Gebäudelauf {}",
                        q.id.get(..10).unwrap_or(&q.id)
                    ))
                    .on_hover_text(&q.id);
                }
                if !aktuell {
                    ui.colored_label(
                        WARNUNG,
                        modell.as_ref().err().map(String::as_str).unwrap_or(
                            "Das Modell hat sich geändert. Die Nachweise sind veraltet.",
                        ),
                    );
                }
                for f in &s.faecher {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(bold(&f.titel, 15.));
                        let frei = t.gueltige(&f.kennung, modell.as_deref().map_err(Clone::clone));
                        if let Some(v) = frei {
                            ui.colored_label(
                                GUT,
                                format!("Freigegeben · {} · {}", v.person, v.datum),
                            );
                            return;
                        }
                        ui.label("Nicht freigegeben");
                        let grund = match f.offen.first() {
                            _ if !aktuell => Some("Zuerst mit dem Modell abgleichen."),
                            Some(g) => Some(g.as_str()),
                            None => None,
                        };
                        let b = ui.add_enabled(grund.is_none(), Button::new("Freigeben …"));
                        if b.on_disabled_hover_text(grund.unwrap_or_default())
                            .clicked()
                        {
                            self.formular = Some(Formular::Freigeben(
                                f.kennung.clone(),
                                Pruefvermerk {
                                    datum: crate::ausgabe::calendar(),
                                    ..Default::default()
                                },
                            ));
                        }
                    });
                    ui.label(txt(format!(
                        "{} · {} Bauteile",
                        f.bereiche.join(", "),
                        f.bauteile
                    )));
                }
            }
        }
        if !t.annahmen.is_empty() {
            ui.separator();
            ui.label(bold("Eingaben des KI-Agenten", 15.));
            ui.label(txt(
                "Von einer Person übernommen. Weder gerechnet noch freigegeben.",
            ));
            for a in annahmen(&p.doc, &p.book) {
                ui.horizontal_wrapped(|ui| {
                    ui.label(&a.bauteil);
                    ui.label(txt(format!("{} · {}", a.wert, a.herkunft)));
                    if !a.gilt {
                        ui.colored_label(WARNUNG, "Bauteil geändert, bitte prüfen");
                    }
                });
            }
        }
        if t.freigaben().is_empty() {
            return;
        }
        ui.separator();
        ui.label(bold("Verlauf der Freigaben", 15.));
        for (i, f) in t.freigaben().iter().enumerate().rev() {
            ui.horizontal_wrapped(|ui| {
                ui.label(format!(
                    "{} · {} · {} · Fassung {}",
                    f.titel, f.person, f.datum, f.fassung
                ));
                match t.geltung(f, modell.as_deref().map_err(Clone::clone)) {
                    Geltung::Gueltig => {
                        ui.colored_label(GUT, "Gültig");
                    }
                    Geltung::Veraltet(g) => {
                        ui.colored_label(WARNUNG, format!("Gilt nicht mehr · {g}"));
                    }
                    Geltung::Widerrufen => {
                        let w = f.widerruf.as_ref();
                        let w = w.map(|w| format!("{} · {} · {}", w.person, w.datum, w.grund));
                        ui.label(format!("Zurückgezogen · {}", w.unwrap_or_default()));
                        return;
                    }
                }
                if ui.button("Zurückziehen …").clicked() {
                    self.formular = Some(Formular::Widerrufen(
                        i,
                        Widerruf {
                            datum: crate::ausgabe::calendar(),
                            ..Default::default()
                        },
                    ));
                }
            });
            ui.label(txt(&f.umfang));
        }
    }
    fn eingabe(&mut self, ui: &mut Ui, p: &mut Plan) {
        let Some(mut form) = self.formular.take() else {
            return;
        };
        let freigabe = matches!(form, Formular::Freigeben(..));
        ui.label(bold(
            if freigabe {
                "Fach freigeben"
            } else {
                "Freigabe zurückziehen"
            },
            17.,
        ));
        Grid::new("tragwerk-freigabe")
            .num_columns(2)
            .spacing(vec2(16., 8.))
            .show(ui, |ui| {
                let (person, datum, text, name) = match &mut form {
                    Formular::Freigeben(_, v) => {
                        (&mut v.person, &mut v.datum, &mut v.umfang, "Geprüft wurde")
                    }
                    Formular::Widerrufen(_, w) => {
                        (&mut w.person, &mut w.datum, &mut w.grund, "Grund")
                    }
                };
                feld(ui, "Name", person, "Prüfende Person");
                feld(ui, "Datum", datum, "JJJJ-MM-TT");
                feld(ui, name, text, "");
            });
        ui.horizontal(|ui| {
            let b = ui.button(if freigabe {
                "Freigeben"
            } else {
                "Zurückziehen"
            });
            if let Some(klick) = Bestaetigung::klick(&b) {
                let r = match &form {
                    Formular::Freigeben(f, v) => p.tragwerk_freigeben(f, v.clone(), klick),
                    Formular::Widerrufen(i, w) => p.tragwerk_widerrufen(*i, w.clone(), klick),
                };
                let ok = r.is_ok();
                self.melden(
                    r,
                    if freigabe {
                        "Freigabe eingetragen."
                    } else {
                        "Freigabe zurückgezogen."
                    },
                );
                if !ok {
                    self.formular = Some(form);
                }
            } else if !ui.button("Abbrechen").clicked() {
                self.formular = Some(form);
            }
        });
    }
    fn vorschau(&mut self, ui: &mut Ui, p: &mut Plan) {
        let Some(v) = self.einlesen.take() else {
            return;
        };
        let (i, a) = (&v.import, &v.import.abgleich);
        if v.aus_lauf {
            ui.label(bold("Gesamtmodell im Tragwerk vorbereiten", 17.));
            ui.label(format!("Gebäudelauf · {}", i.revision));
        } else {
            ui.label(bold(format!("{} einlesen", i.art), 17.));
            ui.label(format!("Stand der Datei · {}", i.revision));
        }
        for t in &i.ersetzt {
            ui.colored_label(WARNUNG, format!("Ersetzt · {t}"));
        }
        ui.horizontal_wrapped(|ui| {
            for l in [Lage::Unveraendert, Lage::Veraltet, Lage::Fehlt, Lage::Neu] {
                ui.label(format!("{} · {}", l.titel(), a.anzahl(l)));
            }
        });
        let ersetzt = v.aus_lauf && !i.ersetzt.is_empty();
        if ersetzt {
            ui.checkbox(
                &mut self.system_ersetzen,
                "Bisheriges System ersetzen und Facheingaben zur Prüfung behalten",
            );
        }
        ScrollArea::vertical()
            .id_salt("tragwerk-einlesen")
            .max_height((ui.available_height() - 48.).max(120.))
            .show(ui, |ui| {
                for h in &a.hinweise {
                    ui.label(txt(h));
                }
                for f in &a.faecher {
                    ui.label(format!("{} · {}", f.gruppe, f.name));
                    ui.label(txt(format!("{} · {}", f.lage.titel(), f.grund)));
                }
                for b in a.bauteile.iter().filter(|b| b.lage != Lage::Unveraendert) {
                    ui.label(&b.titel);
                    ui.label(txt(format!("{} · {}", b.lage.titel(), b.grund)));
                }
            });
        ui.horizontal(|ui| {
            if ui
                .add_enabled(!ersetzt || self.system_ersetzen, Button::new("Übernehmen"))
                .clicked()
            {
                let lauf = v.aus_lauf;
                let r = p.tragwerk_uebernehmen(v).map(drop);
                self.system_ersetzen = false;
                let ok = if lauf {
                    "System übernommen. Im Tragwerk prüfen, bestätigen und neu rechnen."
                } else {
                    "Entwurf übernommen. Im Plan mit Strg+Z zurücknehmen."
                };
                self.melden(r, ok);
            } else if !ui.button("Abbrechen").clicked() {
                self.einlesen = Some(v);
            } else {
                self.system_ersetzen = false;
            }
        });
    }
}
