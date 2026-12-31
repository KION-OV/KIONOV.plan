//! Arbeitsbereich „Erschließung“: Grundriss je Ebene, erreichbare Ebenen,
//! offene Punkte und die Angaben zu Rampen, Schächten und Aufzügen.
//!
//! Jede Änderung ist ein [`Auftrag`]. Grundriss und Spalte zeigen sie zuerst
//! als Vorschau. „Übernehmen“ schreibt einen Schritt, Strg+Z nimmt ihn zurück.
use super::befund::{Befund, Ebenenstand};
use super::*;
use crate::app::{bold, txt, Plan, HAUPT, INK, PAPER, RED, WHITE};
use crate::kern::Doc;
use eframe::egui::*;

pub(crate) mod formular;
pub(crate) mod grundriss;
mod spalte;

pub(super) use formular::Formular;
pub(crate) use grundriss::Blick;
pub(super) use spalte::werte;

/// Womit der Bereich beginnt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Einstieg {
    Uebersicht,
    /// Neue Rampe mit diesem ersten Punkt.
    Rampe(Pt),
    /// Neuer Schacht mit dieser ersten Ecke.
    Schacht { ecke: Pt, aufzug: bool },
    Bauteil(Bauteil),
}

/// Ergebnisse zu genau einem Planstand und einer Eingabe.
struct Bild {
    revision: [u64; 2],
    befunde: Vec<Befund>,
    stand: Vec<Ebenenstand>,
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
    bauteile: Erschliessung,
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

pub(crate) fn knopf(text: &str, haupt: bool) -> Button<'static> {
    Button::new(bold(text, 13.).color(if haupt { WHITE } else { INK }))
        .fill(if haupt { HAUPT } else { PAPER })
        .min_size(vec2(0., 36.))
        .corner_radius(9)
}

/// Oberstes Bauteil an dieser Stelle.
pub(super) fn treffer(book: &Book, ebene: usize, p: Pt) -> Option<Bauteil> {
    let h = Hoehen::aus(book);
    let e = &book.erschliessung;
    let in_ = |k: &[Pt]| crate::teilgeschoss::innen(k, p);
    let schacht = e
        .schaechte
        .values()
        .filter(|s| (s.angabe.von..=s.angabe.bis).contains(&ebene))
        .find(|s| s.angabe.aussen().is_ok_and(|k| in_(&k)));
    let rampe = || {
        e.rampen.values().find(|r| {
            let unten = r.angabe.von == ebene
                && r.angabe.verlauf(&h).is_ok_and(|v| v.stuecke.iter().any(|s| in_(&s.ecken)));
            let oben = r.bereich.and_then(|b| book.teilebenen.bereiche.get(&b));
            unten || oben.is_some_and(|b| b.offen_auf(ebene) && in_(&b.kontur))
        })
    };
    schacht.map(Schacht::bauteil).or_else(|| rampe().map(Rampe::bauteil))
}

impl Plan {
    fn erschliessung_revision(&self) -> [u64; 2] {
        [self.revision.epoch(), self.revision.current()]
    }

    /// Prüft nach jeder Modelländerung erneut und meldet, was eine Änderung an
    /// Decke, Geschosshöhe oder Wand neu offen lässt.
    pub(crate) fn erschliessung_nachpruefen(&mut self) {
        let revision = self.erschliessung_revision();
        if self.erschliessung.geprueft.as_ref().is_some_and(|g| g.revision == revision) {
            return;
        }
        let neu = befunde(&self.doc, &self.book);
        let bauteile = self.book.erschliessung.clone();
        let alt = self.erschliessung.geprueft.replace(Geprueft { revision, bauteile, befunde: neu.clone() });
        // Eine Änderung am Bauteil selbst braucht keine Meldung. Ein anderes
        // Projekt beginnt mit leerem `geprueft`.
        let Some(alt) = alt.filter(|a| a.bauteile == self.book.erschliessung) else {
            return;
        };
        let dazu: Vec<&Befund> = neu.iter().filter(|b| !alt.befunde.contains(b)).collect();
        let Some(erster) = dazu.first() else { return };
        let mehr = match dazu.len() {
            1 => String::new(),
            2 => " und ein weiterer Punkt".into(),
            n => format!(" und {} weitere Punkte", n - 1),
        };
        let weg = if dazu.iter().any(|b| b.nachfuehrbar) { " Unter „Erschließung“ nachführen." } else { "" };
        self.note(format!("{} · {}{mehr}.{weg}", erster.bauteil.kennung(), erster.text), true);
    }

    /// Öffnet den Bereich auf dem aktiven Geschoss.
    pub(crate) fn erschliessung_oeffnen(&mut self, start: Einstieg) {
        if self.erschliessung.open {
            return;
        }
        if self.tech.pending() || self.proposal.is_some() || self.job.is_some() {
            self.note("Zuerst die laufende Änderung abschließen.", true);
            return;
        }
        let ebene = self.book.index();
        let mut e = Editor { open: true, ebene, geprueft: self.erschliessung.geprueft.take(), ..Default::default() };
        match start {
            Einstieg::Uebersicht => {}
            Einstieg::Rampe(p) => e.formular = Some(Formular::rampe_neu(&self.book, ebene, Some(p))),
            Einstieg::Schacht { ecke, aufzug } => {
                e.formular = Some(Formular::schacht_neu(&self.book, ebene, aufzug, Some(ecke)))
            }
            Einstieg::Bauteil(b) => e.wahl = Some(b),
        }
        *self.erschliessung = e;
    }

    /// Öffnet das Formular eines vorhandenen Bauteils.
    pub(crate) fn erschliessung_bearbeiten(&mut self, b: Bauteil) {
        self.erschliessung_oeffnen(Einstieg::Bauteil(b));
        if self.erschliessung.open {
            self.erschliessung.formular = Formular::vorhanden(&self.book, b);
        }
    }

    /// Kontextmenü auf leerer Fläche und an der Decke.
    pub(crate) fn kontext_erschliessung(&mut self, ui: &mut Ui, punkt: Pt) {
        use crate::kontext::punkt as zeile;
        if self.book.house.is_none() {
            return;
        }
        if let Some(b) = treffer(&self.book, self.book.index(), punkt) {
            let name = b.kennung();
            if zeile(ui, &format!("{name} ändern …"), "") {
                self.erschliessung_bearbeiten(b);
            }
            if zeile(ui, &format!("{name} entfernen"), "") {
                if let Err(e) = (Auftrag::Entfernen { bauteil: b }).ausfuehren(self) {
                    self.note(e, true);
                }
            }
        } else {
            if zeile(ui, "Rampe hier beginnen …", "") {
                self.erschliessung_oeffnen(Einstieg::Rampe(punkt));
            }
            if zeile(ui, "Schacht oder Aufzug hier …", "") {
                self.erschliessung_oeffnen(Einstieg::Schacht { ecke: punkt, aufzug: true });
            }
        }
        if zeile(ui, "Erschließung …", "") {
            self.erschliessung_oeffnen(Einstieg::Uebersicht);
        }
    }

    /// Zeichnet die Bauteile im Grundriss des aktiven Geschosses.
    pub(crate) fn erschliessung_zeichnen(&self, p: &Painter, o: Pos2, scale: f32) {
        if !self.book.erschliessung.is_empty() {
            let map = |a: Pt| o + vec2(a.x as f32, a.y as f32) * scale;
            ansicht::malen(p, &self.doc, &self.book, self.book.index(), scale, None, map);
        }
    }

    /// Rechnet nur bei geändertem Plan oder geänderter Eingabe.
    fn erschliessung_rechnen(&self, e: &mut Editor) {
        let revision = self.erschliessung_revision();
        let auftrag = e.formular.as_ref().map(|f| f.gelesen(&self.book));
        let alt = e.bild.take().filter(|b| b.revision == revision);
        if alt.as_ref().is_some_and(|b| b.auftrag == auftrag) {
            e.bild = alt;
            return;
        }
        let (befunde, stand) = match alt {
            Some(b) => (b.befunde, b.stand),
            None => (befunde(&self.doc, &self.book), uebersicht(&self.book)),
        };
        let vorschau = auftrag.as_ref().map(|a| {
            let a = a.as_ref().map_err(Clone::clone)?;
            let ergebnis = a.anwenden(&self.book)?;
            let mut book = self.book.clone();
            let text = ergebnis.eintragen(&mut book);
            let neu = || book.erschliessung.liste().into_iter().map(|x| x.0).find(|b| !self.book.erschliessung.gibt_es(*b));
            let bauteil = match a {
                Auftrag::Rampe { bauteil, .. } | Auftrag::Schacht { bauteil, .. } => bauteil.or_else(neu),
                Auftrag::Nachfuehren { bauteil } => *bauteil,
                Auftrag::Entfernen { .. } => None,
            };
            let mut offen = super::befunde(&self.doc, &book);
            offen.retain(|b| bauteil.is_none_or(|x| x == b.bauteil));
            Ok(Vorschau { book, text, bauteil, befunde: offen })
        });
        e.bild = Some(Bild { revision, befunde, stand, auftrag, vorschau });
    }

    /// Übernimmt genau die gezeigte Vorschau als einen Schritt.
    fn erschliessung_uebernehmen(&mut self, e: &mut Editor) -> R<()> {
        self.erschliessung_rechnen(e);
        let Some(Bild { vorschau: Some(v), .. }) = e.bild.take() else {
            return Err("Die Angaben sind noch nicht vollständig.".into());
        };
        let v = v?;
        self.try_commit_all(self.doc.clone(), v.book, false)?;
        self.note(format!("{}. Strg+Z nimmt es zurück.", v.text), false);
        e.beenden();
        e.wahl = v.bauteil;
        e.letzter = Some(self.erschliessung_revision());
        Ok(())
    }

    fn erschliessung_tat(&mut self, e: &mut Editor, tat: Tat) -> R<()> {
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
                // Die Ebene wechselt nur, wenn das Bauteil hier nicht zu sehen ist.
                let r = &self.book.erschliessung;
                if let Some((von, bis)) = b.and_then(|b| match b {
                    Bauteil::Rampe(i) => r.rampen.get(&i).map(|r| (r.angabe.von, r.angabe.nach())),
                    Bauteil::Schacht(i) => r.schaechte.get(&i).map(|s| (s.angabe.von, s.angabe.bis)),
                }) {
                    if !(von..=bis).contains(&e.ebene) {
                        e.ebene = von;
                    }
                }
            }
            Tat::Ebene(i) => e.ebene = i,
            Tat::Klick(p) => match &mut e.formular {
                Some(f) => f.klick(p),
                None => e.wahl = treffer(&self.book, e.ebene, p),
            },
            Tat::Uebernehmen => self.erschliessung_uebernehmen(e)?,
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
    pub(crate) fn erschliessung_ui(&mut self, c: &Context) {
        if !self.erschliessung.open {
            return;
        }
        let mut e = std::mem::take(&mut self.erschliessung);
        let ebenen = self.book.house.as_ref().map_or(1, |h| h.levels.len());
        e.ebene = e.ebene.min(ebenen - 1);
        self.erschliessung_rechnen(&mut e);
        let id = Id::new("erschliessung");
        let zurueck = e.formular.is_none() && e.letzter == Some(self.erschliessung_revision());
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
            if let Err(f) = self.erschliessung_tat(&mut e, t) {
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
        self.erschliessung = e;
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

pub(crate) fn teil<T>(ui: &mut Ui, groesse: Vec2, add: impl FnOnce(&mut Ui) -> T) -> T {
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
            .id_salt("erschliessung-spalte")
            .max_height(h)
            .auto_shrink([false, false])
            .show(ui, |ui| spalte::zeigen(ui, u, e))
            .inner
    }
}
