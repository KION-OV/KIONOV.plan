//! Schnee und Wind im Verzeichnis der Fachaufträge. Der Fachteil ist der
//! [`Auftrag`] selbst.
use super::{aufloesen, lage, landname, zahl, zonen, Auftrag, Klima, Standortlasten, R};
use crate::{
    agent::fachauftraege::{liste, rund, variante, zeile, Fachauftrag, Ruecknahme, Vorschau},
    app::Plan,
};
use serde_json::{json, Value};
use tragwerk::ueberschlag::standort::Zone;

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "standortlasten",
    titel: "Schnee und Wind am Standort",
    beschreibung: "Schneezone, Windzone und Umgebung des Hauses oder eigene Werte mit Quelle für den Überschlag festlegen.",
    anleitung: "Fachauftrag Schnee und Wind am Standort. „festlegen“ ersetzt die ganze Wahl, übernimm deshalb aus „wahl“ alles, was bleiben soll. „land“ ist das Kürzel aus zwei Großbuchstaben. Zonen und Umgebung gibt es nur für DE und IT, die Kürzel stehen in „daten“. „gelaende“ gilt nur in IT. Ein eigener Wert in kN/m² braucht eine „quelle“ und steht anstelle der Zone. Schnee ist die Last am Boden, Wind der Böenstaudruck.\nZone, Wert und Quelle müssen im Auftrag stehen. Leite eine Zone nie aus Koordinaten, Ortsnamen oder dem Gedächtnis ab, sondern frage nach. In Italien folgt die Zone aus der Provinz, wenn sie im Projekt steht. Die Meereshöhe kommt aus der Vermessung oder dem Gelände und lässt sich hier nicht ändern. Werte aus dem Tragwerksstand gehen vor. Genau ein Vorgang je Antwort. Das Ergebnis ist ein Überschlag und kein Nachweis.",
    schema,
    auszug,
    vorschau,
    ausfuehren,
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

fn schema() -> Value {
    let text = json!({"type": "string"});
    let eigen = json!({"type": "object", "additionalProperties": false, "required": ["wert", "quelle"],
        "properties": {"wert": {"type": "number"}, "quelle": text}});
    json!({"anyOf": [
        variante("vorgang", "festlegen", &["land"], json!({"land": text, "schneezone": text, "windzone": text,
            "gelaende": text, "schnee": eigen, "wind": eigen})),
        variante("vorgang", "loeschen", &[], json!({})),
    ]})
}

fn klima(p: &Plan, wahl: &Standortlasten) -> Klima {
    let mut book = p.book.clone();
    book.standortlasten = wahl.clone();
    let stand = super::super::projektlasten(&book).unwrap_or_default();
    aufloesen(&p.doc, &book, &stand)
}

fn auszug(p: &Plan) -> R<Value> {
    let liste_von = |z: &[Zone]| {
        liste(z.iter().map(|z| json!({"land": z.land, "kuerzel": z.code, "name": z.name})), 1200)
    };
    let wahl = &p.book.standortlasten;
    let k = klima(p, wahl);
    // Die Lage des Grundstücks verlässt den Rechner nicht.
    Ok(json!({
        "wahl": {"land": wahl.land, "schneezone": wahl.schneezone, "windzone": wahl.windzone,
            "gelaende": wahl.gelaende, "schnee": wahl.schnee, "wind": wahl.wind},
        "meereshoehe": lage(&p.doc, &p.book).hoehe.map(|h| rund(h.0)),
        "schnee_am_boden": k.boden.map(rund),
        "schnee_belegt": k.belegt,
        "offen": k.offen_dach.iter().chain(&k.offen).collect::<Vec<_>>(),
        "schneezonen": liste_von(&zonen::SCHNEEZONEN),
        "windzonen": liste_von(&zonen::WINDZONEN),
        "umgebungen": liste_von(&zonen::GELAENDE),
    }))
}

fn lesen(text: &str) -> R<Auftrag> {
    serde_json::from_str(text).map_err(|e| format!("Der Auftrag zu Schnee und Wind ist unlesbar: {e}"))
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let ort = lage(&p.doc, &p.book).ort;
    let (alt, neu) = (&p.book.standortlasten, lesen(text)?.wahl(ort)?);
    if *alt == neu {
        return Err("An Schnee und Wind ändert sich nichts.".into());
    }
    let (vorher, nachher) = (klima(p, alt), klima(p, &neu));
    let land = |w: &Standortlasten| (!w.land.is_empty()).then(|| landname(&w.land).to_owned());
    let boden = |k: &Klima| {
        let art = if k.belegt { "belegt" } else { "angenommen" };
        k.boden.map(|s| format!("{} kN/m², {art}", zahl(s, 2)))
    };
    let mut v = Vorschau { betroffen: vec!["Schnee und Wind im ganzen Projekt".into()], ..Default::default() };
    for (titel, a, b) in [
        ("Land", land(alt), land(&neu)),
        ("Schnee am Boden", boden(&vorher), boden(&nachher)),
        ("Herkunft Schnee", Some(vorher.schneetext.clone()), Some(nachher.schneetext.clone())),
        ("Wind", vorher.windtext.clone(), nachher.windtext.clone()),
    ] {
        if a != b {
            v.aenderungen.push(zeile(titel, a, b));
        }
    }
    if v.aenderungen.is_empty() {
        v.aenderungen.push(zeile("Wahl für den heutigen Ort", None, Some("bestätigt".into())));
    }
    if nachher.boden.is_none() {
        v.unsicher.push("Der Schnee steht schon im Tragwerksstand. Dieser Wert geht vor.".into());
    }
    v.unsicher.extend(nachher.offen_dach.into_iter().chain(nachher.offen));
    Ok(v)
}

fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    p.standortlasten_aendern(&lesen(text)?)
}
