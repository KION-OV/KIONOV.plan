//! Arbeitsbereich „Solaranlage“: Dachaufsicht mit Modulfeldern, Angaben mit
//! Quelle und Ergebnisse je Feld.
//!
//! Jede Änderung ist ein [`Vorgang`]. Aufsicht und Spalte zeigen sie zuerst
//! als Vorschau. „Übernehmen“ schreibt einen Schritt, Strg+Z nimmt ihn zurück.
use super::schatten::{schatten, Schatten};
use super::*;
use crate::app::{bold, txt, Plan, HAUPT, INK, PAPER, RED, WHITE};
use crate::baukoerper::dach::{daecher, innen, linien, Dach, Flaeche, Linie};
use crate::detail::Book;
use crate::einstieg::Action;
use crate::kern::{Doc, Pt};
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
    /// Modulfeld und darin gewählte Module.
    Feld(String, Vec<[u32; 2]>),
}

/// Dach, wie es die Aufsicht zeichnet.
struct Dachbild {
    id: String,
    flaechen: Vec<Flaeche>,
    linien: Vec<Linie>,
    /// Öffnung und Name je Gaube.
    gauben: Vec<([Pt; 4], &'static str)>,
    ablaeufe: Vec<(Pt, String)>,
}
impl Dachbild {
    fn neu(d: &Dach) -> Self {
        let f = d.flaechen().unwrap_or_default();
        Self {
            id: d.id.clone(),
            linien: linien(&f),
            flaechen: f,
            gauben: d.gauben.iter().filter_map(|g| Some((g.rahmen(d).ok()?.ecken(), g.art.titel()))).collect(),
            ablaeufe: d.ablaeufe.iter().map(|a| (a.ort, a.name.clone())).collect(),
        }
    }
    /// Oberste Dachfläche an dieser Stelle.
    fn flaeche(&self, p: Pt) -> Option<&Flaeche> {
        let f = self.flaechen.iter().filter(|f| innen(&f.ring, p));
        f.max_by(|a, b| a.ebene.at(p).total_cmp(&b.ebene.at(p)))
    }
}

/// Ergebnisse zu genau einem Planstand und einer Eingabe.
struct Bild {
    revision: [u64; 2],
    daecher: Vec<Dachbild>,
    bisher: Rc<Auswertung>,
    /// Besonnung der übernommenen Belegung, `None` ohne Modulfeld.
    schatten: Option<R<Schatten>>,
    vorgang: Option<R<Vorgang>>,
    vorschau: Option<R<Wechsel>>,
}
impl Bild {
    /// Mit gültiger Vorschau deren Ergebnis, sonst der übernommene Stand.
    fn gezeigt(&self) -> &Auswertung {
        match &self.vorschau {
            Some(Ok(w)) => &w.ergebnis,
            _ => &self.bisher,
        }
    }
    fn book<'a>(&'a self, b: &'a Book) -> &'a Book {
        match &self.vorschau {
            Some(Ok(w)) => &w.book,
            _ => b,
        }
    }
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
    /// Schatten am 21. Dezember in der Aufsicht.
    pub(super) schatten_zeigen: bool,
    /// Abschnitt, bei dem die Spalte bis zur ersten Handlung steht.
    pub(super) ziel: Option<&'static str>,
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
    /// Klick in der Aufsicht. Im Formular wählt er die Dachfläche, sonst ein
    /// Modul oder eine Dachfläche.
    fn klick(&mut self, p: Pt) {
        let Some(bild) = &self.bild else { return };
        let flaeche = bild
            .daecher
            .iter()
            .filter_map(|d| d.flaeche(p).map(|f| (d.id.clone(), f)))
            .max_by(|a, b| a.1.ebene.at(p).total_cmp(&b.1.ebene.at(p)))
            .map(|(id, f)| (id, f.teil, f.kante));
        if let Some(f) = &mut self.formular {
            if let Some((dach, teil, kante)) = flaeche {
                f.flaeche_waehlen(dach, teil, kante);
            }
            return;
        }
        let modul = bild.bisher.felder.iter().find_map(|f| {
            let x = f.plaetze.iter().find(|x| innen(&x.ecken, p))?;
            Some((f.id.clone(), x.platz))
        });
        self.auswahl = match (modul, std::mem::take(&mut self.auswahl)) {
            // Weitere Klicks im selben Feld wählen Module dazu oder ab.
            (Some((id, platz)), Auswahl::Feld(feld, mut plaetze)) if feld == id => {
                match plaetze.iter().position(|x| *x == platz) {
                    Some(i) => {
                        plaetze.remove(i);
                    }
                    None => plaetze.push(platz),
                }
                Auswahl::Feld(id, plaetze)
            }
            (Some((id, platz)), _) => Auswahl::Feld(id, vec![platz]),
            (None, _) => flaeche.map_or(Auswahl::Nichts, |(d, t, k)| Auswahl::Flaeche(d, t, k)),
        };
    }
}

/// Was ein Klick im Bereich auslöst.
enum Tat {
    Formular(Box<Formular>),
    Waehlen(Auswahl),
    Klick(Pt),
    /// Ein einfacher Schritt ohne Formular.
    Sofort(Vorgang),
    Uebernehmen,
    Verwerfen,
    Weiter,
    Zurueck,
    Schatten(bool),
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

fn knopf(text: &str, haupt: bool) -> Button<'static> {
    Button::new(bold(text, 13.).color(if haupt { WHITE } else { INK }))
        .fill(if haupt { HAUPT } else { PAPER })
        .min_size(vec2(0., 36.))
        .corner_radius(9)
}

impl Plan {
    /// Öffnet den Bereich, mit Punkt gleich bei der Dachfläche oder dem Modul.
    pub(crate) fn solar_oeffnen(&mut self, punkt: Option<Pt>) {
        if self.solar.open {
            return;
        }
        if self.tech.pending() || self.proposal.is_some() {
            self.note("Zuerst die Planvorschau abschließen.", true);
            return;
        }
        let mut e = Editor { open: true, ..Default::default() };
        self.solar_rechnen(&mut e);
        if let Some(p) = punkt {
            e.klick(p);
        }
        *self.solar = e;
    }

    /// Öffnet das Formular eines vorhandenen Felds.
    pub(crate) fn solar_bearbeiten(&mut self, id: &str) {
        if let Some(f) = self.book.solar.feld(id) {
            self.solar.formular = Some(Formular::feld(f));
        }
    }

    /// Schaltet den Schatten am 21. Dezember in der Aufsicht ein.
    pub(crate) fn solar_schatten_zeigen(&mut self) {
        self.solar.schatten_zeigen = true;
    }
    /// Blättert die Spalte einmal bis zu diesem Abschnitt.
    pub(crate) fn solar_blaettern(&mut self, abschnitt: &'static str) {
        self.solar.ziel = Some(abschnitt);
    }
    /// Öffnet das Formular eines vorhandenen Strangs.
    pub(crate) fn solar_strang_bearbeiten(&mut self, id: &str) {
        if let Some(x) = self.book.solar.straenge.iter().find(|x| x.id == *id) {
            self.solar.formular = Some(Formular::strang(x));
        }
    }

    /// Kontextmenü am Dach.
    pub(crate) fn kontext_solar(&mut self, ui: &mut Ui, punkt: Pt) {
        if crate::kontext::punkt(ui, "Solaranlage …", "") {
            self.solar_oeffnen(Some(punkt));
        }
    }

    /// Rechnet nur bei geändertem Plan oder geänderter Eingabe.
    fn solar_rechnen(&self, e: &mut Editor) {
        let revision = self.solar_revision();
        let vorgang = e.formular.as_ref().map(|f| f.gelesen(&self.book));
        let alt = e.bild.take().filter(|b| b.revision == revision);
        if alt.as_ref().is_some_and(|b| b.vorgang == vorgang) {
            e.bild = alt;
            return;
        }
        let (daecher, bisher, schatten) = match alt {
            Some(b) => (b.daecher, b.bisher, b.schatten),
            None => {
                let a = Rc::new(auswerten(&self.book));
                let s = (!a.felder.is_empty()).then(|| schatten(&self.book, &a));
                (daecher(&self.book).iter().map(Dachbild::neu).collect(), a, s)
            }
        };
        let vorschau = vorgang.as_ref().map(|v| match v {
            Ok(v) => self.solar_pruefen(std::slice::from_ref(v)),
            Err(f) => Err(f.clone()),
        });
        e.bild = Some(Bild { revision, daecher, bisher, schatten, vorgang, vorschau });
    }

    /// Übernimmt genau die gezeigte Vorschau als einen Schritt.
    fn solar_vorschau_uebernehmen(&mut self, e: &mut Editor) -> R<()> {
        self.solar_rechnen(e);
        let Some(Bild { vorgang: Some(Ok(v)), vorschau: Some(w), .. }) = e.bild.take() else {
            return Err("Die Angaben sind noch nicht vollständig.".into());
        };
        self.solar_uebernehmen(w?)?;
        e.beenden();
        match v {
            Vorgang::Feld { id, .. } | Vorgang::Belegen { id } | Vorgang::Bereinigen { id } => {
                e.auswahl = Auswahl::Feld(id, Vec::new())
            }
            Vorgang::FeldEntfernen { .. } => e.auswahl = Auswahl::Nichts,
            _ => {}
        }
        e.letzter = Some(self.solar_revision());
        Ok(())
    }

    fn solar_tat(&mut self, c: &Context, e: &mut Editor, tat: Tat) -> R<()> {
        e.fehler.clear();
        e.ziel = None;
        match tat {
            Tat::Formular(f) => {
                e.verwerfen = false;
                e.formular = Some(*f);
            }
            Tat::Waehlen(a) => e.auswahl = a,
            Tat::Klick(p) => e.klick(p),
            Tat::Sofort(v) => {
                self.solar_setzen(std::slice::from_ref(&v))?;
                if let Auswahl::Feld(_, plaetze) = &mut e.auswahl {
                    plaetze.clear();
                }
                e.letzter = Some(self.solar_revision());
            }
            Tat::Uebernehmen => self.solar_vorschau_uebernehmen(e)?,
            Tat::Verwerfen => e.beenden(),
            Tat::Weiter => e.verwerfen = false,
            Tat::Zurueck => {
                self.history(false);
                e.auswahl = Auswahl::Nichts;
                e.letzter = None;
            }
            Tat::Schatten(an) => e.schatten_zeigen = an,
            Tat::DachZeichnen => self.gehe_zu(c, Action::Palette(crate::rahmen::Werkzeug::Dach)),
            Tat::Schliessen => {}
        }
        Ok(())
    }

    /// Einmal je Bild.
    pub(crate) fn solar_ui(&mut self, c: &Context) {
        if !self.solar.open {
            return;
        }
        let mut e = std::mem::take(&mut self.solar);
        self.solar_rechnen(&mut e);
        let id = Id::new("solaranlage");
        let zurueck = e.formular.is_none() && e.letzter == Some(self.solar_revision());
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
            if let Err(f) = self.solar_tat(c, &mut e, t) {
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
        self.solar = e;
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
        ui.label(txt("Dachflächen, Neigung, Gauben und Abläufe kommen aus dem Dachmodell."));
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
            .id_salt("solar-spalte")
            .max_height(h)
            .auto_shrink([false, false])
            .show(ui, |ui| spalte::zeigen(ui, u, e))
            .inner
    }
}
