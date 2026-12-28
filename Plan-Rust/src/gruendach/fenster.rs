//! Arbeitsbereich „Gründach“: Grundriss mit begrünten Flächen und Streifen,
//! daneben Ergebnis, Angaben mit Quelle und offene Stellen.
//!
//! Jede Änderung ist ein [`Vorgang`]. Grundriss und Werte zeigen sie zuerst
//! als Vorschau, „Übernehmen“ schreibt einen Schritt, Strg+Z nimmt ihn zurück.
use super::vorgang::Wechsel;
use super::*;
use crate::app::{bold, txt, Plan, HAUPT, INK, PAPER, RED, WHITE};
use crate::einstieg::Action;
use crate::kern::Doc;
use eframe::egui::*;

mod formular;
mod grundriss;
mod uebersicht;

pub(super) use formular::Formular;
pub(super) use grundriss::Blick;

/// Ergebnis zu genau einem Planstand und einem Entwurf.
struct Bild {
    revision: [u64; 2],
    dach: String,
    entwurf: Option<R<Vorgang>>,
    bisher: Option<R<Ergebnis>>,
    vorschau: Option<R<Wechsel>>,
}
impl Bild {
    /// Mit gültiger Vorschau deren Stand, sonst der übernommene.
    fn buch<'a>(&'a self, b: &'a Book) -> &'a Book {
        match &self.vorschau {
            Some(Ok(w)) => &w.book,
            _ => b,
        }
    }
    fn gezeigt(&self) -> Option<&Ergebnis> {
        match &self.vorschau {
            Some(Ok(w)) => w.ergebnis.as_ref(),
            _ => self.bisher.as_ref()?.as_ref().ok(),
        }
    }
}

#[derive(Default)]
pub(crate) struct Editor {
    pub open: bool,
    /// Kennung des bearbeiteten Dachs.
    pub(super) dach: String,
    /// Kennung der gewählten Fläche.
    pub(super) auswahl: Option<String>,
    pub(super) formular: Option<Formular>,
    pub(super) blick: Blick,
    bild: Option<Bild>,
    verwerfen: bool,
    fehler: String,
    /// Planstand nach dem letzten Schritt aus diesem Bereich.
    letzter: Option<[u64; 2]>,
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
    /// Klick im Grundriss. Mit offenem Formular setzt er Ecken oder die Lage
    /// einer Durchdringung, sonst wählt er eine Fläche.
    fn klick(&mut self, b: &Book, p: Pt) {
        if let Some(f) = &mut self.formular {
            f.klick(p);
            return;
        }
        let bereich = self.bild.as_ref().and_then(Bild::gezeigt).and_then(|e| e.aufteilung.an(p));
        self.auswahl = match (bereich, finden(b, &self.dach)) {
            (Some(Bereich::Feld(i)), Some(g)) => g.felder.get(i).map(|f| f.id.clone()),
            _ => None,
        };
    }
}

/// Was ein Klick im Bereich auslöst.
enum Tat {
    Formular(Box<Formular>),
    Waehlen(Option<String>),
    Dach(String),
    Klick(Pt),
    Uebernehmen,
    Verwerfen,
    Weiter,
    Zurueck,
    DachZeichnen,
    Entwaesserung,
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

impl Plan {
    fn gruendach_stand(&self) -> [u64; 2] {
        [self.revision.epoch(), self.revision.current()]
    }
    /// Öffnet den Bereich für ein Dach, ohne Angabe für das erste.
    pub(crate) fn gruendach_oeffnen(&mut self, dach: Option<&str>) {
        if self.gruendach.open {
            return;
        }
        if self.tech.pending() || self.proposal.is_some() {
            self.note("Zuerst die Planvorschau abschließen.", true);
            return;
        }
        // Ein schon begrüntes Dach zuerst.
        let erstes = || alle(&self.book).first().map(|g| g.dach.clone()).or_else(|| daecher(&self.book).first().map(|d| d.id.clone()));
        let dach = dach.map(str::to_string).or_else(erstes).unwrap_or_default();
        *self.gruendach = Editor { open: true, dach, ..Default::default() };
    }
    /// Prüfbild: Formular der ersten Fläche, der Streifen oder der ersten
    /// Durchdringung.
    pub(crate) fn gruendach_formular_probe(&mut self, was: usize) {
        let e = &mut self.gruendach;
        let d = super::dach(&self.book, &e.dach).ok();
        let g = finden(&self.book, &e.dach);
        e.formular = d.zip(g).and_then(|(d, g)| match was {
            0 => g.felder.first().map(|f| Formular::feld(d, f)),
            1 => Some(Formular::angaben(d, g)),
            _ => Some(Formular::durchdringung(g.durchdringungen.first())),
        });
    }
    /// Kontextmenü am Dach.
    pub(crate) fn kontext_gruendach(&mut self, ui: &mut Ui, ix: usize) {
        let Some(id) = daecher(&self.book).get(ix).map(|d| d.id.clone()) else { return };
        if crate::kontext::punkt(ui, "Begrünung …", "") {
            self.gruendach_oeffnen(Some(&id));
        }
    }

    /// Rechnet nur bei geändertem Plan oder Entwurf.
    fn gruendach_rechnen(&self, e: &mut Editor) {
        let revision = self.gruendach_stand();
        // Nach einer Rücknahme kann das Dach fehlen.
        if !daecher(&self.book).iter().any(|d| d.id == e.dach) {
            e.dach = daecher(&self.book).first().map(|d| d.id.clone()).unwrap_or_default();
        }
        let entwurf = e.formular.as_ref().map(|f| f.gelesen(&e.dach));
        if e.bild.as_ref().is_some_and(|b| b.revision == revision && b.dach == e.dach && b.entwurf == entwurf) {
            return;
        }
        let bisher = finden(&self.book, &e.dach).map(|g| auswerten(&self.book, g));
        let vorschau = entwurf.as_ref().map(|v| match v {
            Ok(v) => self.gruendach_pruefen(v),
            Err(f) => Err(f.clone()),
        });
        e.bild = Some(Bild { revision, dach: e.dach.clone(), entwurf, bisher, vorschau });
    }

    fn gruendach_tat(&mut self, c: &Context, e: &mut Editor, tat: Tat) -> R<()> {
        e.fehler.clear();
        match tat {
            Tat::Formular(f) => {
                e.verwerfen = false;
                e.formular = Some(*f);
            }
            Tat::Waehlen(id) => e.auswahl = id,
            Tat::Dach(id) => {
                if e.pending() {
                    return Err("Zuerst die Eingaben übernehmen oder verwerfen.".into());
                }
                e.beenden();
                e.auswahl = None;
                e.blick = Blick::default();
                e.dach = id;
            }
            Tat::Klick(p) => e.klick(&self.book, p),
            Tat::Uebernehmen => {
                self.gruendach_rechnen(e);
                let w = e.bild.take().and_then(|b| b.vorschau).ok_or("Die Angaben sind noch nicht vollständig.")??;
                self.gruendach_uebernehmen(w)?;
                e.beenden();
                e.letzter = Some(self.gruendach_stand());
            }
            Tat::Verwerfen => e.beenden(),
            Tat::Weiter => e.verwerfen = false,
            Tat::Zurueck => {
                self.history(false);
                e.letzter = None;
            }
            Tat::DachZeichnen => self.gehe_zu(c, Action::Palette(crate::rahmen::Werkzeug::Dach)),
            Tat::Entwaesserung => self.gehe_zu(c, Action::Entwaesserung),
            Tat::Schliessen => {}
        }
        Ok(())
    }

    /// Einmal je Bild.
    pub(crate) fn gruendach_ui(&mut self, c: &Context) {
        if !self.gruendach.open {
            return;
        }
        let mut e = std::mem::take(&mut self.gruendach);
        self.gruendach_rechnen(&mut e);
        let id = Id::new("gruendach");
        let zurueck = e.formular.is_none() && e.letzter == Some(self.gruendach_stand());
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
        if zurueck && !self.entry.open && !c.wants_keyboard_input() && c.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Z)) {
            tat = Some(Tat::Zurueck);
        }
        let zu = ende || matches!(tat, Some(Tat::Schliessen));
        if let Some(t) = tat {
            if let Err(f) = self.gruendach_tat(c, &mut e, t) {
                e.fehler = f;
            }
        }
        if zu {
            if e.pending() {
                e.verwerfen = true;
            } else {
                *e = Editor::default();
            }
        }
        self.gruendach = e;
    }
}

/// Kopf, darunter Grundriss und Spalte nebeneinander. Im schmalen Fenster
/// steht die Spalte unter dem Grundriss.
fn inhalt(ui: &mut Ui, c: &Context, u: &Umfeld, e: &mut Editor) -> Option<Tat> {
    const SPALTE: f32 = 400.;
    let tat = uebersicht::kopf(ui, c, u, e);
    ui.separator();
    if daecher(u.book).is_empty() {
        ui.add_space(12.);
        ui.label(bold("Es gibt noch kein Dach.", 16.));
        ui.label(txt("Eine Begrünung liegt auf einem Dach. Umriss, Neigung, Attika und Abläufe kommen von dort."));
        ui.add_space(8.);
        return if ui.add(knopf("Dach zeichnen", true)).clicked() { Some(Tat::DachZeichnen) } else { tat };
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
        return formular::zeigen(ui, h, u, e);
    }
    ScrollArea::vertical()
        .id_salt("gruendach-uebersicht")
        .max_height(h)
        .auto_shrink([false, false])
        .show(ui, |ui| uebersicht::zeigen(ui, u, e))
        .inner
}
