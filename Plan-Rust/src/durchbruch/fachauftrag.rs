//! Durchbrüche im Verzeichnis der Fachaufträge. Der Fachteil ist der
//! [`Vorgang`] selbst.
use super::*;
use crate::agent::fachauftraege::{liste, variante, zeile, Fachauftrag, Ruecknahme, Vorschau};
use crate::kollision::Art;
use serde_json::{json, Value};

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "durchbrueche",
    titel: "Durchbrüche & Änderungsanfragen",
    beschreibung: "Aus einer Überschneidung von Leitung und Wand, Decke oder Träger eine Anfrage machen, Antworten des Tragwerks eintragen und zugestimmte Öffnungen herstellen.",
    anleitung: "Fachauftrag Durchbrüche. Ablauf: „anfordern“ durch die Technik, „zustimmen“ oder „ablehnen“ durch das Tragwerk, „uebernehmen“ durch die Architektur. Erst dann entsteht die Öffnung. „befund“ ist ein Schlüssel aus „ueberschneidungen“, „anfrage“ die Nummer aus „anfragen“. Maße in Millimetern: Wand und Träger mit Breite entlang der Achse und Höhe, Decken mit Breite in X und Höhe in Y. „laengs“ und „hoch“ verschieben die Mitte gegen die Leitungsachse und bleiben sonst weg. „mass“ bei „zustimmen“ nur, wenn das Tragwerk die Größe ändert. Größe, Grund, Person und Datum (JJJJ-MM-TT) kommen aus dem Auftrag. Fehlt etwas davon, frage nach. Du selbst stimmst nie zu, lehnst nie ab und beurteilst keine statische Zulässigkeit. Zustimmung, Ablehnung und Übernahme trägst du nur ein, wenn der Auftrag die entscheidende Person nennt. Steht eine Anfrage auf „Neue Prüfung“, muss das Tragwerk erneut entscheiden.",
    schema,
    auszug,
    vorschau,
    ausfuehren,
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

fn schema() -> Value {
    let (zahl, text, ganz) = (json!({"type": "number"}), json!({"type": "string"}), json!({"type": "integer"}));
    let mass = json!({"type": "object", "additionalProperties": false, "required": ["breite", "hoehe"],
        "properties": {"breite": zahl, "hoehe": zahl, "laengs": zahl, "hoch": zahl}});
    let v = |wert: &str, noetig: &[&str], felder: Value| variante("vorgang", wert, noetig, felder);
    json!({"anyOf": [
        v("anfordern", &["befund", "mass", "grund", "person", "datum"],
            json!({"befund": text, "mass": mass, "grund": text, "person": text, "datum": text})),
        v("aendern", &["anfrage", "mass", "grund", "person", "datum"],
            json!({"anfrage": ganz, "mass": mass, "grund": text, "person": text, "datum": text})),
        v("zustimmen", &["anfrage", "person", "datum"],
            json!({"anfrage": ganz, "mass": mass, "anmerkung": text, "person": text, "datum": text})),
        v("ablehnen", &["anfrage", "grund", "person", "datum"],
            json!({"anfrage": ganz, "grund": text, "person": text, "datum": text})),
        v("uebernehmen", &["anfrage", "person", "datum"], json!({"anfrage": ganz, "person": text, "datum": text})),
        v("schliessen", &["anfrage"], json!({"anfrage": ganz})),
        v("zurueckziehen", &["anfrage"], json!({"anfrage": ganz})),
    ]})
}

/// Namen von Personen bleiben auf dem Rechner.
fn auszug(p: &Plan) -> R<Value> {
    let (d, b) = (&p.doc, &p.book);
    let anfragen = b.durchbruchsanfragen.liste.iter().map(|(id, a)| {
        let zustand = stand(*id, d, b).map_or_else(String::new, |s| s.titel());
        json!({"anfrage": id, "kennung": kennung(*id), "leitung": a.namen[0], "gewerk": a.gewerk(b), "bauteil": a.namen[1],
            "angefragt": a.mass, "gilt": a.gilt(), "grund": a.grund, "zustand": zustand,
            "im_modell": b.durchbrueche.0.contains_key(id)})
    });
    let ergebnis = p.kollision.befunde(p.modellrevision());
    let offen = ergebnis.into_iter().flat_map(|e| &e.befunde).filter(|f| f.art == Art::Ueberschneidung);
    let befunde = offen.map(|f| json!({"befund": f.schluessel, "titel": f.titel, "zustand": f.zustand.titel()}));
    Ok(json!({
        "geprueft": if ergebnis.is_some() { "ja" } else { "Prüfung läuft noch" },
        "ueberschneidungen": liste(befunde, 1800),
        "anfragen": liste(anfragen, 2200),
    }))
}

fn lesen(text: &str) -> R<Vorgang> {
    serde_json::from_str(text).map_err(|e| format!("Auftrag zum Durchbruch unlesbar: {e}"))
}

fn anfragetext(a: &Anfrage) -> String {
    let antwort = match &a.entscheid {
        None => "ohne Antwort des Tragwerks".to_owned(),
        Some(Entscheid::Zugestimmt { mass, vermerk, .. }) => {
            format!("zugestimmt mit {} von {}", mass.text(), vermerk.text())
        }
        Some(Entscheid::Abgelehnt { grund, vermerk }) => format!("abgelehnt von {}: {grund}", vermerk.text()),
    };
    format!("{} · {} · {antwort}", a.mass.text(), a.grund)
}
fn oeffnungstext(x: &Durchbruch) -> String {
    let [breite, hoehe] = [x.lage.breite, x.lage.hoehe].map(|v| zahl(v * 1000.));
    format!("{breite} × {hoehe} mm · übernommen von {}", x.uebernommen.text())
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let vorgang = lesen(text)?;
    let f = vorgang.anwenden(&p.doc, &p.book)?;
    let (alt, offen) = (&p.book.durchbruchsanfragen, &p.book.durchbrueche);
    let mut v = Vorschau::default();
    let ids: std::collections::BTreeSet<&u32> =
        alt.liste.keys().chain(f.anfragen.liste.keys()).chain(offen.0.keys()).collect();
    for id in ids {
        let (vorher, nachher) = (alt.liste.get(id), f.anfragen.liste.get(id));
        let (war, wird) = (offen.0.get(id), f.durchbrueche.0.get(id));
        if vorher == nachher && war == wird {
            continue;
        }
        v.betroffen.push(kennung(*id));
        v.betroffen.extend(nachher.or(vorher).into_iter().flat_map(|a| a.namen.clone()));
        if vorher != nachher {
            v.aenderungen.push(zeile(kennung(*id), vorher.map(anfragetext), nachher.map(anfragetext)));
        }
        if war != wird {
            v.aenderungen.push(zeile("Öffnung im Modell", war.map(oeffnungstext), wird.map(oeffnungstext)));
        }
    }
    v.unsicher.push(
        match vorgang {
            Vorgang::Anfordern { .. } | Vorgang::Aendern { .. } => "Größe und Grund stammen aus dem Auftrag. Das Tragwerk entscheidet danach.",
            Vorgang::Zustimmen { .. } | Vorgang::Ablehnen { .. } => {
                "Die Entscheidung stammt aus dem Auftrag. Bitte mit der genannten Person abgleichen. PLAN prüft die Statik nicht."
            }
            Vorgang::Uebernehmen { .. } => "Die Öffnung ändert Mengen, 3D-Modell und Kollisionsprüfung.",
            Vorgang::Schliessen { .. } => "Die Überschneidung wird danach wieder gemeldet.",
            Vorgang::Zurueckziehen { .. } => "Die Anfrage und ihre Antwort entfallen.",
        }
        .into(),
    );
    Ok(v)
}
fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    lesen(text)?.ausfuehren(p)
}
