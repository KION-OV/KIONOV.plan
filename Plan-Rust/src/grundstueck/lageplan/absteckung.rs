//! LAND-12 · Absteckpunkte, ihre Punktliste und der Vergleich mit einer
//! zurückgelesenen Messung.
//!
//! Eine fehlende Höhe bleibt leer. Eine Toleranz schlägt PLAN nicht vor, ohne
//! Eingabe stehen nur die Abweichungen da.
use super::lagebild::{Kote, Lagebild};
use super::*;
use crate::aussenleitungen::Zustand;
use std::fmt::Write;

const MAX_ZEILEN: usize = 5000;
const FUSSBODEN: &str = "Fußboden EG";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Art {
    Gebaeude,
    Weg,
    Stellplatz,
    Leitung,
    Schacht,
    Eigen,
}
impl Art {
    pub(crate) fn titel(self) -> &'static str {
        ["Gebäude", "Weg", "Stellplatz", "Leitung", "Schacht", "Eigener Punkt"][self as usize]
    }
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Absteckpunkt {
    /// Nur ASCII, damit jedes Vermessungsgerät sie liest.
    pub nummer: String,
    pub art: Art,
    pub beschreibung: String,
    /// Lokale Meter.
    pub ort: Pt,
    /// Absolute Höhe in Metern.
    pub hoehe: Option<f64>,
    /// Worauf sich die Höhe bezieht, etwa „Rohrsohle“.
    pub bezug: &'static str,
}

/// Station als 0+012,50.
pub(crate) fn station(s: f64) -> String {
    let cm = (s * 100.).round() as i64;
    format!("{}+{:03},{:02}", cm / 100_000, cm / 100 % 1000, cm % 100)
}

pub(super) fn punkte(l: &Lagebild, eigene: &[Eigenpunkt]) -> Vec<Absteckpunkt> {
    let mut out = vec![];
    // Ohne Höhenbezug bleibt jede Höhe offen.
    let mut neu = |nummer: String, art, beschreibung: String, ort, kote: Option<Kote>| {
        let kote = kote.filter(|_| l.rahmen.hoehen);
        out.push(Absteckpunkt {
            nummer,
            art,
            beschreibung,
            ort,
            hoehe: kote.map(|k| k.z),
            bezug: kote.map_or("offen", |k| k.bezug),
        });
    };
    for g in &l.gebaeude {
        for (i, &p) in g.ring.iter().enumerate() {
            let kote = g.fussboden.map(|z| Kote { z, bezug: FUSSBODEN });
            neu(format!("{}.{}", g.kennung, i + 1), Art::Gebaeude, format!("Gebäude {}, Außenecke {}", g.kennung, i + 1), p, kote);
        }
    }
    for (i, w) in l.wege.iter().enumerate() {
        for (j, q) in w.querschnitte.iter().enumerate() {
            for (zusatz, wo, p) in [("", "Achse", q.achse), ("L", "linker Rand", q.links), ("R", "rechter Rand", q.rechts)] {
                neu(
                    format!("W{}.{}{zusatz}", i + 1, j + 1),
                    Art::Weg,
                    format!("{}, {wo}, Station {}", w.name, station(q.station)),
                    Pt::new(p[0], p[1]),
                    Some(Kote { z: p[2], bezug: "Oberkante Belag" }),
                );
            }
        }
    }
    for (i, s) in l.stellflaechen.iter().enumerate() {
        for (j, p) in s.ecken.iter().enumerate() {
            let kote = Kote { z: p[2], bezug: "Oberkante Belag" };
            neu(format!("P{}.{}", i + 1, j + 1), Art::Stellplatz, format!("Stellplatz {}, Ecke {}", s.name, j + 1), Pt::new(p[0], p[1]), Some(kote));
        }
    }
    // Abgesteckt wird nur, was neu gebaut wird.
    for z in l.leitungen.iter().filter(|z| z.zustand == Zustand::Geplant) {
        for (i, &(p, kote)) in z.punkte.iter().enumerate() {
            neu(format!("{}.{}", z.kennung, i + 1), Art::Leitung, z.name.clone(), p, kote);
        }
    }
    for s in l.schaechte.iter().filter(|s| s.zustand == Zustand::Geplant) {
        let hoehen: Vec<_> = [("D", s.deckel, "Oberkante Deckel"), ("S", s.sohle, "Schachtsohle")]
            .into_iter()
            .filter_map(|(k, z, bezug)| z.map(|z| (k, Kote { z, bezug })))
            .collect();
        if hoehen.is_empty() {
            neu(s.kennung.clone(), Art::Schacht, s.name.clone(), s.ort, None);
        }
        for (k, kote) in hoehen {
            neu(format!("{}{k}", s.kennung), Art::Schacht, s.name.clone(), s.ort, Some(kote));
        }
    }
    for p in eigene {
        let kote = p.hoehe.map(|z| Kote { z, bezug: "Eingabe" });
        neu(p.name.clone(), Art::Eigen, format!("Eigener Punkt {}", p.name), Pt::new(p.ort[0], p.ort[1]), kote);
    }
    out
}

/// Feld einer Punktliste ohne Trennzeichen und ohne Formelzeichen am Anfang.
fn feld(t: &str) -> String {
    let t: String = t.chars().map(|c| if c == ';' || c == '"' || c.is_control() { ' ' } else { c }).collect();
    t.trim().trim_start_matches(['=', '+', '-', '@', '#']).trim().to_owned()
}

/// Punktliste mit Dezimalpunkt und Semikolon. Der Kopf nennt Lage- und
/// Höhenbezug, die Tabelle beginnt mit einer Titelzeile.
pub(crate) fn schreiben(l: &Lagebild) -> R<String> {
    l.ausgabe_pruefen()?;
    if l.punkte.is_empty() {
        return Err("Es gibt noch keine Absteckpunkte.".into());
    }
    let mut out = String::from("# KIONOV.plan · Absteckpunkte\n");
    for (k, v) in [
        ("Projekt", l.projekt.as_str()),
        ("Lagebezug", l.rahmen.lage.as_str()),
        ("Höhenbezug", l.rahmen.hoehenname()),
        ("Einheit", "Meter"),
        ("Planstand", stand::kurz(l).as_str()),
    ] {
        writeln!(out, "# {k};{}", feld(v)).unwrap();
    }
    out.push_str("Punkt;Ost;Nord;Höhe;Art;Beschreibung;Höhe gilt für\n");
    for p in &l.punkte {
        let [e, n] = l.rahmen.gitter(p.ort);
        let z = p.hoehe.map(|z| format!("{z:.4}")).unwrap_or_default();
        writeln!(out, "{};{e:.4};{n:.4};{z};{};{};{}", p.nummer, p.art.titel(), feld(&p.beschreibung), p.bezug).unwrap();
    }
    Ok(out)
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Messpunkt {
    pub nummer: String,
    /// Ost und Nord.
    pub ort: [f64; 2],
    pub hoehe: Option<f64>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Liste {
    pub lagebezug: Option<String>,
    pub hoehenbezug: Option<String>,
    pub punkte: Vec<Messpunkt>,
}

fn zahl(t: &str) -> Option<f64> {
    t.trim().replace(',', ".").parse::<f64>().ok().filter(|v| v.is_finite())
}
/// Spalten nach ihrem Namen. X und Y vertauschen Vermessung und Zeichnung
/// gegeneinander, deshalb gelten sie nicht.
fn spalten(felder: &[&str]) -> R<[Option<usize>; 4]> {
    let klein: Vec<String> = felder.iter().map(|f| f.trim().to_lowercase()).collect();
    if klein.iter().any(|f| f == "x" || f == "y") {
        return Err("Die Spalten X und Y sind mehrdeutig. Bitte mit Ost und Nord benennen.".into());
    }
    let finde = |namen: &[&str]| klein.iter().position(|f| namen.contains(&f.as_str()));
    let punkt = finde(&["punkt", "punktnummer", "punktnr", "nummer", "nr", "id", "name", "point"]);
    let ost = finde(&["ost", "ostwert", "rechtswert", "e", "east", "easting"]);
    let nord = finde(&["nord", "nordwert", "hochwert", "n", "north", "northing"]);
    let hoehe = finde(&["höhe", "hoehe", "h", "z", "elevation", "height"]);
    if punkt.is_none() || ost.is_none() || nord.is_none() {
        return Err("In der Titelzeile fehlen Punkt, Ost oder Nord.".into());
    }
    Ok([punkt, ost, nord, hoehe])
}

/// Liest eine Punktliste, auch aus einem Vermessungsgerät. Ohne Titelzeile
/// gilt die Reihenfolge Punkt, Ost, Nord, Höhe.
pub(crate) fn lesen(text: &str) -> R<Liste> {
    let mut l = Liste::default();
    let mut ordnung: Option<[Option<usize>; 4]> = None;
    let mut da = BTreeSet::new();
    for (i, zeile) in text.trim_start_matches('\u{feff}').lines().enumerate() {
        let zeile = zeile.trim();
        if let Some(k) = zeile.strip_prefix('#') {
            if let Some((k, v)) = k.split_once(';') {
                let v = Some(v.trim().to_owned()).filter(|v| !v.is_empty());
                match k.trim() {
                    "Lagebezug" => l.lagebezug = v,
                    "Höhenbezug" => l.hoehenbezug = v,
                    _ => {}
                }
            }
            continue;
        }
        if zeile.is_empty() {
            continue;
        }
        let trenner = [';', '\t', ','].into_iter().find(|t| zeile.contains(*t));
        let felder: Vec<&str> = match trenner {
            Some(t) => zeile.split(t).map(str::trim).collect(),
            None => zeile.split_whitespace().collect(),
        };
        if ordnung.is_none() {
            // Eine Titelzeile hat an zweiter Stelle keine Zahl.
            if felder.get(1).is_some_and(|f| zahl(f).is_none()) {
                ordnung = Some(spalten(&felder)?);
                continue;
            }
            ordnung = Some([Some(0), Some(1), Some(2), Some(3)]);
        }
        let [punkt, ost, nord, hoehe] = ordnung.unwrap_or_default();
        let hol = |k: Option<usize>| k.and_then(|k| felder.get(k)).copied().unwrap_or("");
        let fehler = |t: &str| format!("Zeile {}: {t}", i + 1);
        let nummer = hol(punkt).to_owned();
        if nummer.is_empty() || nummer.chars().count() > 40 {
            return Err(fehler("Die Punktnummer fehlt oder ist zu lang."));
        }
        let (Some(e), Some(n)) = (zahl(hol(ost)), zahl(hol(nord))) else {
            return Err(fehler("Ost oder Nord ist keine Zahl."));
        };
        let z = hol(hoehe);
        let z = if z.is_empty() { None } else { Some(zahl(z).ok_or_else(|| fehler("Die Höhe ist keine Zahl."))?) };
        if !da.insert(nummer.to_lowercase()) {
            return Err(fehler(&format!("Der Punkt {nummer} steht doppelt in der Liste.")));
        }
        l.punkte.push(Messpunkt { nummer, ort: [e, n], hoehe: z });
        if l.punkte.len() > MAX_ZEILEN {
            return Err(format!("Bis zu {MAX_ZEILEN} Punkte je Liste."));
        }
    }
    if l.punkte.is_empty() {
        return Err("Die Liste enthält keine Punkte.".into());
    }
    Ok(l)
}

/// Messung minus Plan in Millimetern.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Abweichung {
    pub nummer: String,
    pub ost: f64,
    pub nord: f64,
    pub lage: f64,
    /// Leer, wenn im Plan oder in der Messung die Höhe fehlt.
    pub hoehe: Option<f64>,
    /// Leer ohne Toleranz oder ohne Höhe.
    pub eingehalten: Option<bool>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Vergleich {
    pub zeilen: Vec<Abweichung>,
    /// In der Messung, aber nicht im Plan.
    pub unbekannt: Vec<String>,
    /// Im Plan, aber nicht in der Messung.
    pub fehlt: Vec<String>,
    pub hinweise: Vec<String>,
}

/// Vergleicht eine Messung mit dem aktuellen Plan. `toleranz` in Millimetern
/// gilt für Lage und Höhe.
pub(crate) fn vergleichen(l: &Lagebild, m: &Liste, toleranz: Option<f64>) -> R<Vergleich> {
    l.ausgabe_pruefen()?;
    if toleranz.is_some_and(|t| !t.is_finite() || t <= 0.) {
        return Err("Die Toleranz in Millimetern muss größer als 0 sein.".into());
    }
    if m.lagebezug.as_ref().is_some_and(|b| *b != feld(&l.rahmen.lage)) {
        return Err(format!(
            "Die Liste gilt für {}, der Plan für {}. Zuerst in dasselbe System umrechnen.",
            m.lagebezug.as_deref().unwrap_or(""),
            l.rahmen.lage
        ));
    }
    let mut v = Vergleich::default();
    let plan: BTreeMap<String, &Absteckpunkt> = l.punkte.iter().map(|p| (p.nummer.to_lowercase(), p)).collect();
    let mut gemessen = BTreeSet::new();
    let mut vertauscht = 0;
    for q in &m.punkte {
        let k = q.nummer.to_lowercase();
        let Some(p) = plan.get(&k) else {
            v.unbekannt.push(q.nummer.clone());
            continue;
        };
        gemessen.insert(k);
        let [e, n] = l.rahmen.gitter(p.ort);
        let (ost, nord) = ((q.ort[0] - e) * 1000., (q.ort[1] - n) * 1000.);
        let lage = ost.hypot(nord);
        if lage > 1e5 && (q.ort[1] - e).hypot(q.ort[0] - n) < 1. {
            vertauscht += 1;
        }
        let hoehe = p.hoehe.zip(q.hoehe).map(|(a, b)| (b - a) * 1000.);
        let eingehalten = toleranz.and_then(|t| match hoehe {
            _ if lage > t => Some(false),
            Some(h) => Some(h.abs() <= t),
            None => None,
        });
        v.zeilen.push(Abweichung { nummer: p.nummer.clone(), ost, nord, lage, hoehe, eingehalten });
    }
    if vertauscht > 0 {
        return Err("In der Liste sind Ost und Nord vertauscht.".into());
    }
    if v.zeilen.is_empty() {
        return Err("Keine Punktnummer der Liste kommt im Plan vor.".into());
    }
    v.fehlt = l.punkte.iter().filter(|p| !gemessen.contains(&p.nummer.to_lowercase())).map(|p| p.nummer.clone()).collect();
    if m.lagebezug.is_none() {
        v.hinweise.push(format!("Die Liste nennt keinen Lagebezug. Verglichen ist mit {}.", l.rahmen.lage));
    }
    match &m.hoehenbezug {
        Some(h) if *h != feld(l.rahmen.hoehenname()) => {
            v.hinweise.push(format!("Höhen der Liste gelten für „{h}“, im Plan für „{}“.", l.rahmen.hoehenname()));
        }
        None if v.zeilen.iter().any(|z| z.hoehe.is_some()) => v.hinweise.push("Die Liste nennt keinen Höhenbezug.".into()),
        _ => {}
    }
    Ok(v)
}
