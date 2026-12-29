//! IFC-10 · Sätze einer STEP-Datei als Text. Externe Angaben werden als
//! kleiner, in sich geschlossener Ausschnitt gehalten und beim Schreiben mit
//! neuen Nummern eingesetzt. Ein Ausschnitt nennt zuerst die Hilfssätze, die
//! letzte Zeile ist der eigentliche Inhalt.
use super::R;
use ifc_lite_core::{attribute_names_for_schema, decode_ifc_string, EntityScanner};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

const ZEILEN: usize = 5000;
const ZEICHEN: usize = 512 * 1024;
const TIEFE: usize = 64;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Satztext {
    pub klasse: String,
    pub args: Vec<String>,
}
impl Satztext {
    pub fn arg(&self, i: usize) -> &str {
        self.args.get(i).map_or("$", String::as_str)
    }
}

/// Trennt an Kommas der obersten Ebene. Texte und Klammern bleiben ganz.
pub(crate) fn trennen(s: &str) -> Option<Vec<String>> {
    let (mut out, mut teil) = (Vec::new(), String::new());
    let (mut tiefe, mut im_text) = (0usize, false);
    for c in s.chars() {
        match c {
            '\'' => im_text = !im_text,
            _ if im_text => {}
            '(' => tiefe += 1,
            ')' => tiefe = tiefe.checked_sub(1)?,
            ',' if tiefe == 0 => {
                out.push(std::mem::take(&mut teil));
                continue;
            }
            _ if c.is_whitespace() => continue,
            _ => {}
        }
        teil.push(c);
    }
    if tiefe != 0 || im_text {
        return None;
    }
    if !(teil.is_empty() && out.is_empty()) {
        out.push(teil);
    }
    Some(out)
}
/// `KLASSE(args)` mit oder ohne `#n=` davor und `;` dahinter.
pub(crate) fn satz(s: &str) -> Option<Satztext> {
    let s = ohne_kommentare(s);
    let s = s.trim().trim_end_matches(';').trim_end();
    let s = if s.starts_with('#') { s.split_once('=')?.1 } else { s };
    let (klasse, rest) = s.split_once('(')?;
    let innen = rest.strip_suffix(')')?;
    Some(Satztext { klasse: klasse.trim().to_ascii_uppercase(), args: trennen(innen)? })
}
fn ohne_kommentare(s: &str) -> String {
    if !s.contains("/*") {
        return s.into();
    }
    let (mut out, mut im_text, mut rest) = (String::with_capacity(s.len()), false, s);
    while let Some(c) = rest.chars().next() {
        if !im_text && rest.starts_with("/*") {
            rest = rest[2..].split_once("*/").map_or("", |x| x.1);
            continue;
        }
        im_text ^= c == '\'';
        out.push(c);
        rest = &rest[c.len_utf8()..];
    }
    out
}
pub(crate) fn liste(s: &str) -> Vec<String> {
    s.strip_prefix('(').and_then(|v| v.strip_suffix(')')).and_then(trennen).unwrap_or_default()
}
pub(crate) fn verweis(s: &str) -> Option<u32> {
    s.strip_prefix('#')?.parse().ok()
}
pub(crate) fn zahl(s: &str) -> Option<f64> {
    s.parse::<f64>().ok().filter(|v| v.is_finite())
}
/// Auswahlwert ohne Punkte, `.AREA.` wird `AREA`.
pub(crate) fn wahl(s: &str) -> Option<String> {
    let v = s.strip_prefix('.')?.strip_suffix('.')?;
    (!v.is_empty()).then(|| v.to_ascii_uppercase())
}
pub(crate) fn text(s: &str) -> Option<String> {
    let v = s.strip_prefix('\'')?.strip_suffix('\'')?.replace("''", "'");
    Some(decode_ifc_string(&v).chars().filter(|c| !c.is_control()).collect())
}
/// `IFCLABEL('x')` als Klasse und Inhalt.
pub(crate) fn typisiert(s: &str) -> Option<(String, String)> {
    let (k, rest) = s.split_once('(')?;
    let k = k.trim().to_ascii_uppercase();
    (k.starts_with("IFC")).then(|| Some((k, rest.strip_suffix(')')?.to_owned())))?
}
/// Lesbarer Wert für Übersichten.
pub(crate) fn wert(s: &str) -> String {
    let innen = typisiert(s).map_or_else(|| s.to_owned(), |v| v.1);
    if let Some(t) = text(&innen) {
        return t;
    }
    match innen.as_str() {
        "$" | "" => "ohne Wert".into(),
        ".T." => "ja".into(),
        ".F." => "nein".into(),
        ".U." => "unbekannt".into(),
        _ => zahl(&innen).map_or(innen.trim_matches('.').to_owned(), |v| super::zahl(v, 6)),
    }
}
/// Ein Attribut ohne Verweise, das unverändert weitergegeben werden kann.
pub(crate) fn einfach(s: &str) -> bool {
    !s.is_empty() && !s.chars().any(char::is_control) && trennen(s).is_some_and(|v| v.len() == 1) && verweise(s).is_empty()
        && !ausserhalb(s, ';')
}
/// Kommt das Zeichen außerhalb von Texten vor?
fn ausserhalb(s: &str, gesucht: char) -> bool {
    let mut im_text = false;
    s.chars().any(|c| {
        im_text ^= c == '\'';
        !im_text && c == gesucht
    })
}
/// Alle Verweise außerhalb von Texten.
pub(crate) fn verweise(s: &str) -> Vec<u32> {
    let mut out = Vec::new();
    ersetzen(s, |v| {
        out.extend(v.parse::<u32>().ok());
        String::new()
    });
    out
}
/// Ersetzt jeden Verweis `#wort` außerhalb von Texten. Übergeben wird das Wort.
fn ersetzen(s: &str, mut neu: impl FnMut(&str) -> String) -> String {
    let (mut out, mut im_text, mut i) = (String::with_capacity(s.len()), false, 0);
    let b = s.as_bytes();
    while i < b.len() {
        if b[i] == b'\'' {
            im_text = !im_text;
        }
        if b[i] == b'#' && !im_text {
            let ende = b[i + 1..].iter().position(|c| !c.is_ascii_alphanumeric()).map_or(b.len(), |n| i + 1 + n);
            out.push_str(&neu(&s[i + 1..ende]));
            i = ende;
            continue;
        }
        let ende = (i + 1..=b.len()).find(|&n| s.is_char_boundary(n)).unwrap_or(b.len());
        out.push_str(&s[i..ende]);
        i = ende;
    }
    out
}
/// Zeichen außerhalb von ASCII in der Schreibweise von STEP.
pub(crate) fn ascii(s: &str) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            ' '..='~' => out.push(c),
            _ if (c as u32) <= 0xffff => {
                let _ = write!(out, "\\X2\\{:04X}\\X0\\", c as u32);
            }
            _ => {
                let _ = write!(out, "\\X4\\{:08X}\\X0\\", c as u32);
            }
        }
    }
    out
}

/// In sich geschlossener Teil einer STEP-Datei. `#0` ist die erste Zeile,
/// `#K` steht für den Darstellungskontext der Zieldatei.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub(crate) struct Ausschnitt {
    pub zeilen: Vec<String>,
}
impl Ausschnitt {
    pub fn pruefe(&self) -> R<()> {
        if self.zeilen.is_empty() || self.zeilen.len() > ZEILEN {
            return Err("Externe Angabe ohne Inhalt oder zu groß.".into());
        }
        for (i, z) in self.zeilen.iter().enumerate() {
            let vor = !z.chars().any(char::is_control) && !ausserhalb(z, ';') && !ausserhalb(z, '=');
            let s = satz(z).filter(|s| vor && super::klasse_ok(&s.klasse)).ok_or("Externe Angabe unlesbar.")?;
            let mut gut = true;
            for a in &s.args {
                ersetzen(a, |v| {
                    gut &= v == "K" || v.parse::<usize>().is_ok_and(|n| n < i);
                    String::new()
                });
            }
            if !gut {
                return Err("Externe Angabe mit falschem Verweis.".into());
            }
        }
        Ok(())
    }
    /// Kennt das Schema alle Klassen in dieser Form?
    pub fn passt(&self, schema: &str) -> bool {
        self.zeilen.iter().all(|z| satz(z).and_then(|s| angepasst(schema, s)).is_some())
    }
    /// Setzt die Zeilen ein. `neu` schreibt einen Satz und liefert seine
    /// Nummer. `None`, wenn das Schema den Inhalt nicht kennt.
    pub fn einsetzen(&self, schema: &str, kontext: usize, mut neu: impl FnMut(Satztext) -> usize) -> Option<usize> {
        let saetze: Option<Vec<_>> = self.zeilen.iter().map(|z| angepasst(schema, satz(z)?)).collect();
        let mut ids: Vec<usize> = Vec::with_capacity(self.zeilen.len());
        for mut s in saetze? {
            for a in &mut s.args {
                *a = ascii(&ersetzen(a, |v| match v.parse::<usize>() {
                    Ok(n) => format!("#{}", ids.get(n).copied().unwrap_or(0)),
                    Err(_) => format!("#{kontext}"),
                }));
            }
            ids.push(neu(s));
        }
        ids.last().copied()
    }
}
/// Attributzahl an das Schema angleichen. Nur leere Attribute fallen weg.
fn angepasst(schema: &str, mut s: Satztext) -> Option<Satztext> {
    let n = attribute_names_for_schema(schema, &s.klasse)?.len();
    if s.args.len() > n && s.args[n..].iter().any(|a| a != "$") {
        return None;
    }
    s.args.resize(n, "$".into());
    Some(s)
}

/// Welche Umrechnung ein Ausschnitt braucht.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Umrechnung {
    /// Werte behalten ihre Einheit, sie wird ausdrücklich genannt.
    Einheiten,
    /// Längen werden in Meter umgerechnet.
    Meter,
    /// Unverändert.
    Keine,
}

pub(crate) struct Datei {
    bytes: Arc<Vec<u8>>,
    index: HashMap<u32, (usize, usize)>,
    /// Einheiten der Quelle, die unser Export nicht ohnehin verwendet.
    pub einheiten: HashMap<String, u32>,
    pub masstab: f64,
}
enum Ziel {
    Leer,
    Kontext,
    Zeile(usize),
}
#[derive(Default)]
struct Sammlung {
    zeilen: Vec<String>,
    nummern: HashMap<u32, usize>,
    weg: HashSet<u32>,
    zeichen: usize,
}

impl Datei {
    /// Legt nur die Lage der Sätze ab. `jeder` sieht Nummer und Klasse.
    pub fn lesen(bytes: Arc<Vec<u8>>, masstab: f64, mut jeder: impl FnMut(u32, &str)) -> Self {
        let mut index = HashMap::new();
        let mut scan = EntityScanner::new(bytes.as_slice());
        while let Some((nr, klasse, a, b)) = scan.next_entity() {
            jeder(nr, &klasse.to_ascii_uppercase());
            index.insert(nr, (a, b));
        }
        Self { bytes, index, einheiten: HashMap::new(), masstab }
    }
    pub fn satz(&self, nr: u32) -> Option<Satztext> {
        let &(a, b) = self.index.get(&nr)?;
        satz(&String::from_utf8_lossy(self.bytes.get(a..b)?))
    }
    /// Satz hinter einem Attribut.
    pub fn folge(&self, attribut: &str) -> Option<(u32, Satztext)> {
        let nr = verweis(attribut)?;
        Some((nr, self.satz(nr)?))
    }

    pub fn ausschnitt(&self, wurzel: u32, art: Umrechnung) -> R<Ausschnitt> {
        self.ausschnitt_aus(wurzel, art, |_| {})
    }
    /// Wie [`Self::ausschnitt`], `erst` darf den obersten Satz kürzen.
    pub fn ausschnitt_aus(&self, wurzel: u32, art: Umrechnung, erst: impl FnOnce(&mut Satztext)) -> R<Ausschnitt> {
        let mut s = self.satz(wurzel).ok_or("Ein Verweis in der Datei fehlt.")?;
        erst(&mut s);
        let mut out = Sammlung::default();
        self.sammeln(wurzel, s, art, &mut out)?;
        Ok(Ausschnitt { zeilen: out.zeilen })
    }
    fn sammeln(&self, nr: u32, mut s: Satztext, art: Umrechnung, out: &mut Sammlung) -> R<Ziel> {
        if s.klasse == "IFCOWNERHISTORY" {
            return Ok(Ziel::Leer);
        }
        if s.klasse.starts_with("IFCGEOMETRICREPRESENTATION") && s.klasse.ends_with("CONTEXT") {
            return Ok(Ziel::Kontext);
        }
        if s.klasse.starts_with("IFCREL") || matches!(s.klasse.as_str(), "IFCPROJECT" | "IFCLOCALPLACEMENT" | "IFCGRID") {
            return Err(format!("Der Inhalt verweist auf {}.", s.klasse));
        }
        if !out.weg.insert(nr) || out.weg.len() > TIEFE {
            return Err("Der Inhalt verweist im Kreis oder ist zu tief verschachtelt.".into());
        }
        match art {
            Umrechnung::Einheiten => self.einheit_nennen(&mut s),
            Umrechnung::Meter if (self.masstab - 1.).abs() > 1e-12 => in_meter(&mut s, self.masstab)?,
            _ => {}
        }
        // Einheiten selbst sind keine Werte und werden nicht umgerechnet.
        let mut fehler = None;
        for a in &mut s.args {
            *a = ersetzen(a, |v| {
                let Ok(n) = v.parse::<u32>() else { return "$".into() };
                if let Some(z) = out.nummern.get(&n) {
                    return format!("#{z}");
                }
                let ziel = match self.satz(n) {
                    Some(t) => self.sammeln(n, t, art, out),
                    None => Err("Ein Verweis in der Datei fehlt.".into()),
                };
                match ziel {
                    Ok(Ziel::Leer) => "$".into(),
                    Ok(Ziel::Kontext) => "#K".into(),
                    Ok(Ziel::Zeile(z)) => format!("#{z}"),
                    Err(e) => {
                        fehler.get_or_insert(e);
                        "$".into()
                    }
                }
            });
        }
        out.weg.remove(&nr);
        if let Some(e) = fehler {
            return Err(e);
        }
        let zeile = format!("{}({})", s.klasse, s.args.join(","));
        out.zeichen += zeile.len();
        if out.zeilen.len() >= ZEILEN || out.zeichen > ZEICHEN {
            return Err("Der Inhalt ist zu umfangreich.".into());
        }
        out.zeilen.push(zeile);
        out.nummern.insert(nr, out.zeilen.len() - 1);
        Ok(Ziel::Zeile(out.zeilen.len() - 1))
    }
    /// Nennt die Einheit am Wert, wenn sie bisher nur im Projekt stand.
    fn einheit_nennen(&self, s: &mut Satztext) {
        let paare: &[(usize, usize)] = match s.klasse.as_str() {
            "IFCPROPERTYSINGLEVALUE" | "IFCPROPERTYLISTVALUE" => &[(2, 3)],
            "IFCPROPERTYBOUNDEDVALUE" => &[(2, 4), (3, 4), (5, 4)],
            "IFCPROPERTYENUMERATION" => &[(1, 2)],
            "IFCPROPERTYTABLEVALUE" => &[(2, 5), (3, 6)],
            "IFCQUANTITYLENGTH" | "IFCQUANTITYAREA" | "IFCQUANTITYVOLUME" | "IFCQUANTITYWEIGHT" | "IFCQUANTITYTIME" => {
                let art = match s.klasse.as_str() {
                    "IFCQUANTITYLENGTH" => "LENGTHUNIT",
                    "IFCQUANTITYAREA" => "AREAUNIT",
                    "IFCQUANTITYVOLUME" => "VOLUMEUNIT",
                    "IFCQUANTITYWEIGHT" => "MASSUNIT",
                    _ => "TIMEUNIT",
                };
                if s.arg(2) == "$" && s.args.len() > 2 {
                    if let Some(n) = self.einheiten.get(art) {
                        s.args[2] = format!("#{n}");
                    }
                }
                return;
            }
            _ => return,
        };
        for &(wert, einheit) in paare {
            if s.args.len() <= einheit || s.arg(einheit) != "$" {
                continue;
            }
            let w = s.arg(wert);
            let erster = if w.starts_with('(') { liste(w).into_iter().next().unwrap_or_default() } else { w.to_owned() };
            let nummer = typisiert(&erster).and_then(|(k, _)| self.einheiten.get(&einheitsart(&k)?));
            if let Some(n) = nummer {
                s.args[einheit] = format!("#{n}");
            }
        }
    }
}
/// `IFCPOSITIVELENGTHMEASURE` gehört zu `LENGTHUNIT`.
fn einheitsart(mass: &str) -> Option<String> {
    let k = mass.strip_prefix("IFC")?.strip_suffix("MEASURE")?;
    let k = k.strip_prefix("POSITIVE").or(k.strip_prefix("NONNEGATIVE")).unwrap_or(k);
    Some(format!("{k}UNIT"))
}
/// Längen eines Satzes in Meter. Unbekannte Sätze werden nicht geraten.
fn in_meter(s: &mut Satztext, f: f64) -> R<()> {
    let stellen: &[usize] = match s.klasse.as_str() {
        "IFCMATERIAL" | "IFCMATERIALLAYERSET" | "IFCMATERIALPROFILE" | "IFCMATERIALPROFILESET" | "IFCMATERIALCONSTITUENT"
        | "IFCMATERIALCONSTITUENTSET" | "IFCMATERIALLIST" | "IFCDIRECTION" | "IFCAXIS2PLACEMENT2D" => &[],
        "IFCMATERIALLAYER" => &[1],
        "IFCMATERIALLAYERSETUSAGE" => &[3, 4],
        "IFCMATERIALPROFILESETUSAGE" => &[2],
        "IFCCARTESIANPOINT" => &[0],
        "IFCRECTANGLEPROFILEDEF" | "IFCCIRCLEHOLLOWPROFILEDEF" => &[3, 4],
        "IFCCIRCLEPROFILEDEF" => &[3],
        "IFCISHAPEPROFILEDEF" => &[3, 4, 5, 6, 7, 8],
        "IFCRECTANGLEHOLLOWPROFILEDEF" => &[3, 4, 5, 6, 7],
        k => return Err(format!("Die Maße in {k} lassen sich nicht umrechnen.")),
    };
    let mal = |v: &str| zahl(v).map_or(v.to_owned(), |x| schreiben(x * f));
    for &i in stellen {
        if let Some(a) = s.args.get_mut(i) {
            *a = if a.starts_with('(') {
                format!("({})", liste(a).iter().map(|v| mal(v)).collect::<Vec<_>>().join(","))
            } else {
                mal(a)
            };
        }
    }
    Ok(())
}
/// Zahl in STEP-Schreibweise, immer mit Dezimalpunkt.
pub(crate) fn schreiben(v: f64) -> String {
    let t = format!("{:.12}", if v.abs() < 5e-13 { 0. } else { v });
    t.trim_end_matches('0').to_owned()
}
