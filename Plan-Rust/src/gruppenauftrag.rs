//! Der lokale Agent darf ausschließlich den Versatz und die Aktion vorschlagen.
//! Auswahl, Öffnungen und neue IDs bleiben unter Kontrolle des CAD-Kerns.
use crate::{app::Plan, detail::Book, kern::Pt};
use serde::Deserialize;
use serde_json::json;
use std::time::{Duration, Instant};
pub const EXAMPLE: &str =
    "Kopiere die Auswahl 9 m nach oben. Der horizontale Abstand bleibt gleich.";
#[derive(Debug)]
pub struct Scope {
    before: Box<Book>,
    ids: Vec<u32>,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Reply {
    action: Action,
    x_m: f64,
    y_m: f64,
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Action {
    Copy,
    Move,
    Unclear,
}
#[derive(Debug)]
pub struct Proposal {
    scope: Scope,
    copy: bool,
    delta: Pt,
}
impl Scope {
    pub(crate) fn online(&self, text: &str) -> (String, String) {
        ("Übersetze nur diesen Verschiebe- oder Kopierauftrag als einzelnes JSON-Objekt mit action (copy, move oder unclear), x_m und y_m. Beide Achsen relativ in Metern. Rechts und unten positiv, links und oben negativ. Unveränderte Achse 0. Bei unklarer Richtung, fehlendem Maß oder mehreren Schritten unclear und beide Werte 0. Keine weiteren Felder, kein Markdown.".into(),
        json!({"anzahl":self.ids.len(),"auftrag":text}).to_string())
    }
    pub(crate) fn parse(self, raw: &str) -> Result<Proposal, String> {
        let r: Reply = serde_json::from_str(raw.trim())
            .map_err(|_| "Die Antwort enthält keinen gültigen Gruppenversatz.")?;
        let copy = match r.action {
            Action::Copy => true,
            Action::Move => false,
            Action::Unclear => {
                return Err("Bitte Kopieren oder Verschieben, Richtung und Abstand angeben.".into())
            }
        };
        let delta = Pt::new(r.x_m, r.y_m);
        if !delta.x.is_finite()
            || !delta.y.is_finite()
            || delta.x.abs().max(delta.y.abs()) > 200000.
            || delta.dist(Pt::default()) < 1.0e-8
        {
            return Err("Für den Versatz fehlt ein gültiger Abstand.".into());
        }
        Ok(Proposal {
            scope: self,
            copy,
            delta,
        })
    }
    pub fn ask(self, port: u16, mut model: String, text: &str) -> Result<Proposal, String> {
        let until = Instant::now() + Duration::from_secs(200);
        if model.is_empty() {
            model = crate::agent::http(port, None, until)?["data"][0]["id"]
                .as_str()
                .ok_or("Kein lokales Modell.")?
                .to_owned()
        }
        let schema = json!({"type":"object","properties":{
            "action":{"type":"string","enum":["copy","move","unclear"]},
            "x_m":{"type":"number"},"y_m":{"type":"number"}},
            "required":["action","x_m","y_m"],"additionalProperties":false});
        let system="Du liest einen einzelnen Verschiebe- oder Kopierauftrag für eine feste Auswahl im Grundriss. Gib den relativen Versatz in Metern als JSON an. action copy für Kopieren oder Duplizieren, move für Verschieben. X positiv nach rechts, negativ nach links. Y positiv nach unten, negativ nach oben. Eine unveränderte Achse ist 0. Konvertiere cm und mm in Meter. Beispiel: 35 cm nach oben ergibt x_m 0 und y_m -0.35. Wenn Richtung oder Maß fehlt, eine andere Bearbeitung oder mehrere Schritte verlangt werden, wähle unclear und beide Werte 0. Keine Annahmen.";
        let content = json!({"anzahl":self.ids.len(),"auftrag":text});
        let body = json!({"model":model,"temperature":0.0,"max_tokens":112,"stream":false,"response_format":{"type":"json_schema","json_schema":{"name":"Gruppenversatz","strict":true,"schema":schema}},"messages":[{"role":"system","content":system},{"role":"user","content":content.to_string()}]});
        let r = crate::agent::http(port, Some(&body), until)?;
        self.parse(
            r["choices"][0]["message"]["content"]
                .as_str()
                .ok_or("Keine lokale Antwort.")?,
        )
    }
}
impl Plan {
    pub fn selected_scope(&self) -> Option<Scope> {
        self.group_active().then(|| Scope {
            before: Box::new(self.book.clone()),
            ids: self.highlighted(),
        })
    }
    pub fn review_group(&mut self, proposal: Proposal, request: String) -> Result<(), String> {
        if self.group.previewing()
            || !self.group_active()
            || self.group.marking()
            || self.highlighted() != proposal.scope.ids
            || *proposal.scope.before != self.book
        {
            return Err(
                "Auswahl, Vorschau oder Projekt geändert. Der Auftrag wurde verworfen.".into(),
            );
        }
        self.preview_group(proposal.copy, proposal.delta);
        self.group.suggestion = Some((proposal.copy, proposal.delta, request));
        self.fit = true;
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;
    fn sample() -> Plan {
        let mut p = Plan::new(&Context::default());
        p.sample_workshop();
        p.start_group(&[1, 2, 4]);
        p
    }
    const COPY: &str = r#"{"action":"copy","x_m":0,"y_m":-9}"#;
    #[test]
    fn translation_matches_manual_and_stays_a_preview() {
        let mut p = sample();
        let reply = p.selected_scope().unwrap().parse(COPY).unwrap();
        let before = p.record();
        p.review_group(reply, EXAMPLE.into()).unwrap();
        assert_eq!(p.doc, before.doc);
        assert_eq!(p.book, before.book);
        let proposed = p.group_preview().unwrap();
        let mut manual = sample();
        manual.preview_group(true, Pt::new(0., -9.));
        assert_eq!(proposed.doc, manual.group_preview().unwrap().doc);
        p.preview_group(true, Pt::new(0., -9.5));
        p.finish_group();
        assert_eq!(p.doc.items.len(), before.doc.items.len() + 5);
        assert_ne!(p.doc, proposed.doc);
        p.history(false);
        assert_eq!(p.doc, before.doc);
        assert_eq!(p.book, before.book);
    }
    #[test]
    fn reject_other_actions_stale_selection_and_manual_edits() {
        let mut p = sample();
        for raw in [
            r#"{"action":"delete","x_m":1,"y_m":0}"#,
            r#"{"action":"move","x_m":0,"y_m":0}"#,
            r#"{"action":"copy","x_m":0,"y_m":3,"ids":[1]}"#,
            r#"{"action":"unclear","x_m":2,"y_m":0}"#,
        ] {
            assert!(p.selected_scope().unwrap().parse(raw).is_err())
        }
        let reply = p.selected_scope().unwrap().parse(COPY).unwrap();
        p.start_group(&[1, 4]);
        assert!(p.review_group(reply, EXAMPLE.into()).is_err());
        let reply = p.selected_scope().unwrap().parse(COPY).unwrap();
        p.preview_group(false, Pt::new(0., -8.));
        assert!(p.review_group(reply, EXAMPLE.into()).is_err());
        assert!(p.group.suggestion.is_none());
    }
}
