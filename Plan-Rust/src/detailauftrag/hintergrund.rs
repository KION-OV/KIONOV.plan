//! DET-01 · Hintergrundbearbeitung und Agentenkanal.
//!
//! „Beim Zeichnen mitarbeiten“ liest seine Arbeit aus dem Register: nur
//! Bauteile mit neuen oder geänderten Anschlüssen kommen in die Warteschlange.
//! Eine Rücknahme oder ein geprüfter Anschluss nimmt den automatischen Eintrag
//! wieder heraus. Der Agent erhält die vorgemerkten Anschlüsse mit seinem
//! Auftrag und liefert seinen Vorschlag über dieselbe Fachoperation wie die
//! Hand, gebunden an den Stand, aus dem er gerechnet hat. Ein Vorschlag wird
//! nie übernommen, er wartet in der Detailprüfung auf eine Entscheidung.
use super::{stand_fuer, Anschluss, Befehl, Durch, Register};
use crate::{
    app::Plan,
    detail::{Book, Draft},
    kern::{Doc, Kind},
};
use std::collections::BTreeSet;

/// Meldung für einen Vorschlag, dessen Ausgangsstand nicht mehr gilt.
pub(crate) const VERALTET: &str =
    "Der Vorschlag gehört zu einem älteren Modellstand. Bitte auf dem aktuellen Stand neu ausarbeiten.";

impl Plan {
    /// Automatische Einträge der Warteschlange: vom Register vorgemerkt,
    /// nicht ausdrücklich beauftragt.
    fn automatisch(&self, id: u32) -> bool {
        !self.ng.briefs.contains_key(&id) || self.ng.tickets.get(&id).is_some_and(|t| t.automatic)
    }

    /// Plant nach einer Modelländerung die Hintergrundbearbeitung aus dem
    /// Register. `next` und `book` sind der neue Stand, sein Register ist
    /// bereits nachgeführt. Das bisherige Register steht noch in `self.book`.
    pub(crate) fn auftraege_einplanen(&mut self, next: &Doc, book: &Book) {
        if !self.ng.auto {
            return;
        }
        let (alt, neu) = (&self.book.detailauftraege, &book.detailauftraege);
        // Nur Anschlüsse, die mit dieser Änderung neu oder anders geworden sind.
        let teile: BTreeSet<u32> = neu
            .offen
            .iter()
            .filter(|o| alt.finde(o.teil, o.anschluss).map(|a| a.stand()) != Some(o.stand()))
            .map(|o| o.teil)
            .collect();
        self.auftraege_abgleichen_mit(neu);
        for id in teile {
            let Some(item) = crate::app::find(book.plan(next, id), id) else {
                continue;
            };
            if item.kind == Kind::Window {
                // Fenster und Wand teilen sich den Wandaufbau. Der Fensterauftrag
                // ersetzt einen automatischen Auftrag für die Wand.
                let host = item.host;
                if self.ng.queue.contains(&host) && self.automatisch(host) {
                    self.ng.queue.retain(|v| *v != host);
                    self.ng.briefs.remove(&host);
                }
            } else if next.items.iter().any(|i| i.kind == Kind::Window && i.host == id) {
                // Wie bisher: eine Wand mit Fenstern wird über ihre Fenster bearbeitet.
                continue;
            }
            if !self.ng.queue.contains(&id)
                && !self.ng.drafts.contains_key(&id)
                && self.ng.busy.as_ref().is_none_or(|w| w.id != id)
            {
                self.ng.queue.push_back(id);
            }
        }
        self.ng.last = std::time::Instant::now();
    }

    /// Entfernt automatische Einträge ohne offenen Auftrag, etwa nach einer
    /// Rücknahme oder wenn der Anschluss von Hand geprüft wurde.
    pub(crate) fn auftraege_abgleichen(&mut self) {
        let register = std::mem::take(&mut self.book.detailauftraege);
        self.auftraege_abgleichen_mit(&register);
        self.book.detailauftraege = register;
    }
    fn auftraege_abgleichen_mit(&mut self, register: &Register) {
        let offen: BTreeSet<u32> = register.offen.iter().map(|o| o.teil).collect();
        let weg: Vec<u32> = self
            .ng
            .queue
            .iter()
            .copied()
            .filter(|id| !offen.contains(id) && self.automatisch(*id))
            .collect();
        if weg.is_empty() {
            return;
        }
        self.ng.queue.retain(|id| !weg.contains(id));
        self.ng.briefs.retain(|id, _| !weg.contains(id));
        if self.ng.single.is_some_and(|id| weg.contains(&id)) {
            self.ng.single = None;
        }
        self.ng.trim_tickets();
    }

    /// Ergänzt den Auftrag an den Agenten um die vorgemerkten Anschlüsse.
    pub(crate) fn auftrag_mit_anschluessen(&self, id: u32, text: String) -> String {
        match self.book.detailauftraege.fuer_agent(id) {
            Some(z) if !text.contains("vorgemerkte Anschlüsse") => {
                format!("{}\n{z}", text.trim()).chars().take(1700).collect()
            }
            _ => text,
        }
    }

    /// Bindet die Antwort des Agenten an die offenen Aufträge ihres Bauteils.
    /// Liefert `false`, wenn ein automatischer Vorschlag verworfen und das
    /// Bauteil neu vorgemerkt wurde. Ändert nie ein Detail.
    pub(crate) fn vorschlag_binden(&mut self, d: &mut Draft) -> bool {
        let id = d.base.id;
        let offen: Vec<Anschluss> = self.book.detailauftraege.fuer(id).map(|o| o.anschluss).collect();
        if offen.is_empty() {
            return true;
        }
        let aktuell = d.fresh(&self.doc, &self.book);
        if aktuell && !d.error.is_empty() {
            // Rückfrage oder Fehler des Agenten bleibt in der Prüfung sichtbar.
            return true;
        }
        if aktuell {
            let text = vorschlagstext(d);
            let befehle: Vec<_> = offen
                .iter()
                .map(|&a| Befehl::Vorschlag {
                    teil: id,
                    anschluss: a.schluessel().into(),
                    stand: stand_fuer(a, &d.base, &d.was, &self.book),
                    text: text.clone(),
                    durch: Durch::Agent,
                })
                .collect();
            if self.hinterlegen(&befehle) > 0 {
                return true;
            }
        }
        // Kein Anschluss passt mehr zum Ausgangsstand des Agenten.
        if self.ng.auto && self.ng.tickets.get(&id).is_some_and(|t| t.automatic) {
            if !self.ng.queue.contains(&id) {
                self.ng.queue.push_back(id);
                self.ng.assign_groups(&[id], true);
            }
            self.note(
                format!("{} · Älterer Vorschlag verworfen. Neu für den aktuellen Stand vorgemerkt.", d.base.title()),
                false,
            );
            return false;
        }
        d.error = VERALTET.into();
        true
    }

    /// Hinterlegt Agentenvorschläge über [`Register::ausfuehren`], also über
    /// dieselbe Fachoperation wie die Hand. Anders als ein Befehl aus dem
    /// Panel entsteht dabei kein Schritt im Verlauf: eine Antwort aus dem
    /// Hintergrund verdrängt weder Rückgängig noch Wiederholen. Ein späteres
    /// Rückgängig stellt das Register vor der Änderung her und nimmt den
    /// Vorschlag damit mit. Liefert die Anzahl hinterlegter Vorschläge.
    pub(crate) fn hinterlegen(&mut self, befehle: &[Befehl]) -> usize {
        let revision = self.revision.next().saturating_sub(1);
        befehle
            .iter()
            .filter(|b| self.book.detailauftraege.ausfuehren(b, revision).is_ok())
            .count()
    }

    /// Lage eines Bauteils in der Hintergrundbearbeitung für die Anzeige.
    pub(crate) fn hintergrund_lage(&self, id: u32) -> Option<&'static str> {
        if self.ng.busy.as_ref().is_some_and(|w| w.id == id) {
            Some("Agent arbeitet am aktuellen Stand")
        } else if self.ng.queue.contains(&id) {
            Some("Für den Agenten vorgemerkt")
        } else if self.ng.drafts.get(&id).is_some_and(|d| d.ai && d.error.is_empty()) {
            Some("Entwurf des Agenten wartet in der Detailprüfung")
        } else {
            None
        }
    }
}

/// Kurzer, prüfbarer Text: Begründung, geänderte Maße und offener Prüfpunkt.
fn vorschlagstext(d: &Draft) -> String {
    let mut teile = Vec::new();
    if !d.reason.trim().is_empty() {
        teile.push(d.reason.trim().to_owned());
    }
    let aenderungen = d.changes();
    if !aenderungen.is_empty() {
        teile.push(aenderungen.iter().take(4).cloned().collect::<Vec<_>>().join(", "));
    }
    if !d.check.trim().is_empty() {
        teile.push(format!("Prüfpunkt: {}", d.check.trim()));
    }
    let text = teile.join(" · ");
    if text.is_empty() {
        "Entwurf des Agenten in der Detailprüfung".into()
    } else {
        text.chars().take(600).collect()
    }
}
