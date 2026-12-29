//! Heizlast als Verbraucher des gemeinsamen Rechenstands (RECH-01).
//!
//! | Schritt | Inhalt |
//! |---|---|
//! | `huelle_<raum>` | Φ = Σ A · U · (θ Raum − θ Gegenseite) |
//! | `luft_<raum>` | Φ = Σ V̇ · ρc · (θ Raum − θ zuströmende Luft) |
//! | `raum_<raum>` | Summe beider Wärmeströme |
//!
//! Die Schritte für Heizflächen stehen in `heizflaeche` (HEI-02).
//!
//! Wärmeströme stehen in W. Aus dem Raum hinaus ist positiv. Verlust und
//! Gewinn werden getrennt geführt, damit ein wärmerer Nachbarraum keinen
//! Verlust verdeckt. Welche Eingaben ein Schritt liest, legt `aufbau` fest.
use super::heizflaeche::{deckung, fussboden, heizkoerper, DECKUNG, FUSSBODEN, HEIZKOERPER};
use super::*;
use crate::rechnung::{Ausgabe, Verfahren, Werte};
use std::collections::BTreeSet;

pub(super) const HUELLE: (&str, u32) = ("Wärmestrom durch die Raumhülle", 1);
pub(super) const LUFTWECHSEL: (&str, u32) = ("Wärmestrom durch Luftwechsel", 1);
pub(super) const LUFTMENGEN: (&str, u32) = ("Wärmestrom durch belegte Luftmengen", 1);
pub(super) const RAUM: (&str, u32) = ("Wärmebilanz des Raums", 1);

pub(super) const VERFAHREN: &[Verfahren] = &[
    Verfahren {
        name: HUELLE.0,
        version: HUELLE.1,
        rechne: huelle,
    },
    Verfahren {
        name: LUFTWECHSEL.0,
        version: LUFTWECHSEL.1,
        rechne: luftwechsel,
    },
    Verfahren {
        name: LUFTMENGEN.0,
        version: LUFTMENGEN.1,
        rechne: luftmengen,
    },
    Verfahren {
        name: RAUM.0,
        version: RAUM.1,
        rechne: raum,
    },
    Verfahren {
        name: HEIZKOERPER.0,
        version: HEIZKOERPER.1,
        rechne: heizkoerper,
    },
    Verfahren {
        name: FUSSBODEN.0,
        version: FUSSBODEN.1,
        rechne: fussboden,
    },
    Verfahren {
        name: DECKUNG.0,
        version: DECKUNG.1,
        rechne: deckung,
    },
];

/// Unter dieser Differenz gelten zwei Temperaturen als gleich. Sie gleicht nur
/// Zahlenrauschen aus.
pub(super) const GLEICH: f64 = 1e-9;
/// Halbe letzte angezeigte Stelle einer Luftmenge in m³/h, wie in LUE-03.
pub(super) const LUFT_GENAU: f64 = 0.005;

/// Wärmeströme in W, getrennt nach Richtung.
#[derive(Default)]
struct Summe {
    verlust: f64,
    gewinn: f64,
}
impl Summe {
    fn dazu(&mut self, phi: f64) {
        if phi > 0. {
            self.verlust += phi;
        } else {
            self.gewinn -= phi;
        }
    }
    fn schreiben(&self, out: &mut Ausgabe) {
        out.wert("verlust", self.verlust)
            .wert("gewinn", self.gewinn)
            .wert("summe", self.verlust - self.gewinn);
    }
}

/// Eingabe, deren Schlüssel auf `ende` endet. Vor dem Ende steht der Raum.
pub(super) fn eigen(w: &Werte, ende: &str, einheit: &str) -> R<Option<f64>> {
    let key = w
        .schluessel()
        .find(|k| k.split_once('/').is_some_and(|(_, rest)| rest == ende))
        .map(str::to_owned);
    key.map_or(Ok(None), |k| w.get(&k, einheit).map(Some))
}
pub(super) fn noetig(w: &Werte, ende: &str, einheit: &str, name: &str) -> R<f64> {
    eigen(w, ende, einheit)?.ok_or_else(|| format!("{name} fehlt."))
}
fn geschlossen(w: &Werte) -> R<()> {
    if noetig(w, "geschlossen", "1", "Prüfung der Raumhülle")? == 1. {
        Ok(())
    } else {
        Err("Raumhülle ist nicht eindeutig.".into())
    }
}
/// Namen zwischen `/<gruppe>/` und dem nächsten Schrägstrich mit dem Teil des
/// Schlüssels davor.
fn glieder(w: &Werte, gruppe: &str) -> BTreeSet<(String, String)> {
    let trenner = format!("/{gruppe}/");
    w.schluessel()
        .filter_map(|k| {
            let (raum, rest) = k.split_once(trenner.as_str())?;
            let (name, _) = rest.split_once('/')?;
            Some((format!("{raum}{trenner}{name}"), name.to_owned()))
        })
        .collect()
}

/// U-Wert als Eingabe oder aus den Schichten einer Innenwand mit gleichem
/// Übergangswiderstand auf beiden Seiten.
fn uwert(w: &Werte, teil: &str) -> R<Option<f64>> {
    if let Some(u) = w.optional(&format!("{teil}/u"), "W/(m²K)")? {
        return Ok(Some(u));
    }
    let schichten = w.optional(&format!("{teil}/schichten"), "m²K/W")?;
    let uebergang = w.optional("projekt/uebergang", "m²K/W")?;
    Ok(match (schichten, uebergang) {
        (Some(r), Some(rs)) if r + 2. * rs > 0. => Some(1. / (r + 2. * rs)),
        _ => None,
    })
}

fn huelle(w: &Werte) -> R<Ausgabe> {
    geschlossen(w)?;
    let innen = noetig(w, "temperatur", "°C", "Raumtemperatur")?;
    let mut out = Ausgabe::default();
    let mut summe = Summe::default();
    let mut offen = Vec::new();
    for (teil, name) in glieder(w, "teil") {
        let flaeche = w.get(&format!("{teil}/flaeche"), "m²")?;
        let Some(gegen) = w.optional(&format!("{teil}/gegen"), "°C")? else {
            offen.push(format!("{name} ohne Temperatur der Gegenseite"));
            continue;
        };
        let dt = innen - gegen;
        out.zwischenwert(&format!("dt_{name}"), dt, "K");
        // Ohne Temperaturdifferenz fließt keine Wärme, egal wie gut das
        // Bauteil dämmt. Ein U-Wert ist dafür nicht nötig.
        if dt.abs() < GLEICH {
            out.zwischenwert(&format!("phi_{name}"), 0., "W");
            continue;
        }
        let Some(u) = uwert(w, &teil)? else {
            offen.push(format!("{name} ohne U-Wert"));
            continue;
        };
        let leitwert = flaeche * u;
        let phi = leitwert * dt;
        summe.dazu(phi);
        out.zwischenwert(&format!("u_{name}"), u, "W/(m²K)")
            .zwischenwert(&format!("h_{name}"), leitwert, "W/K")
            .zwischenwert(&format!("phi_{name}"), phi, "W");
    }
    if !offen.is_empty() {
        return Err(format!("Eingaben offen · {}.", offen.join(", ")));
    }
    summe.schreiben(&mut out);
    Ok(out)
}

/// Außenluft als Vielfaches des Raumvolumens in m³/h.
fn aussenluft(w: &Werte) -> R<Option<f64>> {
    let Some(n) = eigen(w, "luftwechsel", "1/h")? else {
        return Ok(None);
    };
    geschlossen(w)?;
    Ok(Some(n * noetig(w, "volumen", "m³", "Raumvolumen")?))
}

fn luftwechsel(w: &Werte) -> R<Ausgabe> {
    let innen = noetig(w, "temperatur", "°C", "Raumtemperatur")?;
    let strom = aussenluft(w)?.ok_or("Luftwechsel fehlt.")?;
    let aussen = w.get("projekt/aussen", "°C")?;
    let rc = w.get("projekt/luftwaerme", "Wh/(m³·K)")?;
    let dt = innen - aussen;
    let phi = strom * rc * dt;
    let mut out = Ausgabe::default();
    let mut summe = Summe::default();
    summe.dazu(phi);
    summe.schreiben(&mut out);
    out.wert("strom", strom)
        .zwischenwert("strom_aussenluft", strom, "m³/h")
        .zwischenwert("dt_aussenluft", dt, "K")
        .zwischenwert("phi_aussenluft", phi, "W");
    Ok(out)
}

/// Nur zuströmende Luft ändert die Wärmebilanz. Abströmende Luft verlässt den
/// Raum mit Raumtemperatur.
fn luftmengen(w: &Werte) -> R<Ausgabe> {
    let innen = noetig(w, "temperatur", "°C", "Raumtemperatur")?;
    let rc = w.get("projekt/luftwaerme", "Wh/(m³·K)")?;
    let zu = noetig(w, "zu", "m³/h", "Zuluft")?;
    let ab = noetig(w, "ab", "m³/h", "Abluft")?;
    // Name, Menge in m³/h und Temperatur der zuströmenden Luft.
    let mut stroeme: Vec<(String, f64, f64)> = Vec::new();
    if zu > 0. {
        let t = noetig(w, "zulufttemperatur", "°C", "Zulufttemperatur")?;
        stroeme.push(("zuluft".into(), zu, t));
    }
    let mut undicht = 0.;
    if let Some(v) = aussenluft(w)? {
        undicht = v;
        stroeme.push(("aussenluft".into(), v, w.get("projekt/aussen", "°C")?));
    }
    let mut out = Ausgabe::default();
    let (mut ein, mut aus) = (0., 0.);
    let mut unbelegt = false;
    for (weg, name) in glieder(w, "weg") {
        let gegen = w.optional(&format!("{weg}/gegen"), "°C")?;
        if let Some(v) = w.optional(&format!("{weg}/aus"), "m³/h")? {
            aus += v;
        } else if let Some(v) = w.optional(&format!("{weg}/ein"), "m³/h")? {
            ein += v;
            if v > 0. {
                let t = gegen.ok_or_else(|| format!("{name} ohne Temperatur der Luft."))?;
                stroeme.push((name, v, t));
            }
        } else {
            // Ohne belegte Menge zählt der Weg nur, wenn er sicher nichts
            // beiträgt, also bei gleicher Temperatur auf beiden Seiten.
            if gegen.is_none_or(|t| (innen - t).abs() >= GLEICH) {
                return Err(format!("{name} ohne belegte Menge."));
            }
            unbelegt = true;
        }
    }
    if !unbelegt {
        let fehlt = ab + aus - zu - ein - undicht;
        if fehlt > LUFT_GENAU {
            return Err(format!(
                "Es strömen {} m³/h mehr ab als zu. Die Herkunft dieser Luft ist offen.",
                zahl(fehlt, 1)
            ));
        }
    }
    let mut summe = Summe::default();
    let mut strom = 0.;
    for (name, v, t) in stroeme {
        let phi = v * rc * (innen - t);
        summe.dazu(phi);
        strom += v;
        out.zwischenwert(&format!("strom_{name}"), v, "m³/h")
            .zwischenwert(&format!("dt_{name}"), innen - t, "K")
            .zwischenwert(&format!("phi_{name}"), phi, "W");
    }
    summe.schreiben(&mut out);
    out.wert("strom", strom);
    Ok(out)
}

fn raum(w: &Werte) -> R<Ausgabe> {
    let mut werte = BTreeMap::new();
    for k in w.schluessel() {
        let Some((schritt, name)) = k.rsplit_once('.') else {
            return Err(format!("Eingabe {k} ist unbekannt."));
        };
        let teil = if schritt.starts_with("huelle_") {
            "huelle"
        } else {
            "luft"
        };
        werte.insert((teil, name.to_owned()), w.get(k, "W")?);
    }
    let get = |teil: &'static str, name: &str| {
        werte
            .get(&(teil, name.to_owned()))
            .copied()
            .ok_or_else(|| format!("{teil}.{name} fehlt."))
    };
    let (hv, hg) = (get("huelle", "verlust")?, get("huelle", "gewinn")?);
    let (lv, lg) = (get("luft", "verlust")?, get("luft", "gewinn")?);
    let summe = (hv - hg) + (lv - lg);
    let mut out = Ausgabe::default();
    out.wert("huelle", hv - hg)
        .wert("luft", lv - lg)
        .wert("summe", summe)
        .wert("ohne_gewinne", hv + lv)
        .zwischenwert("gewinn", hg + lg, "W");
    if hg + lg > 0.05 {
        out.warnung(format!(
            "Wärmere Gegenseiten liefern {} W. Fallen sie weg, beträgt der Bedarf {} W.",
            watt(hg + lg),
            watt(hv + lv)
        ));
    }
    Ok(out)
}
