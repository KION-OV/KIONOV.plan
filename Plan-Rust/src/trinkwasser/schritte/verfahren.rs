//! Die vier Rechenverfahren. Sie lesen nur ihre Eingaben aus dem Rechenstand.
use super::{G, R};
use crate::rechnung::{Ausgabe, Werte};
use std::f64::consts::PI;

/// Zwei Reserven gelten bis zu diesem Unterschied in Pa als gleich.
const GLEICHSTAND: f64 = 0.001;

/// Objektname aus einem Schlüssel, `strecke/12` wird zu „Strecke 12“.
fn titel(basis: &str) -> String {
    let (art, nr) = basis.split_once('/').unwrap_or((basis, ""));
    let art = match art {
        "strecke" => "Strecke",
        "entnahme" => "Entnahmestelle",
        "punkt" => "Punkt",
        andere => andere,
    };
    format!("{art} {nr}")
}
fn pflicht(w: &Werte, key: &str, einheit: &str, was: &str) -> R<f64> {
    w.optional(key, einheit)?
        .ok_or_else(|| format!("{was} fehlt."))
}
/// Basis der ersten Eingabe mit dieser Endung.
fn basis(w: &Werte, endung: &str) -> R<String> {
    w.schluessel()
        .find_map(|k| k.strip_suffix(endung))
        .map(String::from)
        .ok_or_else(|| format!("Eingabe {endung} fehlt."))
}

pub(super) fn durchfluss(w: &Werte) -> R<Ausgabe> {
    let mut out = Ausgabe::default();
    let (mut menge, mut voll) = (0., 0.);
    for k in w.schluessel() {
        if let Some(b) = k.strip_suffix("/gleichzeitigkeit") {
            let was = format!("{} · Durchfluss", titel(b));
            let v = pflicht(w, &format!("{b}/menge_je_stunde"), "m³", &was)?;
            let f = w.get(k, "1")?;
            menge += v * f;
            voll += v;
        } else if k.starts_with("durchfluss_") && k.ends_with(".menge_je_stunde") {
            menge += w.get(k, "m³")?;
        } else if k.starts_with("durchfluss_") {
            voll += w.get(k, "m³")?;
        }
    }
    if menge < 0. {
        return Err("Negativer Durchfluss.".into());
    }
    out.wert("menge_je_stunde", menge)
        .wert("ohne_gleichzeitigkeit", voll);
    Ok(out)
}

/// Linear zwischen den belegten Stützpunkten, ohne Extrapolation.
fn gefaelle(punkte: &[(f64, f64)], q: f64) -> R<f64> {
    let (Some(erster), Some(letzter)) = (punkte.first(), punkte.last()) else {
        return Err("Rohrkennlinie fehlt.".into());
    };
    // Summen von Durchflüssen treffen einen Randpunkt nur bis auf Rundung.
    let rand = letzter.0 * 1e-9;
    if q < erster.0 - rand || q > letzter.0 + rand {
        return Err(format!(
            "Durchfluss {:.1} l/h liegt außerhalb der belegten Kennlinie von {:.1} bis {:.1} l/h.",
            q * 1000.,
            erster.0 * 1000.,
            letzter.0 * 1000.
        ));
    }
    let q = q.clamp(erster.0, letzter.0);
    for p in punkte.windows(2) {
        if q <= p[1].0 {
            return Ok(p[0].1 + (p[1].1 - p[0].1) * (q - p[0].0) / (p[1].0 - p[0].0));
        }
    }
    Ok(letzter.1)
}

pub(super) fn strecke(w: &Werte) -> R<Ausgabe> {
    let b = basis(w, "/laenge")?;
    let was = titel(&b);
    let laenge = w.get(&format!("{b}/laenge"), "m")?;
    let q = w
        .schluessel()
        .find(|k| k.starts_with("durchfluss_"))
        .ok_or("Durchfluss fehlt.")?;
    let q = w.get(q, "m³")?;
    let mut out = Ausgabe::default();
    if q == 0. {
        out.warnung(format!("{was} · ohne Durchfluss."));
        for n in ["reibung", "einzel", "geraete", "verlust"] {
            out.wert(n, 0.);
        }
        return Ok(out);
    }
    let innen = pflicht(
        w,
        &format!("{b}/rohr/innen"),
        "mm",
        &format!("{was} · Rohrkennlinie"),
    )?;
    let mut punkte = Vec::new();
    while let Some(m) = w.optional(
        &format!("{b}/rohr/p{:02}/menge_je_stunde", punkte.len()),
        "m³",
    )? {
        let r = w.get(
            &format!("{b}/rohr/p{:02}/druckverlust_je_meter", punkte.len()),
            "Pa",
        )?;
        punkte.push((m, r));
    }
    let je_meter = gefaelle(&punkte, q).map_err(|e| format!("{was} · {e}"))?;
    let reibung = je_meter * laenge;
    // Mittlere Geschwindigkeit aus Durchfluss und Innendurchmesser.
    let d = innen * 0.001;
    let v = q / 3600. / (PI * d * d / 4.);
    let mut zeta = 0.;
    let mut n = 0;
    while let Some(z) = w.optional(&format!("{b}/z{n:02}/zeta"), "1")? {
        zeta += z * w.get(&format!("{b}/z{n:02}/anzahl"), "1")?;
        n += 1;
    }
    let mut einzel = 0.;
    if n == 0 {
        out.warnung(format!("{was} · ohne Einzelwiderstände gerechnet."));
    } else {
        let rho = pflicht(w, "wasser/dichte", "kg/m³", "Dichte des Wassers")?;
        let staudruck = rho * v * v / 2.;
        einzel = zeta * staudruck;
        out.zwischenwert("staudruck", staudruck, "Pa");
    }
    let mut geraete = 0.;
    let mut n = 0;
    while let Some(m) = w.optional(&format!("{b}/g{n:02}/menge_je_stunde"), "m³")? {
        if q > m * (1. + 1e-9) {
            return Err(format!(
                "{was} · Durchfluss {:.1} l/h über dem belegten Bereich eines Geräts bis {:.1} l/h.",
                q * 1000.,
                m * 1000.
            ));
        }
        geraete += w.get(&format!("{b}/g{n:02}/druckverlust"), "Pa")?;
        n += 1;
    }
    out.wert("reibung", reibung)
        .wert("einzel", einzel)
        .wert("geraete", geraete)
        .wert("verlust", reibung + einzel + geraete)
        .zwischenwert("druckverlust_je_meter", je_meter, "Pa")
        .zwischenwert("weg_je_sekunde", v, "m")
        .zwischenwert("summe_zeta", zeta, "1");
    Ok(out)
}

pub(super) fn entnahme(w: &Werte) -> R<Ausgabe> {
    let b = basis(w, "/hoehe_entnahme")?;
    let was = titel(&b);
    let druck = pflicht(w, "versorgung/druck", "Pa", "Versorgungsdruck")?;
    let rho = pflicht(w, "wasser/dichte", "kg/m³", "Dichte des Wassers")?;
    let mindest = pflicht(
        w,
        &format!("{b}/mindestdruck"),
        "Pa",
        &format!("{was} · Mindestfließdruck"),
    )?;
    let hoehe = w.get(&format!("{b}/hoehe_entnahme"), "m")? - w.get("versorgung/hoehe", "m")?;
    let mut verlust = 0.;
    for k in w.schluessel().filter(|k| k.ends_with(".verlust")) {
        verlust += w.get(k, "Pa")?;
    }
    let hoehendruck = rho * G * hoehe;
    let fliessdruck = druck - hoehendruck - verlust;
    let reserve = fliessdruck - mindest;
    let mut out = Ausgabe::default();
    out.wert("verlust", verlust)
        .wert("hoehendruck", hoehendruck)
        .wert("fliessdruck", fliessdruck)
        .wert("reserve", reserve)
        .zwischenwert("hoehe_ueber_uebergabe", hoehe, "m")
        .zwischenwert("hoehendruck_je_meter", rho * G, "Pa");
    if fliessdruck < 0. {
        out.warnung(format!(
            "{was} · Fließdruck rechnerisch unter 0. Der angesetzte Durchfluss stellt sich nicht ein."
        ));
    } else if reserve < 0. {
        out.warnung(format!(
            "{was} · eingegebener Mindestfließdruck rechnerisch unterschritten."
        ));
    }
    Ok(out)
}

pub(super) fn vergleich(w: &Werte) -> R<Ausgabe> {
    let mut reihe = Vec::new();
    for k in w.schluessel() {
        let id = k
            .strip_prefix("entnahme_")
            .and_then(|k| k.strip_suffix(".reserve"))
            .and_then(|k| k.parse::<u32>().ok())
            .ok_or_else(|| format!("Bezug {k} ist keine Entnahmestelle."))?;
        reihe.push((w.get(k, "Pa")?, id));
    }
    reihe.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let &(reserve, id) = reihe.first().ok_or("Keine Entnahmestelle.")?;
    let mut out = Ausgabe::default();
    out.wert("reserve", reserve).wert("entnahme", f64::from(id));
    for (v, id) in &reihe {
        out.zwischenwert(&format!("reserve_{id}"), *v, "Pa");
    }
    let mut gleich: Vec<u32> = reihe
        .iter()
        .filter(|(v, _)| *v - reserve <= GLEICHSTAND)
        .map(|(_, id)| *id)
        .collect();
    gleich.sort_unstable();
    if gleich.len() > 1 {
        let gleich: Vec<String> = gleich.iter().map(|id| id.to_string()).collect();
        out.warnung(format!(
            "Entnahmestellen {} sind gleich ungünstig.",
            gleich.join(", ")
        ));
    }
    Ok(out)
}
