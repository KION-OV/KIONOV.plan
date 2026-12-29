//! LAND-03, LAND-15 · Flurstücke, Entwurf und Umgebung als GeoJSON, DXF oder
//! GML weitergeben.
//!
//! Andere Programme lesen die Flächen als gewöhnliche Geometrie, Entwürfe sind
//! dort als solche gekennzeichnet. PLAN liest zusätzlich den Projektstand der
//! Datei, in GeoJSON den Teil „kionov“, und rechnet den Entwurf aus den
//! amtlichen Flächen und den Schritten nach. Stimmt eine Fläche nicht, wird
//! die Datei abgewiesen.
//!
//! Kontextdateien, Auflagen und Freigaben sind nicht enthalten.
use super::flurstuecke::{Eingriff, Flaechenangabe, Parzelle};
use super::umgebung::{Ebene, Form, Hoehen, Objekt};
use super::*;
use serde_json::{json, Value};

mod dxf; // LAND-15
mod gml; // LAND-15
#[cfg(test)]
mod tests; // LAND-15
mod umfang; // LAND-15

const VERSION: u32 = 1;
const FREMD: &str = "Diese Datei stammt nicht aus PLAN. Bitte als Kataster einlesen.";
const OHNE_KATASTER: &str = "Ohne Kataster gibt es nichts weiterzugeben.";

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

impl Kopf {
    fn lesen(teil: &Value) -> R<Self> {
        if teil["version"] != json!(VERSION) {
            return Err("Die Datei stammt aus einer anderen Version von PLAN.".into());
        }
        serde_json::from_value(teil.clone()).map_err(|e| format!("Der Projektstand in der Datei ist nicht lesbar: {e}"))
    }
}

/// Ein Objekt der Datei, unabhängig vom Format.
enum Merkmal {
    /// Flurstück oder Entwurf mit der in der Datei genannten Fläche.
    Flur(Parzelle, f64),
    /// Objekt der genannten Ebene.
    Umgebung(String, Objekt),
}
struct Inhalt {
    kopf: Kopf,
    merkmale: Vec<Merkmal>,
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
    fn kopf(&self, k: &Kataster) -> Kopf {
        Kopf {
            version: VERSION,
            bezug: self.bezug,
            quelle: k.quelle.clone(),
            entwurf: self.entwurf.clone(),
            flaechen: self.flaechen.clone(),
            kontrollen: self.kontrollen.clone(),
            auswahl: self.auswahl.clone(),
            lage: self.lage,
            ebenen: self.ebenen.iter().map(|e| Ebene { objekte: vec![], ..e.clone() }).collect(),
        }
    }
    /// Kataster, Entwürfe und Umgebung in der Reihenfolge der Datei.
    fn inhalt(&self) -> R<Inhalt> {
        let k = self.kataster.as_ref().ok_or(OHNE_KATASTER)?;
        let flur = |p: Parzelle| {
            let m2 = p.flurstueck.flaeche();
            Merkmal::Flur(p, m2)
        };
        let mut merkmale: Vec<Merkmal> = flurstuecke::rechnen(k, &[])?.into_iter().map(flur).collect();
        merkmale.extend(self.parzellen()?.into_iter().filter(|p| p.entwurf).map(flur));
        merkmale.extend(self.ebenen.iter().flat_map(|e| e.objekte.iter().map(|o| Merkmal::Umgebung(e.name.clone(), o.clone()))));
        Ok(Inhalt { kopf: self.kopf(k), merkmale })
    }
    /// Schreibt die Datei im gewählten Format.
    pub(crate) fn ausgeben(&self, format: Format) -> R<String> {
        let text = match format {
            Format::GeoJson => return self.schreiben(),
            Format::Dxf => dxf::schreiben(&self.inhalt()?)?,
            Format::Gml => gml::schreiben(&self.inhalt()?)?,
            Format::Osm | Format::Karte => return Err("Flurstücke als GeoJSON, DXF oder GML ausgeben.".into()),
        };
        if text.len() > einlesen::MAX_BYTES {
            return Err(format!("Als {} wäre die Datei größer als 8 MiB und ließe sich nicht wieder einlesen. Das Kataster enger zuschneiden.", format.name()));
        }
        Ok(text)
    }
    /// Schreibt Kataster, Entwurf und Umgebung als GeoJSON.
    pub(crate) fn schreiben(&self) -> R<String> {
        let k = self.kataster.as_ref().ok_or(OHNE_KATASTER)?;
        let amtlich = flurstuecke::rechnen(k, &[])?;
        let stand = self.parzellen()?;
        let kopf = self.kopf(k);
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

/// Angaben zu einem Objekt als Name und Wert, gleich in DXF und GML. Die
/// Einheit steht im Namen. Leere Angaben fehlen.
type Angaben = Vec<(String, String)>;

fn angaben(kopf: &Kopf, m: &Merkmal) -> Angaben {
    let mut a = Vec::new();
    let mut neu = |k: &str, v: &str| {
        if !v.is_empty() {
            a.push((k.to_owned(), v.to_owned()));
        }
    };
    match m {
        Merkmal::Flur(p, m2) => {
            neu("kennung", &p.flurstueck.kennung);
            neu("status", if p.entwurf { "entwurf" } else { "amtlich" });
            for h in &p.herkunft {
                neu("herkunft", h);
            }
            neu("flaeche_m2", &m2.to_string());
            neu("quelle", &kopf.quelle.hinweis);
        }
        Merkmal::Umgebung(ebene, o) => {
            // Vollständig zerlegt, damit ein neues Feld am Objekt hier auffällt.
            let Objekt { name, form: _, punkte: _, hoehen: Hoehen { gelaende, traufe, oben } } = o;
            neu("ebene", ebene);
            neu("name", name);
            if let Some(e) = kopf.ebenen.iter().find(|e| e.name == *ebene) {
                neu("thema", e.art.titel());
                neu("quelle", &e.quelle);
                neu("stand", &e.stand);
                neu("hoehensystem", &e.hoehensystem);
            }
            for (k, h) in [("gelaende_m", gelaende), ("traufe_m", traufe), ("oben_m", oben)] {
                neu(k, &h.map_or(String::new(), |h| h.to_string()));
            }
        }
    }
    a
}
/// Baut das Objekt aus seinen Angaben und der gelesenen Geometrie.
fn merkmal_lesen(a: &Angaben, form: Form, mut ringe: Vec<Vec<XY>>) -> R<Merkmal> {
    let alle = |k: &'static str| a.iter().filter(move |x| x.0 == k).map(|x| x.1.as_str());
    let text = |k: &'static str| alle(k).next().map(str::to_owned).ok_or_else(|| format!("Angabe „{k}“ fehlt."));
    let zahl = |k: &'static str| -> R<Option<f64>> {
        let Some(t) = alle(k).next() else { return Ok(None) };
        t.parse::<f64>().ok().filter(|v| v.is_finite()).map(Some).ok_or_else(|| format!("Angabe „{k}“ ist keine Zahl."))
    };
    if ringe.is_empty() {
        return Err("Die Datei enthält ein Objekt ohne Geometrie.".into());
    }
    let erster = ringe.remove(0);
    if alle("ebene").next().is_none() {
        let kennung = text("kennung")?;
        if form != Form::Flaeche {
            return Err(format!("{kennung}: Die Grenze ist nicht geschlossen."));
        }
        let entwurf = entwurf_status(&kennung, &text("status")?)?;
        let m2 = zahl("flaeche_m2")?.ok_or_else(|| format!("Fläche von {kennung} fehlt."))?;
        let herkunft = alle("herkunft").map(str::to_owned).collect();
        return Ok(Merkmal::Flur(Parzelle { flurstueck: Flurstueck { kennung, aussen: erster, innen: ringe }, entwurf, herkunft }, m2));
    }
    let name = text("name")?;
    if !ringe.is_empty() {
        return Err(format!("{name}: Objekte der Umgebung haben keine Innenringe."));
    }
    let hoehen = Hoehen { gelaende: zahl("gelaende_m")?, traufe: zahl("traufe_m")?, oben: zahl("oben_m")? };
    Ok(Merkmal::Umgebung(text("ebene")?, Objekt { name, form, punkte: erster, hoehen }))
}
fn entwurf_status(kennung: &str, status: &str) -> R<bool> {
    match status {
        "amtlich" => Ok(false),
        "entwurf" => Ok(true),
        s => Err(format!("{kennung}: unbekannter Status „{s}“.")),
    }
}

/// Ist das eine von PLAN geschriebene Datei?
pub(crate) fn erkannt(text: &str) -> bool {
    dxf::erkannt(text) || gml::erkannt(text) || geojson_erkannt(text)
}
fn geojson_erkannt(text: &str) -> bool {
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

/// Liest eine von PLAN geschriebene Datei vollständig geprüft ein. Das Format
/// ergibt sich aus dem Inhalt.
pub(crate) fn lesen(bytes: &[u8]) -> R<Grundstueck> {
    if bytes.len() > einlesen::MAX_BYTES {
        return Err("Bis zu 8 MiB je Datei.".into());
    }
    let text = std::str::from_utf8(bytes).map_err(|_| "Bitte UTF-8 verwenden.")?.trim_start_matches('\u{feff}').trim_start();
    zusammensetzen(match text.chars().next() {
        Some('{') => geojson_lesen(text)?,
        Some('<') => gml::lesen(text)?,
        _ => dxf::lesen(text)?,
    })
}
fn geojson_lesen(text: &str) -> R<Inhalt> {
    let v: Value = serde_json::from_str(text).map_err(|e| format!("Datei nicht lesbar: {e}"))?;
    let kopf = Kopf::lesen(v.get("kionov").ok_or(FREMD)?)?;
    let mut merkmale = Vec::new();
    for f in v["features"].as_array().ok_or("Die Liste „features“ fehlt.")? {
        let e = &f["properties"];
        let text = |k: &str| e[k].as_str().map(str::to_owned).ok_or_else(|| format!("Angabe „{k}“ fehlt."));
        match e["art"].as_str() {
            Some("flurstueck") => {
                let kennung = text("kennung")?;
                let m2 = e["flaeche_m2"].as_f64().ok_or_else(|| format!("Fläche von {kennung} fehlt."))?;
                let entwurf = entwurf_status(&kennung, &text("status")?)?;
                let mut r = ringe(f)?.into_iter();
                let flurstueck = Flurstueck { kennung, aussen: r.next().ok_or("Flurstück ohne Grenze.")?, innen: r.collect() };
                let herkunft = serde_json::from_value(e["herkunft"].clone()).map_err(|_| "Angabe „herkunft“ ist nicht lesbar.")?;
                merkmale.push(Merkmal::Flur(Parzelle { flurstueck, entwurf, herkunft }, m2));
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
                merkmale.push(Merkmal::Umgebung(text("ebene")?, Objekt { name: text("name")?, form, punkte, hoehen }));
            }
            _ => return Err("Die Datei enthält ein unbekanntes Objekt.".into()),
        }
    }
    Ok(Inhalt { kopf, merkmale })
}

/// Gleiche Grenzpunkte auf 1 mm, gleich an welchem Punkt ein Ring beginnt.
fn gleiche_grenze(a: &Flurstueck, b: &Flurstueck) -> bool {
    let laengen = |f: &Flurstueck| f.ringe().map(Vec::len).collect::<Vec<_>>();
    let trifft = |f: &Flurstueck, p: XY| f.punkte().any(|&q| flurstuecke::weg(p, q) <= flurstuecke::GLEICH);
    laengen(a) == laengen(b) && a.punkte().all(|&p| trifft(b, p)) && b.punkte().all(|&p| trifft(a, p))
}

/// Stellt das Grundstück her. Amtlich wird nur, was die Datei amtlich nennt.
/// Entwürfe entstehen aus ihren Schritten neu und müssen zur Datei passen.
fn zusammensetzen(Inhalt { kopf, merkmale }: Inhalt) -> R<Grundstueck> {
    let mut g = Grundstueck::neu(kopf.bezug)?;
    g.ebenen = kopf.ebenen;
    if g.ebenen.iter().any(|e| !e.objekte.is_empty()) {
        return Err("Die Objekte der Ebenen gehören nicht in den Projektstand der Datei.".into());
    }
    let mut amtlich = Vec::new();
    let mut genannt = Vec::new();
    for m in merkmale {
        match m {
            Merkmal::Flur(p, m2) => {
                if !p.entwurf {
                    amtlich.push(p.flurstueck.clone());
                }
                genannt.push((p, m2));
            }
            Merkmal::Umgebung(ebene, o) => g
                .ebenen
                .iter_mut()
                .find(|x| x.name == ebene)
                .ok_or_else(|| format!("Ebene {ebene} fehlt in der Datei."))?
                .objekte
                .push(o),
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
    for (p, soll) in &genannt {
        let kennung = &p.flurstueck.kennung;
        let q = flurstuecke::finden(if p.entwurf { &stand } else { &amtlich }, kennung)
            .filter(|q| q.entwurf == p.entwurf)
            .ok_or_else(|| format!("{kennung} ergibt sich nicht aus Kataster und Entwurf."))?;
        let ist = q.flurstueck.flaeche();
        if (ist - soll).abs() > 0.01 {
            return Err(format!("{kennung}: Die Datei nennt {} m², die Grenze ergibt {} m².", de(*soll, 2), de(ist, 2)));
        }
        if p.entwurf && (!gleiche_grenze(&p.flurstueck, &q.flurstueck) || p.herkunft != q.herkunft) {
            return Err(format!("{kennung}: Grenze oder Herkunft des Entwurfs passt nicht zu seinen Schritten."));
        }
    }
    if genannt.iter().filter(|(p, _)| p.entwurf).count() != stand.iter().filter(|p| p.entwurf).count() {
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
