//! KI-10 · Eintrag der Bewegungsflächen ins Verzeichnis der Fachaufträge.
//! Ausgeführt wird der unveränderte [`Auftrag`].
use super::geometrie::Kontakt;
use super::{Auftrag, Bewegungsflaeche, R};
use crate::agent::fachauftraege::{
    bauteile, liste, rund, variante, zeile, Fachauftrag, Ruecknahme, Vorschau,
};
use crate::app::Plan;
use crate::kern::Kind;
use serde_json::{json, Value};
use std::collections::BTreeSet;

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "bewegungsflaechen",
    titel: "Bewegungsflächen",
    beschreibung: "Bewegungsflächen an Türen, Möbeln oder frei im Raum anlegen, ändern, verschieben und entfernen. Das Maß und seine Quelle gibst du vor.",
    anleitung: "Fachauftrag Bewegungsflächen. Alle Längen in Metern. X nach rechts, Y nach unten. „ebene“ ist die Nummer aus „daten“. Bezug „tuer“ liegt vor einer Tür, „seite“ ist die Wandseite plus oder minus. Bezug „objekt“ liegt vor einem Einrichtungsgegenstand. „quer“ verschiebt entlang der Bezugskante, „vor“ ist der Abstand davor. „aendern“ ersetzt alle Angaben, übernimm deshalb unveränderte Werte aus „daten“. Das Maß muss im Auftrag stehen, sonst frage nach. Trage „quelle“ nur ein, wenn der Auftrag Beleg und Stand nennt, sonst lass sie weg und nenne das fehlende Dokument unter „unsicherheiten“. Triff keine Aussage zur Erfüllung einer Norm.",
    schema,
    auszug,
    vorschau,
    ausfuehren,
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

fn schema() -> Value {
    let zahl = json!({"type": "number"});
    let punkt = json!({"type": "object", "additionalProperties": false, "required": ["x", "y"],
        "properties": {"x": zahl, "y": zahl}});
    let form = json!({"anyOf": [
        variante("art", "rechteck", &["breite", "tiefe"], json!({"breite": zahl, "tiefe": zahl})),
        variante("art", "kreis", &["durchmesser"], json!({"durchmesser": zahl})),
    ]});
    let bezug = json!({"anyOf": [
        variante("an", "frei", &["mitte"], json!({"mitte": punkt})),
        variante("an", "tuer", &["tuer", "seite"], json!({"tuer": {"type": "integer"},
            "seite": {"type": "string", "enum": ["plus", "minus"]}, "quer": zahl, "vor": zahl})),
        variante("an", "objekt", &["objekt"], json!({"objekt": {"type": "string"},
            "quer": zahl, "vor": zahl})),
    ]});
    let angaben = json!({"type": "object", "additionalProperties": false,
        "required": ["form", "bezug"],
        "properties": {"name": {"type": "string"}, "form": form, "bezug": bezug, "drehung": zahl,
            "quelle": {"type": "object", "additionalProperties": false,
                "required": ["beleg", "stand"],
                "properties": {"beleg": {"type": "string"}, "stand": {"type": "string"}}}}});
    let nr = json!({"type": "integer"});
    json!({"anyOf": [
        variante("auftrag", "anlegen", &["ebene", "angaben"], json!({"ebene": nr, "angaben": angaben})),
        variante("auftrag", "aendern", &["flaeche", "angaben"], json!({"flaeche": nr, "angaben": angaben})),
        variante("auftrag", "verschieben", &["flaeche", "mitte"], json!({"flaeche": nr, "mitte": punkt})),
        variante("auftrag", "entfernen", &["flaeche"], json!({"flaeche": nr})),
    ]})
}

/// Türen, Einrichtung und vorhandene Flächen des aktiven Geschosses.
fn auszug(p: &Plan) -> R<Value> {
    let ix = p.book.index();
    let tueren = bauteile(p, |i| i.kind == Kind::Door).into_iter().map(|t| {
        json!({"tuer": t.id, "breite": rund(t.a.dist(t.b)),
            "mitte": {"x": rund((t.a.x + t.b.x) / 2.), "y": rund((t.a.y + t.b.y) / 2.)}})
    });
    let moebel = p.book.volumes.furniture.iter();
    let objekte = moebel
        .filter(|m| m.ix(&p.book) == Some(ix))
        .map(|m| json!({"objekt": m.id, "art": m.name()}));
    let flaechen = p.book.barrierefrei.liste.values();
    let flaechen = flaechen
        .filter(|f| f.ix(&p.book) == Some(ix))
        .map(|f| json!({"flaeche": f.id, "angaben": f.angaben}));
    Ok(json!({
        "ebene": ix,
        "tueren": liste(tueren, 1000),
        "objekte": liste(objekte, 800),
        "bewegungsflaechen": liste(flaechen, 1400),
    }))
}

fn beschreibung(f: &Bewegungsflaeche) -> String {
    let q = &f.angaben.quelle;
    format!(
        "{} · Mitte {} / {} m · Drehung {}° · Quelle {}",
        f.angaben.form.text(),
        super::komma(f.zuletzt.x, 2),
        super::komma(f.zuletzt.y, 2),
        super::komma(f.angaben.drehung, 1),
        if q.belegt() {
            format!("{}, {}", q.beleg.trim(), q.stand.trim())
        } else {
            "offen".into()
        }
    )
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let auftrag = Auftrag::aus_json(text)?;
    let (neu, _) = auftrag.anwenden(&p.doc, &p.book)?;
    let alt = &p.book.barrierefrei;
    let mut v = Vorschau::default();
    let alle: BTreeSet<u32> = alt.liste.keys().chain(neu.liste.keys()).copied().collect();
    for id in alle {
        let (x, y) = (alt.liste.get(&id), neu.liste.get(&id));
        let Some(f) = y.or(x).filter(|_| x != y) else {
            continue;
        };
        v.betroffen.push(f.titel());
        v.aenderungen
            .push(zeile(f.titel(), x.map(beschreibung), y.map(beschreibung)));
        if y.is_some_and(|f| !f.angaben.quelle.belegt()) {
            v.unsicher
                .push("Für das Maß fehlt eine Quelle mit Stand.".into());
        }
    }
    if let Some(e) = auftrag.vorschau(&p.doc, &p.book)? {
        let schnitte = e
            .treffer
            .iter()
            .filter(|t| t.kontakt == Kontakt::Ueberschneidung);
        for t in schnitte {
            let teil = format!("{} {}", t.art.titel(), t.id);
            v.aenderungen.push(zeile(
                format!("Überschneidung mit {teil}"),
                None,
                Some(format!("{} m²", super::komma(t.flaeche, 3))),
            ));
            v.betroffen.push(teil);
        }
    }
    Ok(v)
}

fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    let auftrag = Auftrag::aus_json(text)?;
    let (_, meldung) = auftrag.anwenden(&p.doc, &p.book)?;
    auftrag.ausfuehren(p)?;
    Ok(meldung)
}

#[cfg(test)]
mod tests {
    use super::super::tests::{doc, TUER};
    use super::*;
    use crate::agent::fachauftraege::probe::{self, Fall};
    use crate::detail::Book;
    use eframe::egui::Context;

    fn plan() -> Box<Plan> {
        let mut p = Box::new(Plan::new(&Context::default()));
        p.load_project(doc(false), Book::default(), "KI-10 Bewegungsfläche");
        p
    }
    fn anlegen(tuer: u32) -> Value {
        json!({"auftrag": "anlegen", "ebene": 0, "angaben": {
            "form": {"art": "rechteck", "breite": 1.5, "tiefe": 1.5},
            "bezug": {"an": "tuer", "tuer": tuer, "seite": "plus"}}})
    }

    #[test]
    fn agentenauftrag_von_der_antwort_bis_zur_ruecknahme() {
        let mut p = plan();
        let v = probe::ablauf(
            &mut p,
            &Fall {
                fach: &FACHAUFTRAG,
                gut: anlegen(TUER),
                unbekannt: anlegen(99),
                stand: |p| p.book.barrierefrei.clone(),
            },
        );
        assert!(v.betroffen.iter().any(|t| t == "BF-01"), "{v:?}");
        // Die Tür öffnet in die Fläche, die Quelle fehlt. Beides steht da.
        assert!(v
            .aenderungen
            .iter()
            .any(|z| z.titel.starts_with("Überschneidung mit")));
        assert!(v.unsicher.iter().any(|t| t.contains("Quelle")));
    }

    #[test]
    fn auszug_nennt_nur_tueren_objekte_und_flaechen() {
        let mut p = plan();
        ausfuehren(&mut p, &anlegen(TUER).to_string()).unwrap();
        let a = auszug(&p).unwrap();
        assert_eq!(a["tueren"][0]["tuer"], TUER);
        assert_eq!(a["bewegungsflaechen"][0]["flaeche"], 1);
        assert_eq!(a.as_object().unwrap().len(), 4);
    }
}
