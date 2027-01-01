//! Eine Fachwahl kann mehrere gebundene Aufträge benennen.
//! Räume, Typen und Bauteile werden erst in PLAN aufgelöst.
use super::*;
use crate::{
    ausbau::{self, Art},
    kern::Pt,
};
use serde_json::{json, Value};

#[derive(serde::Deserialize, Default, PartialEq)]
#[serde(rename_all = "lowercase")]
pub(super) enum Lage {
    Links,
    Rechts,
    #[default]
    Offen,
}

#[derive(Clone)]
struct Raum {
    nummer: String,
    punkt: Pt,
}

pub(super) struct OffeneFrage {
    stand: Stand,
    kandidaten: Vec<Raum>,
    name: String,
    boden: bool,
    typ: Option<String>,
    plaene: bool,
}

fn enthalten(text: &str, teil: &str) -> bool {
    let t = text.to_lowercase();
    let w = teil.to_lowercase();
    !w.is_empty()
        && t.match_indices(&w).any(|(i, _)| {
            !t[..i].chars().next_back().is_some_and(char::is_alphanumeric)
                && !t[i + w.len()..].chars().next().is_some_and(char::is_alphanumeric)
        })
}
fn bodenwahl(t: &str) -> R<Option<String>> {
    let mut ids = ausbau::typen_fuer(Art::Boden).filter(|a| enthalten(t, &a.id));
    let typ = ids.next().map(|a| a.id.clone());
    if ids.next().is_some() {
        return Err("Bitte genau einen Bodenaufbau wählen.".into());
    }
    Ok(typ)
}
impl Plan {
    pub(super) fn raumfolge_beginnen(
        &mut self,
        text: &str,
        raum: String,
        lage: Lage,
        name: String,
        boden: bool,
        plaene: bool,
    ) -> R<String> {
        if (!name.is_empty() && !enthalten(text, &name)) || (name.is_empty() && !boden) {
            return Err("Bitte den gewünschten Raumnamen oder Aufbau angeben.".into());
        }
        let ix = self.book.index();
        let plaetze = crate::raeume::im_projekt(&self.doc, &self.book, ix);
        let stempel = crate::raumdaten::stamps(&self.book, ix, &plaetze);
        let nummer = stempel.iter().any(|s| enthalten(text, &s.info.number));
        let mut kandidaten = Vec::new();
        for (r, s) in plaetze.iter().zip(stempel) {
            let i = &s.info;
            if enthalten(text, &i.number)
                || !nummer
                    && !i.name.is_empty()
                    && i.name.to_lowercase() == raum.trim().to_lowercase()
                    && enthalten(text, &i.name)
            {
                kandidaten.push(Raum {
                    nummer: i.number.clone(),
                    punkt: r.mitte,
                });
            }
        }
        if kandidaten.is_empty() {
            return Err(
                "Welcher Raum im aktuellen Geschoss ist gemeint? Bitte die Nummer aus dem Grundriss nennen.".into(),
            );
        }
        kandidaten.sort_by(|a, b| a.punkt.x.total_cmp(&b.punkt.x));
        if lage == Lage::Rechts {
            kandidaten.reverse();
        }
        if !nummer
            && kandidaten.len() > 1
            && lage != Lage::Offen
            && (kandidaten[0].punkt.x - kandidaten[1].punkt.x).abs() > 1e-4
        {
            kandidaten.truncate(1);
        }
        let typ = if boden {
            bodenwahl(text)?.or_else(|| {
                self.ausbau
                    .bereich
                    .as_deref()
                    .and_then(ausbau::typ)
                    .filter(|t| t.art == Art::Boden)
                    .map(|t| t.id.clone())
            })
        } else {
            None
        };
        let frage = OffeneFrage {
            stand: Stand::neu(self, &ausbau::FACHAUFTRAG)?,
            kandidaten,
            name,
            boden,
            typ,
            plaene,
        };
        self.raumfolge_weiter(frage)
    }
    fn raumfolge_weiter(&mut self, q: OffeneFrage) -> R<String> {
        let [r] = q.kandidaten.as_slice() else {
            let ids = q
                .kandidaten
                .iter()
                .map(|r| r.nummer.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            self.rahmen.agent.fach.raumfolge = Some(q);
            return Ok(format!("Welcher Raum ist gemeint? {ids}"));
        };
        let raum = &r.nummer;
        let ix = self.book.index();
        let mut teile = vec![];
        if q.boden {
            let Some(typ) = q.typ.as_ref() else {
                let name = if q.name.is_empty() {
                    raum.clone()
                } else {
                    format!("{raum} als „{}“", q.name)
                };
                self.rahmen.agent.fach.raumfolge = Some(q);
                return Ok(format!(
                    "Für {name} ist kein Aufbau ausgewählt. Welchen Bodenaufbau soll ich verwenden?"
                ));
            };
            let a = ausbau::Auftrag::Anlegen {
                ebene: ix,
                typ: typ.clone(),
                ort: ausbau::Ort::Raum { punkt: r.punkt },
                waende: vec![],
            };
            teile.push((&ausbau::FACHAUFTRAG, format!("{raum} · Bodenaufbau {typ}"), json!(a)));
        }
        if !q.name.is_empty() {
            let a = json!({"auftrag":"benennen","raeume":[{"geschoss":ix,"raum":{"nummer":raum},"name":q.name}]});
            teile.push((&crate::raumdaten::FACHAUFTRAG, format!("{raum} · {}", q.name), a));
        }
        self.gebundene_folge(teile, q.plaene)?;
        Ok(format!("{raum} · Die Mappe zeigt den Vorschlag und seine Folgen. Das Modell bleibt bis zur Entscheidung unverändert."))
    }
    pub(in crate::rahmen::agent) fn raumfolge_antwort(&mut self, text: &str) -> Option<String> {
        let mut q = self.rahmen.agent.fach.raumfolge.take()?;
        if Stand::neu(self, &ausbau::FACHAUFTRAG).ok().as_ref() != Some(&q.stand) {
            return Some(
                "Der Raumbezug hat sich geändert. Bitte den Auftrag auf dem aktuellen Stand wiederholen.".into(),
            );
        }
        if super::super::gespraech::nur_zeigen(text) {
            self.rahmen.agent.fach.raumfolge = Some(q);
            return None;
        }
        let mut antwort = false;
        if q.kandidaten.len() > 1 {
            let treff = q
                .kandidaten
                .iter()
                .filter(|r| enthalten(text, &r.nummer))
                .cloned()
                .collect::<Vec<_>>();
            if treff.len() == 1 {
                q.kandidaten = treff;
                antwort = true;
            }
        }
        if q.boden {
            match bodenwahl(text) {
                Ok(Some(t)) => {
                    q.typ = Some(t);
                    antwort = true;
                }
                Err(e) => {
                    self.rahmen.agent.fach.raumfolge = Some(q);
                    return Some(e);
                }
                _ => {}
            }
        }
        if !antwort {
            self.rahmen.agent.fach.raumfolge = Some(q);
            return None;
        }
        Some(self.raumfolge_weiter(q).unwrap_or_else(|e| e))
    }
    pub(in crate::rahmen::agent) fn raumfolge_auswahl(&mut self, ui: &mut Ui) {
        let Some(q) = &self.rahmen.agent.fach.raumfolge else {
            return;
        };
        let mut eingabe = None;
        ui.horizontal_wrapped(|ui| {
            if q.kandidaten.len() > 1 {
                for r in &q.kandidaten {
                    if ui.button(&r.nummer).clicked() {
                        eingabe = Some(r.nummer.clone());
                    }
                }
            } else {
                for t in ausbau::typen_fuer(Art::Boden) {
                    if ui.button(t.titel()).on_hover_text(t.aufbau()).clicked() {
                        eingabe = Some(t.id.clone());
                    }
                }
            }
        });
        if ui.button("Rückfrage schließen").clicked() {
            self.rahmen.agent.fach.raumfolge = None;
        }
        if let Some(t) = eingabe {
            self.prompt = t;
            self.rahmen.agent.senden = true;
        }
    }
    pub(super) fn heizfolge(&mut self, text: &str, plaene: bool) -> R<String> {
        let mut k = self.book.fussbodenheizung.raeume.iter().filter_map(|(&id, r)| {
            let nr = crate::fussbodenheizung::raumkennung(id);
            (r.ebene == self.book.index() && enthalten(text, &nr)).then_some(nr)
        });
        let nr = k
            .next()
            .filter(|_| k.next().is_none())
            .ok_or("Bitte genau eine vorhandene BH-Kennung auf diesem Geschoss nennen.")?;
        if text.to_uppercase().match_indices(&nr).any(|(i, _)| {
            let t = text.to_uppercase();
            t[i + nr.len()..]
                .strip_prefix('.')
                .is_some_and(|s| s.starts_with(|c: char| c.is_ascii_digit()))
        }) {
            return Err(
                "Der Verlegeabstand gilt für die ganze Heizfläche. Soll er für alle ihre Kreise gelten?".into(),
            );
        }
        let mm = crate::agentenlauf::fenster::mass(&text.to_lowercase())
            .ok_or("Bitte den gewünschten Verlegeabstand mit Einheit nennen.")?;
        let a = json!({"vorgang":"raum","bauteil":nr,"angabe":{"abstand":mm/1000.}});
        self.gebundene_folge(
            vec![(
                &crate::fussbodenheizung::FACHAUFTRAG,
                format!("{nr} · Verlegeabstand {mm} mm"),
                a,
            )],
            plaene,
        )?;
        Ok(format!(
            "{nr} · Die Fachprüfung zeigt Rohrlängen und offene Angaben. Die Auslegung bleibt zu prüfen."
        ))
    }
    fn gebundene_folge(&mut self, teile: Vec<(&'static Fachauftrag, String, Value)>, plaene: bool) -> R<()> {
        // Erst den ganzen Satz gegen dieselben Fachregeln prüfen. Eine
        // unvollständige Eingabe hinterlässt keine halbe Kartengruppe.
        let mut karten = vec![];
        for (f, t, a) in teile {
            let antwort = json!({"fachauftrag":f.name,"anlass":t,"unsicherheiten":[],"auftrag":a}).to_string();
            if !crate::agentenlauf::folge::gemeinsam(f)
                || !matches!(pruefen(self,f,&antwort)?,Antwort::Vorschlag(v) if !v.vorschau.auskunft)
            {
                return Err(format!("{} braucht eine eigene Prüfung.", f.titel));
            }
            karten.push((f, antwort));
        }
        let nr = self.rahmen.agent.fach.zaehler;
        let n = self.rahmen.agent.verlauf.len();
        self.rahmen.agent.fach.sammelt = true;
        let ergebnis = karten
            .into_iter()
            .try_for_each(|(f, a)| self.fach_empfangen(f, None, &a, None));
        let z = &mut self.rahmen.agent.fach;
        z.sammelt = false;
        if let Err(e) = ergebnis {
            while z.offen.as_ref().is_some_and(|o| o.nr > nr) {
                z.offen = z.weitere.pop();
            }
            self.rahmen.agent.verlauf.truncate(n);
            return Err(e);
        }
        z.raumfolge = None;
        self.fachfolge_start(nr, plaene);
        Ok(())
    }
}
