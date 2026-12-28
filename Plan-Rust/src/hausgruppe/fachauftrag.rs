//! KI-10 · Häuser und Gebäudefugen im Verzeichnis der Fachaufträge. Der
//! Fachteil ist der [`Vorgang`] selbst. Fehlende Maße werden benannt und nicht
//! angenommen.
use super::*;
use crate::agent::fachauftraege::{liste, rund, variante, Fachauftrag, Ruecknahme, Vorschau};
use crate::app::Plan;
use crate::trinkwasser::block::auftrag::{ergebnis, vergleiche, Eintrag};
use serde_json::{json, Value};

/// Hinweise, die einzeln in der Vorschau stehen.
const EINZELN: usize = 8;

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "hausgruppe",
    titel: "Häuser und Gebäudefugen",
    beschreibung: "Aus einem Haus eine Reihe oder ein Doppelhaus machen, Häuser hinzufügen, verschieben, drehen, in der Höhe versetzen oder entfernen und Haustrennwände mit Gebäudefuge festlegen. Die Vorschau nennt neue Mengen, Überschneidungen und offene Angaben.",
    anleitung: "Fachauftrag Häuser und Gebäudefugen. Alle Maße in Metern, y zeigt im Plan nach unten, Drehung in Grad gegen den Uhrzeigersinn. Das erste Haus ist das Bezugshaus und liegt fest im Nullpunkt. „reihe“ macht aus dem einzigen Haus des Projekts eine Reihe nach rechts: „anzahl“ zählt das vorhandene Haus mit, „muster“ ist „gleich“ oder „gespiegelt“ (jedes zweite Haus gespiegelt, zwei Häuser sind ein Doppelhaus), „hoehen“ nennt die Höhe des zweiten, dritten … Hauses über dem ersten. „schale“ ist die Dicke der Wand je Haus, ohne Angabe bleibt die Außenwand. „art“ ist „zweischalig“ mit „fuge“ größer null oder „einschalig“ mit „fuge“ gleich 0. „hinzufuegen“ setzt ein Haus an eine freie Stelle, mit „vorbild“ als Kopie. „setzen“ ändert nur die genannten Angaben eines Hauses. „fuge“ legt die Trennung zwischen zwei Häusern fest und rückt das zweite auf den Abstand. „entfernen“ löscht ein Haus, das gerade nicht bearbeitet wird. Fugenbreite, Füllung und Schalendicke müssen im Auftrag stehen, sonst frage nach. Trage keine üblichen Werte ein. Wände, Fenster und Räume eines Hauses gehören nicht hierher. Genau ein Vorgang je Antwort. Keine Aussage zu Schallschutz, Brandschutz oder Nachweis.",
    schema,
    auszug,
    vorschau,
    ausfuehren,
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

fn schema() -> Value {
    let (zahl, nr) = (json!({"type": "number"}), json!({"type": "integer"}));
    let (text, ja) = (json!({"type": "string"}), json!({"type": "boolean"}));
    let punkt = json!({"type": "object", "additionalProperties": false,
        "required": ["x", "y"], "properties": {"x": zahl, "y": zahl}});
    let art = json!({"type": "string", "enum": ["zweischalig", "einschalig"]});
    let muster = json!({"type": "string", "enum": ["gleich", "gespiegelt"]});
    let v = |wert: &str, noetig: &[&str], felder: Value| variante("vorgang", wert, noetig, felder);
    json!({"anyOf": [
        v("reihe", &["anzahl", "muster", "art", "fuge"], json!({"anzahl": nr, "muster": muster, "art": art,
            "fuge": zahl, "schale": zahl, "hoehen": {"type": "array", "items": zahl}, "stoff": text})),
        v("hinzufuegen", &["lage"], json!({"vorbild": text, "gespiegelt": ja, "name": text,
            "lage": punkt, "drehung": zahl, "hoehe": zahl})),
        v("setzen", &["haus"], json!({"haus": text, "name": text, "lage": punkt,
            "drehung": zahl, "hoehe": zahl, "beheizt": ja})),
        v("fuge", &["a", "b", "art", "breite"], json!({"a": text, "b": text, "art": art,
            "breite": zahl, "stoff": text})),
        v("fuge_entfernen", &["fuge"], json!({"fuge": text})),
        v("entfernen", &["haus"], json!({"haus": text})),
    ]})
}

fn auszug(p: &Plan) -> R<Value> {
    let b = &p.book;
    let punkt = |p: Pt| json!({"x": rund(p.x), "y": rund(p.y)});
    let g = &b.hausgruppe;
    if g.is_empty() {
        let breite = fuge::breite(&p.doc, b).map(|(lo, hi)| rund(hi - lo));
        return Ok(json!({"haeuser": [], "hinweis": "Das Projekt hat ein Haus.", "hausbreite": breite}));
    }
    let haeuser = g.haeuser.iter().map(|h| {
        let (d, x) = inhalt(&p.doc, b, h);
        json!({"haus": h.kennung, "name": h.name, "lage": punkt(h.lage), "drehung": rund(h.drehung),
            "hoehe": rund(h.hoehe), "beheizt": h.beheizt, "in_zeichnung": h.inhalt.is_none(),
            "breite": fuge::breite(d, x).map(|(lo, hi)| rund(hi - lo)),
            "geschosse": x.house.as_ref().map_or(1, |h| h.levels.len())})
    });
    let stand = p.hausgruppe_stand();
    let fugen = stand.messungen.iter().map(|(f, m)| {
        json!({"fuge": f.kennung, "a": f.a, "b": f.b, "art": f.art.titel(), "breite": rund(f.breite),
            "stoff": f.stoff, "flaeche": rund(m.flaeche())})
    });
    Ok(json!({
        "haeuser": liste(haeuser, 3000),
        "fugen": liste(fugen, 1200),
        "befunde": liste(vorgang::befunde(&p.doc, b).into_iter().map(Value::from), 800),
    }))
}

/// Nennt fehlende Angaben, bevor der Vorgang gelesen wird.
fn lesen(text: &str) -> R<Vorgang> {
    let v: Value = serde_json::from_str(text).map_err(|e| format!("Vorgang zu den Häusern unlesbar: {e}"))?;
    let felder: &[(&str, &str)] = match v["vorgang"].as_str() {
        Some("reihe") => &[("anzahl", "Anzahl der Häuser"), ("fuge", "Breite der Gebäudefuge")],
        Some("hinzufuegen") => &[("lage", "Lage des Hauses")],
        Some("setzen" | "entfernen") => &[("haus", "Haus")],
        Some("fuge") => &[("a", "erstes Haus"), ("b", "zweites Haus"), ("breite", "Breite der Gebäudefuge")],
        Some("fuge_entfernen") => &[("fuge", "Gebäudefuge")],
        _ => &[],
    };
    let fehlt: Vec<&str> = felder.iter().filter(|f| v[f.0].is_null()).map(|f| f.1).collect();
    if fehlt.is_empty() {
        Vorgang::aus_json(text)
    } else {
        Err(format!("Im Auftrag fehlt: {}. Bitte ergänzen.", fehlt.join(", ")))
    }
}

fn eintraege(b: &Book) -> Vec<Eintrag> {
    let g = &b.hausgruppe;
    let m = |v: f64| format!("{:.2}", v).replace('.', ",");
    let name = |k: &str| g.haus(k).map_or("fehlt", |h| h.name.as_str());
    let haus = |h: &Haus| {
        let mut t = format!("x {} m, y {} m, Höhe {} m", m(h.lage.x), m(h.lage.y), m(h.hoehe));
        if h.drehung != 0. {
            t += &format!(", gedreht um {}°", m(h.drehung));
        }
        if h.vorbild.as_ref().is_some_and(|v| v.gespiegelt) {
            t += ", gespiegelt";
        }
        if !h.beheizt {
            t += ", unbeheizt";
        }
        (h.kennung.clone(), h.name.clone(), t)
    };
    let fuge = |f: &Fuge| {
        let stoff = if f.stoff.is_empty() { "Füllung offen" } else { f.stoff.as_str() };
        let text = match f.art {
            Art::Zweischalig => format!("zweischalig, {} mm, {stoff}", (f.breite * 1000.).round()),
            Art::Einschalig => "einschalig, gemeinsame Wand".into(),
        };
        (f.kennung.clone(), format!("Haustrennwand {} · {}", name(&f.a), name(&f.b)), text)
    };
    g.haeuser.iter().map(haus).chain(g.fugen.iter().map(fuge)).collect()
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let w = p.hausgruppe_pruefen(&lesen(text)?)?;
    let mut v = Vorschau::default();
    vergleiche(&mut v, &eintraege(&p.book), &eintraege(&w.book));
    v.betroffen = v.aenderungen.iter().map(|z| z.titel.clone()).collect();
    let alle = Default::default();
    let summe = |d: &Doc, b: &Book, tab| mengen::summen(d, b, &alle, tab);
    let (alt, neu) = (summe(&p.doc, &p.book, 2), summe(&w.doc, &w.book, 2));
    ergebnis(&mut v, "Wandvolumen aller Häuser", (Some(alt.wandvolumen), Some(neu.wandvolumen)), "m³");
    let (alt, neu) = (summe(&p.doc, &p.book, 1), summe(&w.doc, &w.book, 1));
    ergebnis(&mut v, "Raumfläche aller Häuser", (Some(alt.raumflaeche), Some(neu.raumflaeche)), "m²");
    let befunde = vorgang::befunde(&w.doc, &w.book);
    let n = befunde.len();
    v.unsicher.extend(w.hinweise);
    v.unsicher.extend(befunde.into_iter().take(EINZELN));
    if n > EINZELN {
        v.unsicher.push(format!("Dazu {} weitere Hinweise.", n - EINZELN));
    }
    Ok(v)
}

fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    p.hausgruppe_setzen(&lesen(text)?)
}
