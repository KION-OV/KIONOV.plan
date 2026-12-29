//! KI-08 · Entwurf aus Text im Verzeichnis der Fachaufträge. Der KI-Agent
//! überträgt eine Beschreibung in Angaben, mehr nicht. Er zeichnet keine Wand
//! und nennt keine Fläche. Was er nennt und PLAN im Text nicht wiederfindet,
//! steht in der Vorschau als Annahme.
use super::{
    bauen::leeres_projekt,
    bilanz::verstanden,
    grundriss::{entwerfen, Typ},
    Bauweise, Dachform, Gelaende, Vorgang, R,
};
use crate::agent::fachauftraege::{liste, variante, zeile, Fachauftrag, Ruecknahme, Vorschau};
use crate::app::Plan;
use serde_json::{json, Value};

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "entwurf_aus_text",
    titel: "Entwurf aus Text",
    beschreibung: "Aus einer freien Beschreibung zwei vollständige Varianten eines Mehrfamilienhauses entwerfen, mit Geschossen, Wohnungen, Treppenraum, Fenstern und Dach. Eine Variante auch in Teilen übernehmen.",
    anleitung: "Fachauftrag Entwurf aus Text. „beschreibung“ ist der Wortlaut des Auftrags, ungekürzt und unverändert, höchstens 2000 Zeichen. „angaben“ enthält nur, was der Auftrag nennt oder eindeutig meint: „wohnungen“ 2 bis 24 insgesamt, „barrierefrei“ die Zahl davon, „zimmer“ je Wohnung 2 bis 5, „wohnflaeche“ in m² je Wohnung 40 bis 160, „geschosse“ mit Wohnungen 1 bis 8, „gelaende“, „bauweise“, „dach“, „keller“, „aufzug“ und „balkone“. Fehlendes weglassen, das Programm kennzeichnet es als Annahme. Nenne nichts davon selbst als Vorgabe. Was der Auftrag nennt und diese Angaben nicht abbilden, gehört in „unsicherheiten“. „erzeugen“ legt zwei Varianten in den Variantenvergleich, der Entwurf bleibt unverändert. „teile“ nur, wenn der Auftrag die Übernahme verlangt: „gebaeude“ ist „spaenner“ für das kompakte Haus mit Treppenraum oder „riegel“ für den Südriegel mit Flur. Im leeren Projekt kommen Geschosse und Hülle immer, „umfang“ schaltet den Rest. Steht schon ein Haus, nennt „geschosse“ die Geschosse von unten ab 0, deren Inneres ersetzt wird, und „dach“ das Dach. Grundrisse, Maße und Flächen rechnet das Programm. Keine Aussage zu Normen, Genehmigung oder Barrierefreiheit treffen.",
    schema,
    auszug,
    vorschau,
    ausfuehren,
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

fn schema() -> Value {
    let (ganz, ja, text) = (json!({"type": "integer"}), json!({"type": "boolean"}), json!({"type": "string"}));
    let objekt = |felder: Value| json!({"type": "object", "additionalProperties": false, "properties": felder});
    let wahl = |alle: Value| json!({"type": "string", "enum": alle});
    let angaben = objekt(json!({
        "wohnungen": ganz, "barrierefrei": ganz, "zimmer": ganz, "wohnflaeche": {"type": "number"}, "geschosse": ganz,
        "gelaende": wahl(json!(Gelaende::ALLE)), "bauweise": wahl(json!(Bauweise::ALLE)), "dach": wahl(json!(Dachform::ALLE)),
        "keller": ja, "aufzug": ja, "balkone": ja,
    }));
    let umfang = objekt(json!({
        "ausbau": ja, "erschliessung": ja, "freiflaechen": ja, "dach": ja, "gruendung": ja, "gelaende": ja,
        "geschosse": {"type": "array", "items": ganz},
    }));
    json!({"anyOf": [
        variante("vorgang", "erzeugen", &["beschreibung", "angaben"], json!({"beschreibung": text, "angaben": angaben})),
        variante("vorgang", "teile", &["beschreibung", "angaben", "gebaeude", "umfang"],
            json!({"beschreibung": text, "angaben": angaben, "gebaeude": wahl(json!(Typ::ALLE)), "umfang": umfang})),
    ]})
}

/// Der Agent erfährt nur, ob schon ein Haus steht. Der Rest bleibt hier.
fn auszug(p: &Plan) -> R<Value> {
    let geschosse = p.book.house.as_ref().map_or(1, |h| h.levels.len());
    Ok(if leeres_projekt(p) {
        json!({"projekt": "leer"})
    } else {
        json!({"projekt": "haus", "geschosse": liste((0..geschosse).map(|i| json!({"nr": i, "name": p.book.level_name(i)})), 600)})
    })
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let auftrag = Vorgang::aus_json(text)?;
    let v = auftrag.verstehen()?;
    let mut out = Vorschau::default();
    for (titel, wert, herkunft, angenommen) in verstanden(&v) {
        out.aenderungen.push(zeile(titel, None, Some(format!("{wert} · {herkunft}"))));
        if angenommen {
            out.unsicher.push(format!("{titel}: {wert}. {herkunft}"));
        }
    }
    out.unsicher.extend(v.offen.iter().cloned());
    let typen = match &auftrag {
        Vorgang::Erzeugen { .. } => Typ::ALLE.to_vec(),
        Vorgang::Teile { gebaeude, umfang, .. } => {
            let leer = leeres_projekt(p);
            if leer && !umfang.geschosse.is_empty() {
                return Err("Das Projekt ist noch leer. Einzelne Geschosse gibt es erst in einem vorhandenen Haus.".into());
            }
            if !leer && umfang.geschosse.is_empty() && !umfang.dach {
                return Err("Mindestens ein Geschoss oder das Dach nennen.".into());
            }
            vec![*gebaeude]
        }
    };
    for t in typen {
        let e = entwerfen(t, &v).map_err(|f| format!("{}: {f}", t.titel()))?;
        out.aenderungen.push(zeile(e.name.clone(), None, Some(e.kurz())));
        out.unsicher.extend(e.hinweise.iter().map(|h| format!("{}: {h}", t.titel())));
    }
    out.betroffen.push(match auftrag {
        Vorgang::Erzeugen { .. } => "Variantenvergleich".into(),
        Vorgang::Teile { .. } => "Entwurf".into(),
    });
    Ok(out)
}

fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    Vorgang::aus_json(text)?.ausfuehren(p)
}
