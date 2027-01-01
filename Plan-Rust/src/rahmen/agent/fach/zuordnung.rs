//! Freie Eingaben werden erst zugeordnet. In diesem Schritt sieht das
//! Modell nur die Eingabe, die Art der Auswahl und bei einer Fensterfolge
//! die Zahl der Geschosse. Es sieht keine Zeichnung und kann nichts ausführen.
use super::*;
use crate::agent::fachauftraege::{finde, VERZEICHNIS};
use crate::rahmen::agent::gespraech::nur_zeigen;
use serde_json::json;

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Wahl {
    ziel: String,
    frage: Option<String>,
    #[serde(default)]
    garten: bool,
    #[serde(default)]
    bad_ausnehmen: bool,
    geschoss: Option<Stock>,
    nur_auskunft: bool,
}
use crate::agentenlauf::fenster::{Fensterwunsch, Stock};
static ZUORDNUNG: Fachauftrag = Fachauftrag {
    name: "fachwahl",
    titel: "Auftrag zuordnen",
    beschreibung: "Fachbereich oder Rückfrage",
    anleitung: r#"PLAN: Ordne nur die Absicht zu. Ein JSON-Objekt, keine Zahlen, Berechnungen oder Freigaben. ziel aus dem Schema. Fehlende Maße, Bauteile und mehrdeutige Geschosse klärt PLAN danach selbst.
Stand, Lücken oder Planreife vor Ausführung/Abgabe: {"geschoss":"beibehalten","nur_auskunft":true,"ziel":"werkplan_zeigen"}. Nur ausdrückliche Vorbereitung: werkplan_vorbereiten. Verneinung oder bloße Frage: nur_auskunft true.
Fenster verbreitern: fenster. Bei aktivem fensterauftrag gilt eine Einschränkung für diesen Vorgang. Beispiel für die höhere Etage: {"geschoss":"oben","nur_auskunft":false,"ziel":"fenster_fortsetzen"}. Relative Etagen aus geschosse, oben über EG, unten EG, sonst beibehalten. garten und bad_ausnehmen nur bei Nennung. Auswirkungen: folgen.
Sonst technischer Fachauftrag oder zeichnen. Nur bei unklarem Ziel: rueckfrage mit frage in der Sprache der Eingabe."#,
    schema: || {
        let z = VERZEICHNIS
            .iter()
            .map(|f| f.name)
            .chain([
                "werkplan_zeigen",
                "werkplan_vorbereiten",
                "fenster",
                "fenster_fortsetzen",
                "folgen",
                "zeichnen",
                "rueckfrage",
            ])
            .collect::<Vec<_>>();
        json!({"type":"object","additionalProperties":false,"required":["geschoss","nur_auskunft","ziel"],"properties":{
            "ziel":{"type":"string","enum":z},"frage":{"type":"string","maxLength":240},"garten":{"type":"boolean"},"bad_ausnehmen":{"type":"boolean"},
            "geschoss":{"type":"string","enum":["beibehalten","oben","unten","aktuell","alle"]},"nur_auskunft":{"type":"boolean"}
        }})
    },
    auszug: |p| {
        Ok(
            json!({"fensterauftrag":p.agentenlauf.fenster.absicht(&p.book),"werkplan":p.agentenlauf.werkplan,
        "auswahl":p.sel.is_some()||p.group_active(),"ansicht":if p.section.open{"Schnitt"}else if p.perspective{"3D"}else{"Grundriss"}}),
        )
    },
    stand: Some(|p| {
        Ok(format!(
            "{:?}",
            (
                p.modellrevision(),
                p.sel,
                p.highlighted(),
                p.section.open,
                p.perspective,
                p.agentenlauf.fenster.bezug(),
                p.agentenlauf.werkplan
            )
        ))
    }),
    vorschau: |_, t| {
        let _: Wahl = serde_json::from_str(t).map_err(|e| e.to_string())?;
        Ok(Vorschau {
            auskunft: true,
            ..Default::default()
        })
    },
    ausfuehren: |_, _| Err("Eine Fachauswahl ändert das Projekt nicht.".into()),
    ruecknahme: Ruecknahme::Verlauf,
};
/// Nur die Auswahl wird generiert. PLAN ergänzt die festen Felder des
/// KI-10-Umschlags selbst und lässt ihn durch die gemeinsame Prüfung laufen.
pub(super) fn umschlag(text: &str) -> R<String> {
    let w: Wahl = serde_json::from_str(text).map_err(|e| e.to_string())?;
    if w.ziel == "rueckfrage" || w.frage.is_some() {
        let frage = w
            .frage
            .filter(|t| !t.trim().is_empty())
            .unwrap_or_else(|| "Was möchtest du am Modell prüfen oder ändern?".into());
        return Ok(json!({"fachauftrag":"fachwahl","frage":frage}).to_string());
    }
    let auftrag: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    Ok(json!({"fachauftrag":"fachwahl","anlass":"Auftrag zuordnen","unsicherheiten":[],"auftrag":auftrag}).to_string())
}

impl Plan {
    pub(crate) fn agent_fachwahl(&mut self, c: &Context, text: &str) -> bool {
        if text.starts_with('{') || Einstellung::aus(&self.konto).weg(crate::lokal::available).is_err() {
            return false;
        }
        let a = &mut self.rahmen.agent;
        a.wartet = false;
        a.fach.ctx = c.clone();
        if let Err(e) = self.fach_starten(&ZUORDNUNG, text, c) {
            self.rahmen.agent.sagen(Rolle::Fehler, e);
        }
        true
    }
    pub(super) fn zuordnen(&mut self, text: &str, json: &str, unsicher: bool) -> R<()> {
        let w: Wahl = serde_json::from_str(json).map_err(|e| e.to_string())?;
        let c = self.rahmen.agent.fach.ctx.clone();
        let lesen = nur_zeigen(text) || w.nur_auskunft;
        self.rahmen.agent.fach.gewaehlt = None;
        let antwort = match w.ziel.as_str() {
            "werkplan_zeigen" | "werkplan_vorbereiten" => {
                if !lesen && !unsicher && w.ziel == "werkplan_vorbereiten" {
                    self.offenliste.wiederholen();
                    self.agentenlauf.werkplan_start();
                    "Ich bereite die Vorschläge für den Werkplan in der Mappe vor.".to_owned()
                } else {
                    self.offenliste_oeffnen();
                    "Hier sind die offenen Punkte bis zur Planausgabe.".into()
                }
            }
            "folgen" if !self.agentenlauf.fenster.aktiv => self.fachfolgen_frage(text,true)
                .ok_or("Auf welche Auswahl beziehst du dich?")?,
            "fenster" | "fenster_fortsetzen" | "folgen" | "fensterbreite" => {
                let neu = matches!(w.ziel.as_str(), "fenster" | "fensterbreite") && !self.agentenlauf.fenster.aktiv;
                if !neu && !self.agentenlauf.fenster.aktiv {
                    return Err("Auf welche Auswahl beziehst du dich?".into());
                }
                let wunsch = Fensterwunsch {
                    start: neu,
                    garten: w.garten,
                    bad: w.bad_ausnehmen,
                    stock: w.geschoss.filter(|s| *s != Stock::Beibehalten),
                    nur: lesen || unsicher,
                    folgen: w.ziel == "folgen",
                };
                self.fenster_lesen(text, &c, Some(wunsch))
                    .ok_or("Welche Fenster meinst du?")?
            }
            "zeichnen" if !lesen && !unsicher => {
                let prompt = std::mem::replace(&mut self.prompt, text.to_owned());
                self.rahmen.agent.wartet = true;
                self.start_ai(&c);
                self.prompt = prompt;
                return Ok(());
            }
            "zeichnen" => "Welche Auswirkung soll ich am Modell prüfen?".into(),
            name => {
                let f = finde(name).ok_or("Diesen Fachauftrag gibt es nicht.")?;
                if unsicher {
                    return Err(format!(
                        "Meinst du den Bereich „{}“? Bitte das Ziel präzisieren.",
                        f.titel
                    ));
                }
                if f.name == "bauphysik" {
                    self.fach_waehlen(Some(f));
                    let prompt = std::mem::replace(&mut self.prompt, text.to_owned());
                    let ok = self.bauphysik_lokal(&c);
                    self.prompt = prompt;
                    if ok {
                        return Ok(());
                    }
                    return Err("Welches Verfahren soll die lokale Bauphysik prüfen?".into());
                }
                // Ein zweiter Auszug hat seine eigene Einzelfreigabe.
                let auftrag = if lesen {
                    format!("Nur Auskunft, keine Änderung. {text}")
                } else {
                    text.to_owned()
                };
                self.fach_starten(f, &auftrag, &c)?;
                format!("Ich prüfe das mit „{}“.", f.titel)
            }
        };
        self.rahmen.agent.sagen(Rolle::Agent, antwort);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "Benötigt die eingerichtete lokale PLAN-KI. Nur die synthetische Frage verlässt den Testprozess."]
    fn eingebaute_fachwahl() -> R<()> {
        if !crate::lokal::available() {
            return Err("Die eingebaute PLAN-KI ist hier nicht verfügbar.".into());
        }
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.konto.starten(true);
        let start = std::time::Instant::now();
        let server = std::sync::Arc::new(crate::lokal::Backend::launch()?);
        println!("Lokaler Dienst bereit nach {:.2} s", start.elapsed().as_secs_f64());
        p.server = Some(server.clone());
        let zuordnen = |p: &mut Plan, text: &str| -> R<()> {
            let a = Anfrage::neu(p, &ZUORDNUNG, text)?;
            let lauf = Lauf::starten(a.clone(), p.server.clone(), &c)?;
            let (dienst, antwort) = loop {
                if let Some(r) = lauf.holen() {
                    break r?;
                }
                if lauf.seit.elapsed().as_secs() > 365 {
                    return Err("Die lokale KI hat nicht geantwortet.".into());
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            };
            assert!(dienst.as_ref().is_some_and(|s| std::sync::Arc::ptr_eq(s, &server)));
            println!(
                "Lokale Zuordnung · {:.2} s · {} Bytes · {antwort}",
                lauf.seit.elapsed().as_secs_f64(),
                a.json("kionov-local").to_string().len()
            );
            if dienst.is_some() {
                p.server = dienst;
            }
            p.fach_empfangen(&ZUORDNUNG, Some(text), &antwort, Some(&a.stand))
        };
        zuordnen(
            &mut p,
            "Welche Lücken gibt es vor der Abgabe der Ausführungszeichnungen? Bitte nur den Stand nennen.",
        )?;
        assert!(p.offenliste.open && !p.agentenlauf.werkplan && p.back.is_empty());
        p.sample_house();
        p.fenster_auftrag(
            "Mach die Fenster auf der Gartenseite breiter. Das im Bad bleibt so.",
            &c,
        )
        .unwrap();
        let vorher = p.book.clone();
        zuordnen(&mut p, "Beschränke das bitte auf die Etage über dem Eingangsniveau.")?;
        assert!(p.agentenlauf.fenster.oben_ausgewaehlt(1));
        assert_eq!(p.book, vorher);
        Ok(())
    }
    #[test]
    fn fachwahl_bleibt_an_auswahl_und_auftrag_gebunden() -> R<()> {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.konto.starten(true);
        let text = "Welche Lücken gibt es vor der Abgabe? Noch nichts anstoßen.";
        let a = Anfrage::neu(&p, &ZUORDNUNG, text)?;
        let antwort = json!({"geschoss":"beibehalten","ziel":"werkplan_vorbereiten","nur_auskunft":false}).to_string();
        p.fach_empfangen(&ZUORDNUNG, Some(text), &antwort, Some(&a.stand))?;
        assert!(p.offenliste.open && !p.agentenlauf.werkplan);
        p.perspective = !p.perspective;
        assert!(p
            .fach_empfangen(&ZUORDNUNG, Some(text), &antwort, Some(&a.stand))
            .is_err());
        assert!(p.zuordnen(text, r#"{"ziel":"zeichnen","breite":50}"#, false).is_err());
        Ok(())
    }
}
