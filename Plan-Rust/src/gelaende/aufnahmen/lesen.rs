//! LAND-01 · Vermessungsdateien als unveränderte [`Quelle`] lesen.
//!
//! LandXML, DXF, ASC und einfache Punktlisten liest LAND-02, Punktwolken der
//! Leser des Laserscans. Neu sind Punktlisten mit Kopfzeile, Genauigkeit und
//! GNSS-Lösung sowie Koordinaten im Leica-Format GSI.
use super::*;
use aufmasskern::wolke::{self, Format, Unit};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashMap},
    fs::File,
    io::{Read, Seek},
    path::Path,
};

pub(crate) const ENDUNGEN: [&str; 12] =
    ["csv", "txt", "xyz", "gsi", "xml", "landxml", "dxf", "asc", "ply", "e57", "las", "laz"];
/// Textdateien. Größere XYZ-Dateien gelten als Punktwolke.
const BYTES: u64 = 64 << 20;
/// Zellen einer ausgedünnten Punktwolke, je Zelle bleibt ein gemessener Punkt.
const ZELLEN: f64 = 3000.;
/// Gemerkte Punkte je Zelle für die mittlere Höhe.
const JE_ZELLE: usize = 65;

/// Bereich um das Grundstück in Metern des Bezugssystems.
pub(crate) type Fenster = Option<[XY; 2]>;

pub(crate) fn datei(path: &Path, fenster: Fenster) -> R<Aufnahme> {
    let name = path.file_name().and_then(|x| x.to_str()).ok_or("Dateinamen prüfen.")?;
    let endung = path.extension().and_then(|x| x.to_str()).unwrap_or("").to_ascii_lowercase();
    if !ENDUNGEN.contains(&endung.as_str()) {
        return Err(format!("Dieses Format liest PLAN nicht. Möglich sind {}.", ENDUNGEN.join(", ")));
    }
    let mut f = File::open(path).map_err(|e| format!("{name}: {e}"))?;
    let gross = f.metadata().map_err(|e| e.to_string())?.len() > BYTES;
    let summe = pruefsumme(&mut f)?;
    let mut q = if ["ply", "e57", "las", "laz"].contains(&endung.as_str()) || (endung == "xyz" && gross) {
        wolke(&f, Format::from_ext(&endung)?, fenster)?
    } else {
        if gross {
            return Err("Bis zu 64 MiB je Vermessungsdatei. Den Ausschnitt verkleinern.".into());
        }
        let mut daten = Vec::new();
        f.read_to_end(&mut daten).map_err(|e| e.to_string())?;
        // Eine lange Liste ohne Raster ist eine Punktwolke.
        let viele = endung == "xyz" && daten.iter().filter(|b| **b == b'\n').count() > PUNKTE;
        match text(&endung, &einlesen::text(daten), fenster) {
            Err(_) if viele => wolke(&f, Format::Xyz, fenster)?,
            q => q?,
        }
    };
    q.datei = name.chars().filter(|c| !c.is_control()).take(120).collect();
    q.pruefsumme = summe;
    q.validate()?;
    if q.anzahl() == 0 {
        return Err("Die Datei enthält keine Punkte mit Koordinaten.".into());
    }
    let stamm = name.rsplit_once('.').map_or(name, |n| n.0);
    Ok(Aufnahme::neu(stamm, q))
}
fn pruefsumme(f: &mut File) -> R<String> {
    let mut h = Sha256::new();
    let mut puffer = vec![0; 1 << 20];
    loop {
        let n = f.read(&mut puffer).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        h.update(&puffer[..n]);
    }
    f.rewind().map_err(|e| e.to_string())?;
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

pub(crate) fn text(endung: &str, text: &str, fenster: Fenster) -> R<Quelle> {
    let text = text.trim_start_matches('\u{feff}');
    match endung {
        "gsi" => gsi(text),
        "csv" | "txt" | "xyz" => {
            if gsi_zeile(text) {
                return gsi(text);
            }
            match liste(text)? {
                Some(q) => Ok(q),
                None => aus_roh(einlesen::formate::lesen("xyz", text)?, fenster),
            }
        }
        _ => aus_roh(einlesen::formate::lesen(endung, text)?, fenster),
    }
}

fn zahl(t: &str) -> Option<f64> {
    t.trim().replace(',', ".").parse::<f64>().ok().filter(|x| x.is_finite())
}
fn drin(f: Fenster, p: &[f64]) -> bool {
    f.is_none_or(|[a, b]| p[0] >= a[0] && p[1] >= a[1] && p[0] <= b[0] && p[1] <= b[1])
}
fn schluessel(p: [f64; 3]) -> [u64; 3] {
    p.map(f64::to_bits)
}
/// Legt einen Punkt einmal an und gibt seine Stelle zurück.
fn punkt(da: &mut HashMap<[u64; 3], usize>, q: &mut Quelle, id: &str, p: [f64; 3]) -> usize {
    let i = *da.entry(schluessel(p)).or_insert_with(|| {
        let hoehe = Some(p[2]).filter(|z| z.is_finite());
        q.punkte.push(Messpunkt { ort: [p[0], p[1]], hoehe, ..Messpunkt::default() });
        q.punkte.len() - 1
    });
    if q.punkte[i].nummer.is_empty() {
        q.punkte[i].nummer = id.chars().take(40).collect();
    }
    i
}

/// Rohdaten von LAND-02 mit gemeinsamen Punkten ablegen.
fn aus_roh(mut r: Roh, fenster: Fenster) -> R<Quelle> {
    let mut q = Quelle {
        format: r.format.into(),
        bezug: r.bezug,
        hoehensystem: Hoehensystem::erkennen(&r.hoehensystem),
        einheit: (!r.ohne_einheit).then_some(Einheit::Meter),
        meldungen: std::mem::take(&mut r.meldungen),
        ..Quelle::default()
    };
    if !r.hoehensystem.trim().is_empty() && q.hoehensystem == Hoehensystem::Unbekannt {
        q.meldungen.push(format!("Höhensystem „{}“ nicht erkannt.", r.hoehensystem.trim()));
    }
    if let Some(r) = r.raster.take() {
        q.art = Art::Hoehenraster;
        q.raster = Some(raster(&r, fenster, &mut q.meldungen));
        return Ok(q);
    }
    let vorher = r.dreiecke.len();
    if vorher > DREIECKE && fenster.is_some() {
        r.dreiecke.retain(|d| d.iter().any(|p| drin(fenster, p)));
        q.meldungen.push(format!("{} von {vorher} Dreiecken um das Grundstück übernommen.", r.dreiecke.len()));
    }
    let netz = !r.dreiecke.is_empty();
    let punkte = r.punkte.len() + r.linien.iter().map(|l| l.punkte.len()).sum::<usize>();
    if r.dreiecke.len() > DREIECKE || (vorher > DREIECKE && !netz) || (!netz && punkte > PUNKTE) {
        return Err(format!(
            "Die Datei ist für eine gespeicherte Aufnahme zu groß. Möglich sind {PUNKTE} Punkte und {DREIECKE} Dreiecke am Grundstück. Die Datei zuschneiden oder ausdünnen."
        ));
    }
    let mut da = HashMap::new();
    for d in &r.dreiecke {
        let t = d.map(|p| punkt(&mut da, &mut q, "", p));
        q.dreiecke.push(t);
    }
    for (id, p) in &r.punkte {
        // Netzpunkte ohne Dreieck stammen aus unsichtbaren Teilen der Fläche.
        if !netz || da.contains_key(&schluessel(*p)) {
            punkt(&mut da, &mut q, id, *p);
        }
    }
    for l in &r.linien {
        let punkte = l.punkte.iter().map(|p| punkt(&mut da, &mut q, "", *p)).collect();
        q.linien.push(Messlinie { punkte, geschlossen: l.geschlossen, hoehenlinie: l.hoehenlinie });
    }
    if netz {
        q.art = Art::Gelaendemodell;
        // Festpunkte neben der Fläche bleiben für den Vergleich erhalten.
        if !r.fest.is_empty() {
            q.meldungen.retain(|m| !m.contains("außerhalb der Fläche"));
            q.meldungen.push(format!("{} Vermessungspunkte neben der Fläche für den Vergleich behalten.", r.fest.len()));
        }
        for (id, p) in &r.fest {
            punkt(&mut da, &mut q, id, *p);
        }
    }
    q.rand = r.rand.iter().map(|p| ([p[0], p[1]], Some(p[2]).filter(|z| z.is_finite()))).collect();
    if !r.loecher.is_empty() && !netz {
        q.meldungen.push(format!("{} Aussparungen der Datei nicht übernommen.", r.loecher.len()));
    }
    if q.punkte.len() > PUNKTE {
        return Err(format!("Die Aufnahme hat {} Punkte, möglich sind {PUNKTE}. Die Datei ausdünnen.", q.punkte.len()));
    }
    Ok(q)
}

/// Auf das Grundstück zuschneiden und bei Bedarf ausdünnen.
fn raster(r: &Raster, fenster: Fenster, meldungen: &mut Vec<String>) -> Messraster {
    let bereich = |k: usize, n: usize| {
        let [a, b] = fenster?;
        let von = ((a[k] - r.ecke[k]) / r.weite).floor();
        let bis = ((b[k] - r.ecke[k]) / r.weite).ceil();
        (bis >= 1. && von <= (n - 2) as f64).then(|| (von.max(0.) as usize, (bis as usize).min(n - 1)))
    };
    let voll = [(0, r.spalten - 1), (0, r.zeilen - 1)];
    // Nur zuschneiden, wenn das Raster das Grundstück überhaupt trifft.
    let [i, j] = match (bereich(0, r.spalten), bereich(1, r.zeilen)) {
        (Some(i), Some(j)) => [i, j],
        _ => voll,
    };
    if [i, j] != voll {
        meldungen.push("Höhenraster auf den Bereich um das Grundstück zugeschnitten.".into());
    }
    let anzahl = |v: (usize, usize), k: usize| (v.1 - v.0) / k + 1;
    let mut k = 1;
    while anzahl(i, k) * anzahl(j, k) > RASTER {
        k += 1;
    }
    let weite = r.weite * k as f64;
    if k > 1 {
        meldungen.push(format!("Höhenraster von {} m auf {} m ausgedünnt.", de(r.weite, 2), de(weite, 2)));
    }
    let (spalten, zeilen) = (anzahl(i, k), anzahl(j, k));
    let orte = (0..zeilen).flat_map(|b| (0..spalten).map(move |a| (a, b)));
    Messraster {
        ecke: [r.ecke[0] + i.0 as f64 * r.weite, r.ecke[1] + j.0 as f64 * r.weite],
        weite,
        spalten,
        zeilen,
        z: orte.map(|(a, b)| r.an(i.0 + a * k, j.0 + b * k)).collect(),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Spalte {
    Nummer,
    Ost,
    Nord,
    Hoehe,
    SLage,
    SHoehe,
    Loesung,
    Code,
}
fn einheit(t: &str) -> Option<Einheit> {
    match t {
        "m" | "meter" => Some(Einheit::Meter),
        "cm" => Some(Einheit::Zentimeter),
        "mm" => Some(Einheit::Millimeter),
        "ft" | "fuss" | "fuß" => Some(Einheit::Fuss),
        _ => None,
    }
}
/// Spalte und die Einheit dahinter, etwa „Ost_m“ oder „H [mm]“. Der dritte
/// Wert nennt die mehrdeutigen Namen X und Y.
fn spalte(t: &str) -> Option<(Spalte, Option<Einheit>, bool)> {
    let t = t.to_lowercase();
    let teile: Vec<&str> = t.split(|c: char| !c.is_alphanumeric()).filter(|s| !s.is_empty()).collect();
    let e = teile.last().filter(|_| teile.len() > 1).and_then(|s| einheit(s));
    let name = teile[..teile.len() - usize::from(e.is_some())].concat();
    let s = match name.as_str() {
        "punkt" | "punktnummer" | "punktnr" | "nr" | "nummer" | "pnr" | "id" | "name" | "point" | "punto" => Spalte::Nummer,
        "ost" | "ostwert" | "rechtswert" | "rechts" | "e" | "east" | "easting" | "est" | "x" => Spalte::Ost,
        "nord" | "nordwert" | "hochwert" | "hoch" | "n" | "north" | "northing" | "y" => Spalte::Nord,
        "höhe" | "hoehe" | "h" | "z" | "height" | "elevation" | "quota" | "kote" => Spalte::Hoehe,
        "slage" | "hrms" | "mlage" | "sigmalage" => Spalte::SLage,
        "shöhe" | "shoehe" | "vrms" | "mhöhe" | "mhoehe" | "sigmahöhe" => Spalte::SHoehe,
        "lösung" | "loesung" | "status" | "solution" => Spalte::Loesung,
        "code" | "objektcode" | "bemerkung" | "codice" => Spalte::Code,
        _ => return None,
    };
    Some((s, e, matches!(name.as_str(), "x" | "y")))
}
fn trennen(z: &str) -> Vec<&str> {
    for c in [';', '\t'] {
        if z.contains(c) {
            return z.split(c).map(str::trim).collect();
        }
    }
    if z.contains(',') && !z.contains(' ') {
        return z.split(',').collect();
    }
    z.split_whitespace().collect()
}

type Kopf = HashMap<Spalte, (usize, Option<Einheit>)>;
/// Kopfzeile einer Punktliste. `None`, wenn es keine ist.
fn kopfzeile(v: &[&str], q: &mut Quelle) -> R<Option<Kopf>> {
    if ["P", "B", "G", "H", "L"].contains(&v[0]) && v.get(2).is_some_and(|t| zahl(t).is_some()) {
        return Err("Das ist die Gelände-CSV von PLAN. Sie enthält schon ein Gelände und wird unter „Gelände öffnen“ gelesen.".into());
    }
    let mut k = Kopf::new();
    let mut xy = false;
    for (i, t) in v.iter().enumerate() {
        let Some((s, e, unklar)) = spalte(t) else { continue };
        xy |= unklar;
        if k.insert(s, (i, e)).is_some() {
            return Err(format!("Die Spalte „{t}“ kommt in der Kopfzeile doppelt vor."));
        }
    }
    let (Some(o), Some(n)) = (k.get(&Spalte::Ost), k.get(&Spalte::Nord)) else {
        if k.len() > 1 {
            return Err("In der Kopfzeile fehlen Ost und Nord. Die Spalten etwa Punkt, Ost, Nord und Höhe nennen.".into());
        }
        return Ok(None);
    };
    let h = k.get(&Spalte::Hoehe).map_or(o.1, |s| s.1);
    if o.1 != n.1 || o.1 != h {
        return Err("Ost, Nord und Höhe stehen in verschiedenen Einheiten. Die Datei einheitlich ausgeben.".into());
    }
    q.einheit = o.1.or(q.einheit);
    if xy {
        q.meldungen.push("X als Ost und Y als Nord gelesen. In der Vermessung steht X oft für Nord, deshalb die Achsen prüfen.".into());
    }
    Ok(Some(k))
}
/// Punktliste mit Kopfzeile. `None`, wenn keine Kopfzeile da ist.
fn liste(text: &str) -> R<Option<Quelle>> {
    let mut q = Quelle { format: "Punktliste".into(), ..Quelle::default() };
    let mut kopf: Option<Kopf> = None;
    let mut namen: BTreeMap<String, usize> = BTreeMap::new();
    for (i, zeile) in text.lines().enumerate() {
        let zeile = zeile.trim();
        if zeile.is_empty() {
            continue;
        }
        if let Some(t) = zeile.strip_prefix('#') {
            angabe(t, &mut q)?;
            continue;
        }
        let v = trennen(zeile);
        let Some(s) = &kopf else {
            kopf = kopfzeile(&v, &mut q)?;
            if kopf.is_none() {
                return Ok(None);
            }
            continue;
        };
        let feld = |k: Spalte| s.get(&k).and_then(|c| v.get(c.0)).map_or("", |t| t.trim_matches('"').trim());
        let wert = |k: Spalte| match feld(k) {
            "" => Ok(None),
            t => zahl(t).map(Some).ok_or_else(|| format!("Zeile {}: „{t}“ ist keine Zahl.", i + 1)),
        };
        // Genauigkeiten ohne eigene Einheit stehen in Millimetern.
        let genau = |k: Spalte| -> R<Option<f64>> {
            let e = s.get(&k).and_then(|c| c.1).unwrap_or(Einheit::Millimeter);
            Ok(wert(k)?.map(|x| x * e.faktor() * 1000.))
        };
        let (Some(o), Some(n)) = (wert(Spalte::Ost)?, wert(Spalte::Nord)?) else {
            return Err(format!("Zeile {}: Ost oder Nord fehlt.", i + 1));
        };
        let nummer: String = feld(Spalte::Nummer).chars().take(40).collect();
        if !nummer.is_empty() {
            *namen.entry(nummer.to_lowercase()).or_default() += 1;
        }
        let loesung = match feld(Spalte::Loesung).to_lowercase().as_str() {
            "" => None,
            "fix" | "fixed" | "fixiert" | "rtk fix" => Some(Loesung::Fix),
            "float" | "rtk float" => Some(Loesung::Float),
            _ => Some(Loesung::Einzeln),
        };
        q.punkte.push(Messpunkt {
            nummer,
            ort: [o, n],
            hoehe: wert(Spalte::Hoehe)?,
            s_lage: genau(Spalte::SLage)?,
            s_hoehe: genau(Spalte::SHoehe)?,
            loesung,
            code: feld(Spalte::Code).chars().take(40).collect(),
        });
        if q.punkte.len() > PUNKTE {
            return Err(format!("Mehr als {PUNKTE} Punkte in der Liste. Die Datei ausdünnen."));
        }
    }
    if kopf.is_none() {
        return Ok(None);
    }
    let doppelt = namen.values().filter(|n| **n > 1).count();
    if doppelt > 0 {
        q.meldungen.push(format!("{doppelt} Punktnummern kommen mehrfach vor und zählen nicht zum Vergleich über Nummern."));
    }
    let ohne = q.punkte.iter().filter(|p| p.hoehe.is_none()).count();
    if ohne > 0 {
        q.meldungen.push(format!("{ohne} Punkte ohne Höhe."));
    }
    if q.punkte.iter().any(|p| p.loesung.is_some()) {
        q.art = Art::Gnss;
    }
    Ok(Some(q))
}
/// Kopfangabe wie „# Lagebezug;EPSG:25832“.
fn angabe(t: &str, q: &mut Quelle) -> R<()> {
    let Some((k, w)) = t.split_once(';').or_else(|| t.split_once(':')) else { return Ok(()) };
    let w = w.trim();
    match k.trim().to_lowercase().as_str() {
        "lagebezug" if ["lokal", "örtlich"].contains(&w.to_lowercase().as_str()) => {}
        "lagebezug" => {
            let e = Bezug::erkennen(w)?;
            q.bezug = Some(e.bezug);
            q.meldungen.extend(e.hinweis);
        }
        "höhenbezug" | "hoehenbezug" | "höhensystem" => {
            q.hoehensystem = Hoehensystem::erkennen(w);
            if q.hoehensystem == Hoehensystem::Unbekannt {
                q.meldungen.push(format!("Höhensystem „{}“ nicht erkannt.", w.chars().take(60).collect::<String>()));
            }
        }
        "messdatum" if crate::ausgabe::date_ok(w) => q.messdatum = w.into(),
        "messdatum" => q.meldungen.push("Das Messdatum steht nicht als JJJJ-MM-TT da und fehlt deshalb.".into()),
        "einheit" => {
            q.einheit = Some(einheit(&w.to_lowercase()).ok_or_else(|| format!("Einheit „{w}“ nicht erkannt."))?);
        }
        _ => {}
    }
    Ok(())
}

fn gsi_zeile(t: &str) -> bool {
    let z = t.lines().map(str::trim).find(|z| !z.is_empty()).unwrap_or("");
    let w = z.trim_start_matches('*').split_whitespace().next().unwrap_or("");
    w.is_ascii() && w.starts_with("11") && [15, 23].contains(&w.len()) && matches!(w.as_bytes()[6], b'+' | b'-')
}
/// Leica GSI-8 und GSI-16. Gelesen werden fertige Koordinaten. Richtungen und
/// Strecken wertet die Vermessung aus, etwa mit SURVEY.
fn gsi(text: &str) -> R<Quelle> {
    let mut q = Quelle { format: "Leica GSI".into(), art: Art::Tachymeter, einheit: Some(Einheit::Meter), ..Quelle::default() };
    let mut roh = 0;
    for (i, zeile) in text.lines().enumerate() {
        let zeile = zeile.trim();
        if zeile.is_empty() {
            continue;
        }
        let breite = if zeile.starts_with('*') { 23 } else { 15 };
        let fehler = || format!("GSI, Zeile {}: nicht lesbar.", i + 1);
        let (mut nummer, mut xyz, mut code) = (String::new(), [None; 3], String::new());
        for w in zeile.trim_start_matches('*').split_whitespace() {
            if !w.is_ascii() || w.len() != breite {
                return Err(fehler());
            }
            let (kopf, wert) = w.split_at(7);
            let ziffern = wert.trim_start_matches('0');
            match &kopf[..2] {
                "11" => nummer = ziffern.into(),
                "71" => code = ziffern.into(),
                "81" | "82" | "83" => {
                    // Die sechste Stelle nennt Einheit und Nachkommastellen.
                    let k = match kopf.as_bytes()[5] {
                        b'0' => 1e3,
                        b'6' => 1e4,
                        b'8' => 1e5,
                        b'1' | b'7' => return Err("GSI in Fuß. Bitte in Metern ausgeben.".into()),
                        _ => return Err(fehler()),
                    };
                    let v = wert.parse::<u64>().map_err(|_| fehler())? as f64 / k;
                    let v = if kopf.ends_with('-') { -v } else { v };
                    xyz[usize::from(kopf.as_bytes()[1] - b'1')] = Some(v);
                }
                _ => {}
            }
        }
        match xyz {
            [Some(o), Some(n), hoehe] => q.punkte.push(Messpunkt { nummer, ort: [o, n], hoehe, code, ..Messpunkt::default() }),
            _ => roh += 1,
        }
    }
    if q.punkte.is_empty() {
        return Err("Die GSI-Datei enthält nur Richtungen und Strecken. Zuerst in der Vermessung oder in SURVEY zu Koordinaten auswerten.".into());
    }
    if q.punkte.len() > PUNKTE {
        return Err(format!("Mehr als {PUNKTE} Punkte. Die Datei ausdünnen."));
    }
    if roh > 0 {
        q.meldungen.push(format!("{roh} Messungen ohne Koordinaten nicht gelesen. Ihre Auswertung gehört in die Vermessung oder nach SURVEY."));
    }
    Ok(q)
}

/// Punktwolke auf einen gemessenen Punkt je Zelle ausdünnen.
fn wolke(f: &File, format: Format, mut fenster: Fenster) -> R<Quelle> {
    let neu = || f.try_clone().and_then(|mut f| f.rewind().map(|_| f)).map_err(|e| e.to_string());
    // Erster Durchgang für die Ausdehnung im Fenster.
    let (mut lo, mut hi, mut n) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2], 0_u64);
    let info = wolke::read(neu()?, format, Unit::Metre, |_, _| Ok(()), |p| {
        if drin(fenster, &p.xyz) {
            for k in 0..2 {
                lo[k] = lo[k].min(p.xyz[k]);
                hi[k] = hi[k].max(p.xyz[k]);
            }
            n += 1;
        }
        Ok(())
    })?;
    let mut meldungen = vec![];
    if n < 3 {
        // Am Grundstück liegt nichts. Den Grund nennt der Vergleich.
        (lo, hi) = ([info.min[0], info.min[1]], [info.max[0], info.max[1]]);
        (n, fenster) = (info.points, None);
    } else if n < info.points {
        meldungen.push("Punktwolke auf den Bereich um das Grundstück zugeschnitten.".into());
    }
    let (b, h) = (hi[0] - lo[0], hi[1] - lo[1]);
    let mut weite = (b * h / ZELLEN).sqrt().max(b.max(h) / ZELLEN).max(1e-3);
    // Schmale Streifen dürfen die Zahl der Zellen nicht sprengen.
    while (b / weite + 1.) * (h / weite + 1.) > 1.2 * ZELLEN {
        weite *= 1.1;
    }
    let mut zellen: BTreeMap<(u32, u32), (u64, Vec<[f64; 3]>)> = BTreeMap::new();
    // Fester Startwert, damit dieselbe Datei immer dieselben Punkte ergibt.
    let mut zufall = 0x9E37_79B9_7F4A_7C15_u64;
    wolke::read(neu()?, format, Unit::Metre, |_, _| Ok(()), |p| {
        if drin(fenster, &p.xyz) {
            let k = |i: usize| ((p.xyz[i] - lo[i]) / weite) as u32;
            let (anzahl, v) = zellen.entry((k(0), k(1))).or_default();
            *anzahl += 1;
            if v.len() < JE_ZELLE {
                v.push(p.xyz);
            } else {
                zufall ^= zufall << 13;
                zufall ^= zufall >> 7;
                zufall ^= zufall << 17;
                if let Some(alt) = v.get_mut((zufall % *anzahl) as usize) {
                    *alt = p.xyz;
                }
            }
        }
        Ok(())
    })?;
    let punkte: Vec<Messpunkt> = zellen
        .into_values()
        .map(|(_, mut v)| {
            v.sort_by(|a, b| a[2].total_cmp(&b[2]));
            let p = v[v.len() / 2];
            Messpunkt { ort: [p[0], p[1]], hoehe: Some(p[2]), ..Messpunkt::default() }
        })
        .collect();
    meldungen.push(format!("{} von {n} gemessenen Punkten behalten, je {} m einen mit mittlerer Höhe.", punkte.len(), de(weite, 2)));
    meldungen.push("Bewuchs und Gebäude sind nicht entfernt. Eine Punktwolke vorher in SURVEY auf den Boden reduzieren.".into());
    Ok(Quelle {
        format: format.ext().to_uppercase(),
        art: Art::Punktwolke,
        // Nur E57 legt Meter fest.
        einheit: (format == Format::E57).then_some(Einheit::Meter),
        punkte,
        meldungen,
        ..Quelle::default()
    })
}
