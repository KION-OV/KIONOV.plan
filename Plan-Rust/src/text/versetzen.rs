//! PLN-07 · Automatische Beschriftungen mit der Maus versetzen. Grundriss und
//! Schnitt nutzen dieselbe Eingabe, ebenso das Anschlussdetail (DET-06). Ein Zug ist ein [`Auftrag`] und damit ein
//! Schritt im Verlauf.
use super::bildschirm::Blick;
use super::schild::{Ansicht, Handlage};
use super::{text_bei, Auftrag, Texte};
use crate::app::{Plan, Tool};
use crate::kern::{self, Pt};
use eframe::egui::*;
use std::borrow::Cow;

/// Beschriftung, die gerade am Zeiger hängt.
#[derive(Clone, Debug)]
pub(crate) struct Schildzug {
    id: Option<u32>,
    lage: Handlage,
    /// Vom Zeiger zur Textmitte.
    griff: Vec2,
}

impl Plan {
    /// Handlagen für die Zeichnung, während des Ziehens mit der neuen Lage.
    pub(crate) fn schild_texte(&self) -> Cow<'_, Texte> {
        match &self.text.schildzug {
            Some(z) => {
                let mut t = self.book.texte.clone();
                t.lagen.insert(z.id.unwrap_or(u32::MAX), z.lage.clone());
                Cow::Owned(t)
            }
            None => Cow::Borrowed(&self.book.texte),
        }
    }

    pub(crate) fn schild_merken(&mut self, b: Blick) {
        let gleich = |a: &Ansicht| std::mem::discriminant(a) == std::mem::discriminant(&b.ansicht);
        self.text.blicke.retain(|x| !gleich(&x.ansicht));
        self.text.blicke.push(b);
    }
    /// Anschlussdetail im offenen Fenster „Anschluss ausarbeiten“, damit auch
    /// der Agent es findet.
    pub(crate) fn detailansicht(&self) -> Option<Ansicht> {
        let mut blicke = self.text.blicke.iter().filter(|_| self.anschlussdetail.zeigt_etwas());
        blicke.find(|b| matches!(b.ansicht, Ansicht::Detail { .. })).map(|b| b.ansicht)
    }
    pub(crate) fn blick(&self, ansicht: Ansicht) -> Option<&Blick> {
        self.text.blicke.iter().find(|b| b.ansicht == ansicht)
    }

    /// Neue Handlage für das Schild unter `p`. Im Grundriss gehen Bauteile,
    /// freie Texte und Bewegungsflächen vor, außer der Druck gilt einer
    /// Maßzahl.
    fn schild_greifen(&self, ui: &Ui, ansicht: Ansicht, p: Pos2) -> Option<Schildzug> {
        if self.proposal.is_some() || ui.input(|i| i.modifiers.shift) {
            return None;
        }
        let b = self.blick(ansicht)?;
        let s = b.bei(p)?;
        let schild = s.schluessel.clone()?;
        if let Ansicht::Grundriss { ebene } = ansicht {
            let punkt = b.abbildung.modell(p);
            let tol = 3. / self.scale.max(1e-6) as f64;
            if self.tool != Tool::Select
                || self.group_active()
                || self.text.editor.is_some()
                || text_bei(self.current(), &self.book, ebene, punkt, tol).is_some()
                || self.bewegung_vorrang(ui, b.abbildung.null)
                || (!schild.starts_with("mass:") && kern::hit(&self.doc, punkt, 8. / self.scale.max(1e-6) as f64).is_some())
            {
                return None;
            }
        }
        let lage = Handlage { ansicht, schild, anker: s.anker, ort: s.ort };
        Some(Schildzug { id: s.hand, lage, griff: s.feld.mitte - p })
    }

    /// Vorrang vor Rahmenauswahl und Verschieben der Ansicht.
    pub(crate) fn schild_vorrang(&self, ui: &Ui, ansicht: Ansicht) -> bool {
        if self.text.schildzug.is_some() {
            return true;
        }
        let (unten, start) = ui.input(|i| (i.pointer.primary_down(), i.pointer.press_origin()));
        start.filter(|_| unten).is_some_and(|s| self.schild_greifen(ui, ansicht, s).is_some())
    }

    /// Ziehen versetzt eine Beschriftung, Rechtsklick auf eine versetzte
    /// ordnet sie wieder automatisch an. Liefert `true`, wenn die Eingabe
    /// übernommen wurde.
    pub(crate) fn schild_eingabe(&mut self, ui: &Ui, resp: &Response, ansicht: Ansicht) -> bool {
        if let Some(mut z) = self.text.schildzug.take() {
            let (unten, zeiger, esc) =
                ui.input(|i| (i.pointer.primary_down(), i.pointer.latest_pos(), i.key_pressed(Key::Escape)));
            if z.lage.ansicht != ansicht {
                // Der Zug gehört einer anderen Ansicht, die ihn abschließt. Sie
                // kann im Bild des Loslassens erst später an die Reihe kommen.
                // Ist sie nicht mehr offen, verfällt er im nächsten Bild.
                let los = ui.input(|i| i.pointer.button_released(PointerButton::Primary));
                if unten || los {
                    self.text.schildzug = Some(z);
                }
                return false;
            }
            if let (Some(p), Some(b)) = (zeiger, self.blick(ansicht)) {
                z.lage.ort = b.abbildung.modell(p + z.griff);
            }
            if esc {
                return true;
            }
            if resp.drag_stopped_by(PointerButton::Primary) || !unten {
                self.schild_ausfuehren(&Auftrag::SchildVersetzen { id: z.id, lage: z.lage });
            } else {
                ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                self.text.schildzug = Some(z);
            }
            return true;
        }
        if resp.drag_started_by(PointerButton::Primary) {
            let start = ui.input(|i| i.pointer.press_origin());
            if let Some(z) = start.and_then(|s| self.schild_greifen(ui, ansicht, s)) {
                self.text.schildzug = Some(z);
                return true;
            }
        }
        if resp.secondary_clicked() && self.proposal.is_none() {
            let treffer = resp.interact_pointer_pos().and_then(|p| {
                let b = self.blick(ansicht)?;
                Some((b.bei(p)?.hand?, b.abbildung.modell(p)))
            });
            if let Some((id, punkt)) = treffer {
                match ansicht {
                    Ansicht::Grundriss { .. } if self.tool != Tool::Select => return false,
                    Ansicht::Grundriss { .. } => self.kontext_setzen(crate::kontext::Ziel::Schild(id), punkt, false),
                    // Schnitt und Detail haben kein Kontextmenü.
                    Ansicht::Schnitt | Ansicht::Detail { .. } => self.schild_ausfuehren(&Auftrag::SchildLoesen { id }),
                }
                return true;
            }
        }
        false
    }

    fn schild_ausfuehren(&mut self, a: &Auftrag) {
        if let Err(e) = a.ausfuehren(self) {
            self.note(e, true);
        }
    }

    pub(crate) fn kontext_schild(&mut self, ui: &mut Ui, id: u32) {
        ui.add_space(2.);
        ui.label(crate::app::bold("Beschriftung", 12.5).color(crate::app::SUB));
        ui.separator();
        if crate::kontext::punkt(ui, "Automatisch anordnen", "") {
            self.schild_ausfuehren(&Auftrag::SchildLoesen { id });
        }
    }

    /// Lässt sich das Schild unter dem Zeiger versetzen?
    pub(crate) fn schild_bei(&self, ansicht: Ansicht, p: Pos2) -> bool {
        self.blick(ansicht).is_some_and(|b| b.bei(p).is_some())
    }

    /// Mitte des Texts einer Kennung im letzten Bild.
    #[cfg(test)]
    pub(crate) fn schild_ort(&self, ansicht: Ansicht, schluessel: &str) -> Option<(Pos2, Pt)> {
        self.blick(ansicht)?.mit(schluessel).map(|s| (s.feld.mitte, s.ort))
    }
}
