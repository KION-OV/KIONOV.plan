//! Bedienung im Grundriss: Fläche wählen, direkt verschieben und löschen.
//! Jede Änderung geht als [`Auftrag`] über die gemeinsame Fachoperation.
use super::geometrie::{auswerten, in_der_naehe, Auswertung, Hindernis, Koerper};
use super::rechnung::{self, VERFAHREN};
use super::{lage, umgebung, Angaben, Auftrag, Bezug, Form, Quelle, R};
use crate::app::{Plan, Tool};
use crate::kern::Pt;
use crate::kontext::Ziel;
use crate::rechnung::{Rechenstand, Werte, Zustand};
use eframe::egui::{CursorIcon, Key, Modifiers, PointerButton, Pos2, Response, Ui};
use std::collections::BTreeMap;

/// Fangabstand in Bildpunkten.
const FANG: f64 = 8.;
/// Greifradius um die Mitte der Fläche in Bildpunkten.
pub(super) const GRIFF: f32 = 9.;

/// Gerechnete Bewegungsfläche für Anzeige und Zeiger.
pub(super) struct Befund {
    pub ix: usize,
    pub koerper: Koerper,
    /// Lauf-ID, aus deren Eingaben die Auswertung stammt.
    lauf: String,
    pub ergebnis: R<Auswertung>,
}

/// Fläche während des Ziehens.
pub(super) struct Zug {
    pub id: u32,
    start: Pt,
    von: Pt,
    ix: usize,
    hindernisse: Vec<Hindernis>,
    pub koerper: Koerper,
    pub auswertung: Auswertung,
}

/// Angaben im Fenster, die noch nicht im Plan stehen.
pub(super) struct Entwurf {
    /// `None` bei einer neuen Fläche.
    pub flaeche: Option<u32>,
    pub ebene: usize,
    pub angaben: Angaben,
    /// Letzte Vorschau mit ihren Angaben und dem Planstand.
    pub vorschau: Option<(Angaben, u64, R<(Koerper, Auswertung)>)>,
}

#[derive(Default)]
pub(crate) struct Werkzeug {
    pub(crate) fenster: bool,
    pub(crate) gewaehlt: Option<u32>,
    pub(super) entwurf: Option<Entwurf>,
    pub(super) zug: Option<Zug>,
    pub(super) stand: Rechenstand,
    pub(super) befunde: BTreeMap<u32, Befund>,
    /// Flächen ohne gültigen Bezug mit dem Grund.
    pub(super) offen: BTreeMap<u32, String>,
    epoche: Option<u64>,
    /// Zuletzt eingegebenes Maß mit Quelle, nur für diese Sitzung.
    pub(super) letzte: Option<(Form, Quelle)>,
    /// Breiten, Höhen und Wege (BAA-02).
    pub(super) wege: super::wegedialog::Eingabe,
}

impl Plan {
    /// Rechenstand nach jeder Planänderung nachführen. Unveränderte Flächen
    /// werden nicht neu gerechnet.
    pub(crate) fn bewegung_nachfuehren(&mut self) {
        let epoche = self.revision.epoch();
        if self.barrierefrei.epoche == Some(epoche) {
            return;
        }
        let (faelle, offen) = umgebung::faelle(&self.doc, &self.book);
        let modell = rechnung::modell(&faelle, umgebung::plan_beleg(&self.book));
        let w = &mut self.barrierefrei;
        w.epoche = Some(epoche);
        w.offen = offen;
        let mut alt = std::mem::take(&mut w.befunde);
        let fehler = match w.stand.uebernehme(modell) {
            Ok(_) => w.stand.rechne(VERFAHREN).err(),
            Err(e) => Some(e),
        };
        for f in &faelle {
            let ix = self
                .book
                .barrierefrei
                .liste
                .get(&f.id)
                .and_then(|b| b.ix(&self.book))
                .unwrap_or(0);
            let e = w.stand.ergebnisse.get(&rechnung::schritt(f.id));
            let lauf = e
                .filter(|_| fehler.is_none())
                .and_then(|e| e.gueltig())
                .cloned();
            let (lauf, ergebnis) = match lauf {
                Some(l) => {
                    let schon = alt
                        .remove(&f.id)
                        .filter(|b| b.lauf == l.id && b.ergebnis.is_ok());
                    let ergebnis = match schon {
                        Some(b) => b.ergebnis,
                        None => rechnung::aus_werten(&Werte(&l.eingaben))
                            .map(|(k, h, _)| auswerten(&k, &h)),
                    };
                    (l.id, ergebnis)
                }
                None => {
                    let grund = match e.map(|e| &e.zustand) {
                        Some(Zustand::Fehler { meldung }) => meldung.clone(),
                        _ => fehler
                            .clone()
                            .unwrap_or_else(|| "Noch nicht gerechnet.".into()),
                    };
                    (String::new(), Err(grund))
                }
            };
            w.befunde.insert(
                f.id,
                Befund {
                    ix,
                    koerper: f.koerper,
                    lauf,
                    ergebnis,
                },
            );
        }
        if w.gewaehlt
            .is_some_and(|id| !self.book.barrierefrei.liste.contains_key(&id))
        {
            w.gewaehlt = None;
        }
        if w.entwurf
            .as_ref()
            .and_then(|e| e.flaeche)
            .is_some_and(|id| !self.book.barrierefrei.liste.contains_key(&id))
        {
            w.entwurf = None;
        }
    }

    /// Alle Flächen des Geschosses mit ihrer Lage. Fehlt der Bezug, gilt die
    /// Lage der letzten Bearbeitung.
    pub(super) fn bewegung_lagen(&self) -> Vec<(u32, Koerper)> {
        let ix = self.book.index();
        let w = &self.barrierefrei;
        let mut out: Vec<(u32, Koerper)> = w
            .befunde
            .iter()
            .filter(|(_, b)| b.ix == ix)
            .map(|(id, b)| (*id, b.koerper))
            .collect();
        for id in w.offen.keys() {
            if let Some(f) = self.book.barrierefrei.liste.get(id) {
                if f.ix(&self.book) == Some(ix) {
                    let k = Koerper {
                        mitte: f.zuletzt,
                        winkel: f.angaben.drehung,
                        form: f.angaben.form,
                    };
                    out.push((*id, k));
                }
            }
        }
        out
    }

    /// Fläche unter dem Punkt. Ihre Mitte geht Bauteilen vor, der Rest der
    /// Fläche nicht: Türen, Wände und Stützen darin bleiben wählbar.
    fn bewegung_bei(&self, p: Pt, ohne_bauteil: bool) -> Option<u32> {
        let lagen = self.bewegung_lagen();
        let griff = GRIFF as f64 / self.scale.max(1e-6) as f64;
        if let Some((id, _)) = lagen.iter().find(|(_, k)| k.mitte.dist(p) <= griff) {
            return Some(*id);
        }
        if !ohne_bauteil {
            return None;
        }
        lagen
            .iter()
            .filter(|(_, k)| k.enthaelt(p))
            .min_by(|a, b| a.1.form.inhalt().total_cmp(&b.1.form.inhalt()))
            .map(|(id, _)| *id)
    }
    fn bewegung_am_zeiger(&self, p: Pt) -> Option<u32> {
        let tol = 6. / self.scale.max(1e-6) as f64;
        let ohne =
            crate::kern::hit(self.current(), p, tol).is_none() && self.tragwerk_bei(p).is_none();
        self.bewegung_bei(p, ohne)
    }
    fn bewegung_druckpunkt(&self, ui: &Ui, o: Pos2) -> Option<Pt> {
        let s = ui.input(|i| i.pointer.press_origin())?;
        Some(Pt::new(
            ((s.x - o.x) / self.scale) as f64,
            ((s.y - o.y) / self.scale) as f64,
        ))
    }

    /// Ein Zug, der auf einer Bewegungsfläche beginnt, verschiebt sie und
    /// öffnet kein Auswahlfenster.
    pub(crate) fn bewegung_vorrang(&self, ui: &Ui, o: Pos2) -> bool {
        if self.barrierefrei.zug.is_some() {
            return true;
        }
        if self.book.barrierefrei.liste.is_empty()
            || !ui.input(|i| i.pointer.primary_down() && !i.modifiers.shift)
        {
            return false;
        }
        self.bewegung_druckpunkt(ui, o)
            .is_some_and(|p| self.bewegung_am_zeiger(p).is_some())
    }

    /// Lage beim Ziehen: Mitte und Bezugskante fangen, sonst volle Zentimeter
    /// oder das Raster. Ohne Fang oder mit Alt frei.
    fn bewegung_gefangen(&self, ix: usize, a: &Angaben, ziel: Pt, alt: bool) -> R<Koerper> {
        let mut neu = a.clone();
        neu.bezug = lage::bezug_bei(&self.doc, &self.book, ix, a, ziel)?;
        if self.snap && !alt {
            let tol = FANG / self.scale.max(1e-6) as f64;
            let rund = |v: f64, g: f64| (v / g).round() * g;
            match &mut neu.bezug {
                Bezug::Frei { mitte } => {
                    let g = if self.grid > 0. { self.grid } else { 0.01 };
                    *mitte = Pt::new(rund(mitte.x, g), rund(mitte.y, g));
                }
                Bezug::Tuer { quer, vor, .. } | Bezug::Objekt { quer, vor, .. } => {
                    for v in [quer, vor] {
                        *v = if v.abs() < tol { 0. } else { rund(*v, 0.01) };
                    }
                }
            }
        }
        lage::koerper(&self.doc, &self.book, ix, &neu)
    }

    fn bewegung_ziehen_beginnen(&mut self, id: u32, start: Pt) -> R<()> {
        let f = self
            .book
            .barrierefrei
            .liste
            .get(&id)
            .ok_or("Die Bewegungsfläche gibt es nicht mehr.")?;
        let (ix, koerper) = lage::lage(&self.doc, &self.book, f)?;
        let hindernisse: Vec<Hindernis> = umgebung::hindernisse(&self.doc, &self.book, ix)
            .into_iter()
            .map(|(h, _)| h)
            .collect();
        let auswertung = auswerten(&koerper, &in_der_naehe(&koerper, &hindernisse));
        self.barrierefrei.zug = Some(Zug {
            id,
            start,
            von: koerper.mitte,
            ix,
            hindernisse,
            koerper,
            auswertung,
        });
        Ok(())
    }

    /// Zeiger und Tasten im Grundriss. `true`, wenn die Eingabe verbraucht ist.
    pub(crate) fn bewegung_eingabe(&mut self, ui: &Ui, resp: &Response, raw: Pt, o: Pos2) -> bool {
        self.bewegung_nachfuehren();
        if self.tool != Tool::Select {
            self.barrierefrei.zug = None;
            return false;
        }
        let tastatur = !ui.ctx().wants_keyboard_input();
        let taste =
            |k: Key| tastatur && ui.input_mut(|i| i.consume_key(Modifiers::NONE, k));
        if let Some(mut z) = self.barrierefrei.zug.take() {
            if taste(Key::Escape) {
                return true;
            }
            let alt = ui.input(|i| i.modifiers.alt);
            let ziel = z.von + (raw - z.start);
            let lage = self
                .book
                .barrierefrei
                .liste
                .get(&z.id)
                .and_then(|f| self.bewegung_gefangen(z.ix, &f.angaben, ziel, alt).ok());
            if let Some(k) = lage.filter(|k| *k != z.koerper) {
                z.koerper = k;
                z.auswertung = auswerten(&k, &in_der_naehe(&k, &z.hindernisse));
            }
            let fertig = resp.drag_stopped_by(PointerButton::Primary)
                || !ui.input(|i| i.pointer.primary_down());
            if !fertig {
                ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                self.barrierefrei.zug = Some(z);
            } else if z.koerper.mitte.dist(z.von) > 1e-6 {
                self.bewegung_auftrag(Auftrag::Verschieben {
                    flaeche: z.id,
                    mitte: z.koerper.mitte,
                });
            }
            return true;
        }
        if self.book.barrierefrei.liste.is_empty() {
            return false;
        }
        let shift = ui.input(|i| i.modifiers.shift);
        if resp.drag_started_by(PointerButton::Primary) && !shift {
            let start = self.bewegung_druckpunkt(ui, o).unwrap_or(raw);
            if let Some(id) = self.bewegung_am_zeiger(start) {
                self.bewegung_waehlen(id);
                if let Err(e) = self.bewegung_ziehen_beginnen(id, start) {
                    self.note(e, true);
                }
                return true;
            }
        }
        let ueber = resp
            .hovered()
            .then(|| self.bewegung_am_zeiger(raw))
            .flatten();
        if ueber.is_some() {
            ui.ctx().set_cursor_icon(CursorIcon::Grab);
        }
        if let Some(id) = ueber {
            if resp.double_clicked() {
                self.bewegung_bearbeiten(id);
                return true;
            }
            if resp.clicked() && !shift {
                self.bewegung_waehlen(id);
                return true;
            }
            if resp.secondary_clicked() {
                self.bewegung_waehlen(id);
                self.kontext_setzen(Ziel::Bewegung(id), raw, false);
                return true;
            }
        } else if resp.clicked() {
            self.barrierefrei.gewaehlt = None;
        }
        if let Some(id) = self.barrierefrei.gewaehlt.filter(|_| self.sel.is_none()) {
            if taste(Key::Delete) {
                self.bewegung_auftrag(Auftrag::Entfernen { flaeche: id });
                return true;
            }
            if taste(Key::Escape) {
                self.barrierefrei.gewaehlt = None;
                return true;
            }
        }
        false
    }

    /// Auftrag ausführen und einen Fehler in der Statuszeile melden.
    pub(super) fn bewegung_auftrag(&mut self, a: Auftrag) -> Option<u32> {
        match a.ausfuehren(self) {
            Ok(id) => Some(id),
            Err(e) => {
                self.note(e, true);
                None
            }
        }
    }

    pub(super) fn bewegung_waehlen(&mut self, id: u32) {
        self.select(None);
        self.text.gewaehlt = None;
        self.decke.gewaehlt = None;
        self.stuetze.gewaehlt = None;
        self.barrierefrei.gewaehlt = Some(id);
    }
}
