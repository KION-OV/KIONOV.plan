//! KI-10 · Dachentwässerung im Verzeichnis der Fachaufträge, REG-01. Der
//! Fachteil ist der [`Vorgang`] selbst. Rückhaltung und Versickerung haben
//! einen eigenen Auftrag, weil sie einen ganzen Block ersetzen.
use super::*;
use crate::agent::fachauftraege::{liste, rund, variante, Fachauftrag, Ruecknahme, Vorschau};
use crate::app::Plan;
use crate::baukoerper::dach::{daecher, Dach};
use crate::detail::Book;
use crate::trinkwasser::block::auftrag::{ergebnis, herkunft, komma, vergleiche, Eintrag};
use serde_json::{json, Value};

/// Kennung für eine neue Rinne oder ein neues Fallrohr. Die dauerhafte Kennung
/// vergibt das Programm.
const NEU: &str = "neu";
/// Offene Befunde, die einzeln in der Vorschau stehen.
const EINZELN: usize = 6;

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "dachentwaesserung",
    titel: "Dachentwässerung",
    beschreibung: "Regenspende und Abflussbeiwerte mit Quelle eintragen, Rinnen und Fallrohre setzen, ergänzen oder entfernen. Die Vorschau nennt Flächen und Abfluss je Fallrohr.",
    anleitung: "Fachauftrag Dachentwässerung. Regenspende in l/(s·ha), Regendauer in Minuten, Abflussbeiwert als Zahl bis 1. „regen“ und „beiwert“ brauchen immer einen „beleg“ mit „quelle“ und „stand“. Werte und Belege müssen im Auftrag stehen, sonst frage nach. Trage nie übliche Werte aus dem Gedächtnis ein.\n„rinne“ und „fallrohr“ ersetzen den Eintrag mit derselben „id“, übernimm deshalb unveränderte Angaben aus „daten“. Für einen neuen Eintrag ist „id“ gleich „neu“. Eine Traufe besteht aus „teil“ und „kante“, wie in „daten“. Abläufe nennst du mit ihrer Kennung, sie gehören zum Dachmodell und ändern sich hier nicht. „ziel“ ist eine benannte Einleitung oder ein Punkt auf einem tieferen Dach, X nach rechts, Y nach unten, in Metern. „vorschlag“ ergänzt fehlende Rinnen und Fallrohre nach dem Dachmodell. „masse“ an Rinne und Fallrohr ist freigestellt und dient nur der Zeichnung: „zuschnitt“, „breite“, „tiefe“, „absenkung“ und „durchmesser“ in mm, „gefaelle“ in mm/m, „ort“ und „unten“ in Metern. Ohne „masse“ bleiben die bisherigen Maße. Mit „masse“ nenne alle Maße, die gelten sollen. Fehlende Maße bleiben offen, schätze sie nie. Genau ein Vorgang je Antwort. Rohre und Rinnen werden nicht bemessen. Keine Aussage zu Nachweis oder Freigabe.",
    schema,
    auszug,
    vorschau,
    ausfuehren,
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

fn schema() -> Value {
    let (zahl, nr, text) = (
        json!({"type": "number"}),
        json!({"type": "integer"}),
        json!({"type": "string"}),
    );
    let objekt = |noetig: &[&str], felder: Value| {
        json!({"type": "object", "additionalProperties": false,
            "required": noetig, "properties": felder})
    };
    let texte = json!({"type": "array", "items": text});
    let beleg = objekt(&["quelle", "stand"], json!({"quelle": text, "stand": text}));
    let regen = objekt(
        &["spende", "dauer", "beleg"],
        json!({"spende": zahl, "dauer": zahl, "beleg": beleg}),
    );
    let traufe = objekt(&["teil", "kante"], json!({"teil": nr, "kante": nr}));
    // BIM-13: Maße für Aufsicht, 3D, Schnitt und Mengen.
    let rinnenmass = objekt(
        &[],
        json!({"bauform": {"type": "string", "enum": ["halbrund", "kasten"]}, "zuschnitt": zahl,
            "breite": zahl, "tiefe": zahl, "gefaelle": zahl, "absenkung": zahl}),
    );
    let rinne = objekt(
        &["id", "name", "dach", "traufen", "ablaeufe"],
        json!({"id": text, "name": text, "dach": text, "ablaeufe": texte,
            "traufen": {"type": "array", "items": traufe}, "masse": rinnenmass}),
    );
    let ort = objekt(&["x", "y"], json!({"x": zahl, "y": zahl}));
    let ziel = json!({"anyOf": [
        variante("art", "einleitung", &["name"], json!({"name": text})),
        variante("art", "dach", &["dach", "ort"], json!({"dach": text, "ort": ort})),
    ]});
    let rohrmass = objekt(&[], json!({"durchmesser": zahl, "ort": ort, "unten": zahl}));
    let fallrohr = objekt(
        &["id", "name", "ablaeufe"],
        json!({"id": text, "name": text, "ablaeufe": texte, "ziel": ziel, "masse": rohrmass}),
    );
    let v = |wert: &str, noetig: &[&str], felder: Value| variante("vorgang", wert, noetig, felder);
    json!({"anyOf": [
        v("regen", &["regen"], json!({"regen": regen})),
        v("regen_entfernen", &[], json!({})),
        v("beiwert", &["dach", "wert", "beleg"],
            json!({"dach": text, "wert": zahl, "beleg": beleg})),
        v("beiwert_entfernen", &["dach"], json!({"dach": text})),
        v("rinne", &["rinne"], json!({"rinne": rinne})),
        v("rinne_entfernen", &["id"], json!({"id": text})),
        v("fallrohr", &["fallrohr"], json!({"fallrohr": fallrohr})),
        v("fallrohr_entfernen", &["id"], json!({"id": text})),
        v("vorschlag", &["dach"], json!({"dach": text})),
    ]})
}

/// Dächer mit Traufen und Abläufen, Rinnen, Fallrohre und offene Stellen.
/// Quellen bleiben auf dem Rechner.
fn auszug(p: &Plan) -> R<Value> {
    let (b, e) = (&p.book, &p.book.regenwasser);
    if daecher(b).is_empty() {
        return Err("Im Projekt gibt es noch kein Dach.".into());
    }
    let flaechen = |d: &Dach| -> Vec<Traufe> {
        let f = d.flaechen().unwrap_or_default();
        let teile = d.wasserflaechen(&f).into_iter();
        teile
            .map(|((teil, kante), _)| Traufe { teil, kante })
            .collect()
    };
    let dachliste = daecher(b).iter().map(|d| {
        let ablaeufe = d.ablaeufe.iter();
        let ablaeufe = ablaeufe
            .map(|a| json!({"id": a.id, "name": a.name, "x": rund(a.ort.x), "y": rund(a.ort.y)}));
        json!({"dach": d.id, "name": d.name, "traufen": flaechen(d),
            "ablaeufe": ablaeufe.collect::<Vec<_>>(),
            "beiwert": e.beiwerte.get(&d.id).map(|w| w.wert)})
    });
    let regen = e.regen.as_ref();
    let befunde = match auswerten(b, &mut Default::default()) {
        Ok(a) => offenes(b, &a),
        Err(e) => vec![e],
    };
    Ok(json!({
        "regen": regen.map(|r| json!({"spende": r.spende, "dauer": r.dauer})),
        "daecher": liste(dachliste, 1500),
        "rinnen": liste(e.rinnen.iter().map(|r| json!(r)), 900),
        "fallrohre": liste(e.fallrohre.iter().map(|f| json!(f)), 900),
        "offen": liste(befunde.iter().map(|t| json!(t)), 400),
    }))
}

/// Was für vollständige Abflüsse fehlt, mit Namen.
fn offenes(b: &Book, a: &Auswertung) -> Vec<String> {
    let e = &b.regenwasser;
    let mut out = Vec::new();
    if e.regen.is_none() {
        out.push("Regenspende fehlt.".to_owned());
    }
    for d in daecher(b) {
        if !e.beiwerte.contains_key(&d.id) && begruenung::dachbeiwert_noetig(b, &d.id) {
            out.push(format!("{} · Abflussbeiwert fehlt.", d.name));
        }
    }
    let rohre = e.fallrohre.iter().filter(|f| f.ziel.is_none());
    let rohre: Vec<&str> = rohre.map(|f| f.name.as_str()).collect();
    if !rohre.is_empty() {
        out.push(format!("Einleitstelle fehlt: {}.", rohre.join(", ")));
    }
    let befunde = a.netz.befunde.iter();
    out.extend(
        befunde
            .filter(|x| x.stufe == Stufe::Offen)
            .map(|x| x.text.clone()),
    );
    let mut da = BTreeSet::new();
    out.retain(|t| da.insert(t.clone()));
    out
}

/// Nennt fehlende Werte und Belege, bevor der Vorgang gelesen wird.
fn vollstaendig(v: &Value) -> R<()> {
    let noetig: &[(&str, &str)] = match v["vorgang"].as_str() {
        Some("regen") => &[
            ("/regen/spende", "Regenspende"),
            ("/regen/dauer", "Regendauer"),
            ("/regen/beleg/quelle", "Quelle"),
            ("/regen/beleg/stand", "Stand der Quelle"),
        ],
        Some("beiwert") => &[
            ("/dach", "Dach"),
            ("/wert", "Abflussbeiwert"),
            ("/beleg/quelle", "Quelle"),
            ("/beleg/stand", "Stand der Quelle"),
        ],
        Some("rinne") => &[
            ("/rinne/name", "Name der Rinne"),
            ("/rinne/dach", "Dach"),
            ("/rinne/traufen", "Traufen"),
            ("/rinne/ablaeufe", "Abläufe"),
        ],
        Some("fallrohr") => &[
            ("/fallrohr/name", "Name des Fallrohrs"),
            ("/fallrohr/ablaeufe", "Abläufe"),
        ],
        Some("rueckhaltung" | "versickerung") => {
            return Err("Dafür gibt es den Fachauftrag „Rückhaltung und Versickerung“.".into());
        }
        Some(v) if v.starts_with("netz") => {
            return Err("Dafür gibt es den Fachauftrag „Grundstücksentwässerung“.".into());
        }
        _ => &[],
    };
    let leer = |x: &Value| x.is_null() || x.as_str().is_some_and(|t| t.trim().is_empty());
    let fehlt: Vec<&str> = noetig
        .iter()
        .filter(|(pfad, _)| v.pointer(pfad).is_none_or(leer))
        .map(|(_, name)| *name)
        .collect();
    if fehlt.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "Im Auftrag fehlt: {}. Bitte ergänzen.",
            fehlt.join(", ")
        ))
    }
}

/// Der Vorgang mit dauerhaften Kennungen. Unbekannte Kennungen lehnt er ab.
fn lesen(b: &Book, text: &str) -> R<(Vorgang, Option<String>)> {
    let daten: Value =
        serde_json::from_str(text).map_err(|e| format!("Entwässerungsvorgang unlesbar: {e}"))?;
    vollstaendig(&daten)?;
    let e = &b.regenwasser;
    let mut v = Vorgang::aus_json(text)?;
    let mut quelle = None;
    match &mut v {
        Vorgang::Rinne { rinne } => {
            if rinne.id == NEU {
                rinne.id = crate::baukoerper::uid();
            } else {
                let alt = e.rinnen.iter().find(|r| r.id == rinne.id);
                let alt = alt.ok_or("Diese Rinne gibt es nicht.")?;
                // BIM-13: Nicht genannte Maße bleiben.
                if daten.pointer("/rinne/masse").is_none() {
                    rinne.masse = alt.masse;
                }
            }
        }
        Vorgang::Fallrohr { fallrohr } => {
            if fallrohr.id == NEU {
                fallrohr.id = crate::baukoerper::uid();
            } else {
                let alt = e.fallrohre.iter().find(|f| f.id == fallrohr.id);
                let alt = alt.ok_or("Dieses Fallrohr gibt es nicht.")?;
                // Ein nicht genanntes Ziel bleibt. Mit null entfällt es.
                if daten.pointer("/fallrohr/ziel").is_none() {
                    fallrohr.ziel = alt.ziel.clone();
                }
                if daten.pointer("/fallrohr/masse").is_none() {
                    fallrohr.masse = alt.masse;
                }
            }
        }
        Vorgang::Regen { regen } => quelle = Some(&regen.beleg),
        Vorgang::Beiwert { beleg, .. } => quelle = Some(&*beleg),
        _ => {}
    }
    let quelle = quelle.map(|q| format!("{} · {}", q.quelle.trim(), q.stand.trim()));
    Ok((v, quelle))
}

/// Name mit vorangestellter Art, falls er sie nicht schon nennt.
fn mit_art(art: &str, name: &str) -> String {
    if name.starts_with(art) {
        name.to_owned()
    } else {
        format!("{art} · {name}")
    }
}
/// BIM-13: Eingetragene Maße, offene fehlen.
fn masstext(m: &[(Option<f64>, &str, &str)]) -> String {
    let da = m.iter().filter_map(|(v, name, einheit)| Some(format!(" · {name} {} {einheit}", komma((*v)?))));
    da.collect()
}
/// Alle Angaben einzeln. Kennungen dienen nur dem Vergleich.
fn eintraege(b: &Book) -> Vec<Eintrag> {
    let e = &b.regenwasser;
    let mut out = Vec::new();
    let beleg = |q: &Beleg| format!("Quelle: {} · {}", q.quelle, q.stand);
    if let Some(r) = &e.regen {
        let text = format!(
            "{} l/(s·ha) über {} min · {}",
            komma(r.spende),
            komma(r.dauer),
            beleg(&r.beleg)
        );
        out.push(("regen".into(), "Regenspende".into(), text));
    }
    let dachname = |id: &str| {
        let d = daecher(b).iter().find(|d| d.id == id);
        d.map_or("Fehlendes Dach", |d| d.name.as_str())
    };
    for (id, w) in &e.beiwerte {
        let titel = format!("{} · Abflussbeiwert", dachname(id));
        let text = format!("{} · {}", komma(w.wert), beleg(&w.beleg));
        out.push((format!("beiwert/{id}"), titel, text));
    }
    let ablaeufe = |ids: &[String]| {
        let alle = daecher(b).iter().flat_map(|d| &d.ablaeufe);
        let alle: BTreeMap<&str, &str> = alle.map(|a| (a.id.as_str(), a.name.as_str())).collect();
        let namen = ids.iter().map(|id| alle.get(id.as_str()).copied());
        let namen: Vec<&str> = namen.map(|n| n.unwrap_or("fehlender Ablauf")).collect();
        if namen.is_empty() {
            "kein Ablauf".to_owned()
        } else {
            namen.join(", ")
        }
    };
    for r in &e.rinnen {
        let traufen: Vec<String> = r.traufen.iter().map(|t| traufname(*t)).collect();
        let text = format!(
            "{} · {} → {}",
            dachname(&r.dach),
            traufen.join(", "),
            ablaeufe(&r.ablaeufe)
        );
        let text = text + &masstext(&[
            (r.masse.zuschnitt, "Zuschnitt", "mm"),
            (r.masse.breite, "Breite", "mm"),
            (r.masse.tiefe, "Tiefe", "mm"),
            (r.masse.gefaelle, "Gefälle", "mm/m"),
            (r.masse.absenkung, "unter Dachhaut", "mm"),
        ]) + &r.masse.bauform.map_or(String::new(), |f| format!(" · {}", f.titel()));
        out.push((format!("rinne/{}", r.id), mit_art("Rinne", &r.name), text));
    }
    for f in &e.fallrohre {
        let ziel = match &f.ziel {
            None => "Einleitstelle offen".to_owned(),
            Some(Ziel::Einleitung { name }) => name.clone(),
            Some(Ziel::Dach { dach, ort }) => format!(
                "{} bei ({} | {}) m",
                dachname(dach),
                zahl(ort.x, 2),
                zahl(ort.y, 2)
            ),
        };
        out.push((
            format!("fallrohr/{}", f.id),
            mit_art("Fallrohr", &f.name),
            format!("{} → {ziel}", ablaeufe(&f.ablaeufe))
                + &masstext(&[
                    (f.masse.durchmesser, "Durchmesser", "mm"),
                    (f.masse.ort.map(|p| p.x), "X", "m"),
                    (f.masse.ort.map(|p| p.y), "Y", "m"),
                    (f.masse.unten, "unteres Ende", "m"),
                ]),
        ));
    }
    out
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let (vorgang, quelle) = lesen(&p.book, text)?;
    let w = p.regenwasser_pruefen(std::slice::from_ref(&vorgang))?;
    let mut v = Vorschau::default();
    vergleiche(&mut v, &eintraege(&p.book), &eintraege(&w.book));
    v.betroffen = v.aenderungen.iter().map(|z| z.titel.clone()).collect();

    match &w.ergebnis {
        Err(e) => v.unsicher.push(format!("Noch kein Ergebnis: {e}")),
        Ok(neu) => {
            let alt = auswerten(&p.book, &mut Default::default()).ok();
            for f in &neu.fallrohre {
                let vorher = alt.as_ref().and_then(|a| {
                    let mut rohre = a.fallrohre.iter();
                    rohre.find(|x| x.id == f.id)
                });
                let grund = (vorher.and_then(|x| x.grund), f.grund);
                let abfluss = (vorher.and_then(|x| x.abfluss), f.abfluss);
                ergebnis(&mut v, &format!("{} · Dachfläche", f.name), grund, "m²");
                ergebnis(&mut v, &format!("{} · Abfluss", f.name), abfluss, "l/s");
            }
            let offen = offenes(&w.book, neu);
            for t in offen.iter().take(EINZELN) {
                v.unsicher.push(format!("Noch offen: {t}"));
            }
            if offen.len() > EINZELN {
                let mehr = offen.len() - EINZELN;
                v.unsicher
                    .push(format!("Noch offen: {mehr} weitere Punkte."));
            }
        }
    }
    herkunft(&mut v, quelle.as_slice());
    Ok(v)
}

fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    let (vorgang, _) = lesen(&p.book, text)?;
    p.regenwasser_setzen(&[vorgang])
}
