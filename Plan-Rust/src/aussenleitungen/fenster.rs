//! Arbeitsbereich „Leitungen & Hausanschlüsse“: Lageplan, Längsschnitt der
//! gewählten Leitung, offene Punkte, Ortungen und Angaben.
//!
//! Jede Änderung ist ein [`Vorgang`]. Lageplan, Schnitt und Spalte zeigen sie
//! zuerst als Vorschau. „Übernehmen“ schreibt einen Schritt, Strg+Z nimmt ihn
//! zurück.
use super::pruefung::{Befund, Ergebnis};
use super::*;
use crate::app::{bold, txt, Plan, HAUPT, INK, PAPER, RED, WHITE};
use crate::kern::Doc;
use eframe::egui::*;

mod formular;
mod lageplan;
mod laengsschnitt;
mod spalte;

pub(super) use formular::Formular;
pub(super) use lageplan::Blick;
pub(super) use spalte::werte;

/// Womit der Bereich beginnt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Einstieg {
    Uebersicht,
    Teil(Teil),
}

/// Ergebnisse zu genau einem Planstand und einer Eingabe.
struct Bild {
    revision: [u64; 2],
    ergebnis: Ergebnis,
    vorgang: Option<R<Vorgang>>,
    vorschau: Option<R<Vorschau>>,
}
struct Vorschau {
    leitungen: Aussenleitungen,
    text: String,
    teil: Option<Teil>,
    ergebnis: Ergebnis,
}

#[derive(Default)]
pub(crate) struct Editor {
    pub open: bool,
    pub(super) wahl: Option<Teil>,
    pub(super) formular: Option<Formular>,
    pub(super) blick: Blick,
    /// Im schmalen Fenster steht der Schnitt anstelle des Lageplans.
    schnitt: bool,
    bild: Option<Bild>,
    verwerfen: bool,
    fehler: String,
    /// Planstand nach dem letzten Schritt aus diesem Bereich.
    letzter: Option<[u64; 2]>,
    geprueft: Option<Geprueft>,
}
/// Befunde zum zuletzt gesehenen Planstand.
struct Geprueft {
    revision: [u64; 2],
    leitungen: Aussenleitungen,
    befunde: Vec<Befund>,
}
impl Editor {
    /// Eingaben, die noch nicht übernommen sind.
    pub fn pending(&self) -> bool {
        self.open && self.formular.as_ref().is_some_and(Formular::geaendert)
    }
    fn beenden(&mut self) {
        self.formular = None;
        self.verwerfen = false;
        self.fehler.clear();
    }
}

/// Was ein Klick im Bereich auslöst.
enum Tat {
    Formular(Box<Formular>),
    Waehlen(Option<Teil>),
    Klick(Pt),
    /// Sofort ausführen, ohne Eingaben.
    Vorgang(Vorgang),
    Uebernehmen,
    Verwerfen,
    Weiter,
    Zurueck,
    Schliessen,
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

/// Nächstes Teil im Umkreis. Ein Schacht geht vor.
pub(super) fn treffer(e: &Aussenleitungen, laeufe: &[Lauf], p: Pt, umkreis: f64) -> Option<Teil> {
    let schacht = e
        .schaechte
        .iter()
        .map(|(i, s)| (Teil::Schacht(*i), s.ort.dist(p) - s.durchmesser.unwrap_or(0.) / 2.))
        .filter(|x| x.1 <= umkreis)
        .min_by(|a, b| a.1.total_cmp(&b.1));
    let leitung = || {
        let alle = laeufe.iter().map(|l| (Teil::Leitung(l.id), l.naechste(p).1));
        alle.filter(|x| x.1 <= umkreis).min_by(|a, b| a.1.total_cmp(&b.1))
    };
    schacht.or_else(leitung).map(|x| x.0)
}

impl Plan {
    fn leitungen_revision(&self) -> [u64; 2] {
        [self.revision.epoch(), self.revision.current()]
    }

    /// Prüft nach jeder Modelländerung erneut und meldet, was eine Änderung an
    /// Gelände, Baugrube, Mauer oder Haus neu offen lässt.
    pub(crate) fn aussenleitungen_nachpruefen(&mut self) {
        let revision = self.leitungen_revision();
        if self.aussenleitungen.geprueft.as_ref().is_some_and(|g| g.revision == revision) {
            return;
        }
        let befunde = pruefen(&self.doc, &self.book).befunde;
        let leitungen = self.book.aussenleitungen.clone();
        let alt = self.aussenleitungen.geprueft.replace(Geprueft { revision, leitungen, befunde: befunde.clone() });
        // Eine Änderung an der Leitung selbst braucht keine Meldung.
        let Some(alt) = alt.filter(|a| a.leitungen == self.book.aussenleitungen) else {
            return;
        };
        let schlechter = |b: &&Befund| b.urteil != Urteil::Gut && !alt.befunde.contains(b);
        let dazu: Vec<&Befund> = befunde.iter().filter(schlechter).collect();
        let Some(erster) = dazu.first() else { return };
        let mehr = match dazu.len() {
            1 => String::new(),
            2 => " Dazu kommt ein weiterer Punkt.".into(),
            n => format!(" Dazu kommen {} weitere Punkte.", n - 1),
        };
        self.note(format!("{} · {}{mehr} Siehe „Leitungen & Hausanschlüsse“.", erster.teil.kennung(), erster.text), true);
    }

    pub(crate) fn aussenleitungen_oeffnen(&mut self, start: Einstieg) {
        if self.aussenleitungen.open || !self.aussenbereich_offen() {
            return;
        }
        if self.tech.pending() || self.proposal.is_some() || self.job.is_some() {
            self.note("Zuerst die laufende Änderung abschließen.", true);
            return;
        }
        let mut e = Editor { open: true, geprueft: self.aussenleitungen.geprueft.take(), ..Default::default() };
        e.wahl = match start {
            Einstieg::Uebersicht => self.book.aussenleitungen.liste().first().copied(),
            Einstieg::Teil(t) => Some(t),
        };
        *self.aussenleitungen = e;
    }

    /// Rechnet nur bei geändertem Plan oder geänderter Eingabe.
    fn leitungen_rechnen(&self, e: &mut Editor) {
        let revision = self.leitungen_revision();
        let vorgang = e.formular.as_ref().map(|f| f.gelesen(&self.book));
        let alt = e.bild.take().filter(|b| b.revision == revision);
        if alt.as_ref().is_some_and(|b| b.vorgang == vorgang) {
            e.bild = alt;
            return;
        }
        let ergebnis = alt.map_or_else(|| pruefen(&self.doc, &self.book), |b| b.ergebnis);
        let vorschau = vorgang.as_ref().map(|v| {
            let neu = v.as_ref().map_err(Clone::clone)?.anwenden(&self.doc, &self.book)?;
            let mut book = self.book.clone();
            book.aussenleitungen = neu.leitungen;
            let ergebnis = pruefen(&self.doc, &book);
            Ok(Vorschau { leitungen: book.aussenleitungen, text: neu.text, teil: neu.teil, ergebnis })
        });
        e.bild = Some(Bild { revision, ergebnis, vorgang, vorschau });
    }

    fn leitungen_ausfuehren(&mut self, e: &mut Editor, v: &Vorgang) -> R<()> {
        let teil = v.anwenden(&self.doc, &self.book)?.teil;
        v.ausfuehren(self)?;
        e.beenden();
        e.wahl = teil;
        e.letzter = Some(self.leitungen_revision());
        Ok(())
    }

    fn leitungen_tat(&mut self, e: &mut Editor, tat: Tat) -> R<()> {
        e.fehler.clear();
        match tat {
            Tat::Formular(f) => {
                e.verwerfen = false;
                e.wahl = f.teil().or(e.wahl);
                e.formular = Some(*f);
            }
            Tat::Waehlen(t) => e.wahl = t,
            Tat::Klick(p) => {
                let laeufe = laeufe(&self.doc, &self.book);
                match &mut e.formular {
                    Some(f) => f.klick(p, &self.doc, &self.book, &laeufe),
                    None => {
                        let umkreis = 10. / f64::from(e.blick.lage.1.max(1e-3));
                        e.wahl = treffer(&self.book.aussenleitungen, &laeufe, p, umkreis);
                    }
                }
            }
            Tat::Vorgang(v) => self.leitungen_ausfuehren(e, &v)?,
            Tat::Uebernehmen => {
                let v = e.formular.as_ref().ok_or("Die Angaben sind noch nicht vollständig.")?.gelesen(&self.book)?;
                self.leitungen_ausfuehren(e, &v)?;
            }
            Tat::Verwerfen => e.beenden(),
            Tat::Weiter => e.verwerfen = false,
            Tat::Zurueck => {
                self.history(false);
                let da = self.book.aussenleitungen.liste();
                e.wahl = e.wahl.filter(|w| da.contains(w));
                e.letzter = None;
            }
            Tat::Schliessen => {}
        }
        Ok(())
    }

    /// Einmal je Bild.
    pub(crate) fn aussenleitungen_ui(&mut self, c: &Context) {
        if !self.aussenleitungen.open {
            return;
        }
        let mut e = std::mem::take(&mut self.aussenleitungen);
        self.leitungen_rechnen(&mut e);
        let id = Id::new("aussenleitungen");
        let zurueck = e.formular.is_none() && e.letzter == Some(self.leitungen_revision());
        let u = Umfeld {
            doc: &self.doc,
            book: &self.book,
            w: crate::bereich::breite(c, 600.),
            h: crate::bereich::hoehe(c, id, 128., 320.),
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
            if let Err(f) = self.leitungen_tat(&mut e, t) {
                e.fehler = f;
            }
        }
        if zu {
            if e.pending() {
                e.verwerfen = true;
            } else {
                *e = Editor { geprueft: e.geprueft.take(), ..Editor::default() };
            }
        }
        self.aussenleitungen = e;
    }

    /// Prüfbilder mit dem synthetischen Abnahmefall.
    pub(crate) fn leitungen_zeigen(&mut self, ix: usize) {
        let doc = Doc::default();
        let mut book = beispiel::projekt(&doc, &Book::default()).expect("Prüffall");
        if ix >= 2 {
            for v in beispiel::messungen() {
                book.aussenleitungen = v.anwenden(&doc, &book).expect("Prüffall").leitungen;
            }
        }
        self.load_project(doc, book, "Leitungsquerung");
        self.entry.open = false;
        let teil = Teil::Leitung(if ix < 3 { 2 } else { 3 });
        self.aussenleitungen_oeffnen(Einstieg::Teil(teil));
        self.aussenleitungen.formular = match ix {
            1 => {
                let f = Formular::messung(2, Some(Pt::new(20., 22.)));
                Some(f.mit_messwert("1,10", &beispiel::quelle("Ortungsprotokoll, synthetisch")))
            }
            4 => Formular::vorhanden(&self.book.aussenleitungen, teil),
            _ => None,
        };
    }
}

/// Links Lageplan über Längsschnitt, rechts die Spalte. Im schmalen Fenster
/// steht die Spalte darunter, oben wahlweise Lageplan oder Schnitt.
fn inhalt(ui: &mut Ui, c: &Context, u: &Umfeld, e: &mut Editor) -> Option<Tat> {
    const SPALTE: f32 = 420.;
    let schmal = u.w < 860.;
    let mut tat = spalte::kopf(ui, c, u, e);
    if schmal {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut e.schnitt, false, "Lageplan");
            ui.selectable_value(&mut e.schnitt, true, "Längsschnitt");
        });
    }
    ui.separator();
    let neu = if schmal {
        let anteil = if e.formular.is_some() { 0.32 } else { 0.42 };
        let oben = vec2(u.w, ((u.h - 30.) * anteil).max(130.));
        let unten = (u.h - 30. - oben.y - 12.).max(170.);
        let plan = teil(ui, oben, |ui| {
            if e.schnitt {
                laengsschnitt::zeigen(ui, oben, u, e);
                None
            } else {
                lageplan::zeigen(ui, oben, u, e)
            }
        });
        teil(ui, vec2(u.w, unten), |ui| rechts(ui, unten, u, e)).or(plan)
    } else {
        ui.horizontal_top(|ui| {
            let breit = u.w - SPALTE - 32.;
            let plan = teil(ui, vec2(breit, u.h), |ui| {
                let unten = (u.h * 0.4).max(150.);
                let oben = vec2(breit, (u.h - unten - 10.).max(150.));
                let tat = lageplan::zeigen(ui, oben, u, e);
                laengsschnitt::zeigen(ui, vec2(breit, unten), u, e);
                tat
            });
            ui.add_space(12.);
            teil(ui, vec2(SPALTE, u.h), |ui| rechts(ui, u.h, u, e)).or(plan)
        })
        .inner
    };
    if !e.fehler.is_empty() {
        ui.label(RichText::new(e.fehler.as_str()).size(14.).color(RED));
    }
    tat = tat.or(neu);
    tat
}

fn teil<T>(ui: &mut Ui, groesse: Vec2, add: impl FnOnce(&mut Ui) -> T) -> T {
    ui.allocate_ui_with_layout(groesse, Layout::top_down(Align::Min), |ui| {
        ui.set_width(groesse.x);
        add(ui)
    })
    .inner
}

fn rechts(ui: &mut Ui, h: f32, u: &Umfeld, e: &mut Editor) -> Option<Tat> {
    if e.formular.is_some() {
        formular::zeigen(ui, h, u, e)
    } else {
        ScrollArea::vertical()
            .id_salt("leitungen-spalte")
            .max_height(h)
            .auto_shrink([false, false])
            .show(ui, |ui| spalte::zeigen(ui, u, e))
            .inner
    }
}

/// Angezeigter Stand: die gültige Vorschau, sonst der Plan.
fn stand<'a>(u: &'a Umfeld, b: &'a Bild) -> (&'a Aussenleitungen, &'a Ergebnis) {
    match &b.vorschau {
        Some(Ok(v)) => (&v.leitungen, &v.ergebnis),
        _ => (&u.book.aussenleitungen, &b.ergebnis),
    }
}
