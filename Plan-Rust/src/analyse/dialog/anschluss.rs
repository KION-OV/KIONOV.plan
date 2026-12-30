//! Die Hülle schneidet Linien u. a. am Balkon und an Schwellen. Solche
//! Teilstücke dürfen nie stillschweigend den Kennwert der ganzen Linie erhalten.
use super::*;
use crate::analyse::bauphysik::{gleiche_strecke, Arbeitsplatz};
use crate::gebaeudehuelle::anschluesse::Anschluss;

impl Plan {
    pub(crate) fn bauphysik_am_anschluss(
        &mut self,
        a: &Anschluss,
        raeume: &[&str],
    ) -> Result<(), String> {
        if self.analysis.open
            || self.analysis.pending()
            || self.proposal.is_some()
            || self.job.is_some()
        {
            return Err("Bitte zuerst die laufende Bearbeitung abschließen.".into());
        }
        let mut editor = Editor::start(&self.doc, &self.book);
        let m = &editor.model;
        if raeume.is_empty() || raeume.len() != a.raeume.len() {
            return Err("Die Raumzuordnung der Linie ist unvollständig.".into());
        }
        let mut treffer = m.joints.lines.iter().enumerate().filter(|(_, l)| {
            a.ix == l.floor
                && a.bauteile == l.parts
                && raeume.iter().all(|id| {
                    l.zones
                        .iter()
                        .any(|&i| m.zones.get(i).is_some_and(|z| z.id == *id))
                })
                && gleiche_strecke((a.a, a.b, a.laenge), (l.a, l.b, l.metres))
        });
        let (j, linie) = treffer.next().ok_or("Keine deckungsgleiche Anschlusslinie. Aufgeteilte Strecken bitte in der Gebäudehülle prüfen.")?;
        if treffer.next().is_some() {
            return Err(
                "Mehrere Linien decken sich. Den Anschluss bitte in der Analyse auswählen.".into(),
            );
        }
        let z = linie
            .zones
            .iter()
            .copied()
            .find(|&i| m.zones.get(i).is_some_and(|z| z.id == raeume[0]))
            .ok_or("Der Raum an der Anschlusslinie fehlt im Plan.")?;
        editor.joint = j;
        editor.choice = z;
        editor.fach_am_anschluss(self)?;
        *self.analysis = editor;
        Ok(())
    }
}

impl Editor {
    pub(super) fn fach_am_anschluss(&mut self, p: &Plan) -> Result<(), String> {
        if self.pending() || self.anderungen() || p.job.is_some() || p.proposal.is_some() {
            return Err("Bitte offene Eingaben vor dem Wechsel übernehmen oder verwerfen.".into());
        }
        let l = self
            .model
            .joints
            .lines
            .get(self.joint)
            .ok_or("Anschluss auswählen.")?;
        let i = if l.zones.contains(&self.choice) {
            self.choice
        } else {
            *l.zones
                .first()
                .ok_or("An diesem Anschluss fehlt der Raumbezug.")?
        };
        let z = self
            .model
            .zones
            .get(i)
            .ok_or("Unbekannter Raum an der Anschlusslinie.")?;
        // Erst nach eindeutiger Zuordnung wechseln. Bei einem Fehler bleiben
        // der ursprüngliche Bearbeitungsbereich und seine Auswahl erhalten.
        let fach = Arbeitsplatz::am_anschluss(p, &self.model, l, i)?;
        self.fach = Some(Box::new(fach));
        self.choice = i;
        self.floor = z.floor;
        self.tab = BAUPHYSIK;
        self.fachansicht.solo = false;
        self.error.clear();
        Ok(())
    }
}
