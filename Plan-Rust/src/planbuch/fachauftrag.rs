//! PLN-05 · Planbuch im Verzeichnis der Fachaufträge. Der Fachteil ist der
//! [`Auftrag`] selbst, die Vorschau rechnet ihn vollständig durch.
use super::{abwicklung, layout, Auftrag, Sheets};
use crate::agent::fachauftraege::{liste, variante, zeile, Fachauftrag, Ruecknahme, Vorschau};
use crate::app::Plan;
use crate::ausfuehrung::werkblatt::{gegenstaende, Auswahl}; // PLN-16
use serde_json::{json, Value};

type R<T> = Result<T, String>;

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "planbuch",
    titel: "Abgeleitete Pläne",
    beschreibung: "Lageplan, Grundrisse, Schnitte, vier Ansichten und Wandabwicklungen aus dem heutigen Modell ableiten. Werkblätter 1:20 für Fenster, Türen, Treppen und Bäder anlegen. Nach einer Modelländerung veraltete Blätter nachführen.",
    anleitung: "Fachauftrag Planbuch. „ableiten“ legt den ganzen Plansatz an und hält dafür den heutigen Modellstand fest. Mit „raum“ kommt die Wandabwicklung dieses Raums dazu. „abwicklung“ legt nur die Abwicklung eines Raums an. Räume mit ihrem Schlüssel aus „raeume“ nennen. „werkblaetter“ legt Werkblätter 1:20 an, „auswahl“ ist fenster, tueren, treppen oder baeder. Gleiche Fenster und gleiche Türen stehen gemeinsam auf einem Blatt. Ohne „gegenstand“ entstehen alle, die noch fehlen, sonst nur das genannte aus „werkblaetter“ im Auszug, bei Fenstern und Türen auch mit einer Nummer wie F-01. „nachfuehren“ hebt abgeleitete Blätter auf den heutigen Modellstand, ohne „blaetter“ alle. Vorhandene Blätter bleiben erhalten. Blattnummern genau so nennen wie in „blaetter“. Ist unklar, welcher Raum gemeint ist, frage nach. Für einen Schnitt muss es im Modell eine Schnittlinie geben. „aenderungstext“ setzt den Kurztext, der bei der nächsten Ausgabe im Plankopf steht, höchstens 80 Zeichen. Was sich seit der letzten Ausgabe geändert hat, steht je Blatt in „seit_ausgabe“. Ausgeben, prüfen und freigeben kann nur eine Person im Planbuch. Dafür gibt es keinen Auftrag, biete es nicht an und nenne keine Person als Prüfer. Genau ein Auftrag je Antwort. Die Blätter sind Entwürfe ohne Ausführungsfreigabe.",
    schema,
    auszug,
    vorschau,
    ausfuehren,
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

fn schema() -> Value {
    let text = json!({ "type": "string" });
    let namen = json!({ "type": "array", "items": text });
    let v = |wert: &str, noetig: &[&str], felder: Value| variante("auftrag", wert, noetig, felder);
    json!({"anyOf": [
        v("ableiten", &[], json!({ "raum": text })),
        v("abwicklung", &["raum"], json!({ "raum": text })),
        v("werkblaetter", &["auswahl"], json!({ // PLN-16
            "auswahl": { "type": "string", "enum": Auswahl::ALLE.map(Auswahl::schluessel) },
            "gegenstand": text,
        })),
        v("nachfuehren", &[], json!({ "blaetter": namen })),
        v("aenderungstext", &["blatt", "text"], json!({ "blatt": text, "text": text })), // PLN-11
    ]})
}
/// Lage eines Blatts in Worten.
fn lage(p: &Plan, s: &Sheets, i: usize) -> R<String> {
    let Some(nr) = s.pages[i].stand else { return Ok("folgt laufend dem Modell".into()) };
    let l = layout::compose(&p.doc, &p.book, s, i)?;
    Ok(if l.veraltet.is_empty() && !l.ohne_stand {
        format!("aktuell, Modellstand {nr:02}")
    } else {
        format!("veraltet, Modellstand {nr:02}")
    })
}
/// PLN-11: Was sich seit der letzten Ausgabe geändert hat, in Worten.
fn seit_ausgabe(p: &Plan, s: &Sheets, i: usize) -> R<String> {
    let l = layout::compose(&p.doc, &p.book, s, i)?;
    let was: Vec<_> = l.abgleich.was.iter().map(|(a, t)| format!("{a} · {t}")).collect();
    let ausgegeben = s.last.as_ref().is_some_and(|l| l.hat(&s.pages[i].nr));
    Ok(match (ausgegeben, was.is_empty()) {
        (false, _) => "noch nicht ausgegeben".into(),
        (_, true) => "Inhalt unverändert".into(),
        _ => was.join("; ").chars().take(160).collect(),
    })
}
fn auszug(p: &Plan) -> R<Value> {
    let s = &p.book.sheets;
    let blaetter = (0..s.pages.len())
        .map(|i| {
            let b = &s.pages[i];
            let mut v = json!({ "nr": b.nr, "name": b.name, "index": b.index, "stand": lage(p, s, i)?, "seit_ausgabe": seit_ausgabe(p, s, i)? });
            if !b.aenderung.is_empty() {
                v["kurztext"] = b.aenderung.clone().into();
            }
            Ok(v)
        })
        .collect::<R<Vec<_>>>()?;
    let raeume = abwicklung::raeume(&p.doc, &p.book);
    let raeume = raeume.iter().map(|r| json!({ "raum": r.key, "bezeichnung": r.label, "geschoss": p.book.level_name(r.ix) }));
    // PLN-16
    let werkblaetter: serde_json::Map<String, Value> = Auswahl::ALLE
        .into_iter()
        .map(|a| {
            let namen = gegenstaende(&p.doc, &p.book, a);
            let namen = namen.iter().map(|g| json!({ "gegenstand": g.objekt, "name": g.name }));
            (a.schluessel().to_owned(), liste(namen, 900))
        })
        .collect();
    Ok(json!({
        "werkblaetter": werkblaetter,
        "blaetter": liste(blaetter.into_iter(), 2600),
        "raeume": liste(raeume, 2400),
        "schnittlinie_a": p.book.section.is_some(),
        "weitere_schnittlinien": p.book.section_lines.keys().collect::<Vec<_>>(),
    }))
}
fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let (neu, satz) = Auftrag::aus_json(text)?.anwenden(&p.doc, &p.book)?;
    let (alt, neu) = (&p.book.sheets, &neu.sheets);
    let mut v = Vorschau::default();
    for i in 0..neu.pages.len() {
        let blatt = &neu.pages[i];
        let vorher = match alt.pages.iter().position(|q| q.nr == blatt.nr) {
            Some(j) => Some(lage(p, alt, j)?),
            None => None,
        };
        let nachher = lage(p, neu, i)?;
        // PLN-11: Kurztext für den Plankopf.
        let text = |s: &Sheets| s.pages.iter().find(|q| q.nr == blatt.nr).map(|q| q.aenderung.clone()).filter(|t| !t.is_empty());
        if text(alt) != text(neu) {
            v.aenderungen.push(zeile(format!("{} · Kurztext der Änderung", blatt.nr), text(alt), text(neu)));
            v.betroffen.push(format!("Blatt {}", blatt.nr));
        }
        if vorher.as_ref() != Some(&nachher) {
            v.aenderungen.push(zeile(format!("{} · {}", blatt.nr, blatt.name), vorher, Some(nachher)));
            v.betroffen.push(format!("Blatt {}", blatt.nr));
        }
        v.unsicher.extend(layout::compose(&p.doc, &p.book, neu, i)?.errors);
    }
    if v.betroffen.is_empty() {
        v.betroffen.push(satz);
    }
    Ok(v)
}
fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    Auftrag::aus_json(text)?.ausfuehren(p)
}
