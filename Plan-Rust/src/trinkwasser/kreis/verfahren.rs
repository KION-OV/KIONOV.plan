//! Rechenverfahren der Zirkulation. Sie lesen nur ihre Eingaben.
use super::super::bericht::zahl;
use super::super::block::{pflicht, vor};
use super::super::schritte::gefaelle;
use super::R;
use crate::rechnung::{Ausgabe, Werte};
use std::f64::consts::PI;

/// Nummer der Strecke, zu der ein Schritt gehört.
fn nummer(w: &Werte) -> R<String> {
    w.schluessel()
        .find_map(|k| k.strip_prefix("strecke/")?.strip_suffix("/laenge"))
        .map(String::from)
        .ok_or_else(|| "Strecke fehlt.".to_string())
}
/// Einziger Bezug mit diesem Anfang und Ende, etwa `vorlauf_7.temperatur`.
fn bezug(w: &Werte, anfang: &str, ende: &str) -> Option<String> {
    w.schluessel()
        .find(|k| k.starts_with(anfang) && k.ends_with(ende))
        .map(String::from)
}
/// Wärmekapazität des Wassers in J/(m³·K).
fn kapazitaet(w: &Werte) -> R<f64> {
    let dichte = pflicht(w, "wasser/dichte", "kg/m³", "Dichte des Wassers")?;
    let waerme = pflicht(
        w,
        "wasser/waerme",
        "kJ/(kg·K)",
        "Spezifische Wärmekapazität",
    )?;
    Ok(dichte * waerme * 1000.)
}
fn heiss(w: &Werte) -> R<f64> {
    pflicht(w, "wasser/heiss", "°C", "Temperatur am Erwärmer")
}
fn umgebung(w: &Werte, nr: &str) -> R<f64> {
    let was = format!("Strecke {nr} · Umgebungstemperatur");
    pflicht(w, &format!("kreis/{nr}/umgebung"), "°C", &was)
}
/// Länge und Wärmedurchgang des Vorlaufs.
fn vorleitung(w: &Werte, nr: &str) -> R<(f64, f64)> {
    let laenge = w.get(&format!("strecke/{nr}/laenge"), "m")?;
    let was = format!("Strecke {nr} · Wärmedurchgang des Vorlaufs");
    let u = pflicht(w, &format!("kreis/{nr}/u_vor"), "W/(m·K)", &was)?;
    Ok((laenge, u))
}
/// Länge und Wärmedurchgang des Rücklaufs. Ohne eigene Länge liegt er neben
/// dem Vorlauf.
fn rueckleitung(w: &Werte, nr: &str) -> R<(f64, f64)> {
    let laenge = w.get(&format!("strecke/{nr}/laenge"), "m")?;
    let laenge = w
        .optional(&format!("kreis/{nr}/laenge_rueck"), "m")?
        .unwrap_or(laenge);
    let was = format!("Strecke {nr} · Wärmedurchgang des Rücklaufs");
    let u = pflicht(w, &format!("kreis/{nr}/u_rueck"), "W/(m·K)", &was)?;
    Ok((laenge, u))
}

/// Wärmeverlust für die Auslegung. Vor- und Rücklauf sind mit der Temperatur
/// am Erwärmer angesetzt. Der wirkliche Verlust liegt darunter, der
/// Temperaturabfall bleibt damit sicher im zulässigen Rahmen.
pub(super) fn last(w: &Werte) -> R<Ausgabe> {
    let nr = nummer(w)?;
    let (lv, uv) = vorleitung(w, &nr)?;
    let (lr, ur) = rueckleitung(w, &nr)?;
    let ueber = heiss(w)? - umgebung(w, &nr)?;
    if ueber <= 0. {
        return Err(format!(
            "Strecke {nr} · Die Umgebung ist nicht kälter als das Warmwasser."
        ));
    }
    let eigen = (uv * lv + ur * lr) * ueber;
    let mut nachgelagert = eigen;
    for k in w.schluessel().filter(|k| k.ends_with(".nachgelagert")) {
        nachgelagert += w.get(k, "W")?;
    }
    let mut out = Ausgabe::default();
    out.wert("last", eigen)
        .wert("nachgelagert", nachgelagert)
        .zwischenwert("vorlauf", uv * lv * ueber, "W")
        .zwischenwert("ruecklauf", ur * lr * ueber, "W")
        .zwischenwert("temperatur_ueber_umgebung", ueber, "K");
    Ok(out)
}

pub(super) fn umlauf(w: &Werte) -> R<Ausgabe> {
    let was = "Zulässiger Temperaturabfall";
    let abfall = pflicht(w, "kreis/abfall", "K", was)?;
    let c = kapazitaet(w)?;
    let mut last = 0.;
    for k in w.schluessel().filter(|k| k.ends_with(".nachgelagert")) {
        last += w.get(k, "W")?;
    }
    let mut out = Ausgabe::default();
    out.wert("last", last)
        .wert("volumenstrom", last / (c * abfall) * 3600.);
    Ok(out)
}

/// Aufteilung am Abzweig nach den Verlusten, die dahinter liegen. So kühlt
/// jeder Strang höchstens um den zulässigen Temperaturabfall ab.
pub(super) fn strom(w: &Werte) -> R<Ausgabe> {
    let nr = nummer(w)?;
    let oben = bezug(w, "", ".volumenstrom").ok_or("Volumenstrom fehlt.")?;
    let gesamt = w.get(&oben, "m³/h")?;
    let eigen = w.get(&format!("last_{nr}.nachgelagert"), "W")?;
    let mut summe = 0.;
    for k in w.schluessel().filter(|k| k.ends_with(".nachgelagert")) {
        summe += w.get(k, "W")?;
    }
    if summe <= 0. {
        return Err(format!("Strecke {nr} ohne Wärmeverlust."));
    }
    let mut out = Ausgabe::default();
    out.wert("volumenstrom", gesamt * eigen / summe)
        .zwischenwert("anteil", eigen / summe, "1");
    Ok(out)
}

/// Temperatur am Ende einer Leitung mit gleichbleibender Umgebung.
fn abkuehlung(anfang: f64, umgebung: f64, u: f64, laenge: f64, waermestrom: f64) -> f64 {
    umgebung + (anfang - umgebung) * (-u * laenge / waermestrom).exp()
}
/// Wärmekapazitätsstrom der Strecke in W/K.
fn waermestrom(w: &Werte, nr: &str) -> R<f64> {
    let q = w.get(&format!("strom_{nr}.volumenstrom"), "m³/h")?;
    if q <= 0. {
        return Err(format!("Strecke {nr} ohne Umlauf."));
    }
    Ok(kapazitaet(w)? * q / 3600.)
}

pub(super) fn vorlauf(w: &Werte) -> R<Ausgabe> {
    let nr = nummer(w)?;
    let anfang = match bezug(w, "vorlauf_", ".temperatur") {
        Some(k) => w.get(&k, "°C")?,
        None => heiss(w)?,
    };
    let (laenge, u) = vorleitung(w, &nr)?;
    let m = waermestrom(w, &nr)?;
    let ende = abkuehlung(anfang, umgebung(w, &nr)?, u, laenge, m);
    let mut out = Ausgabe::default();
    out.wert("temperatur", ende)
        .wert("waerme", m * (anfang - ende))
        .zwischenwert("temperatur_am_anfang", anfang, "°C");
    Ok(out)
}

pub(super) fn ruecklauf(w: &Werte) -> R<Ausgabe> {
    let nr = nummer(w)?;
    // Am Strangende kommt der eigene Vorlauf zurück, sonst mischen sich die
    // Rückläufe der weiterführenden Strecken.
    let (mut menge, mut summe) = (0., 0.);
    for k in w.schluessel().filter(|k| k.starts_with("ruecklauf_")) {
        let s = k
            .trim_start_matches("ruecklauf_")
            .trim_end_matches(".temperatur");
        let q = w.get(&format!("strom_{s}.volumenstrom"), "m³/h")?;
        menge += q;
        summe += q * w.get(k, "°C")?;
    }
    let anfang = if menge > 0. {
        summe / menge
    } else {
        w.get(&format!("vorlauf_{nr}.temperatur"), "°C")?
    };
    let (laenge, u) = rueckleitung(w, &nr)?;
    let m = waermestrom(w, &nr)?;
    let ende = abkuehlung(anfang, umgebung(w, &nr)?, u, laenge, m);
    let mut out = Ausgabe::default();
    out.wert("temperatur", ende)
        .wert("waerme", m * (anfang - ende))
        .zwischenwert("temperatur_am_anfang", anfang, "°C");
    Ok(out)
}

/// Rücklauf am Erwärmer. Die Leistung aus Umlauf und Temperaturabfall muss
/// der Summe aller Leitungsverluste entsprechen.
pub(super) fn bilanz(w: &Werte) -> R<Ausgabe> {
    let heiss = heiss(w)?;
    let c = kapazitaet(w)?;
    let (mut menge, mut summe) = (0., 0.);
    let mut verluste = 0.;
    let mut kleinste = f64::INFINITY;
    for k in w.schluessel() {
        if k.ends_with(".waerme") {
            verluste += w.get(k, "W")?;
        } else if k.starts_with("ruecklauf_") {
            let t = w.get(k, "°C")?;
            kleinste = kleinste.min(t);
            // Nur Strecken am Erwärmer bringen ihren Volumenstrom mit.
            let s = k
                .trim_start_matches("ruecklauf_")
                .trim_end_matches(".temperatur");
            if let Some(q) = w.optional(&format!("strom_{s}.volumenstrom"), "m³/h")? {
                menge += q;
                summe += q * t;
            }
        }
    }
    if menge <= 0. {
        return Err("Umlauf am Erwärmer fehlt.".into());
    }
    let ruecklauf = summe / menge;
    let mut out = Ausgabe::default();
    out.wert("ruecklauftemperatur", ruecklauf)
        .wert("verlustleistung", c * menge / 3600. * (heiss - ruecklauf))
        .wert("kleinste_temperatur", kleinste)
        .zwischenwert("summe_der_leitungsverluste", verluste, "W")
        .zwischenwert("temperaturabfall", heiss - ruecklauf, "K");
    match w.optional("kreis/mindest", "°C")? {
        Some(m) if kleinste < m - 1e-9 => {
            out.warnung(format!(
                "Zirkulation · kleinste Rücklauftemperatur {} °C liegt unter den eingetragenen {} °C. Dämmung verbessern oder Temperaturabfall verkleinern.",
                zahl(kleinste, 2),
                zahl(m, 2)
            ));
        }
        Some(_) => {}
        None => {
            out.warnung("Zirkulation · Mindesttemperatur im Rücklauf ist nicht eingetragen.");
        }
    }
    Ok(out)
}

/// Reibung und Einzelwiderstände eines Rohrs. `b` ist `vorrohr/7` oder
/// `rueckrohr/7`.
fn rohr(w: &Werte, b: &str, was: &str, laenge: f64, q: f64) -> R<f64> {
    let innen = pflicht(w, &format!("{b}/innen"), "mm", &format!("{was} · Rohr"))? * 0.001;
    let mut punkte = Vec::new();
    while let Some(m) = w.optional(&format!("{b}/p{:02}/durchfluss", punkte.len()), "m³/h")? {
        let r = w.get(&format!("{b}/p{:02}/druckgefaelle", punkte.len()), "Pa/m")?;
        punkte.push((m, r));
    }
    let je_meter = gefaelle(&punkte, q).map_err(|e| format!("{was} · {e}"))?;
    let zeta = w.optional(&format!("{b}/zeta"), "1")?.unwrap_or(0.);
    let v = q / 3600. / (PI * innen * innen / 4.);
    let dichte = pflicht(w, "wasser/dichte", "kg/m³", "Dichte des Wassers")?;
    let geraete = w.optional(&format!("{b}/geraete"), "Pa")?.unwrap_or(0.);
    Ok(je_meter * laenge + zeta * dichte * v * v / 2. + geraete)
}

pub(super) fn druck(w: &Werte) -> R<Ausgabe> {
    let nr = nummer(w)?;
    let q = w.get(&format!("strom_{nr}.volumenstrom"), "m³/h")?;
    let laenge = w.get(&format!("strecke/{nr}/laenge"), "m")?;
    let rueck = w
        .optional(&format!("kreis/{nr}/laenge_rueck"), "m")?
        .unwrap_or(laenge);
    let was = format!("Strecke {nr} · Vorlauf");
    let vor = rohr(w, &format!("vorrohr/{nr}"), &was, laenge, q)?;
    let was = format!("Strecke {nr} · Rücklauf");
    let zurueck = rohr(w, &format!("rueckrohr/{nr}"), &was, rueck, q)?;
    let mut out = Ausgabe::default();
    out.wert("verlust", vor + zurueck)
        .zwischenwert("vorlauf", vor, "Pa")
        .zwischenwert("ruecklauf", zurueck, "Pa");
    Ok(out)
}

/// Druckverlust eines Strangs vom Erwärmer bis zum Ende und zurück.
pub(super) fn strang(w: &Werte) -> R<Ausgabe> {
    let mut summe = 0.;
    for k in w.schluessel() {
        summe += w.get(k, "Pa")?;
    }
    let mut out = Ausgabe::default();
    out.wert("verlust", summe);
    Ok(out)
}

/// Förderdruck für den ungünstigsten Strang. Die übrigen Stränge brauchen den
/// Unterschied als Drosselung am Regulierventil.
pub(super) fn pumpe(w: &Werte) -> R<Ausgabe> {
    let mut straenge = Vec::new();
    for b in vor(w, ".verlust") {
        let v = w.get(&format!("{b}.verlust"), "Pa")?;
        straenge.push((b.trim_start_matches("strang_").to_string(), v));
    }
    let groesster = straenge.iter().map(|s| s.1).fold(0., f64::max);
    let geraete = w.optional("kreis/geraete", "Pa")?;
    let foerderdruck = groesster + geraete.unwrap_or(0.);
    let mut out = Ausgabe::default();
    out.wert("foerderdruck", foerderdruck)
        .wert("ungleichgewicht", {
            let kleinster = straenge.iter().map(|s| s.1).fold(f64::INFINITY, f64::min);
            groesster - kleinster.min(groesster)
        });
    for (punkt, v) in &straenge {
        out.zwischenwert(&format!("drosselung_{punkt}"), groesster - v, "Pa");
    }
    if geraete.is_none() {
        out.warnung(
            "Zirkulation · Druckverlust von Erwärmer, Rückflussverhinderer und Ventilen ist nicht angesetzt.",
        );
    }
    if let Some(p) = w.optional("kreis/pumpe", "Pa")? {
        if p < foerderdruck * (1. - 1e-9) {
            out.warnung(format!(
                "Zirkulation · eingetragener Förderdruck {} kPa liegt unter den nötigen {} kPa.",
                zahl(p / 1000., 2),
                zahl(foerderdruck / 1000., 2)
            ));
        }
    }
    Ok(out)
}
