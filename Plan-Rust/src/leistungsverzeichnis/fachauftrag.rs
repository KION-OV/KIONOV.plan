//! Leistungsverzeichnis im Verzeichnis der Fachaufträge. Der Fachteil ist der
//! [`Auftrag`] selbst.
use super::auftrag::{Auftrag, R};
use super::{Gewerk, Position};
use crate::{
    agent::fachauftraege::{liste, rund, variante, zeile, Fachauftrag, Ruecknahme, Vorschau},
    app::Plan,
    bestand::ansicht::heute,
    mitrechnung::kosten::{geld, katalog},
};
use serde_json::{json, Value};

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "leistungsverzeichnis",
    titel: "Leistungsverzeichnis",
    beschreibung: "Positionen mit eigenem Kurz- und Langtext versehen, einem Gewerk zuweisen und Stände der Mengen und Beträge festhalten oder löschen.",
    anleitung: "Fachauftrag Leistungsverzeichnis. „position“ ist der „schluessel“ aus „daten“, unverändert übernommen. „text“ setzt Kurztext (eine Zeile, höchstens 200 Zeichen) und Langtext. Ein fehlendes Feld bleibt, wie es ist, ein leerer Text stellt den Vorschlag wieder her. „gewerk“ hängt die Position um, ohne Angabe gilt wieder der Vorschlag. „stand_festhalten“ merkt sich die heutigen Mengen und Beträge unter einem neuen Namen, „stand_loeschen“ entfernt einen Stand. Mengen, Abzüge und Beträge rechnet das Programm aus dem Modell. Sie lassen sich hier nicht ändern. Preise ändert der Fachauftrag Baukosten. Schreibe keine Texte aus einem Preisverzeichnis oder einer Norm aus dem Gedächtnis und behaupte keine Eigenschaften, die nicht im Auftrag stehen. Genau ein Vorgang je Antwort.",
    schema,
    auszug,
    vorschau,
    ausfuehren,
    stand: Some(stand),
    ruecknahme: Ruecknahme::Verlauf,
};

fn schema() -> Value {
    let text = json!({"type": "string"});
    let v = |wert: &str, noetig: &[&str], felder: Value| variante("vorgang", wert, noetig, felder);
    json!({"anyOf": [
        v("text", &["position"], json!({"position": text, "kurztext": text, "langtext": text})),
        v("gewerk", &["position"], json!({"position": text, "gewerk": {"type": "string", "enum": Gewerk::ALLE}})),
        v("stand_festhalten", &["name"], json!({"name": text})),
        v("stand_loeschen", &["name"], json!({"name": text})),
    ]})
}

/// Das Preisverzeichnis gehört nicht zum Projekt, bestimmt aber die Positionen.
fn stand(p: &Plan) -> R<String> {
    Ok(katalog::fuer(&p.book).map_or(String::new(), |k| k.kopf.inhalt.clone()))
}

/// Amtliche Texte bleiben auf dem Rechner.
fn auszug(p: &Plan) -> R<Value> {
    let v = p.leistungsverzeichnis();
    if v.positionen.is_empty() {
        return Err("Das Leistungsverzeichnis hat noch keine Positionen. Zuerst Bauteile zeichnen.".into());
    }
    let position = |q: &Position| {
        json!({"schluessel": q.schluessel, "nummer": q.nummer, "gewerk": q.gewerk, "kurztext": q.kurztext,
            "eigener_text": q.text_eigen(), "menge": q.menge.map(rund), "einheit": q.einheit,
            "bauteile": q.ansaetze.len(), "ohne_betrag": q.offene()})
    };
    let staende = p.book.costs.leistungen.staende.iter().map(|s| json!({"name": s.name, "datum": s.datum}));
    Ok(json!({
        "positionen": liste(v.positionen.iter().map(position), 3300),
        "staende": liste(staende, 500),
        "umfang": v.haus,
    }))
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let a = Auftrag::aus_json(text)?;
    let v = p.leistungsverzeichnis();
    let datum = heute();
    let neu = a.anwenden(&p.book, &v, &datum)?;
    let mut out = Vorschau::default();
    match &a {
        Auftrag::Text { position, .. } | Auftrag::Gewerk { position, .. } => {
            let grund = super::angaben::grundschluessel(position);
            let angabe = |b: &crate::detail::Book| b.costs.leistungen.positionen.get(grund).cloned().unwrap_or_default();
            let (x, y) = (angabe(&p.book), angabe(&neu));
            let q = v.position(position);
            out.betroffen.push(match q {
                Some(q) => format!("Position {} · {}", q.nummer, q.kurztext),
                None => "Position ohne Bauteile im heutigen Modell".into(),
            });
            let vorgabe = q.map(|q| q.vorgabe.clone());
            if x.kurztext != y.kurztext {
                out.aenderungen.push(zeile("Kurztext", x.kurztext.or(vorgabe.clone()), y.kurztext.or(vorgabe)));
            }
            if x.langtext != y.langtext {
                out.aenderungen.push(zeile("Langtext", x.langtext, y.langtext));
            }
            if x.gewerk != y.gewerk {
                let titel = |g: Option<Gewerk>| Some(g.map_or("Vorschlag der App", Gewerk::titel).to_owned());
                out.aenderungen.push(zeile("Gewerk", titel(x.gewerk), titel(y.gewerk)));
            }
        }
        Auftrag::StandFesthalten { name } => {
            out.betroffen.push(format!("Leistungsverzeichnis, {} Positionen", v.positionen.len()));
            out.aenderungen.push(zeile("Stand", None, Some(format!("{}, {datum}", name.trim()))));
            out.aenderungen.push(zeile("Baukosten netto", None, Some(geld(v.netto))));
            if v.offen() > 0 {
                out.unsicher.push(format!("{} Positionen haben noch keinen vollständigen Betrag.", v.offen()));
            }
        }
        Auftrag::StandLoeschen { name } => {
            out.betroffen.push(format!("Stand „{}“", name.trim()));
            let datum = p.book.costs.leistungen.stand(name.trim()).map(|s| format!("{}, {}", s.name, s.datum));
            out.aenderungen.push(zeile("Stand", datum, None));
        }
    }
    Ok(out)
}

fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    Auftrag::aus_json(text)?.ausfuehren(p)
}
