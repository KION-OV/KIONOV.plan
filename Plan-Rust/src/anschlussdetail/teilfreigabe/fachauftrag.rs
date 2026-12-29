//! DET-06 · Detailserie im Verzeichnis der Fachaufträge.
//!
//! Der Agent bereitet Gruppen für mehrere Fenster vor oder korrigiert einen
//! Vorschlag, über dieselbe Operation wie von Hand. Das Projekt bleibt dabei
//! unverändert. Freigeben kann er nicht, das macht eine Person unter
//! „Fensterdetails“.
use super::{
    gespeichert, lagen, vorbereiten, voll, Eingabevorschlag, Entscheid, Gruppe, Korrektur, Vorschlag, ANSCHLAG,
    EINRUECKUNG, FUGE, GLAS, NEIGUNG, QUELLE_ZEICHEN, RAHMENTIEFE, UEBERSTAND,
};
use crate::{
    agent::fachauftraege::{bauteile, liste, variante, zeile, Fachauftrag, Ruecknahme, Vorschau, LISTE_BYTES},
    anschlussdetail::{
        fachauftrag::{abdichtung_schema, mische, objekt, quellen_pruefen},
        kurzhash, Grundlage, R,
    },
    app::Plan,
    detail::Draft,
    detailauftrag::Durch,
    kern::Kind,
};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};

/// Mehr Fenster passen nicht in eine lesbare Vorschau.
const FENSTER: usize = 60;

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "detailserie",
    titel: "Detailserie für Fenster",
    beschreibung: "Lage, Dämmanschluss, Abdichtung und Fensterbank für mehrere Fenster vorschlagen oder korrigieren. Freigegeben wird jede Gruppe danach von einer Person unter „Fensterdetails“.",
    anleitung: "Fachauftrag Detailserie. „fenster“ sind die Nummern der Fenster. Alle Maße in Millimetern, die Neigung in Grad. Nenne nur, was sich ändert. Alles andere bleibt stehen.\nEine Serie besteht aus Gruppen: „lage“ mit „einrueckung“ ab Außenfläche der Wand, „rahmentiefe“, „fuge“ und „glas“. „daemmanschluss“ mit „ueberdaemmung“ des Rahmens ab Stockkante, „fugendaemmung“ und „vorwand“. „abdichtung“ mit Bändern innen und außen je Anschluss und den übrigen Angaben. „fensterbank“ mit „ueberstand“ und „neigung“. Der Dämmanschluss hängt an der Lage, die Abdichtung an Lage und Dämmanschluss. Passen Maße deshalb nicht mehr zusammen, nenne auch die abhängige Gruppe.\n„quellen“ nennt je Gruppe, worauf sich der Vorschlag stützt. Steht im Auftrag keine Quelle, lass sie weg und nenne das unter „unsicherheiten“. Maße, Produkte und Quellen müssen im Auftrag stehen, sonst frage nach. Trage nie übliche Werte aus dem Gedächtnis ein. Du bereitest nur vor. Übernehmen und zurückweisen kann nur eine Person.",
    schema,
    auszug,
    vorschau,
    ausfuehren,
    stand: Some(stand),
    ruecknahme: Ruecknahme::Eigen(zurueck),
};

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Lagemasse {
    einrueckung: Option<f32>,
    rahmentiefe: Option<f32>,
    fuge: Option<f32>,
    glas: Option<f32>,
}
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Daemmung {
    ueberdaemmung: Option<f32>,
    fugendaemmung: Option<Value>,
    vorwand: Option<Value>,
}
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Bank {
    ueberstand: Option<f32>,
    neigung: Option<f32>,
}
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "snake_case", tag = "vorgang", deny_unknown_fields)]
enum Auftrag {
    Vorschlagen {
        fenster: Vec<u32>,
        #[serde(default)]
        lage: Option<Lagemasse>,
        #[serde(default)]
        daemmanschluss: Option<Daemmung>,
        #[serde(default)]
        abdichtung: Option<Map<String, Value>>,
        #[serde(default)]
        fensterbank: Option<Bank>,
        #[serde(default)]
        quellen: Option<BTreeMap<Gruppe, Option<String>>>,
    },
}
/// Gelesener Auftrag: Werte je Fenster und Quellen je Gruppe.
struct Gelesen {
    korrekturen: Vec<Korrektur>,
    quellen: BTreeMap<Gruppe, String>,
}
fn lesen(p: &Plan, text: &str) -> R<Gelesen> {
    let auftrag = serde_json::from_str(text).map_err(|e| format!("Auftrag zur Detailserie unlesbar: {e}"))?;
    let Auftrag::Vorschlagen { fenster, lage, daemmanschluss, abdichtung, fensterbank, quellen } = auftrag;
    let fenster: BTreeSet<u32> = fenster.into_iter().collect();
    if fenster.is_empty() {
        return Err("Der Auftrag nennt kein Fenster.".into());
    }
    if fenster.len() > FENSTER {
        return Err(format!("Höchstens {FENSTER} Fenster in einem Auftrag."));
    }
    let (l, d, b) =
        (lage.unwrap_or_default(), daemmanschluss.unwrap_or_default(), fensterbank.unwrap_or_default());
    let masse: BTreeMap<usize, f32> = [
        (EINRUECKUNG, l.einrueckung),
        (RAHMENTIEFE, l.rahmentiefe),
        (FUGE, l.fuge),
        (GLAS, l.glas),
        (ANSCHLAG, d.ueberdaemmung),
        (UEBERSTAND, b.ueberstand),
        (NEIGUNG, b.neigung),
    ]
    .into_iter()
    .filter_map(|(k, v)| Some((k, v?)))
    .collect();

    let mut angabe = abdichtung.unwrap_or_default();
    if angabe.contains_key("fugendaemmung") || angabe.contains_key("vorwand") {
        return Err("Dämmung der Fuge und Vorwandmontage gehören zum Dämmanschluss.".into());
    }
    let anforderungen = angabe.get("anforderungen").and_then(Value::as_object);
    if anforderungen.is_some_and(|o| o.values().any(|v| v.get("nachweis").is_some())) {
        return Err("Nachweise trägt eine Fachperson am einzelnen Anschluss ein.".into());
    }
    for (k, v) in [("fugendaemmung", d.fugendaemmung), ("vorwand", d.vorwand)] {
        if let Some(v) = v {
            angabe.insert(k.into(), v);
        }
    }
    if masse.is_empty() && angabe.is_empty() {
        return Err("Der Auftrag nennt keine Angabe.".into());
    }
    quellen_pruefen(&angabe, &mut Vec::new())?;

    let quellen: BTreeMap<Gruppe, String> = quellen
        .unwrap_or_default()
        .into_iter()
        .filter_map(|(g, q)| Some((g, q?.trim().to_owned())))
        .filter(|(_, q)| voll(q))
        .collect();
    if let Some((g, _)) = quellen.iter().find(|(_, q)| q.chars().count() > QUELLE_ZEICHEN) {
        return Err(format!("„{}“: Die Quelle ist länger als {QUELLE_ZEICHEN} Zeichen.", g.titel()));
    }

    let mut korrekturen = Vec::new();
    for teil in fenster {
        let eingabe = if angabe.is_empty() {
            None
        } else {
            let bisher = p.serienvorschlag(teil).and_then(|v| v.eingabe).map(|e| e.neu.clone());
            let bisher = bisher.unwrap_or_else(|| gespeichert(&p.book, teil));
            let mut v = serde_json::to_value(bisher).map_err(|e| e.to_string())?;
            mische(&mut v, &angabe);
            Some(serde_json::from_value(v).map_err(|e| format!("Angaben zum Anschluss unlesbar: {e}"))?)
        };
        korrekturen.push(Korrektur { teil, masse: masse.clone(), eingabe });
    }
    Ok(Gelesen { korrekturen, quellen })
}

fn schema() -> Value {
    let (zahl, text) = (json!({"type": "number"}), json!({"type": "string"}));
    let mut angaben = abdichtung_schema();
    let mut nimm = |k: &str| {
        let felder = angaben["properties"].as_object_mut();
        felder.and_then(|o| o.remove(k)).unwrap_or_default()
    };
    let (fugendaemmung, vorwand, mut anforderungen) = (nimm("fugendaemmung"), nimm("vorwand"), nimm("anforderungen"));
    if let Some(o) = anforderungen["properties"].as_object_mut() {
        for v in o.values_mut() {
            if let Some(felder) = v["properties"].as_object_mut() {
                felder.remove("nachweis");
            }
        }
    }
    angaben["properties"]["anforderungen"] = anforderungen;
    json!({"anyOf": [variante("vorgang", "vorschlagen", &["fenster"], json!({
        "fenster": {"type": "array", "items": {"type": "integer"}},
        "lage": objekt(json!({"einrueckung": zahl, "rahmentiefe": zahl, "fuge": zahl, "glas": zahl})),
        "daemmanschluss": objekt(json!({
            "ueberdaemmung": zahl, "fugendaemmung": fugendaemmung, "vorwand": vorwand,
        })),
        "abdichtung": angaben,
        "fensterbank": objekt(json!({"ueberstand": zahl, "neigung": zahl})),
        "quellen": objekt(json!({
            "lage": text, "daemmanschluss": text, "abdichtung": text, "fensterbank": text,
        })),
    }))]})
}

/// Fenster des Geschosses mit wirksamen Maßen. Quellen, Nachweise und Namen
/// bleiben auf dem Rechner.
fn auszug(p: &Plan) -> R<Value> {
    let mut fenster = Vec::new();
    for i in bauteile(p, |i| i.kind == Kind::Window) {
        let Ok(g) = Grundlage::neu(&p.doc, &p.book, i.id) else { continue };
        let (e, s) = (&g.daten.einbau, &g.spec);
        let schichten: Vec<Value> =
            g.daten.schichten.iter().map(|l| json!({"name": l.name, "von": l.von, "bis": l.bis})).collect();
        let mut eintrag = json!({
            "nr": i.id,
            "wand": schichten,
            "lage": {"einrueckung": e.einbautiefe.mm, "rahmentiefe": e.rahmentiefe.mm, "fuge": e.fuge_seitlich.mm,
                "glas": s.glass},
            "daemmanschluss": {"ueberdaemmung": e.anschlag_seitlich.mm},
            "fensterbank": {"ueberstand": s.projection, "neigung": s.slope},
        });
        if let Some(v) = p.serienvorschlag(i.id) {
            let gruppen: Vec<&str> =
                Gruppe::ALLE.iter().filter(|g| v.geaendert(**g)).map(|g| g.titel()).collect();
            eintrag["offener_vorschlag"] = json!(gruppen);
        }
        fenster.push(eintrag);
    }
    if fenster.is_empty() {
        return Err("Auf diesem Geschoss gibt es kein Fenster in einer Außenwand.".into());
    }
    Ok(json!({"fenster": liste(fenster, LISTE_BYTES)}))
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let Gelesen { korrekturen, quellen } = lesen(p, text)?;
    let mut fertig: Vec<(Draft, Option<Eingabevorschlag>)> = Vec::new();
    let mut neu = false;
    for k in &korrekturen {
        let bisher = p.serienvorschlag(k.teil);
        let (d, e) = vorbereiten(&p.doc, &p.book, bisher, k, Durch::Agent)?;
        let alt = bisher.map(|v| (v.draft.spec.clone(), v.eingabe.cloned()));
        let alt = alt.unwrap_or_else(|| (d.was.clone(), None));
        neu |= alt != (d.spec.clone(), e.clone());
        fertig.push((d, e));
    }
    if !neu {
        return Err("Der Auftrag ändert nichts am Vorschlag.".into());
    }
    let serie: Vec<Vorschlag> =
        fertig.iter().map(|(d, e)| Vorschlag { draft: d, eingabe: e.as_ref() }).collect();
    let mut v = Vorschau::default();
    for x in &serie {
        v.betroffen.push(format!("Fenster F-{:02}", x.id()));
        for g in Gruppe::ALLE {
            for [name, alt, neu] in x.zeilen(g, &p.book) {
                v.aenderungen.push(zeile(format!("F-{:02} · {} · {name}", x.id(), g.titel()), Some(alt), Some(neu)));
            }
        }
    }
    v.unsicher.push("Das Projekt bleibt unverändert. Eine Person prüft die Gruppen unter „Fensterdetails“ und gibt sie frei.".into());
    for l in lagen(&BTreeMap::new(), &serie) {
        let titel = l.gruppe.titel();
        match quellen.get(&l.gruppe) {
            Some(q) => v.aenderungen.push(zeile(format!("Quelle · {titel}"), None, Some(q.clone()))),
            None => v.unsicher.push(format!("„{titel}“: Die Quelle fehlt noch und ist vor der Freigabe einzutragen.")),
        }
    }
    Ok(v)
}

/// Zustand der Vorschläge, bevor der Agent sie angelegt oder geändert hat.
pub(super) struct Sicherung {
    vorschlaege: Vec<(u32, Option<Draft>, Option<Eingabevorschlag>)>,
    entscheide: BTreeMap<Gruppe, Entscheid>,
    markiert: BTreeSet<u32>,
    pruefung: bool,
}

fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    let Gelesen { korrekturen, quellen } = lesen(p, text)?;
    vorschau(p, text)?;
    let ids: BTreeSet<u32> = korrekturen.iter().map(|k| k.teil).collect();
    let gruppen = &p.campaign.gruppen;
    let bisher = |id: &u32| (*id, p.ng.drafts.get(id).cloned(), gruppen.eingaben.get(id).cloned());
    let sicherung = Sicherung {
        vorschlaege: ids.iter().map(bisher).collect(),
        entscheide: gruppen.entscheide.clone(),
        markiert: p.campaign.chosen.clone(),
        pruefung: p.campaign.review,
    };
    p.serie_vorbereiten(&korrekturen, Durch::Agent)?;
    let c = &mut p.campaign;
    for (g, q) in quellen {
        // Eine eigene Eingabe der Person bleibt stehen.
        let e = c.gruppen.entscheide.entry(g).or_default();
        if !voll(&e.quelle) {
            e.quelle = q;
        }
    }
    c.gruppen.vorher = Some(Box::new(sicherung));
    let n = ids.len();
    c.expanded = ids.first().copied();
    c.chosen = ids;
    c.review = true;
    c.message.clear();
    let wort = if n == 1 { "ein Fenster" } else { "Fenster" };
    let zahl = if n == 1 { String::new() } else { format!("{n} ") };
    Ok(format!("Detailserie für {zahl}{wort} vorbereitet. Unter „Fensterdetails“ prüfen und freigeben."))
}

/// Alles, wovon ein Vorschlag des Agenten abhängt und was er ändert.
fn stand(p: &Plan) -> R<String> {
    let gruppen = &p.campaign.gruppen;
    let entwuerfe: Vec<_> = p.ng.drafts.iter().map(|(id, d)| (id, &d.was, &d.spec, d.ai, d.edited)).collect();
    let wahl: Vec<_> = gruppen.entscheide.iter().filter(|(_, e)| **e != Entscheid::default()).collect();
    Ok(kurzhash(&format!("{entwuerfe:?}{:?}{wahl:?}", gruppen.eingaben)))
}

/// Nimmt den letzten Vorschlag des Agenten zurück. Frühere Entwürfe kommen
/// wieder. Ob seitdem etwas geändert wurde, prüft der gemeinsame Ablauf.
fn zurueck(p: &mut Plan) -> R<()> {
    let s = p.campaign.gruppen.vorher.take().ok_or("Dieser Vorschlag lässt sich nicht mehr zurücknehmen.")?;
    for (id, draft, eingabe) in s.vorschlaege {
        match draft {
            Some(d) => {
                p.ng.drafts.insert(id, d);
            }
            None => p.ng.forget(id),
        }
        match eingabe {
            Some(e) => p.campaign.gruppen.eingaben.insert(id, e),
            None => p.campaign.gruppen.eingaben.remove(&id),
        };
    }
    p.campaign.gruppen.entscheide = s.entscheide;
    p.campaign.chosen = s.markiert;
    p.campaign.review = s.pruefung;
    Ok(())
}
