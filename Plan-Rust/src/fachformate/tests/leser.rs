//! Kleine Leser für die Abnahme. Sie kennen nur das Dateiformat, keine
//! Funktion der Schreiber.
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use xml::reader::{EventReader, XmlEvent};

type Dreiecke = Vec<[[f64; 3]; 3]>;

// ---------------------------------------------------------------- DXF

pub struct Objekt {
    pub art: String,
    werte: Vec<(i32, String)>,
}
impl Objekt {
    pub fn wort(&self, code: i32) -> &str {
        self.werte.iter().find(|(c, _)| *c == code).map_or("", |(_, w)| w)
    }
    pub fn zahl(&self, code: i32) -> f64 {
        self.wort(code).parse().unwrap()
    }
    /// Punkt 0 aus den Codes 10 und 20, Punkt 1 aus 11 und 21.
    pub fn punkt(&self, n: i32) -> (f64, f64) {
        (self.zahl(10 + n), self.zahl(20 + n))
    }
}
#[derive(Default)]
pub struct Dxf {
    pub kommentare: Vec<String>,
    pub kopf: BTreeMap<String, Vec<(i32, String)>>,
    pub layer: BTreeSet<String>,
    pub objekte: Vec<Objekt>,
}
impl Dxf {
    pub fn lesen(t: &str) -> Self {
        let zeilen: Vec<&str> = t.lines().collect();
        assert_eq!(zeilen.len() % 2, 0, "Code und Wert stehen paarweise");
        let mut x = Self::default();
        let (mut abschnitt, mut variable, mut tabelle) = (String::new(), String::new(), String::new());
        let mut vorher = (0, String::new());
        for p in zeilen.chunks(2) {
            let (code, wert): (i32, String) = (p[0].trim().parse().unwrap(), p[1].to_owned());
            if code == 999 {
                x.kommentare.push(wert);
                continue;
            }
            if vorher == (0, "SECTION".to_owned()) && code == 2 {
                abschnitt = wert.clone();
            } else if vorher == (0, "ENDSEC".to_owned()) {
                abschnitt.clear();
            }
            match abschnitt.as_str() {
                "HEADER" if code == 9 => variable = wert.clone(),
                "HEADER" if code != 0 && !variable.is_empty() => {
                    x.kopf.entry(variable.clone()).or_default().push((code, wert.clone()));
                }
                "TABLES" => {
                    if code == 0 {
                        tabelle = wert.clone();
                    } else if code == 2 && tabelle == "LAYER" {
                        x.layer.insert(wert.clone());
                    }
                }
                "ENTITIES" => {
                    if code == 0 && wert != "ENDSEC" {
                        x.objekte.push(Objekt { art: wert.clone(), werte: Vec::new() });
                    } else if let Some(o) = x.objekte.last_mut() {
                        o.werte.push((code, wert.clone()));
                    }
                }
                _ => {}
            }
            vorher = (code, wert);
        }
        assert_eq!(vorher, (0, "EOF".to_owned()));
        x
    }
    pub fn auf(&self, layer: &str, art: &str) -> Vec<&Objekt> {
        self.objekte.iter().filter(|o| o.art == art && o.wort(8) == layer).collect()
    }
    pub fn punkt(&self, variable: &str) -> (f64, f64) {
        let w = |code| self.kopf[variable].iter().find(|(c, _)| *c == code).unwrap().1.parse().unwrap();
        (w(10), w(20))
    }
}

// ---------------------------------------------------------------- XML

#[derive(Default)]
pub struct Element {
    pub name: String,
    /// Kennung der nächsten umgebenden Gruppe.
    pub gruppe: String,
    pub text: String,
    werte: Vec<(String, String)>,
}
impl Element {
    pub fn wert(&self, name: &str) -> &str {
        self.werte.iter().find(|(n, _)| n == name).map_or("", |(_, w)| w)
    }
}
/// Alle Elemente in der Reihenfolge ihres Beginns.
pub fn xml(t: &str) -> Vec<Element> {
    let mut alle: Vec<Element> = Vec::new();
    let mut offen: Vec<usize> = Vec::new();
    for e in EventReader::new(t.as_bytes()) {
        match e.expect("wohlgeformtes XML") {
            XmlEvent::StartElement { name, attributes, .. } => {
                let gruppe = offen
                    .iter()
                    .rev()
                    .find(|i| alle[**i].name == "g")
                    .map_or(String::new(), |i| alle[*i].wert("id").to_owned());
                offen.push(alle.len());
                alle.push(Element {
                    name: name.local_name,
                    gruppe,
                    text: String::new(),
                    werte: attributes.into_iter().map(|a| (a.name.local_name, a.value)).collect(),
                });
            }
            XmlEvent::Characters(s) | XmlEvent::Whitespace(s) | XmlEvent::CData(s) => {
                if let Some(i) = offen.last() {
                    alle[*i].text.push_str(&s);
                }
            }
            XmlEvent::EndElement { .. } => {
                offen.pop();
            }
            _ => {}
        }
    }
    alle
}

// ---------------------------------------------------------------- CSV

/// Felder mit Anführungszeichen, getrennt durch Strichpunkte.
pub fn csv(t: &str) -> Vec<Vec<String>> {
    let t = t.strip_prefix('\u{feff}').expect("Kennung für UTF-8");
    let (mut zeilen, mut zeile, mut feld) = (Vec::new(), Vec::new(), String::new());
    let mut zitat = false;
    let mut z = t.chars().peekable();
    while let Some(c) = z.next() {
        match c {
            '"' if zitat && z.peek() == Some(&'"') => {
                feld.push('"');
                z.next();
            }
            '"' => zitat = !zitat,
            ';' if !zitat => zeile.push(std::mem::take(&mut feld)),
            '\r' if !zitat => {}
            '\n' if !zitat => {
                zeile.push(std::mem::take(&mut feld));
                zeilen.push(std::mem::take(&mut zeile));
            }
            c => feld.push(c),
        }
    }
    if !feld.is_empty() || !zeile.is_empty() {
        zeile.push(feld);
        zeilen.push(zeile);
    }
    zeilen
}

// ---------------------------------------------------------------- XLSX

fn u16_bei(b: &[u8], i: usize) -> usize {
    u16::from_le_bytes(b[i..i + 2].try_into().unwrap()) as usize
}
fn u32_bei(b: &[u8], i: usize) -> usize {
    u32::from_le_bytes(b[i..i + 4].try_into().unwrap()) as usize
}
/// Liest über das Verzeichnis am Ende und prüft Länge und Prüfsumme.
fn zip(b: &[u8]) -> BTreeMap<String, String> {
    let ende = b.windows(4).rposition(|w| w == b"PK\x05\x06").expect("Verzeichnisende");
    let anzahl = u16_bei(b, ende + 10);
    let mut i = u32_bei(b, ende + 16);
    assert_eq!(i + u32_bei(b, ende + 12), ende);
    let mut dateien = BTreeMap::new();
    for _ in 0..anzahl {
        assert_eq!(&b[i..i + 4], b"PK\x01\x02");
        assert_eq!(u16_bei(b, i + 10), 8, "Deflate");
        let (summe, gepackt, gross) = (u32_bei(b, i + 16), u32_bei(b, i + 20), u32_bei(b, i + 24));
        let n = u16_bei(b, i + 28);
        let name = String::from_utf8(b[i + 46..i + 46 + n].to_vec()).unwrap();
        let ort = u32_bei(b, i + 42);
        assert_eq!(&b[ort..ort + 4], b"PK\x03\x04");
        assert_eq!(&b[ort + 30..ort + 30 + n], name.as_bytes());
        let daten = ort + 30 + u16_bei(b, ort + 26) + u16_bei(b, ort + 28);
        let mut text = String::new();
        flate2::read::DeflateDecoder::new(&b[daten..daten + gepackt]).read_to_string(&mut text).unwrap();
        assert_eq!((text.len(), crc32fast::hash(text.as_bytes()) as usize), (gross, summe), "{name}");
        assert!(dateien.insert(name, text).is_none());
        i += 46 + n + u16_bei(b, i + 30) + u16_bei(b, i + 32);
    }
    assert_eq!(i, ende);
    dateien
}
#[derive(Debug, Default)]
pub struct Zelle {
    pub text: String,
    pub zahl: Option<f64>,
    pub format: String,
    /// Als Text eingegeben, wie mit einem Hochkomma.
    pub geschuetzt: bool,
}
pub struct Mappe {
    pub blaetter: Vec<(String, BTreeMap<String, Zelle>)>,
    pub formeln: bool,
}
impl Mappe {
    pub fn lesen(b: &[u8]) -> Self {
        let d = zip(b);
        let typen = xml(&d["[Content_Types].xml"]);
        for name in d.keys().filter(|n| n.starts_with("xl/") && n.ends_with(".xml")) {
            assert!(typen.iter().any(|t| t.wert("PartName") == format!("/{name}")), "{name}");
        }
        let ziele: BTreeMap<String, String> = xml(&d["xl/_rels/workbook.xml.rels"])
            .iter()
            .filter(|e| e.name == "Relationship")
            .map(|e| (e.wert("Id").to_owned(), e.wert("Target").to_owned()))
            .collect();
        // Zellformate stehen nach `cellXfs` und vor dessen Ende.
        let stil = xml(&d["xl/styles.xml"]);
        let zahlformat: BTreeMap<&str, &str> =
            stil.iter().filter(|e| e.name == "numFmt").map(|e| (e.wert("numFmtId"), e.wert("formatCode"))).collect();
        let ab = stil.iter().position(|e| e.name == "cellXfs").unwrap();
        let xf: Vec<(String, bool)> = stil[ab + 1..]
            .iter()
            .take_while(|e| e.name == "xf")
            .map(|e| (zahlformat.get(e.wert("numFmtId")).map_or("@", |f| f).to_owned(), e.wert("quotePrefix") == "1"))
            .collect();
        assert_eq!(xf.len().to_string(), stil[ab].wert("count"));
        let mut formeln = false;
        let mut blaetter = Vec::new();
        for s in xml(&d["xl/workbook.xml"]).iter().filter(|e| e.name == "sheet") {
            let blatt = xml(&d[&format!("xl/{}", ziele[s.wert("id")])]);
            let mut zellen = BTreeMap::new();
            let (mut ort, mut art, mut form) = (String::new(), String::new(), (String::new(), false));
            for e in &blatt {
                match e.name.as_str() {
                    "c" => {
                        (ort, art) = (e.wert("r").to_owned(), e.wert("t").to_owned());
                        form = xf[e.wert("s").parse::<usize>().unwrap()].clone();
                    }
                    "t" => {
                        assert_eq!(art, "inlineStr", "{ort}");
                        let z = Zelle { text: e.text.clone(), zahl: None, format: form.0.clone(), geschuetzt: form.1 };
                        assert!(zellen.insert(ort.clone(), z).is_none());
                    }
                    "v" => {
                        assert_eq!(art, "", "{ort}");
                        let z = Zelle { zahl: Some(e.text.parse().unwrap()), format: form.0.clone(), ..Default::default() };
                        assert!(zellen.insert(ort.clone(), z).is_none());
                    }
                    "f" => formeln = true,
                    _ => {}
                }
            }
            blaetter.push((s.wert("name").to_owned(), zellen));
        }
        Self { blaetter, formeln }
    }
}

// ---------------------------------------------------------------- PDF

pub struct Pdf {
    pub info: BTreeMap<String, String>,
    pub seiten: usize,
}
impl Pdf {
    /// Folgt den Verweisen vom Dateiende bis zur ersten Tabelle.
    pub fn lesen(b: &[u8]) -> Self {
        let t: String = b.iter().map(|&c| c as char).collect();
        let nach = |s: &str, wort: &str| -> Option<usize> {
            let i = s.find(wort)? + wort.len();
            s[i..].split_whitespace().next()?.parse().ok()
        };
        assert!(t.ends_with("%%EOF\n"));
        // Jedes Byte ist ein Zeichen, die Stellen rechnen aber in UTF-8.
        let ab = |ort: usize| -> String { b[ort..].iter().map(|&c| c as char).collect() };
        let mut ort = nach(&t[t.rfind("startxref").unwrap()..], "startxref").unwrap();
        let mut objekte: BTreeMap<usize, usize> = BTreeMap::new();
        let mut info_nr = None;
        loop {
            let s = ab(ort);
            assert!(s.starts_with("xref\n"), "Tabelle an Stelle {ort}");
            let ende = s.find("trailer").unwrap();
            let mut worte = s[5..ende].split_whitespace();
            while let (Some(erste), Some(anzahl)) = (worte.next(), worte.next()) {
                let (erste, anzahl): (usize, usize) = (erste.parse().unwrap(), anzahl.parse().unwrap());
                for n in erste..erste + anzahl {
                    let stelle: usize = worte.next().unwrap().parse().unwrap();
                    let (_, art) = (worte.next(), worte.next().unwrap());
                    if art == "n" {
                        objekte.entry(n).or_insert(stelle);
                    }
                }
            }
            let schluss = &s[ende..ende + s[ende..].find("startxref").unwrap()];
            info_nr = info_nr.or(nach(schluss, "/Info"));
            match nach(schluss, "/Prev") {
                Some(p) => {
                    assert!(p < ort);
                    ort = p;
                }
                None => break,
            }
        }
        for (n, stelle) in &objekte {
            assert!(b[*stelle..].starts_with(format!("{n} 0 obj").as_bytes()), "Objekt {n}");
        }
        let i = ab(objekte[&info_nr.expect("Angaben")]);
        let i = &i[..i.find("endobj").unwrap()];
        let mut info = BTreeMap::new();
        for teil in i.split('/').skip(1) {
            let Some((name, rest)) = teil.split_once(" <") else { continue };
            let hex = rest.split('>').next().unwrap();
            let worte: Vec<u16> =
                hex.as_bytes().chunks(4).map(|c| u16::from_str_radix(std::str::from_utf8(c).unwrap(), 16).unwrap()).collect();
            assert_eq!(worte[0], 0xFEFF);
            info.insert(name.to_owned(), String::from_utf16(&worte[1..]).unwrap());
        }
        let seiten = objekte
            .values()
            .filter(|s| {
                let o = &b[**s..];
                let bis = o.windows(6).position(|w| w == b"endobj").unwrap();
                let o = String::from_utf8_lossy(&o[..bis]).replace("/Type /Page", "/Type/Page");
                o.contains("/Type/Page") && !o.contains("/Type/Pages")
            })
            .count();
        Self { info, seiten }
    }
}

// ---------------------------------------------------------------- OBJ

#[derive(Default)]
pub struct Obj {
    /// Klasse und Dreiecke je Objekt.
    pub teile: Vec<(String, Dreiecke)>,
    pub namen: BTreeSet<String>,
    pub gruppen: BTreeSet<String>,
}
pub fn obj(t: &str) -> Obj {
    let mut x = Obj::default();
    let mut punkte: Vec<[f64; 3]> = Vec::new();
    for z in t.lines() {
        let w: Vec<&str> = z.split_whitespace().collect();
        match w[0] {
            "#" => {}
            "o" => {
                assert_eq!(w.len(), 2);
                x.namen.insert(w[1].into());
                x.teile.push(Default::default());
            }
            "g" => {
                assert_eq!(w.len(), 2);
                x.gruppen.insert(w[1].into());
            }
            "usemtl" => x.teile.last_mut().unwrap().0 = w[1].into(),
            "v" => punkte.push([1, 2, 3].map(|i| w[i].parse().unwrap())),
            "f" => {
                assert_eq!(w.len(), 4);
                x.teile.last_mut().unwrap().1.push([1, 2, 3].map(|i| punkte[w[i].parse::<usize>().unwrap() - 1]));
            }
            _ => panic!("{z}"),
        }
    }
    x
}

// ---------------------------------------------------------------- glTF

pub struct Glb {
    pub json: Value,
    pub teile: Vec<(String, Dreiecke)>,
}
impl Glb {
    pub fn lesen(b: &[u8]) -> Self {
        assert_eq!((&b[..4], u32_bei(b, 4), u32_bei(b, 8)), (&b"glTF"[..], 2, b.len()));
        let n = u32_bei(b, 12);
        assert_eq!((&b[16..20], n % 4), (&b"JSON"[..], 0));
        let json: Value = serde_json::from_slice(&b[20..20 + n]).unwrap();
        let bin = &b[20 + n..];
        assert_eq!((&bin[4..8], u32_bei(bin, 0)), (&b"BIN\0"[..], bin.len() - 8));
        let bin = &bin[8..];
        let zahl = |v: &Value| v.as_u64().unwrap_or(0) as usize;
        assert!(zahl(&json["buffers"][0]["byteLength"]) <= bin.len());
        // Bytes eines Zugriffs ab seinem Anfang, innerhalb seiner Sicht.
        let zugriff = |i: &Value, art: usize, typ: &str, breite: usize| {
            let a = &json["accessors"][zahl(i)];
            assert_eq!((zahl(&a["componentType"]), a["type"].as_str()), (art, Some(typ)));
            let v = &json["bufferViews"][zahl(&a["bufferView"])];
            let (ort, anzahl) = (zahl(&a["byteOffset"]), zahl(&a["count"]));
            assert!(ort + anzahl * breite <= zahl(&v["byteLength"]));
            let ab = zahl(&v["byteOffset"]) + ort;
            assert_eq!(ab % 4, 0);
            (a.clone(), bin[ab..ab + anzahl * breite].to_vec())
        };
        let mut teile = Vec::new();
        for k in json["nodes"].as_array().unwrap().iter().filter(|k| k.get("mesh").is_some()) {
            let p = &json["meshes"][zahl(&k["mesh"])]["primitives"][0];
            let (a, roh) = zugriff(&p["attributes"]["POSITION"], 5126, "VEC3", 12);
            let punkte: Vec<[f64; 3]> = roh
                .chunks(12)
                .map(|c| [0, 4, 8].map(|i| f64::from(f32::from_le_bytes(c[i..i + 4].try_into().unwrap()))))
                .collect();
            for i in 0..3 {
                let lo = punkte.iter().map(|q| q[i]).fold(f64::INFINITY, f64::min);
                let hi = punkte.iter().map(|q| q[i]).fold(f64::NEG_INFINITY, f64::max);
                assert_eq!((a["min"][i].as_f64().unwrap() as f32, a["max"][i].as_f64().unwrap() as f32), (lo as f32, hi as f32));
            }
            let (_, roh) = zugriff(&p["indices"], 5125, "SCALAR", 4);
            let ecken: Vec<usize> = roh.chunks(4).map(|c| u32_bei(c, 0)).collect();
            assert!(json["materials"].get(zahl(&p["material"])).is_some());
            let klasse = k["extras"]["IfcClass"].as_str().unwrap().to_owned();
            teile.push((klasse, ecken.chunks(3).map(|c| [punkte[c[0]], punkte[c[1]], punkte[c[2]]]).collect()));
        }
        Self { json, teile }
    }
}
