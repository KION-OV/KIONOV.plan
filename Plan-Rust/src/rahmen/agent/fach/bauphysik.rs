//! Local dispatch uses the standard proposal card and explicit confirmation.
use super::*;
impl Plan {
    /// General PLAN commands keep their own language. Only a selected
    /// building-physics task or its pending proposal follows the study.
    pub(in super::super) fn bauphysik_aktiv(&self) -> bool {
        let f = &self.rahmen.agent.fach;
        f.offen
            .as_ref()
            .map(|o| o.fach)
            .or(f.gewaehlt)
            .is_some_and(|o| o.name == physik::AUFTRAG.name)
    }
    pub(in super::super) fn auftragssprache(&self) -> bp::model::Lang {
        if self.bauphysik_aktiv() {
            physik::sprache(self)
        } else {
            bp::model::Lang::De
        }
    }
    pub(in super::super) fn fachbezug(&self) -> String {
        if self.auftragssprache() == bp::model::Lang::De {
            return self.agent_kontext();
        }
        let level = self.book.level_name(self.book.index());
        if self.group_active() {
            return format!("{} elementi · {level}", self.highlighted().len());
        }
        match self
            .sel
            .and_then(|id| find(&self.doc, id))
            .filter(|_| self.focus_selection)
        {
            Some(i) => {
                let name = match i.kind {
                    crate::kern::Kind::Window => "Finestra F",
                    crate::kern::Kind::Wall => "Parete W",
                    crate::kern::Kind::Door => "Porta ",
                    _ => "Elemento ",
                };
                format!("{name}{} · {level}", i.id)
            }
            None => format!("Intero progetto · {level}"),
        }
    }

    pub(super) fn bauphysik_lokal(&mut self, c: &Context) -> bool {
        let selected = self.rahmen.agent.fach.gewaehlt;
        if selected.is_some_and(|f| f.name != physik::AUFTRAG.name) {
            return false;
        }
        let text = self.prompt.trim().to_owned();
        if text.starts_with('{') && selected.is_some() {
            return false;
        }
        // An explicitly selected discipline is sufficient context for free
        // language. Keep deterministic commands and pasted answers offline.
        let direct = physik::lokal(self, &text, false);
        let domain = selected.is_some()
            || direct.is_some()
            || matches!(grenze::vorab(None, &text), Some(grenze::Thema::Bauphysik));
        if !domain {
            return false;
        }
        // Do not reinterpret a specific local clarification as permission
        // to infer a missing unit, object, source or second operation.
        let local = direct.is_some();
        let probe =
            std::env::args_os().any(|a| a == "--bp-feldvergleich" || a == "--bauphysikprobe");
        let model = !probe
            && !text.starts_with('{')
            && !local
            && matches!(
                Einstellung::aus(&self.konto).weg(crate::lokal::available),
                Ok(Weg::Lokal)
            );
        let answer = if model {
            None
        } else {
            direct.or_else(|| physik::lokal(self, &text, true))
        };
        let kontext = self.fachbezug();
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
        let result = if model {
            self.fach_starten(&physik::AUFTRAG, &text, c)
        } else if let Some(answer) = answer {
            self.fach_empfangen(&physik::AUFTRAG, Some(&text), &answer, None)
        } else {
            Err(physik::sprache(self)
                .t(
                    "Bitte einen einzelnen Bauphysikauftrag angeben.",
                    "Indica una sola operazione di fisica tecnica.",
                )
                .into())
        };
        if let Err(e) = result {
            self.fach_eingabe_zurueck(&text);
            self.rahmen.agent.sagen(Rolle::Fehler, e);
        }
        self.agent_abgleichen();
        true
    }
    // A follow-up never replaces a pending proposal and cannot commit it.
    pub(in super::super) fn sommerfrage(&self, text: &str) -> bool {
        let a = &self.rahmen.agent.fach;
        if a.arbeitet() || a.gewaehlt.is_some_and(|f| f.name != physik::AUFTRAG.name) {
            return false;
        }
        let lower = text.to_lowercase();
        let words = lower
            .split(|c: char| !c.is_alphabetic())
            .filter(|x| !x.is_empty())
            .collect::<Vec<_>>();
        let season = words
            .iter()
            .any(|w| matches!(*w, "sommer" | "sommerlich" | "estate"));
        if !season
            || !words.iter().any(|w| {
                matches!(
                    *w,
                    "dann"
                        | "damit"
                        | "dadurch"
                        | "passiert"
                        | "ändert"
                        | "folgen"
                        | "bedeutet"
                        | "effekt"
                        | "effetti"
                        | "cambia"
                        | "succede"
                )
            })
        {
            return false;
        }
        if let Some(o) = &a.offen {
            return o.fach.name == physik::AUFTRAG.name;
        }
        a.letzte
            .as_ref()
            .is_some_and(|o| o.fach.name == physik::AUFTRAG.name)
            || a.gewaehlt.is_some()
            || self.sel.is_some_and(|id| {
                self.doc
                    .items
                    .iter()
                    .any(|q| q.id == id && q.kind == crate::kern::Kind::Window)
            })
    }
    pub(in super::super) fn sommerantwort(&mut self, text: &str) {
        let a = &self.rahmen.agent.fach;
        let stale = if a.offen.is_some() {
            !self.fach_aktuell()
        } else {
            a.letzte
                .as_ref()
                .is_some_and(|x| x.fach.name == physik::AUFTRAG.name)
                && self.fach_ruecknehmbar().is_none()
        };
        let antwort = if stale {
            physik::sprache(self).t("Auswahl oder Planstand geändert. Welche aktuelle Öffnung soll ich untersuchen?","Selezione o piano modificato. Quale apertura attuale devo analizzare?").into()
        } else {
            physik::sommer(self, a.offen.as_ref().map(|o| o.json.as_str())).unwrap_or_else(|e| e)
        };
        let kontext = self.fachbezug();
        let a = &mut self.rahmen.agent;
        a.verlauf.push(Eintrag {
            rolle: Rolle::Nutzer,
            text: text.into(),
            kontext,
            karte: None,
        });
        a.sagen(Rolle::Agent, antwort);
        a.unten = true;
        self.prompt.clear();
        self.agent_abgleichen();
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
            Err(physik::sprache(self)
                .t(
                    "Stand oder Auswahl geändert. Bauphysiklauf verworfen.",
                    "Stato o selezione modificati. Calcolo scartato.",
                )
                .to_owned())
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
