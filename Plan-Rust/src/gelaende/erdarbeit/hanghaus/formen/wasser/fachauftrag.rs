//! LAND-11 · Oberflächenwasser im Verzeichnis der Fachaufträge.
//!
//! Der Agent führt dieselben [`Wasservorgang`]-Schritte aus wie das Werkzeug
//! „Oberflächenwasser“. Ohne Vorgänge ist der Auftrag eine Auskunft.
use super::{
    super::fachauftrag::{frei, studie},
    urteil::{gegenueber, GRENZEN},
    vorgang::Wasservorgang,
    *,
};
use crate::agent::fachauftraege::{
    liste, rund, variante, zeile, Fachauftrag, Ruecknahme, Vorschau,
};
use netz::meter;
use serde_json::{json, Value};

const WEGE: usize = 12;

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "oberflaechenwasser",
    titel: "Oberflächenwasser und Starkregen",
    beschreibung: "Fließwege, Einzugsgebiete und Senken im geplanten Gelände prüfen. Abläufe, Rinnen, Mulden, Rigolen und Rückhalt setzen, Abflussbeiwerte mit Quelle eintragen.",
    anleitung: "Fachauftrag Oberflächenwasser. Koordinaten in Metern, X nach rechts, Y nach unten, Norden ist −Y. Mit „pruefen“ allein gibst du Auskunft, ohne etwas zu ändern. „wege“ nennt bis zu 12 Punkte, von denen aus der Fließweg gesucht wird.\n„anlage_setzen“ legt eine Anlage an oder ersetzt die gleichnamige ganz. „ablauf“ hat einen Punkt, „rinne“ zwei, „mulde“, „rigole“ und „rueckhalt“ einen Umriss aus 3 bis 32 Punkten. Ein Ablauf wirkt nur genau an seinem Punkt und gehört an den tiefsten Punkt einer Senke. „abgabe“ sagt, wohin das Wasser geht: „rueckhaltung“ und „versickerung“ übergeben die Fläche an die Bemessung im Bereich Regenwasser, „einleitung“ nennt Kanal, Schacht oder Gewässer. Anlagen formen das Gelände nicht. Eine Mulde braucht dort abgesenkte Höhenpunkte.\n„beiwert_setzen“ braucht einen Abflussbeiwert von 0 bis 1 mit Quelle aus dem Auftrag. Erfinde weder Beiwerte noch Regenspenden und nenne keine Normwerte. Fehlt etwas, frage nach.\nDas Ergebnis folgt aus der Geländeform und ist keine hydraulische Simulation. Wassertiefe an Öffnungen, Rückstau und Zufluss von Nachbarn beurteilst du nicht. Höhen ändern die Fachaufträge zu Gelände, Anschlüssen und Verkehrsflächen.",
    schema,
    auszug,
    vorschau,
    ausfuehren,
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Auftrag {
    #[serde(default)]
    vorgaenge: Vec<Wasservorgang>,
    #[serde(default)]
    pruefen: bool,
    #[serde(default)]
    wege: Vec<[f64; 2]>,
}
fn lesen(text: &str) -> R<Auftrag> {
    let a: Auftrag = serde_json::from_str(text)
        .map_err(|e| format!("Auftrag zum Oberflächenwasser unlesbar: {e}"))?;
    if a.vorgaenge.is_empty() && !a.pruefen && a.wege.is_empty() {
        return Err("Mindestens einen Vorgang oder eine Prüfung angeben.".into());
    }
    if a.vorgaenge.len() > 40 || a.wege.len() > WEGE {
        return Err(format!(
            "Höchstens 40 Schritte und {WEGE} Fließwege je Auftrag."
        ));
    }
    Ok(a)
}

fn schema() -> Value {
    let (zahl, text) = (json!({"type": "number"}), json!({"type": "string"}));
    let objekt = |noetig: &[&str], felder: Value| json!({"type": "object", "additionalProperties": false, "required": noetig, "properties": felder});
    let ort = json!({"type": "array", "items": zahl, "minItems": 2, "maxItems": 2});
    let orte = json!({"type": "array", "items": ort});
    let belag =
        json!({"type": "string", "enum": ["zufahrt", "weg", "stellplatz", "terrasse", "gruen"]});
    let art =
        json!({"type": "string", "enum": ["ablauf", "rinne", "mulde", "rigole", "rueckhalt"]});
    let abgabe = json!({"anyOf": [
        variante("an", "rueckhaltung", &[], json!({})),
        variante("an", "versickerung", &[], json!({})),
        variante("an", "einleitung", &["name"], json!({"name": text})),
    ]});
    let v = |wert: &str, noetig: &[&str], felder: Value| variante("vorgang", wert, noetig, felder);
    let vorgaenge = json!({"type": "array", "items": {"anyOf": [
        v("anlage_setzen", &["name", "art", "punkte"], json!({"name": text, "art": art, "punkte": orte, "abgabe": abgabe})),
        v("anlage_entfernen", &["name"], json!({"name": text})),
        v("beiwert_setzen", &["belag", "wert", "quelle"], json!({"belag": belag, "wert": zahl, "quelle": text})),
        v("beiwert_entfernen", &["belag"], json!({"belag": belag})),
    ]}});
    let ja = json!({"type": "boolean"});
    json!({"anyOf": [
        objekt(&["vorgaenge"], json!({"vorgaenge": vorgaenge, "pruefen": ja, "wege": orte})),
        objekt(&["pruefen"], json!({"pruefen": ja, "wege": orte})),
    ]})
}

fn auszug(p: &Plan) -> R<Value> {
    let (_, s) = studie(p)?;
    let umgebung = Umgebung::aus(&p.book);
    let w = Stand::von(&s.site, &umgebung.gebaeude)?;
    let t = &s.surface;
    let paare = |v: Vec<(String, f64)>| v.into_iter().map(|(n, x)| json!([n, rund(x)]));
    let mut v = json!({
        "grenze": liste(t.limits.iter().map(|&i| {
            let n = &t.points[i];
            json!([rund(n.p.x), rund(n.p.y), rund(n.z)])
        }), 400),
        "m2_je_ziel": liste(paare(w.flaechen()), 600),
        "belaege_m2": liste(paare(w.summe(|_| true).into_iter().map(|(b, x)| (b.titel().into(), x)).collect()), 300),
        "felder_je_senke": "X, Y, tiefster Punkt, Überlaufhöhe, m³",
        "senken": liste(w.lauf.senken.iter().filter(|s| s.volumen >= 0.01 || s.spiegel.is_none()).map(|s| {
            json!([rund(s.ort[0]), rund(s.ort[1]), rund(s.ort[2]), s.spiegel.map(rund), rund(s.volumen)])
        }), 500),
        "meldungen": liste(w.meldungen(&umgebung.regen).into_iter().map(|m| json!(m.text)), 900),
        "regen": liste(umgebung.regen.iter().map(|e| json!([e.name, e.spende, e.dauer])), 300),
    });
    if !w.beiwerte.is_empty() {
        let zeilen = w.beiwerte.iter();
        v["beiwerte"] = liste(
            zeilen.map(|(b, q)| json!([b.titel(), q.wert, q.quelle])),
            400,
        );
    }
    if !w.anlagen.is_empty() {
        v["anlagen"] = liste(uebergabe(&p.book)?.iter().map(|u| json!(u)), 700);
    }
    Ok(v)
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    frei(p)?;
    let a = lesen(text)?;
    let (forms, s) = studie(p)?;
    let umgebung = Umgebung::aus(&p.book);
    let vorher = Stand::von(&s.site, &umgebung.gebaeude)?;
    let mut v = Vorschau::default();
    v.betroffen.push("Geplantes Gelände".into());
    let mut nachher = vorher.clone();
    if a.vorgaenge.is_empty() {
        v.auskunft = true;
    } else {
        let (_, neu, texte) = s.wasser_aendern(&p.book.site, &forms, &a.vorgaenge)?;
        for (i, t) in texte.into_iter().enumerate() {
            v.aenderungen
                .push(zeile(format!("Schritt {}", i + 1), None, Some(t)));
        }
        nachher = Stand::von(&neu.site, &umgebung.gebaeude)?;
    }
    let ganz = !v.auskunft;
    let mut zeilen = |titel: &str, alt: &[(String, f64)], neu: &[(String, f64)], einheit: &str| {
        for (name, x, y) in gegenueber(alt, neu) {
            let text = |x: Option<f64>| x.map(|x| format!("{} {einheit}", meter(x)));
            let gross = x.unwrap_or(0.).max(y.unwrap_or(0.)) >= 0.005;
            if gross {
                let x = text(x).filter(|_| ganz);
                v.aenderungen
                    .push(zeile(format!("{titel} · {name}"), x, text(y)));
            }
        }
    };
    zeilen(
        "Einzugsgebiet",
        &vorher.flaechen(),
        &nachher.flaechen(),
        "m²",
    );
    for e in &umgebung.regen {
        if let Ok(neu) = nachher.volumen(e) {
            let titel = format!("{} l/(s·ha) · {} min", meter(e.spende), meter(e.dauer));
            let alt = vorher.volumen(e).unwrap_or_default();
            zeilen(&titel, &alt, &neu, "m³");
        }
    }
    for &[x, y] in &a.wege {
        let titel = format!("Fließweg ab X {} · Y {}", meter(x), meter(y));
        let (_, ziel) = nachher
            .lauf
            .verlauf(Pt::new(x, y))
            .ok_or_else(|| format!("{titel} · Der Punkt liegt im Haus oder außerhalb."))?;
        let mut text = nachher.wohin(ziel);
        let danach = nachher.lauf.zuletzt(ziel);
        if danach != ziel {
            text += &format!(", voll dann {}", nachher.wohin(danach));
        }
        v.aenderungen.push(zeile(titel, None, Some(text)));
    }
    for m in nachher.meldungen(&umgebung.regen) {
        if m.urteil == Urteil::Gut {
            v.aenderungen.push(zeile("Prüfung", None, Some(m.text)));
        } else {
            let rat = m.rat.map_or(String::new(), |r| format!(" {r}"));
            v.unsicher.push(format!("{}{rat}", m.text));
        }
    }
    v.unsicher.push(GRENZEN.into());
    Ok(v)
}

fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    frei(p)?;
    let a = lesen(text)?;
    if a.vorgaenge.is_empty() {
        return Err("Die Prüfung ändert nichts. Es gibt nichts zu übernehmen.".into());
    }
    let (forms, s) = studie(p)?;
    let (_, neu, texte) = s.wasser_aendern(&p.book.site, &forms, &a.vorgaenge)?;
    panel::Trial {
        uid: p.book.meta.uid.clone(),
        epoch: p.revision.epoch(),
        site: neu.site,
    }
    .apply(p)?;
    Ok(texte.join(" · "))
}
