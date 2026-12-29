//! REG-04 · Grundstücksentwässerung im Verzeichnis der Fachaufträge.
//! Ausgeführt wird der unveränderte [`Vorgang`], wie von Hand.
use super::bericht::{wegtext, werte};
use super::*;
use crate::agent::fachauftraege::{liste, rund, variante, Fachauftrag, Ruecknahme, Vorschau};
use crate::app::Plan;
use crate::trinkwasser::block::auftrag::{ergebnis, folgen, herkunft, komma, vergleiche, Eintrag};
use serde_json::{json, Value};

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "grundstuecksentwaesserung",
    titel: "Grundstücksentwässerung",
    beschreibung: "Leitungsenden an Rückhaltung, Versickerung oder Anschluss führen, Abflussbeiwerte für Vordächer, Wintergärten und Balkone eintragen und Fallrohre nach dem Leitungsnetz zuordnen. Die Vorschau nennt Abfluss und Volumen je Ziel.",
    anleitung: "Fachauftrag Grundstücksentwässerung. „netzziel_setzen“ legt fest, wohin das Wasser an einer Stelle läuft. Mögliche Stellen stehen in „stellen“: offene Leitungsenden wie „AL-03“ oder „AS-02“, Quellen ohne Leitung wie „balkon/BK-01“ und der Überlauf voller Speicher, „ueberlauf/rueck“ und „ueberlauf/sicker“. „ziel“ ist mit „an“ entweder „rueckhaltung“, „versickerung“ oder „anschluss“ mit „name“.\n„netzbeiwert_setzen“ trägt den Abflussbeiwert eines Vorbaus oder Balkons ein, über 0 bis 1. „netzzuordnung“ ordnet Fallrohre der Anlage zu, in der ihre Leitung endet.\nJeder Eintrag braucht einen „beleg“ mit „quelle“ und „stand“. Ziele, Werte und Belege müssen im Auftrag stehen, sonst frage nach. Trage nie übliche Abflussbeiwerte oder einen vermuteten Kanal ein. Fallrohre, Anlagen im Gelände, Leitungen und Regenspende ändern sich in ihren eigenen Aufträgen. Genau ein Vorgang je Antwort. Rohre werden nicht bemessen. Keine Aussage zu Nachweis, Genehmigung oder Freigabe.",
    schema,
    auszug,
    vorschau,
    ausfuehren,
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

fn schema() -> Value {
    let (zahl, text) = (json!({"type": "number"}), json!({"type": "string"}));
    let beleg = json!({"type": "object", "additionalProperties": false,
        "required": ["quelle", "stand"], "properties": {"quelle": text, "stand": text}});
    let ziel = json!({"anyOf": [
        variante("an", "rueckhaltung", &[], json!({})),
        variante("an", "versickerung", &[], json!({})),
        variante("an", "anschluss", &["name"], json!({"name": text})),
    ]});
    let v = |wert: &str, noetig: &[&str], felder: Value| variante("vorgang", wert, noetig, felder);
    json!({"anyOf": [
        v("netzziel_setzen", &["stelle", "ziel", "beleg"],
            json!({"stelle": text, "ziel": ziel, "beleg": beleg})),
        v("netzziel_entfernen", &["stelle"], json!({"stelle": text})),
        v("netzbeiwert_setzen", &["stelle", "wert", "beleg"],
            json!({"stelle": text, "wert": zahl, "beleg": beleg})),
        v("netzbeiwert_entfernen", &["stelle"], json!({"stelle": text})),
        v("netzzuordnung", &[], json!({})),
    ]})
}

/// Quellen mit Weg, mögliche Stellen und offene Punkte. Belege bleiben auf dem
/// Rechner.
fn auszug(p: &Plan) -> R<Value> {
    let x = auswerten(&p.doc, &p.book)?;
    let w = &x.wege;
    let v = &p.book.regenwasser.verbund;
    let quellen = w.quellen.iter().map(|q| {
        json!({"quelle": q.key, "name": q.name, "weg": wegtext(w, q),
            "wirksam_m2": x.quelle(q).wirksam.map(rund)})
    });
    let ziel = |key: &str| v.ziele.get(key).map(|z| z.ziel.titel());
    let ohne = w.quellen.iter().filter(|q| {
        matches!(q.art, Quellart::Vorbau | Quellart::Balkon) && !q.an_leitung()
    });
    let stellen = w.enden.keys().cloned();
    let stellen = stellen.chain(ohne.map(|q| q.key.clone()));
    let stellen = stellen.chain(Anlage::ALLE.iter().map(|a| ueberlaufstelle(*a)));
    let stellen = stellen.map(|k| json!({"stelle": k, "ziel": ziel(&k)}));
    let beiwerte = w.quellen.iter().filter(|q| matches!(q.art, Quellart::Vorbau | Quellart::Balkon));
    let beiwerte = beiwerte.map(|q| json!({"stelle": q.key, "wert": v.beiwerte.get(&q.key).map(|w| w.wert)}));
    let offen = x.meldungen.iter().filter(|m| m.stufe != Stufe::Hinweis);
    Ok(json!({
        "quellen": liste(quellen, 1500),
        "stellen": liste(stellen, 900),
        "beiwerte": liste(beiwerte, 500),
        "offen": liste(offen.map(|m| json!(m.text)), 700),
    }))
}

/// Nennt fehlende Angaben, bevor der Vorgang gelesen wird.
fn lesen(text: &str) -> R<Vorgang> {
    let daten: Value =
        serde_json::from_str(text).map_err(|e| format!("Auftrag zur Grundstücksentwässerung unlesbar: {e}"))?;
    let beleg: &[(&str, &str)] = &[("/beleg/quelle", "Quelle"), ("/beleg/stand", "Stand der Quelle")];
    let (eigen, mit_beleg): (&[(&str, &str)], bool) = match daten["vorgang"].as_str() {
        Some("netzziel_setzen") => (&[("/stelle", "Stelle"), ("/ziel/an", "Ziel")], true),
        Some("netzbeiwert_setzen") => (&[("/stelle", "Stelle"), ("/wert", "Abflussbeiwert")], true),
        Some("netzziel_entfernen" | "netzbeiwert_entfernen") => (&[("/stelle", "Stelle")], false),
        Some("netzzuordnung") => (&[], false),
        _ => return Err("Diesen Vorgang gibt es in der Grundstücksentwässerung nicht.".into()),
    };
    let leer = |x: &Value| x.is_null() || x.as_str().is_some_and(|t| t.trim().is_empty());
    let noetig = eigen.iter().chain(beleg.iter().filter(|_| mit_beleg));
    let fehlt: Vec<&str> = noetig
        .filter(|(pfad, _)| daten.pointer(pfad).is_none_or(leer))
        .map(|(_, name)| *name)
        .collect();
    if fehlt.is_empty() {
        Vorgang::aus_json(text)
    } else {
        Err(format!("Im Auftrag fehlt: {}. Bitte ergänzen.", fehlt.join(", ")))
    }
}

fn eintraege(b: &Book) -> Vec<Eintrag> {
    let e = &b.regenwasser;
    let beleg = |q: &Beleg| format!("Quelle: {} · {}", q.quelle, q.stand);
    let name = |key: &str| stellenname(b, key).unwrap_or_else(|_| key.to_owned());
    let mut out: Vec<Eintrag> = Vec::new();
    for (k, z) in &e.verbund.ziele {
        let text = format!("{} · {}", z.ziel.titel(), beleg(&z.beleg));
        out.push((format!("ziel/{k}"), format!("{} · Ziel", name(k)), text));
    }
    for (k, w) in &e.verbund.beiwerte {
        let text = format!("{} · {}", komma(w.wert), beleg(&w.beleg));
        out.push((format!("beiwert/{k}"), format!("{} · Abflussbeiwert", name(k)), text));
    }
    for &a in Anlage::ALLE {
        for id in &a.angaben(e).bezug {
            let f = e.fallrohre.iter().find(|f| f.id == *id);
            let rohr = f.map_or("Fehlendes Fallrohr", |f| f.name.as_str());
            let key = format!("bezug/{}/{id}", a.key());
            out.push((key, format!("{} · Zuordnung", a.name()), rohr.to_owned()));
        }
    }
    out
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let vorgang = lesen(text)?;
    let w = p.regenwasser_pruefen(std::slice::from_ref(&vorgang))?;
    let mut v = Vorschau::default();
    vergleiche(&mut v, &eintraege(&p.book), &eintraege(&w.book));
    v.betroffen = v.aenderungen.iter().map(|z| z.titel.clone()).collect();
    let alt = auswerten(&p.doc, &p.book).ok();
    match auswerten(&p.doc, &w.book) {
        Err(e) => v.unsicher.push(format!("Noch kein Ergebnis: {e}")),
        Ok(neu) => {
            let gruppen = |x: &Ergebnis| -> BTreeMap<String, Zahlen> {
                x.wege.gruppen.iter().map(|g| (g.titel(), x.ziel(g))).collect()
            };
            let (vorher, nachher) = (alt.as_ref().map(gruppen).unwrap_or_default(), gruppen(&neu));
            let namen: BTreeSet<&String> = vorher.keys().chain(nachher.keys()).collect();
            for n in namen {
                let z = |l: &BTreeMap<String, Zahlen>| l.get(n).copied().unwrap_or_default();
                let (a, b) = (z(&vorher), z(&nachher));
                ergebnis(&mut v, &format!("{n} · Abfluss"), (a.abfluss, b.abfluss), "l/s");
                ergebnis(&mut v, &format!("{n} · Volumen"), (a.volumen, b.volumen), "m³");
            }
            let alt = alt.as_ref().map(|x| x.meldungen.as_slice());
            folgen(&mut v, "Grundstücksentwässerung", alt, Some(neu.meldungen.as_slice()));
            for g in neu.wege.gruppen.iter().filter(|g| g.ziel.is_none()) {
                v.unsicher.push(format!("Ohne Ziel bleiben {}.", werte(&neu.ziel(g))));
            }
        }
    }
    let beleg = match &vorgang {
        Vorgang::NetzzielSetzen { beleg, .. } | Vorgang::NetzbeiwertSetzen { beleg, .. } => Some(beleg),
        _ => None,
    };
    let quelle = beleg.map(|q| format!("{} · {}", q.quelle.trim(), q.stand.trim()));
    herkunft(&mut v, quelle.as_slice());
    Ok(v)
}

fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    let vorgang = lesen(text)?;
    p.regenwasser_setzen(&[vorgang])
}
