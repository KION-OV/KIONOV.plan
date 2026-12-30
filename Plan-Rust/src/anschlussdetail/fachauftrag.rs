//! KI-10 · Fensteranschluss im Verzeichnis der Fachaufträge, DET-03 und DET-04.
//!
//! Der Agent nennt nur, was sich ändert. Ausgeführt wird der unveränderte
//! [`Befehl`] über [`Plan::anschlussdetail`], genau wie aus dem Fenster
//! „Anschluss ausarbeiten“. Freigeben kann er nicht. Freigaben zu einem
//! geänderten Stand gelten als veraltet, die Vorschau nennt sie.
use super::{
    befestigung,
    eingabe::voll,
    verlauf, Anforderungsart, Befehl, Detail, Freigabestand, Grundlage, Paket, Wartungsseite, ANSCHLUESSE, R,
};
use crate::{
    agent::fachauftraege::{bauteile, liste, variante, zeile, Fachauftrag, Ruecknahme, Vorschau, LISTE_BYTES},
    anschlusskante::zahl,
    app::Plan,
    detail::Book,
    detailauftrag::Anschluss,
    kern::Doc,
    trinkwasser::block::auftrag::herkunft,
};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

/// Neu offene Punkte, die die Vorschau im Wortlaut nennt.
const NEU_OFFEN: usize = 5;

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "fensteranschluss",
    titel: "Fenster- und Türanschluss",
    beschreibung: "Dämmung, Abdichtung, Befestigung und Sonnenschutz am Anschluss mit Quelle eintragen. Die Vorschau nennt offene Punkte und Freigaben, die dadurch veralten.",
    anleitung: "Fachauftrag Fenster- und Türanschluss. „abdichtung“ gilt für Dämmung und Abdichtung, „befestigung“ für Befestigung und Sonnenschutz, „entfernen“ löscht alle Angaben eines Pakets. „teil“ ist die Nummer der Öffnung. Alle Maße in Millimetern.\nNenne in „angabe“ nur, was sich ändert. Alles andere bleibt stehen. „loeschen“ nennt einzelne Einträge mit Punkten, etwa „innen.laibung.breite“. „innen“ und „aussen“ sind die Bänder je Anschluss, „fensterbank“ ist auch die Schwelle. „auf_rahmen“ und „auf_bauteil“ sind nötige Überdeckungen. „vorwand“ ist die Montage vor der Tragschicht. „mittel“ ist die Befestigung je Anschluss: „achse“ ab Außenkante Rahmen, „abstand“ als größter Abstand, „entfaellt“, wenn dort keine vorgesehen ist.\nJeder Eintrag mit neuen Angaben braucht seine „quelle“. Steht keine im Auftrag, setze „quelle“ auf einen leeren Text und nenne das unter „unsicherheiten“. Der Punkt bleibt dann offen. Maße, Produkte und Quellen müssen im Auftrag stehen, sonst frage nach. Trage nie übliche Werte aus dem Gedächtnis ein. Genau ein Vorgang je Antwort. Freigaben erteilt nur eine Fachperson, Nachweise entstehen nicht hier.",
    schema,
    auszug,
    vorschau,
    ausfuehren,
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "snake_case", tag = "vorgang", deny_unknown_fields)]
enum Auftrag {
    Abdichtung {
        teil: u32,
        #[serde(default)]
        angabe: Map<String, Value>,
        #[serde(default)]
        loeschen: Vec<String>,
    },
    Befestigung {
        teil: u32,
        #[serde(default)]
        angabe: Map<String, Value>,
        #[serde(default)]
        loeschen: Vec<String>,
    },
    Entfernen {
        teil: u32,
        paket: Paket,
    },
}
impl Auftrag {
    fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text).map_err(|e| format!("Auftrag zum Fensteranschluss unlesbar: {e}"))
    }
    fn teile(&self) -> (u32, Paket) {
        match self {
            Self::Abdichtung { teil, .. } => (*teil, Paket::Abdichtung),
            Self::Befestigung { teil, .. } => (*teil, Paket::Befestigung),
            Self::Entfernen { teil, paket } => (*teil, *paket),
        }
    }
    /// Dieselbe Fachoperation wie von Hand, mit Bestand und Änderung zusammen.
    fn befehl(&self, doc: &Doc, book: &Book) -> R<Befehl> {
        let (teil, paket) = self.teile();
        let (angabe, loeschen) = match self {
            Self::Entfernen { .. } => return Ok(Befehl::Zuruecksetzen { teil, paket }),
            Self::Abdichtung { angabe, loeschen, .. } | Self::Befestigung { angabe, loeschen, .. } => {
                (angabe, loeschen)
            }
        };
        if angabe.is_empty() && loeschen.is_empty() {
            return Err("Der Auftrag nennt keine Angabe.".into());
        }
        let g = Grundlage::neu(doc, book, teil)?;
        quellen_pruefen(angabe, &mut Vec::new())?;
        let mut neu = bestand(book, teil, paket)?;
        for pfad in loeschen {
            entferne(&mut neu, pfad)?;
        }
        mische(&mut neu, angabe);
        let feld = schluessel(paket);
        Befehl::aus_json(&json!({"befehl": feld, "teil": teil, "stand": g.stand(), feld: neu}).to_string())
    }
}

/// Kennwort eines Pakets im Befehl.
fn schluessel(p: Paket) -> &'static str {
    match p {
        Paket::Abdichtung => "abdichtung",
        Paket::Befestigung => "befestigung",
    }
}
/// Gespeicherte Angaben eines Pakets als JSON, ohne Einträge ein leeres Objekt.
fn bestand(book: &Book, teil: u32, paket: Paket) -> R<Value> {
    let d = book.anschlussdetails.zu(teil).cloned().unwrap_or_default();
    let v = match paket {
        Paket::Abdichtung => serde_json::to_value(&d.abdichtung),
        Paket::Befestigung => serde_json::to_value(&d.befestigung),
    };
    v.map_err(|e| e.to_string())
}
/// Ergänzt den Bestand. `null` heißt hier: nicht genannt.
pub(super) fn mische(alt: &mut Value, neu: &Map<String, Value>) {
    let Value::Object(alt) = alt else { return };
    for (k, v) in neu {
        match v {
            Value::Null => {}
            Value::Object(o) => {
                let ziel = alt.entry(k.clone()).or_insert_with(|| json!({}));
                if !ziel.is_object() {
                    *ziel = json!({});
                }
                mische(ziel, o);
            }
            _ => {
                alt.insert(k.clone(), v.clone());
            }
        }
    }
}
fn entferne(v: &mut Value, pfad: &str) -> R<()> {
    let fehlt = || format!("„{pfad}“ ist nicht eingetragen.");
    let (ort, letzter) = pfad.rsplit_once('.').map_or((None, pfad), |(ort, letzter)| (Some(ort), letzter));
    let mut ziel = v;
    for teil in ort.into_iter().flat_map(|o| o.split('.')) {
        ziel = ziel.get_mut(teil).ok_or_else(fehlt)?;
    }
    ziel.as_object_mut().and_then(|o| o.remove(letzter)).map(|_| ()).ok_or_else(fehlt)
}
/// Eine alte Quelle belegt keine neue Angabe. Deshalb nennt jeder Eintrag mit
/// neuen Angaben seine Quelle selbst, notfalls ausdrücklich als leeren Text.
pub(super) fn quellen_pruefen(o: &Map<String, Value>, pfad: &mut Vec<String>) -> R<()> {
    let neu = o.iter().any(|(k, v)| !v.is_object() && !v.is_null() && !matches!(k.as_str(), "quelle" | "nachweis"));
    if neu && !pfad.is_empty() && !o.get("quelle").is_some_and(Value::is_string) {
        return Err(format!(
            "{}: Die Quelle fehlt. Ist keine bekannt, „quelle“ leer lassen. Der Punkt bleibt dann offen.",
            titel(pfad)
        ));
    }
    for (k, v) in o {
        if let Value::Object(o) = v {
            pfad.push(k.clone());
            quellen_pruefen(o, pfad)?;
            pfad.pop();
        }
    }
    Ok(())
}

/// Lesbarer Name eines Schlüssels.
fn name(k: &str) -> &str {
    if let Some(a) = ANSCHLUESSE.into_iter().find(|a| a.schluessel() == k) {
        return a.name();
    }
    match k {
        "innen" => "Innere Abdichtung",
        "aussen" => "Äußere Abdichtung",
        "fugendaemmung" => "Dämmung der Fuge",
        "luftdichte_ebene" => "Luftdichte Ebene",
        "schwelle" => "Unterer Anschluss",
        "kasten" => "Kasten einbinden",
        "laibungsprofil" => "Laibungsprofil",
        "vorwand" => "Vorwandmontage",
        "anforderungen" => "Anforderung",
        "feuchte" => Anforderungsart::Feuchte.titel(),
        "luftdichtheit" => Anforderungsart::Luftdichtheit.titel(),
        "schlagregen" => Anforderungsart::Schlagregen.titel(),
        "mittel" => "Befestigung des Rahmens",
        "unterbau" => "Unterbau der Schwelle",
        "tragfaehigkeit" => "Tragfähigkeit",
        "sonnenschutz" => "Sonnenschutz",
        "bezeichnung" => "Bezeichnung",
        "text" => "Festlegung",
        "breite" => "Breite",
        "auf_rahmen" => "Überdeckung auf dem Rahmen",
        "auf_bauteil" => "Überdeckung auf dem Bauteil",
        "tiefe" => "Tiefe",
        "vorgabe" => "Vorgabe",
        "nachweis" => "Nachweis",
        "quelle" => "Quelle",
        "entfaellt" => "Hier nicht vorgesehen",
        "achse" => "Achse ab Außenkante Rahmen",
        "eckabstand" => "Eckabstand",
        "abstand" => "Größter Abstand",
        "randabstand" => "Randabstand im Grund",
        "verankerung" => "Verankerungstiefe",
        "einbau_hoehe" => "Einbauhöhe bis UK Kasten",
        "einbau_tiefe" => "Einbautiefe",
        "schiene_tiefe" => "Tiefe der Führungsschiene",
        "wartung" => "Wartung",
        "wartung_raum" => "Wartungsraum",
        "halterung" => "Halterung",
        _ => k,
    }
}
pub(super) fn titel(pfad: &[String]) -> String {
    pfad.iter().map(|k| name(k)).collect::<Vec<_>>().join(" · ")
}
/// Alle Einträge eines Pakets mit Titel und lesbarem Wert.
pub(super) fn eintraege(v: &Value, pfad: &mut Vec<String>, aus: &mut BTreeMap<Vec<String>, String>) {
    let text = match v {
        Value::Object(o) => {
            for (k, v) in o {
                pfad.push(k.clone());
                eintraege(v, pfad, aus);
                pfad.pop();
            }
            return;
        }
        Value::String(t) if pfad.last().is_some_and(|k| k == "wartung") => {
            let seite = serde_json::from_value::<Wartungsseite>(json!(t));
            seite.map_or_else(|_| t.clone(), |s| s.titel().to_owned())
        }
        Value::String(t) => t.clone(),
        Value::Number(n) => format!("{} mm", zahl(n.as_f64().unwrap_or_default())),
        Value::Bool(true) => "ja".to_owned(),
        Value::Bool(false) => "nein".to_owned(),
        _ => return,
    };
    aus.insert(pfad.clone(), text);
}

/// Geschlossenes Objekt für das Schema.
pub(super) fn objekt(felder: Value) -> Value {
    json!({"type": "object", "additionalProperties": false, "properties": felder})
}
fn je_anschluss(v: &Value) -> Value {
    let felder: Map<String, Value> = ANSCHLUESSE.iter().map(|a| (a.schluessel().to_owned(), v.clone())).collect();
    objekt(Value::Object(felder))
}
/// Angaben zu Dämmung und Abdichtung, auch für die Detailserie (DET-06).
pub(super) fn abdichtung_schema() -> Value {
    let (zahl, text) = (json!({"type": "number"}), json!({"type": "string"}));
    let angabe = objekt(json!({"text": text, "quelle": text}));
    let anforderung = objekt(json!({"vorgabe": text, "quelle": text, "nachweis": text}));
    let band = je_anschluss(&objekt(json!({
        "bezeichnung": text, "breite": zahl, "auf_rahmen": zahl, "auf_bauteil": zahl, "quelle": text,
    })));
    objekt(json!({
        "innen": band, "aussen": band,
        "fugendaemmung": angabe, "luftdichte_ebene": angabe, "schwelle": angabe,
        "kasten": angabe, "laibungsprofil": angabe,
        "vorwand": objekt(json!({"bezeichnung": text, "tiefe": zahl, "quelle": text})),
        "anforderungen": objekt(json!({
            "feuchte": anforderung, "luftdichtheit": anforderung, "schlagregen": anforderung,
        })),
    }))
}

fn schema() -> Value {
    let (zahl, text) = (json!({"type": "number"}), json!({"type": "string"}));
    let angabe = objekt(json!({"text": text, "quelle": text}));
    let anforderung = objekt(json!({"vorgabe": text, "quelle": text, "nachweis": text}));
    let mittel = je_anschluss(&objekt(json!({
        "entfaellt": {"type": "boolean"}, "bezeichnung": text, "achse": zahl, "eckabstand": zahl,
        "abstand": zahl, "randabstand": zahl, "verankerung": zahl, "quelle": text,
    })));
    let befestigung = objekt(json!({
        "mittel": mittel, "unterbau": angabe, "tragfaehigkeit": anforderung,
        "sonnenschutz": objekt(json!({
            "einbau_hoehe": zahl, "einbau_tiefe": zahl, "schiene_tiefe": zahl,
            "wartung": {"type": "string", "enum": Wartungsseite::ALLE},
            "wartung_raum": zahl, "halterung": angabe, "quelle": text,
        })),
    }));
    let teil = json!({"type": "integer"});
    let loeschen = json!({"type": "array", "items": text});
    let v = |wert: &str, angabe: Value| {
        variante("vorgang", wert, &["teil"], json!({"teil": teil, "angabe": angabe, "loeschen": loeschen}))
    };
    json!({"anyOf": [
        v("abdichtung", abdichtung_schema()),
        v("befestigung", befestigung),
        variante("vorgang", "entfernen", &["teil", "paket"],
            json!({"teil": teil, "paket": {"type": "string", "enum": Paket::ALLE}})),
    ]})
}

/// Öffnungen in Außenwänden mit ihren Maßen und offenen Punkten. Quellen,
/// Nachweise und die Namen aus Freigaben bleiben auf dem Rechner.
fn auszug(p: &Plan) -> R<Value> {
    let alle: Vec<(u32, Grundlage)> = bauteile(p, |i| i.kind.is_opening())
        .into_iter()
        .filter_map(|i| Grundlage::neu(&p.doc, &p.book, i.id).ok().map(|g| (i.id, g)))
        .collect();
    if alle.is_empty() {
        return Err("Hier gibt es keine Tür und kein Fenster in einer Außenwand.".into());
    }
    let mut oeffnungen = Vec::new();
    let mut punkte = Vec::new();
    for (id, g) in &alle {
        let mut eintrag = json!({"teil": id, "name": g.kennung(), "bodentief": g.bodentief});
        if let Some(v) = g.typ.as_ref().and_then(|t| t.verschattung) {
            eintrag["sonnenschutz"] = json!(v.text());
        }
        for paket in Paket::ALLE {
            let mut v = bestand(&p.book, *id, paket)?;
            ohne_belege(&mut v);
            if v.as_object().is_some_and(|o| !o.is_empty()) {
                eintrag[schluessel(paket)] = v;
            }
            for a in ANSCHLUESSE {
                let (offen, _) = lage(&p.book, g, *id, paket, a);
                punkte.extend(offen.into_iter().map(|t| json!(format!("{id} {}: {t}", g.name(a)))));
            }
        }
        oeffnungen.push(eintrag);
    }
    Ok(json!({"oeffnungen": liste(oeffnungen, LISTE_BYTES), "offene_punkte": liste(punkte, 900)}))
}
fn ohne_belege(v: &mut Value) {
    if let Value::Object(o) = v {
        o.retain(|k, _| k != "quelle" && k != "nachweis");
        o.values_mut().for_each(ohne_belege);
        o.retain(|_, v| !v.as_object().is_some_and(Map::is_empty));
    }
}

/// Offene Punkte und Freigabe eines Anschlusses im gespeicherten Stand.
pub(crate) fn lage(book: &Book, g: &Grundlage, teil: u32, paket: Paket, a: Anschluss) -> (Vec<String>, Freigabestand) {
    let d = book.anschlussdetails.zu(teil);
    let Detail { abdichtung, befestigung: b, .. } = d.cloned().unwrap_or_default();
    match paket {
        Paket::Abdichtung => {
            let v = verlauf::ableiten(g, &abdichtung, a);
            (v.sperren(&abdichtung), v.freigabe(d))
        }
        Paket::Befestigung => {
            let p = befestigung::ableiten(g, &abdichtung, &b, a);
            (p.sperren(&b), p.freigabe(d))
        }
    }
}

fn freigabename(f: &Freigabestand) -> Option<String> {
    match f {
        Freigabestand::Offen => None,
        Freigabestand::Gueltig(_) => Some("gültig".into()),
        Freigabestand::Veraltet(_) => Some("veraltet".into()),
    }
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let auftrag = Auftrag::aus_json(text)?;
    let (teil, paket) = auftrag.teile();
    let g = Grundlage::neu(&p.doc, &p.book, teil)?;
    let (book, _) = auftrag.befehl(&p.doc, &p.book)?.anwenden(&p.doc, &p.book)?;
    let mut v = Vorschau::default();
    v.betroffen.push(format!("{} {}", if g.tuer { "Tür" } else { "Fenster" }, g.kennung()));
    v.betroffen.push(paket.titel().into());

    let lies = |b: &Book| -> R<BTreeMap<Vec<String>, String>> {
        let mut aus = BTreeMap::new();
        eintraege(&bestand(b, teil, paket)?, &mut Vec::new(), &mut aus);
        Ok(aus)
    };
    let (alt, neu) = (lies(&p.book)?, lies(&book)?);
    for (pfad, wert) in &alt {
        let nachher = neu.get(pfad);
        if nachher != Some(wert) {
            v.aenderungen.push(zeile(titel(pfad), Some(wert.clone()), nachher.cloned()));
        }
    }
    for (pfad, wert) in neu.iter().filter(|(pfad, _)| !alt.contains_key(*pfad)) {
        v.aenderungen.push(zeile(titel(pfad), None, Some(wert.clone())));
    }

    // Folgen in beiden Paketen: Vorwandmontage und Laibungsprofil zählen auch
    // für die Befestigung.
    let mut dazu = Vec::new();
    for q in Paket::ALLE {
        for a in ANSCHLUESSE {
            let (vorher, frei) = lage(&p.book, &g, teil, q, a);
            let (nachher, danach) = lage(&book, &g, teil, q, a);
            let wo = format!("{} · {}", q.titel(), g.name(a));
            if vorher.len() != nachher.len() {
                let zahl = |n: usize| Some(n.to_string());
                v.aenderungen.push(zeile(format!("Offene Punkte · {wo}"), zahl(vorher.len()), zahl(nachher.len())));
            }
            let (frei, danach) = (freigabename(&frei), freigabename(&danach));
            if frei != danach {
                v.aenderungen.push(zeile(format!("Freigabe · {wo}"), frei, danach));
            }
            for t in nachher.into_iter().filter(|t| !vorher.contains(t)) {
                let t = format!("Danach zu klären: {t}");
                if !dazu.contains(&t) {
                    dazu.push(t);
                }
            }
        }
    }
    let weitere = dazu.len().saturating_sub(NEU_OFFEN);
    dazu.truncate(NEU_OFFEN);
    v.unsicher.extend(dazu);
    if weitere > 0 {
        v.unsicher.push(format!("Weitere offene Punkte im Fenster „Anschluss ausarbeiten“: {weitere}."));
    }
    if let Auftrag::Abdichtung { angabe, .. } | Auftrag::Befestigung { angabe, .. } = &auftrag {
        let mut quellen = Vec::new();
        belege(angabe, &mut Vec::new(), &mut quellen, &mut v.unsicher);
        quellen.sort();
        quellen.dedup();
        herkunft(&mut v, &quellen);
    }
    Ok(v)
}
/// Quellen aus dem Auftrag und Einträge, die ausdrücklich ohne Quelle kommen.
fn belege(o: &Map<String, Value>, pfad: &mut Vec<String>, quellen: &mut Vec<String>, ohne: &mut Vec<String>) {
    for (k, v) in o {
        match v {
            Value::Object(o) => {
                pfad.push(k.clone());
                belege(o, pfad, quellen, ohne);
                pfad.pop();
            }
            Value::String(t) if k == "quelle" && voll(t) => quellen.push(t.trim().to_owned()),
            Value::String(_) if k == "quelle" => {
                ohne.push(format!("{}: ohne Quelle eingetragen, der Punkt bleibt offen.", titel(pfad)))
            }
            _ => {}
        }
    }
}

fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    let befehl = Auftrag::aus_json(text)?.befehl(&p.doc, &p.book)?;
    p.anschlussdetail(&befehl)
}
