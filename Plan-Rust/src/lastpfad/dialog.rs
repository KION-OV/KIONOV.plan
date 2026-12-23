//! Fenster „Lastpfade“: Befunde mit Sprung zum Bauteil, Angaben zu tragenden
//! Wänden, Weg eines Bauteils und Tragachsen. Jede Eingabe wird ein
//! [`Auftrag`]. Angaben zeigen zuerst eine Gegenüberstellung und ändern das
//! Projekt erst beim Übernehmen.
use super::auflager::Befund;
use super::auftrag::Vorschau;
use super::bauteile::Ziel;
use super::{auswerten, Auftrag, Auswertung, R, VORBEHALT};
use crate::app::{txt, Plan, Tool, RED, SUB};
use crate::detail::Book;
use crate::kern::{Doc, Pt};
use crate::stuetze::Teil;
use eframe::egui::*;
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::sync::Arc;

mod tafel;
use tafel::{achsen, befunde, pfad, vorschau, waende};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Reiter {
    #[default]
    Befunde,
    Waende,
    Pfad,
    Achsen,
}
impl Reiter {
    const ALLE: [Self; 4] = [Self::Befunde, Self::Waende, Self::Pfad, Self::Achsen];
    fn titel(self) -> &'static str {
        match self {
            Self::Befunde => "Befunde",
            Self::Waende => "Tragende Wände",
            Self::Pfad => "Lastpfad",
            Self::Achsen => "Tragachsen",
        }
    }
}

/// Sitzungszustand. Nicht im Projekt gespeichert.
#[derive(Default)]
pub(crate) struct Werkzeug {
    pub(crate) fenster: bool,
    /// Schlüssel des Bauteils, dessen Weg gezeigt wird.
    pub(crate) teil: Option<String>,
    pub(super) reiter: Reiter,
    /// Gewählte Wände für die nächste Angabe.
    pub(super) wahl: BTreeSet<u32>,
    pub(super) quelle: String,
    pub(super) stand: String,
    weite: Option<f64>,
    pub(super) vorschau: Option<(Auftrag, R<Vorschau>)>,
    cache: RefCell<Option<Cache>>,
}

/// Letzte Auswertung und die Modellteile, von denen sie abhängt.
struct Cache {
    doc: Doc,
    book: Box<Book>,
    ergebnis: R<Arc<Auswertung>>,
}
impl Cache {
    fn passt(&self, doc: &Doc, b: &Book) -> bool {
        let a = &self.book;
        a.lastpfade == b.lastpfade
            && self.doc == *doc
            && a.house == b.house
            && a.tragwerk == b.tragwerk
            && a.decken == b.decken
            && a.teilebenen == b.teilebenen
            && a.volumes == b.volumes
            && a.feet == b.feet
            && a.identity == b.identity
            && a.meta.revision == b.meta.revision
    }
}

/// Stelle im Modell, zu der das Fenster springt.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Sprung {
    pub ebene: usize,
    pub ort: Pt,
    pub ziel: Ziel,
    /// Bauteil, dessen Weg danach zu sehen ist.
    pub teil: Option<String>,
}
impl Sprung {
    pub fn zum_befund(a: &Auswertung, b: &Befund) -> Self {
        let t = &a.bild.modell.teile[b.teil];
        Self {
            ebene: b.ebene,
            ort: b.ort,
            ziel: t.ziel,
            teil: Some(t.key.clone()),
        }
    }
    fn zum_teil(a: &Auswertung, i: usize) -> Self {
        let t = &a.bild.modell.teile[i];
        Self {
            ebene: t.ebene,
            ort: t.mitte(),
            ziel: t.ziel,
            teil: Some(t.key.clone()),
        }
    }
}

/// Was nach dem Zeichnen des Fensters zu tun ist.
#[derive(Default)]
struct Taten {
    /// Direkt ausführen.
    sofort: Option<Auftrag>,
    /// Zuerst gegenüberstellen.
    pruefen: Option<Auftrag>,
    sprung: Option<Sprung>,
}

impl Plan {
    /// Auswertung zum aktuellen Modell. Rechnet nur nach einer Änderung und
    /// dann nur die betroffenen Schritte.
    pub(crate) fn lastpfad_stand(&self) -> R<Arc<Auswertung>> {
        let mut cache = self.lastpfad.cache.borrow_mut();
        if let Some(c) = cache.as_ref().filter(|c| c.passt(&self.doc, &self.book)) {
            return c.ergebnis.clone();
        }
        let vorher = cache
            .take()
            .and_then(|c| c.ergebnis.ok())
            .map(|a| a.rechenstand.clone());
        let ergebnis = auswerten(&self.doc, &self.book, vorher).map(Arc::new);
        *cache = Some(Cache {
            doc: self.doc.clone(),
            book: Box::new(self.book.clone()),
            ergebnis: ergebnis.clone(),
        });
        ergebnis
    }

    /// Bauteil, dessen Weg zu sehen ist: die Auswahl im Plan, sonst das
    /// zuletzt im Fenster gewählte.
    pub(crate) fn lastpfad_teil(&self, a: &Auswertung) -> Option<usize> {
        let teile = &a.bild.modell.teile;
        let gewaehlt = match (self.sel, self.stuetze.gewaehlt) {
            (Some(id), _) => Some(Ziel::Wand(id)),
            (None, Some(Teil::Stuetze(id))) => Some(Ziel::Stuetze(id)),
            (None, Some(Teil::Traeger(id))) => Some(Ziel::Traeger(id)),
            _ => None,
        };
        gewaehlt
            .and_then(|z| teile.iter().position(|t| t.ziel == z))
            .or_else(|| {
                let k = self.lastpfad.teil.as_ref()?;
                teile.iter().position(|t| t.key == *k)
            })
    }

    /// Wechselt in das Geschoss, wählt das Bauteil und rückt die Stelle in
    /// die Mitte.
    pub(super) fn lastpfad_zeigen(&mut self, s: Sprung) -> bool {
        if self.group_active()
            || self.bau.inputs.is_some()
            || self.proposal.is_some()
            || self.job.is_some()
        {
            self.note(
                "Vor dem Sprung die aktuelle Bearbeitung abschließen.",
                false,
            );
            return false;
        }
        if self.book.index() != s.ebene && !self.switch_floor(s.ebene) {
            return false;
        }
        self.tool(Tool::Select);
        self.ng.agenda = false;
        self.perspective = false;
        self.stuetze.gewaehlt = None;
        self.select(match s.ziel {
            Ziel::Wand(id) => Some(id),
            _ => None,
        });
        match s.ziel {
            Ziel::Stuetze(id) => self.stuetze.gewaehlt = Some(Teil::Stuetze(id)),
            Ziel::Traeger(id) => self.stuetze.gewaehlt = Some(Teil::Traeger(id)),
            Ziel::Wand(_) | Ziel::Ort => {}
        }
        self.lastpfad.teil = s.teil;
        self.workspace.plan_rect = None;
        self.center = s.ort;
        self.scale = self.scale.clamp(45., 170.);
        self.fit = false;
        true
    }

    pub(crate) fn lastpfad_fenster(&mut self, c: &Context) {
        if !self.lastpfad.fenster {
            return;
        }
        let stand = self.lastpfad_stand();
        let teil = stand.as_ref().ok().and_then(|a| self.lastpfad_teil(a));
        let frei = self.proposal.is_none() && self.job.is_none();
        let platz = c.screen_rect();
        let mut w = std::mem::take(&mut self.lastpfad);
        let mut offen = true;
        let mut t = Taten::default();
        Window::new("Lastpfade")
            .id(Id::new("lastpfad-fenster"))
            .open(&mut offen)
            .anchor(Align2::RIGHT_TOP, vec2(-12., 96.))
            .default_width((platz.width() - 40.).min(400.))
            .resizable(false)
            .collapsible(false)
            .show(c, |ui| {
                ui.label(txt(VORBEHALT).size(11.5).color(SUB));
                let hoch = (platz.height() - 230.).clamp(140., 560.);
                ui.horizontal_wrapped(|ui| {
                    for r in Reiter::ALLE {
                        ui.selectable_value(&mut w.reiter, r, txt(r.titel()));
                    }
                });
                ui.separator();
                ScrollArea::vertical().max_height(hoch).show(ui, |ui| {
                    ui.add_enabled_ui(frei, |ui| {
                        // Die Entscheidung steht oben, damit sie ohne Rollen
                        // erreichbar bleibt.
                        vorschau(ui, &mut w, &mut t);
                        let a = match &stand {
                            Ok(a) => a,
                            Err(e) => {
                                ui.label(txt(e.as_str()).color(RED));
                                return;
                            }
                        };
                        match w.reiter {
                            Reiter::Befunde => befunde(ui, &self.book, a, &mut t),
                            Reiter::Waende => {
                                waende(ui, &self.doc, &self.book, self.sel, a, &mut w, &mut t)
                            }
                            Reiter::Pfad => pfad(ui, &self.book, a, teil, &mut t),
                            Reiter::Achsen => achsen(ui, &self.book, a, &mut w, &mut t),
                        }
                    });
                });
            });
        w.fenster = offen;
        self.lastpfad = w;
        self.lastpfad_ausfuehren(t);
    }

    fn lastpfad_ausfuehren(&mut self, t: Taten) {
        if let Some(a) = t.pruefen {
            let v = a.vorschau(&self.doc, &self.book);
            self.lastpfad.vorschau = Some((a, v));
        }
        if let Some(a) = t.sofort {
            match a.ausfuehren(self) {
                Ok(_) => {
                    self.lastpfad.vorschau = None;
                    self.lastpfad.wahl.clear();
                }
                Err(e) => self.note(e, true),
            }
        }
        if let Some(s) = t.sprung {
            self.lastpfad_zeigen(s);
        }
    }
}
