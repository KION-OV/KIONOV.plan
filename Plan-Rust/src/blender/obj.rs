//! OBJ schreiben und lesen. Eine Datei trägt alle Teile einer Abgabe.
//!
//! Objektname `KV-<Abgabe>-<Nummer>_<Name>`, Materialname
//! `KV-<Abgabe>-<Nummer>`. Beide bleiben unter 63 Byte, der Namensgrenze
//! älterer Blender-Versionen. An Kopien hängt Blender `.001` an.
use super::{netz::zerlegen, *};
use std::collections::BTreeMap;
use std::fmt::Write as _;

const VOR: &str = "KV-";

pub(super) fn hexziffer(c: u8) -> bool {
    c.is_ascii_digit() || (b'a'..=b'f').contains(&c)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Marke {
    Teil(u32),
    Bezug,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Kennung {
    pub abgabe: String,
    pub marke: Marke,
    /// Blender hat eine laufende Nummer wie `.001` angehängt.
    pub kopie: bool,
}
impl Kennung {
    pub fn lesen(name: &str) -> Option<Self> {
        let rest = name.trim().strip_prefix(VOR)?;
        let abgabe = rest.get(..8)?;
        if !abgabe.bytes().all(hexziffer) {
            return None;
        }
        let rest = rest.get(8..)?.strip_prefix('-')?;
        let kurz = rest.get(..3)?;
        let marke = if kurz == "REF" {
            Marke::Bezug
        } else if kurz.bytes().all(|c| c.is_ascii_digit()) {
            Marke::Teil(kurz.parse().ok()?)
        } else {
            return None;
        };
        let rest = rest.get(3..)?;
        if !rest.is_empty() && !rest.starts_with(['_', '.', ' ']) {
            return None;
        }
        let kopie = rest
            .rsplit_once('.')
            .is_some_and(|(_, n)| n.len() >= 3 && n.bytes().all(|c| c.is_ascii_digit()));
        Some(Self {
            abgabe: abgabe.to_owned(),
            marke,
            kopie,
        })
    }
}
pub(super) fn material(abgabe: &str, nr: u32) -> String {
    format!("{VOR}{abgabe}-{nr:03}")
}
pub(super) fn objektname(abgabe: &str, t: &Teil) -> String {
    let mut kurz = String::new();
    for c in t.name.chars() {
        match c {
            'ä' => kurz.push_str("ae"),
            'ö' => kurz.push_str("oe"),
            'ü' => kurz.push_str("ue"),
            'Ä' => kurz.push_str("Ae"),
            'Ö' => kurz.push_str("Oe"),
            'Ü' => kurz.push_str("Ue"),
            'ß' => kurz.push_str("ss"),
            c if c.is_ascii_alphanumeric() => kurz.push(c),
            _ if !kurz.is_empty() && !kurz.ends_with('_') => kurz.push('_'),
            _ => {}
        }
        if kurz.len() >= 28 {
            break;
        }
    }
    format!("{}_{}", material(abgabe, t.nr), kurz.trim_end_matches('_'))
}
pub(super) fn bezugsname(abgabe: &str) -> String {
    format!("{VOR}{abgabe}-REF")
}

fn objekt(s: &mut String, ab: &mut u32, name: &str, mat: &str, p: &[V], f: &[[u32; 3]]) {
    let _ = writeln!(s, "o {name}");
    for [x, y, z] in p {
        let _ = writeln!(s, "v {x:.6} {y:.6} {z:.6}");
    }
    let _ = writeln!(s, "usemtl {mat}");
    for dreieck in f {
        let [a, b, c] = dreieck.map(|i| i + *ab);
        let _ = writeln!(s, "f {a} {b} {c}");
    }
    *ab += p.len() as u32;
}
pub(super) fn schreiben(a: &Abgabe) -> String {
    let [x, y, z] = a.ursprung;
    let bezug = bezugsname(&a.id);
    let mut s = format!("# KIONOV.plan · Abgabe {} an Blender · {}\n", a.id, a.datum);
    s.push_str("# Einheit m · rechtshändig · X rechts, Y im Grundriss nach oben, Z oben\n");
    let _ = writeln!(
        s,
        "# Ursprung im Projekt X {x:.3} Y {y:.3} Z {z:.3} m, Projekt-Y nach unten"
    );
    s.push_str("# Blender: Import und Export mit Vorwärts Y, Oben Z, Skalierung 1\n");
    let _ = writeln!(s, "# Objektnamen und das Objekt {bezug} unverändert lassen");
    let mut ab = 1u32;
    objekt(
        &mut s,
        &mut ab,
        &bezug,
        &bezug,
        &lage::bezug(a),
        &lage::BEZUG_FLAECHEN,
    );
    for t in &a.teile {
        let punkte = t
            .netz
            .punkte
            .iter()
            .map(|&p| lage::nach_blender(a.ursprung, p))
            .collect::<Vec<V>>();
        // Die gespiegelte Y-Achse kehrt den Umlaufsinn um.
        let flaechen = t
            .netz
            .flaechen
            .iter()
            .map(|&[a, b, c]| [a, c, b])
            .collect::<Vec<[u32; 3]>>();
        objekt(
            &mut s,
            &mut ab,
            &objektname(&a.id, t),
            &material(&a.id, t.nr),
            &punkte,
            &flaechen,
        );
    }
    s
}

/// Ein Objekt der Rückgabe, noch in Blender-Koordinaten.
#[derive(Clone, Debug, Default)]
pub(super) struct Objekt {
    pub name: String,
    pub punkte: Vec<V>,
    pub flaechen: Vec<[u32; 3]>,
    /// KIONOV-Kennungen aus den Materialien der Flächen.
    pub materialien: BTreeSet<(String, Marke)>,
    /// Kurven, Linien und Einzelpunkte. Sie werden nicht übernommen.
    pub linien: usize,
    pub fremd: usize,
    pub unzerlegbar: usize,
}

pub(super) fn lesen(text: &str) -> R<Vec<Objekt>> {
    if text.len() > MAX_BYTES {
        return Err("Die Datei ist größer als 32 MiB.".into());
    }
    let mut objekte: Vec<Objekt> = Vec::new();
    // Nummer des ersten Punkts im jeweils letzten Objekt.
    let mut ab = 0usize;
    let mut punkte = 0usize;
    let mut dreiecke = 0usize;
    let mut benannt = false;
    let mut mat: Option<(String, Marke)> = None;
    let mut namen = BTreeMap::<String, Option<(String, Marke)>>::new();
    for (nr, zeile) in text.trim_start_matches('\u{feff}').lines().enumerate() {
        let zeile = zeile.trim();
        let falsch = || format!("Ungültiger OBJ-Eintrag in Zeile {}.", nr + 1);
        if zeile.len() > 64_000 {
            return Err(falsch());
        }
        let (art, rest) = zeile
            .split_once(char::is_whitespace)
            .map_or((zeile, ""), |(a, b)| (a, b.trim()));
        // Mit „Objektgruppen“ schreibt Blender `g` statt `o`.
        let gruppe = art == "g" && !benannt && Kennung::lesen(rest).is_some();
        if art == "o" || gruppe {
            benannt |= art == "o";
            if objekte.len() >= 4096 {
                return Err("Die Datei enthält mehr als 4.096 Objekte.".into());
            }
            objekte.push(Objekt {
                name: rest.chars().take(256).collect(),
                ..Objekt::default()
            });
            ab = punkte;
            mat = None;
            continue;
        }
        if !matches!(
            art,
            "v" | "f" | "l" | "p" | "curv" | "curv2" | "surf" | "usemtl"
        ) {
            // Material- und Texturpfade werden nie geöffnet.
            continue;
        }
        if objekte.is_empty() {
            objekte.push(Objekt::default());
        }
        let Some(ziel) = objekte.last_mut() else {
            continue;
        };
        match art {
            "usemtl" => {
                mat = namen
                    .entry(rest.to_owned())
                    .or_insert_with(|| Kennung::lesen(rest).map(|k| (k.abgabe, k.marke)))
                    .clone();
            }
            "v" => {
                let mut v = [0f64; 3];
                let mut felder = rest.split_whitespace();
                for n in &mut v {
                    *n = felder
                        .next()
                        .and_then(|t| t.parse::<f64>().ok())
                        .filter(|x| x.is_finite())
                        .ok_or_else(falsch)?;
                }
                ziel.punkte.push(v);
                punkte += 1;
            }
            "f" => {
                let mut ring = Vec::new();
                let mut fremd = false;
                for feld in rest.split('#').next().unwrap_or("").split_whitespace() {
                    let k = feld
                        .split('/')
                        .next()
                        .and_then(|t| t.parse::<i64>().ok())
                        .filter(|k| k.unsigned_abs() <= punkte as u64 && *k != 0)
                        .ok_or_else(falsch)?;
                    let global = if k < 0 {
                        punkte - k.unsigned_abs() as usize
                    } else {
                        k as usize - 1
                    };
                    match global.checked_sub(ab) {
                        Some(i) => ring.push(i as u32),
                        None => fremd = true,
                    }
                }
                if fremd {
                    ziel.fremd += 1;
                } else if ring.len() < 3 {
                    return Err(falsch());
                } else if let Some(neu) = zerlegen(&ziel.punkte, &ring) {
                    dreiecke += neu.len();
                    ziel.flaechen.extend(neu);
                } else {
                    ziel.unzerlegbar += 1;
                }
                if let Some(m) = &mat {
                    if !ziel.materialien.contains(m) {
                        ziel.materialien.insert(m.clone());
                    }
                }
            }
            _ => ziel.linien += 1,
        }
        if punkte > 4 * MAX_ABGABE || dreiecke > 2 * MAX_ABGABE {
            return Err("Die Rückgabe enthält zu viele Punkte oder Dreiecke. In Blender nur die abgegebenen Teile exportieren.".into());
        }
    }
    if dreiecke == 0 {
        return Err("Die Datei enthält keine Flächen.".into());
    }
    Ok(objekte)
}
