//! Übergabepakete im Verzeichnis der Fachaufträge. Der Fachteil ist der
//! [`Vorgang`] selbst. Ausgeben und freigeben kann der KI-Agent nicht.
use super::*;
use crate::agent::fachauftraege::{liste, variante, zeile, Fachauftrag, Ruecknahme, Vorschau};
use serde_json::{json, Value};

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "uebergabepakete",
    titel: "Übergabepakete",
    beschreibung: "Pläne, Mengen, Kosten und Freigaben für Genehmigung, Ausführung oder Bestand zusammenstellen und prüfen, was der Ausgabe entgegensteht.",
    anleitung: "Fachauftrag Übergabepakete. „zweck“ ist „genehmigung“, „ausfuehrung“ oder „bestand“. „zusammenstellen“ legt Blätter und Kostenstand fest. „blaetter“ enthält Nummern aus „planbuch“. Bleibt es weg, gelten die üblichen Blätter des Zwecks. „kostenstand“ ist ein Name aus „kostenstaende“. Gibt es mehrere und nennt der Auftrag keinen, frage nach. „pruefen“ ist eine Auskunft und nennt, was der Ausgabe entgegensteht. „entfernen“ löscht nur die Zusammenstellung. Ein Paket gibt immer eine Person in PLAN aus. Du gibst nichts frei und behauptest keine Freigabe. Kommt ein Fach im Projekt nicht vor, kann nur eine Person im Fenster „Übergabepakete“ begründen, dass es entfällt.",
    schema,
    auszug,
    vorschau,
    ausfuehren,
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

fn schema() -> Value {
    let zweck = json!({"type": "string", "enum": Zweck::ALLE.map(Zweck::kennung)});
    let text = json!({"type": "string"});
    let v = |wert: &str, noetig: &[&str], felder: Value| variante("vorgang", wert, noetig, felder);
    json!({"anyOf": [
        v("zusammenstellen", &["zweck", "kostenstand"],
            json!({"zweck": zweck, "blaetter": {"type": "array", "items": text}, "kostenstand": text})),
        v("entfernen", &["zweck"], json!({"zweck": zweck})),
        v("pruefen", &["zweck"], json!({"zweck": zweck})),
    ]})
}

/// Namen von Personen bleiben auf dem Rechner.
fn auszug(p: &Plan) -> R<Value> {
    let b = &p.book;
    let blatt = |x: Blattwahl| json!({"nr": x.nr, "name": x.name, "index": x.index, "ausfuehrungsplan": x.ausfuehrung});
    let pakete = b.uebergaben.pakete.iter();
    let pakete = pakete.map(|(z, x)| json!({"zweck": z.kennung(), "blaetter": liste(x.blaetter.iter().map(|n| json!(n)), 600), "kostenstand": x.kostenstand, "entfallen": x.entfallen.keys().map(|f| f.titel()).collect::<Vec<_>>()}));
    let letzte = b.sheets.letzte_ausgabe().ok();
    let ausgegeben = b.uebergaben.register.iter().rev().take(5);
    let ausgegeben = ausgegeben.map(|e| json!({"nummer": e.nummer, "zweck": e.zweck.kennung(), "ausgabe": e.ausgabe, "datum": e.datum}));
    Ok(json!({
        "planbuch": liste(b.sheets.blattwahl().into_iter().map(blatt), 2200),
        "letzte_ausgabe": letzte.map(|a| json!({"nummer": a.nummer, "datum": a.datum})),
        "kostenstaende": liste(kostenstaende(b).into_iter().map(|s| json!({"name": s.name, "datum": s.datum})), 900),
        "pakete": pakete.collect::<Vec<_>>(),
        "ausgegeben": ausgegeben.collect::<Vec<_>>(),
    }))
}

fn lesen(text: &str) -> R<Vorgang> {
    serde_json::from_str(text).map_err(|e| format!("Auftrag zum Übergabepaket unlesbar: {e}"))
}
fn pakettext(z: &Zusammenstellung) -> String {
    let mut t = format!("{} · Kostenstand „{}“", z.blaetter.join(", "), z.kostenstand);
    for f in z.entfallen.keys() {
        t.push_str(&format!(" · {} entfällt", f.titel()));
    }
    t
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let vorgang = lesen(text)?;
    let mut v = Vorschau::default();
    if let Vorgang::Pruefen { zweck } = vorgang {
        let e = pruefung::pruefen(&p.doc, &p.book, zweck)?;
        v.auskunft = true;
        v.betroffen.push(format!("Paket {}", zweck.titel()));
        v.aenderungen = e.punkte.iter().map(|x| zeile(x.art.titel(), None::<String>, Some(format!("{}. {}", x.text, x.ort.weg())))).collect();
        if v.aenderungen.is_empty() {
            v.aenderungen.push(zeile("Prüfung", None::<String>, Some("Alles vorhanden. Eine Person kann das Paket ausgeben.".to_owned())));
        }
        let entfallen = e.entfallen.iter().map(|x| zeile("Entfällt mit Begründung", None::<String>, Some(x.fach.titel().to_owned())));
        v.aenderungen.extend(entfallen);
        v.unsicher = e.hinweise;
        return Ok(v);
    }
    let (neu, _) = vorgang.anwenden(&p.book)?;
    let alt = &p.book.uebergaben;
    for z in Zweck::ALLE {
        let (war, wird) = (alt.pakete.get(&z), neu.pakete.get(&z));
        if war != wird {
            v.betroffen.push(format!("Paket {}", z.titel()));
            v.aenderungen.push(zeile(z.titel(), war.map(pakettext), wird.map(pakettext)));
        }
    }
    v.unsicher.push("Freigaben und Stände prüft PLAN erst mit „Paket prüfen“ und bei der Ausgabe.".into());
    Ok(v)
}
fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    lesen(text)?.ausfuehren(p)
}
