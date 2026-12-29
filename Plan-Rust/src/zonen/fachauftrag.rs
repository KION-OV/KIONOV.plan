//! Thermische Zonen im Verzeichnis der Fachaufträge. Der Fachteil ist der
//! [`Auftrag`] selbst, den auch das Fenster sendet.
use super::stand::{auswerten, Befund, Grenzart, Stufe, Zonenstand, Zonenwert};
use super::{zahl, Auftrag, Konditionierung, R};
use crate::agent::fachauftraege::{liste, rund, variante, zeile, Fachauftrag, Ruecknahme, Vorschau};
use crate::app::Plan;
use serde_json::{json, Value};
use std::collections::BTreeSet;

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "thermische_zonen",
    titel: "Thermische Zonen",
    beschreibung: "Räume zu beheizten, gekühlten und unbeheizten Zonen zusammenfassen, Heiz- und Kühlsollwerte je Zone und innere Lasten je Raum eingeben. Grenzflächen zu Außenluft, Erdreich, unbeheizten Räumen und Nachbarzonen ermittelt PLAN.",
    anleitung: "Fachauftrag Thermische Zonen. Steht „vorschlag“ auf true, sind noch keine Zonen gespeichert. „vorschlag_uebernehmen“ verteilt dann alle Räume ohne Zone nach Nutzung und Sollwert. „anlegen“ erzeugt eine Zone und ordnet gleich Räume zu, „zuordnen“ und „loesen“ ändern die Räume, „aendern“ setzt nur die genannten Angaben, „entfernen“ löst die Zone auf. „zone“ ist die Zahl „id“ aus „daten“ und gilt nur für gespeicherte Zonen. Ein Raum steht als „geschoss“, von unten ab 0, und „raum“ mit „nummer“ aus „daten“ oder „punkt“ mit x und y in Metern, y zeigt nach unten. Jeder Raum gehört höchstens zu einer Zone. Die Konditionierung gilt auch in Heizlast und Analyse. „heizsollwert“ und „kuehlsollwert“ in °C und „innere_last“ in W brauchen eine „quelle“ mit „titel“ und „stand“ aus dem Auftrag. Fehlt sie, frage nach und erfinde keine. Flächen, Volumen und Summen rechnet das Programm. Nenne keinen Energiebedarf und keine Kühllast.",
    schema,
    auszug,
    vorschau,
    ausfuehren,
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

fn schema() -> Value {
    let (zahl, text, ganz) = (json!({"type": "number"}), json!({"type": "string"}), json!({"type": "integer"}));
    let objekt = |noetig: &[&str], felder: Value| {
        json!({"type": "object", "additionalProperties": false, "required": noetig, "properties": felder})
    };
    let punkt = objekt(&["x", "y"], json!({"x": zahl, "y": zahl}));
    // Der innere Raumschlüssel steht nicht in den Daten für den Agenten.
    let ort = json!({"anyOf": [
        objekt(&["nummer"], json!({"nummer": text})),
        objekt(&["punkt"], json!({"punkt": punkt})),
    ]});
    let raum = objekt(&["geschoss", "raum"], json!({"geschoss": ganz, "raum": ort}));
    let raeume = json!({"type": "array", "items": raum});
    let quelle = objekt(&["titel", "stand"], json!({"titel": text, "stand": text}));
    let art = json!({"type": "string", "enum": Konditionierung::ALLE});
    let v = |name: &str, noetig: &[&str], felder: Value| variante("auftrag", name, noetig, felder);
    json!({"anyOf": [
        v("vorschlag_uebernehmen", &[], json!({})),
        v("anlegen", &["name", "konditionierung"], json!({"name": text, "konditionierung": art, "raeume": raeume})),
        v("aendern", &["zone"], json!({"zone": ganz, "name": text, "konditionierung": art})),
        v("entfernen", &["zone"], json!({"zone": ganz})),
        v("zuordnen", &["zone", "raeume"], json!({"zone": ganz, "raeume": raeume})),
        v("loesen", &["raeume"], json!({"raeume": raeume})),
        objekt(&["auftrag", "zone", "wert", "quelle"], json!({
            "auftrag": {"type": "string", "enum": ["heizsollwert", "kuehlsollwert"]},
            "zone": ganz, "wert": zahl, "quelle": quelle})),
        v("innere_last", &["raum", "wert", "quelle"], json!({"raum": raum, "wert": zahl, "quelle": quelle})),
        v("innere_last_entfernen", &["raum"], json!({"raum": raum})),
        v("anzeigen", &["sichtbar"], json!({"sichtbar": {"type": "boolean"}})),
    ]})
}

fn flaechen(z: &Zonenwert) -> Value {
    let paare = Grenzart::ALLE.into_iter().filter(|a| z.summen.art(*a) > 0.);
    Value::Object(paare.map(|a| (a.titel().to_owned(), json!(rund(z.summen.art(a))))).collect())
}
fn auszug(p: &Plan) -> R<Value> {
    let s = auswerten(&p.doc, &p.book)?;
    if s.raeume.is_empty() && p.book.zonen.liste.is_empty() {
        return Err("Im Projekt gibt es noch keinen geschlossenen Raum.".into());
    }
    let ebenen: BTreeSet<usize> = s.raeume.iter().map(|r| r.ix).collect();
    let ebenen = ebenen.into_iter().map(|ix| json!({"nr": ix, "name": p.book.level_name(ix)}));
    let zone = |z: &Zonenwert| {
        json!({"id": z.id, "name": z.name, "konditionierung": z.konditionierung, "heizen": z.soll.text(),
            "kuehlen": z.kuehlsoll.as_ref().map(|k| k.wert), "raeume": z.raeume.len(), "flaeche": rund(z.summen.flaeche),
            "volumen": rund(z.summen.volumen), "grenzen": flaechen(z), "innere_last": z.summen.last.map(rund)})
    };
    let mut raeume: Vec<usize> = (0..s.raeume.len()).collect();
    raeume.sort_by_key(|i| (s.raeume[*i].ix != p.book.index(), s.raeume[*i].ix));
    let raum = |i: usize| {
        let r = &s.raeume[i];
        json!({"geschoss": r.ix, "raum": r.name, "zone": s.raumzone(i).map(|z| z.id), "nutzung": r.nutzung,
            "innere_last": r.last.as_ref().map(|l| rund(l.last.wert)), "mitte": [rund(r.mitte.x), rund(r.mitte.y)]})
    };
    Ok(json!({
        "vorschlag": s.vorschlag,
        "ebenen": liste(ebenen, 300),
        "zonen": liste(s.zonen.iter().map(zone), 1100),
        "raeume": liste(raeume.into_iter().map(raum), 1300),
        "offen": liste(s.befunde.iter().filter(|b| b.stufe == Stufe::Offen).map(|b| json!(b.text)), 600),
    }))
}

/// Angaben einer Zone für den Vergleich.
fn werte(s: &Zonenstand, z: &Zonenwert) -> Vec<(String, String)> {
    let raeume: Vec<&str> = z.raeume.iter().map(|r| s.raeume[*r].name.as_str()).collect();
    let mut out = vec![
        ("Name".to_owned(), z.name.clone()),
        ("Konditionierung".into(), z.konditionierung.titel().into()),
        ("Heizsollwert".into(), z.soll.text()),
        ("Räume".into(), raeume.join(", ")),
        ("Fläche".into(), format!("{} m²", zahl(z.summen.flaeche, 2))),
    ];
    if let Some(k) = &z.kuehlsoll {
        out.push(("Kühlsollwert".into(), format!("{} °C, {}", super::vorschlag::grad(k.wert), k.quelle.text())));
    }
    if let Some(l) = z.summen.last {
        out.push(("Innere Lasten".into(), format!("{} W", zahl(l, 0))));
    }
    for a in Grenzart::ALLE {
        if z.summen.art(a) > 0. {
            out.push((format!("Fläche an {}", a.titel()), format!("{} m²", zahl(z.summen.art(a), 2))));
        }
    }
    out
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let auftrag = Auftrag::aus_json(text)?;
    let (neu, meldung) = auftrag.anwenden(&p.doc, &p.book)?;
    let (alt, ist) = (auswerten(&p.doc, &p.book)?, auswerten(&p.doc, &neu)?);
    let mut v = Vorschau::default();
    // Ein Vorschlag ist noch kein Stand, mit dem sich vergleichen lässt.
    let vorher: &[Zonenwert] = if alt.vorschlag { &[] } else { &alt.zonen };
    let nachher: &[Zonenwert] = if ist.vorschlag { &[] } else { &ist.zonen };
    let ids: BTreeSet<u32> = vorher.iter().chain(nachher).map(|z| z.id).collect();
    for id in ids {
        let finde = |s: &Zonenstand, zonen: &[Zonenwert]| {
            zonen.iter().find(|z| z.id == id).map(|z| (z.name.clone(), werte(s, z)))
        };
        let (a, b) = (finde(&alt, vorher), finde(&ist, nachher));
        let titel = b.as_ref().or(a.as_ref()).map_or_else(String::new, |z| z.0.clone());
        let (a, b) = (a.map(|z| z.1).unwrap_or_default(), b.map(|z| z.1).unwrap_or_default());
        let mut felder: Vec<&String> = Vec::new();
        for (f, _) in a.iter().chain(&b) {
            if !felder.contains(&f) {
                felder.push(f);
            }
        }
        let wert = |w: &[(String, String)], f: &str| w.iter().find(|(k, _)| k == f).map(|(_, t)| t.clone());
        let anfang = v.aenderungen.len();
        for f in felder {
            let (x, y) = (wert(&a, f), wert(&b, f));
            if x != y {
                v.aenderungen.push(zeile(format!("{titel} · {f}"), x, y));
            }
        }
        if v.aenderungen.len() > anfang {
            v.betroffen.push(titel);
        }
    }
    if let Auftrag::InnereLast { .. } | Auftrag::InnereLastEntfernen { .. } = &auftrag {
        for r in &ist.raeume {
            let last = |s: &Zonenstand| {
                let raum = s.raeume.iter().find(|x| x.key == r.key)?;
                raum.last.as_ref().map(|l| format!("{} W, {}", zahl(l.last.wert, 0), l.last.quelle.text()))
            };
            let (x, y) = (last(&alt), last(&ist));
            if x != y {
                v.aenderungen.push(zeile(format!("Raum {} · Innere Last", r.name), x, y));
                v.betroffen.push(format!("Raum {}", r.name));
            }
        }
    }
    if v.aenderungen.is_empty() {
        v.aenderungen.push(zeile("Thermische Zonen", None, Some(meldung)));
    }
    if v.betroffen.is_empty() {
        v.betroffen.push("Thermische Zonen".into());
    }
    // Nur was der Auftrag neu offen lässt.
    let bekannt = |b: &Befund| alt.befunde.iter().any(|x| x.text == b.text);
    let neue = ist.befunde.iter().filter(|b| b.stufe == Stufe::Offen && !bekannt(b));
    v.unsicher.extend(neue.take(8).map(|b| b.text.clone()));
    Ok(v)
}

fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    Auftrag::aus_json(text)?.ausfuehren(p)
}
