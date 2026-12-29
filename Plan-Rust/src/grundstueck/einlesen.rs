//! Lesen lokaler Dateien. Kein Netzabruf. Alle Formate liefern zunächst
//! Rohgeometrie im Bezugssystem der Datei. Die Umrechnung folgt getrennt.
use super::bezug::{Bezug, Erkannt, XY};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};

type R<T> = Result<T, String>;

pub(crate) const MAX_BYTES: usize = 8 * 1024 * 1024;
const MAX_RINGPUNKTE: usize = 20_000;
const MAX_FLAECHEN: usize = 5_000;
const MAX_LINIEN: usize = 50_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Format {
    GeoJson,
    Dxf,
    Gml,
    Osm,
    Karte,
}
impl Format {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::GeoJson => "GeoJSON",
            Self::Dxf => "DXF",
            Self::Gml => "GML",
            Self::Osm => "OSM XML",
            Self::Karte => "Kartenbild",
        }
    }
    pub(crate) fn aus_endung(name: &str) -> R<Self> {
        let e = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
        Ok(match e.as_str() {
            "geojson" | "json" => Self::GeoJson,
            "dxf" => Self::Dxf,
            "gml" | "xml" => Self::Gml,
            "osm" => Self::Osm,
            "png" | "jpg" | "jpeg" => Self::Karte,
            _ => return Err("GeoJSON, DXF, GML, OSM, PNG oder JPEG wählen.".into()),
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct RohFlaeche {
    pub kennung: String,
    /// Erster Ring außen, weitere Ringe innen.
    pub ringe: Vec<Vec<XY>>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct RohLinie {
    pub art: String,
    pub punkte: Vec<XY>,
    pub geschlossen: bool,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Roh {
    /// Ausdrücklich in der Datei angegebenes Bezugssystem.
    pub bezug: Option<Erkannt>,
    pub flaechen: Vec<RohFlaeche>,
    pub linien: Vec<RohLinie>,
    /// Quellen- oder Lizenzhinweis aus der Datei.
    pub hinweis: Option<String>,
    /// Die Daten stammen erkennbar aus OpenStreetMap.
    pub osm: bool,
    pub meldungen: Vec<String>,
}

fn zahl(v: &Value) -> Option<f64> {
    v.as_f64().filter(|n| n.is_finite())
}
fn punkt(v: &Value) -> R<XY> {
    let a = v.as_array().ok_or("Koordinaten als Zahlenpaare angeben.")?;
    match (a.first().and_then(zahl), a.get(1).and_then(zahl)) {
        (Some(x), Some(y)) if a.len() <= 3 => Ok([x, y]),
        _ => Err("Koordinaten als Zahlenpaare angeben.".into()),
    }
}
fn kette(v: &Value) -> R<Vec<XY>> {
    let a = v.as_array().ok_or("Koordinatenliste fehlt.")?;
    if a.len() > MAX_RINGPUNKTE {
        return Err(format!("Höchstens {MAX_RINGPUNKTE} Punkte je Linie."));
    }
    a.iter().map(punkt).collect()
}
/// Entfernt den wiederholten Schlusspunkt und doppelte Folgepunkte.
pub(crate) fn ring_schliessen(mut r: Vec<XY>) -> Vec<XY> {
    r.dedup_by(|a, b| (a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9);
    if r.len() > 1 && r.first() == r.last() {
        r.pop();
    }
    r
}
fn polygon(v: &Value) -> R<Vec<Vec<XY>>> {
    let a = v.as_array().ok_or("Polygon ohne Ringe.")?;
    if a.is_empty() || a.len() > 1000 {
        return Err("Polygon mit 1 bis 1.000 Ringen angeben.".into());
    }
    a.iter().map(|r| kette(r).map(ring_schliessen)).collect()
}
const KENNUNG: [&str; 10] = [
    "kennung",
    "flurstueckskennzeichen",
    "flurstückskennzeichen",
    "nationalcadastralreference",
    "flurstueck",
    "flurstück",
    "parcel",
    "particella",
    "label",
    "name",
];
fn kennung(props: &Value, id: &Value, n: usize) -> String {
    let text = |v: &Value| match v {
        Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_owned()),
        Value::Number(x) => Some(x.to_string()),
        _ => None,
    };
    if let Some(o) = props.as_object() {
        let low: BTreeMap<String, &Value> = o.iter().map(|(k, v)| (k.to_lowercase(), v)).collect();
        for k in KENNUNG {
            if let Some(s) = low.get(k).and_then(|v| text(v)) {
                return s;
            }
        }
    }
    text(id).unwrap_or_else(|| format!("F{}", n + 1))
}
fn osm_art(props: &Value) -> String {
    let has = |k: &str| props.get(k).is_some_and(|v| !v.is_null());
    if has("building") {
        "Gebäude"
    } else if has("highway") {
        "Straße"
    } else if has("waterway") || props.get("natural").is_some_and(|v| v == "water") {
        "Gewässer"
    } else if has("boundary") {
        "Grenze laut OSM"
    } else if has("landuse") || has("natural") || has("leisure") {
        "Nutzung"
    } else {
        "Sonstiges"
    }
    .into()
}

pub(crate) fn geojson(text: &str) -> R<Roh> {
    let v: Value = serde_json::from_str(text).map_err(|e| format!("GeoJSON nicht lesbar: {e}"))?;
    let mut roh = Roh::default();
    if let Some(name) = v.pointer("/crs/properties/name").and_then(Value::as_str) {
        roh.bezug = Some(Bezug::erkennen(name)?);
    }
    for k in ["attribution", "copyright", "license", "licence"] {
        if let Some(s) = v.get(k).and_then(Value::as_str) {
            roh.hinweis = Some(s.trim().chars().take(240).collect());
        }
    }
    if v.get("elements").is_some() {
        return Err("Overpass-JSON bitte als OSM XML oder GeoJSON exportieren.".into());
    }
    let features: Vec<&Value> = match v["type"].as_str() {
        Some("FeatureCollection") => v["features"]
            .as_array()
            .ok_or("Die Liste „features“ fehlt.")?
            .iter()
            .collect(),
        Some("Feature") => vec![&v],
        Some(_) => vec![&v],
        None => return Err("GeoJSON ohne „type“.".into()),
    };
    for (i, f) in features.into_iter().enumerate() {
        let g = f.get("geometry").unwrap_or(f);
        let props = f.get("properties").unwrap_or(&Value::Null);
        let id = f.get("id").unwrap_or(&Value::Null);
        let osm = props.get("@id").or(id.as_str().map(|_| id)).and_then(Value::as_str).is_some_and(|s| {
            s.starts_with("way/") || s.starts_with("relation/") || s.starts_with("node/")
        }) || props.get("osm_id").is_some();
        roh.osm |= osm;
        let name = kennung(props, id, i);
        let art = osm_art(props);
        match g["type"].as_str() {
            Some("Polygon") => roh.flaechen.push(RohFlaeche {
                kennung: name,
                ringe: polygon(&g["coordinates"])?,
            }),
            Some("MultiPolygon") => {
                let teile = g["coordinates"].as_array().ok_or("MultiPolygon ohne Teile.")?;
                for (j, p) in teile.iter().enumerate() {
                    roh.flaechen.push(RohFlaeche {
                        kennung: if teile.len() > 1 { format!("{name} · Teil {}", j + 1) } else { name.clone() },
                        ringe: polygon(p)?,
                    });
                }
            }
            Some("LineString") => roh.linien.push(RohLinie {
                art,
                punkte: kette(&g["coordinates"])?,
                geschlossen: false,
            }),
            Some("MultiLineString") => {
                for l in g["coordinates"].as_array().ok_or("Linien fehlen.")? {
                    roh.linien.push(RohLinie {
                        art: art.clone(),
                        punkte: kette(l)?,
                        geschlossen: false,
                    });
                }
            }
            Some("Point") | Some("MultiPoint") | None => {}
            Some(t) => roh.meldungen.push(format!("Geometrie „{t}“ übersprungen.")),
        }
        if roh.flaechen.len() > MAX_FLAECHEN || roh.linien.len() > MAX_LINIEN {
            return Err("Ausschnitt zu groß. Bitte enger zuschneiden.".into());
        }
    }
    // Ohne crs-Angabe gilt nach RFC 7946 WGS84 Länge/Breite. Metrische
    // Werte ohne Angabe sind ein fehlendes, kein stilles UTM.
    if roh.bezug.is_none() {
        if let Some(p) = erster_punkt(&roh) {
            if Bezug::Wgs84.plausibel(p) {
                roh.bezug = Some(Erkannt { bezug: Bezug::Wgs84, breite_zuerst: false, hinweis: Some("Ohne crs-Angabe gilt nach RFC 7946 WGS84 Länge/Breite.".into()) });
            }
        }
    }
    Ok(roh)
}

pub(crate) fn erster_punkt(r: &Roh) -> Option<XY> {
    r.flaechen
        .iter()
        .flat_map(|f| f.ringe.iter().flatten())
        .chain(r.linien.iter().flat_map(|l| l.punkte.iter()))
        .copied()
        .next()
}

// ---------------------------------------------------------------- DXF

fn innen(p: XY, ring: &[XY]) -> bool {
    let mut c = false;
    let n = ring.len();
    for i in 0..n {
        let (a, b) = (ring[i], ring[(i + n - 1) % n]);
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] {
            c = !c;
        }
    }
    c
}
pub(crate) fn flaeche_signiert(r: &[XY]) -> f64 {
    let n = r.len();
    if n < 3 {
        return 0.;
    }
    let o = r[0];
    (0..n)
        .map(|i| {
            let (a, b) = (r[i], r[(i + 1) % n]);
            (a[0] - o[0]) * (b[1] - o[1]) - (b[0] - o[0]) * (a[1] - o[1])
        })
        .sum::<f64>()
        * 0.5
}

struct DxfPoly {
    layer: String,
    punkte: Vec<XY>,
    geschlossen: bool,
    bogen: bool,
}

/// Zeilenpaare aus Gruppencode und Wert einer ASCII-DXF.
pub(super) fn dxf_paare(text: &str) -> R<Vec<(i32, &str)>> {
    let mut lines: Vec<&str> = text.lines().map(str::trim).collect();
    while lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }
    if lines.len() % 2 != 0 {
        return Err("DXF unvollständig. Bitte als ASCII-DXF speichern.".into());
    }
    lines
        .chunks(2)
        .filter(|c| c.len() == 2)
        .map(|c| c[0].parse::<i32>().map(|k| (k, c[1])))
        .collect::<Result<_, _>>()
        .map_err(|_| "DXF nicht lesbar. Binäres DXF wird nicht unterstützt.".into())
}

/// ASCII-DXF mit LWPOLYLINE oder POLYLINE/VERTEX und TEXT/MTEXT als
/// Flurstücksnummer. Ineinanderliegende geschlossene Linien werden zu
/// Außen- und Innenringen. Offene Linien bleiben unberücksichtigt.
pub(crate) fn dxf(text: &str) -> R<Roh> {
    let pairs = dxf_paare(text)?;
    let mut roh = Roh::default();
    let mut einheit = 6;
    let mut polys: Vec<DxfPoly> = Vec::new();
    let mut texte: Vec<(XY, String)> = Vec::new();
    let mut i = 0;
    let wert = |s: &str| s.trim().parse::<f64>().ok().filter(|x| x.is_finite());
    while i < pairs.len() {
        let (k, v) = pairs[i];
        if k == 9 && v == "$INSUNITS" {
            if let Some(&(70, u)) = pairs.get(i + 1) {
                einheit = u.parse().unwrap_or(0);
            }
        }
        if k == 0 && (v == "LWPOLYLINE" || v == "POLYLINE" || v == "TEXT" || v == "MTEXT") {
            let typ = v;
            let mut p = DxfPoly { layer: String::new(), punkte: vec![], geschlossen: false, bogen: false };
            let mut x = None;
            let mut t = String::new();
            let mut at = [f64::NAN; 2];
            i += 1;
            while i < pairs.len() && pairs[i].0 != 0 {
                let (k, v) = pairs[i];
                match k {
                    8 => p.layer = v.into(),
                    70 if typ.ends_with("POLYLINE") => p.geschlossen = v.trim().parse::<i32>().unwrap_or(0) & 1 == 1,
                    42 if wert(v).is_some_and(|b| b.abs() > 1e-9) => p.bogen = true,
                    10 if typ == "LWPOLYLINE" => x = wert(v),
                    20 if typ == "LWPOLYLINE" => {
                        let (Some(a), Some(b)) = (x.take(), wert(v)) else {
                            return Err("DXF: Polylinienpunkt ohne Koordinaten.".into());
                        };
                        p.punkte.push([a, b])
                    }
                    10 => at[0] = wert(v).unwrap_or(f64::NAN),
                    20 => at[1] = wert(v).unwrap_or(f64::NAN),
                    1 => t = v.into(),
                    _ => {}
                }
                i += 1;
            }
            if typ == "POLYLINE" {
                // Klassische Polylinie: VERTEX-Einträge bis SEQEND.
                while i < pairs.len() && pairs[i] == (0, "VERTEX") {
                    i += 1;
                    let mut q = [f64::NAN; 2];
                    while i < pairs.len() && pairs[i].0 != 0 {
                        match pairs[i].0 {
                            10 => q[0] = wert(pairs[i].1).unwrap_or(f64::NAN),
                            20 => q[1] = wert(pairs[i].1).unwrap_or(f64::NAN),
                            42 if wert(pairs[i].1).is_some_and(|b| b.abs() > 1e-9) => p.bogen = true,
                            _ => {}
                        }
                        i += 1;
                    }
                    if q.iter().any(|v| !v.is_finite()) {
                        return Err("DXF: Polylinienpunkt ohne Koordinaten.".into());
                    }
                    p.punkte.push(q);
                }
            }
            if typ.ends_with("TEXT") {
                if at.iter().all(|v| v.is_finite()) && !t.trim().is_empty() {
                    // MTEXT-Formatierung wie \P oder {\f…;} entfernen.
                    let clean: String = t.split(';').next_back().unwrap_or(&t).replace("\\P", " ").replace(['{', '}'], "");
                    texte.push((at, clean.trim().to_owned()));
                }
            } else {
                if p.punkte.len() > MAX_RINGPUNKTE || polys.len() >= MAX_FLAECHEN {
                    return Err("DXF zu umfangreich. Bitte auf das Grundstück zuschneiden.".into());
                }
                polys.push(p);
            }
            continue;
        }
        i += 1;
    }
    let faktor = match einheit {
        6 => 1.,
        0 => {
            roh.meldungen.push("DXF ohne Einheit ($INSUNITS 0). Meter angenommen, bitte mit der Kontrollstrecke prüfen.".into());
            1.
        }
        4 => 0.001,
        5 => 0.01,
        _ => return Err(format!("DXF-Einheit {einheit} nicht unterstützt. Meter, Zentimeter oder Millimeter verwenden.")),
    };
    for (p, _) in &mut texte {
        *p = [p[0] * faktor, p[1] * faktor];
    }
    let mut ringe = Vec::new();
    let mut offen = 0;
    let mut boegen = 0;
    for p in polys {
        let r = ring_schliessen(p.punkte.iter().map(|q| [q[0] * faktor, q[1] * faktor]).collect());
        let zu = p.geschlossen || p.punkte.first() == p.punkte.last();
        if !zu || r.len() < 3 {
            offen += 1;
            if r.len() >= 2 {
                roh.linien.push(RohLinie { art: format!("DXF {}", p.layer), punkte: r, geschlossen: false });
            }
            continue;
        }
        boegen += p.bogen as usize;
        ringe.push(r);
    }
    if offen > 0 {
        roh.meldungen.push(format!("{offen} offene Linien nicht als Grenze verwendet."));
    }
    if boegen > 0 {
        roh.meldungen.push(format!("{boegen} Linien mit Bögen. Bögen als Sehnen übernommen, Fläche prüfen."));
    }
    // Verschachtelung: Ein Ring mit ungerader Tiefe ist ein Innenring des
    // kleinsten umschließenden Rings.
    let flaeche: Vec<f64> = ringe.iter().map(|r| flaeche_signiert(r).abs()).collect();
    let eltern: Vec<Option<usize>> = (0..ringe.len())
        .map(|i| {
            (0..ringe.len())
                .filter(|&j| j != i && flaeche[j] > flaeche[i] && ringe[i].iter().all(|&p| innen(p, &ringe[j]) || ringe[j].contains(&p)))
                .min_by(|&a, &b| flaeche[a].total_cmp(&flaeche[b]))
        })
        .collect();
    let tiefe = |mut i: usize| {
        let mut d = 0;
        while let Some(j) = eltern[i] {
            d += 1;
            i = j;
        }
        d
    };
    let mut index = HashMap::new();
    for i in 0..ringe.len() {
        if tiefe(i) % 2 == 0 {
            index.insert(i, roh.flaechen.len());
            roh.flaechen.push(RohFlaeche { kennung: String::new(), ringe: vec![ringe[i].clone()] });
        }
    }
    let mut enklaven = Vec::new();
    for i in 0..ringe.len() {
        if tiefe(i) % 2 == 1 {
            let j = index[&eltern[i].unwrap()];
            roh.flaechen[j].ringe.push(ringe[i].clone());
            // Eine beschriftete Aussparung ist zugleich ein eigenes
            // Flurstück, etwa eine Enklave. Im DXF steht die Linie einmal.
            if texte.iter().any(|(q, _)| innen(*q, &ringe[i])) {
                enklaven.push(RohFlaeche { kennung: String::new(), ringe: vec![ringe[i].clone()] });
            }
        }
    }
    roh.flaechen.extend(enklaven);
    for (n, f) in roh.flaechen.iter_mut().enumerate() {
        let ring = |q: &XY| innen(*q, &f.ringe[0]) && !f.ringe[1..].iter().any(|h| innen(*q, h));
        let mut namen: Vec<&str> = texte.iter().filter(|(q, _)| ring(q)).map(|(_, t)| t.as_str()).collect();
        namen.dedup();
        f.kennung = match namen.len() {
            0 => format!("F{}", n + 1),
            _ => namen.join(" / "),
        };
    }
    Ok(roh)
}

// ---------------------------------------------------------------- GML

fn lokal(name: &xml::name::OwnedName) -> String {
    name.local_name.to_ascii_lowercase()
}
fn zahlen(s: &str) -> R<Vec<f64>> {
    s.split(|c: char| c.is_whitespace() || c == ',')
        .filter(|t| !t.is_empty())
        .map(|t| t.parse::<f64>().ok().filter(|x| x.is_finite()).ok_or_else(|| "GML: Koordinate nicht lesbar.".to_owned()))
        .collect()
}

/// GML 2 und 3 inklusive ALKIS-, INSPIRE- und WFS-Struktur. Ein Feature
/// wird an `featureMember`, `member` oder `featureMembers` erkannt.
pub(crate) fn gml(text: &str) -> R<Roh> {
    use xml::reader::{EventReader, ParserConfig, XmlEvent};
    let cfg = ParserConfig::new()
        .trim_whitespace(true)
        .ignore_comments(true);
    let reader = EventReader::new_with_config(text.as_bytes(), cfg);
    let mut roh = Roh::default();
    // Je Element: lokaler Name und geerbtes srsName.
    let mut stapel: Vec<(String, Option<String>)> = Vec::new();
    let mut feature: Option<(usize, String, Vec<Vec<Vec<XY>>>, Option<String>)> = None;
    let mut polygon: Option<Vec<Vec<XY>>> = None;
    let mut ring: Option<Vec<XY>> = None;
    let mut dim = 2usize;
    let mut text_buf = String::new();
    let mut srs_gesehen: Option<String> = None;
    let mut anzahl = 0usize;
    for e in reader {
        let e = e.map_err(|e| format!("GML nicht lesbar: {e}"))?;
        match e {
            XmlEvent::StartElement { name, attributes, .. } => {
                let n = lokal(&name);
                let geerbt = stapel.last().and_then(|s| s.1.clone());
                let srs = attributes.iter().find(|a| a.name.local_name == "srsName").map(|a| a.value.clone()).or(geerbt);
                if let Some(d) = attributes.iter().find(|a| a.name.local_name == "srsDimension") {
                    dim = d.value.trim().parse().unwrap_or(2).clamp(2, 3);
                }
                if let Some(s) = &srs {
                    if srs_gesehen.as_ref().is_some_and(|v| v != s) {
                        return Err("GML enthält mehrere Bezugssysteme. Bitte einheitlich exportieren.".into());
                    }
                    srs_gesehen = Some(s.clone());
                }
                let eltern = stapel.last().map(|s| s.0.as_str()).unwrap_or("");
                if feature.is_none() && matches!(eltern, "featuremember" | "member" | "featuremembers") {
                    let id = attributes.iter().find(|a| a.name.local_name == "id").map(|a| a.value.clone()).unwrap_or_default();
                    feature = Some((stapel.len(), id, vec![], None));
                }
                match n.as_str() {
                    "polygon" | "polygonpatch" | "surface" if polygon.is_none() => polygon = Some(vec![]),
                    "linearring" | "ring" if ring.is_none() => ring = Some(vec![]),
                    _ => {}
                }
                text_buf.clear();
                stapel.push((n, srs));
            }
            XmlEvent::Characters(s) | XmlEvent::CData(s) => text_buf.push_str(&s),
            XmlEvent::EndElement { .. } => {
                let (n, _) = stapel.pop().ok_or("GML-Struktur fehlerhaft.")?;
                match n.as_str() {
                    "poslist" | "pos" | "coordinates" => {
                        let z = zahlen(&text_buf)?;
                        let d = if n == "coordinates" { 2 } else { dim };
                        if z.len() % d != 0 {
                            return Err("GML: Koordinatenzahl passt nicht zur Dimension.".into());
                        }
                        if let Some(r) = ring.as_mut() {
                            for c in z.chunks(d) {
                                if r.last() != Some(&[c[0], c[1]]) {
                                    r.push([c[0], c[1]]);
                                }
                            }
                            if r.len() > MAX_RINGPUNKTE {
                                return Err(format!("Höchstens {MAX_RINGPUNKTE} Punkte je Ring."));
                            }
                        }
                    }
                    "linearring" | "ring" if !stapel.iter().any(|s| s.0 == "ring" || s.0 == "linearring") => {
                        if let (Some(r), Some(p)) = (ring.take(), polygon.as_mut()) {
                            let r = ring_schliessen(r);
                            // exterior/outerBoundaryIs zuerst, interior danach.
                            let aussen = stapel.iter().rev().any(|s| s.0 == "exterior" || s.0 == "outerboundaryis");
                            if aussen {
                                p.insert(0, r);
                            } else {
                                p.push(r);
                            }
                        }
                    }
                    "polygon" | "polygonpatch" | "surface"
                        if !stapel.iter().any(|s| matches!(s.0.as_str(), "polygon" | "polygonpatch" | "surface")) =>
                    {
                        if let Some(p) = polygon.take() {
                            if let Some(f) = feature.as_mut() {
                                if !p.is_empty() {
                                    f.2.push(p);
                                }
                            } else if !p.is_empty() {
                                roh.flaechen.push(RohFlaeche { kennung: String::new(), ringe: p });
                            }
                        }
                    }
                    _ if feature.is_some() => {
                        let t = text_buf.trim();
                        let f = feature.as_mut().unwrap();
                        let schluessel = n.contains("kennzeichen") || n == "nationalcadastralreference" || n == "label" || n == "flurstuecksnummer" || n == "nummer" || n == "name" || n == "particella";
                        if schluessel && !t.is_empty() && t.len() <= 120 && f.3.is_none() {
                            f.3 = Some(t.to_owned());
                        }
                        if stapel.len() == f.0 {
                            let (_, id, polys, name) = feature.take().unwrap();
                            let name = name.filter(|s| !s.is_empty()).unwrap_or(if id.is_empty() { format!("F{}", anzahl + 1) } else { id });
                            anzahl += 1;
                            let teile = polys.len();
                            for (j, ringe) in polys.into_iter().enumerate() {
                                roh.flaechen.push(RohFlaeche {
                                    kennung: if teile > 1 { format!("{name} · Teil {}", j + 1) } else { name.clone() },
                                    ringe,
                                });
                            }
                        }
                    }
                    _ => {}
                }
                text_buf.clear();
                if roh.flaechen.len() > MAX_FLAECHEN {
                    return Err("GML zu umfangreich. Bitte auf das Grundstück zuschneiden.".into());
                }
            }
            _ => {}
        }
    }
    for (i, f) in roh.flaechen.iter_mut().enumerate() {
        if f.kennung.is_empty() {
            f.kennung = format!("F{}", i + 1);
        }
    }
    if let Some(s) = srs_gesehen {
        let e = Bezug::erkennen(&s)?;
        if e.breite_zuerst {
            for f in &mut roh.flaechen {
                for r in &mut f.ringe {
                    for p in r.iter_mut() {
                        p.swap(0, 1);
                    }
                }
            }
        }
        roh.bezug = Some(e);
    }
    Ok(roh)
}

// ---------------------------------------------------------------- OSM

pub(crate) const OSM_HINWEIS: &str = "© OpenStreetMap-Mitwirkende, ODbL 1.0";

/// Lokaler OSM-XML-Auszug. Wege werden als Kontextlinien gelesen,
/// Multipolygon-Relationen über ihre äußeren und inneren Wege.
/// Art eines einzelnen Baums. Nur er darf aus einem Punkt bestehen.
pub(crate) const BAUM: &str = "Baum";
const MAX_BAEUME: usize = 5000;
pub(crate) fn mindestpunkte(art: &str) -> usize {
    if art == BAUM { 1 } else { 2 }
}

pub(crate) fn osm(text: &str) -> R<Roh> {
    use xml::reader::{EventReader, ParserConfig, XmlEvent};
    let reader = EventReader::new_with_config(text.as_bytes(), ParserConfig::new().trim_whitespace(true));
    let mut roh = Roh { osm: true, ..Roh::default() };
    roh.bezug = Some(Erkannt { bezug: Bezug::Wgs84, breite_zuerst: false, hinweis: None });
    let mut knoten: HashMap<String, XY> = HashMap::new();
    let mut wege: HashMap<String, Vec<String>> = HashMap::new();
    let mut weg: Option<(String, Vec<String>, BTreeMap<String, String>)> = None;
    let mut relation: Option<(Vec<(String, String)>, BTreeMap<String, String>)> = None;
    // LAND-13 · Knoten mit eigenen Merkmalen, hier nur einzelne Bäume.
    let mut punkt: Option<(XY, BTreeMap<String, String>)> = None;
    let mut baeume: Vec<XY> = Vec::new();
    let mut baumhoehen = 0;
    let mut wurzel = false;
    let mut liste = Vec::new();
    let mut relationen = Vec::new();
    for e in reader {
        match e.map_err(|e| format!("OSM nicht lesbar: {e}"))? {
            XmlEvent::StartElement { name, attributes, .. } => {
                let a = |k: &str| attributes.iter().find(|x| x.name.local_name == k).map(|x| x.value.clone());
                match name.local_name.as_str() {
                    "osm" => {
                        wurzel = true;
                        if let Some(s) = a("attribution").or(a("copyright")) {
                            roh.hinweis = Some(s.chars().take(240).collect());
                        }
                    }
                    "node" => {
                        punkt = None;
                        let (Some(id), Some(lat), Some(lon)) = (a("id"), a("lat"), a("lon")) else { continue };
                        let p: XY = [lon.parse().map_err(|_| "OSM: Länge nicht lesbar.")?, lat.parse().map_err(|_| "OSM: Breite nicht lesbar.")?];
                        if !Bezug::Wgs84.plausibel(p) {
                            return Err("OSM: Koordinaten außerhalb von Länge/Breite.".into());
                        }
                        punkt = Some((p, BTreeMap::new()));
                        knoten.insert(id, p);
                        if knoten.len() > 500_000 {
                            return Err("OSM-Auszug zu groß. Bitte enger zuschneiden.".into());
                        }
                    }
                    "way" => weg = Some((a("id").unwrap_or_default(), vec![], BTreeMap::new())),
                    "relation" => relation = Some((vec![], BTreeMap::new())),
                    "nd" => {
                        if let (Some(w), Some(r)) = (weg.as_mut(), a("ref")) {
                            w.1.push(r);
                        }
                    }
                    "member" => {
                        if let (Some(rel), Some("way"), Some(r)) = (relation.as_mut(), a("type").as_deref(), a("ref")) {
                            rel.0.push((r, a("role").unwrap_or_default()));
                        }
                    }
                    "tag" => {
                        let (Some(k), Some(v)) = (a("k"), a("v")) else { continue };
                        if let Some(w) = weg.as_mut() {
                            w.2.insert(k, v);
                        } else if let Some(r) = relation.as_mut() {
                            r.1.insert(k, v);
                        } else if let Some(n) = punkt.as_mut() {
                            n.1.insert(k, v);
                        }
                    }
                    _ => {}
                }
            }
            XmlEvent::EndElement { name } => match name.local_name.as_str() {
                "node" => {
                    if let Some((p, tags)) = punkt.take() {
                        if tags.get("natural").is_some_and(|v| v == "tree") {
                            baeume.push(p);
                            baumhoehen += usize::from(tags.contains_key("height"));
                        }
                    }
                }
                "way" => {
                    if let Some((id, nds, tags)) = weg.take() {
                        wege.insert(id, nds.clone());
                        liste.push((nds, tags));
                    }
                }
                "relation" => {
                    if let Some(r) = relation.take() {
                        relationen.push(r);
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }
    if !wurzel {
        return Err("Keine OSM-XML-Datei (Element <osm> fehlt).".into());
    }
    let tags_json = |t: &BTreeMap<String, String>| serde_json::to_value(t).unwrap_or(Value::Null);
    let lage = |nds: &[String]| -> Option<Vec<XY>> { nds.iter().map(|r| knoten.get(r).copied()).collect() };
    let mut fehlend = 0;
    for (nds, tags) in &liste {
        if tags.is_empty() {
            continue; // Bestandteile von Relationen ohne eigene Bedeutung
        }
        let Some(p) = lage(nds) else {
            fehlend += 1;
            continue;
        };
        let geschlossen = nds.len() > 3 && nds.first() == nds.last();
        roh.linien.push(RohLinie {
            art: osm_art(&tags_json(tags)),
            punkte: if geschlossen { ring_schliessen(p) } else { p },
            geschlossen,
        });
    }
    for (members, tags) in relationen {
        if tags.get("type").map(String::as_str) != Some("multipolygon") {
            continue;
        }
        let art = osm_art(&tags_json(&tags));
        for (r, _role) in members {
            let Some(p) = wege.get(&r).and_then(|nds| lage(nds)) else {
                fehlend += 1;
                continue;
            };
            roh.linien.push(RohLinie { art: art.clone(), punkte: p, geschlossen: false });
        }
    }
    if baeume.len() > MAX_BAEUME {
        roh.meldungen.push(format!("Nur {MAX_BAEUME} von {} Bäumen eingelesen. Den Auszug enger zuschneiden.", baeume.len()));
        baeume.truncate(MAX_BAEUME);
    }
    if baumhoehen > 0 {
        roh.meldungen.push(format!("Bäume mit Höhe über Boden: {baumhoehen}. PLAN speichert absolute Höhen, sie bleiben deshalb offen."));
    }
    roh.linien.extend(baeume.into_iter().map(|p| RohLinie { art: BAUM.into(), punkte: vec![p], geschlossen: false }));
    if fehlend > 0 {
        roh.meldungen.push(format!("{fehlend} Wege mit fehlenden Knoten außerhalb des Auszugs übersprungen."));
    }
    if roh.linien.len() > MAX_LINIEN {
        return Err("OSM-Auszug zu groß. Bitte enger zuschneiden.".into());
    }
    Ok(roh)
}

pub(crate) fn lesen(format: Format, text: &str) -> R<Roh> {
    if text.len() > MAX_BYTES {
        return Err("Bis zu 8 MiB je Datei.".into());
    }
    let text = text.trim_start_matches('\u{feff}');
    match format {
        Format::GeoJson => geojson(text),
        Format::Dxf => dxf(text),
        Format::Gml => gml(text),
        Format::Osm => osm(text),
        Format::Karte => Err("Ein Kartenbild wird nicht als Geometrie gelesen.".into()),
    }
}
