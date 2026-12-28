//! KI-10 · Begrünung im Verzeichnis der Fachaufträge. Der Agent nennt nur, was
//! sich ändert. Daraus entsteht derselbe [`Vorgang`] wie in der Bedienung.
use super::*;
use crate::agent::fachauftraege::{liste, rund, variante, Fachauftrag, Ruecknahme, Vorschau};
use crate::app::Plan;
use crate::baukoerper::dach::neue_id;
use crate::trinkwasser::block::auftrag::{
    eintraege as blockzeilen, ergebnis, felder, folgen, herkunft, komma, schema as blockschema, vergleiche, Angaben, Eintrag, Namen,
};
use serde_json::{json, Value};

/// Kennung für einen neuen Eintrag. Die dauerhafte vergibt das Programm.
const NEU: &str = "neu";

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "gruendach",
    titel: "Gründach",
    beschreibung: "Dachflächen begrünen, Schichten, Streifen, Kies und Durchdringungen setzen, Lasten und Beiwerte mit Quelle eintragen. Die Vorschau nennt Flächen, Eigenlast und Abfluss.",
    anleitung: "Fachauftrag Gründach. Längen in Metern, Schichtdicken und „kies“ in Millimetern, X nach rechts, Y nach unten. „feld“ ist eine begrünte Fläche, für eine neue ist „id“ gleich „neu“, dann sind „art“ und „substrat“ in „schichten“ nötig. Ohne „umriss“ belegt sie das übrige Dach. Nenne sonst nur, was sich ändert, alles andere bleibt stehen. Eine Schicht mit 0 entfällt. „dachtyp_wechseln“ nur mit true, wenn der Auftrag den Wechsel nennt und „dachtyp_passt“ in „daten“ false ist.\n„angaben“ sind Kennwerte mit Quelle, die Schlüssel stehen in „felder“. Bei „feld“ gelten die Schlüssel der Fläche, bei „dach“ die des Dachs, etwa Streifenbreiten und Mindestüberstand der Attika. Jeder Wert braucht eine Quelle mit „titel“ und „stand“. Werte und Quellen müssen im Auftrag stehen, sonst frage nach. „speicher“ in „wahl“ sagt bei einem Retentionsdach, ob der Abflussbeiwert die Rückhaltung enthält: „getrennt“ oder „enthalten“. „schwellen“ sind Schubschwellen mit Abstand in Metern, Höhe und Breite in Millimetern, Abstand 0 entfernt sie. „randprofil“ gilt für Dachkanten ohne Attika, Höhe 0 entfernt es. Trage nie übliche Lasten, Beiwerte, Breiten oder Mindestdicken aus dem Gedächtnis ein.\nAbläufe, Attika und Neigung gehören zum Dachmodell und ändern sich hier nicht. Genau ein Vorgang je Antwort. Keine Aussage zu Tragfähigkeit, Nachweis oder Freigabe.",
    schema,
    auszug,
    vorschau,
    ausfuehren,
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

/// Geänderte Schichtdicken in Millimetern.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Dicken {
    substrat: Option<f64>,
    draen: Option<f64>,
    retention: Option<f64>,
    schutz: Option<f64>,
    wurzelschutz: Option<f64>,
}
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "snake_case", tag = "vorgang", deny_unknown_fields)]
enum Auftrag {
    Feld {
        dach: String,
        id: String,
        name: Option<String>,
        art: Option<Art>,
        umriss: Option<Vec<Pt>>,
        #[serde(default)]
        schichten: Dicken,
        /// Ersetzt die Schubschwellen. Abstand 0 entfernt sie.
        schwellen: Option<Schwellen>,
        angaben: Option<Angaben>,
        #[serde(default)]
        dachtyp_wechseln: bool,
    },
    FeldEntfernen { dach: String, id: String },
    Dach {
        dach: String,
        kies: Option<f64>,
        angaben: Option<Angaben>,
        /// Ersetzt das Randprofil. Höhe 0 entfernt es.
        randprofil: Option<Randprofil>,
    },
    Durchdringung {
        dach: String,
        id: String,
        name: Option<String>,
        ort: Option<Pt>,
        breite: Option<f64>,
        tiefe: Option<f64>,
    },
    DurchdringungEntfernen { dach: String, id: String },
    Entfernen { dach: String },
}

fn fehlt(was: &str) -> String {
    format!("Im Auftrag fehlt: {was}. Bitte ergänzen.")
}

impl Auftrag {
    fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text).map_err(|e| format!("Auftrag zum Gründach unlesbar: {e}"))
    }
    fn quellen(&self) -> Vec<String> {
        match self {
            Self::Feld { angaben: Some(a), .. } | Self::Dach { angaben: Some(a), .. } => a.quellen(),
            _ => Vec::new(),
        }
    }
    /// Fachoperation mit den vollständigen Angaben aus Bestand und Auftrag.
    fn vorgang(self, b: &Book) -> R<Vorgang> {
        let bestand = |id: &str| -> R<Gruendach> {
            super::dach(b, id)?;
            Ok(finden(b, id).cloned().unwrap_or_else(|| Gruendach::neu(id)))
        };
        Ok(match self {
            Self::Feld { dach, id, name, art, umriss, schichten: s, schwellen, angaben, dachtyp_wechseln } => {
                let g = bestand(&dach)?;
                let mut feld = if id == NEU {
                    let name = name.clone().unwrap_or_else(|| format!("Begrünung {}", g.felder.len() + 1));
                    let art = art.ok_or_else(|| fehlt("Begrünungsart"))?;
                    s.substrat.ok_or_else(|| fehlt("Dicke des Substrats"))?;
                    Feld { id: neue_id(), name, art, umriss: Vec::new(), schichten: Schichten::default(), schwellen: None, angaben: Block::default() }
                } else {
                    g.felder.iter().find(|f| f.id == id).cloned().ok_or("Diese begrünte Fläche gibt es nicht.")?
                };
                if let Some(n) = name {
                    feld.name = n;
                }
                feld.art = art.unwrap_or(feld.art);
                feld.umriss = umriss.unwrap_or(feld.umriss);
                let neu = [s.substrat, s.draen, s.retention, s.schutz, s.wurzelschutz];
                let mut werte = feld.schichten.werte();
                for (w, n) in werte.iter_mut().zip(neu) {
                    *w = n.unwrap_or(*w);
                }
                feld.schichten = Schichten::aus(werte);
                if let Some(s) = schwellen {
                    feld.schwellen = Some(s).filter(|s| s.abstand != 0.);
                }
                if let Some(a) = angaben {
                    feld.angaben = a.ergaenzen(&feld.angaben, &FELD, &feldnamen(), &feld.name)?;
                }
                let typ = &super::dach(b, &dach)?.typ;
                let dachtyp = dachtyp_wechseln.then(|| passender_typ(typ).key.to_string());
                Vorgang::Feld { dach, feld, dachtyp }
            }
            Self::FeldEntfernen { dach, id } => Vorgang::FeldEntfernen { dach, id },
            Self::Dach { dach, kies, angaben, randprofil } => {
                let g = bestand(&dach)?;
                if kies.is_none() && angaben.is_none() && randprofil.is_none() {
                    return Err(fehlt("Kiesdicke, Randprofil oder eine Angabe mit Quelle"));
                }
                let angaben = match angaben {
                    Some(a) => a.ergaenzen(&g.angaben, &DACH, &Namen::default(), "Gründach")?,
                    None => g.angaben,
                };
                let rand = match randprofil {
                    Some(r) => Some(r).filter(|r| r.hoehe != 0.),
                    None => g.rand,
                };
                Vorgang::Angaben { dach, kies: kies.unwrap_or(g.kies), angaben, rand }
            }
            Self::Durchdringung { dach, id, name, ort, breite, tiefe } => {
                let g = bestand(&dach)?;
                let alt = g.durchdringungen.iter().find(|x| x.id == id);
                if id != NEU && alt.is_none() {
                    return Err("Diese Durchdringung gibt es nicht.".into());
                }
                let durchdringung = Durchdringung {
                    id: alt.map_or_else(neue_id, |x| x.id.clone()),
                    name: name.or(alt.map(|x| x.name.clone())).unwrap_or_default(),
                    ort: ort.or(alt.map(|x| x.ort)).ok_or_else(|| fehlt("Lage der Durchdringung"))?,
                    breite: breite.or(alt.map(|x| x.breite)).ok_or_else(|| fehlt("Breite der Durchdringung"))?,
                    tiefe: tiefe.or(alt.map(|x| x.tiefe)).ok_or_else(|| fehlt("Tiefe der Durchdringung"))?,
                };
                Vorgang::Durchdringung { dach, durchdringung }
            }
            Self::DurchdringungEntfernen { dach, id } => Vorgang::DurchdringungEntfernen { dach, id },
            Self::Entfernen { dach } => Vorgang::Entfernen { dach },
        })
    }
}

fn schema() -> Value {
    let (zahl, text) = (json!({"type": "number"}), json!({"type": "string"}));
    let objekt = |noetig: &[&str], felder: Value| json!({"type": "object", "additionalProperties": false, "required": noetig, "properties": felder});
    let ort = objekt(&["x", "y"], json!({"x": zahl, "y": zahl}));
    let dicken = json!({"substrat": zahl, "draen": zahl, "retention": zahl, "schutz": zahl, "wurzelschutz": zahl});
    let v = |wert: &str, noetig: &[&str], felder: Value| variante("vorgang", wert, noetig, felder);
    json!({"anyOf": [
        v("feld", &["dach", "id"], json!({
            "dach": text, "id": text, "name": text,
            "art": {"type": "string", "enum": ["extensiv", "intensiv", "retention"]},
            "umriss": {"type": "array", "items": ort},
            "schichten": objekt(&[], dicken),
            "schwellen": objekt(&["abstand", "hoehe", "breite"], json!({"abstand": zahl, "hoehe": zahl, "breite": zahl})),
            "angaben": blockschema(&FELD),
            "dachtyp_wechseln": {"type": "boolean"}})),
        v("feld_entfernen", &["dach", "id"], json!({"dach": text, "id": text})),
        v("dach", &["dach"], json!({"dach": text, "kies": zahl, "angaben": blockschema(&DACH),
            "randprofil": objekt(&["hoehe", "breite"], json!({"hoehe": zahl, "breite": zahl}))})),
        v("durchdringung", &["dach", "id"], json!({
            "dach": text, "id": text, "name": text, "ort": ort, "breite": zahl, "tiefe": zahl})),
        v("durchdringung_entfernen", &["dach", "id"], json!({"dach": text, "id": text})),
        v("entfernen", &["dach"], json!({"dach": text})),
    ]})
}

/// Dächer mit Umriss, Begrünung und offenen Angaben. Quellen bleiben auf dem
/// Rechner.
fn auszug(p: &Plan) -> R<Value> {
    let b = &p.book;
    if daecher(b).is_empty() {
        return Err("Im Projekt gibt es noch kein Dach.".into());
    }
    let werte = |b: &Block| -> Value { b.angaben.iter().map(|(k, a)| (k.clone(), json!(a.wert))).collect::<serde_json::Map<_, _>>().into() };
    let punkte = |v: &[Pt]| -> Vec<Value> { v.iter().map(|q| json!([rund(q.x), rund(q.y)])).collect() };
    let mut offen: Vec<Value> = Vec::new();
    let mut dachliste = Vec::new();
    for d in daecher(b) {
        let mut v = json!({
            "dach": d.id, "name": d.name, "neigung": rund(d.neigung()), "umriss": punkte(&d.umriss),
            "dachtyp": d.dachtyp().name, "dachtyp_passt": geeignet(d.dachtyp()),
        });
        if let Some(g) = finden(b, &d.id) {
            let felder = g.felder.iter().map(|f| {
                json!({"id": f.id, "name": f.name, "art": f.art, "schichten": f.schichten,
                    "umriss": punkte(&f.umriss), "schwellen": f.schwellen,
                    "speicher": f.angaben.text(SPEICHERWAHL.0), "werte": werte(&f.angaben)})
            });
            let durch = g.durchdringungen.iter();
            let durch = durch.map(|x| json!({"id": x.id, "name": x.name, "ort": [rund(x.ort.x), rund(x.ort.y)], "breite": x.breite, "tiefe": x.tiefe}));
            v["felder"] = liste(felder, 900);
            v["durchdringungen"] = liste(durch, 300);
            v["kies"] = json!(g.kies);
            v["randprofil"] = json!(g.rand);
            v["werte"] = werte(&g.angaben);
            if let Ok(e) = auswerten(b, g) {
                let texte = e.meldungen.iter().filter(|m| m.stufe == crate::trinkwasser::block::Stufe::Offen);
                offen.extend(texte.map(|m| json!(m.text)));
            }
        }
        dachliste.push(v);
    }
    Ok(json!({
        "felder": {"feld": felder(&FELD), "dach": felder(&DACH)},
        "daecher": liste(dachliste, 2600),
        "offen": liste(offen, 400),
    }))
}

/// Alle Angaben eines Dachs einzeln, zum Vergleich vorher und nachher.
fn eintraege(b: &Book, id: &str) -> Vec<Eintrag> {
    let mut out = Vec::new();
    let Ok(d) = super::dach(b, id) else { return out };
    out.push(("typ".into(), format!("{} · Dachtyp", d.name), d.dachtyp().name.into()));
    let Some(g) = finden(b, id) else { return out };
    for f in &g.felder {
        let lagen: Vec<String> = f.schichten.geplant().iter().map(|(n, mm)| format!("{n} {} mm", komma(*mm))).collect();
        let lage = if f.umriss.is_empty() { "übriges Dach".to_string() } else { format!("eigener Umriss mit {} Ecken", f.umriss.len()) };
        let ecken: Vec<String> = f.umriss.iter().map(|p| format!("({} | {})", komma(rund(p.x)), komma(rund(p.y)))).collect();
        let text = format!("{} · {} · {lage} {}", f.art.name(), lagen.join(", "), ecken.join(" "));
        out.push((format!("feld/{}", f.id), f.name.clone(), text.trim_end().into()));
        for (k, t, w) in blockzeilen(&f.angaben, &FELD, &feldnamen(), &f.name) {
            out.push((format!("{}/{k}", f.id), t, w));
        }
    }
    for f in &g.felder {
        if let Some(s) = f.schwellen {
            let text = format!("{} × {} mm, Abstand {} m", komma(s.breite), komma(s.hoehe), komma(s.abstand));
            out.push((format!("schwellen/{}", f.id), format!("{} · Schubschwellen", f.name), text));
        }
    }
    if let Some(r) = g.rand {
        out.push(("randprofil".into(), "Randprofil".into(), format!("{} × {} mm", komma(r.breite), komma(r.hoehe))));
    }
    if g.kies > 0. {
        out.push(("kies".into(), "Kiesschüttung".into(), format!("{} mm", komma(g.kies))));
    }
    for x in &g.durchdringungen {
        let text = format!("{} × {} m bei ({} | {}) m", komma(x.breite), komma(x.tiefe), komma(rund(x.ort.x)), komma(rund(x.ort.y)));
        out.push((format!("durchdringung/{}", x.id), x.name.clone(), text));
    }
    out.extend(blockzeilen(&g.angaben, &DACH, &Namen::default(), "Gründach"));
    out
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let auftrag = Auftrag::aus_json(text)?;
    let quellen = auftrag.quellen();
    let vorgang = auftrag.vorgang(&p.book)?;
    let w = p.gruendach_pruefen(&vorgang)?;
    let id = vorgang.dach();
    let mut v = Vorschau::default();
    v.betroffen.push(super::dach(&p.book, id)?.name.clone());
    vergleiche(&mut v, &eintraege(&p.book, id), &eintraege(&w.book, id));
    let alt = finden(&p.book, id).and_then(|g| auswerten(&p.book, g).ok());
    let neu = w.ergebnis.as_ref();
    let mut zeige = |name: &str, f: &dyn Fn(&Ergebnis) -> Option<f64>, einheit: &str| {
        ergebnis(&mut v, name, (alt.as_ref().and_then(f), neu.and_then(f)), einheit);
    };
    zeige("Begrünte Fläche", &|e| Some(e.gruen), "m²");
    zeige("Kiesstreifen", &|e| Some(e.kies), "m²");
    zeige("Eigenlast trocken", &|e| e.last(false), "kN");
    zeige("Eigenlast wassergesättigt", &|e| e.last(true), "kN");
    zeige("Attika über Aufbau", &|e| e.attika, "m");
    // Der Abfluss kommt aus der Dachentwässerung und wird hier nur gezeigt.
    let abfluss = |b: &Book| crate::regenwasser::auswerten(b, &mut Default::default()).map(|a| a.fallrohre).unwrap_or_default();
    let vorher = abfluss(&p.book);
    for f in abfluss(&w.book) {
        let alt = vorher.iter().find(|x| x.id == f.id).and_then(|x| x.abfluss);
        ergebnis(&mut v, &format!("{} · Abfluss", f.name), (alt, f.abfluss), "l/s");
    }
    folgen(&mut v, "Gründach", alt.as_ref().map(|e| e.meldungen.as_slice()), neu.map(|e| e.meldungen.as_slice()));
    herkunft(&mut v, &quellen);
    Ok(v)
}

fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    let vorgang = Auftrag::aus_json(text)?.vorgang(&p.book)?;
    p.gruendach_setzen(&vorgang)
}
