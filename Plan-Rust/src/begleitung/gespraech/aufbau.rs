//! Bewusste Einzelkopie. Folgende Aufträge können die Wand weiter detaillieren.
//! Der Befehl liest nur bereits im Projekt geprüfte Schichten.
use super::*;
pub(super) fn parse(text: &str) -> Option<(String, bool)> {
    let text = text.trim().trim_end_matches(['.', '!']).to_lowercase();
    let line = text.strip_prefix("bitte ").unwrap_or(&text);
    let (name, it) = line
        .strip_prefix("kopiere den aufbau ")
        .map(|s| (s, false))
        .or_else(|| {
            line.strip_prefix("copia la stratigrafia ")
                .map(|s| (s, true))
        })?;
    Some((
        name.trim()
            .trim_matches(['"', '„', '“', '»', '«'])
            .to_owned(),
        it,
    ))
}
impl Plan {
    pub(crate) fn stack_prompt(&mut self, text: &str) -> bool {
        let Some((name, it)) = parse(text) else {
            return false;
        };
        match self.take_wall_stack(&name, it, false) {
            Ok(reply) => self.note(reply, false),
            Err(e) => self.note(e, true),
        }
        true
    }
    pub(super) fn take_wall_stack(&mut self, name: &str, it: bool, spoken: bool) -> R<String> {
        if self.proposal.is_some()
            || self.job.is_some()
            || self.live.talk.job.is_some()
            || self.types.open
        {
            return Err("Laufende Wandbearbeitung zuerst abschließen.".into());
        }
        let missing = if it {
            "Seleziona una parete."
        } else {
            "Bitte eine Wand wählen."
        };
        let base = if spoken {
            let target = self.live.target.as_ref().ok_or(missing)?;
            if &Target::read(self, target.selection())? != target {
                return Err("Wand geändert. Bitte neu binden.".into());
            }
            target.clone()
        } else {
            let target = Target::read(self, self.sel.ok_or(missing)?)?;
            if self.live.talk.active && self.live.target.as_ref() != Some(&target) {
                return Err("Die Auswahl stimmt nicht mit der Gesprächswand überein.".into());
            }
            target
        };
        let id = base.base.wall;
        let mut item = base
            .base
            .members
            .iter()
            .find(|i| i.id == id)
            .ok_or(missing)?
            .clone();
        let mut spec = base.spec.clone();
        let title = self.book.types.copy_stack(name, &mut spec)?;
        spec.dimensions((item.height * 1000.) as f32, None)?;
        if let Some(parts) = &self.book.physics {
            for outside in [true, false] {
                if parts
                    .get(&crate::library::components::wall(id, outside))
                    .is_some()
                {
                    return Err(
                        "Wand mit eigener Fachzuordnung. Aufbau in der Bauteilbibliothek prüfen."
                            .into(),
                    );
                }
            }
        }
        let old = item.thick * 1000.;
        let total = spec.total();
        if base.stored.as_ref() == Some(&spec) && (old - total as f64).abs() < 0.0001 {
            return Ok(if it {
                "Stratigrafia invariata."
            } else {
                "Aufbau unverändert."
            }
            .into());
        }
        item.thick = total as f64 / 1000.;
        let summary = format!(
            "{} · {title} · {old:.1} → {total:.1} mm",
            if it { "Copia" } else { "Einzelkopie" }
        );
        let result = ResultWall {
            item,
            spec: Some(spec),
            summary,
        };
        let action = Action {
            material: true,
            ..Default::default()
        };
        let result = self.execute_wall(&base, &action, result, true)?;
        self.live.talk.inspection = None;
        self.live.talk.route_reply = None;
        self.live.talk.read_wall = true;
        self.live.talk.reply_due = self.live.talk.auto_speak && self.live.mic.is_some();
        Ok(if it {
            let moved=self.live.talk.undo.last().filter(|s|s.wall()==id && s.order==self.revision.epoch())
                .map(|s|s.furniture.spoken(true)).unwrap_or_default();
            format!("Parete {id} · {title} · {old:.1} → {total:.1} mm · Copia indipendente.{moved}")
        } else {
            result
        })
    }
}
