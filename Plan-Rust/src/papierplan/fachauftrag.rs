//! ENT-04 · Papierpläne im Verzeichnis der Fachaufträge. Der Fachteil ist der
//! [`Vorgang`] selbst. Datei wählen, Blatt entzerren, Bild freigeben und am
//! Original bestätigen kann nur eine Person.
use super::*;
use crate::agent::fachauftraege::{liste, rund, variante, zeile, Fachauftrag, Ruecknahme, Vorschau};
use serde_json::{json, Value};

const ZEILEN: usize = 40;

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "papierplan",
    titel: "Papierplan",
    beschreibung: "Gelesene Wände, Öffnungen, Räume und Maße eines Papiergrundrisses annehmen, korrigieren, ausrichten und als Bestand übernehmen.",
    anleitung: "Fachauftrag Papierplan. Er bearbeitet nur schon eingelesene Planzeichnungen. Raumscans und Fotos vom Gebäude gehören zu KIONOV.survey. Eine Datei wählen, das Blatt entzerren, ein Bild senden und am Original bestätigen kann nur die Person im Fenster „Papierplan“. „blaetter“ ist nur Auskunft. Punkte und Längen in Metern auf dem Blatt, X nach rechts, Y nach unten. „teile“ sind Nummern aus dem Auszug. Unsichere Teile einzeln annehmen und nur, wenn der Auftrag sie nennt. „teil“ gehört nur zu „aendern“. „art“ eines Teils bleibt dabei gleich, „wand“ ist die Nummer der Wand. Ist die Art einer Öffnung oder die Laufrichtung einer Treppe offen, frage nach. Verdeckte oder fehlende Teile nie ergänzen, außer der Auftrag nennt Lage und Maß. Die lichte Höhe steht nicht im Grundriss, frage danach. Zum Ausrichten mindestens zwei gemeinsame Punkte mit Blatt- und Modellkoordinate aus dem Auftrag verwenden.",
    schema,
    auszug,
    vorschau,
    ausfuehren,
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

fn schema() -> Value {
    let (zahl, text, ganz, ja) =
        (json!({"type": "number"}), json!({"type": "string"}), json!({"type": "integer"}), json!({"type": "boolean"}));
    let objekt = |noetig: &[&str], felder: Value| {
        json!({"type": "object", "additionalProperties": false, "required": noetig, "properties": felder})
    };
    let p = objekt(&["x", "y"], json!({"x": zahl, "y": zahl}));
    let nummern = json!({"type": "array", "items": ganz});
    let art = |wert: &str, noetig: &[&str], felder: Value| variante("art", wert, noetig, felder);
    let anschlag = objekt(&["anfang", "seite"], json!({"anfang": ja, "seite": ja}));
    let typ = json!({"type": "string", "enum": ["offen", "tuer", "fenster", "luecke"]});
    let was = json!({"anyOf": [
        art("wand", &["a", "b", "dicke"], json!({"a": p, "b": p, "dicke": zahl})),
        art("oeffnung", &["wand", "mitte", "breite", "typ"],
            json!({"wand": ganz, "mitte": p, "breite": zahl, "typ": typ, "anschlag": anschlag})),
        art("treppe", &["start", "ende", "breite", "linien"],
            json!({"start": p, "ende": p, "breite": zahl, "linien": ganz, "aufwaerts": ja})),
        art("raum", &["punkt", "name"], json!({"punkt": p, "name": text})),
        art("mass", &["a", "b", "text"], json!({"a": p, "b": p, "text": text})),
    ]});
    let mass = objekt(&["name", "a", "b", "soll"], json!({"name": text, "a": p, "b": p, "soll": zahl}));
    let lesart = objekt(&["teil", "text"], json!({"teil": ganz, "text": text}));
    let passpunkt = objekt(&["blatt", "modell"], json!({"blatt": p, "modell": p}));
    let v = |wert: &str, noetig: &[&str], felder: Value| variante("vorgang", wert, noetig, felder);
    // Vorgänge mit denselben Feldern teilen sich ein Objekt, das hält die
    // Beschreibung klein.
    let gemeinsam = |werte: &[&str], noetig: &[&str], felder: Value| {
        let mut a = v(werte[0], noetig, felder);
        a["properties"]["vorgang"]["enum"] = json!(werte);
        a
    };
    json!({"anyOf": [
        v("blaetter", &[], json!({})),
        gemeinsam(&["sichere_annehmen", "uebernehmen", "entfernen"], &["blatt"], json!({"blatt": ganz})),
        gemeinsam(&["annehmen", "verwerfen", "zuruecksetzen"], &["blatt", "teile"],
            json!({"blatt": ganz, "teile": nummern})),
        // „teil“ nur beim Ändern.
        gemeinsam(&["aendern", "ergaenzen"], &["blatt", "was"], json!({"blatt": ganz, "teil": ganz, "was": was})),
        v("texte", &["blatt", "lesarten"], json!({"blatt": ganz, "lesarten": {"type": "array", "items": lesart}})),
        v("kontrolle_setzen", &["blatt", "mass"], json!({"blatt": ganz, "mass": mass})),
        v("kontrolle_entfernen", &["blatt", "name"], json!({"blatt": ganz, "name": text})),
        v("einstellen", &["blatt"], json!({"blatt": ganz, "geschoss": ganz, "hoehe": zahl})),
        v("ausrichten", &["blatt", "punkte"],
            json!({"blatt": ganz, "punkte": {"type": "array", "items": passpunkt}})),
    ]})
}

fn punkt(p: Pt) -> Value {
    json!({"x": rund(p.x), "y": rund(p.y)})
}
fn was_kurz(was: &Was) -> Value {
    match was {
        Was::Wand { a, b, dicke } => json!({"art": "wand", "a": punkt(*a), "b": punkt(*b), "dicke": rund(*dicke)}),
        Was::Oeffnung { wand, mitte, breite, typ, .. } => {
            json!({"art": "oeffnung", "wand": wand, "mitte": punkt(*mitte), "breite": rund(*breite), "typ": typ})
        }
        Was::Treppe { start, ende, breite, linien, aufwaerts } => json!({"art": "treppe", "start": punkt(*start),
            "ende": punkt(*ende), "breite": rund(*breite), "linien": linien, "aufwaerts": aufwaerts}),
        Was::Raum { punkt: p, name } => json!({"art": "raum", "punkt": punkt(*p), "name": name}),
        Was::Mass { a, b, text } => json!({"art": "mass", "a": punkt(*a), "b": punkt(*b), "text": text}),
    }
}

/// Zuletzt geöffnetes Blatt, sonst das neueste. Dateinamen und prüfende
/// Personen bleiben auf dem Rechner.
fn auszug(p: &Plan) -> R<Value> {
    let r = &p.book.papierplaene;
    let blaetter = r.blaetter.iter().map(|b| {
        json!({"blatt": b.nr, "name": b.name, "geschoss": p.book.level_name(b.geschoss),
            "teile": b.teile.len(), "ausgerichtet": !b.passpunkte.is_empty()})
    });
    let gewaehlt = p.papierplan.blatt().and_then(|nr| r.blatt(nr).ok()).or(r.blaetter.last());
    let (mut teile, mut hinweise, mut angaben) = (json!([]), json!([]), Value::Null);
    if let Some(b) = gewaehlt {
        // Offenes zuerst, damit die Kürzung nichts Wichtiges trifft.
        let mut t: Vec<&Teil> = b.teile.iter().filter(|t| t.gilt() && !t.stand.uebernommen()).collect();
        t.sort_by_key(|t| (t.unsicher.is_none(), t.nr));
        teile = liste(
            t.into_iter().map(|t| {
                json!({"teil": t.nr, "stand": t.stand.titel(), "unsicher": t.unsicher, "was": was_kurz(&t.was)})
            }),
            1900,
        );
        hinweise = liste(pruefung::hinweise(b).into_iter().map(|h| json!(h.text)), 900);
        angaben = json!({"blatt": b.nr, "geschoss": b.geschoss, "lichte_hoehe": b.hoehe.map(rund),
            "drehung": rund(b.lage.grad), "versatz": punkt(b.lage.versatz)});
    }
    Ok(json!({
        "blaetter": liste(blaetter, 600),
        "geoeffnet": angaben,
        "teile": teile,
        "hinweise": hinweise,
    }))
}

fn ist_auskunft(text: &str) -> bool {
    serde_json::from_str::<Value>(text).is_ok_and(|v| v == json!({"vorgang": "blaetter"}))
}
/// Was nur eine Person darf, lehnt der Agentenweg ab.
fn lesen(text: &str) -> R<Vorgang> {
    let v = Vorgang::aus_json(text)?;
    match v {
        Vorgang::Bestaetigen { .. } => Err("Am Original bestätigt nur eine Person im Fenster „Papierplan“.".into()),
        Vorgang::Einlesen { .. } => Err("Einen Plan liest nur eine Person im Fenster „Papierplan“ ein.".into()),
        v => Ok(v),
    }
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    if ist_auskunft(text) {
        return auskunft(p);
    }
    let vorgang = lesen(text)?;
    let f = vorgang.anwenden(&p.doc, &p.book)?;
    let mut v = Vorschau::default();
    let leer = Vec::new();
    for nr in p.book.papierplaene.blaetter.iter().map(|b| b.nr) {
        let (alt, neu) = (p.book.papierplaene.blatt(nr)?, f.book.papierplaene.blatt(nr).ok());
        if Some(alt) == neu {
            continue;
        }
        v.betroffen.push(format!("Papierplan „{}“", alt.name));
        if neu.is_none() {
            v.aenderungen.push(zeile(alt.name.clone(), Some(anzahl(alt.teile.len(), "Teil", "Teile")), None));
            continue;
        }
        let neue = neu.map_or(&leer, |b| &b.teile);
        let mut weitere = 0;
        for t in neue {
            let vorher = alt.teile.iter().find(|a| a.nr == t.nr);
            if vorher == Some(t) {
                continue;
            }
            if v.aenderungen.len() >= ZEILEN {
                weitere += 1;
                continue;
            }
            v.aenderungen.push(zeile(t.name(), vorher.map(kurz), Some(kurz(t))));
        }
        if weitere > 0 {
            v.unsicher.push(format!("{weitere} weitere Teile ändern sich ebenso."));
        }
    }
    if v.aenderungen.is_empty() {
        v.aenderungen.push(zeile("Papierplan", None, Some(f.text.clone())));
    }
    v.unsicher.extend(f.hinweise);
    v.unsicher.push("Gelesenes bleibt unbestätigt, bis eine Person es am Original prüft.".into());
    Ok(v)
}
pub(super) fn kurz(t: &Teil) -> String {
    format!("{} · {}", beschreibung(&t.was), t.stand.titel())
}
/// Ein Teil in Worten, Maße in Metern.
pub(super) fn beschreibung(was: &Was) -> String {
    let m = masse::meter;
    match was {
        Was::Wand { a, b, dicke } => format!("Wand {} m lang, {} m dick", m(a.dist(*b)), m(*dicke)),
        Was::Oeffnung { wand, breite, typ, .. } => format!("{} {} m in W{wand}", typ.titel(), m(*breite)),
        Was::Treppe { linien, breite, aufwaerts, .. } => format!(
            "Treppe {} Steigungen, {} m breit{}",
            linien,
            m(*breite),
            if aufwaerts.is_none() { ", Laufrichtung offen" } else { "" }
        ),
        Was::Raum { name, .. } if name.is_empty() => "Raum ohne gelesenen Namen".into(),
        Was::Raum { name, .. } => format!("Raum „{name}“"),
        Was::Mass { a, b, text } if text.is_empty() => format!("Maß, gemessen {} m, Zahl offen", m(a.dist(*b))),
        Was::Mass { a, b, text } => format!("Maß „{text}“, gemessen {} m", m(a.dist(*b))),
    }
}

fn auskunft(p: &Plan) -> R<Vorschau> {
    let r = &p.book.papierplaene;
    if r.blaetter.is_empty() {
        return Err("Es ist noch kein Papierplan eingelesen. Das geht im Fenster „Papierplan“.".into());
    }
    let mut v = Vorschau { auskunft: true, ..Default::default() };
    for b in &r.blaetter {
        let zahl = |f: fn(&Teil) -> bool| b.teile.iter().filter(|t| f(t)).count();
        v.betroffen.push(format!("Papierplan „{}“", b.name));
        let text = format!(
            "{} · {} im Modell · {} offen · {} unsicher",
            p.book.level_name(b.geschoss),
            zahl(|t| t.stand.uebernommen()),
            zahl(|t| t.stand == Stand::Vorschlag),
            zahl(|t| t.stand == Stand::Vorschlag && t.unsicher.is_some())
        );
        v.aenderungen.push(zeile(b.name.clone(), None, Some(text)));
        v.unsicher.extend(pruefung::hinweise(b).into_iter().filter(|h| h.schwer).take(5).map(|h| h.text));
    }
    Ok(v)
}
fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    if ist_auskunft(text) {
        return Err("Die Auskunft ändert nichts. Es gibt nichts zu übernehmen.".into());
    }
    lesen(text)?.ausfuehren(p)
}
