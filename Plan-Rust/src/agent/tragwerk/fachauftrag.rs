//! STR-17 · Eintrag der Tragwerksangaben ins Verzeichnis der Fachaufträge.
//! Eine Zeile der Vorschau ist genau ein Vorschlag. So lassen sich Vorschläge
//! einzeln oder gesammelt übernehmen.
use super::{
    eingabe::{self, Teil, Vorschlag, Wert, ANGABEN, MAX_VORSCHLAEGE},
    speicher::{anwenden, herkunft, Folge, Schritt},
    R,
};
use crate::{
    agent::fachauftraege::{
        liste, rund, variante, zeile, Fachauftrag, Ruecknahme, Sammlung, Vorschau, LISTE_BYTES,
    },
    app::Plan,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

/// So viele Übernahmen lassen sich höchstens zurückverfolgen.
const MAX_SCHRITTE: usize = 50;

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "tragwerksangaben",
    titel: "Tragwerksangaben",
    beschreibung: "Eingaben für das Tragwerk vorbereiten: Tragfunktion ungeklärter Bauteile, Material, Nutzungskategorie, Auflast, Lagerung und offene Fragen. Gerechnet und freigegeben wird dabei nichts.",
    anleitung: "Fachauftrag Tragwerksangaben. Du schlägst nur Eingaben vor, das ist keine Statik. Nenne nie Ausnutzung, Nachweis, Schnittgröße, Verformung oder Freigabe, auch nicht in Sätzen. Jeder Vorschlag hat eine „angabe“ mit „wert“ für ein oder mehrere „bauteile“, dort stehen die Kennungen aus „bauteil“.\ntragfunktion: „tragend“ oder „nicht tragend“, vor allem für Bauteile mit „ungeklaert“.\nmaterial: C12/15, C16/20, C20/25, C25/30, C30/37, C35/45, C40/50, C45/55, C50/60, S235, S275, S355, S460, C16, C24, C30, GL24h, GL28h, GL30h, Brettsperrholz oder Mauerwerk.\nnutzungskategorie nach EN 1991-1-1: A bis H, T1 bis T3 oder Z, auch mit Unterteilung wie A2, nur für Decken, Platten und Dächer.\nauflast: Zahl, ständig, zusätzlich zum Eigengewicht, immer mit „einheit“ kN/m², nur für Decken, Platten und Dächer.\nlagerung: gelenkig oder eingespannt für Wände, Stützen und Träger, flaechig nur für die unterste Platte.\noffene_frage: ein kurzer Fragesatz, wenn etwas geklärt werden muss.\nAußer bei auflast ist „einheit“ null. „begruendung“ ist ein Satz. „quelle“ nur angeben, wenn Titel und Stand im Auftrag stehen. Sonst null, der Vorschlag gilt dann als Annahme. Je Bauteil und Angabe höchstens ein Vorschlag, gleiche Werte zusammenfassen.",
    schema,
    auszug,
    vorschau,
    ausfuehren,
    stand: Some(stand),
    ruecknahme: Ruecknahme::Eigen(zuruecknehmen),
};

pub(in crate::agent) static SAMMLUNG: Sammlung = Sammlung {
    fach: "tragwerksangaben",
    antwort: eingabe::antwort,
    auswahl,
};

fn schema() -> Value {
    let text = json!({"type": "string"});
    let quelle = json!({"type": "object", "additionalProperties": false,
        "required": ["titel", "stand"], "properties": {"titel": text, "stand": text}});
    let vorschlag = json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["bauteile", "angabe", "wert", "einheit", "begruendung", "quelle"],
        "properties": {
            "bauteile": {"type": "array", "items": text},
            "angabe": {"type": "string", "enum": ANGABEN},
            "wert": {"type": ["string", "number"]},
            "einheit": {"type": ["string", "null"]},
            "begruendung": text,
            "quelle": {"anyOf": [quelle, {"type": "null"}]},
        }
    });
    json!({"anyOf": [variante("vorgang", "vorschlagen", &["vorschlaege"],
        json!({"vorschlaege": {"type": "array", "maxItems": MAX_VORSCHLAEGE, "items": vorschlag}}))]})
}

/// Bauteile mit Lage und Maßen. Quellen und Begründungen bleiben auf dem
/// Rechner. Das aktive Geschoss und ungeklärte Bauteile stehen vorne.
fn auszug(p: &Plan) -> R<Value> {
    let mut da = eingabe::teile(&p.doc, &p.book);
    if da.is_empty() {
        return Err("Im Projekt gibt es noch keine Bauteile für das Tragwerk.".into());
    }
    let auswahl = p
        .sel
        .filter(|_| p.focus_selection)
        .map(|id| crate::tragangaben::wand(&p.book, id))
        .filter(|k| da.iter().any(|t| t.key == *k));
    if let Some(k) = auswahl {
        da.retain(|t| t.key == k);
    }
    let aktiv = p.book.level_name(p.book.index());
    da.sort_by_key(|t| (t.geschoss != aktiv, p.book.tragangaben.zu(&t.key).is_some()));
    let bauteile = da.iter().map(|t| {
        let mut v = json!({
            "bauteil": t.key,
            "name": t.titel,
            "geschoss": t.geschoss,
            "tragfunktion": match p.book.tragangaben.zu(&t.key) {
                Some(a) if a.tragend => "tragend",
                Some(_) => "nicht tragend",
                None => "ungeklaert",
            },
        });
        if let Some([laenge, dicke, hoehe]) = t.wand {
            v["laenge"] = json!(rund(laenge));
            v["dicke"] = json!(rund(dicke));
            v["hoehe"] = json!(rund(hoehe));
        }
        if t.geplant {
            v["tragend_geplant"] = json!(true);
        }
        let schon: Vec<_> = p
            .tragwerksagent
            .vorschlaege
            .liste
            .iter()
            .filter(|e| e.bauteil == t.key)
            .map(|e| e.wert.name())
            .collect();
        if !schon.is_empty() {
            v["schon_eingetragen"] = json!(schon);
        }
        v
    });
    Ok(json!({"laengen": "m", "bauteile": liste(bauteile, LISTE_BYTES)}))
}

/// Übernommene Vorschläge liegen außerhalb des Projekts. Ändern sie sich,
/// gilt eine offene Vorschau nicht mehr.
fn stand(p: &Plan) -> R<String> {
    let v = serde_json::to_vec(&p.tragwerksagent.vorschlaege).map_err(|e| e.to_string())?;
    Ok(Sha256::digest(&v)
        .iter()
        .take(8)
        .map(|b| format!("{b:02x}"))
        .collect())
}

/// Fachteil mit den gewählten Vorschlägen.
fn auswahl(text: &str, gewaehlt: &[bool]) -> R<String> {
    let mut v: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let alle = v["vorschlaege"]
        .as_array_mut()
        .filter(|a| a.len() == gewaehlt.len())
        .ok_or("Die Auswahl passt nicht zum Vorschlag.")?;
    let mut nimm = gewaehlt.iter();
    alle.retain(|_| nimm.next().copied().unwrap_or(false));
    if alle.is_empty() {
        return Err("Bitte mindestens einen Vorschlag auswählen.".into());
    }
    Ok(v.to_string())
}

fn pruefen(p: &Plan, text: &str) -> R<(Vec<Teil>, Vec<Vorschlag>, Folge)> {
    let da = eingabe::teile(&p.doc, &p.book);
    let liste = eingabe::lesen(&da, text)?;
    let folge = anwenden(&p.doc, &p.book, &p.tragwerksagent.vorschlaege, &da, &liste)?;
    Ok((da, liste, folge))
}

/// Bisherige Angabe eines Bauteils, belegt vor angenommen.
fn bisher(p: &Plan, da: &[Teil], t: &Teil, w: &Wert) -> Option<String> {
    if let (Wert::Tragfunktion(_), Some(a)) = (w, p.book.tragangaben.zu(&t.key)) {
        let wert = Wert::Tragfunktion(a.tragend).text();
        return Some(format!("{wert} · Quelle: {}, {}", a.quelle, a.stand));
    }
    let e = p.tragwerksagent.vorschlaege.zu(&t.key, w)?;
    let alt = if e.gilt(da) {
        ""
    } else {
        ", zu einem früheren Stand des Bauteils"
    };
    Some(format!("{} · {}{alt}", e.wert.text(), e.herkunft()))
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let (da, vorschlaege, folge) = pruefen(p, text)?;
    let mut v = Vorschau::default();
    let mut belege: Vec<String> = Vec::new();
    for x in &vorschlaege {
        let mut alt: Vec<String> = Vec::new();
        for t in &x.teile {
            let name = format!("{} ({})", t.titel, t.geschoss);
            if !v.betroffen.contains(&name) {
                v.betroffen.push(name);
            }
            if let Some(b) = bisher(p, &da, t, &x.wert).filter(|b| !alt.contains(b)) {
                alt.push(b);
            }
        }
        let titel: Vec<_> = x.teile.iter().map(|t| t.titel.as_str()).collect();
        v.aenderungen.push(zeile(
            format!("{} · {}", x.wert.name(), titel.join(", ")),
            (!alt.is_empty()).then(|| alt.join("; ")),
            Some(format!(
                "{} · {} · {}",
                x.wert.text(),
                herkunft(x.quelle.as_ref()),
                x.begruendung
            )),
        ));
        if let Some(q) = x.quelle.as_ref().map(|q| q.text()) {
            if !belege.contains(&q) {
                belege.push(q);
            }
        }
    }
    v.unsicher.extend(belege.iter().map(|q| {
        format!("Quelle „{q}“ nennt der KI-Agent. Bitte vor der Übernahme am Original prüfen.")
    }));
    let annahmen = vorschlaege.iter().filter(|x| x.quelle.is_none()).count();
    if annahmen > 0 {
        v.unsicher.push(format!(
            "Ohne Quelle und damit Annahme: {annahmen} von {} Vorschlägen.",
            vorschlaege.len()
        ));
    }
    if folge.sitzung > 0 {
        v.unsicher.push(format!(
            "Noch nicht im Projekt gespeichert, nur bis zum Schließen verfügbar: {} Eingaben für das Tragwerk.",
            folge.sitzung
        ));
    }
    if folge.veraltet > 0 {
        v.unsicher.push(format!(
            "Frühere Eingaben zu geänderten oder entfernten Bauteilen entfallen: {}.",
            folge.veraltet
        ));
    }
    Ok(v)
}

fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    let (_, _, folge) = pruefen(p, text)?;
    let projekt = folge.tragangaben != p.book.tragangaben;
    if projekt {
        let mut buch = p.book.clone();
        buch.tragangaben = folge.tragangaben;
        p.try_commit_all(p.doc.clone(), buch, false)?;
    }
    let revision = p.revision.current();
    let agent = &mut p.tragwerksagent;
    let vorher = std::mem::replace(&mut agent.vorschlaege, folge.vorschlaege);
    agent.schritte.push(Schritt {
        vorher,
        nachher: agent.vorschlaege.clone(),
        revision,
        projekt,
    });
    if agent.schritte.len() > MAX_SCHRITTE {
        agent.schritte.remove(0);
    }
    Ok(format!(
        "Übernommen. Belegte Tragangaben im Projekt: {}. Weitere Eingaben für das Tragwerk: {}. Gerechnet oder freigegeben wurde nichts.",
        folge.belegt, folge.sitzung
    ))
}

/// Stellt den Stand vor der Übernahme her, im Projekt und bei den Eingaben.
fn zuruecknehmen(p: &mut Plan) -> R<()> {
    let revision = p.revision.current();
    let agent = &p.tragwerksagent;
    let (vorher, projekt) = agent
        .schritte
        .iter()
        .rev()
        .find(|s| s.revision == revision && s.nachher == agent.vorschlaege)
        .map(|s| (s.vorher.clone(), s.projekt))
        .ok_or("Dieser Schritt lässt sich hier nicht mehr zurücknehmen.")?;
    if projekt {
        p.history(false);
        if p.revision.current() == revision {
            return Err("Der Schritt ließ sich nicht zurücknehmen.".into());
        }
    }
    p.tragwerksagent.vorschlaege = vorher;
    Ok(())
}
