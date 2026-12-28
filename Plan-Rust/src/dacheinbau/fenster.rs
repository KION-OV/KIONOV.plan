//! Arbeitsbereich „Dachfenster und Einbauten“: Dachaufsicht, Angaben und
//! Ergebnisse je Einbau.
//!
//! Jede Änderung ist ein [`Vorgang`]. Aufsicht und Spalte zeigen sie zuerst
//! als Vorschau. „Übernehmen“ schreibt einen Schritt, Strg+Z nimmt ihn zurück.
use super::*;
use crate::app::{bold, txt, Plan, HAUPT, INK, PAPER, RED, WHITE};
use crate::baukoerper::dach::{daecher, innen, linien, Dach, Flaeche, Linie};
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
    /// Stelle auf einem Dach, nach dessen Kennung.
    Ort(String, Pt),
    Einbau(String),
}

/// Dach, wie es die Aufsicht zeichnet.
struct Dachbild {
    id: String,
    /// Umriss des Gebäudes ohne Überstand.
    haus: Vec<Pt>,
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
            haus: d.umriss.clone(),
            linien: linien(&f),
            flaechen: f,
            gauben: d.gauben.iter().filter_map(|g| Some((g.rahmen(d).ok()?.ecken(), g.art.titel()))).collect(),
            ablaeufe: d.ablaeufe.iter().map(|a| (a.ort, a.name.clone())).collect(),
        }
    }
    fn flaeche(&self, p: Pt) -> Option<&Flaeche> {
        self.flaechen.iter().find(|f| innen(&f.ring, p))
    }
}

/// Ergebnisse zu genau einem Planstand und einer Eingabe.
struct Bild {
    revision: [u64; 2],
    /// Plan des Geschosses ohne Maßlinien, sie liegen sonst unter dem Dach.
    plan: Rc<Doc>,
    daecher: Vec<Dachbild>,
    bisher: Rc<Vec<Stand>>,
    vorgang: Option<R<Vorgang>>,
    vorschau: Option<R<Wechsel>>,
    /// Lesbare, aber abgelehnte Eingabe, damit die Aufsicht den Grund zeigt.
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
    /// Oberstes Dach an dieser Stelle mit seiner Neigung.
    fn dach_bei(&self, p: Pt) -> Option<(&Dachbild, f64)> {
        let treffer = self.daecher.iter().filter_map(|d| d.flaeche(p).map(|f| (d, f)));
        let oben = treffer.max_by(|a, b| a.1.ebene.at(p).total_cmp(&b.1.ebene.at(p)));
        oben.map(|(d, f)| (d, f.neigung))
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
    /// Klick in der Aufsicht. Im Formular setzt er die Mitte, sonst wählt er
    /// einen Einbau oder eine Stelle auf dem Dach.
    fn klick(&mut self, p: Pt) {
        let Some(bild) = &self.bild else { return };
        // Ganze Zentimeter, damit die Lage im Formular lesbar bleibt.
        let ort = Pt::new((p.x * 100.).round() / 100., (p.y * 100.).round() / 100.);
        let dach = bild.dach_bei(ort).map(|(d, _)| d.id.clone());
        if let Some(f) = &mut self.formular {
            if let Some(dach) = dach {
                f.ort_waehlen(dach, ort);
            }
            return;
        }
        let nah = |s: &&Stand| innen(&s.umriss, p) || s.einbau.ort.dist(p) < 0.15;
        self.auswahl = match (bild.bisher.iter().find(nah), dach) {
            (Some(s), _) => Auswahl::Einbau(s.einbau.id.clone()),
            (None, Some(d)) => Auswahl::Ort(d, ort),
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
    DachZeichnen,
    Schliessen,
}

/// Was das Zeichnen aus dem Plan liest.
struct Umfeld<'a> {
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
    /// Öffnet den Bereich, mit Punkt gleich an dieser Stelle des Dachs.
    pub(crate) fn dacheinbau_oeffnen(&mut self, punkt: Option<Pt>) {
        if self.dacheinbau.open {
            return;
        }
        if self.tech.pending() || self.proposal.is_some() {
            self.note("Zuerst die Planvorschau abschließen.", true);
            return;
        }
        let mut e = Editor { open: true, ..Default::default() };
        self.dacheinbau_rechnen(&mut e);
        if let Some(p) = punkt {
            e.klick(p);
        }
        *self.dacheinbau = e;
    }

    /// Öffnet das Formular eines vorhandenen Einbaus.
    pub(crate) fn dacheinbau_bearbeiten(&mut self, id: &str) {
        self.dacheinbau_oeffnen(None);
        if !self.dacheinbau.open {
            return;
        }
        if let Some(x) = self.book.dacheinbauten.einbau(id) {
            self.dacheinbau.formular = Some(Formular::einbau(x));
            self.dacheinbau.auswahl = Auswahl::Einbau(id.into());
        }
    }

    /// Kontextmenü am Dach.
    pub(crate) fn kontext_dacheinbauten(&mut self, ui: &mut Ui, punkt: Pt) {
        if crate::kontext::punkt(ui, "Dachfenster und Einbauten …", "") {
            self.dacheinbau_oeffnen(Some(punkt));
        }
    }
    /// Kontextmenü an einem Einbau, nach seiner Nummer in der Liste.
    pub(crate) fn kontext_dacheinbau(&mut self, ui: &mut Ui, ix: usize) {
        let Some(e) = self.book.dacheinbauten.liste.get(ix) else { return };
        let (id, name) = (e.id.clone(), e.name.clone());
        ui.label(bold(name, 13.));
        if crate::kontext::punkt(ui, "Einbau bearbeiten …", "") {
            self.dacheinbau_bearbeiten(&id);
        }
        if crate::kontext::punkt(ui, "Einbau entfernen", "") {
            if let Err(f) = self.dacheinbau_setzen(&[Vorgang::Entfernen { id }]) {
                self.note(f, true);
            }
        }
    }

    /// Rechnet nur bei geändertem Plan oder geänderter Eingabe.
    fn dacheinbau_rechnen(&self, e: &mut Editor) {
        let revision = self.dacheinbau_revision();
        let vorgang = e.formular.as_ref().map(Formular::gelesen);
        let alt = e.bild.take().filter(|b| b.revision == revision);
        if alt.as_ref().is_some_and(|b| b.vorgang == vorgang) {
            e.bild = alt;
            return;
        }
        let (plan, daecher, bisher) = match alt {
            Some(b) => (b.plan, b.daecher, b.bisher),
            None => {
                let mut plan = self.doc.clone();
                plan.items.retain(|i| i.kind != crate::kern::Kind::Dim);
                (
                    Rc::new(plan),
                    daecher(&self.book).iter().map(Dachbild::neu).collect(),
                    Rc::new(auswerten(&self.book)),
                )
            }
        };
        let vorschau = vorgang.as_ref().map(|v| match v {
            Ok(v) => self.dacheinbau_pruefen(std::slice::from_ref(v)),
            Err(f) => Err(f.clone()),
        });
        let abgelehnt = match (&vorgang, &vorschau) {
            (Some(Ok(Vorgang::Setzen { einbau })), Some(Err(_))) if einbau.pruefe().is_ok() => {
                let mut b = self.book.clone();
                b.dacheinbauten.liste.retain(|x| x.id != einbau.id);
                b.dacheinbauten.liste.push(einbau.clone());
                Some(auswerten(&b))
            }
            _ => None,
        };
        e.bild = Some(Bild { revision, plan, daecher, bisher, vorgang, vorschau, abgelehnt });
    }

    /// Übernimmt genau die gezeigte Vorschau als einen Schritt.
    fn dacheinbau_vorschau_uebernehmen(&mut self, e: &mut Editor) -> R<()> {
        self.dacheinbau_rechnen(e);
        let Some(Bild { vorgang: Some(Ok(v)), vorschau: Some(w), .. }) = e.bild.take() else {
            return Err("Die Angaben sind noch nicht vollständig.".into());
        };
        self.dacheinbau_uebernehmen(w?)?;
        e.beenden();
        e.auswahl = match v {
            Vorgang::Setzen { einbau } => Auswahl::Einbau(einbau.id),
            Vorgang::Versetzen { id, .. } => Auswahl::Einbau(id),
            Vorgang::Entfernen { .. } => Auswahl::Nichts,
        };
        e.letzter = Some(self.dacheinbau_revision());
        Ok(())
    }

    fn dacheinbau_tat(&mut self, c: &Context, e: &mut Editor, tat: Tat) -> R<()> {
        e.fehler.clear();
        match tat {
            Tat::Formular(f) => {
                e.verwerfen = false;
                e.formular = Some(*f);
            }
            Tat::Waehlen(a) => e.auswahl = a,
            Tat::Klick(p) => e.klick(p),
            Tat::Uebernehmen => self.dacheinbau_vorschau_uebernehmen(e)?,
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
    pub(crate) fn dacheinbau_ui(&mut self, c: &Context) {
        if !self.dacheinbau.open {
            return;
        }
        let mut e = std::mem::take(&mut self.dacheinbau);
        self.dacheinbau_rechnen(&mut e);
        let id = Id::new("dacheinbauten");
        let zurueck = e.formular.is_none() && e.letzter == Some(self.dacheinbau_revision());
        let u = Umfeld {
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
            if let Err(f) = self.dacheinbau_tat(c, &mut e, t) {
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
        self.dacheinbau = e;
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
        ui.label(txt("Dachfenster und andere Einbauten sitzen in einer Fläche des Dachmodells."));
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
            .id_salt("dacheinbau-spalte")
            .max_height(h)
            .auto_shrink([false, false])
            .show(ui, |ui| spalte::zeigen(ui, u, e))
            .inner
    }
}
