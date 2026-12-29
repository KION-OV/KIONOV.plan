//! Ganzes Gebäude als glTF 2.0 in einer Datei (GLB).
//!
//! glTF schreibt Meter und Y nach oben vor. Aus X, Y, Z des Projekts wird
//! X, Z, −Y. Je Geschoss gibt es einen Knoten, darunter je Bauteil einen mit
//! GlobalId und IFC-Klasse in `extras`.
use super::angaben::{Achsen, Angaben};
use super::modell::{ecken, Modell, V};
use super::R;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

/// Ab hier wird das Modell zum Nullpunkt gerückt, weil Eckpunkte in glTF nur
/// einfache Genauigkeit haben. Der Abstand steht im obersten Knoten.
const FERN: f64 = 1000.;

/// Bezeichnung und Farbe in sRGB. Die Farbe folgt nur der Art des Bauteils.
fn stoff(klasse: &str) -> (&'static str, [u8; 3]) {
    match klasse {
        "IFCWALL" | "IFCWALLSTANDARDCASE" => ("Wand", [252, 249, 237]),
        "IFCWINDOW" | "IFCCURTAINWALL" => ("Fenster", [115, 180, 204]),
        "IFCDOOR" => ("Tuer", [176, 128, 80]),
        "IFCSTAIR" | "IFCSTAIRFLIGHT" | "IFCRAMP" => ("Treppe", [224, 174, 118]),
        "IFCSLAB" | "IFCFOOTING" | "IFCCOLUMN" | "IFCBEAM" => ("Tragwerk", [192, 205, 216]),
        "IFCROOF" => ("Dach", [168, 96, 72]),
        "IFCCOVERING" => ("Belag", [226, 216, 197]),
        _ => ("Sonstiges", [177, 195, 202]),
    }
}
fn linear(c: u8) -> f64 {
    let v = f64::from(c) / 255.;
    let l = if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    (l * 1e4).round() / 1e4
}
/// Projektachsen nach glTF.
fn hoch([x, y, z]: V) -> V {
    [x, z, 0. - y]
}

pub(super) fn schreiben(m: &Modell, a: &Angaben) -> R<Vec<u8>> {
    let versatz = versatz(m);
    let mut daten: Vec<u8> = Vec::new();
    let mut indizes: Vec<u8> = Vec::new();
    let (mut punkte_n, mut index_n) = (0usize, 0usize);
    let (mut zugriffe, mut netze, mut knoten) = (Vec::new(), Vec::new(), Vec::new());
    let mut stoffe: BTreeMap<&'static str, (usize, [u8; 3])> = BTreeMap::new();
    let mut kinder: BTreeMap<Option<usize>, Vec<usize>> = BTreeMap::new();
    for t in &m.teile {
        let (punkte, flaechen) = ecken(&t.tri);
        if flaechen.is_empty() {
            continue;
        }
        let (mut lo, mut hi) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        for p in &punkte {
            let q = hoch(std::array::from_fn(|i| p[i] - versatz[i])).map(|v| v as f32);
            for i in 0..3 {
                lo[i] = lo[i].min(q[i]);
                hi[i] = hi[i].max(q[i]);
                daten.extend_from_slice(&q[i].to_le_bytes());
            }
        }
        for n in flaechen.iter().flatten() {
            indizes.extend_from_slice(&n.to_le_bytes());
        }
        let ort = zugriffe.len();
        zugriffe.push(json!({"bufferView": 0, "byteOffset": punkte_n * 12, "componentType": 5126,
            "count": punkte.len(), "type": "VEC3", "min": lo, "max": hi}));
        zugriffe.push(json!({"bufferView": 1, "byteOffset": index_n * 4, "componentType": 5125,
            "count": flaechen.len() * 3, "type": "SCALAR"}));
        punkte_n += punkte.len();
        index_n += flaechen.len() * 3;
        let (name, farbe) = stoff(&t.klasse);
        let neu = stoffe.len();
        let material = stoffe.entry(name).or_insert((neu, farbe)).0;
        netze.push(json!({"primitives": [{"attributes": {"POSITION": ort}, "indices": ort + 1, "material": material}]}));
        kinder.entry(t.geschoss).or_default().push(knoten.len());
        knoten.push(json!({"name": t.name, "mesh": netze.len() - 1,
            "extras": {"GlobalId": t.kennung, "IfcClass": t.klasse}}));
    }
    if knoten.is_empty() {
        return Err("Es gibt noch kein Bauteil mit einem Körper.".into());
    }
    // Geschosse von unten nach oben, danach das Grundstück.
    let mut oben = Vec::new();
    for (i, name) in m.geschosse.iter().enumerate() {
        if let Some(k) = kinder.get(&Some(i)) {
            oben.push(knoten.len());
            knoten.push(json!({"name": name, "children": k, "extras": {"IfcClass": "IFCBUILDINGSTOREY"}}));
        }
    }
    if let Some(k) = kinder.get(&None) {
        oben.push(knoten.len());
        knoten.push(json!({"name": "Site", "children": k, "extras": {"IfcClass": "IFCSITE"}}));
    }
    let wurzel = knoten.len();
    let mut projekt = json!({"name": a.meta.project, "children": oben});
    if versatz != [0.; 3] {
        projekt["translation"] = json!(hoch(versatz));
    }
    knoten.push(projekt);
    let mut nach_nummer: Vec<_> = stoffe.into_iter().collect();
    nach_nummer.sort_by_key(|(_, (n, _))| *n);
    let materialien: Vec<Value> = nach_nummer
        .into_iter()
        .map(|(name, (_, farbe))| {
            let [r, g, b] = farbe.map(linear);
            json!({"name": name, "doubleSided": true, "pbrMetallicRoughness":
                {"baseColorFactor": [r, g, b, 1.], "metallicFactor": 0., "roughnessFactor": 0.9}})
        })
        .collect();
    let mut extras: Map<String, Value> = a.zeilen(Achsen::Gltf).into_iter().map(|(n, w)| (n.to_owned(), json!(w))).collect();
    if !m.hinweise.is_empty() {
        extras.insert(a.meta.t("Hinweis", "Nota", "Note", "Note").into(), json!(m.hinweise));
    }
    let (punktbytes, indexbytes) = (daten.len(), indizes.len());
    daten.append(&mut indizes);
    let kopf = json!({
        "asset": {"version": "2.0", "generator": format!("KIONOV.plan {}", env!("CARGO_PKG_VERSION")), "extras": extras},
        "scene": 0,
        "scenes": [{"name": a.meta.project, "nodes": [wurzel]}],
        "nodes": knoten,
        "meshes": netze,
        "materials": materialien,
        "accessors": zugriffe,
        "bufferViews": [
            {"buffer": 0, "byteOffset": 0, "byteLength": punktbytes, "byteStride": 12, "target": 34962},
            {"buffer": 0, "byteOffset": punktbytes, "byteLength": indexbytes, "target": 34963},
        ],
        "buffers": [{"byteLength": daten.len()}],
    });
    glb(serde_json::to_vec(&kopf).map_err(|e| e.to_string())?, daten)
}

fn versatz(m: &Modell) -> V {
    let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for p in m.teile.iter().flat_map(|t| t.tri.iter().flatten()) {
        for i in 0..3 {
            lo[i] = lo[i].min(p[i]);
            hi[i] = hi[i].max(p[i]);
        }
    }
    if lo.iter().chain(&hi).all(|v| v.abs() <= FERN || !v.is_finite()) {
        return [0.; 3];
    }
    std::array::from_fn(|i| ((lo[i] + hi[i]) * 0.5).round())
}

/// Rahmen nach glTF 2.0, Abschnitt 4: Kopf, JSON und Daten auf 4 Byte gefüllt.
fn glb(mut kopf: Vec<u8>, mut daten: Vec<u8>) -> R<Vec<u8>> {
    kopf.resize(kopf.len().next_multiple_of(4), b' ');
    daten.resize(daten.len().next_multiple_of(4), 0);
    let gross = |n: usize| u32::try_from(n).map_err(|_| "Das Modell ist für eine glTF-Datei zu groß.".to_owned());
    let ganz = gross(12 + 8 + kopf.len() + 8 + daten.len())?;
    let mut out = Vec::with_capacity(ganz as usize);
    out.extend_from_slice(b"glTF");
    for n in [2, ganz, gross(kopf.len())?] {
        out.extend_from_slice(&n.to_le_bytes());
    }
    out.extend_from_slice(b"JSON");
    out.append(&mut kopf);
    out.extend_from_slice(&gross(daten.len())?.to_le_bytes());
    out.extend_from_slice(b"BIN\0");
    out.append(&mut daten);
    Ok(out)
}
