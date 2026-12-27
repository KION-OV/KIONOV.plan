//! Arbeitsbereich „Flachdachgefälle“: Gefälleplan mit Notwegen, daneben
//! Dicken, Anschlusshöhe, Anstau mit Rechenweg und offene Stellen.
//!
//! Jede Änderung ist ein [`Vorgang`]. Plan und Werte zeigen sie zuerst als
//! Vorschau, „Übernehmen“ schreibt einen Schritt, Strg+Z nimmt ihn zurück.
use super::vorgang::Wechsel;
use super::*;
use crate::app::{bold, txt, Plan, HAUPT, INK, PAPER, RED, WHITE};
use crate::einstieg::Action;
use crate::kern::Doc;
use eframe::egui::*;

mod formular;
mod gefaelleplan;
mod uebersicht;

pub(super) use formular::Formular;
pub(super) use gefaelleplan::Blick;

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
    /// Kennung des gewählten Notwegs.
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
    /// Klick im Plan. Mit offenem Formular setzt er die Lage des Notwegs,
    /// sonst wählt er einen Notweg.
    fn klick(&mut self, b: &Book, p: Pt) {
        if let Some(f) = &mut self.formular {
            f.klick(p);
            return;
        }
        let weite = 14. / f64::from(self.blick.lage.1.max(1.));
        let wege = finden(b, &self.dach).map_or(&[][..], |g| &g.notwege);
        let naechster = wege.iter().min_by(|x, y| x.ort.dist(p).total_cmp(&y.ort.dist(p)));
        self.auswahl = naechster.filter(|w| w.ort.dist(p) < weite.max(0.3)).map(|w| w.id.clone());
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
/// Ein Dach, das eine Gefälledämmung haben kann.
fn flach(d: &Dach) -> bool {
    d.dachtyp().flach && d.neigung() <= 5.
}

impl Plan {
    fn flachdach_stand(&self) -> [u64; 2] {
        [self.revision.epoch(), self.revision.current()]
    }
    /// Öffnet den Bereich für ein Dach, ohne Angabe für das erste passende.
    pub(crate) fn flachdach_oeffnen(&mut self, dach: Option<&str>) {
        if self.flachdach.open {
            return;
        }
        if self.tech.pending() || self.proposal.is_some() {
            self.note("Zuerst die Planvorschau abschließen.", true);
            return;
        }
        let liste = daecher(&self.book);
        // Zuerst ein Dach mit Gefälledämmung, dann ein flaches.
        let erstes = || {
            let mit = self.book.flachdach.daecher.iter().find(|g| liste.iter().any(|d| d.id == g.dach)).map(|g| g.dach.clone());
            mit.or_else(|| liste.iter().find(|d| flach(d)).or(liste.first()).map(|d| d.id.clone()))
        };
        let dach = dach.map(str::to_string).or_else(erstes).unwrap_or_default();
        *self.flachdach = Editor { open: true, dach, ..Default::default() };
    }
    /// Prüfbild: Formular des ersten Notwegs.
    pub(crate) fn flachdach_formular_probe(&mut self) {
        let w = finden(&self.book, &self.flachdach.dach).and_then(|g| g.notwege.first());
        self.flachdach.formular = w.map(|w| Formular::notweg(Some(w)));
    }
    /// Kontextmenü am Dach.
    pub(crate) fn kontext_flachdach(&mut self, ui: &mut Ui, ix: usize) {
        let Some(id) = daecher(&self.book).get(ix).filter(|d| flach(d)).map(|d| d.id.clone()) else { return };
        if crate::kontext::punkt(ui, "Gefälle und Notentwässerung …", "") {
            self.flachdach_oeffnen(Some(&id));
        }
    }

    /// Rechnet nur bei geändertem Plan oder Entwurf.
    fn flachdach_rechnen(&self, e: &mut Editor) {
        let revision = self.flachdach_stand();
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
            Ok(v) => self.flachdach_pruefen(v),
            Err(f) => Err(f.clone()),
        });
        e.bild = Some(Bild { revision, dach: e.dach.clone(), entwurf, bisher, vorschau });
    }

    fn flachdach_tat(&mut self, c: &Context, e: &mut Editor, tat: Tat) -> R<()> {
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
                self.flachdach_rechnen(e);
                let w = e.bild.take().and_then(|b| b.vorschau).ok_or("Die Angaben sind noch nicht vollständig.")??;
                self.flachdach_uebernehmen(w)?;
                e.beenden();
                e.letzter = Some(self.flachdach_stand());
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
    pub(crate) fn flachdach_ui(&mut self, c: &Context) {
        if !self.flachdach.open {
            return;
        }
        let mut e = std::mem::take(&mut self.flachdach);
        self.flachdach_rechnen(&mut e);
        let id = Id::new("flachdach");
        let zurueck = e.formular.is_none() && e.letzter == Some(self.flachdach_stand());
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
            if let Err(f) = self.flachdach_tat(c, &mut e, t) {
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
        self.flachdach = e;
    }
}

/// Kopf, darunter Plan und Spalte nebeneinander. Im schmalen Fenster steht
/// die Spalte unter dem Plan.
fn inhalt(ui: &mut Ui, c: &Context, u: &Umfeld, e: &mut Editor) -> Option<Tat> {
    const SPALTE: f32 = 420.;
    let tat = uebersicht::kopf(ui, c, u, e);
    ui.separator();
    if daecher(u.book).is_empty() {
        ui.add_space(12.);
        ui.label(bold("Es gibt noch kein Dach.", 16.));
        ui.label(txt("Die Gefälledämmung liegt auf einem Flachdach. Umriss, Attika und Abläufe kommen von dort."));
        ui.add_space(8.);
        return if ui.add(knopf("Dach zeichnen", true)).clicked() { Some(Tat::DachZeichnen) } else { tat };
    }
    let neu = if u.w < 860. {
        // Ein Formular braucht im schmalen Fenster mehr Platz.
        let anteil = if e.formular.is_some() { 0.34 } else { 0.42 };
        let oben = vec2(u.w, (u.h * anteil).max(130.));
        let unten = (u.h - oben.y - 12.).max(170.);
        let plan = bereich(ui, oben, |ui| gefaelleplan::zeigen(ui, oben, u, e));
        bereich(ui, vec2(u.w, unten), |ui| spalte(ui, unten, e, u)).or(plan)
    } else {
        ui.horizontal_top(|ui| {
            let links = vec2(u.w - SPALTE - 32., u.h);
            let plan = bereich(ui, links, |ui| gefaelleplan::zeigen(ui, links, u, e));
            ui.add_space(12.);
            bereich(ui, vec2(SPALTE, u.h), |ui| spalte(ui, u.h, e, u)).or(plan)
        })
        .inner
    };
    if !e.fehler.is_empty() {
        ui.label(RichText::new(e.fehler.as_str()).size(14.).color(RED));
    }
    tat.or(neu)
}

fn bereich<T>(ui: &mut Ui, groesse: Vec2, add: impl FnOnce(&mut Ui) -> T) -> T {
    ui.allocate_ui_with_layout(groesse, Layout::top_down(Align::Min), |ui| {
        ui.set_width(groesse.x);
        add(ui)
    })
    .inner
}

fn spalte(ui: &mut Ui, h: f32, e: &mut Editor, u: &Umfeld) -> Option<Tat> {
    if e.formular.is_some() {
        return formular::zeigen(ui, h, e);
    }
    ScrollArea::vertical()
        .id_salt("flachdach-uebersicht")
        .max_height(h)
        .auto_shrink([false, false])
        .show(ui, |ui| uebersicht::zeigen(ui, u, e))
        .inner
}
