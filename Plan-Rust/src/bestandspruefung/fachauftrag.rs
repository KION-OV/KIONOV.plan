//! KI-10 · Eintrag der Bestandsprüfung ins Verzeichnis der Fachaufträge.
//! Ausgeführt werden die unveränderten Befehle aus [`super::befehl`].
use super::befehl::Befehl;
use super::*;
use crate::agent::fachauftraege::{
    liste, variante, zeile, Fachauftrag, Ruecknahme, Vorschau as Fachvorschau, LISTE_BYTES,
};
use crate::detailauftrag::Durch;
use serde_json::{json, Value};

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "bestandspruefung",
    titel: "Bestand prüfen",
    beschreibung: "Offene Maße im Bestand auflisten oder eine Kontrollmessung als Beleg eintragen. Planwerte bleiben unverändert.",
    anleitung: "Fachauftrag Bestandsprüfung. Alle Maße in Millimetern. „pruefen“ liefert nur eine Übersicht, „bauteile“ nennt zusätzliche Bauteile. „kontrollmessung“ trägt eine Messung als Beleg ein und ändert keinen Planwert. Messwert, Unsicherheit, Gerät und Beleg müssen im Auftrag stehen. Fehlt eines davon, frage nach. Übernimm nie den Planwert als Messwert. Die Laibungstiefe wird über die Wandstärke gemessen.",
    schema,
    auszug,
    vorschau,
    ausfuehren,
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

fn schema() -> Value {
    let zahl = json!({"type": "number"});
    json!({"anyOf": [
        variante("befehl", "pruefen", &[], json!({
            "bauteile": {"type": "array", "items": {"type": "integer"}}})),
        variante("befehl", "kontrollmessung",
            &["bauteil", "merkmal", "mm", "unsicherheit_mm", "geraet", "beleg"],
            json!({
                "bauteil": {"type": "integer"},
                "merkmal": {"type": "string",
                    "enum": ["wandstaerke", "laenge", "breite", "hoehe", "bruestung"]},
                "mm": zahl, "unsicherheit_mm": zahl,
                "geraet": {"type": "string", "enum": ["laser", "bandmass"]},
                "beleg": {"type": "string"}})),
    ]})
}

/// Offene Merkmale der Auswahl, ohne Auswahl die wichtigsten des Projekts.
/// Belegtexte und Fotos bleiben auf dem Rechner.
fn auszug(p: &Plan) -> R<Value> {
    let auswahl = p
        .sel
        .filter(|_| p.focus_selection)
        .filter(|id| find(&p.doc, *id).is_some_and(|i| !Merkmal::an(i.kind).is_empty()));
    let extra: Vec<u32> = auswahl.into_iter().collect();
    let bericht = pruefen(&p.doc, &p.book, &extra)?;
    let plan = |s: &Stelle| {
        bericht
            .vorschlaege
            .iter()
            .find(|v| v.stelle == *s)
            .and_then(|v| v.plan_mm)
    };
    let offen = bericht
        .luecken
        .iter()
        .filter(|l| auswahl.is_none_or(|id| l.stelle.bauteil == id))
        .map(|l| {
            json!({"bauteil": l.stelle.bauteil, "titel": l.titel, "merkmal": l.stelle.merkmal,
                "stand": l.stand, "plan_mm": plan(&l.stelle)})
        });
    Ok(json!({"auswahl": auswahl, "offene_merkmale": liste(offen, LISTE_BYTES)}))
}

/// Der Agent handelt immer als Agent und bringt keine eigene Marke mit. Sie
/// belegt die Vorschau und entsteht erst im Programm.
fn lesen(text: &str) -> R<Befehl> {
    match Befehl::aus_json(text)? {
        Befehl::Kontrollmessung(k) if k.marke.is_some() => {
            Err("Die Marke der Vorschau vergibt das Programm, nicht der Agent.".into())
        }
        Befehl::Kontrollmessung(mut k) => {
            k.durch = Durch::Agent;
            Ok(Befehl::Kontrollmessung(k))
        }
        b => Ok(b),
    }
}

fn vorschau(p: &Plan, text: &str) -> R<Fachvorschau> {
    let befehl = lesen(text)?;
    if let Befehl::Kontrollmessung(k) = &befehl {
        let folgen = p.kontrollmessung_vorschau(k)?;
        let teil = find(&p.doc, k.bauteil).map_or_else(String::new, bauteil);
        let titel = |v: &Option<Vorschlag>| v.as_ref().map(|v| v.stand.titel().to_owned());
        let mut out = Fachvorschau {
            betroffen: vec![teil.clone()],
            aenderungen: vec![zeile(
                format!("Messbeleg {teil} · {}", k.merkmal.name()),
                None,
                Some(format!("{} ± {} mm", zahl(k.mm), zahl(k.unsicherheit_mm))),
            )],
            unsicher: vec![format!(
                "Messwert und Beleg „{}“ stammen aus dem Auftrag. Bitte am Original prüfen.",
                k.beleg.trim()
            )],
            auskunft: false,
        };
        for a in &folgen.aenderungen {
            let Some(v) = a.nachher.as_ref().or(a.vorher.as_ref()) else {
                continue;
            };
            if !out.betroffen.contains(&v.bauteil) {
                out.betroffen.push(v.bauteil.clone());
            }
            out.aenderungen
                .push(zeile(v.titel(), titel(&a.vorher), titel(&a.nachher)));
        }
        return Ok(out);
    }
    if let Befehl::Pruefen { bauteile } = &befehl {
        let b = pruefen(&p.doc, &p.book, bauteile)?;
        let mut betroffen: Vec<String> = Vec::new();
        for v in b.vorschlaege.iter().filter(|v| v.stand.ungeklaert()) {
            if !betroffen.contains(&v.bauteil) {
                betroffen.push(v.bauteil.clone());
            }
        }
        let mut aenderungen = vec![zeile("Übersicht", None, Some(b.text()))];
        aenderungen.extend(b.luecken.iter().map(|l| {
            zeile(
                l.titel.clone(),
                None,
                Some(format!("{} · {}", l.stand.titel(), l.schritt)),
            )
        }));
        return Ok(Fachvorschau {
            betroffen,
            aenderungen,
            unsicher: b.hinweise,
            auskunft: true,
        });
    }
    Err("Diesen Befehl der Bestandsprüfung bietet der Agent nicht an.".into())
}

fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    let Befehl::Kontrollmessung(mut k) = lesen(text)? else {
        return Err("Die Übersicht ändert nichts. Es gibt nichts zu übernehmen.".into());
    };
    k.marke = Some(p.kontrollmessung_vorschau(&k)?.marke);
    p.kontrollmessung_uebernehmen(&k)?;
    let teil = find(&p.doc, k.bauteil).map_or_else(String::new, bauteil);
    Ok(format!(
        "Kontrollmessung {teil} · {} eingetragen",
        k.merkmal.name()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::fachauftraege::{
        probe::{self, Fall},
        pruefen as antwort_pruefen, Antwort,
    };
    use crate::kern::Pt;
    use eframe::egui::Context;

    fn plan() -> Box<Plan> {
        let wand = Item {
            id: 101,
            kind: Kind::Wall,
            a: Pt::new(0., 0.),
            b: Pt::new(6., 0.),
            thick: 0.24,
            height: 2.8,
            ..Item::default()
        };
        let mut p = Box::new(Plan::new(&Context::default()));
        p.load_project(Doc { items: vec![wand] }, Book::default(), "KI-10 Bestand");
        p
    }
    fn messung(bauteil: u32) -> Value {
        json!({"befehl": "kontrollmessung", "bauteil": bauteil, "merkmal": "wandstaerke",
            "mm": 300, "unsicherheit_mm": 2, "geraet": "laser", "beleg": "Blatt 4"})
    }

    #[test]
    fn agentenauftrag_von_der_antwort_bis_zur_ruecknahme() {
        let mut p = plan();
        let zeichnung = p.doc.clone();
        let v = probe::ablauf(
            &mut p,
            &Fall {
                fach: &FACHAUFTRAG,
                gut: messung(101),
                unbekannt: messung(999),
                stand: |p| pruefen(&p.doc, &p.book, &[101]).unwrap().stand,
            },
        );
        assert_eq!(v.betroffen[0], "Wand #101");
        assert!(v.unsicher[0].contains("Blatt 4"));
        assert_eq!(p.doc, zeichnung, "Der Planwert bleibt");
    }

    #[test]
    fn uebersicht_ist_eine_auskunft_und_die_marke_kommt_nie_vom_agenten() {
        let mut p = plan();
        let text = probe::antwort(
            &FACHAUFTRAG,
            &json!({"befehl": "pruefen", "bauteile": [101]}),
        );
        let Antwort::Vorschlag(v) = antwort_pruefen(&p, &FACHAUFTRAG, &text).unwrap() else {
            panic!("Übersicht erwartet");
        };
        assert!(v.vorschau.auskunft);
        assert_eq!(v.vorschau.betroffen, ["Wand #101"]);
        assert!(ausfuehren(&mut p, &v.json).is_err());

        let mut mit_marke = messung(101);
        mit_marke["marke"] = json!("abc");
        assert!(vorschau(&p, &mit_marke.to_string()).is_err());
        let mut von_hand = messung(101);
        von_hand["durch"] = json!("hand");
        let Befehl::Kontrollmessung(k) = lesen(&von_hand.to_string()).unwrap() else {
            panic!("Messung erwartet");
        };
        assert_eq!(k.durch, Durch::Agent);
    }
}
