//! Arbeitsbereich „Dachsicherheit“: Dachaufsicht mit Bauteilen und offenen
//! Dachrändern, Grenzwerte mit Quelle und Ergebnis der Kontrolle.
//!
//! Jede Änderung ist ein [`Vorgang`]. Aufsicht und Spalte zeigen sie zuerst
//! als Vorschau. „Übernehmen“ schreibt einen Schritt, Strg+Z nimmt ihn zurück.
use super::ansicht::Belegt;
use super::flaeche::{abstand_plan, Haut, Rahmen};
use super::*;
use crate::app::{bold, txt, Plan, HAUPT, INK, PAPER, RED, WHITE};
use crate::baukoerper::dach::{daecher, linien, wand, Dach, Linie};
use crate::detail::Book;
use crate::einstieg::Action;
use crate::kern::Doc;
use eframe::egui::*;
use std::cell::RefCell;
use std::rc::Rc;

mod formular;
mod grundriss;
mod spalte;

pub(super) use formular::Formular;
pub(super) use grundriss::Blick;

/// Was in der Aufsicht oder in der Spalte gewählt ist.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) enum Auswahl {
    #[default]
    Nichts,
    /// Dachfläche nach Dachkennung, Teil und Traufkante.
    Flaeche(String, usize, usize),
    Bauteil(String),
}

/// Dach, wie es die Aufsicht zeichnet.
struct Dachbild {
    dach: Dach,
    haut: Haut,
    linien: Vec<Linie>,
}

/// Ergebnisse zu genau einem Planstand und einer Eingabe.
struct Bild {
    revision: [u64; 2],
    daecher: Vec<Dachbild>,
    bisher: Rc<Auswertung>,
    vorgang: Option<R<Vorgang>>,
    vorschau: Option<R<Wechsel>>,
    /// Freizuhaltende Flächen zum gezeigten Stand.
    belegt: Vec<Belegt>,
}
impl Bild {
    /// Mit gültiger Vorschau deren Ergebnis, sonst der übernommene Stand.
    fn gezeigt(&self) -> &Auswertung {
        match &self.vorschau {
            Some(Ok(w)) => &w.ergebnis,
            _ => &self.bisher,
        }
    }
    /// Oberste Dachfläche an dieser Stelle.
    fn flaeche(&self, p: Pt) -> Option<(String, usize, usize)> {
        self.daecher
            .iter()
            .filter_map(|d| d.haut.flaeche_an(p).map(|f| (d, f)))
            .max_by(|a, b| a.1.ebene.at(p).total_cmp(&b.1.ebene.at(p)))
            .map(|(d, f)| (d.dach.id.clone(), f.teil, f.kante))
    }
}

/// Bauteil im Umkreis `nah` um die Stelle. Punkte gehen vor Linien und diese
/// vor Wegen.
fn bauteil_an(a: &Auswertung, p: Pt, nah: f64) -> Option<String> {
    let naechstes = |v: Vec<(f64, &String)>| {
        v.into_iter().filter(|x| x.0 <= nah).min_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1.clone())
    };
    let kette = |v: &[Pt]| v.windows(2).map(|w| abstand_plan(p, w[0], w[1])).fold(f64::MAX, f64::min);
    let d = || a.daecher.iter();
    let punkte = d().flat_map(|d| &d.punkte).map(|x| (x.ort.dist(p), &x.id)).collect();
    naechstes(punkte)
        .or_else(|| {
            let mut v: Vec<(f64, &String)> = Vec::new();
            for d in d() {
                v.extend(d.seile.iter().map(|x| (kette(&x.ecken), &x.id)));
                v.extend(d.faenge.iter().map(|x| (abstand_plan(p, x.von, x.bis), &x.id)));
                for g in &d.gelaender {
                    v.extend(g.strecken.iter().map(|s| (abstand_plan(p, s.von, s.bis), &g.id)));
                }
            }
            naechstes(v)
        })
        .or_else(|| {
            let weg = |w: &&super::kontrolle::Wegstand| {
                w.baender.iter().any(|b| crate::baukoerper::dach::innen(b, p))
            };
            d().flat_map(|d| &d.wege).find(weg).map(|w| w.id.clone())
        })
}

#[derive(Default)]
pub(crate) struct Editor {
    pub open: bool,
    /// Letzte Auswertung für Zeichnung und Plan.
    pub(super) stand: RefCell<Option<([u64; 2], Rc<Auswertung>)>>,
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
    /// Klick in der Aufsicht. Im Formular setzt er Stellen, sonst wählt er ein
    /// Bauteil oder eine Dachfläche.
    fn klick(&mut self, p: Pt) {
        let Some(bild) = &self.bild else { return };
        // Etwa 12 Bildpunkte, höchstens ein halber Meter.
        let nah = (12. / self.blick.lage.1.max(1.) as f64).clamp(0.1, 0.5);
        if let Some(f) = &mut self.formular {
            f.klick(bild, p, nah);
            return;
        }
        self.auswahl = match bauteil_an(&bild.bisher, p, nah) {
            Some(id) => Auswahl::Bauteil(id),
            None => bild.flaeche(p).map_or(Auswahl::Nichts, |(d, t, k)| Auswahl::Flaeche(d, t, k)),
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
    DachZeichnen,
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
impl Umfeld<'_> {
    /// Dach, auf das sich Spalte und neue Bauteile beziehen: das gewählte,
    /// sonst das Dach des aktiven Geschosses.
    fn dach(&self, wahl: &Auswahl) -> Option<&Dach> {
        let b = self.book;
        let id = match wahl {
            Auswahl::Flaeche(d, ..) => Some(d),
            Auswahl::Bauteil(id) => b.dachsicherheit.bauteil(id).map(|t| &t.dach),
            Auswahl::Nichts => None,
        };
        let alle = daecher(b);
        alle.iter()
            .find(|d| Some(&d.id) == id)
            .or_else(|| alle.iter().find(|d| wand::ebene_von(b, d) == Some(b.index())))
            .or(alle.first())
    }
}

fn knopf(text: &str, haupt: bool) -> Button<'static> {
    Button::new(bold(text, 13.).color(if haupt { WHITE } else { INK }))
        .fill(if haupt { HAUPT } else { PAPER })
        .min_size(vec2(0., 36.))
        .corner_radius(9)
}

impl Plan {
    /// Öffnet den Bereich, mit Punkt gleich beim Bauteil oder der Dachfläche.
    pub(crate) fn dachsicherheit_oeffnen(&mut self, punkt: Option<Pt>) {
        if self.dachsicherheit.open {
            return;
        }
        if self.tech.pending() || self.proposal.is_some() {
            self.note("Zuerst die Planvorschau abschließen.", true);
            return;
        }
        let mut e = Editor { open: true, ..Default::default() };
        self.dachsicherheit_rechnen(&mut e);
        if let Some(p) = punkt {
            e.klick(p);
        }
        *self.dachsicherheit = e;
    }

    /// Öffnet das Formular eines vorhandenen Bauteils.
    pub(crate) fn dachsicherheit_bearbeiten(&mut self, id: &str) {
        if let Some(t) = self.book.dachsicherheit.bauteil(id) {
            self.dachsicherheit.auswahl = Auswahl::Bauteil(id.to_owned());
            self.dachsicherheit.formular = Some(Formular::bauteil(t));
        }
    }

    /// Kontextmenü am Dach.
    pub(crate) fn kontext_dachsicherheit(&mut self, ui: &mut Ui, punkt: Pt) {
        if crate::kontext::punkt(ui, "Dachsicherheit …", "") {
            self.dachsicherheit_oeffnen(Some(punkt));
        }
    }

    /// Rechnet nur bei geändertem Plan oder geänderter Eingabe.
    fn dachsicherheit_rechnen(&self, e: &mut Editor) {
        let revision = self.dachsicherheit_revision();
        let vorgang = e.formular.as_ref().map(Formular::gelesen);
        let alt = e.bild.take().filter(|b| b.revision == revision);
        if alt.as_ref().is_some_and(|b| b.vorgang == vorgang) {
            e.bild = alt;
            return;
        }
        let b = &self.book;
        let (bilder, bisher) = match alt {
            Some(b) => (b.daecher, b.bisher),
            None => {
                let bild = |d: &Dach| {
                    let haut = Haut::neu(d).ok()?;
                    let linien = linien(&haut.f);
                    Some(Dachbild { dach: d.clone(), haut, linien })
                };
                (daecher(b).iter().filter_map(bild).collect(), Rc::new(auswerten(&self.doc, b)))
            }
        };
        let vorschau = vorgang.as_ref().map(|v| match v {
            Ok(v) => self.dachsicherheit_pruefen(std::slice::from_ref(v)),
            Err(f) => Err(f.clone()),
        });
        let gezeigt = match &vorschau {
            Some(Ok(w)) => &w.book,
            _ => b,
        };
        let belegt = daecher(gezeigt).iter().flat_map(|d| belegte_flaechen(gezeigt, &d.id)).collect();
        e.bild = Some(Bild { revision, daecher: bilder, bisher, vorgang, vorschau, belegt });
    }

    /// Übernimmt genau die gezeigte Vorschau als einen Schritt.
    fn dachsicherheit_vorschau_uebernehmen(&mut self, e: &mut Editor) -> R<()> {
        self.dachsicherheit_rechnen(e);
        let Some(Bild { vorgang: Some(Ok(v)), vorschau: Some(w), .. }) = e.bild.take() else {
            return Err("Die Angaben sind noch nicht vollständig.".into());
        };
        self.dachsicherheit_uebernehmen(w?)?;
        e.beenden();
        match v {
            Vorgang::Bauteil { bauteil } => e.auswahl = Auswahl::Bauteil(bauteil.id),
            Vorgang::Entfernen { .. } => e.auswahl = Auswahl::Nichts,
            _ => {}
        }
        e.letzter = Some(self.dachsicherheit_revision());
        Ok(())
    }

    fn dachsicherheit_tat(&mut self, c: &Context, e: &mut Editor, tat: Tat) -> R<()> {
        e.fehler.clear();
        match tat {
            Tat::Formular(f) => {
                e.verwerfen = false;
                e.formular = Some(*f);
            }
            Tat::Waehlen(a) => e.auswahl = a,
            Tat::Klick(p) => e.klick(p),
            Tat::Uebernehmen => self.dachsicherheit_vorschau_uebernehmen(e)?,
            Tat::Verwerfen => e.beenden(),
            Tat::Weiter => e.verwerfen = false,
            Tat::Zurueck => {
                self.history(false);
                e.auswahl = Auswahl::Nichts;
                e.letzter = None;
            }
            Tat::DachZeichnen => self.gehe_zu(c, Action::Palette(crate::rahmen::Werkzeug::Dach)),
            Tat::Schliessen => {}
        }
        Ok(())
    }

    /// Einmal je Bild.
    pub(crate) fn dachsicherheit_ui(&mut self, c: &Context) {
        if !self.dachsicherheit.open {
            return;
        }
        let mut e = std::mem::take(&mut self.dachsicherheit);
        self.dachsicherheit_rechnen(&mut e);
        let id = Id::new("dachsicherheit");
        let zurueck = e.formular.is_none() && e.letzter == Some(self.dachsicherheit_revision());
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
            if let Err(f) = self.dachsicherheit_tat(c, &mut e, t) {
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
        self.dachsicherheit = e;
    }
}

/// Kopf, darunter Aufsicht und Spalte nebeneinander. Im schmalen Fenster
/// steht die Spalte unter der Aufsicht.
fn inhalt(ui: &mut Ui, c: &Context, u: &Umfeld, e: &mut Editor) -> Option<Tat> {
    const SPALTE: f32 = 400.;
    let mut tat = spalte::kopf(ui, c, u, e);
    ui.separator();
    if daecher(u.book).is_empty() {
        ui.add_space(12.);
        ui.label(bold("Im Projekt gibt es noch kein Dach.", 16.));
        ui.label(txt("Dachflächen, Dachränder und Gauben kommen aus dem Dachmodell."));
        ui.add_space(8.);
        if ui.add(knopf("Dach zeichnen", true)).clicked() {
            tat = Some(Tat::DachZeichnen);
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
            .id_salt("dachsicherheit-spalte")
            .max_height(h)
            .auto_shrink([false, false])
            .show(ui, |ui| spalte::zeigen(ui, u, e))
            .inner
    }
}
