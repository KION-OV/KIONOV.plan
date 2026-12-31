//! Local dispatch uses the standard proposal card and explicit confirmation.
use super::*;
impl Plan {
    pub(super) fn bauphysik_lokal(&mut self, c: &Context) -> bool {
        let selected = self.rahmen.agent.fach.gewaehlt;
        if selected.is_some_and(|f| f.name != physik::AUFTRAG.name) {
            return false;
        }
        let text = self.prompt.trim().to_owned();
        if text.starts_with('{') && selected.is_some() {
            return false;
        }
        let Some(answer) = physik::lokal(self, &text, selected.is_some()) else {
            return false;
        };
        let kontext = self.agent_kontext();
        let a = &mut self.rahmen.agent;
        a.fach.ctx = c.clone();
        a.verlauf.push(Eintrag {
            rolle: Rolle::Nutzer,
            text: text.clone(),
            kontext,
            karte: None,
        });
        a.unten = true;
        self.prompt.clear();
        if let Err(e) = self.fach_empfangen(&physik::AUFTRAG, Some(&text), &answer, None) {
            self.rahmen.agent.sagen(Rolle::Fehler, e);
        }
        self.agent_abgleichen();
        true
    }
    pub(crate) fn bauphysik_job(&mut self) -> (&mut Option<Box<physik::Rechnung>>, Context) {
        let fach = &mut self.rahmen.agent.fach;
        (&mut fach.rechnung, fach.ctx.clone())
    }
    pub(super) fn bauphysik_abholen(&mut self) {
        if self.rahmen.agent.fach.rechnung.is_none() {
            return;
        }
        let result = if !self.fach_aktuell() {
            Err("Stand oder Auswahl geändert. Bauphysiklauf verworfen.".to_owned())
        } else if self
            .rahmen
            .agent
            .fach
            .rechnung
            .as_mut()
            .is_some_and(|r| r.fertig())
        {
            self.fach_uebernehmen()
        } else {
            return;
        };
        if let Err(e) = result {
            self.fach_verwerfen();
            self.rahmen.agent.sagen(Rolle::Fehler, e);
        }
    }
}
