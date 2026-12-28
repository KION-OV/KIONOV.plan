//! LAND-06, LAND-07 · Baugrund und Baugrube im Verzeichnis der Fachaufträge.
//!
//! Der Agent trägt denselben [`Vorgang`] ein wie die Hand im 3D-Editor.
//! Auskünfte zu Boden, Schnitt und Bilanz ändern nichts.
use super::{
    baugrube::{Bauschritt, Vorgang},
    baugrund::{plusminus, schnitt, Eintrag},
    fachauftrag::{frei, studie},
    netz::meter,
    *,
};
use crate::agent::fachauftraege::{
    liste, rund, variante, zeile, Fachauftrag, Ruecknahme, Vorschau,
};
use serde_json::{json, Value};

pub(crate) static BAUGRUND: Fachauftrag = Fachauftrag {
    name: "baugrund",
    titel: "Baugrund eintragen",
    beschreibung: "Bohrungen, Schichten, Grundwasserstände und belastete Flächen mit Quelle, Messdatum und Unsicherheit eintragen. Baugrund an einem Ort oder zwischen zwei Bohrungen abfragen.",
    anleitung: "Fachauftrag Baugrund. Lage in lokalen Metern, X nach rechts, Y nach unten. Alle Tiefen in Metern unter dem gemessenen Bestand. Nummern zählen ab 1 und stehen in „daten“.\n„bohrung_setzen“ ohne „bohrung“ legt eine neue an, sonst ersetzt der Vorgang Lage, Quelle, Datum und Schichten. „schichten“ laufen von oben nach unten, „bis“ ist die Unterkante. „lage_genau“, „tiefe_genau“ und „genau“ sind Unsicherheiten als ± Meter. „wasser_messen“ trägt einen Wasserstand ein, „ruhe“ true ist der Ruhewasserstand, false der beim Bohren angetroffene. „schicht_einstufen“ ordnet einen Schichtnamen Oberboden, Boden oder Fels zu. „belastung_setzen“ trägt eine belastete Fläche aus einem Gutachten ein, ohne „bis“ bleibt ihre Tiefe offen. Den ersten Ringpunkt nicht wiederholen.\n„boden_abfragen“ und „schnitt_abfragen“ geben nur Auskunft.\nQuelle, Datum als JJJJ-MM-TT und Tiefen müssen im Auftrag stehen, sonst frage nach. Fehlt eine Unsicherheit, lass das Feld weg. Schätze keine Bodenwerte und übertrage sie nicht auf nicht untersuchte Bereiche. Genau ein Vorgang je Antwort. Tragfähigkeit und Wasserhaltung beurteilst du nicht.",
    schema: schema_baugrund,
    auszug: auszug_baugrund,
    vorschau: |p, text| vorschau(p, lesen_baugrund(text)?),
    ausfuehren: |p, text| ausfuehren(p, lesen_baugrund(text)?),
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};
pub(crate) static BAUGRUBE: Fachauftrag = Fachauftrag {
    name: "baugrube",
    titel: "Baugrube planen",
    beschreibung: "Baugruben aus Bauwerk und Arbeitsraum anlegen, Verbau, Hinterfüllung und Bauphasen setzen. Oberboden, Boden, Fels, Wiedereinbau, Abfuhr und Zufuhr getrennt bilanzieren.",
    anleitung: "Fachauftrag Baugrube. Lage und Höhen in lokalen Metern, X nach rechts, Y nach unten, Z nach oben. Mengen in m³ fester Masse ohne Auflockerung. Nummern zählen ab 1 und stehen in „daten“.\n„grube_anlegen“ bildet die Sohle aus dem Umriss des Bauwerks und dem Arbeitsraum. „sohle“ ist eine Höhe, „ausladung“ die waagrechte Länge der Böschung je Meter Höhe. „seiten“ nennt Abweichungen je Kante, Kante 1 läuft vom ersten zum zweiten Punkt. Die Art „verbau“ steht senkrecht, „bauwerk“ steht senkrecht an einem vorhandenen Bauwerk ohne Arbeitsraum. „hinterfuellung_setzen“ braucht eine Phase nach dem Aushub, ohne „bis“ reicht sie bis zum Gelände. „mindestmass_setzen“ hält den geforderten Arbeitsraum mit Quelle fest. „mengen_setzen“ ersetzt Wiedereinbau und Abfuhr einer Klasse in einer Phase, „zufuhr_setzen“ die Zufuhr. Den ersten Punkt eines Umrisses nicht wiederholen.\n„bilanz_abfragen“ gibt nur Auskunft.\nMaße, Phasen und Mengen müssen im Auftrag stehen, sonst frage nach. Genau ein Vorgang je Antwort. Verbau, Stützmauern und Standsicherheit bemisst du nicht, das gehört ins Tragwerk.",
    schema: schema_baugrube,
    auszug: auszug_baugrube,
    vorschau: |p, text| vorschau(p, lesen_baugrube(text)?),
    ausfuehren: |p, text| ausfuehren(p, lesen_baugrube(text)?),
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

#[derive(Deserialize)]
#[serde(rename_all = "snake_case", tag = "vorgang", deny_unknown_fields)]
enum Bodenfrage {
    BodenAbfragen { x: f64, y: f64 },
    SchnittAbfragen { von: usize, bis: usize },
}
#[derive(Deserialize)]
#[serde(rename_all = "snake_case", tag = "vorgang", deny_unknown_fields)]
enum Bilanzfrage {
    BilanzAbfragen {},
}
enum Auftrag {
    Eintrag(Vorgang),
    Boden(Bodenfrage),
    Bilanz,
}
fn teil<T: serde::de::DeserializeOwned>(v: Value) -> R<T> {
    serde_json::from_value(v).map_err(|e| format!("Auftrag unlesbar: {e}"))
}
fn wert(text: &str) -> R<(Value, bool)> {
    let v: Value = serde_json::from_str(text).map_err(|e| format!("Auftrag unlesbar: {e}"))?;
    let fragt = v["vorgang"]
        .as_str()
        .is_some_and(|s| s.ends_with("_abfragen"));
    Ok((v, fragt))
}
fn lesen_baugrund(text: &str) -> R<Auftrag> {
    let (v, fragt) = wert(text)?;
    if fragt {
        return teil(v).map(Auftrag::Boden);
    }
    teil::<Eintrag>(v).map(|e| Auftrag::Eintrag(Vorgang::Baugrund(e)))
}
fn lesen_baugrube(text: &str) -> R<Auftrag> {
    let (v, fragt) = wert(text)?;
    if fragt {
        return teil::<Bilanzfrage>(v).map(|Bilanzfrage::BilanzAbfragen {}| Auftrag::Bilanz);
    }
    teil::<Bauschritt>(v).map(|e| Auftrag::Eintrag(Vorgang::Baugrube(e)))
}

fn formen() -> [Value; 5] {
    [
        json!({"type": "number"}),
        json!({"type": "integer"}),
        json!({"type": "string"}),
        json!({"type": "boolean"}),
        json!({"type": "array", "items": {"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2}}),
    ]
}
fn klassen() -> Value {
    json!({"type": "string", "enum": ["oberboden", "boden", "fels"]})
}
fn schema_baugrund() -> Value {
    let [zahl, nr, text, ja, ring] = formen();
    let v = |wert: &str, noetig: &[&str], felder: Value| variante("vorgang", wert, noetig, felder);
    json!({"anyOf": [
        v("bohrung_setzen", &["x", "y", "quelle", "datum", "schichten"], json!({
            "bohrung": nr, "x": zahl, "y": zahl, "quelle": text, "datum": text,
            "schichten": {"type": "array", "items": {"type": "object", "properties": {"name": text, "bis": zahl},
                "required": ["name", "bis"], "additionalProperties": false}},
            "lage_genau": zahl, "tiefe_genau": zahl})),
        v("bohrung_entfernen", &["bohrung"], json!({"bohrung": nr})),
        v("wasser_messen", &["bohrung", "datum", "tiefe"], json!({"bohrung": nr, "datum": text, "tiefe": zahl, "ruhe": ja, "genau": zahl})),
        v("wasser_entfernen", &["bohrung", "datum"], json!({"bohrung": nr, "datum": text})),
        v("schicht_einstufen", &["schicht"], json!({"schicht": text, "klasse": klassen()})),
        v("belastung_setzen", &["name", "ring", "von", "gutachten", "datum"], json!({
            "flaeche": nr, "name": text, "ring": ring, "von": zahl, "bis": zahl,
            "gutachten": text, "datum": text, "genau": zahl, "einstufung": text})),
        v("belastung_entfernen", &["flaeche"], json!({"flaeche": nr})),
        v("boden_abfragen", &["x", "y"], json!({"x": zahl, "y": zahl})),
        v("schnitt_abfragen", &["von", "bis"], json!({"von": nr, "bis": nr})),
    ]})
}
fn schema_baugrube() -> Value {
    let [zahl, nr, text, _, ring] = formen();
    let art = json!({"type": "string", "enum": ["boeschung", "verbau", "bauwerk"]});
    let v = |wert: &str, noetig: &[&str], felder: Value| variante("vorgang", wert, noetig, felder);
    json!({"anyOf": [
        v("grube_anlegen", &["name", "bauwerk", "arbeitsraum", "sohle", "ausladung", "phase"], json!({
            "name": text, "bauwerk": ring, "arbeitsraum": zahl, "sohle": zahl, "ausladung": zahl, "phase": nr,
            "seiten": {"type": "array", "items": {"type": "object",
                "properties": {"kante": nr, "art": art, "text": text, "arbeitsraum": zahl},
                "required": ["kante"], "additionalProperties": false}}})),
        v("grube_entfernen", &["grube"], json!({"grube": nr})),
        v("bauwerk_setzen", &["grube", "name", "bauwerk"], json!({"grube": nr, "name": text, "bauwerk": ring})),
        v("mindestmass_setzen", &["grube", "mass", "quelle"], json!({"grube": nr, "mass": zahl, "quelle": text})),
        v("seite_setzen", &["grube", "kante", "art"], json!({"grube": nr, "kante": nr, "art": art, "text": text})),
        v("hinterfuellung_setzen", &["grube", "phase", "material"], json!({"grube": nr, "phase": nr, "material": text, "bis": zahl})),
        v("hinterfuellung_entfernen", &["grube"], json!({"grube": nr})),
        v("mauer_einordnen", &["mauer"], json!({"mauer": nr, "phase": nr})),
        v("mengen_setzen", &["phase", "klasse", "wiedereinbau", "abfuhr"], json!({"phase": nr, "klasse": klassen(), "wiedereinbau": zahl, "abfuhr": zahl})),
        v("zufuhr_setzen", &["phase", "menge"], json!({"phase": nr, "menge": zahl})),
        v("bilanz_abfragen", &[], json!({})),
    ]})
}

fn ring(r: &[Pt]) -> Value {
    json!(r.iter().map(|q| [rund(q.x), rund(q.y)]).collect::<Vec<_>>())
}
fn auszug_baugrund(p: &Plan) -> R<Value> {
    let (forms, s) = studie(p)?;
    let bohrungen = forms.bores.iter().enumerate().map(|(i, b)| {
        let wasser = b
            .messungen()
            .iter()
            .map(|m| json!([m.datum, rund(m.tiefe), m.art()]))
            .collect::<Vec<_>>();
        json!({
            "bohrung": i + 1, "x": rund(b.at.x), "y": rund(b.at.y),
            "quelle": b.source, "datum": b.date,
            "schichten_bis": b.layers.iter().map(|(n, z)| json!([n, rund(*z)])).collect::<Vec<_>>(),
            "wasser": wasser,
        })
    });
    let klassen = forms.schichtnamen().into_iter().map(|n| {
        let k = forms.klasse(&n).map_or("offen", |k| k.name());
        json!([n, k])
    });
    let flaechen = forms.lasten.iter().enumerate().map(|(i, l)| {
        json!({"flaeche": i + 1, "name": l.name, "ring": ring(&l.ring), "von": rund(l.von),
            "bis": l.bis.map(rund), "gutachten": l.gutachten, "datum": l.datum})
    });
    Ok(json!({
        "bohrungen": liste(bohrungen, 2200),
        "einstufung": liste(klassen, 500),
        "belastete_flaechen": liste(flaechen, 800),
        "abgeleitete_flaeche_m2": rund(s.soil.flaeche),
        "grundstueck": liste(s.surface.plot().iter().map(|q| json!([rund(q.x), rund(q.y)])), 400),
    }))
}
fn auszug_baugrube(p: &Plan) -> R<Value> {
    let (forms, s) = studie(p)?;
    let datum = s.site.datum;
    let gruben = forms.pit.iter().enumerate().map(|(i, q)| {
        json!({
            "grube": i + 1, "phase": q.phase, "sohle": rund(q.floor(datum)),
            "ausladung": rund(q.run), "kanten": ring(&q.ring()), "bauwerk": ring(q.bauwerk()),
            "angaben": q.bau_text().trim().replace('\n', "; "),
        })
    });
    let mauern = forms
        .wall
        .iter()
        .enumerate()
        .map(|(i, w)| json!({"mauer": i + 1, "achse": ring(&[w.a, w.b]), "phase": w.bauphase}));
    let phasen = s.bills.iter().map(
        |b| json!({"phase": b.phase, "aushub_m3": rund(b.volume), "bilanz": b.klassen.zeilen()}),
    );
    Ok(json!({
        "gruben": liste(gruben, 1900),
        "stuetzmauern": liste(mauern, 500),
        "phasen": liste(phasen, 1100),
        "grundstueck": liste(s.surface.plot().iter().map(|q| json!([rund(q.x), rund(q.y)])), 400),
    }))
}

/// Die ersten offenen Punkte. Der Rest steht im Prüfblatt.
fn punkte(offen: &[String]) -> Vec<String> {
    const ZAHL: usize = 8;
    let mut v = offen.iter().take(ZAHL).cloned().collect::<Vec<_>>();
    if offen.len() > ZAHL {
        v.push(format!(
            "{} weitere offene Punkte stehen im Prüfblatt der Erdarbeiten.",
            offen.len() - ZAHL
        ));
    }
    v
}
fn vorschau(p: &Plan, a: Auftrag) -> R<Vorschau> {
    frei(p)?;
    let (forms, s) = studie(p)?;
    let e = match a {
        Auftrag::Eintrag(e) => e,
        Auftrag::Boden(f) => return bodenauskunft(p, &forms, &s, &f),
        Auftrag::Bilanz => return bilanzauskunft(&s),
    };
    let (_, neu, titel) = s.eintragen(&p.book.site, &forms, &e)?;
    let mut v = Vorschau {
        betroffen: vec![match e {
            Vorgang::Baugrund(_) => "Baugrund".into(),
            Vorgang::Baugrube(_) => "Baugruben und Bauphasen".into(),
        }],
        aenderungen: vec![zeile("Eintrag", None, Some(titel))],
        ..Default::default()
    };
    if s.soil.info != neu.soil.info {
        v.aenderungen.push(zeile(
            "Abgeleiteter Bereich",
            Some(s.soil.info.clone()),
            Some(neu.soil.info.clone()),
        ));
    }
    let stand = |s: &Study, phase: u8| {
        s.bills.iter().find(|b| b.phase == phase).map(|b| {
            let mut t = vec![format!("Aushub {} m³", meter(b.volume))];
            t.extend(b.klassen.zeilen());
            t.join("; ")
        })
    };
    let phasen = s
        .bills
        .iter()
        .chain(&neu.bills)
        .map(|b| b.phase)
        .collect::<std::collections::BTreeSet<_>>();
    for phase in phasen {
        let (alt, danach) = (stand(&s, phase), stand(&neu, phase));
        if alt != danach {
            v.aenderungen
                .push(zeile(format!("Phase {phase}"), alt, danach));
        }
    }
    // Zuerst, was durch diesen Eintrag neu hinzukommt.
    let (alt, dazu): (Vec<_>, Vec<_>) =
        neu.offen.iter().cloned().partition(|t| s.offen.contains(t));
    v.unsicher = punkte(&[dazu, alt].concat());
    Ok(v)
}
fn bodenauskunft(p: &Plan, forms: &Forms, s: &Study, f: &Bodenfrage) -> R<Vorschau> {
    let stock = p.book.site.land.as_ref().ok_or("Bestand fehlt.")?;
    let tin = stock.triangulate()?;
    let mut v = Vorschau {
        auskunft: true,
        ..Default::default()
    };
    let mut sag = |a: String, b: String| v.aenderungen.push(zeile(a, None, Some(b)));
    let ort;
    let mut unsicher = vec![];
    match *f {
        Bodenfrage::BodenAbfragen { x, y } => {
            ort = format!("X {} · Y {}", meter(x), meter(y));
            for (a, b) in s.boden_an(forms, stock, &tin, Pt::new(x, y))?.zeilen(forms) {
                sag(a, b);
            }
        }
        Bodenfrage::SchnittAbfragen { von, bis } => {
            let zahl = forms.bores.len();
            let [a, b] = [von, bis].map(|n| baugrund::index(n, zahl, "Bohrung"));
            let q = schnitt(forms, stock, &tin, a?, b?)?;
            ort = format!("Schnitt B{von} bis B{bis} über {} m", meter(q.laenge));
            for t in &q.saeulen {
                let mut text = t
                    .schichten
                    .iter()
                    .map(|(n, o, u)| format!("{n} {} bis {} m", meter(*o), meter(*u)))
                    .collect::<Vec<_>>();
                text.extend(
                    t.wasser
                        .iter()
                        .map(|(m, z)| format!("Wasser {} m am {}", meter(*z), m.datum)),
                );
                sag(format!("B{} gemessen", t.bohrung + 1), text.join("; "));
            }
            for t in &q.spiegel {
                sag(
                    format!("Grundwasser am {} abgeleitet", t.datum),
                    format!("{} bis {} m", meter(t.z[0]), meter(t.z[1])),
                );
            }
            match &q.grund {
                Some(t) => unsicher.push(t.clone()),
                None => sag(
                    "Schichten dazwischen".into(),
                    format!("linear abgeleitet, Schichtgrenzen {}", plusminus(q.genau)),
                ),
            }
        }
    }
    v.betroffen.push(ort);
    v.unsicher = unsicher;
    Ok(v)
}
fn bilanzauskunft(s: &Study) -> R<Vorschau> {
    if s.bills.is_empty() {
        return Err("Es ist noch keine Baugrube geplant.".into());
    }
    Ok(Vorschau {
        auskunft: true,
        betroffen: vec!["Bilanz der Erdarbeiten".into()],
        aenderungen: s
            .bills
            .iter()
            .map(|b| {
                let mut t = vec![format!("Aushub {} m³", meter(b.volume))];
                t.extend(b.klassen.zeilen());
                zeile(format!("Phase {}", b.phase), None, Some(t.join("; ")))
            })
            .collect(),
        unsicher: punkte(&s.offen),
        ..Default::default()
    })
}
fn ausfuehren(p: &mut Plan, a: Auftrag) -> R<String> {
    frei(p)?;
    let Auftrag::Eintrag(e) = a else {
        return Err("Die Abfrage ändert nichts. Es gibt nichts zu übernehmen.".into());
    };
    let (forms, s) = studie(p)?;
    let (_, neu, titel) = s.eintragen(&p.book.site, &forms, &e)?;
    panel::Trial {
        uid: p.book.meta.uid.clone(),
        epoch: p.revision.epoch(),
        site: neu.site,
    }
    .apply(p)?;
    Ok(titel)
}
