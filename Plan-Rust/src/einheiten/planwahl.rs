//! Räume und Freiflächen durch Klick im Grundriss zuordnen. Jeder Klick sendet
//! denselben [`Auftrag`] wie das Häkchen in der Liste.
use super::rechnung::{Ergebnis, Freiwert, Raumwert};
use super::{Auftrag, Raumbezug, Werkzeug};
use crate::app::{Plan, Tool};
use crate::brandschutz::formen;
use crate::kern::Pt;
use eframe::egui::{CursorIcon, Response, Ui};

pub(super) enum Treffer<'a> {
    Raum(&'a Raumwert),
    Frei(&'a Freiwert),
}
impl Treffer<'_> {
    pub fn key(&self) -> &str {
        match self {
            Self::Raum(r) => &r.key,
            Self::Frei(f) => &f.key,
        }
    }
    /// Ein Klick ordnet zu. Gehört die Fläche schon zur Einheit, löst er sie.
    pub fn auftrag(&self, einheit: u32) -> Auftrag {
        match self {
            Self::Raum(r) => {
                let raeume = vec![Raumbezug::schluessel(r.ebene, &r.key)];
                if r.einheit == Some(einheit) {
                    Auftrag::Loesen { raeume }
                } else {
                    Auftrag::Zuordnen { einheit, raeume }
                }
            }
            Self::Frei(f) if f.einheit == Some(einheit) => Auftrag::FreiflaecheLoesen { flaeche: f.key.clone() },
            Self::Frei(f) => {
                Auftrag::Freiflaeche { einheit, flaeche: f.key.clone(), art: f.art_oder_vorschlag(), anteil: None }
            }
        }
    }
}

/// Raum am Punkt, sonst die Freifläche.
pub(super) fn treffer(s: &Ergebnis, ebene: usize, p: Pt) -> Option<Treffer<'_>> {
    let raum = s.raeume.iter().find(|r| r.ebene == ebene && crate::teilgeschoss::innen(&r.punkte, p));
    raum.map(Treffer::Raum)
        .or_else(|| s.freie.iter().find(|f| f.ebene == ebene && formen::enthaelt(&f.form, p)).map(Treffer::Frei))
}

impl Werkzeug {
    /// Einheit, der ein Klick im Grundriss gerade Räume zuordnet.
    pub(super) fn wahl_fuer(&self) -> Option<u32> {
        self.einheit.filter(|_| self.fenster && self.wahl)
    }
    /// Läuft bei jedem Werkzeugwechsel und bei Esc. Ein Geschosswechsel setzt
    /// die Wahl danach fort.
    pub(crate) fn wahl_beenden(&mut self) {
        self.wahl = false;
        self.im_plan = None;
    }
    /// In der Liste oder im Grundriss unter dem Zeiger.
    pub(super) fn hervorgehoben(&self, key: &str) -> bool {
        [&self.zeiger, &self.im_plan].into_iter().any(|z| z.as_deref() == Some(key))
    }
}

impl Plan {
    pub(crate) fn einheiten_wahl_beginnen(&mut self) {
        self.tool(Tool::Select);
        self.select(None);
        self.perspective = false;
        self.einheiten.wahl = true;
    }
    /// Wahr, solange der Zeiger Räume wählt. Dann verschiebt er keine Bauteile.
    pub(crate) fn einheiten_eingabe(&mut self, ui: &Ui, resp: &Response, raw: Pt) -> bool {
        self.einheiten.im_plan = None;
        let Some(id) = self.einheiten.wahl_fuer().filter(|_| self.tool == Tool::Select) else {
            return false;
        };
        let stand = self.einheiten_stand();
        let ziel = if resp.hovered() { treffer(&stand, self.book.index(), raw) } else { None };
        if let Some(t) = &ziel {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            self.einheiten.im_plan = Some(t.key().to_owned());
        }
        if resp.clicked() {
            match &ziel {
                Some(t) => {
                    if let Err(e) = t.auftrag(id).ausfuehren(self) {
                        self.note(e, true);
                    }
                }
                None => self.note("Hier liegt kein geschlossener Raum und keine Freifläche.", false),
            }
        }
        true
    }
}
