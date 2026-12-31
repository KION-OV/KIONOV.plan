//! Arbeitsbereich „Verbraucher und Verteilung“. Änderungen stehen in einer
//! Vorschau mit eigener Rechnung und kommen als ein Schritt in den Plan.
use super::eingaben::{Felder, Folge};
use super::felder::eigenschaften;
use super::leitungsansicht::leitungen;
use super::nachweis::Nachweise;
use super::nachweisansicht::{bemessung, Blatt};
use super::rechnung::{aktualisiere, verteiler_schritt, Bilanz};
use super::stromlauf::{Aktualitaet, Stromlaufplan};
use super::stromlaufansicht::{stromlaufplan, Anzeige, Klemmenfeld, Tafel};
use super::tabellen::{verbraucherliste, verteilung, watt};
use super::wege::{verlege, Verlegung};
use super::*;
use crate::{
    app::{bold, txt, Plan, RED, SUB, TEAL, WARNUNG},
    detail::Book,
    detail_ui::button,
    kern::Doc,
    rechnung::Rechenstand,
};
use eframe::egui::*;

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) enum Auswahl {
    #[default]
    Nichts,
    Verteiler(u32),
    Kreis(u16),
    Verbraucher(String),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(super) enum Ansicht {
    #[default]
    Verteilung,
    Leitungen,
    Verbraucher,
    /// ELT-06: Prüfungen je Stromkreis.
    Bemessung,
    /// ELT-09: Schema, Kennzeichen und Klemmen.
    Stromlauf,
}

#[derive(Default)]
pub(crate) struct Editor {
    pub open: bool,
    pub(super) base: Option<(Doc, Book)>,
    pub(super) entwurf: Elektro,
    pub(super) modell: Modellstand,
    /// Bleibt beim Schließen erhalten. Frühere Läufe sind so in der Sitzung
    /// weiter nachvollziehbar.
    pub(super) stand: Rechenstand,
    /// ELT-05: Wege des Entwurfs und eigener Rechenstand der Längen.
    pub(super) verlegung: Verlegung,
    pub(super) wegstand: Rechenstand,
    /// ELT-06: Rechenstände der Bemessung.
    pub(super) nachweise: Nachweise,
    pub(super) blatt: Blatt,
    /// ELT-09: Stromlaufplan des Entwurfs und sein Verhältnis zur
    /// festgehaltenen Fassung.
    pub(super) plan: Stromlaufplan,
    pub(super) aktualitaet: Aktualitaet,
    /// Prüfsumme von `plan` für den Kopf der Blätter.
    pub(super) kopfstand: String,
    pub(super) anzeige: Anzeige,
    /// Stand des Projekts, zu dem `modell` gehört.
    revision: u64,
    pub(super) auswahl: Auswahl,
    pub(super) felder: Felder,
    pub(super) ansicht: Ansicht,
    pub(super) suche: String,
    notiz: String,
    fehler: bool,
    /// Meldung für die Prüfliste mit dem Projektstand, zu dem sie gehört.
    hinweis: Option<(Projektstand, Option<String>)>,
}

/// Bearbeitungsfolge, Revision und festgehaltener Stromlaufplan.
type Projektstand = (u64, u64, Option<Planstand>);

impl Editor {
    pub fn pending(&self) -> bool {
        self.base
            .as_ref()
            .is_some_and(|(_, b)| self.entwurf != b.elektro)
    }
    /// Ansicht „Leitungen“ mit gewähltem Stromkreis, für die Fensterprobe.
    pub(crate) fn leitungen_zeigen(&mut self, kreis: u16) {
        self.ansicht = Ansicht::Leitungen;
        self.waehle(Auswahl::Kreis(kreis));
    }
    /// Ansicht „Bemessung“ mit gewähltem Stromkreis, für die Fensterprobe.
    pub(crate) fn bemessung_zeigen(&mut self, kreis: u16) {
        self.ansicht = Ansicht::Bemessung;
        self.waehle(Auswahl::Kreis(kreis));
    }
    /// Ansicht „Stromlaufplan“ für die Fensterprobe: ganzes Blatt, lesbares
    /// Schema oder Klemmenliste.
    pub(crate) fn stromlauf_zeigen(&mut self, kreis: u16, bild: usize) {
        self.ansicht = Ansicht::Stromlauf;
        self.waehle(Auswahl::Kreis(kreis));
        self.anzeige.tafel = if bild == 2 {
            Tafel::Klemmen
        } else {
            Tafel::Schema
        };
        self.anzeige.ganz = bild == 0;
    }
    pub(super) fn waehle(&mut self, a: Auswahl) {
        self.felder = Felder::fuer(&a, &self.entwurf);
        self.auswahl = a;
    }
    fn melde(&mut self, r: R<String>) {
        self.fehler = r.is_err();
        self.notiz = r.unwrap_or_else(|e| e);
    }
    fn rechne(&mut self) -> R<()> {
        aktualisiere(&mut self.stand, &self.entwurf, &self.modell)?;
        self.verlegung = verlege(&self.entwurf, &self.modell);
        super::laengen::aktualisiere(
            &mut self.wegstand,
            &self.entwurf,
            &self.modell,
            &self.verlegung,
        )?;
        self.plan = Stromlaufplan::ableiten(&self.entwurf, &self.modell, &self.stand);
        self.aktualitaet = self.plan.aktualitaet(&self.entwurf, &self.modell);
        self.kopfstand = self.plan.stand(&self.modell).stand;
        self.nachweise
            .rechne(&self.entwurf, &self.modell, &self.stand, &self.wegstand)
    }
    /// Vorgänge auf die Vorschau anwenden und nur Betroffenes neu rechnen.
    pub(super) fn vorschau(&mut self, liste: &[Vorgang]) -> R<String> {
        let (neu, text) = Vorgang::alle(liste, &self.entwurf, &self.modell)?;
        let alt = std::mem::replace(&mut self.entwurf, neu);
        if let Err(e) = self.rechne() {
            self.entwurf = alt;
            // Alle Rechenstände gehören wieder zum bisherigen Entwurf.
            self.rechne()?;
            return Err(e);
        }
        let vorhanden = match &self.auswahl {
            Auswahl::Nichts => true,
            Auswahl::Verteiler(id) => self.entwurf.verteiler.contains_key(id),
            Auswahl::Kreis(nr) => self.entwurf.kreise.contains_key(nr),
            Auswahl::Verbraucher(k) => {
                self.modell.verbraucher.contains_key(k) || self.entwurf.verbraucher.contains_key(k)
            }
        };
        // Neu vergebene Klemmen erscheinen auch in den Eingabefeldern.
        if let Auswahl::Kreis(nr) = &self.auswahl {
            let klemmen = |e: &Elektro| e.kreise.get(nr).map(|k| k.klemmen.clone());
            let neu = klemmen(&self.entwurf);
            if neu != klemmen(&alt) {
                self.felder.klemmen = neu.as_ref().map(Klemmenfeld::aus).unwrap_or_default();
            }
        }
        if let Auswahl::Verteiler(id) = &self.auswahl {
            let netz = |e: &Elektro| e.verteiler.get(id).map(|v| v.netz.clone());
            if let Some(neu) = netz(&self.entwurf) {
                let enden = |n: &Netz| (n.abgang.clone(), n.eingang.clone());
                if netz(&alt).is_none_or(|alt| enden(&alt) != enden(&neu)) {
                    self.felder.netz.klemmen_nachfuehren(&neu);
                }
            }
        }
        // Begonnene Eingaben zur gleichen Auswahl bleiben stehen.
        if !vorhanden {
            self.waehle(Auswahl::Nichts);
        }
        Ok(text)
    }
    /// Bilanzen der Verteiler ohne vorgelagerten Verteiler.
    fn spitzen(&self) -> Vec<Bilanz> {
        self.entwurf
            .verteiler
            .iter()
            .filter(|(_, v)| v.einspeisung.is_none())
            .filter_map(|(&id, _)| Bilanz::lies(&self.stand, &verteiler_schritt(id)))
            .collect()
    }
    fn frei(&self) -> usize {
        self.modell
            .verbraucher
            .keys()
            .filter(|k| !self.entwurf.verbraucher.contains_key(*k))
            .count()
    }
}

impl Plan {
    pub(crate) fn open_elektro(&mut self) {
        if self.elektro.open {
            return;
        }
        if self.tech.pending() || self.proposal.is_some() {
            self.note("Zuerst die Planvorschau abschließen.", true);
            return;
        }
        let stand = std::mem::take(&mut self.elektro.stand);
        let wegstand = std::mem::take(&mut self.elektro.wegstand);
        let nachweise = std::mem::take(&mut self.elektro.nachweise);
        *self.elektro = Editor {
            open: true,
            base: Some((self.doc.clone(), self.book.clone())),
            entwurf: self.book.elektro.clone(),
            modell: Modellstand::lies(&self.doc, &self.book),
            stand,
            wegstand,
            nachweise,
            revision: self.revision.current(),
            ..Default::default()
        };
        if let Err(e) = self.elektro.rechne() {
            self.elektro.melde(Err(e));
        }
    }
    /// ELT-09: Modell und Zuordnung nach einer Änderung am Projekt neu lesen.
    /// Ansicht, Auswahl und Meldung bleiben stehen.
    fn elektro_nachfuehren(&mut self) {
        let e = &mut *self.elektro;
        e.modell = Modellstand::lies(&self.doc, &self.book);
        e.entwurf = self.book.elektro.clone();
        e.base = Some((self.doc.clone(), self.book.clone()));
        e.revision = self.revision.current();
        let auswahl = match &e.auswahl {
            Auswahl::Verteiler(id) if !e.entwurf.verteiler.contains_key(id) => Auswahl::Nichts,
            Auswahl::Kreis(nr) if !e.entwurf.kreise.contains_key(nr) => Auswahl::Nichts,
            a => a.clone(),
        };
        e.waehle(auswahl);
        if let Err(f) = e.rechne() {
            e.melde(Err(f));
        }
    }
    /// Vorgänge ohne eigene Vorschau als ein Schritt, für den Fachauftrag des
    /// Agenten. Dort steht die Vorschau in der Karte.
    pub(crate) fn elektro_ausfuehren(&mut self, liste: &[Vorgang]) -> R<String> {
        if self.elektro.pending() {
            return Err(
                "Zuerst die Vorschau der Elektroverteilung übernehmen oder verwerfen.".into(),
            );
        }
        let m = Modellstand::lies(&self.doc, &self.book);
        let (neu, text) = Vorgang::alle(liste, &self.book.elektro, &m)?;
        let mut b = self.book.clone();
        b.elektro = neu;
        self.try_commit_all(self.doc.clone(), b, false)?;
        Ok(text)
    }
    /// Meldung zum veralteten Stromlaufplan. Gerechnet wird nur nach einer
    /// Änderung am Projekt.
    pub(crate) fn stromlauf_hinweis(&mut self) -> Option<String> {
        let fest = self.book.elektro.planstand.clone();
        let stand = (self.revision.epoch(), self.revision.current(), fest);
        match &self.elektro.hinweis {
            Some((s, text)) if *s == stand => text.clone(),
            _ => {
                let text = stromlauf_hinweis(&self.doc, &self.book);
                self.elektro.hinweis = Some((stand, text.clone()));
                text
            }
        }
    }
    /// Von der Prüfliste zum Stromlaufplan.
    pub(crate) fn stromlaufplan_oeffnen(&mut self) {
        self.out.open = false;
        self.open_elektro();
        self.elektro.ansicht = Ansicht::Stromlauf;
    }
    /// Zeile in der Prüfliste, solange der festgehaltene Plan überholt ist.
    pub(crate) fn stromlauf_melden(&mut self, ui: &mut Ui) {
        let Some(text) = self.stromlauf_hinweis() else {
            return;
        };
        ui.add_space(6.);
        ui.horizontal_wrapped(|ui| {
            ui.label(bold(text, 14.).color(RED));
            let bereit = self.export_ready();
            if ui
                .add_enabled(bereit.is_ok(), Button::new("Stromlaufplan öffnen"))
                .on_disabled_hover_text("Zuerst den Planstand rechts übernehmen oder verwerfen.")
                .clicked()
            {
                self.stromlaufplan_oeffnen();
            }
        });
    }
    fn close_elektro(&mut self) {
        let stand = std::mem::take(&mut self.elektro.stand);
        let wegstand = std::mem::take(&mut self.elektro.wegstand);
        let nachweise = std::mem::take(&mut self.elektro.nachweise);
        *self.elektro = Editor {
            stand,
            wegstand,
            nachweise,
            ..Default::default()
        };
    }
    /// Eingang für den Agenten: dieselben Vorgänge als JSON. Sie erscheinen in
    /// der Vorschau, übernommen wird erst nach Bestätigung.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn elektro_vorschlag(&mut self, json: &str) -> R<String> {
        let liste = Vorgang::aus_json(json)?;
        self.open_elektro();
        if !self.elektro.open {
            return Err("Zuerst die offene Planvorschau abschließen.".into());
        }
        let r = self.elektro.vorschau(&liste);
        self.elektro.melde(r.clone());
        r
    }
    /// Vorschau als ein Schritt in den Plan übernehmen.
    pub(crate) fn elektro_uebernehmen(&mut self) -> R<()> {
        if !self
            .elektro
            .base
            .as_ref()
            .is_some_and(|(d, b)| d == &self.doc && b == &self.book)
        {
            return Err(
                "Der Plan hat sich geändert. Vorschau verwerfen und den Bereich neu öffnen.".into(),
            );
        }
        self.elektro.entwurf.pruefe()?;
        let mut b = self.book.clone();
        b.elektro = self.elektro.entwurf.clone();
        self.try_commit_all(self.doc.clone(), b, false)?;
        self.elektro.base = Some((self.doc.clone(), self.book.clone()));
        self.elektro.revision = self.revision.current();
        Ok(())
    }
    /// Zum Objekt im Grundriss oder im Leitungsnetz springen.
    pub(crate) fn elektro_zeigen(&mut self, ziel: Ziel) -> R<()> {
        if self.elektro.pending() {
            return Err("Zuerst die Vorschau übernehmen oder verwerfen.".into());
        }
        self.close_elektro();
        match ziel {
            Ziel::Bauteil(ebene, id) => {
                self.run_entry_action(crate::einstieg::Action::Focus(ebene, id));
                Ok(())
            }
            Ziel::Netzpunkt(id) => self.netzpunkt_zeigen(id),
            Ziel::Strecke(id) => self.netzstrecke_zeigen(id),
        }
    }

    pub(crate) fn elektro_ui(&mut self, c: &Context) {
        // Rückgängig, Agent und Befehlssuche ändern den Plan auch bei offenem
        // Bereich. Eine begonnene Vorschau bleibt stehen und gilt als veraltet.
        let anderer = |(_, b): &(Doc, Book)| b.elektro != self.book.elektro;
        let geaendert = self.elektro.revision != self.revision.current()
            || self.elektro.base.as_ref().is_some_and(anderer);
        if geaendert && !self.elektro.pending() {
            self.elektro_nachfuehren();
        }
        let ueberholt = geaendert && self.elektro.pending();
        let mut e = std::mem::take(&mut self.elektro);
        let id = Id::new("elektro.bereich");
        let breite = crate::bereich::breite(c, 676.);
        let h = crate::bereich::hoehe(c, id, 210., 265.);
        let (mut uebernehmen, mut schliessen) = (false, false);
        let mut folge = Folge::default();
        let mut stelle = None;
        let bereich = crate::bereich::show(c, id, |ui| {
            ui.set_width(breite);
            let schmal = crate::bereich::feld(c).width() < 760.;
            if schmal {
                ui.label(crate::bereich::titel(c, "Verbraucher und Verteilung"));
            }
            ui.horizontal(|ui| {
                if !schmal {
                    ui.label(crate::bereich::titel(c, "Verbraucher und Verteilung"));
                    ui.separator();
                }
                for (a, text) in [
                    (Ansicht::Verteilung, "Verteilung"),
                    (Ansicht::Leitungen, "Leitungen"),
                    (Ansicht::Bemessung, "Bemessung"),
                    (Ansicht::Stromlauf, "Stromlaufplan"),
                    (Ansicht::Verbraucher, "Verbraucher"),
                ] {
                    ui.selectable_value(&mut e.ansicht, a, text);
                }
                if e.ansicht == Ansicht::Verbraucher {
                    let platz = ui.available_width().clamp(60., 170.);
                    ui.add(
                        TextEdit::singleline(&mut e.suche)
                            .char_limit(64)
                            .desired_width(platz)
                            .hint_text("Name, Raum, Stromkreis"),
                    );
                }
            });
            ui.horizontal_wrapped(|ui| {
                let spitzen = e.spitzen();
                let summe: f64 = spitzen.iter().map(|b| b.summe).sum();
                let luecken: usize = spitzen.iter().flat_map(|b| b.luecken).sum();
                let frei = e.frei();
                ui.label(bold(
                    format!("{} Verbraucher", e.modell.verbraucher.len()),
                    14.,
                ));
                ui.separator();
                ui.label(bold(format!("Summe {}", watt(summe)), 14.).color(TEAL));
                ui.separator();
                ui.label(
                    bold(format!("{frei} ohne Stromkreis"), 14.).color(if frei > 0 {
                        WARNUNG
                    } else {
                        SUB
                    }),
                );
                ui.separator();
                ui.label(
                    bold(format!("{luecken} ungeklärte Eingaben"), 14.).color(if luecken > 0 {
                        WARNUNG
                    } else {
                        SUB
                    }),
                );
                if e.pending() {
                    ui.separator();
                    ui.label(bold("Vorschau", 14.).color(WARNUNG));
                }
                if ueberholt {
                    ui.separator();
                    ui.label(bold("Modell geändert, Vorschau veraltet", 14.).color(RED));
                }
            });
            ui.separator();
            let liste = breite - 338.;
            let mehrzeilig = super::schmal::gilt(liste);
            ui.horizontal(|ui| {
                ui.allocate_ui_with_layout(vec2(liste, h), Layout::top_down(Align::Min), |ui| {
                    if e.ansicht == Ansicht::Stromlauf {
                        // Die Zeichnung rollt für sich, der Kopf bleibt stehen.
                        ui.set_max_width(liste);
                        if let Some(a) = stromlaufplan(&mut e, ui, h) {
                            e.waehle(a);
                        }
                        return;
                    }
                    // Die mehrzeiligen Einträge passen immer in die Breite. Eine
                    // breitere Tabelle zeigt ihren Rollbalken dauerhaft.
                    if !mehrzeilig {
                        let balken = &mut ui.spacing_mut().scroll;
                        balken.floating_width = 6.;
                        balken.dormant_background_opacity = 0.4;
                        balken.dormant_handle_opacity = 0.6;
                    }
                    ScrollArea::new([!mehrzeilig, true])
                        .id_salt(("elektro.liste", e.ansicht, mehrzeilig))
                        .max_height(h)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            if mehrzeilig {
                                // Platz für den Rollbalken am Rand.
                                ui.set_max_width(ui.available_width() - 12.);
                            }
                            let wahl = match e.ansicht {
                                Ansicht::Verteilung => verteilung(&e, ui, mehrzeilig),
                                Ansicht::Leitungen => leitungen(&e, ui, mehrzeilig, &mut stelle),
                                Ansicht::Bemessung => bemessung(&e, ui, mehrzeilig),
                                Ansicht::Verbraucher => verbraucherliste(&e, ui, mehrzeilig),
                                Ansicht::Stromlauf => None,
                            };
                            let belegt = ui.min_rect().width();
                            if !mehrzeilig && belegt > ui.clip_rect().width() {
                                // Am Ende der Tabelle verdeckt kein Balken einen Wert.
                                ui.allocate_space(vec2(belegt + 8., 8.));
                            }
                            if let Some(a) = wahl {
                                e.waehle(a);
                            }
                        });
                });
                ui.allocate_ui_with_layout(vec2(324., h), Layout::top_down(Align::Min), |ui| {
                    ScrollArea::vertical()
                        .id_salt("elektro.eigenschaften")
                        .max_height(h)
                        .auto_shrink([false, false])
                        .show(ui, |ui| folge = eigenschaften(&mut e, ui));
                });
            });
            ui.separator();
            let hinweis = if e.notiz.is_empty() && e.ansicht == Ansicht::Leitungen {
                "Längen folgen den gezeichneten Strecken. Jede Strecke zählt je Stromkreis einmal, ohne Zuschlag für Anschluss und Verschnitt. Keine Bemessung."
            } else if e.notiz.is_empty() && e.ansicht == Ansicht::Bemessung {
                "Vorbemessung mit deinen belegten Kennwerten. Sie ersetzt keine Prüfung und Freigabe durch eine Elektrofachkraft."
            } else if e.notiz.is_empty() && e.ansicht == Ansicht::Stromlauf {
                super::stromlaufblatt::HINWEIS
            } else if e.notiz.is_empty() {
                "Leistungssummen im Entwurf. Drehstrom zählt zu je einem Drittel. Prüfungen der Leitungen stehen unter „Bemessung“."
            } else {
                e.notiz.as_str()
            };
            ui.add(Label::new(txt(hinweis).color(if e.fehler { RED } else { SUB })).truncate())
                .on_hover_text(hinweis);
            ui.horizontal(|ui| {
                if button(ui, 190., "Aus dem Modell ergänzen", false)
                    .on_hover_text("Zentralen, Gruppen und freie Verbraucher übernehmen. Vorhandene Zuordnungen bleiben.")
                    .clicked()
                {
                    folge.vorgaenge.push(Vorgang::AusModell {});
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    uebernehmen = ui
                        .add_enabled_ui(e.pending(), |ui| button(ui, 138., "Übernehmen", true))
                        .inner
                        .clicked();
                    schliessen = button(
                        ui,
                        125.,
                        if e.pending() { "Verwerfen" } else { "Schließen" },
                        false,
                    )
                    .clicked();
                });
            });
        });
        if let Some(a) = folge.auswahl.take() {
            e.waehle(a);
        }
        if !folge.vorgaenge.is_empty() {
            let r = e.vorschau(&folge.vorgaenge);
            e.melde(r);
            if let Some(a) = folge.danach.take().filter(|_| !e.fehler) {
                e.waehle(a);
            }
        }
        let offen = !schliessen && (!bereich.should_close() || e.pending());
        self.elektro = e;
        if !offen {
            self.close_elektro();
            return;
        }
        if uebernehmen {
            match self.elektro_uebernehmen() {
                Ok(()) => {
                    self.elektro
                        .melde(Ok("Elektroverteilung in den Plan übernommen.".into()));
                    self.note(
                        "Elektroverteilung übernommen. Strg+Z nimmt den Schritt zurück.",
                        false,
                    );
                }
                Err(f) => self.elektro.melde(Err(f)),
            }
        } else if let Some(ziel) = folge.ziel.or(stelle) {
            if let Err(f) = self.elektro_zeigen(ziel) {
                self.note(f, true);
            }
        }
    }
}
