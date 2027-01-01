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
    #[serde(alias = "art")]
    ziel: String,
    fach: Option<String>,
    frage: Option<String>,
    #[serde(default)]
    garten: bool,
    #[serde(default)]
    bad_ausnehmen: bool,
    geschoss: Option<Stock>,
    nur_auskunft: bool,
    raum: Option<String>,
    lage: Option<super::folge::Lage>,
    name: Option<String>,
    #[serde(default)]
    boden: bool,
    #[serde(default)]
    plaene: bool,
}
use crate::agentenlauf::fenster::{Fensterwunsch, Stock};
static ZUORDNUNG: Fachauftrag = Fachauftrag {
    name: "fachwahl",
    titel: "Auftrag zuordnen",
    beschreibung: "Fachbereich oder Rückfrage",
    anleitung: r#"PLAN. Ordne die Absicht zu, ohne selbst zu rechnen oder etwas zu bestätigen. Zuerst art wählen. PLAN löst alle Objektkennungen, Maße und fehlenden Auswahlen danach selbst auf. Verneinung oder bloße Frage ergibt nur_auskunft true.
Raum umnutzen, umbenennen oder Bodenaufbau wählen ergibt raumfolge, auch zusammen mit Plänen. Kopiere alten Raumnamen in raum, neuen in name (sonst leer), lage links/rechts/offen. Boden gewünscht ergibt boden true, auch bei unbekannter Auswahl. Pläne mitführen ergibt plaene true. Beispiel „Aus dem Atelier rechts wird eine Werkstatt mit meinem gewählten Boden. Zeichnungen aktualisieren.“ ergibt {"art":"raumfolge","boden":true,"geschoss":"aktuell","lage":"rechts","name":"Werkstatt","nur_auskunft":false,"plaene":true,"raum":"Atelier"}.
Verlegeabstand einer Fußbodenheizung ändern und Plan nachführen ergibt {"art":"heizabstand","geschoss":"aktuell","nur_auskunft":false,"plaene":true}. Ohne Planwunsch plaene false.
Auswirkungen der aktiven Vorschlagsgruppe oder des Fensterauftrags, auch Kosten oder Technik, ergeben {"art":"folgen","geschoss":"beibehalten","nur_auskunft":true}.
Stand oder Lücken vor Planausgabe ergeben {"art":"werkplan_zeigen","geschoss":"beibehalten","nur_auskunft":true}. Nur ausdrückliche Vorbereitung ergibt werkplan_vorbereiten.
Fenster verbreitern ergibt fenster. Bei aktivem fensterauftrag gilt eine Einschränkung für diesen Vorgang. Höhere Etage ergibt {"art":"fenster_fortsetzen","geschoss":"oben","nur_auskunft":false}. Oben über EG, unten EG, sonst beibehalten. garten und bad_ausnehmen nur bei Nennung.
Übrige einzelne Fachaufträge ergeben einzelauftrag mit fach aus dem Verzeichnis, freies Zeichnen ergibt zeichnen. Nur bei unklarer Absicht rueckfrage in der Sprache der Eingabe."#,
    schema: || {
        // Das lokale Modell bindet die Felder in der Reihenfolge des
        // Schemas. Erst die Art bestimmen, dann die Felder dieser Art.
        let faecher = VERZEICHNIS.iter().map(|f| f.name).collect::<Vec<_>>();
        let wahr = json!({"type":"boolean"});
        let stock = json!({"type":"string","enum":["beibehalten","oben","unten","aktuell","alle"]});
        let text = json!({"type":"string","maxLength":48});
        json!({"anyOf":[
        {"type":"object","additionalProperties":false,"required":["art","boden","geschoss","lage","name","nur_auskunft","plaene","raum"],"properties":{
            "art":{"type":"string","enum":["raumfolge"]},"boden":wahr,"geschoss":stock,"lage":{"type":"string","enum":["links","rechts","offen"]},"name":text,"nur_auskunft":wahr,"plaene":wahr,"raum":text}},
        {"type":"object","additionalProperties":false,"required":["art","geschoss","nur_auskunft","plaene"],"properties":{
            "art":{"type":"string","enum":["heizabstand"]},"geschoss":stock,"nur_auskunft":wahr,"plaene":wahr}},
        {"type":"object","additionalProperties":false,"required":["art","geschoss","nur_auskunft"],"properties":{
            "art":{"type":"string","enum":["werkplan_zeigen","werkplan_vorbereiten","fenster","fenster_fortsetzen","folgen","zeichnen"]},
            "geschoss":stock,"nur_auskunft":wahr,"garten":wahr,"bad_ausnehmen":wahr}},
        {"type":"object","additionalProperties":false,"required":["art","fach","nur_auskunft"],"properties":{
            "art":{"type":"string","enum":["einzelauftrag"]},"fach":{"type":"string","enum":faecher},"nur_auskunft":wahr}},
        {"type":"object","additionalProperties":false,"required":["art","frage","nur_auskunft"],"properties":{
            "art":{"type":"string","enum":["rueckfrage"]},"frage":{"type":"string","maxLength":240},"nur_auskunft":wahr}}
        ]})
    },
    auszug: |p| {
        Ok(
            json!({"vorschlagsgruppe":p.rahmen.agent.fach.hat_karten(),"fensterauftrag":p.agentenlauf.fenster.absicht(&p.book),"werkplan":p.agentenlauf.werkplan,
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
                p.agentenlauf.werkplan,
                p.ausbau.bereich.as_deref(),
                p.rahmen.agent.fach.zaehler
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
    if w.ziel == "rueckfrage" || w.frage.as_ref().is_some_and(|s| !s.trim().is_empty()) {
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
            "raumfolge" | "heizabstand" if lesen || unsicher => {
                "Welche Änderung soll ich nur als Auswirkung prüfen?".into()
            }
            "raumfolge" | "heizabstand" if !matches!(w.geschoss, None | Some(Stock::Beibehalten | Stock::Aktuell)) => {
                "Bitte das gemeinte Geschoss öffnen und den Auftrag dort prüfen.".into()
            }
            "raumfolge" => self.raumfolge_beginnen(
                text,
                w.raum.unwrap_or_default(),
                w.lage.unwrap_or_default(),
                w.name.unwrap_or_default(),
                w.boden,
                w.plaene,
            )?,
            "heizabstand" => self.heizfolge(text, w.plaene)?,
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
            "folgen" if !self.agentenlauf.fenster.aktiv => self
                .fachfolgen_frage(text, true)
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
                let name = if name == "einzelauftrag" {
                    w.fach.as_deref().ok_or("Welcher Fachbereich ist gemeint?")?
                } else {
                    name
                };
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
