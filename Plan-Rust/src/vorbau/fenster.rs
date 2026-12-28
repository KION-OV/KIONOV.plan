//! Arbeitsbereich „Vordächer und Wintergärten“: Grundriss des aktiven
//! Geschosses, Angaben und Ergebnisse je Vorbau.
//!
//! Jede Änderung ist ein [`Vorgang`]. Grundriss und Spalte zeigen sie zuerst
//! als Vorschau. „Übernehmen“ schreibt einen Schritt, Strg+Z nimmt ihn zurück.
use super::geometrie::Flucht;
use super::*;
use crate::app::{bold, txt, Plan, HAUPT, INK, PAPER, RED, WHITE};
use crate::baukoerper::dach::innen;
use crate::einstieg::Action;
use eframe::egui::*;
use std::cell::RefCell;
use std::rc::Rc;

mod formular;
mod grundriss;
mod spalte;

pub(super) use formular::Formular;
pub(super) use grundriss::Blick;

/// Stelle an einer Wand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Stelle {
    pub wand: u32,
    pub seite: Wandseite,
    /// Weg ab dem Anfang der Wandachse, auf ganze Zentimeter.
    pub mitte: f64,
}

/// Was im Grundriss oder in der Spalte gewählt ist.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) enum Auswahl {
    #[default]
    Nichts,
    Wand(Stelle),
    Vorbau(String),
}

/// Ergebnisse zu genau einem Planstand und einer Eingabe.
struct Bild {
    revision: [u64; 2],
    /// Plan des Geschosses ohne Maßlinien.
    plan: Rc<Doc>,
    ebene: usize,
    bisher: Rc<Vec<Stand>>,
    vorgang: Option<R<Vorgang>>,
    vorschau: Option<R<Wechsel>>,
    /// Lesbares, aber abgelehntes Vordach, damit der Grundriss es zeigt.
    abgelehnt: Option<Vec<Stand>>,
}
impl Bild {
    /// Mit gültiger Vorschau deren Ergebnis, sonst der übernommene Stand.
    fn gezeigt(&self) -> &[Stand] {
        match (&self.vorschau, &self.abgelehnt) {
            (Some(Ok(w)), _) => &w.ergebnis,
            (_, Some(a)) => a,
            _ => &self.bisher,
        }
    }
    /// Nächste Wand mit der Seite, auf der der Punkt liegt.
    fn stelle(&self, p: Pt) -> Option<Stelle> {
        let weg = |w: &Item| {
            let (l, d) = (w.a.dist(w.b), p - w.a);
            let u = (w.b - w.a) * l.max(1e-9).recip();
            let s = (d.x * u.x + d.y * u.y).clamp(0., l);
            (s, d.y * u.x - d.x * u.y, (w.a + u * s).dist(p))
        };
        let waende = self.plan.items.iter().filter(|w| w.kind == Kind::Wall && w.a.dist(w.b) > 0.01);
        let nah = waende.map(|w| (w, weg(w))).filter(|(w, x)| x.2 <= w.thick * 0.5 + 0.4);
        let (w, (s, quer, _)) = nah.min_by(|a, b| a.1 .2.total_cmp(&b.1 .2))?;
        let seite = if quer >= 0. { Wandseite::Plus } else { Wandseite::Minus };
        Some(Stelle { wand: w.id, seite, mitte: (s * 100.).round() / 100. })
    }
}

#[derive(Default)]
pub(crate) struct Editor {
    pub open: bool,
    /// Letzte Auswertung für Zeichnung und Plan.
    pub(super) stand: RefCell<Option<([u64; 2], Rc<Vec<Stand>>)>>,
    pub(super) auswahl: Auswahl,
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
    /// Klick im Grundriss. Im Formular setzt er Wand, Seite und Mitte, sonst
    /// wählt er einen Vorbau oder eine Stelle an einer Wand.
    fn klick(&mut self, p: Pt) {
        let Some(bild) = &self.bild else { return };
        let stelle = bild.stelle(p);
        if let Some(f) = &mut self.formular {
            if let Some(s) = stelle {
                f.stelle_waehlen(s);
            }
            return;
        }
        // Eine Wand unter einem Vordach bleibt wählbar, daneben zählt der
        // Vorbau.
        let treffer = bild.bisher.iter().find(|s| s.ebene == Some(bild.ebene) && innen(&s.umriss, p));
        self.auswahl = match (treffer, stelle) {
            (Some(s), _) => Auswahl::Vorbau(s.id.clone()),
            (None, Some(s)) => Auswahl::Wand(s),
            (None, None) => Auswahl::Nichts,
        };
    }
}

/// Was ein Klick im Bereich auslöst.
enum Tat {
    Formular(Box<Formular>),
    Waehlen(Auswahl),
    Klick(Pt),
    Uebernehmen,
    Verwerfen,
    Weiter,
    Zurueck,
    WandZeichnen,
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
    /// Öffnet den Bereich, mit Punkt gleich an dieser Stelle.
    pub(crate) fn vorbau_oeffnen(&mut self, punkt: Option<Pt>) {
        if self.vorbau.open {
            return;
        }
        if self.tech.pending() || self.proposal.is_some() {
            self.note("Zuerst die Planvorschau abschließen.", true);
            return;
        }
        let mut e = Editor { open: true, ..Default::default() };
        self.vorbau_rechnen(&mut e);
        if let Some(p) = punkt {
            e.klick(p);
        }
        *self.vorbau = e;
    }

    /// Öffnet das Formular für einen neuen Vorbau an dieser Stelle der Wand.
    pub(crate) fn vorbau_ansetzen(&mut self, art: Art, punkt: Pt) {
        self.vorbau_oeffnen(Some(punkt));
        if !self.vorbau.open {
            return;
        }
        let stelle = self.vorbau.bild.as_ref().and_then(|b| b.stelle(punkt));
        let id = crate::baukoerper::uid();
        self.vorbau.formular = Some(Formular::frisch(id, &self.book, art, stelle));
    }

    /// Öffnet das Formular eines vorhandenen Vorbaus.
    pub(crate) fn vorbau_bearbeiten(&mut self, id: &str) {
        match Formular::vorhanden(&self.doc, &self.book, id) {
            Ok(f) => {
                self.vorbau_oeffnen(None);
                if self.vorbau.open {
                    self.vorbau.formular = Some(f);
                    self.vorbau.auswahl = Auswahl::Vorbau(id.into());
                }
            }
            Err(f) => self.note(f, true),
        }
    }

    /// Kontextmenü an einer Wand.
    pub(crate) fn kontext_vorbauten(&mut self, ui: &mut Ui, punkt: Pt) {
        if crate::kontext::punkt(ui, "Vordach ansetzen …", "") {
            self.vorbau_ansetzen(Art::Vordach, punkt);
        }
        if crate::kontext::punkt(ui, "Wintergarten anbauen …", "") {
            self.vorbau_ansetzen(Art::Wintergarten, punkt);
        }
    }
    /// Kontextmenü an einem Vorbau, nach seiner Nummer in der Auswertung.
    pub(crate) fn kontext_vorbau(&mut self, ui: &mut Ui, ix: usize) {
        let Some((id, name)) = self.vorbau_stand().get(ix).map(|s| (s.id.clone(), s.name.clone())) else {
            return;
        };
        ui.label(bold(name, 13.));
        if crate::kontext::punkt(ui, "Vorbau bearbeiten …", "") {
            self.vorbau_bearbeiten(&id);
        }
        if crate::kontext::punkt(ui, "Vorbau entfernen", "") {
            if let Err(f) = self.vorbau_setzen(&[Vorgang::Entfernen { id }]) {
                self.note(f, true);
            }
        }
    }

    /// Rechnet nur bei geändertem Plan oder geänderter Eingabe.
    fn vorbau_rechnen(&self, e: &mut Editor) {
        let revision = self.vorbau_revision();
        let vorgang = e.formular.as_ref().map(Formular::gelesen);
        let alt = e.bild.take().filter(|b| b.revision == revision);
        if alt.as_ref().is_some_and(|b| b.vorgang == vorgang) {
            e.bild = alt;
            return;
        }
        let (plan, bisher) = match alt {
            Some(b) => (b.plan, b.bisher),
            None => (Rc::new(ohne_masse(&self.doc)), Rc::new(auswerten(&self.doc, &self.book))),
        };
        let vorschau = vorgang.as_ref().map(|v| match v {
            Ok(v) => self.vorbau_pruefen(std::slice::from_ref(v)),
            Err(f) => Err(f.clone()),
        });
        let abgelehnt = match (&vorgang, &vorschau) {
            (Some(Ok(Vorgang::VordachSetzen { vordach })), Some(Err(_))) if vordach.pruefe().is_ok() => {
                let mut b = self.book.clone();
                b.vorbauten.vordaecher.retain(|x| x.id != vordach.id);
                b.vorbauten.vordaecher.push(vordach.clone());
                Some(auswerten(&self.doc, &b))
            }
            _ => None,
        };
        e.bild = Some(Bild { revision, plan, ebene: self.book.index(), bisher, vorgang, vorschau, abgelehnt });
    }

    /// Übernimmt genau die gezeigte Vorschau als einen Schritt.
    fn vorbau_vorschau_uebernehmen(&mut self, e: &mut Editor) -> R<()> {
        self.vorbau_rechnen(e);
        let Some(Bild { vorgang: Some(Ok(v)), vorschau: Some(w), .. }) = e.bild.take() else {
            return Err("Die Angaben sind noch nicht vollständig.".into());
        };
        self.vorbau_uebernehmen(w?)?;
        e.beenden();
        e.auswahl = match &v {
            Vorgang::Entfernen { .. } => Auswahl::Nichts,
            v => Auswahl::Vorbau(v.kennung().into()),
        };
        e.letzter = Some(self.vorbau_revision());
        Ok(())
    }

    fn vorbau_tat(&mut self, c: &Context, e: &mut Editor, tat: Tat) -> R<()> {
        e.fehler.clear();
        match tat {
            Tat::Formular(f) => {
                e.verwerfen = false;
                e.formular = Some(*f);
            }
            Tat::Waehlen(a) => e.auswahl = a,
            Tat::Klick(p) => e.klick(p),
            Tat::Uebernehmen => self.vorbau_vorschau_uebernehmen(e)?,
            Tat::Verwerfen => e.beenden(),
            Tat::Weiter => e.verwerfen = false,
            Tat::Zurueck => {
                self.history(false);
                e.auswahl = Auswahl::Nichts;
                e.letzter = None;
            }
            Tat::WandZeichnen => self.gehe_zu(c, Action::Palette(crate::rahmen::Werkzeug::Wand)),
            Tat::Schliessen => {}
        }
        Ok(())
    }

    /// Einmal je Bild.
    pub(crate) fn vorbau_ui(&mut self, c: &Context) {
        if !self.vorbau.open {
            return;
        }
        let mut e = std::mem::take(&mut self.vorbau);
        self.vorbau_rechnen(&mut e);
        let id = Id::new("vorbauten");
        let zurueck = e.formular.is_none() && e.letzter == Some(self.vorbau_revision());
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
            if let Err(f) = self.vorbau_tat(c, &mut e, t) {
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
        self.vorbau = e;
    }
}

/// Maßlinien liegen sonst über den Vorbauten.
fn ohne_masse(doc: &Doc) -> Doc {
    let mut plan = doc.clone();
    plan.items.retain(|i| i.kind != Kind::Dim);
    plan
}

/// Kopf, darunter Grundriss und Spalte nebeneinander. Im schmalen Fenster
/// steht die Spalte unter dem Grundriss.
fn inhalt(ui: &mut Ui, c: &Context, u: &Umfeld, e: &mut Editor) -> Option<Tat> {
    const SPALTE: f32 = 400.;
    let mut tat = spalte::kopf(ui, c, u, e);
    ui.separator();
    if !u.doc.items.iter().any(|i| i.kind == Kind::Wall) && u.book.vorbauten.is_empty() {
        ui.add_space(12.);
        ui.label(bold("In diesem Geschoss gibt es noch keine Wand.", 16.));
        ui.label(txt("Vordächer und Wintergärten sitzen an der Außenseite einer Wand."));
        ui.add_space(8.);
        if ui.add(knopf("Wand zeichnen", true)).clicked() {
            tat = Some(Tat::WandZeichnen);
        }
        return tat;
    }
    let neu = if u.w < 860. {
        // Ein Formular braucht im schmalen Fenster mehr Platz.
        let anteil = if e.formular.is_some() { 0.34 } else { 0.42 };
        let oben = vec2(u.w, (u.h * anteil).max(130.));
        let unten = (u.h - oben.y - 12.).max(170.);
        let plan = teil(ui, oben, |ui| grundriss::zeigen(ui, oben, u, e));
        teil(ui, vec2(u.w, unten), |ui| rechts(ui, unten, u, e)).or(plan)
    } else {
        ui.horizontal_top(|ui| {
            let links = vec2(u.w - SPALTE - 32., u.h);
            let plan = teil(ui, links, |ui| grundriss::zeigen(ui, links, u, e));
            ui.add_space(12.);
            teil(ui, vec2(SPALTE, u.h), |ui| rechts(ui, u.h, u, e)).or(plan)
        })
        .inner
    };
    if !e.fehler.is_empty() {
        ui.label(RichText::new(e.fehler.as_str()).size(14.).color(RED));
    }
    tat.or(neu)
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
            .id_salt("vorbau-spalte")
            .max_height(h)
            .auto_shrink([false, false])
            .show(ui, |ui| spalte::zeigen(ui, u, e))
            .inner
    }
}
