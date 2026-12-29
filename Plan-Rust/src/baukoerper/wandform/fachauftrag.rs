//! BIM-46 · Wandform im Verzeichnis der Fachaufträge. Der Fachteil ist der
//! [`Auftrag`] selbst, die Übernahme derselbe Schritt wie in der Eingabemaske.
//! Nicht genannte Angaben einer Wand bleiben stehen.
use super::auftrag::{auszug as bestand, summen, Angabe, Auftrag, Bereich};
use super::*;
use crate::agent::fachauftraege::{liste, variante, Fachauftrag, Ruecknahme, Vorschau};
use crate::app::Plan;
use crate::trinkwasser::block::auftrag::{ergebnis, vergleiche, Eintrag};
use crate::werkbereich::ergaenzen::{ergaenzen, objekt};
use crate::werkbereich::{geaendert, offene_punkte, Fach};
use serde_json::{json, Value};

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "wandform",
    titel: "Wandform",
    beschreibung: "Eine Wand als Bogen führen, neigen, am Ende dicker, dünner, höher oder niedriger machen, unter einer Dachfläche enden lassen oder Laibungen aufweiten. Auch wieder gerade stellen. Die Vorschau nennt Volumen und beide Wandflächen.",
    anleitung: "Fachauftrag Wandform. Alle Maße in Metern. „stich“ ist die Pfeilhöhe des Bogens über der geraden Strecke von a nach b. „neigung“ ist der waagrechte Versatz je Meter Höhe, 0,1 sind 10 cm je Meter. Beide sind nach innen positiv und nach außen negativ, „innen“ im Auszug ist diese Richtung im Plan, y zeigt nach unten. „enddicke“ und „endhoehe“ gelten am Punkt b, am Punkt a bleiben Dicke und Höhe der Wand. „dach“ nennt die Dachfläche, unter der die Wand endet, mit senkrechtem „abstand“. „endhoehe“ und „dach“ schließen sich aus. „laibungen“ weiten die Außenöffnung gegenüber der Innenöffnung am Anfang und am Ende auf und stehen immer vollständig, wenn sich darin etwas ändert.\nDu nennst nur, was sich ändert. null löscht eine Angabe. „gerade“ löst Bogen, Neigung, Enden, Dachanschluss und Laibungen. Genau ein Vorgang und eine Wand je Antwort. Fehlen Maß, Richtung oder Wand im Auftrag, frage nach. Mengen rechnet das Programm, nenne sie nie selbst. „stellplaetze_bestaetigt“ setzt du nur, wenn der Auftrag die überdeckten Möbel ausdrücklich hinnimmt.",
    schema,
    auszug,
    vorschau,
    ausfuehren,
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

fn schema() -> Value {
    let (zahl, ganz) = (json!({"type": "number"}), json!({"type": "integer"}));
    let offen = json!({"type": ["number", "null"]});
    let mut dach = objekt(&["flaeche"], json!({"flaeche": {"type": "string"}, "abstand": zahl}));
    dach["type"] = json!(["object", "null"]);
    let laibung = objekt(&["oeffnung"], json!({"oeffnung": ganz, "anfang": zahl, "ende": zahl}));
    let angabe = objekt(
        &[],
        json!({"stich": zahl, "neigung": zahl, "enddicke": offen, "endhoehe": offen, "dach": dach,
            "laibungen": {"type": "array", "items": laibung}}),
    );
    let v = |wert: &str, noetig: &[&str], felder: Value| variante("vorgang", wert, noetig, felder);
    json!({"anyOf": [
        v("form", &["wand", "angabe"],
            json!({"wand": ganz, "angabe": angabe, "stellplaetze_bestaetigt": {"type": "boolean"}})),
        v("gerade", &["wand"], json!({"wand": ganz})),
    ]})
}

fn auszug(p: &Plan) -> R<Value> {
    let (waende, daecher) = bestand(&p.doc, &p.book);
    let offen = Bereich::bericht(&p.doc, &p.book).befunde;
    Ok(json!({
        "waende": liste(waende.into_iter(), 3000),
        "dachflaechen": liste(daecher.into_iter(), 700),
        "offen": liste(offen.iter().map(|b| json!(b.satz())), 400),
    }))
}

/// Liest den Fachteil und ergänzt ihn aus der vorhandenen Form.
fn lesen(b: &Book, text: &str) -> R<Auftrag> {
    let unlesbar = |e: serde_json::Error| format!("Der Auftrag ist unlesbar: {e}");
    let mut v: Value = serde_json::from_str(text).map_err(unlesbar)?;
    let alt = v["wand"].as_u64().and_then(|id| b.volumes.forms.0.get(&u32::try_from(id).ok()?));
    let alt = json!(alt.map(Angabe::aus).unwrap_or_default());
    if let Some(angabe) = v.get_mut("angabe").filter(|a| a.is_object()) {
        // Eine neue Oberkante ersetzt die bisherige.
        for (neu, weg) in [("endhoehe", "dach"), ("dach", "endhoehe")] {
            if angabe.get(neu).is_some_and(|x| !x.is_null()) && angabe.get(weg).is_none() {
                angabe[weg] = Value::Null;
            }
        }
        ergaenzen(angabe, &alt);
        if let Some(o) = angabe.as_object_mut() {
            o.retain(|_, x| !x.is_null());
        }
    }
    serde_json::from_value(v).map_err(unlesbar)
}

fn eintraege(d: &Doc, b: &Book) -> Vec<Eintrag> {
    let teile = Bereich::bericht(d, b).bauteile.into_iter();
    teile.map(|e| (e.kennung, e.titel, e.werte.join(" · "))).collect()
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let auftrag = lesen(&p.book, text)?;
    let (book, _) = auftrag.anwenden(&p.doc, &p.book)?;
    geaendert(p, &book)?;
    let (Auftrag::Form { wand, .. } | Auftrag::Gerade { wand }) = auftrag;
    let mut v = Vorschau::default();
    vergleiche(&mut v, &eintraege(&p.doc, &p.book), &eintraege(&p.doc, &book));
    v.betroffen = vec![format!("Wand {wand}")];
    let (alt, neu) = (summen(&p.doc, &p.book, wand), summen(&p.doc, &book, wand));
    let felder = [("Wandvolumen netto", "m³"), ("Wandfläche außen", "m²"), ("Wandfläche innen", "m²")];
    for (i, (titel, einheit)) in felder.into_iter().enumerate() {
        ergebnis(&mut v, titel, (alt.map(|x| x[i]), neu.map(|x| x[i])), einheit);
    }
    let befunde = Bereich::bericht(&p.doc, &book).befunde;
    let eigene: Vec<_> = befunde.into_iter().filter(|b| b.bauteil == wand.to_string()).collect();
    v.unsicher.extend(offene_punkte(&eigene));
    Ok(v)
}

fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    let auftrag = lesen(&p.book, text)?;
    crate::werkbereich::ausfuehren::<Bereich>(p, &auftrag)
}
