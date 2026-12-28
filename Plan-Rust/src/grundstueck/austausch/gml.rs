//! LAND-15 · Flurstücke, Entwürfe und Umgebung als GML.
//!
//! Geometrie und Bezugssystem folgen GML 3.2. Flurstück, Flurstücksentwurf und
//! Umgebungsobjekt sind eigene Objektarten von PLAN ohne veröffentlichtes
//! Anwendungsschema. Das ist kein amtliches Katasterformat.
//!
//! Achsenfolge: Die metrischen Systeme des Grundstücks führen in EPSG zuerst
//! Ost, dann Nord. So stehen die Werte in jeder Koordinatenliste, und die
//! Achsen sind zusätzlich benannt. Eine Datei mit anderer Angabe wird
//! abgewiesen und nicht still gedreht.
use super::*;
use std::fmt::Write;
use xml::escape::escape_str_attribute as esc;

const NS: &str = "urn:kionov:plan:grundstueck:1";
const FLUR: &str = "Flurstueck";
const ENTWURF: &str = "Flurstuecksentwurf";
const UMGEBUNG: &str = "Umgebungsobjekt";

/// Namen der Achsen Ost und Nord in der Schreibweise des Systems.
fn achsen(b: Bezug) -> &'static str {
    if b.gauss_boaga() { "X Y" } else { "E N" }
}
fn urn(b: Bezug) -> String {
    format!("urn:ogc:def:crs:EPSG::{}", b.epsg())
}
fn liste(r: &[XY], schliessen: bool) -> String {
    let mut out = String::new();
    for [x, y] in r.iter().chain(r.first().filter(|_| schliessen)) {
        write!(out, "{}{x} {y}", if out.is_empty() { "" } else { " " }).unwrap();
    }
    out
}

// ------------------------------------------------------------- Schreiben

fn geometrie(id: &str, srs: &str, form: Form, ringe: &[&[XY]]) -> String {
    let kopf = format!("gml:id=\"{id}\" srsName=\"{srs}\" srsDimension=\"2\"");
    match form {
        Form::Punkt => format!("<gml:Point {kopf}><gml:pos>{}</gml:pos></gml:Point>", liste(ringe[0], false)),
        Form::Linie => format!("<gml:LineString {kopf}><gml:posList>{}</gml:posList></gml:LineString>", liste(ringe[0], false)),
        Form::Flaeche => {
            let mut out = format!("<gml:Polygon {kopf}>");
            for (i, r) in ringe.iter().enumerate() {
                let t = if i == 0 { "exterior" } else { "interior" };
                write!(out, "<gml:{t}><gml:LinearRing><gml:posList>{}</gml:posList></gml:LinearRing></gml:{t}>", liste(r, true)).unwrap();
            }
            out + "</gml:Polygon>"
        }
    }
}

pub(super) fn schreiben(i: &Inhalt) -> R<String> {
    let alle = i.merkmale.iter().flat_map(|m| match m {
        Merkmal::Flur(p, _) => &p.flurstueck.aussen,
        Merkmal::Umgebung(_, o) => &o.punkte,
    });
    let [lo, hi] = pruefung::rahmen(alle).ok_or(OHNE_KATASTER)?;
    let srs = urn(i.kopf.bezug);
    let stand = serde_json::to_string(&i.kopf).map_err(|e| e.to_string())?;
    let mut out = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<gml:FeatureCollection xmlns:gml=\"http://www.opengis.net/gml/3.2\" xmlns:kionov=\"{NS}\" gml:id=\"grundstueck\">\n<gml:metaDataProperty><gml:GenericMetaData><kionov:projektstand>{}</kionov:projektstand></gml:GenericMetaData></gml:metaDataProperty>\n<gml:description>{}</gml:description>\n<gml:boundedBy><gml:Envelope srsName=\"{srs}\" srsDimension=\"2\" axisLabels=\"{}\" uomLabels=\"m m\"><gml:lowerCorner>{} {}</gml:lowerCorner><gml:upperCorner>{} {}</gml:upperCorner></gml:Envelope></gml:boundedBy>\n",
        esc(&stand),
        esc(&i.kopf.hinweise().join(" ")),
        achsen(i.kopf.bezug),
        lo[0],
        lo[1],
        hi[0],
        hi[1],
    );
    for (n, m) in i.merkmale.iter().enumerate() {
        let id = format!("o{}", n + 1);
        let (art, name, form, ringe): (_, _, _, Vec<&[XY]>) = match m {
            Merkmal::Flur(p, _) => {
                let f = &p.flurstueck;
                let ringe = f.ringe().map(Vec::as_slice).collect();
                if p.entwurf {
                    (ENTWURF, format!("{} · Entwurf", f.kennung), Form::Flaeche, ringe)
                } else {
                    (FLUR, f.kennung.clone(), Form::Flaeche, ringe)
                }
            }
            Merkmal::Umgebung(_, o) => (UMGEBUNG, o.name.clone(), o.form, vec![o.punkte.as_slice()]),
        };
        write!(out, "<gml:featureMember><kionov:{art} gml:id=\"{id}\">\n<gml:name>{}</gml:name>\n", esc(&name)).unwrap();
        for (k, v) in angaben(&i.kopf, m) {
            writeln!(out, "<kionov:{k}>{}</kionov:{k}>", esc(&v)).unwrap();
        }
        writeln!(out, "<kionov:geometrie>{}</kionov:geometrie>\n</kionov:{art}></gml:featureMember>", geometrie(&format!("{id}.g"), &srs, form, &ringe)).unwrap();
    }
    out.push_str("</gml:FeatureCollection>\n");
    Ok(out)
}

// ----------------------------------------------------------------- Lesen

pub(super) fn erkannt(text: &str) -> bool {
    text.contains(NS) || text.contains(ENTWURF)
}

#[derive(Default)]
struct Objektteil {
    angaben: Angaben,
    form: Option<Form>,
    ringe: Vec<Vec<XY>>,
}

pub(super) fn lesen(text: &str) -> R<Inhalt> {
    use xml::reader::{EventReader, XmlEvent};
    if !erkannt(text) {
        return Err(FREMD.into());
    }
    if text.contains("<!DOCTYPE") || text.contains("<!ENTITY") {
        return Err("GML mit eigenen XML-Deklarationen wird nicht gelesen.".into());
    }
    let mut kopf: Option<Kopf> = None;
    let mut merkmale = Vec::new();
    let mut pfad: Vec<String> = Vec::new();
    let mut puffer = String::new();
    let mut teil = Objektteil::default();
    let mut bezuege: Vec<Bezug> = Vec::new();
    let mut achsfolge: Option<String> = None;
    for e in EventReader::from_str(text) {
        match e.map_err(|e| format!("GML nicht lesbar: {e}"))? {
            XmlEvent::StartElement { name, attributes, .. } => {
                for a in &attributes {
                    match a.name.local_name.as_str() {
                        "srsName" => {
                            let b = Bezug::erkennen(&a.value)?.bezug;
                            if !bezuege.contains(&b) {
                                bezuege.push(b);
                            }
                        }
                        "srsDimension" if a.value != "2" => return Err("GML: Der Austausch enthält nur Lagekoordinaten mit zwei Werten je Punkt.".into()),
                        "axisLabels" => achsfolge = Some(a.value.clone()),
                        _ => {}
                    }
                }
                if pfad.last().is_some_and(|p| p == "featureMember") {
                    teil = Objektteil::default();
                }
                puffer.clear();
                pfad.push(name.local_name);
            }
            XmlEvent::Characters(s) | XmlEvent::CData(s) | XmlEvent::Whitespace(s) => puffer.push_str(&s),
            XmlEvent::EndElement { name } => {
                pfad.pop();
                let n = name.local_name.as_str();
                let eigen = name.namespace.as_deref() == Some(NS);
                match n {
                    "projektstand" if eigen => {
                        let v: Value = serde_json::from_str(&puffer).map_err(|e| format!("Der Projektstand in der Datei ist nicht lesbar: {e}"))?;
                        kopf = Some(Kopf::lesen(&v)?);
                    }
                    "posList" | "pos" => {
                        // Zuerst der äußere Ring, danach die inneren.
                        if pfad.iter().any(|p| p == "interior") == teil.ringe.is_empty() {
                            return Err("GML: Ein Innenring steht ohne seine Außengrenze.".into());
                        }
                        teil.ringe.push(koordinaten(&puffer)?);
                    }
                    "Point" => teil.form = Some(Form::Punkt),
                    "LineString" => teil.form = Some(Form::Linie),
                    "Polygon" => teil.form = Some(Form::Flaeche),
                    _ if pfad.last().is_some_and(|p| p == "featureMember") => merkmale.push(abschliessen(n, std::mem::take(&mut teil))?),
                    _ if eigen && n != "geometrie" => teil.angaben.push((n.to_owned(), puffer.clone())),
                    _ => {}
                }
                puffer.clear();
            }
            _ => {}
        }
    }
    let kopf = kopf.ok_or("Der Datei fehlt der Projektstand mit den Entwurfsschritten. Vermutlich hat ein anderes Programm sie neu gespeichert. Bitte die Datei direkt aus PLAN verwenden.")?;
    if bezuege != [kopf.bezug] {
        return Err(format!("Falsches Bezugssystem: Geometrie und Projektstand der Datei nennen nicht beide {}.", kopf.bezug.text()));
    }
    if achsfolge.as_deref() != Some(achsen(kopf.bezug)) {
        return Err("GML: Die Achsenfolge fehlt oder ist eine andere. Der Austausch nennt immer zuerst Ost, dann Nord.".into());
    }
    Ok(Inhalt { kopf, merkmale })
}

fn koordinaten(text: &str) -> R<Vec<XY>> {
    let z = text
        .split_whitespace()
        .map(|t| t.parse::<f64>().ok().filter(|v| v.is_finite()).ok_or("GML: Koordinate nicht lesbar."))
        .collect::<Result<Vec<_>, _>>()?;
    if z.is_empty() || z.len() % 2 != 0 {
        return Err("GML: Koordinatenzahl passt nicht zur Dimension.".into());
    }
    Ok(z.chunks_exact(2).map(|c| [c[0], c[1]]).collect())
}

fn abschliessen(art: &str, mut teil: Objektteil) -> R<Merkmal> {
    let form = teil.form.ok_or("Die Datei enthält ein Objekt ohne Geometrie.")?;
    if form == Form::Flaeche {
        for r in &mut teil.ringe {
            if r.len() < 4 || r.first() != r.last() {
                return Err("GML: Ein Ring ist nicht geschlossen.".into());
            }
            r.pop();
        }
    }
    let m = merkmal_lesen(&teil.angaben, form, teil.ringe)?;
    // Objektart und Status müssen dasselbe sagen.
    let soll = match &m {
        Merkmal::Flur(p, _) if p.entwurf => ENTWURF,
        Merkmal::Flur(..) => FLUR,
        Merkmal::Umgebung(..) => UMGEBUNG,
    };
    if art != soll {
        return Err(format!("Ein Objekt der Art {art} ist laut seinen Angaben ein {soll}. Die Datei wurde verändert."));
    }
    Ok(m)
}
