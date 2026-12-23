//! KI-10 · Eintrag der Scankandidaten ins Verzeichnis der Fachaufträge.
//! Ausgeführt wird der unveränderte [`Vorgang`].
use super::*;
use crate::agent::fachauftraege::{
    liste, variante, zeile, Fachauftrag, Ruecknahme, Vorschau, LISTE_BYTES,
};
use crate::app::Plan;
use crate::stuetze::Art;
use serde_json::{json, Value};

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "scan_kandidaten",
    titel: "Scan-Kandidaten",
    beschreibung: "Gefundene Stützen, Unterzüge und Leitungen aus dem Laserscan bestätigen und ins Modell übernehmen. Neue Bauteile im Scan erkennt KIONOV.survey.",
    anleitung: "Fachauftrag Scan-Kandidaten. „bestaetigen“ übernimmt einen offenen Kandidaten. Stütze und Unterzug brauchen einen „typ“ aus „daten“, weil der Baustoff nicht messbar ist. Nennt der Auftrag keinen Baustoff oder Typ, frage nach. Leitungen haben keinen Typ. Nenne verdeckte und angenommene Abschnitte unter „unsicherheiten“. Verwerfen und Wiederöffnen macht der Mensch im Scanbereich. Neue Bauteile erkennst du nicht, antworte dann mit „fachmodul“ „scan“.",
    schema,
    auszug,
    vorschau,
    ausfuehren,
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

fn schema() -> Value {
    let (nr, text) = (json!({"type": "integer"}), json!({"type": "string"}));
    variante(
        "vorgang",
        "bestaetigen",
        &["kandidat"],
        json!({"kandidat": nr, "typ": text}),
    )
}

fn stand(s: &Stand) -> String {
    if *s == Stand::Offen {
        return "offen".into();
    }
    if let Stand::Bestaetigt { teil: Some(t) } = s {
        return format!("bestätigt als {}", t.kennung());
    }
    "bestätigt".into()
}

/// Kennung, Maß und Stand je Kandidat, dazu die wählbaren Typen. Punktwolke,
/// Dateinamen und Lage des Scans bleiben auf dem Rechner.
fn auszug(p: &Plan) -> R<Value> {
    let eintraege = p.book.kandidaten.eintraege.values();
    if p.book.kandidaten.is_empty() {
        return Err("Im Projekt sind keine Scan-Kandidaten vorgemerkt. Bauteile im Scan erkennt KIONOV.survey, der Weg dorthin ist „Baustelle → Fachmodule“.".into());
    }
    let kandidaten = eintraege.map(|e| {
        json!({"kandidat": e.id, "befund": beschreibung(&e.kandidat),
            "offen": e.stand == Stand::Offen})
    });
    let typen = |art| {
        stuetze::typen_fuer(art)
            .map(|t| json!({"typ": t.id, "titel": t.titel()}))
            .collect::<Vec<_>>()
    };
    Ok(json!({
        "kandidaten": liste(kandidaten, LISTE_BYTES),
        "typen_stuetze": typen(Art::Stuetze),
        "typen_unterzug": typen(Art::Traeger),
    }))
}

type R<T> = std::result::Result<T, String>;

/// Der Agent bestätigt nur vorhandene Kandidaten.
fn lesen(text: &str) -> R<Vorgang> {
    let v = Vorgang::aus_json(text)?;
    if matches!(v, Vorgang::Bestaetigen { .. }) {
        Ok(v)
    } else {
        Err("Der Agent kann vorhandene Kandidaten nur bestätigen. Verwerfen und Wiederöffnen geht im Scanbereich.".into())
    }
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let (neu, _, teil) = lesen(text)?.anwenden(&p.book)?;
    let mut v = Vorschau::default();
    let alt = &p.book.kandidaten.eintraege;
    let geaendert = neu
        .kandidaten
        .eintraege
        .iter()
        .filter_map(|(id, e)| Some((alt.get(id)?, e)))
        .filter(|(a, e)| a.stand != e.stand);
    for (a, e) in geaendert {
        v.betroffen.push(e.kennung());
        v.aenderungen.push(zeile(
            e.text(),
            Some(stand(&a.stand)),
            Some(stand(&e.stand)),
        ));
        if matches!(e.stand, Stand::Bestaetigt { .. }) {
            unsicherheiten(e, teil.is_some(), &mut v.unsicher);
        }
    }
    if let Some(t) = teil {
        let quer = match t {
            Teil::Stuetze(id) => neu.tragwerk.stuetzen.get(&id).map(|s| s.querschnitt.text()),
            Teil::Traeger(id) => neu.tragwerk.traeger.get(&id).map(|s| s.querschnitt.text()),
        };
        v.betroffen.push(t.kennung());
        v.aenderungen
            .push(zeile(format!("{} im Modell", t.kennung()), None, quer));
    }
    Ok(v)
}

fn unsicherheiten(e: &Eintrag, bauteil: bool, out: &mut Vec<String>) {
    let k = &e.kandidat;
    if k.angenommen() > 0. {
        out.push(format!(
            "{}: {} sind verdeckt und angenommen.",
            e.kennung(),
            meter(k.angenommen())
        ));
    }
    if !k.alternativen.is_empty() {
        let namen: Vec<&str> = k.alternativen.iter().map(|k| k.name()).collect();
        out.push(format!("Der Befund passt auch zu: {}.", namen.join(", ")));
    }
    if bauteil {
        out.push("Der Baustoff ist nicht gemessen. Er folgt aus dem gewählten Typ.".into());
    }
}

fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    lesen(text)?.ausfuehren(p)
}
