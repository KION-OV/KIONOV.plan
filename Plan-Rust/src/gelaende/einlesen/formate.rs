//! LAND-02 · Vermessungsdateien lesen. Jedes Format liefert dieselben
//! Rohdaten in Metern: Ost, Nord, Höhe. Was nicht gelesen wird, steht in den
//! Meldungen. Nichts wird stillschweigend ergänzt.
use super::{Bezug, R, XY};
use std::collections::{BTreeMap, HashMap};
use xml::reader::{EventReader, ParserConfig, XmlEvent};

pub(in crate::gelaende) type Ort = [f64; 3];
#[derive(Debug, Default)]
pub(in crate::gelaende) struct Linie {
    pub punkte: Vec<Ort>,
    pub geschlossen: bool,
    /// Alle Punkte auf derselben Höhe, wie bei einer Höhenlinie.
    pub hoehenlinie: bool,
}
#[derive(Debug, Default)]
pub(in crate::gelaende) struct Roh {
    pub format: &'static str,
    /// Punkte mit ihrer Kennung aus der Datei.
    pub punkte: Vec<(String, Ort)>,
    pub dreiecke: Vec<[Ort; 3]>,
    pub linien: Vec<Linie>,
    /// Ohne eigene Höhe steht dort NaN.
    pub rand: Vec<Ort>,
    pub loecher: Vec<Vec<Ort>>,
    pub raster: Option<Raster>,
    pub bezug: Option<Bezug>,
    pub meldungen: Vec<String>,
    /// LAND-01 · Vermessungspunkte neben einer Fläche. Sie gehören nicht zum Netz.
    pub fest: Vec<(String, Ort)>,
    /// LAND-01 · Höhensystem im Wortlaut der Datei.
    pub hoehensystem: String,
    /// LAND-01 · Die Datei nennt keine Einheit.
    pub ohne_einheit: bool,
}
/// Höhen in Zeilen von Süden nach Norden.
#[derive(Debug, Clone)]
pub(in crate::gelaende) struct Raster {
    pub ecke: XY,
    pub weite: f64,
    pub spalten: usize,
    pub zeilen: usize,
    pub z: Vec<Option<f64>>,
}
impl Raster {
    pub fn an(&self, i: usize, j: usize) -> Option<f64> {
        (i < self.spalten && j < self.zeilen)
            .then(|| self.z[j * self.spalten + i])
            .flatten()
    }
    /// Höhe zwischen vier Rasterpunkten.
    pub fn hoehe(&self, p: XY) -> Option<f64> {
        let lage = |x: f64, lo: f64, n: usize| {
            let s = (x - lo) / self.weite;
            // Rundung am Rand des Rasters auffangen.
            let s = if (s - s.round()).abs() < 1e-6 {
                s.round()
            } else {
                s
            };
            (s >= 0. && s <= (n - 1) as f64).then(|| {
                let k = (s as usize).min(n - 2);
                (k, s - k as f64)
            })
        };
        let (i, u) = lage(p[0], self.ecke[0], self.spalten)?;
        let (j, v) = lage(p[1], self.ecke[1], self.zeilen)?;
        let mut z = 0.;
        for (a, b, w) in [
            (i, j, (1. - u) * (1. - v)),
            (i + 1, j, u * (1. - v)),
            (i, j + 1, (1. - u) * v),
            (i + 1, j + 1, u * v),
        ] {
            if w > 1e-9 {
                z += w * self.an(a, b)?;
            }
        }
        Some(z)
    }
}

pub(in crate::gelaende) const ENDUNGEN: [&str; 6] = ["xml", "landxml", "dxf", "xyz", "txt", "asc"];
pub(in crate::gelaende) fn lesen(endung: &str, text: &str) -> R<Roh> {
    match endung.to_ascii_lowercase().as_str() {
        "xml" | "landxml" => landxml(text),
        "dxf" => dxf(text),
        "xyz" | "txt" => xyz(text),
        "asc" => asc(text),
        _ => Err("Gelände als CSV, LandXML, DXF, XYZ oder ASC öffnen.".into()),
    }
}
fn zahl(s: &str) -> Option<f64> {
    s.trim()
        .replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|x| x.is_finite())
}
fn zahlen(s: &str) -> R<Vec<f64>> {
    s.split_whitespace()
        .map(|t| zahl(t).ok_or_else(|| format!("LandXML: Zahl {t} nicht lesbar.")))
        .collect()
}
fn mehrzahl(n: usize, eins: &str, viele: &str) -> String {
    format!("{n} {}", if n == 1 { eins } else { viele })
}

/// LandXML 1.x. Punkte stehen dort als Nord, Ost, Höhe.
fn landxml(text: &str) -> R<Roh> {
    let cfg = ParserConfig::new()
        .trim_whitespace(true)
        .ignore_comments(true);
    let mut roh = Roh {
        format: "LandXML",
        ..Default::default()
    };
    let mut pfad: Vec<String> = Vec::new();
    let mut werte: Vec<HashMap<String, String>> = Vec::new();
    let mut buf = String::new();
    let (mut flaechen, mut gelesen, mut wurzel) = (0, String::new(), false);
    let mut ids = HashMap::<String, Ort>::new();
    let mut ecken: Vec<(String, Ort)> = Vec::new();
    let mut netz: Vec<[String; 3]> = Vec::new();
    let mut lose: Vec<(String, Ort)> = Vec::new();
    let mut einheit = None;
    let ort = |v: &[f64]| [v[1], v[0], v[2]];
    for e in EventReader::new_with_config(text.as_bytes(), cfg) {
        match e.map_err(|e| format!("LandXML nicht lesbar: {e}"))? {
            XmlEvent::StartElement {
                name, attributes, ..
            } => {
                let n = name.local_name.to_ascii_lowercase();
                let a = attributes
                    .into_iter()
                    .map(|a| (a.name.local_name.to_ascii_lowercase(), a.value))
                    .collect::<HashMap<_, _>>();
                match n.as_str() {
                    "landxml" => wurzel = true,
                    "imperial" => return Err("LandXML in Fuß. Bitte in Metern ausgeben.".into()),
                    "metric" => einheit = a.get("linearunit").cloned(),
                    "coordinatesystem" => {
                        roh.hoehensystem = a.get("verticaldatum").cloned().unwrap_or_default();
                        let code = a.get("epsgcode").map(|c| format!("EPSG:{}", c.trim()));
                        match code.as_deref().map(Bezug::erkennen) {
                            Some(Ok(b)) => roh.bezug = Some(b.bezug),
                            Some(Err(e)) => return Err(format!("LandXML: {e}")),
                            None => {}
                        }
                    }
                    "surface" => {
                        flaechen += 1;
                        if flaechen == 1 {
                            gelesen = a.get("name").cloned().unwrap_or_default();
                        }
                    }
                    _ => {}
                }
                pfad.push(n);
                werte.push(a);
                buf.clear();
            }
            XmlEvent::Characters(s) | XmlEvent::CData(s) => {
                if !buf.is_empty() {
                    buf.push(' ');
                }
                buf.push_str(&s);
            }
            XmlEvent::EndElement { .. } => {
                let (n, a) = (pfad.pop().unwrap(), werte.pop().unwrap());
                let eltern = pfad.last().map_or("", String::as_str);
                let hier = flaechen == 1 && pfad.iter().any(|p| p == "surface");
                match n.as_str() {
                    "p" if hier && eltern == "pnts" => {
                        let v = zahlen(&buf)?;
                        if v.len() != 3 {
                            return Err("LandXML: Netzpunkt ohne Nord, Ost und Höhe.".into());
                        }
                        let id = a.get("id").ok_or("LandXML: Netzpunkt ohne Kennung.")?;
                        ids.insert(id.clone(), ort(&v));
                        ecken.push((id.clone(), ort(&v)));
                    }
                    // i="1" kennzeichnet unsichtbare Dreiecke außerhalb der Fläche.
                    "f" if hier && a.get("i").map(|s| s.trim()) != Some("1") => {
                        let v = buf.split_whitespace().map(String::from).collect::<Vec<_>>();
                        netz.push(v.try_into().map_err(|_| {
                            "LandXML: Nur Dreiecke möglich. Die Fläche als TIN ausgeben."
                        })?);
                    }
                    "pntlist3d" if hier => {
                        let v = zahlen(&buf)?;
                        if v.is_empty() || v.len() % 3 != 0 {
                            return Err("LandXML: Punktliste ist unvollständig.".into());
                        }
                        let v = v.chunks(3).map(ort).collect::<Vec<_>>();
                        match eltern {
                            "breakline" => roh.linien.push(Linie {
                                punkte: v,
                                ..Default::default()
                            }),
                            "boundary" => rand(&mut roh, werte.last(), v),
                            _ => lose.extend(v.into_iter().map(|q| (String::new(), q))),
                        }
                    }
                    "pntlist2d" if hier => {
                        let v = zahlen(&buf)?;
                        if v.is_empty() || v.len() % 2 != 0 {
                            return Err("LandXML: Punktliste ist unvollständig.".into());
                        }
                        let v = v
                            .chunks(2)
                            .map(|q| [q[1], q[0], f64::NAN])
                            .collect::<Vec<_>>();
                        if eltern == "boundary" {
                            rand(&mut roh, werte.last(), v);
                        } else if eltern == "contour" {
                            let z = werte
                                .last()
                                .and_then(|a| a.get("elev"))
                                .and_then(|z| zahl(z))
                                .ok_or("LandXML: Höhenlinie ohne Höhe.")?;
                            roh.linien.push(Linie {
                                punkte: v.into_iter().map(|q| [q[0], q[1], z]).collect(),
                                hoehenlinie: true,
                                ..Default::default()
                            });
                        }
                    }
                    "cgpoint" if !buf.trim().is_empty() => {
                        let v = zahlen(&buf)?;
                        if v.len() == 3 {
                            let id = a.get("name").cloned().unwrap_or_default();
                            roh.punkte.push((id, ort(&v)));
                        }
                    }
                    _ => {}
                }
                buf.clear();
            }
            _ => {}
        }
    }
    if !wurzel {
        return Err("Die XML-Datei ist kein LandXML.".into());
    }
    match einheit.as_deref().map(str::to_ascii_lowercase).as_deref() {
        Some("meter") => {}
        None => {
            roh.ohne_einheit = true;
            roh.meldungen
                .push("Ohne Einheit in der Datei, als Meter gelesen.".into());
        }
        Some(u) => {
            return Err(format!(
                "LandXML in der Einheit {u}. Bitte in Metern ausgeben."
            ))
        }
    }
    if flaechen > 1 {
        roh.meldungen.push(format!(
            "Die Datei enthält {flaechen} Flächen. Gelesen ist nur „{gelesen}“."
        ));
    }
    for f in netz {
        let at = |k: &String| {
            ids.get(k)
                .copied()
                .ok_or_else(|| format!("LandXML: Dreieck verweist auf fehlenden Punkt {k}."))
        };
        roh.dreiecke.push([at(&f[0])?, at(&f[1])?, at(&f[2])?]);
    }
    if flaechen > 0 {
        // Die Fläche geht vor, Festpunkte der Vermessung gehören nicht dazu.
        if !roh.punkte.is_empty() {
            roh.meldungen.push(format!(
                "{} außerhalb der Fläche nicht übernommen.",
                mehrzahl(roh.punkte.len(), "Vermessungspunkt", "Vermessungspunkte")
            ));
        }
        roh.fest = std::mem::replace(&mut roh.punkte, ecken);
        if roh.dreiecke.is_empty() {
            roh.punkte.extend(lose);
        }
    }
    Ok(roh)
}
fn rand(roh: &mut Roh, a: Option<&HashMap<String, String>>, ring: Vec<Ort>) {
    match a.and_then(|a| a.get("bndtype")).map(String::as_str) {
        Some("void") => roh.loecher.push(ring),
        Some("outer") | None => roh.rand = ring,
        _ => {}
    }
}

/// ASCII-DXF mit Höhen: 3DFACE, POINT, LINE und Polylinien.
fn dxf(text: &str) -> R<Roh> {
    if text.starts_with("AutoCAD Binary DXF") {
        return Err("Binäres DXF wird nicht unterstützt. Als ASCII-DXF speichern.".into());
    }
    let mut zeilen = text.lines().map(str::trim);
    let mut paare = Vec::new();
    while let (Some(k), Some(v)) = (zeilen.next(), zeilen.next()) {
        let k = k
            .parse::<i32>()
            .map_err(|_| "DXF nicht lesbar. Bitte als ASCII-DXF speichern.")?;
        paare.push((k, v));
    }
    let mut roh = Roh {
        format: "DXF",
        ..Default::default()
    };
    let mut faktor = None;
    // Jedes Element mit seinen Gruppencodes.
    let mut elemente: Vec<(&str, &[(i32, &str)])> = Vec::new();
    let (mut abschnitt, mut i) = ("", 0);
    while i < paare.len() {
        let (k, v) = paare[i];
        if k == 9 && v == "$INSUNITS" {
            if let Some((70, u)) = paare.get(i + 1) {
                faktor = match *u {
                    "0" => None,
                    "4" => Some(0.001),
                    "5" => Some(0.01),
                    "14" => Some(0.1),
                    "6" => Some(1.),
                    _ => {
                        return Err(
                            "DXF-Einheit nicht unterstützt. Bitte in Metern ausgeben.".into()
                        )
                    }
                };
            }
        }
        let start = i;
        i += 1;
        if k != 0 {
            continue;
        }
        while i < paare.len() && paare[i].0 != 0 && paare[i].0 != 9 {
            i += 1;
        }
        let inhalt = &paare[start + 1..i];
        match v {
            "SECTION" => abschnitt = inhalt.iter().find(|q| q.0 == 2).map_or("", |q| q.1),
            "ENDSEC" => abschnitt = "",
            _ if abschnitt == "ENTITIES" => elemente.push((v, inhalt)),
            _ => {}
        }
    }
    let m = faktor.unwrap_or(1.);
    if faktor.is_none() {
        roh.ohne_einheit = true;
        roh.meldungen
            .push("Ohne Einheit in der Datei, als Meter gelesen.".into());
    }
    let wert = |q: &[(i32, &str)], c: i32| -> R<Option<f64>> {
        match q.iter().find(|g| g.0 == c) {
            None => Ok(None),
            Some(g) => zahl(g.1)
                .map(Some)
                .ok_or_else(|| "DXF: Koordinate nicht lesbar.".into()),
        }
    };
    let ort = |q: &[(i32, &str)], nr: i32| -> R<Ort> {
        let fehlt = "DXF: Element ohne Koordinaten.";
        Ok([
            wert(q, 10 + nr)?.ok_or(fehlt)? * m,
            wert(q, 20 + nr)?.ok_or(fehlt)? * m,
            wert(q, 30 + nr)?.unwrap_or(0.) * m,
        ])
    };
    let flagge = |q: &[(i32, &str)]| {
        q.iter()
            .find(|g| g.0 == 70)
            .and_then(|g| g.1.parse::<i32>().ok())
            .unwrap_or(0)
    };
    let mut offen: Option<Linie> = None;
    let (mut bogen, mut fremd) = (0, BTreeMap::<&str, usize>::new());
    for (art, q) in elemente {
        match art {
            "3DFACE" => {
                let v = [ort(q, 0)?, ort(q, 1)?, ort(q, 2)?];
                let d = if wert(q, 13)?.is_some() {
                    ort(q, 3)?
                } else {
                    v[2]
                };
                roh.dreiecke.push(v);
                if d != v[2] && d != v[0] {
                    roh.dreiecke.push([v[0], v[2], d]);
                }
            }
            "POINT" => roh.punkte.push((String::new(), ort(q, 0)?)),
            "LINE" => roh.linien.push(Linie {
                punkte: vec![ort(q, 0)?, ort(q, 1)?],
                ..Default::default()
            }),
            "LWPOLYLINE" => {
                let z = wert(q, 38)?.unwrap_or(0.) * m;
                let mut l = Linie {
                    geschlossen: flagge(q) & 1 == 1,
                    hoehenlinie: true,
                    ..Default::default()
                };
                let mut x = None;
                for &(c, v) in q {
                    match c {
                        10 => x = zahl(v),
                        20 => {
                            let (Some(x), Some(y)) = (x.take(), zahl(v)) else {
                                return Err("DXF: Polylinienpunkt ohne Koordinaten.".into());
                            };
                            l.punkte.push([x * m, y * m, z]);
                        }
                        42 if zahl(v).is_some_and(|b| b.abs() > 1e-9) => bogen += 1,
                        _ => {}
                    }
                }
                roh.linien.push(l);
            }
            "POLYLINE" if flagge(q) & (16 | 64) == 0 => {
                offen = Some(Linie {
                    geschlossen: flagge(q) & 1 == 1,
                    hoehenlinie: flagge(q) & 8 == 0,
                    ..Default::default()
                })
            }
            "VERTEX" => {
                if let Some(l) = &mut offen {
                    // Kontrollpunkte einer Kurve liegen nicht auf ihr.
                    if flagge(q) & 16 == 0 {
                        l.punkte.push(ort(q, 0)?);
                    }
                }
            }
            "SEQEND" => roh.linien.extend(offen.take()),
            _ => *fremd.entry(art).or_default() += 1,
        }
    }
    // Lage ohne Höhe gehört zum Plan, nicht zum Gelände.
    let flach = |v: &[Ort]| v.iter().all(|q| q[2] == 0.);
    let alle = roh.punkte.len() + roh.linien.len();
    let hoch = !roh.dreiecke.is_empty()
        || roh.punkte.iter().any(|q| q.1[2] != 0.)
        || roh.linien.iter().any(|l| !flach(&l.punkte));
    if hoch {
        roh.punkte.retain(|q| q.1[2] != 0.);
        roh.linien.retain(|l| !flach(&l.punkte));
    }
    let weg = alle - roh.punkte.len() - roh.linien.len();
    if weg > 0 {
        roh.meldungen.push(format!(
            "{} ohne Höhe nicht übernommen.",
            mehrzahl(weg, "Element", "Elemente")
        ));
    }
    if bogen > 0 {
        roh.meldungen
            .push("Bögen in Polylinien sind als gerade Stücke gelesen.".into());
    }
    if !fremd.is_empty() {
        let v = fremd
            .iter()
            .map(|(a, n)| format!("{n} × {a}"))
            .collect::<Vec<_>>();
        roh.meldungen
            .push(format!("Nicht gelesen: {}.", v.join(", ")));
    }
    Ok(roh)
}

/// Punktliste Ost, Nord, Höhe, auf Wunsch mit einer Kennung davor.
fn xyz(text: &str) -> R<Roh> {
    let mut roh = Roh {
        format: "XYZ",
        ohne_einheit: true,
        ..Default::default()
    };
    let mut kopf = false;
    for (i, zeile) in text.trim_start_matches('\u{feff}').lines().enumerate() {
        let zeile = zeile.trim();
        if zeile.is_empty() || zeile.starts_with('#') || zeile.starts_with("//") {
            continue;
        }
        let mut v = zeile
            .split(|c: char| c == ';' || c.is_whitespace())
            .filter(|t| !t.is_empty())
            .collect::<Vec<_>>();
        if v.len() == 1 {
            v = zeile.split(',').map(str::trim).collect();
        }
        let (id, orte) = match v.len() {
            3 => (String::new(), &v[..]),
            4 => (v[0].to_owned(), &v[1..]),
            _ => return Err(format!("Zeile {}: Ost, Nord und Höhe erwartet.", i + 1)),
        };
        match orte.iter().map(|t| zahl(t)).collect::<Option<Vec<_>>>() {
            Some(q) => roh.punkte.push((id, [q[0], q[1], q[2]])),
            None if roh.punkte.is_empty() && !kopf => kopf = true,
            None => return Err(format!("Zeile {}: Zahl nicht lesbar.", i + 1)),
        }
    }
    // Deutsche Höhenmodelle stellen dem Ostwert die Zone voran.
    for (zone, bezug) in [(32e6, Bezug::Utm32), (33e6, Bezug::Utm33)] {
        let mit = |p: &(String, Ort)| (zone..zone + 1e6).contains(&p.1[0]);
        if !roh.punkte.is_empty() && roh.punkte.iter().all(mit) {
            for p in &mut roh.punkte {
                p.1[0] -= zone;
            }
            roh.bezug = Some(bezug);
        }
    }
    if let Some(r) = regelmaessig(&roh.punkte) {
        roh.raster = Some(r);
        roh.punkte.clear();
    }
    Ok(roh)
}
/// Erkennt ein vollständiges oder lückenhaftes Quadratraster.
fn regelmaessig(p: &[(String, Ort)]) -> Option<Raster> {
    if p.len() < 9 || p.iter().any(|q| !q.0.is_empty()) {
        return None;
    }
    let achse = |k: usize| {
        let mut v = p
            .iter()
            .map(|q| (q.1[k] * 1000.).round() as i64)
            .collect::<Vec<_>>();
        v.sort_unstable();
        v.dedup();
        let d = v.windows(2).map(|w| w[1] - w[0]).min()?;
        let ganz = v.iter().all(|x| (x - v[0]) % d == 0);
        (ganz && d >= 50).then(|| (v[0], d, ((v[v.len() - 1] - v[0]) / d + 1) as usize))
    };
    let ((x0, d, nx), (y0, e, ny)) = (achse(0)?, achse(1)?);
    if d != e || nx < 2 || ny < 2 || nx.checked_mul(ny)? > 2 * p.len() {
        return None;
    }
    let mut z = vec![None; nx * ny];
    for (_, q) in p {
        let i = (((q[0] * 1000.).round() as i64 - x0) / d) as usize;
        let j = (((q[1] * 1000.).round() as i64 - y0) / d) as usize;
        z[j * nx + i] = Some(q[2]);
    }
    Some(Raster {
        ecke: [x0 as f64 / 1000., y0 as f64 / 1000.],
        weite: d as f64 / 1000.,
        spalten: nx,
        zeilen: ny,
        z,
    })
}

/// ESRI-ASCII-Raster. Die Zeilen laufen von Norden nach Süden.
fn asc(text: &str) -> R<Roh> {
    let mut kopf = HashMap::new();
    let mut werte = Vec::new();
    for zeile in text.trim_start_matches('\u{feff}').lines() {
        let mut t = zeile.split_whitespace();
        let Some(erst) = t.next() else { continue };
        if werte.is_empty() && erst.starts_with(|c: char| c.is_ascii_alphabetic()) {
            let v = t
                .next()
                .and_then(zahl)
                .ok_or("ASC: Kopfzeile nicht lesbar.")?;
            kopf.insert(erst.to_ascii_lowercase(), v);
            continue;
        }
        for t in std::iter::once(erst).chain(t) {
            werte.push(zahl(t).ok_or("ASC: Höhe nicht lesbar.")?);
        }
    }
    let feld = |k: &str| {
        kopf.get(k)
            .copied()
            .ok_or_else(|| format!("ASC: {k} fehlt im Kopf."))
    };
    let (spalten, zeilen, weite) = (feld("ncols")?, feld("nrows")?, feld("cellsize")?);
    if !(2. ..=1e5).contains(&spalten) || !(2. ..=1e5).contains(&zeilen) || weite <= 0. {
        return Err("ASC: Größe des Rasters prüfen.".into());
    }
    let (spalten, zeilen) = (spalten as usize, zeilen as usize);
    if werte.len() != spalten * zeilen {
        return Err(format!(
            "ASC: {} Höhen statt {}.",
            werte.len(),
            spalten * zeilen
        ));
    }
    // Die Ecke der Zelle liegt eine halbe Weite vor ihrem Mittelpunkt.
    let start =
        |mitte: &str, ecke: &str| feld(mitte).or_else(|_| feld(ecke).map(|x| x + weite / 2.));
    let ecke = [
        start("xllcenter", "xllcorner")?,
        start("yllcenter", "yllcorner")?,
    ];
    let leer = kopf.get("nodata_value").copied().unwrap_or(-9999.);
    let z = werte
        .chunks(spalten)
        .rev()
        .flatten()
        .map(|&z| (z != leer).then_some(z))
        .collect();
    Ok(Roh {
        format: "ASC-Raster",
        ohne_einheit: true,
        raster: Some(Raster {
            ecke,
            weite,
            spalten,
            zeilen,
            z,
        }),
        ..Default::default()
    })
}
