//! Arbeitsbereich „Balkone“: Grundriss je Ebene, offene Punkte und die
//! Angaben zu Balkonen, Loggien und Terrassen.
//!
//! Jede Änderung ist ein [`Auftrag`]. Grundriss und Spalte zeigen sie zuerst
//! als Vorschau. „Übernehmen“ schreibt einen Schritt, Strg+Z nimmt ihn zurück.
use super::befund::Befund;
use super::*;
use crate::app::{bold, txt, Plan, RED};
use crate::erschliessung::fenster::{knopf, teil, Blick};
use crate::kern::Doc;
use eframe::egui::*;

mod formular;
mod grundriss;
mod spalte;

pub(super) use formular::Formular;

/// Womit der Bereich beginnt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Einstieg {
    Uebersicht,
    /// Neuer Balkon mit dieser ersten Ecke.
    Neu(Pt),
    Balkon(Kennung),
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
    /// Betroffener Balkon und seine Befunde nach der Änderung.
    balkon: Option<Kennung>,
    befunde: Vec<Befund>,
}

#[derive(Default)]
pub(crate) struct Editor {
    pub open: bool,
    pub(super) ebene: usize,
    pub(super) wahl: Option<Kennung>,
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
}

/// Was ein Klick im Bereich auslöst.
enum Tat {
    Formular(Box<Formular>),
    Waehlen(Option<Kennung>),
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

/// Balkon an dieser Stelle.
pub(super) fn treffer(book: &Book, ebene: usize, p: Pt) -> Option<Kennung> {
    book.balkone.auf(ebene).find(|b| crate::teilgeschoss::innen(&b.angabe.umriss, p)).map(Balkon::kennung)
}

impl Plan {
    fn balkon_revision(&self) -> [u64; 2] {
        [self.revision.epoch(), self.revision.current()]
    }

    /// Öffnet den Bereich auf dem aktiven Geschoss.
    pub(crate) fn balkone_oeffnen(&mut self, start: Einstieg) {
        if self.balkone.open {
            return;
        }
        if self.tech.pending() || self.proposal.is_some() || self.job.is_some() {
            self.note("Zuerst die laufende Änderung abschließen.", true);
            return;
        }
        let ebene = self.book.index();
        let mut e = Editor { open: true, ebene, ..Default::default() };
        match start {
            Einstieg::Uebersicht => {}
            Einstieg::Neu(p) => {
                let mut f = Formular::neu(ebene);
                f.klick(formular::fang(&self.doc, &self.book, ebene, p));
                e.formular = Some(f);
            }
            Einstieg::Balkon(k) => {
                if let Some(b) = self.book.balkone.liste.get(&k.0) {
                    (e.wahl, e.ebene) = (Some(k), b.angabe.ebene);
                }
            }
        }
        *self.balkone = e;
    }

    /// Öffnet das Formular eines vorhandenen Balkons.
    pub(crate) fn balkon_bearbeiten(&mut self, k: Kennung) {
        self.balkone_oeffnen(Einstieg::Balkon(k));
        if self.balkone.open {
            self.balkone.formular = self.book.balkone.liste.get(&k.0).map(Formular::vorhanden);
        }
    }

    /// Kontextmenü auf leerer Fläche und an der Decke.
    pub(crate) fn kontext_balkon(&mut self, ui: &mut Ui, punkt: Pt) {
        use crate::kontext::punkt as zeile;
        if self.book.house.is_none() {
            return;
        }
        if let Some(k) = treffer(&self.book, self.book.index(), punkt) {
            let name = k.text();
            if zeile(ui, &format!("{name} ändern …"), "") {
                self.balkon_bearbeiten(k);
            }
            if zeile(ui, &format!("{name} entfernen"), "") {
                if let Err(e) = (Auftrag::Entfernen { bauteil: k }).ausfuehren(self) {
                    self.note(e, true);
                }
            }
        } else if zeile(ui, "Balkon hier beginnen …", "") {
            self.balkone_oeffnen(Einstieg::Neu(punkt));
        }
    }

    /// Zeichnet die Balkone im Grundriss des aktiven Geschosses.
    pub(crate) fn balkone_zeichnen(&self, p: &Painter, o: Pos2, scale: f32) {
        if !self.book.balkone.is_empty() {
            let map = |a: Pt| o + vec2(a.x as f32, a.y as f32) * scale;
            ansicht::malen(p, &self.doc, &self.book, self.book.index(), scale, None, map);
        }
    }

    /// Rechnet nur bei geändertem Plan oder geänderter Eingabe.
    fn balkone_rechnen(&self, e: &mut Editor) {
        let revision = self.balkon_revision();
        let auftrag = e.formular.as_ref().map(Formular::gelesen);
        let alt = e.bild.take().filter(|b| b.revision == revision);
        if alt.as_ref().is_some_and(|b| b.auftrag == auftrag) {
            e.bild = alt;
            return;
        }
        let befunde = alt.map_or_else(|| super::befunde(&self.doc, &self.book), |b| b.befunde);
        let vorschau = auftrag.as_ref().map(|a| {
            let ergebnis = a.as_ref().map_err(Clone::clone)?.anwenden(&self.book)?;
            let mut book = self.book.clone();
            book.balkone = ergebnis.balkone;
            let balkon = ergebnis.betroffen.first().copied();
            let mut offen = super::befunde(&self.doc, &book);
            offen.retain(|b| Some(b.balkon) == balkon);
            Ok(Vorschau { book, text: ergebnis.text, balkon, befunde: offen })
        });
        e.bild = Some(Bild { revision, befunde, auftrag, vorschau });
    }

    /// Übernimmt genau die gezeigte Vorschau als einen Schritt.
    fn balkone_uebernehmen(&mut self, e: &mut Editor) -> R<()> {
        self.balkone_rechnen(e);
        let Some(Bild { vorschau: Some(v), .. }) = e.bild.take() else {
            return Err("Die Angaben sind noch nicht vollständig.".into());
        };
        let v = v?;
        self.try_commit_all(self.doc.clone(), v.book, false)?;
        self.note(format!("{}. Strg+Z nimmt es zurück.", v.text), false);
        e.beenden();
        e.wahl = v.balkon;
        e.letzter = Some(self.balkon_revision());
        Ok(())
    }

    fn balkone_tat(&mut self, e: &mut Editor, tat: Tat) -> R<()> {
        e.fehler.clear();
        match tat {
            Tat::Formular(f) => {
                e.verwerfen = false;
                if let Some(i) = f.ebene() {
                    e.ebene = i;
                }
                e.formular = Some(*f);
            }
            Tat::Waehlen(k) => {
                e.wahl = k;
                if let Some(b) = k.and_then(|k| self.book.balkone.liste.get(&k.0)) {
                    e.ebene = b.angabe.ebene;
                }
            }
            Tat::Ebene(i) => {
                e.ebene = i;
                // Ein neuer Balkon ohne Umriss folgt der gezeigten Ebene.
                if let Some(f) = &mut e.formular {
                    f.folgen(i);
                }
            }
            Tat::Klick(p) => match &mut e.formular {
                Some(f) => f.klick(formular::fang(&self.doc, &self.book, e.ebene, p)),
                None => e.wahl = treffer(&self.book, e.ebene, p),
            },
            Tat::Uebernehmen => self.balkone_uebernehmen(e)?,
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
    pub(crate) fn balkone_ui(&mut self, c: &Context) {
        if !self.balkone.open {
            return;
        }
        let mut e = std::mem::take(&mut self.balkone);
        let ebenen = self.book.house.as_ref().map_or(1, |h| h.levels.len());
        e.ebene = e.ebene.min(ebenen - 1);
        self.balkone_rechnen(&mut e);
        let id = Id::new("balkone");
        let zurueck = e.formular.is_none() && e.letzter == Some(self.balkon_revision());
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
            if let Err(f) = self.balkone_tat(&mut e, t) {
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
        self.balkone = e;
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

fn rechts(ui: &mut Ui, h: f32, u: &Umfeld, e: &mut Editor) -> Option<Tat> {
    if e.formular.is_some() {
        formular::zeigen(ui, h, u, e)
    } else {
        ScrollArea::vertical()
            .id_salt("balkon-spalte")
            .max_height(h)
            .auto_shrink([false, false])
            .show(ui, |ui| spalte::zeigen(ui, u, e))
            .inner
    }
}
