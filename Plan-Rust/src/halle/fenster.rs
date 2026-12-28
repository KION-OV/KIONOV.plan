//! Arbeitsbereich „Hallen und Tiefgaragen“: Grundriss je Ebene, offene
//! Punkte, Mengen und die Angaben zu Rahmen, Hülle, Stellplätzen und Stützen.
//!
//! Jede Änderung ist ein [`Auftrag`]. Grundriss und Spalte zeigen sie zuerst
//! als Vorschau. „Übernehmen“ schreibt einen Schritt, Strg+Z nimmt ihn zurück.
use super::befund::Befund;
use super::*;
use crate::app::{bold, txt, Plan, HAUPT, INK, PAPER, RED, WHITE};
use crate::kern::Doc;
use eframe::egui::*;

mod formular;
mod grundriss;
mod spalte;

pub(super) use formular::Formular;
pub(super) use grundriss::Blick;
pub(super) use spalte::werte;

/// Womit der Bereich beginnt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Einstieg {
    Uebersicht,
    /// Neue Halle mit diesem Achspunkt der ersten Stütze.
    Halle(Pt),
    /// Neue Tiefgarage mit dieser Ecke der ersten Stellplatzreihe.
    Garage(Pt),
    Bauteil(Bauteil),
}

/// Ergebnisse zu genau einem Planstand und einer Eingabe.
struct Bild {
    revision: [u64; 2],
    befunde: Vec<Befund>,
    auftrag: Option<R<Auftrag>>,
    vorschau: Option<R<Vorschau>>,
}
struct Vorschau {
    book: Book,
    text: String,
    /// Betroffenes Bauteil und seine Befunde nach der Änderung.
    bauteil: Option<Bauteil>,
    befunde: Vec<Befund>,
}

#[derive(Default)]
pub(crate) struct Editor {
    pub open: bool,
    pub(super) ebene: usize,
    pub(super) wahl: Option<Bauteil>,
    pub(super) formular: Option<Formular>,
    pub(super) blick: Blick,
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
    bauteile: Hallenbau,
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
    Waehlen(Option<Bauteil>),
    Ebene(usize),
    Klick(Pt),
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

/// Bauteil an dieser Stelle. Eine Tiefgarage zählt nur auf ihren Flächen.
pub(super) fn treffer(book: &Book, ebene: usize, p: Pt) -> Option<Bauteil> {
    let b = &book.hallenbau;
    let in_ = |k: &[Pt]| crate::teilgeschoss::innen(k, p);
    let garage = b.garagen.values().filter(|g| g.angabe.ebene == ebene).find(|g| {
        let a = &g.angabe;
        a.plaetze().iter().any(|p| in_(&p.feld.kontur())) || a.gassen.iter().any(|g| in_(&g.feld().kontur()))
    });
    let halle = || {
        let mut da = b.hallen.values().filter(|h| h.angabe.ebene == ebene);
        da.find(|h| befund::grundflaeche(&h.angabe).is_some_and(|k| in_(&k)))
    };
    garage.map(Garage::bauteil).or_else(|| halle().map(Halle::bauteil))
}

impl Plan {
    fn halle_revision(&self) -> [u64; 2] {
        [self.revision.epoch(), self.revision.current()]
    }

    /// Prüft nach jeder Modelländerung erneut und meldet, was eine Änderung an
    /// Stützen, Wänden oder Geschosshöhe neu offen lässt.
    pub(crate) fn halle_nachpruefen(&mut self) {
        let revision = self.halle_revision();
        if self.halle.geprueft.as_ref().is_some_and(|g| g.revision == revision) {
            return;
        }
        let neu = befunde(&self.doc, &self.book);
        let bauteile = self.book.hallenbau.clone();
        let alt = self.halle.geprueft.replace(Geprueft { revision, bauteile, befunde: neu.clone() });
        // Eine Änderung am Bauteil selbst zeigt ihre Befunde schon in der
        // Vorschau. Ein anderes Projekt beginnt mit leerem `geprueft`.
        let Some(alt) = alt.filter(|a| a.bauteile == self.book.hallenbau) else {
            return;
        };
        let dazu: Vec<&Befund> = neu.iter().filter(|b| !alt.befunde.contains(b)).collect();
        let Some(erster) = dazu.first() else { return };
        let mehr = match dazu.len() {
            1 => String::new(),
            2 => ". Dazu kommt ein weiterer Punkt".into(),
            n => format!(". Dazu kommen {} weitere Punkte", n - 1),
        };
        let weg = if dazu.iter().any(|b| b.nachfuehrbar) { " Unter „Hallen und Tiefgaragen“ nachführen." } else { "" };
        self.note(format!("{} · {}{mehr}.{weg}", erster.bauteil.kennung(), erster.text), true);
    }

    /// Öffnet den Bereich auf dem aktiven Geschoss.
    pub(crate) fn halle_oeffnen(&mut self, start: Einstieg) {
        if self.halle.open {
            return;
        }
        if self.tech.pending() || self.proposal.is_some() || self.job.is_some() {
            self.note("Zuerst die laufende Änderung abschließen.", true);
            return;
        }
        let ebene = self.book.index();
        let mut e = Editor { open: true, ebene, geprueft: self.halle.geprueft.take(), ..Default::default() };
        match start {
            Einstieg::Uebersicht => {}
            Einstieg::Halle(p) => e.formular = Some(Formular::halle_neu(ebene, Some(p))),
            Einstieg::Garage(p) => e.formular = Some(Formular::garage_neu(ebene, Some(p))),
            Einstieg::Bauteil(b) => e.wahl = Some(b),
        }
        *self.halle = e;
    }

    /// Öffnet das Formular eines vorhandenen Bauteils.
    pub(crate) fn halle_bearbeiten(&mut self, b: Bauteil) {
        self.halle_oeffnen(Einstieg::Bauteil(b));
        if self.halle.open {
            self.halle.formular = Formular::vorhanden(&self.book, b);
        }
    }

    /// Kontextmenü im Grundriss.
    pub(crate) fn kontext_halle(&mut self, ui: &mut Ui, punkt: Pt) {
        use crate::kontext::punkt as zeile;
        if let Some(b) = treffer(&self.book, self.book.index(), punkt) {
            let name = b.kennung();
            if zeile(ui, &format!("{name} ändern …"), "") {
                self.halle_bearbeiten(b);
            }
            if zeile(ui, &format!("{name} entfernen"), "") {
                if let Err(e) = (Auftrag::Entfernen { bauteil: b }).ausfuehren(self) {
                    self.note(e, true);
                }
            }
        } else {
            if zeile(ui, "Halle hier beginnen …", "") {
                self.halle_oeffnen(Einstieg::Halle(punkt));
            }
            if zeile(ui, "Tiefgarage hier beginnen …", "") {
                self.halle_oeffnen(Einstieg::Garage(punkt));
            }
        }
    }

    /// Zeichnet die Bauteile im Grundriss des aktiven Geschosses.
    pub(crate) fn halle_zeichnen(&self, p: &Painter, o: Pos2, scale: f32) {
        if !self.book.hallenbau.is_empty() {
            let map = |a: Pt| o + vec2(a.x as f32, a.y as f32) * scale;
            ansicht::malen(p, (&self.doc, &self.book), self.book.index(), scale, None, map);
        }
    }

    /// Rechnet nur bei geändertem Plan oder geänderter Eingabe.
    fn halle_rechnen(&self, e: &mut Editor) {
        let revision = self.halle_revision();
        let auftrag = e.formular.as_ref().map(Formular::gelesen);
        let alt = e.bild.take().filter(|b| b.revision == revision);
        if alt.as_ref().is_some_and(|b| b.auftrag == auftrag) {
            e.bild = alt;
            return;
        }
        let befunde = alt.map_or_else(|| befunde(&self.doc, &self.book), |b| b.befunde);
        let vorschau = auftrag.as_ref().map(|a| {
            let a = a.as_ref().map_err(Clone::clone)?;
            let ergebnis = a.anwenden(&self.book)?;
            let mut book = self.book.clone();
            let text = ergebnis.eintragen(&mut book);
            let neu = || book.hallenbau.liste().into_iter().map(|x| x.0).find(|b| !self.book.hallenbau.gibt_es(*b));
            let bauteil = match a {
                Auftrag::Halle { bauteil, .. } | Auftrag::Garage { bauteil, .. } => bauteil.or_else(neu),
                Auftrag::Nachfuehren { bauteil } => *bauteil,
                Auftrag::Entfernen { .. } => None,
            };
            let mut offen = super::befunde(&self.doc, &book);
            offen.retain(|b| bauteil.is_none_or(|x| x == b.bauteil));
            Ok(Vorschau { book, text, bauteil, befunde: offen })
        });
        e.bild = Some(Bild { revision, befunde, auftrag, vorschau });
    }

    /// Übernimmt genau die gezeigte Vorschau als einen Schritt.
    fn halle_uebernehmen(&mut self, e: &mut Editor) -> R<()> {
        self.halle_rechnen(e);
        let Some(Bild { vorschau: Some(v), .. }) = e.bild.take() else {
            return Err("Die Angaben sind noch nicht vollständig.".into());
        };
        let v = v?;
        self.try_commit_all(self.doc.clone(), v.book, false)?;
        self.note(format!("{}. Strg+Z nimmt es zurück.", v.text), false);
        e.beenden();
        e.wahl = v.bauteil;
        e.letzter = Some(self.halle_revision());
        Ok(())
    }

    fn halle_tat(&mut self, e: &mut Editor, tat: Tat) -> R<()> {
        e.fehler.clear();
        match tat {
            Tat::Formular(f) => {
                e.verwerfen = false;
                if let Some(i) = f.ebene() {
                    e.ebene = i;
                }
                e.formular = Some(*f);
            }
            Tat::Waehlen(b) => {
                e.wahl = b;
                if let Some(i) = b.and_then(|b| self.book.hallenbau.ebene(b)) {
                    e.ebene = i;
                }
            }
            Tat::Ebene(i) => e.ebene = i,
            Tat::Klick(p) => match &mut e.formular {
                Some(f) => f.klick(p),
                None => e.wahl = treffer(&self.book, e.ebene, p),
            },
            Tat::Uebernehmen => self.halle_uebernehmen(e)?,
            Tat::Verwerfen => e.beenden(),
            Tat::Weiter => e.verwerfen = false,
            Tat::Zurueck => {
                self.history(false);
                e.wahl = None;
                e.letzter = None;
            }
            Tat::Schliessen => {}
        }
        Ok(())
    }

    /// Einmal je Bild.
    pub(crate) fn halle_ui(&mut self, c: &Context) {
        if !self.halle.open {
            return;
        }
        let mut e = std::mem::take(&mut self.halle);
        let ebenen = self.book.house.as_ref().map_or(1, |h| h.levels.len());
        e.ebene = e.ebene.min(ebenen - 1);
        self.halle_rechnen(&mut e);
        let id = Id::new("halle");
        let zurueck = e.formular.is_none() && e.letzter == Some(self.halle_revision());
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
            if let Err(f) = self.halle_tat(&mut e, t) {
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
        self.halle = e;
    }
}

/// Kopf, darunter Grundriss und Spalte nebeneinander. Im schmalen Fenster
/// steht die Spalte unter dem Grundriss.
fn inhalt(ui: &mut Ui, c: &Context, u: &Umfeld, e: &mut Editor) -> Option<Tat> {
    const SPALTE: f32 = 420.;
    let tat = spalte::kopf(ui, c, u, e);
    ui.separator();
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
            .id_salt("halle-spalte")
            .max_height(h)
            .auto_shrink([false, false])
            .show(ui, |ui| spalte::zeigen(ui, u, e))
            .inner
    }
}
