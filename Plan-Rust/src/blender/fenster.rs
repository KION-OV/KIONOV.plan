//! Arbeitsbereich „Blender-Austausch“ mit drei Schritten: abgeben,
//! Rückgabe prüfen, Varianten verwalten. Links steht immer das Teil.
use super::abgabe::{angebote, Angebot};
use super::bild::{zeichnen, Blick};
use super::rueckgabe::Pruefung;
use super::vorgang::Vorgang;
use super::*;
use crate::app::{bold, txt, Plan, GUT, NAVY, RED};
use crate::bedienung::key;
use crate::detail_ui::button;
use eframe::egui::{vec2, Align, Context, Id, Layout, ScrollArea, Ui};
use std::sync::Arc;
mod seite;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Seite {
    #[default]
    Abgeben,
    Pruefen,
    Varianten,
}

/// Was nach dem Zeichnen am Projekt geschieht.
enum Tat {
    Speichern,
    Oeffnen,
    Fach(Vorgang),
    Schliessen,
}

#[derive(Default)]
pub(crate) struct Editor {
    pub open: bool,
    pub(super) seite: Seite,
    /// Projektstand, zu dem die Angebote berechnet sind.
    berechnet: Option<(String, u64)>,
    angebote: Vec<Angebot>,
    pub(super) wahl: BTreeSet<Quelle>,
    fokus: Option<Quelle>,
    pub(super) pruefung: Option<Arc<Pruefung>>,
    pub(super) nehmen: BTreeSet<u32>,
    nr: u32,
    variante: String,
    name: String,
    original: bool,
    blick: Blick,
    fehler: String,
    meldung: String,
}

impl Editor {
    /// Eine geprüfte Rückgabe mit offenen Änderungen gilt als offene Arbeit.
    pub(crate) fn pending(&self) -> bool {
        self.open
            && self
                .pruefung
                .as_ref()
                .is_some_and(|p| p.zeilen.iter().any(|z| p.uebernehmbar(z.nr)))
    }
    pub(super) fn pruefung(&self) -> Option<Arc<Pruefung>> {
        self.pruefung.clone()
    }
    fn aktualisieren(&mut self, p: &Plan) {
        let stand = (p.book.meta.uid.clone(), p.revision.current());
        if self.berechnet.as_ref() == Some(&stand) {
            return;
        }
        self.angebote = angebote(&p.book);
        self.berechnet = Some(stand);
        let da = |q: &Quelle| {
            self.angebote
                .iter()
                .any(|a| a.quelle == *q && a.netz.is_ok())
        };
        let wahl = self
            .wahl
            .iter()
            .filter(|q| da(*q))
            .cloned()
            .collect::<BTreeSet<Quelle>>();
        let fokus = self.fokus.clone().filter(|q| da(q));
        self.wahl = wahl;
        self.fokus = fokus.or_else(|| {
            self.angebote
                .iter()
                .find(|a| a.netz.is_ok())
                .map(|a| a.quelle.clone())
        });
    }
    pub(super) fn laden(&mut self, r: R<Pruefung>) {
        self.meldung.clear();
        match r {
            Ok(p) => {
                self.fehler.clear();
                self.nehmen = p
                    .zeilen
                    .iter()
                    .map(|z| z.nr)
                    .filter(|&nr| p.uebernehmbar(nr))
                    .collect();
                // Zuerst zeigen, was sich geändert hat, sonst was fehlt.
                self.nr = self
                    .nehmen
                    .first()
                    .copied()
                    .or_else(|| p.zeilen.first().map(|z| z.nr))
                    .unwrap_or(0);
                self.original = false;
                self.pruefung = Some(Arc::new(p));
                self.seite = Seite::Pruefen;
            }
            Err(e) => self.fehler = e,
        }
    }
    fn kopf(&mut self, ui: &mut Ui, c: &Context, tat: &mut Option<Tat>) {
        ui.horizontal(|ui| {
            ui.label(crate::bereich::titel(c, "Blender-Austausch").color(NAVY));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if key(ui, 30., 29., "close", "", false, false).clicked() {
                    *tat = Some(Tat::Schliessen);
                }
            });
        });
        ui.horizontal_wrapped(|ui| {
            for (s, t) in [
                (Seite::Abgeben, "1 · Abgeben"),
                (Seite::Pruefen, "2 · Rückgabe prüfen"),
                (Seite::Varianten, "3 · Varianten"),
            ] {
                if ui.selectable_value(&mut self.seite, s, t).clicked() {
                    self.fehler.clear();
                    self.meldung.clear();
                }
            }
        });
        ui.separator();
    }
    /// Gezeigtes Netz, geänderte Dreiecke und das Gegenstück für den Ausschnitt.
    fn ansicht(&mut self, ui: &mut Ui, p: &Plan, w: f32, h: f32) {
        let pruefung = self.pruefung.clone();
        let abgabe = &p.book.blender;
        let mut betont: &[usize] = &[];
        let mut netz: Option<&Netz> = None;
        let mut original: Option<&Netz> = None;
        match self.seite {
            Seite::Abgeben => {
                netz = self
                    .angebote
                    .iter()
                    .find(|a| Some(&a.quelle) == self.fokus.as_ref())
                    .and_then(|a| a.netz.as_ref().ok());
            }
            Seite::Pruefen => {
                if let Some(q) = &pruefung {
                    original = abgabe
                        .abgabe(&q.abgabe)
                        .and_then(|a| a.teil(self.nr))
                        .map(|t| &t.netz);
                    if let Some(z) = q.zeile(self.nr) {
                        netz = z.netz.as_ref();
                        if let Some(v) = &z.vergleich {
                            betont = &v.geaendert;
                        }
                    }
                }
            }
            Seite::Varianten => {
                if let Some(v) = abgabe.varianten.iter().find(|v| v.id == self.variante) {
                    netz = Some(&v.netz);
                    original = abgabe
                        .abgabe(&v.abgabe)
                        .and_then(|a| a.teil(v.teil))
                        .map(|t| &t.netz);
                }
            }
        }
        let paar = netz.is_some() && original.is_some();
        ui.horizontal(|ui| {
            ui.set_height(26.);
            if paar {
                ui.selectable_value(&mut self.original, false, "Neue Form");
                ui.selectable_value(&mut self.original, true, "Original");
                if !betont.is_empty() && !self.original {
                    ui.label(txt("Umrandet: geänderte Dreiecke"));
                }
            } else if original.is_some() {
                ui.label(txt(
                    "Abgegebene Form. Die Rückgabe lässt sich nicht zeigen.",
                ));
            } else {
                ui.label(txt("Vorschau des ausgewählten Teils"));
            }
        });
        let leer: &[usize] = &[];
        let (gezeigt, betont, rahmen) = if netz.is_none() || paar && self.original {
            (original, leer, netz)
        } else {
            (netz, betont, original)
        };
        zeichnen(
            ui,
            vec2(w, (h - 34.).max(120.)),
            &mut self.blick,
            gezeigt,
            betont,
            rahmen,
        );
    }
    fn fuss(&mut self, ui: &mut Ui, p: &Plan, tat: &mut Option<Tat>) {
        ui.separator();
        if !self.fehler.is_empty() {
            ui.label(bold(format!("Nicht ausgeführt · {}", self.fehler), 13.).color(RED));
        } else if !self.meldung.is_empty() {
            ui.label(bold(&self.meldung, 13.).color(GUT));
        }
        ui.horizontal_wrapped(|ui| match self.seite {
            Seite::Abgeben => {
                ui.add_enabled_ui(!self.wahl.is_empty(), |ui| {
                    if button(ui, 220., "OBJ für Blender speichern", true).clicked() {
                        *tat = Some(Tat::Speichern);
                    }
                });
                ui.label(txt(format!("{} Teile ausgewählt", self.wahl.len())));
            }
            Seite::Pruefen => match self.pruefung.clone() {
                None => {
                    if button(ui, 190., "Rückgabe öffnen", true).clicked() {
                        *tat = Some(Tat::Oeffnen);
                    }
                }
                Some(q) => {
                    let aktuell = q.stand == p.revision.current() && q.projekt == p.book.meta.uid;
                    ui.add_enabled_ui(aktuell && !self.nehmen.is_empty(), |ui| {
                        let titel = match self.nehmen.len() {
                            0 | 1 => "Als Variante übernehmen".to_owned(),
                            n => format!("{n} Varianten übernehmen"),
                        };
                        if button(ui, 220., &titel, true).clicked() {
                            *tat = Some(Tat::Fach(Vorgang::Uebernehmen {
                                teile: self.nehmen.iter().copied().collect(),
                            }));
                        }
                    });
                    if button(ui, 170., "Andere Datei öffnen", false).clicked() {
                        *tat = Some(Tat::Oeffnen);
                    }
                    ui.label(txt(if aktuell {
                        "Die Originale bleiben unverändert."
                    } else {
                        "Das Projekt hat sich seit der Prüfung geändert. Datei erneut öffnen."
                    }));
                }
            },
            Seite::Varianten => {
                ui.label(txt(
                    "Varianten erscheinen zusätzlich im 3D-Modell. Mengen, IFC und Schnitte rechnen mit dem Original.",
                ));
            }
        });
    }
}

impl Plan {
    pub(crate) fn open_blender(&mut self) {
        if self.proposal.is_some() || self.job.is_some() || self.group_active() {
            self.note("Die laufende Änderung zuerst abschließen.", true);
            return;
        }
        self.blender = Editor {
            open: true,
            ..Editor::default()
        };
    }
    pub(crate) fn blender_ui(&mut self, c: &Context) {
        let id = Id::new("blender_austausch");
        let mut e = std::mem::take(&mut self.blender);
        e.aktualisieren(self);
        let mut tat = None;
        let w = crate::bereich::breite(c, 320.);
        let h = crate::bereich::hoehe(c, id, 190., 260.);
        let breit = w >= 860.;
        let antwort = crate::bereich::show(c, id, |ui| {
            ui.set_width(w);
            e.kopf(ui, c, &mut tat);
            if breit {
                ui.horizontal_top(|ui| {
                    let rechts = 380.;
                    let links = w - rechts - 14.;
                    ui.allocate_ui_with_layout(
                        vec2(links, h),
                        Layout::top_down(Align::Min),
                        |ui| e.ansicht(ui, self, links, h),
                    );
                    ui.allocate_ui_with_layout(
                        vec2(rechts, h),
                        Layout::top_down(Align::Min),
                        |ui| e.liste(ui, self, rechts, h, &mut tat),
                    );
                });
            } else {
                e.ansicht(ui, self, w, (h * 0.5).max(180.));
                e.liste(ui, self, w, (h * 0.5).max(180.), &mut tat);
            }
            e.fuss(ui, self, &mut tat);
        });
        if antwort.should_close() {
            tat = Some(Tat::Schliessen);
        }
        self.blender = e;
        if let Some(t) = tat {
            self.blender_tat(t);
        }
    }
    fn blender_tat(&mut self, tat: Tat) {
        self.blender.fehler.clear();
        self.blender.meldung.clear();
        let r = match tat {
            Tat::Schliessen => {
                self.blender = Editor::default();
                return;
            }
            Tat::Speichern => {
                let Some(pfad) = rfd::FileDialog::new()
                    .set_file_name("KIONOV-Blender.obj")
                    .add_filter("OBJ", &["obj"])
                    .save_file()
                else {
                    return;
                };
                let wahl = self.blender.wahl.clone();
                self.blender_abgeben(&wahl, &pfad)
            }
            Tat::Oeffnen => {
                let Some(pfad) = rfd::FileDialog::new()
                    .add_filter("OBJ", &["obj"])
                    .pick_file()
                else {
                    return;
                };
                let r = self.blender_pruefen(&pfad);
                self.blender.laden(r);
                return;
            }
            Tat::Fach(v) => {
                let q = self.blender.pruefung();
                let r = self.blender_ausfuehren(&v, q.as_deref());
                if r.is_ok() && matches!(v, Vorgang::Uebernehmen { .. }) {
                    self.blender.pruefung = None;
                    self.blender.nehmen.clear();
                    self.blender.seite = Seite::Varianten;
                    self.blender.original = false;
                    if let Some(v) = self.book.blender.varianten.last() {
                        self.blender.variante = v.id.clone();
                        self.blender.name = v.name.clone();
                    }
                }
                r
            }
        };
        match r {
            Ok(t) => self.blender.meldung = t,
            Err(e) => self.blender.fehler = e,
        }
    }
}
