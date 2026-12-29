//! KOD-04 · Auskunft für den Agenten über den zuletzt gerechneten Vergleich.
//! Gerechnet wird im Bereich „Stände vergleichen“. Hier ändert sich nichts.
use super::*;
use crate::agent::fachauftraege::{liste, variante, zeile, Fachauftrag, Ruecknahme, Vorschau, LISTE_BYTES};
use crate::app::Plan;
use serde::Deserialize;
use serde_json::json;

const OHNE: &str = "Zuerst unter „Stände vergleichen“ zwei Stände wählen und vergleichen.";
/// So viele Befunde nennt eine Auskunft einzeln.
const ZEILEN: usize = 40;

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "modellvergleich",
    titel: "Stände vergleichen",
    beschreibung: "Den zuletzt gerechneten Vergleich zweier Projektstände oder Fachmodelle auswerten. Ändert nichts.",
    anleitung: "Fachauftrag Modellvergleich. Nur Auskunft zum gerechneten Vergleich in „daten“. „befunde“ listet die Unterschiede, „art“ schränkt sie ein. „ersetzt“ heißt gleicher Name, aber anderes Bauteil. Geometrie, Typ und Eigenschaften nicht vermischen. Ist „veraltet“ true, weise darauf hin.",
    schema,
    auszug,
    vorschau,
    ausfuehren,
    stand: Some(stand),
    ruecknahme: Ruecknahme::Verlauf,
};

#[derive(Deserialize)]
#[serde(tag = "auskunft", rename_all = "snake_case", deny_unknown_fields)]
enum Eingabe {
    Befunde {
        #[serde(default)]
        art: Option<String>,
    },
}

const fn kennung(a: Art) -> &'static str {
    match a {
        Art::Ersetzt => "ersetzt",
        Art::Entfallen => "entfallen",
        Art::Neu => "neu",
        Art::Geaendert => "geaendert",
        Art::Projektdaten => "projektdaten",
    }
}
fn schema() -> serde_json::Value {
    let arten: Vec<&str> = Art::ALLE.into_iter().map(kennung).collect();
    json!({"anyOf": [
        variante("auskunft", "befunde", &[], json!({"art": {"type": "string", "enum": arten}})),
    ]})
}
fn ergebnis(p: &Plan) -> R<&Ergebnis> {
    p.staende.ergebnis.as_ref().ok_or_else(|| OHNE.to_owned())
}
fn veraltet(p: &Plan) -> bool {
    p.staende.revision != Some(p.modellrevision())
}

/// Dateinamen und GlobalIds bleiben auf dem Rechner.
fn auszug(p: &Plan) -> R<serde_json::Value> {
    let e = ergebnis(p)?;
    let befunde = e.befunde.iter().map(|b| {
        json!({"art": kennung(b.art), "name": b.name, "bauteil": b.bauteil, "geschoss": b.geschoss,
            "geometrie": b.geometrie, "typ": b.typ, "eigenschaften": b.eigenschaften})
    });
    Ok(json!({"uebersicht": e.text(), "veraltet": veraltet(p), "befunde": liste(befunde, LISTE_BYTES)}))
}
/// Ein neuer Vergleich macht eine offene Antwort des Agenten ungültig.
fn stand(p: &Plan) -> R<String> {
    let Some(e) = &p.staende.ergebnis else {
        return Ok(String::new());
    };
    let mut teile = vec![e.text()];
    teile.extend(e.titel.iter().cloned());
    teile.extend(e.befunde.iter().map(|b| format!("{} {} {:?}", b.name, b.kurz(), b.guid)));
    crate::folgen::checksum(&teile)
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let Eingabe::Befunde { art } =
        serde_json::from_str(text).map_err(|e| format!("Vergleichsauftrag unlesbar: {e}"))?;
    let art = match art {
        None => None,
        Some(a) => {
            let gefunden = Art::ALLE.into_iter().find(|x| kennung(*x) == a);
            Some(gefunden.ok_or("Diese Befundart gibt es nicht.")?)
        }
    };
    let e = ergebnis(p)?;
    let mut v = Vorschau { auskunft: true, ..Default::default() };
    v.aenderungen.push(zeile("Übersicht", None, Some(e.text())));
    let treffer: Vec<&Befund> = e.befunde.iter().filter(|b| art.is_none_or(|a| a == b.art)).collect();
    for b in treffer.iter().take(ZEILEN) {
        let mut text = b.kurz();
        for t in b.geometrie.iter().chain(&b.typ).chain(&b.eigenschaften) {
            text = format!("{text} · {t}");
        }
        v.betroffen.push(b.name.clone());
        v.aenderungen.push(zeile(b.name.clone(), None, Some(text)));
    }
    if treffer.len() > ZEILEN {
        v.unsicher.push(format!("{} weitere Befunde stehen unter „Stände vergleichen“.", treffer.len() - ZEILEN));
    }
    if veraltet(p) {
        v.unsicher.push("Der Plan hat sich seit diesem Vergleich geändert.".into());
    }
    Ok(v)
}
fn ausfuehren(_: &mut Plan, _: &str) -> R<String> {
    Err("Der Vergleich ist eine Auskunft. Es gibt nichts zu übernehmen.".into())
}
