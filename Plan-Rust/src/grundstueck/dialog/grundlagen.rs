//! EUR-08 · Reiter „Was gilt hier“: Ort und Stichtag, die Grundlagen des
//! Grundstücks mit Herkunft und Zustand und was noch fehlt. Geschrieben für
//! Menschen ohne Fachkenntnis.
use super::*;
use crate::grundstueck::auflagen::grundlagen::{grenzen_binden, kurzfassung, uebersicht, Zeile, Zustand};
use crate::grundstueck::auflagen::Vorgang;
use crate::regelwerk::grundlage::{Geltung, Grundlage, Grundlagenart};
use crate::regelwerk::{Projektbezug, Vorgang as Regel};
use crate::wegsuche::grenzwert::feldzeile;

/// Änderung am Regelwerk, die nach dem Zeichnen ausgeführt wird.
enum Auftrag {
    Bezug(Projektbezug),
    Grundlage(Grundlage),
}
#[derive(Default)]
pub(super) struct Eingabe {
    /// Ort und Stichtag im Projekt, aus dem die Felder gefüllt wurden.
    geladen: Option<Projektbezug>,
    bezug: Projektbezug,
    form: Option<Grundlage>,
    auftrag: Option<Auftrag>,
}

fn farbe(z: Zustand) -> Color32 {
    match z {
        Zustand::Belegt => GUT,
        Zustand::Veraltet => RED,
        Zustand::Offen => WARNUNG,
        Zustand::Fehlt | Zustand::Woanders => SUB,
    }
}

impl Ansicht {
    /// Zeigt den Reiter für die Fensterprobe.
    pub(super) fn grundlagen_zeigen(&mut self) {
        self.reiter = Reiter::Grundlagen;
    }

    pub(super) fn grundlagen_seite(&mut self, ui: &mut Ui, p: &Plan) {
        let r = &p.book.regelwerk;
        ui.label(bold("Was gilt hier", 16.));
        ui.label(txt("Hier steht, welche Regeln und Entscheidungen für das Grundstück eingetragen sind, woher sie kommen und was noch fehlt. PLAN kennt keine Bauvorschriften. Ohne belegte Grundlage bleibt eine Prüfung offen."));
        ui.separator();
        self.ort_eingeben(ui, &r.bezug);
        let Some(g) = self.entwurf.clone() else {
            ui.label(txt("Danach unter „Kataster und Kontext“ das Kataster einlesen und das Grundstück wählen."));
            return;
        };
        let eigene = g.baugrundstueck();
        ui.label(bold(format!("Baugrundstück · {}", if eigene.is_empty() { "keines gewählt".into() } else { eigene.join(", ") }), 14.));
        let zeilen = uebersicht(r, &g);
        ui.label(txt(kurzfassung(&zeilen)));
        ui.separator();
        for z in &zeilen {
            self.zeile_zeigen(ui, p, z, &g);
        }
        self.grundlage_eingeben(ui, &g);
    }

    fn ort_eingeben(&mut self, ui: &mut Ui, bezug: &Projektbezug) {
        let e = &mut self.grund;
        if e.geladen.as_ref() != Some(bezug) {
            e.geladen = Some(bezug.clone());
            e.bezug = bezug.clone();
        }
        ui.label(bold("Ort und Stichtag", 14.));
        feldzeile(ui, "Land", &mut e.bezug.gebiet.land, "Zum Beispiel IT");
        feldzeile(ui, "Region", &mut e.bezug.gebiet.region, "Region oder Provinz");
        feldzeile(ui, "Gemeinde", &mut e.bezug.gebiet.gemeinde, "Wo das Grundstück liegt");
        feldzeile(ui, "Stichtag", &mut e.bezug.stichtag, "JJJJ-MM-TT, etwa Einreichung");
        if ui.add_enabled(e.bezug != *bezug, Button::new("Ort und Stichtag speichern")).clicked() {
            e.auftrag = Some(Auftrag::Bezug(e.bezug.clone()));
        }
        ui.separator();
    }

    fn zeile_zeigen(&mut self, ui: &mut Ui, p: &Plan, z: &Zeile, g: &Grundstueck) {
        let r = &p.book.regelwerk;
        let art = z.art.map_or("Regelprofil", Grundlagenart::titel);
        ui.horizontal_wrapped(|ui| {
            ui.label(bold(art, 13.5));
            let wahlfrei = z.zustand == Zustand::Fehlt && z.art.is_some_and(|a| !a.noetig());
            ui.label(txt(if wahlfrei { "Nichts eingetragen" } else { z.zustand.titel() }).color(farbe(z.zustand)));
        });
        if z.titel != art {
            ui.label(bold(&z.titel, 12.5));
        } else if let Some(a) = z.art {
            ui.label(txt(a.erklaerung()).color(SUB));
        }
        for t in &z.herkunft {
            ui.label(txt(t).color(SUB));
        }
        for t in &z.vorgaben {
            ui.label(txt(format!("• {t}")));
        }
        for t in &z.offen {
            ui.label(txt(t).color(if z.zustand == Zustand::Fehlt { SUB } else { WARNUNG }));
        }
        ui.horizontal(|ui| {
            match (z.art, z.kennung.is_empty()) {
                (Some(art), true) if ui.small_button("Eintragen …").clicked() => {
                    self.grund.form = Some(Grundlage {
                        art,
                        geltung: art.geltung(),
                        flurstueck: g.baugrundstueck().first().cloned().unwrap_or_default(),
                        ..Default::default()
                    });
                }
                (Some(_), false) if ui.small_button("Neue Ausgabe …").on_hover_text("Danach sind Werte der früheren Ausgabe veraltet, bis sie verglichen sind.").clicked() => {
                    self.grund.form = r.auswahl_profile().iter().find(|q| q.kennung == z.kennung).map(Grundlage::aus);
                }
                _ => {}
            }
            let grenzen = z.art == Some(Grundlagenart::Grenzen) && !z.kennung.is_empty() && matches!(z.zustand, Zustand::Offen | Zustand::Veraltet);
            if grenzen && ui.add_enabled(g.kataster.is_some(), Button::new("Mit Kataster verbinden").small()).on_disabled_hover_text("Zuerst ein Kataster einlesen.").clicked() {
                match grenzen_binden(r, &z.kennung) {
                    Ok(b) => self.schritt(Schritt::Auflagen(Vorgang::Grenzen(Some(b)))),
                    Err(e) => self.fehler = e,
                }
            }
            if z.zustand == Zustand::Veraltet && z.art != Some(Grundlagenart::Grenzen) && ui.small_button("Werte vergleichen …").clicked() {
                self.reiter = Reiter::Baufenster;
            }
        });
        ui.separator();
    }

    fn grundlage_eingeben(&mut self, ui: &mut Ui, g: &Grundstueck) {
        let Some(f) = self.grund.form.as_mut() else { return };
        let neue_ausgabe = !f.kennung.is_empty();
        ui.label(bold(if neue_ausgabe { format!("Neue Ausgabe · {}", f.titel) } else { format!("{} eintragen", f.art.titel()) }, 14.));
        ui.label(txt("Aus dem Original übernehmen. Leere Felder bleiben als offen sichtbar."));
        feldzeile(ui, "Name", &mut f.titel, "Name des Dokuments");
        feldzeile(ui, "Herausgeber", &mut f.stelle, "Behörde oder Stelle");
        feldzeile(ui, "Fundstelle", &mut f.fundstelle, "Aktenzeichen oder Adresse");
        feldzeile(ui, "Ausgabe", &mut f.ausgabe, "Ausgabe oder Datum");
        feldzeile(ui, "Gültig ab", &mut f.gueltig_ab, "JJJJ-MM-TT");
        feldzeile(ui, "Gültig bis", &mut f.gueltig_bis, "Leer, wenn unbefristet");
        ui.add_enabled_ui(!neue_ausgabe, |ui| {
            ComboBox::from_id_salt("grundlage.geltung").width(300.).selected_text(f.geltung.titel()).show_ui(ui, |ui| {
                for x in Geltung::ALLE {
                    ui.selectable_value(&mut f.geltung, x, x.titel());
                }
            });
            if f.geltung == Geltung::Flurstueck {
                ComboBox::from_id_salt("grundlage.flurstueck").width(300.).selected_text(format!("Flurstück {}", f.flurstueck)).show_ui(ui, |ui| {
                    for n in g.baugrundstueck() {
                        ui.selectable_value(&mut f.flurstueck, n.clone(), n);
                    }
                });
            }
        });
        feldzeile(ui, "Zuständig", &mut f.verantwortlich.name, "Wer das eingetragen hat");
        feldzeile(ui, "Rolle", &mut f.verantwortlich.rolle, "Zum Beispiel Planung");
        let (mut eintragen, mut abbrechen) = (false, false);
        ui.horizontal(|ui| {
            eintragen = ui.button("Eintragen").clicked();
            abbrechen = ui.button("Abbrechen").clicked();
        });
        if eintragen {
            self.grund.auftrag = Some(Auftrag::Grundlage(f.clone()));
        }
        if abbrechen {
            self.grund.form = None;
        }
    }

    /// Führt die Eingabe als eigenen Projektschritt aus. Der Entwurf des
    /// Grundstücks bleibt davon unberührt.
    pub(super) fn grundlagen_ausfuehren(&mut self, p: &mut Plan) {
        let ergebnis = match self.grund.auftrag.take() {
            None => return,
            Some(Auftrag::Bezug(bezug)) => p.regelwerk_ausfuehren(&[Regel::Bezug { bezug }]),
            Some(Auftrag::Grundlage(g)) => p.grundlage_eintragen(&g).inspect(|_| self.grund.form = None),
        };
        match ergebnis {
            Ok(t) => {
                self.protokoll.push(t);
                self.fehler.clear();
            }
            Err(e) => self.fehler = e,
        }
    }
}
