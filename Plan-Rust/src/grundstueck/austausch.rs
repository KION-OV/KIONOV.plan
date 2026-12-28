//! LAND-03 · Flurstücke, Entwurf und Umgebung als GeoJSON weitergeben.
//!
//! Andere Programme lesen die Flächen als gewöhnliches GeoJSON, Entwürfe sind
//! dort als solche gekennzeichnet. PLAN liest zusätzlich den Teil „kionov“ und
//! rechnet den Entwurf aus den amtlichen Flächen und den Schritten nach. Stimmt
//! eine Fläche nicht, wird die Datei abgewiesen.
//!
//! Kontextdateien, Auflagen und Freigaben sind nicht enthalten.
use super::flurstuecke::{Eingriff, Flaechenangabe, Parzelle};
use super::umgebung::{Ebene, Form, Hoehen, Objekt};
use super::*;
use serde_json::{json, Value};

const VERSION: u32 = 1;

/// Alles, was GeoJSON nicht kennt. Geometrie steht nur in den Objekten.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Kopf {
    version: u32,
    bezug: Bezug,
    quelle: Quelle,
    #[serde(default)]
    entwurf: Vec<Eingriff>,
    #[serde(default)]
    flaechen: Vec<Flaechenangabe>,
    #[serde(default)]
    kontrollen: Vec<Kontrollstrecke>,
    #[serde(default)]
    auswahl: Vec<String>,
    #[serde(default)]
    lage: Option<Lage>,
    /// Ebenen ohne Objekte.
    #[serde(default)]
    ebenen: Vec<Ebene>,
}

fn ring(r: &[XY]) -> Value {
    let mut r = r.to_vec();
    r.extend(r.first().copied());
    json!(r)
}
fn merkmal(p: &Parzelle, status: &str) -> Value {
    let f = &p.flurstueck;
    json!({
        "type": "Feature",
        "properties": {
            "art": "flurstueck",
            "kennung": f.kennung,
            "status": status,
            "herkunft": p.herkunft,
            "flaeche_m2": f.flaeche(),
        },
        "geometry": {"type": "Polygon", "coordinates": f.ringe().map(|r| ring(r)).collect::<Vec<_>>()},
    })
}

impl Grundstueck {
    /// Schreibt Kataster, Entwurf und Umgebung als GeoJSON.
    pub(crate) fn schreiben(&self) -> R<String> {
        let k = self.kataster.as_ref().ok_or("Ohne Kataster gibt es nichts weiterzugeben.")?;
        let amtlich = flurstuecke::rechnen(k, &[])?;
        let stand = self.parzellen()?;
        let kopf = Kopf {
            version: VERSION,
            bezug: self.bezug,
            quelle: k.quelle.clone(),
            entwurf: self.entwurf.clone(),
            flaechen: self.flaechen.clone(),
            kontrollen: self.kontrollen.clone(),
            auswahl: self.auswahl.clone(),
            lage: self.lage,
            ebenen: self.ebenen.iter().map(|e| Ebene { objekte: vec![], ..e.clone() }).collect(),
        };
        let mut features: Vec<Value> = amtlich.iter().map(|p| merkmal(p, "amtlich")).collect();
        features.extend(stand.iter().filter(|p| p.entwurf).map(|p| merkmal(p, "entwurf")));
        for e in &self.ebenen {
            for o in &e.objekte {
                let geometrie = match o.form {
                    Form::Punkt => json!({"type": "Point", "coordinates": o.punkte[0]}),
                    Form::Linie => json!({"type": "LineString", "coordinates": o.punkte}),
                    Form::Flaeche => json!({"type": "Polygon", "coordinates": [ring(&o.punkte)]}),
                };
                features.push(json!({
                    "type": "Feature",
                    "properties": {
                        "art": "umgebung",
                        "ebene": e.name,
                        "thema": e.art.titel(),
                        "name": o.name,
                        "quelle": e.quelle,
                        "stand": e.stand,
                        "hoehensystem": e.hoehensystem,
                        "gelaende_m": o.hoehen.gelaende,
                        "traufe_m": o.hoehen.traufe,
                        "oben_m": o.hoehen.oben,
                    },
                    "geometry": geometrie,
                }));
            }
        }
        let v = json!({
            "type": "FeatureCollection",
            "crs": {"type": "name", "properties": {"name": format!("urn:ogc:def:crs:EPSG::{}", self.bezug.epsg())}},
            "attribution": k.quelle.hinweis,
            "kionov": kopf,
            "features": features,
        });
        serde_json::to_string_pretty(&v).map_err(|e| e.to_string())
    }
}

/// Ist das eine von PLAN geschriebene Datei?
pub(crate) fn erkannt(text: &str) -> bool {
    text.contains("\"kionov\"") && serde_json::from_str::<Value>(text).is_ok_and(|v| v.get("kionov").is_some())
}

fn punkte(v: &Value) -> R<Vec<XY>> {
    serde_json::from_value(v.clone()).map_err(|_| "Koordinaten als Zahlenpaare angeben.".into())
}
fn ringe(v: &Value) -> R<Vec<Vec<XY>>> {
    v["geometry"]["coordinates"].as_array().ok_or("Fläche ohne Koordinaten.")?.iter().map(|r| punkte(r).map(|mut r| {
        // Genau der eigene Schlusspunkt, sonst nichts.
        if r.len() > 1 && r.first() == r.last() {
            r.pop();
        }
        r
    })).collect()
}

/// Liest eine von PLAN geschriebene Datei vollständig geprüft ein.
pub(crate) fn lesen(bytes: &[u8]) -> R<Grundstueck> {
    if bytes.len() > einlesen::MAX_BYTES {
        return Err("Bis zu 8 MiB je Datei.".into());
    }
    let v: Value = serde_json::from_slice(bytes).map_err(|e| format!("Datei nicht lesbar: {e}"))?;
    let teil = v.get("kionov").ok_or("Diese Datei stammt nicht aus PLAN. Bitte als Kataster einlesen.")?;
    if teil["version"] != json!(VERSION) {
        return Err("Die Datei stammt aus einer anderen Version von PLAN.".into());
    }
    let kopf: Kopf = serde_json::from_value(teil.clone()).map_err(|e| format!("Der Teil „kionov“ ist nicht lesbar: {e}"))?;
    let mut g = Grundstueck::neu(kopf.bezug)?;
    g.ebenen = kopf.ebenen;
    if g.ebenen.iter().any(|e| !e.objekte.is_empty()) {
        return Err("Die Objekte der Ebenen gehören in „features“.".into());
    }
    let mut amtlich = Vec::new();
    let mut flaechen: Vec<(String, String, f64)> = Vec::new();
    for f in v["features"].as_array().ok_or("Die Liste „features“ fehlt.")? {
        let e = &f["properties"];
        let text = |k: &str| e[k].as_str().map(str::to_owned).ok_or_else(|| format!("Angabe „{k}“ fehlt."));
        match e["art"].as_str() {
            Some("flurstueck") => {
                let (kennung, status) = (text("kennung")?, text("status")?);
                flaechen.push((kennung.clone(), status.clone(), e["flaeche_m2"].as_f64().ok_or_else(|| format!("Fläche von {kennung} fehlt."))?));
                match status.as_str() {
                    "amtlich" => {
                        let mut r = ringe(f)?.into_iter();
                        amtlich.push(Flurstueck { kennung, aussen: r.next().ok_or("Flurstück ohne Grenze.")?, innen: r.collect() });
                    }
                    "entwurf" => {}
                    s => return Err(format!("{kennung}: unbekannter Status „{s}“.")),
                }
            }
            Some("umgebung") => {
                let c = &f["geometry"]["coordinates"];
                let (form, punkte) = match f["geometry"]["type"].as_str() {
                    Some("Point") => (Form::Punkt, vec![serde_json::from_value(c.clone()).map_err(|_| "Koordinaten als Zahlenpaar angeben.")?]),
                    Some("LineString") => (Form::Linie, punkte(c)?),
                    Some("Polygon") => (Form::Flaeche, ringe(f)?.into_iter().next().ok_or("Fläche ohne Rand.")?),
                    _ => return Err("Unbekannte Geometrie in der Umgebung.".into()),
                };
                let hoehen = Hoehen { gelaende: e["gelaende_m"].as_f64(), traufe: e["traufe_m"].as_f64(), oben: e["oben_m"].as_f64() };
                let (ebene, name) = (text("ebene")?, text("name")?);
                g.ebenen
                    .iter_mut()
                    .find(|x| x.name == ebene)
                    .ok_or_else(|| format!("Ebene {ebene} fehlt in der Datei."))?
                    .objekte
                    .push(Objekt { name, form, punkte, hoehen });
            }
            _ => return Err("Die Datei enthält ein unbekanntes Objekt.".into()),
        }
    }
    g.kataster = Some(Kataster { bezug: kopf.bezug, quelle: kopf.quelle, flurstuecke: amtlich });
    g.entwurf = kopf.entwurf;
    g.flaechen = kopf.flaechen;
    g.kontrollen = kopf.kontrollen;
    g.auswahl = kopf.auswahl;
    g.lage = kopf.lage;
    g.validate()?;
    // Jede genannte Fläche muss zu Grenzverlauf und Entwurf passen.
    let amtlich = flurstuecke::rechnen(g.kataster.as_ref().ok_or("Kataster fehlt.")?, &[])?;
    let stand = g.parzellen()?;
    for (kennung, status, soll) in &flaechen {
        let liste = if status == "amtlich" { &amtlich } else { &stand };
        let ist = flurstuecke::finden(liste, kennung)
            .filter(|p| p.entwurf == (status == "entwurf"))
            .ok_or_else(|| format!("{kennung} ergibt sich nicht aus Kataster und Entwurf."))?
            .flurstueck
            .flaeche();
        if (ist - soll).abs() > 0.01 {
            return Err(format!("{kennung}: Die Datei nennt {} m², die Grenze ergibt {} m².", de(*soll, 2), de(ist, 2)));
        }
    }
    if flaechen.iter().filter(|f| f.1 == "entwurf").count() != stand.iter().filter(|p| p.entwurf).count() {
        return Err("Die Entwürfe der Datei passen nicht zu ihren Schritten.".into());
    }
    Ok(g)
}

/// Übernimmt eine gelesene Datei in das Grundstück. Auflagen und Kontext des
/// Projekts bleiben.
pub(super) fn uebernehmen(g: &mut Grundstueck, neu: Grundstueck) -> R<String> {
    if neu.bezug != g.bezug {
        return Err(format!("Falsches Bezugssystem: Die Datei liegt in {}, das Grundstück in {}.", neu.bezug.text(), g.bezug.text()));
    }
    if !g.entwurf.is_empty() && g.entwurf != neu.entwurf {
        return Err("Das Projekt enthält eigene Entwürfe. Diese zuerst aufheben.".into());
    }
    let zahl = neu.kataster.as_ref().map_or(0, |k| k.flurstuecke.len());
    let t = format!("{zahl} Flurstücke, {} Entwurfsschritte und {} Ebenen übernommen.", neu.entwurf.len(), neu.ebenen.len());
    g.kataster = neu.kataster;
    g.entwurf = neu.entwurf;
    g.auswahl = neu.auswahl;
    g.lage = g.lage.or(neu.lage);
    g.flaechen.retain(|a| !neu.flaechen.iter().any(|b| b.flurstueck == a.flurstueck));
    g.flaechen.extend(neu.flaechen);
    g.kontrollen.retain(|a| !neu.kontrollen.iter().any(|b| b.name == a.name));
    g.kontrollen.extend(neu.kontrollen);
    g.ebenen.retain(|a| !neu.ebenen.iter().any(|b| b.name.trim().to_lowercase() == a.name.trim().to_lowercase()));
    g.ebenen.extend(neu.ebenen);
    Ok(t)
}
