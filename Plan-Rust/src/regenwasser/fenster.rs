//! Arbeitsbereich „Dachentwässerung“: Grundriss mit Teilflächen und
//! Fließrichtung, Eingaben mit Quelle und Summen je Fallrohr.
//!
//! Jede Änderung ist ein [`Vorgang`] oder, beim Ablauf, eine [`Aenderung`]
//! des Dachmodells. Grundriss und Summen zeigen sie zuerst als Vorschau.
//! „Übernehmen“ schreibt einen Schritt, Strg+Z nimmt ihn zurück.
use super::*;
use crate::app::{bold, txt, Plan, HAUPT, INK, PAPER, RED, WHITE};
use crate::baukoerper::dach::{daecher, Ablauf, Aenderung};
use crate::detail::Book;
use crate::einstieg::Action;
use crate::kern::Doc;
use crate::rechnung::Rechenstand;
use eframe::egui::*;

mod anlage; // REG-02
mod entwurf;
mod formular;
mod grundriss;
mod netzseite; // REG-04
mod uebersicht;

pub(super) use anlage::{Bearbeitung, Seite};
pub(super) use entwurf::{Entwurf, Formular};
pub(super) use grundriss::Blick;
pub(super) use netzseite::Netzseite;

/// Was im Grundriss oder in einer Liste gewählt ist.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) enum Auswahl {
    #[default]
    Nichts,
    Flaeche(String, Traufe),
    Ablauf(String),
    Rinne(String),
    Fallrohr(String),
    /// Alle Fallrohre einer Anlage.
    Rohre(Vec<String>),
    /// Ort eines Befunds.
    Stelle(Pt),
}

/// Geprüfte, noch nicht übernommene Änderung.
struct Vorschau {
    /// Fehlt bei Abläufen. Sie gehören zum Dachmodell.
    wechsel: Option<Wechsel>,
    text: String,
    /// Angaben nach der Änderung.
    angaben: Entwaesserung,
    ergebnis: R<Auswertung>,
}

/// Ergebnisse zu genau einem Planstand und einem Entwurf.
struct Bild {
    revision: [u64; 2],
    entwurf: Option<R<Entwurf>>,
    bisher: R<Auswertung>,
    vorschau: Option<R<Vorschau>>,
}
impl Bild {
    /// Mit gültiger Vorschau deren Ergebnis, sonst der übernommene Stand.
    fn gezeigt(&self) -> Option<&Auswertung> {
        match &self.vorschau {
            Some(Ok(Vorschau {
                ergebnis: Ok(a), ..
            })) => Some(a),
            _ => self.bisher.as_ref().ok(),
        }
    }
    fn angaben<'a>(&'a self, b: &'a Book) -> &'a Entwaesserung {
        match &self.vorschau {
            Some(Ok(v)) => &v.angaben,
            _ => &b.regenwasser,
        }
    }
}

#[derive(Default)]
pub(crate) struct Editor {
    pub open: bool,
    pub(super) auswahl: Auswahl,
    pub(super) formular: Option<Formular>,
    pub(super) blick: Blick,
    pub(super) seite: Seite,
    pub(super) anlage: Bearbeitung,
    pub(super) netz: Netzseite,
    /// Übernommener Rechenstand. Er entsteht aus den gespeicherten Angaben
    /// jederzeit neu und rechnet nur geänderte Schritte.
    stand: Rechenstand,
    bild: Option<Bild>,
    verwerfen: bool,
    fehler: String,
    /// Planstand nach dem letzten Schritt aus diesem Bereich.
    letzter: Option<[u64; 2]>,
}
impl Editor {
    /// Eingaben, die noch nicht übernommen sind.
    pub fn pending(&self) -> bool {
        let formular = self.formular.as_ref().is_some_and(Formular::geaendert);
        self.open && (formular || self.anlage.offen() || self.netz.offen())
    }
    fn beenden(&mut self) {
        self.formular = None;
        self.anlage.verwerfen();
        self.netz.verwerfen();
        self.verwerfen = false;
        self.fehler.clear();
    }
    /// Klick im Grundriss. Mit offenem Formular ordnet er zu, sonst wählt er.
    fn klick(&mut self, p: Pt, tol: f64) {
        let Some(netz) = self.bild.as_ref().and_then(Bild::gezeigt).map(|a| &a.netz) else {
            return;
        };
        let wahl = treffer(netz, p, tol);
        let Some(f) = &mut self.formular else {
            self.auswahl = wahl;
            return;
        };
        match &mut f.entwurf {
            Entwurf::Wasser(Vorgang::Rinne { rinne }) => match wahl {
                Auswahl::Ablauf(id)
                    if netz
                        .ablaeufe
                        .iter()
                        .any(|a| a.id == id && a.dach == rinne.dach) =>
                {
                    umschalten(&mut rinne.ablaeufe, id)
                }
                Auswahl::Flaeche(dach, t) if dach == rinne.dach => {
                    umschalten(&mut rinne.traufen, t)
                }
                _ => {}
            },
            Entwurf::Wasser(Vorgang::Fallrohr { fallrohr }) => match (wahl, &mut fallrohr.ziel) {
                (Auswahl::Ablauf(id), _) => umschalten(&mut fallrohr.ablaeufe, id),
                (Auswahl::Flaeche(d, _), Some(Ziel::Dach { dach, .. })) => {
                    *dach = d;
                    f.zahlen = entwurf::ort_text(p);
                }
                _ => {}
            },
            Entwurf::Ablauf { .. } => f.zahlen = entwurf::ort_text(p),
            _ => {}
        }
    }
}

fn umschalten<T: PartialEq>(liste: &mut Vec<T>, wert: T) {
    match liste.iter().position(|x| *x == wert) {
        Some(i) => {
            liste.remove(i);
        }
        None => liste.push(wert),
    }
}

/// Ablauf in Reichweite, sonst die oberste Teilfläche an dieser Stelle.
fn treffer(n: &Netz, p: Pt, tol: f64) -> Auswahl {
    let ablauf = n
        .ablaeufe
        .iter()
        .filter(|a| a.ort.dist(p) <= tol)
        .min_by(|a, b| a.ort.dist(p).total_cmp(&b.ort.dist(p)));
    if let Some(a) = ablauf {
        return Auswahl::Ablauf(a.id.clone());
    }
    n.teilflaechen
        .iter()
        .filter(|t| t.enthaelt(p))
        .max_by(|a, b| a.hoehe(p).total_cmp(&b.hoehe(p)))
        .map_or(Auswahl::Nichts, |t| {
            Auswahl::Flaeche(t.dach.clone(), t.traufe)
        })
}

/// Was ein Klick im Bereich auslöst.
enum Tat {
    Formular(Formular),
    Waehlen(Auswahl),
    Klick(Pt, f64),
    Uebernehmen,
    Verwerfen,
    Weiter,
    Zurueck,
    DachZeichnen,
    Schliessen,
    Seite(Seite),
    Vormerken(Vorgang),
    AnlageUebernehmen,
    NetzVormerken(Vorgang),
    NetzUebernehmen,
}

/// Was das Zeichnen aus dem Plan liest.
struct Umfeld<'a> {
    doc: &'a Doc,
    book: &'a Book,
    w: f32,
    h: f32,
    /// Der letzte Schritt stammt von hier und ist zurücknehmbar.
    zurueck: bool,
}

fn knopf(text: &str, haupt: bool) -> Button<'static> {
    Button::new(bold(text, 13.).color(if haupt { WHITE } else { INK }))
        .fill(if haupt { HAUPT } else { PAPER })
        .min_size(vec2(0., 36.))
        .corner_radius(9)
}

impl Plan {
    fn entwaesserung_stand(&self) -> [u64; 2] {
        [self.revision.epoch(), self.revision.current()]
    }

    /// Öffnet den Bereich, mit Punkt gleich bei der Dachfläche dort.
    pub(crate) fn entwaesserung_oeffnen(&mut self, punkt: Option<Pt>) {
        if self.entwaesserung.open {
            return;
        }
        if self.tech.pending() || self.proposal.is_some() {
            self.note("Zuerst die Planvorschau abschließen.", true);
            return;
        }
        let mut e = Editor {
            open: true,
            stand: std::mem::take(&mut self.entwaesserung.stand),
            ..Default::default()
        };
        self.entwaesserung_rechnen(&mut e);
        if let Some(p) = punkt {
            e.klick(p, 0.);
        }
        *self.entwaesserung = e;
    }

    /// Kontextmenü am Dach.
    pub(crate) fn kontext_entwaesserung(&mut self, ui: &mut Ui, punkt: Pt) {
        if crate::kontext::punkt(ui, "Dachentwässerung …", "") {
            self.entwaesserung_oeffnen(Some(punkt));
        }
    }

    /// Rechnet nur bei geändertem Plan oder Entwurf.
    fn entwaesserung_rechnen(&self, e: &mut Editor) {
        let revision = self.entwaesserung_stand();
        let entwurf = e.formular.as_ref().map(Formular::gelesen);
        if e.bild
            .as_ref()
            .is_some_and(|b| b.revision == revision && b.entwurf == entwurf)
        {
            return;
        }
        let bisher = match e.bild.take() {
            Some(b) if b.revision == revision => b.bisher,
            _ => auswerten(&self.book, &mut e.stand),
        };
        let vorschau = entwurf.as_ref().map(|v| match v {
            Ok(v) => self.entwaesserung_vorschau(v),
            Err(f) => Err(f.clone()),
        });
        e.bild = Some(Bild {
            revision,
            entwurf,
            bisher,
            vorschau,
        });
    }

    fn entwaesserung_vorschau(&self, v: &Entwurf) -> R<Vorschau> {
        if let Entwurf::Wasser(v) = v {
            let w = self.regenwasser_pruefen(std::slice::from_ref(v))?;
            return Ok(Vorschau {
                text: w.text.clone(),
                angaben: w.book.regenwasser.clone(),
                ergebnis: w.ergebnis.clone(),
                wechsel: Some(w),
            });
        }
        let w = self.dach_pruefen(v.aenderung(&self.book)?)?;
        Ok(Vorschau {
            wechsel: None,
            text: w.bericht,
            angaben: w.book.regenwasser.clone(),
            ergebnis: auswerten(&w.book, &mut Rechenstand::default()),
        })
    }

    /// Übernimmt genau die gezeigte Vorschau als einen Schritt.
    fn entwaesserung_uebernehmen(&mut self, e: &mut Editor) -> R<()> {
        self.entwaesserung_rechnen(e);
        let Some(Bild {
            entwurf: Some(Ok(entwurf)),
            vorschau: Some(v),
            ..
        }) = e.bild.take()
        else {
            return Err("Die Angaben sind noch nicht vollständig.".into());
        };
        match v?.wechsel {
            Some(w) => {
                self.regenwasser_uebernehmen(w)?;
            }
            None => {
                let a = entwurf.aenderung(&self.book)?;
                let r = self.dach_setzen(a)?;
                self.note(format!("{r} · Strg+Z nimmt es zurück."), false);
            }
        }
        e.beenden();
        if let Some(a) = entwurf.auswahl() {
            e.auswahl = a;
        }
        e.letzter = Some(self.entwaesserung_stand());
        Ok(())
    }

    fn entwaesserung_tat(&mut self, c: &Context, e: &mut Editor, tat: Tat) -> R<()> {
        e.fehler.clear();
        match tat {
            Tat::Formular(f) => {
                e.verwerfen = false;
                e.formular = Some(f);
            }
            Tat::Waehlen(a) => e.auswahl = a,
            Tat::Klick(p, tol) => e.klick(p, tol),
            Tat::Uebernehmen => self.entwaesserung_uebernehmen(e)?,
            Tat::Verwerfen => e.beenden(),
            Tat::Weiter => e.verwerfen = false,
            Tat::Zurueck => {
                self.history(false);
                e.letzter = None;
            }
            Tat::DachZeichnen => {
                self.gehe_zu(c, Action::Palette(crate::rahmen::Werkzeug::Dach));
            }
            Tat::Schliessen => {}
            Tat::Seite(s) => {
                if e.pending() {
                    return Err("Zuerst die Eingaben übernehmen oder verwerfen.".into());
                }
                e.beenden();
                e.auswahl = Auswahl::Nichts;
                e.seite = s;
            }
            Tat::Vormerken(v) => self.anlage_vormerken(e, v)?,
            Tat::AnlageUebernehmen => self.anlage_uebernehmen(e)?,
            Tat::NetzVormerken(v) => self.netz_vormerken(e, v)?,
            Tat::NetzUebernehmen => self.netz_uebernehmen(e)?,
        }
        Ok(())
    }

    /// Einmal je Bild.
    pub(crate) fn entwaesserung_ui(&mut self, c: &Context) {
        if !self.entwaesserung.open {
            return;
        }
        let mut e = std::mem::take(&mut self.entwaesserung);
        self.entwaesserung_rechnen(&mut e);
        self.anlage_rechnen(&mut e);
        self.netz_rechnen(&mut e);
        let id = Id::new("dachentwaesserung");
        let zurueck = e.formular.is_none()
            && !e.anlage.offen()
            && !e.netz.offen()
            && e.letzter == Some(self.entwaesserung_stand());
        let u = Umfeld {
            doc: &self.doc,
            book: &self.book,
            w: crate::bereich::breite(c, 600.),
            h: crate::bereich::hoehe(c, id, 158., 320.),
            zurueck,
        };
        let antwort = crate::bereich::show(c, id, |ui| {
            ui.set_width(u.w);
            inhalt(ui, c, &u, &mut e)
        });
        let ende = antwort.should_close();
        let mut tat = antwort.inner;
        if zurueck
            && !self.entry.open
            && !c.wants_keyboard_input()
            && c.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Z))
        {
            tat = Some(Tat::Zurueck);
        }
        let zu = ende || matches!(tat, Some(Tat::Schliessen));
        if let Some(t) = tat {
            if let Err(f) = self.entwaesserung_tat(c, &mut e, t) {
                e.fehler = f;
            }
        }
        if zu {
            if e.pending() {
                e.verwerfen = true;
            } else {
                *e = Editor {
                    stand: e.stand,
                    ..Default::default()
                };
            }
        }
        self.entwaesserung = e;
    }
}

/// Kopf, darunter Grundriss und Spalte nebeneinander. Im schmalen Fenster
/// steht die Spalte unter dem Grundriss.
fn inhalt(ui: &mut Ui, c: &Context, u: &Umfeld, e: &mut Editor) -> Option<Tat> {
    const SPALTE: f32 = 400.;
    let mut tat = uebersicht::kopf(ui, c, u, e);
    if let Some(t) = anlage::seiten(ui, e) {
        tat = Some(t);
    }
    ui.separator();
    if matches!(e.seite, Seite::Anlage(_)) {
        let neu = anlage::zeigen(ui, u, e);
        if !e.fehler.is_empty() {
            ui.label(RichText::new(e.fehler.as_str()).size(14.).color(RED));
        }
        return tat.or(neu);
    }
    if e.seite == Seite::Netz {
        let neu = netzseite::zeigen(ui, u, e);
        if !e.fehler.is_empty() {
            ui.label(RichText::new(e.fehler.as_str()).size(14.).color(RED));
        }
        return tat.or(neu);
    }
    if let Some(Bild {
        bisher: Err(grund), ..
    }) = &e.bild
    {
        ui.add_space(12.);
        ui.label(bold(grund.as_str(), 16.));
        ui.label(txt(
            "Dachflächen, Neigung und Abläufe kommen aus dem Dachmodell.",
        ));
        ui.add_space(8.);
        if daecher(u.book).is_empty() && ui.add(knopf("Dach zeichnen", true)).clicked() {
            tat = Some(Tat::DachZeichnen);
        }
        return tat;
    }
    let neu = if u.w < 860. {
        // Ein Formular braucht im schmalen Fenster mehr Platz.
        let anteil = if e.formular.is_some() { 0.34 } else { 0.42 };
        let oben = vec2(u.w, (u.h * anteil).max(130.));
        let unten = (u.h - oben.y - 12.).max(170.);
        let plan = feld(ui, oben, |ui| grundriss::zeigen(ui, oben, u, e));
        feld(ui, vec2(u.w, unten), |ui| spalte(ui, unten, u, e)).or(plan)
    } else {
        ui.horizontal_top(|ui| {
            let links = vec2(u.w - SPALTE - 32., u.h);
            let plan = feld(ui, links, |ui| grundriss::zeigen(ui, links, u, e));
            ui.add_space(12.);
            feld(ui, vec2(SPALTE, u.h), |ui| spalte(ui, u.h, u, e)).or(plan)
        })
        .inner
    };
    if !e.fehler.is_empty() {
        ui.label(RichText::new(e.fehler.as_str()).size(14.).color(RED));
    }
    tat.or(neu)
}

fn feld<T>(ui: &mut Ui, groesse: Vec2, add: impl FnOnce(&mut Ui) -> T) -> T {
    ui.allocate_ui_with_layout(groesse, Layout::top_down(Align::Min), |ui| {
        ui.set_width(groesse.x);
        add(ui)
    })
    .inner
}

fn spalte(ui: &mut Ui, h: f32, u: &Umfeld, e: &mut Editor) -> Option<Tat> {
    if e.formular.is_some() {
        formular::zeigen(ui, h, u, e)
    } else {
        ScrollArea::vertical()
            .id_salt("regen-uebersicht")
            .max_height(h)
            .auto_shrink([false, false])
            .show(ui, |ui| uebersicht::zeigen(ui, u, e))
            .inner
    }
}
