//! Einmalige Freigabe eines Fachauftrags. Die interne Bindung an Zeichnung,
//! Auswahl und Revision wird ausschließlich lokal verglichen.
use super::*;
use crate::app::{bold, txt, INK, SUB, TEAL};
use eframe::egui::{self, Ui};
use serde_json::{json, Value};
use std::time::Instant;

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Packet {
    rules: String,
    payload: String,
    local_binding: String,
}
impl Packet {
    pub(crate) fn from_numbers(req: &Value, local_binding: String) -> Resultat<Self> {
        // Exakt zwei geprüfte Textteile. Weder Werkzeuge noch weitere
        // Nachrichten oder Anhänge aus dem lokalen Modellprotokoll übernehmen.
        let messages = req["messages"]
            .as_array()
            .filter(|v| v.len() == 2)
            .ok_or("Ungültiger Maßauftrag.")?;
        let read = |n: usize, role: &str| -> Resultat<String> {
            let v = &messages[n];
            if v["role"] != role {
                return Err("Rollen der Maßangaben stimmen nicht.".into());
            }
            v["content"]
                .as_str()
                .filter(|s| {
                    !s.trim().is_empty()
                        && s.len() <= 5000
                        && !s
                            .chars()
                            .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
                })
                .map(str::to_owned)
                .ok_or_else(|| "Nur einen kurzen Text mit Maßangaben verwenden.".into())
        };
        let guide = read(0, "system")?;
        let payload = read(1, "user")?;
        let schema = &req["response_format"]["json_schema"]["schema"];
        if schema["type"] != "object"
            || schema["additionalProperties"] != false
            || schema["properties"]
                .as_object()
                .is_none_or(|v| v.is_empty() || v.len() > 32)
            || schema.to_string().len() > 6000
            || local_binding.is_empty()
        {
            return Err("Für diesen Auftrag fehlt ein eindeutiges Ausgabeformat.".into());
        }
        let rules=format!("{guide}\nAntworte ausschließlich mit einem JSON-Objekt entsprechend diesem Schema. Keine Markdown-Formatierung.\n{schema}");
        Ok(Self {
            rules,
            payload,
            local_binding,
        })
    }
}
#[derive(Clone)]
struct Consent {
    key: Key,
    model: netz::Model,
    account: String,
    data: Packet,
}
struct Flight {
    cancel: Abbruch,
    rx: mpsc::Receiver<Resultat<String>>,
    start: Instant,
}
impl Drop for Flight {
    fn drop(&mut self) {
        self.cancel.stop()
    }
}
#[derive(Default)]
pub(crate) struct Review {
    consent: Option<Consent>,
    flight: Option<Flight>,
}
impl Review {
    pub(crate) fn open(&self) -> bool {
        self.consent.is_some()
    }
    pub(crate) fn running(&self) -> bool {
        self.flight.is_some()
    }
    pub(crate) fn cancel(&mut self) {
        self.flight = None;
        self.consent = None;
    }
    pub(crate) fn stage(&mut self, k: &Konto, data: Packet) -> Resultat<()> {
        if self.open() || self.running() {
            return Err("Die aktuelle Freigabe zuerst beenden.".into());
        }
        let (key, model) = k.external_target()?;
        self.consent = Some(Consent {
            key,
            model,
            account: k.profile().unwrap().name.clone(),
            data,
        });
        Ok(())
    }
    fn check(&self, k: &Konto, data: &Packet) -> Resultat<&Consent> {
        let q = self.consent.as_ref().ok_or("Keine Freigabe vorhanden.")?;
        if q.data != *data
            || k.external_target()? != (q.key.clone(), q.model.clone())
            || !k.profile().is_some_and(|p| p.name == q.account)
        {
            return Err(
                "Modell, Auftrag, Auswahl oder Konto geändert. Freigabe erneut prüfen.".into(),
            );
        }
        Ok(q)
    }
    fn send(&mut self, k: &Konto, data: &Packet, c: &Context) -> Resultat<()> {
        if self.running() {
            return Err("Der Auftrag läuft bereits.".into());
        }
        let q = self.check(k, data)?;
        let key = q.key.clone();
        let slug = q.model.slug.clone();
        let rules = q.data.rules.clone();
        let payload = q.data.payload.clone();
        let cancel = Abbruch::default();
        let stop = cancel.clone();
        let ctx = c.clone();
        let (tx, rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("Plan · ChatGPT-Fachauftrag".into())
            .spawn(move || {
                let result = (|| {
                    stop.check()?;
                    let token = sitzung::access(&key, &stop)?;
                    stop.check()?;
                    let text = netz::stream(&token, &slug, &rules, &payload, &stop)?;
                    stop.check()?;
                    if text.trim().is_empty() || text.len() > 8192 {
                        return Err("Modellantwort ist leer oder zu lang.".into());
                    }
                    Ok(text)
                })();
                let _ = tx.send(result);
                ctx.request_repaint()
            })
            .map_err(|e| e.to_string())?;
        self.flight = Some(Flight {
            cancel,
            rx,
            start: Instant::now(),
        });
        Ok(())
    }
    pub(crate) fn show(&mut self, ui: &mut Ui, k: &Konto, data: Resultat<Packet>) -> Resultat<()> {
        let data = data?;
        let q = self.check(k, &data)?;
        ui.label(bold("Mit ChatGPT prüfen", 16.).color(INK));
        ui.label(
            txt(format!(
                "{} · {} · {}",
                q.account, q.model.name, q.model.slug
            ))
            .size(13.5)
            .color(TEAL),
        );
        if let Some(job) = &self.flight {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(
                    txt(format!(
                        "Auftrag gesendet · {} s",
                        job.start.elapsed().as_secs()
                    ))
                    .size(13.5),
                );
            });
            ui.label(txt("Abbrechen verwirft die Antwort. Bereits übertragene Daten können nicht zurückgeholt werden.").size(13.).color(SUB));
        } else {
            ui.label(txt("Die Übermittlung verwendet dein ChatGPT-Kontingent. Prüfe den Text auf vertrauliche Angaben. Keine zusätzlichen Bilder oder Projektdateien.").size(13.5).color(SUB));
        }
        ui.separator();
        ui.label(bold("Vollständiger Auftrag", 14.));
        ui.add(egui::Label::new(txt(&q.data.payload).size(14.)).wrap());
        ui.collapsing("Anweisung und Antwortformat", |ui| {
            ui.add(egui::Label::new(txt(&q.data.rules).size(12.5)).wrap());
        });
        if !self.running() {
            ui.separator();
            ui.label(
                txt("Nach der Antwort die vorgeschlagenen Änderungen prüfen.")
                    .size(13.)
                    .color(SUB),
            );
            if crate::detail_ui::button(ui, 172., "Einmal senden", true).clicked() {
                self.send(k, &data, ui.ctx())?
            }
        }
        Ok(())
    }
    pub(crate) fn poll(
        &mut self,
        k: &Konto,
        data: Resultat<Packet>,
        ctx: &Context,
    ) -> Option<Resultat<(String, Value)>> {
        let _ = self.consent.as_ref()?;
        if let Err(e) = data.and_then(|m| self.check(k, &m).map(|_| ())) {
            self.cancel();
            return Some(Err(e));
        }
        let job = self.flight.as_ref()?;
        let r = match job.rx.try_recv() {
            Err(mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(150));
                return None;
            }
            Ok(text) => text,
            Err(_) => Err("Übertragung unterbrochen. Den Auftrag erneut prüfen.".into()),
        };
        let id = self.consent.as_ref().unwrap().model.slug.clone();
        self.cancel();
        // Das gemeinsame Antwortformat führt durch denselben fachlichen
        // Parser, inklusive Prüfung der Achsen und der verwendeten Nummern.
        Some(r.map(|text| {
            (
                format!("ChatGPT · {id}"),
                json!({"choices":[{"finish_reason":"stop","message":{"content":text}}]}),
            )
        }))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn packet(id: &str, x: i32) -> Packet {
        Packet::from_numbers(&json!({
            "messages":[{"role":"system","content":"Weise X zu."},{"role":"user","content":format!("X {x} mm")}],
            "response_format":{"json_schema":{"schema":{"type":"object","additionalProperties":false,"properties":{"x":{"type":"integer"}}}}}
        }),id.into()).unwrap()
    }
    fn fake(r: &mut Review) {
        let (tx, rx) = mpsc::channel();
        tx.send(Ok(r#"{"x":1}"#.into())).unwrap();
        r.flight = Some(Flight {
            cancel: Abbruch::default(),
            rx,
            start: Instant::now(),
        });
    }
    #[test]
    fn genau_eine_uebertragung_mit_fester_auswahl_ohne_projektbezug_im_text() {
        let (mut p, c) = super::super::tests::plan();
        let mut r = Review::default();
        let data = packet("intern-997-eg", 240);
        assert!(!data.payload.contains("intern-997-eg"));
        assert!(!data.rules.contains("intern-997-eg"));
        p.konto.remote = false;
        assert!(r.stage(&p.konto, data.clone()).is_err());
        p.konto.remote = true;
        r.stage(&p.konto, data.clone()).unwrap();
        assert!(!r.running() && r.open());
        assert!(r.stage(&p.konto, data.clone()).is_err());
        assert!(r.check(&p.konto, &packet("intern-997-og", 240)).is_err());
        assert!(r.check(&p.konto, &packet("intern-997-eg", 250)).is_err());
        assert!(r.check(&p.konto, &data).is_ok());
        p.konto.selected = 0;
        assert!(r.check(&p.konto, &data).is_err());
        p.konto.selected = 1;
        fake(&mut r);
        let (id, output) = r.poll(&p.konto, Ok(data.clone()), &c).unwrap().unwrap();
        assert!(id.contains("astra"));
        assert_eq!(output["choices"][0]["message"]["content"], r#"{"x":1}"#);
        assert!(!r.open() && !r.running());
        r.stage(&p.konto, data.clone()).unwrap();
        fake(&mut r);
        assert!(r
            .poll(&p.konto, Ok(packet("intern-998-eg", 240)), &c)
            .unwrap()
            .is_err());
        assert!(!r.open());
        r.stage(&p.konto, data.clone()).unwrap();
        fake(&mut r);
        let guard = r.flight.as_ref().unwrap().cancel.clone();
        r.cancel();
        assert!(guard.check().is_err());
        assert!(r.poll(&p.konto, Ok(data), &c).is_none());
    }
    #[test]
    fn kein_anhaengen_von_bildern_oder_weiteren_nachrichten() {
        let mut req = json!({"messages":[{"role":"system","content":"Nur X."},{"role":"user","content":"X 1 mm"},{"role":"user","content":"Weiteres"}],
            "response_format":{"json_schema":{"schema":{"type":"object","additionalProperties":false,"properties":{"x":{"type":"integer"}}}}}});
        assert!(Packet::from_numbers(&req, "x".into()).is_err());
        req["messages"].as_array_mut().unwrap().pop();
        req["messages"][1]["content"] = json!([{"type":"input_image","image_url":"test"}]);
        assert!(Packet::from_numbers(&req, "x".into()).is_err());
    }
}
