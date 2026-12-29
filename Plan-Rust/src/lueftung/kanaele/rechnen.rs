//! Kanäle als Verbraucher des gemeinsamen Rechenstands (RECH-01).
//!
//! | Schritt | Inhalt |
//! |---|---|
//! | `querschnitt_<s>` | Fläche aus Innenmaßen, freier Querschnitt, hydraulischer Durchmesser |
//! | `auslass_<raum>` | Raumluftmenge auf die Auslässe des Raums verteilen |
//! | `luft_<s>` | Summe der Auslässe hinter der Teilstrecke |
//! | `geschwindigkeit_<s>` | v = Luftmenge / freier Querschnitt |
//! | `reibungszahl_<s>` | λ aus der Rauheit, siehe `verlust` |
//! | `druck_<s>` | Reibung R · l oder λ · l / dh · ρ/2 · v², dazu Σ n · ζ · ρ/2 · v² |
//! | `weg_<p>` | Summe der Teilstrecken vom Gerät bis zum Auslass, dazu Bauteil und offenes Drosselorgan am Auslass |
//! | `unguenstig` | Größter Druckverlust eines Wegs, siehe `verlust` |
//! | `anforderung`, `betriebspunkt`, `ventilator` | Vergleich mit dem Gerät, siehe `geraet` |
//! | `bauteil_<p>`, `drossel_<p>`, `abgleich_<p>` | Abgleich der Auslässe, siehe `abgleich` |
//! | `schall…` | Schall im Luftnetz je Oktave, siehe `schall::rechnen` |
//!
//! Kein Schritt setzt einen fehlenden Wert ein. Eine Eingabe der Art Annahme
//! hat keine Quelle und sperrt das Ergebnis.
use super::*;
use crate::rechnung::{Art, Ausgabe, Verfahren, Werte};
use std::f64::consts::PI;

pub(super) const LUFT: &str = "m³/h";
pub(super) const QUERSCHNITT: (&str, u32) = ("Freier Kanalquerschnitt", 1);
pub(super) const AUSLASS: (&str, u32) = ("Raumluftmenge auf Auslässe", 1);
pub(super) const MENGE: (&str, u32) = ("Luftmenge der Teilstrecke", 1);
pub(super) const GESCHWINDIGKEIT: (&str, u32) = ("Mittlere Geschwindigkeit", 1);
pub(super) const DRUCK: (&str, u32) = ("Druckverlust der Teilstrecke", 1);
pub(super) const WEG: (&str, u32) = ("Druckverlust bis zum Auslass", 1);

pub(super) const VERFAHREN: &[Verfahren] = &[
    Verfahren {
        name: QUERSCHNITT.0,
        version: QUERSCHNITT.1,
        rechne: querschnitt,
    },
    Verfahren {
        name: AUSLASS.0,
        version: AUSLASS.1,
        rechne: auslass,
    },
    Verfahren {
        name: MENGE.0,
        version: MENGE.1,
        rechne: menge,
    },
    Verfahren {
        name: GESCHWINDIGKEIT.0,
        version: GESCHWINDIGKEIT.1,
        rechne: geschwindigkeit,
    },
    Verfahren {
        name: DRUCK.0,
        version: DRUCK.1,
        rechne: druck,
    },
    Verfahren {
        name: WEG.0,
        version: WEG.1,
        rechne: weg,
    },
    // LUE-05
    Verfahren {
        name: verlust::REIBUNGSZAHL.0,
        version: verlust::REIBUNGSZAHL.1,
        rechne: verlust::reibungszahl,
    },
    Verfahren {
        name: verlust::UNGUENSTIG.0,
        version: verlust::UNGUENSTIG.1,
        rechne: verlust::unguenstig,
    },
    // LUE-06
    Verfahren {
        name: geraet::ANFORDERUNG.0,
        version: geraet::ANFORDERUNG.1,
        rechne: geraet::anforderung,
    },
    Verfahren {
        name: geraet::BETRIEBSPUNKT.0,
        version: geraet::BETRIEBSPUNKT.1,
        rechne: geraet::betriebspunkt,
    },
    Verfahren {
        name: geraet::VENTILATOR.0,
        version: geraet::VENTILATOR.1,
        rechne: geraet::ventilator,
    },
    // LUE-07
    Verfahren {
        name: abgleich::BAUTEIL.0,
        version: abgleich::BAUTEIL.1,
        rechne: abgleich::bauteil,
    },
    Verfahren {
        name: abgleich::DROSSEL.0,
        version: abgleich::DROSSEL.1,
        rechne: abgleich::drossel,
    },
    Verfahren {
        name: abgleich::ABGLEICH.0,
        version: abgleich::ABGLEICH.1,
        rechne: abgleich::abgleich,
    },
    // LUE-08
    schall::rechnen::VERFAHREN[0],
    schall::rechnen::VERFAHREN[1],
    schall::rechnen::VERFAHREN[2],
    schall::rechnen::VERFAHREN[3],
    schall::rechnen::VERFAHREN[4],
    schall::rechnen::VERFAHREN[5],
    schall::rechnen::VERFAHREN[6],
    schall::rechnen::VERFAHREN[7],
    schall::rechnen::VERFAHREN[8],
    schall::rechnen::VERFAHREN[9],
];

/// Eingabepfad der Teilstrecke, etwa `strecke/s7`.
pub(super) fn strecke(w: &Werte) -> R<String> {
    let s = w
        .schluessel()
        .find_map(|k| k.strip_suffix("/passt"))
        .ok_or("Teilstrecke fehlt.")?
        .to_string();
    if w.get(&format!("{s}/passt"), "1")? != 1. {
        return Err(
            "Die Strecke wurde im Leitungsnetz ersetzt. Angaben prüfen und neu erfassen.".into(),
        );
    }
    Ok(s)
}
/// Fehlende Werte und Werte ohne Quelle sammeln sich in `offen`.
pub(super) fn angabe(
    w: &Werte,
    key: &str,
    einheit: &str,
    was: &str,
    offen: &mut Vec<String>,
) -> R<f64> {
    let Some(v) = w.optional(key, einheit)? else {
        offen.push(was.into());
        return Ok(0.);
    };
    if w.0.get(key).is_some_and(|e| e.art == Art::Annahme) {
        offen.push(format!("Quelle zu {was}"));
    }
    Ok(v)
}
pub(super) fn vollstaendig(offen: &[String]) -> R<()> {
    if offen.is_empty() {
        Ok(())
    } else {
        Err(format!("Offen: {}.", offen.join(", ")))
    }
}

fn querschnitt(w: &Werte) -> R<Ausgabe> {
    let s = strecke(w)?;
    let mut offen = Vec::new();
    // Fläche in m², Umfang in m.
    let (flaeche, umfang) = if w.optional(&format!("{s}/d"), "mm")?.is_some() {
        let d = angabe(w, &format!("{s}/d"), "mm", "Innenmaß", &mut offen)? / 1000.;
        (PI * d * d / 4., PI * d)
    } else {
        let b = angabe(w, &format!("{s}/b"), "mm", "Innenmaß", &mut offen)? / 1000.;
        let h = w.optional(&format!("{s}/h"), "mm")?.unwrap_or(0.) / 1000.;
        (b * h, 2. * (b + h))
    };
    vollstaendig(&offen)?;
    let frei = w.optional(&format!("{s}/frei"), "m²")?.unwrap_or(flaeche);
    if frei <= 0. || umfang <= 0. {
        return Err("Freier Querschnitt muss größer als null sein.".into());
    }
    let mut out = Ausgabe::default();
    out.wert("flaeche", flaeche)
        .wert("frei", frei)
        .wert("durchmesser", 4. * flaeche / umfang)
        .zwischenwert("umfang", umfang, "m");
    Ok(out)
}

/// Höchstens ein Auslass darf ohne eigene Menge sein. Er erhält den Rest.
fn auslass(w: &Werte) -> R<Ausgabe> {
    let ids: Vec<String> = w
        .schluessel()
        .filter_map(|k| k.strip_prefix("auslass/")?.strip_suffix("/raum"))
        .map(String::from)
        .collect();
    for id in &ids {
        if w.get(&format!("auslass/{id}/raum"), "1")? != 1. {
            return Err(format!("{id} liegt in keinem geschlossenen Raum."));
        }
    }
    let raum = w
        .schluessel()
        .find(|k| k.starts_with("raum/"))
        .map(String::from)
        .ok_or("Luftmenge des Raums fehlt. Zuerst unter „Luftmengen“ eintragen.")?;
    let soll = w.get(&raum, LUFT)?;
    let mut offen = Vec::new();
    let mut summe = 0.;
    let mut rest: Vec<&str> = Vec::new();
    let mut out = Ausgabe::default();
    for id in &ids {
        let key = format!("auslass/{id}/menge");
        if w.optional(&key, LUFT)?.is_none() {
            rest.push(id);
            continue;
        }
        let v = angabe(w, &key, LUFT, &format!("Luftmenge {id}"), &mut offen)?;
        summe += v;
        out.wert(id, v);
    }
    vollstaendig(&offen)?;
    match rest.as_slice() {
        [] => {
            if (soll - summe).abs() > GENAU {
                return Err(format!(
                    "Die Auslässe ergeben {} m³/h, der Raum braucht {} m³/h.",
                    zahl(summe),
                    zahl(soll)
                ));
            }
        }
        [id] => {
            if summe - soll > GENAU {
                return Err(format!(
                    "Die belegten Auslässe ergeben {} m³/h, der Raum braucht nur {} m³/h.",
                    zahl(summe),
                    zahl(soll)
                ));
            }
            out.wert(id, (soll - summe).max(0.));
        }
        alle => {
            return Err(format!(
                "Mehrere Auslässe ohne eigene Luftmenge: {}. Bis auf einen belegen.",
                alle.join(", ")
            ))
        }
    }
    out.zwischenwert("belegt", summe, LUFT);
    Ok(out)
}

fn menge(w: &Werte) -> R<Ausgabe> {
    let (mut summe, mut anzahl) = (0., 0_u32);
    for k in w.schluessel() {
        let ende = k
            .strip_prefix("punkt/")
            .and_then(|k| k.strip_suffix("/offen"));
        if let Some(p) = ende {
            return Err(format!("Offenes Ende an {p}. Die Luftmenge ist unbekannt."));
        }
        summe += w.get(k, LUFT)?;
        anzahl += 1;
    }
    if anzahl == 0 {
        return Err("Hinter dieser Strecke liegt kein Auslass.".into());
    }
    let mut out = Ausgabe::default();
    out.wert("menge", summe)
        .zwischenwert("auslaesse", f64::from(anzahl), "1");
    Ok(out)
}

/// Ergebnis einer Vorstufe über seinen Namen, etwa `.menge`.
pub(super) fn vorstufe(w: &Werte, ende: &str, einheit: &str) -> R<f64> {
    let key = w
        .schluessel()
        .find(|k| k.ends_with(ende))
        .ok_or_else(|| format!("Vorstufe {ende} fehlt."))?;
    w.get(key, einheit)
}

fn geschwindigkeit(w: &Werte) -> R<Ausgabe> {
    let q = vorstufe(w, ".menge", LUFT)?;
    let a = vorstufe(w, ".frei", "m²")?;
    let mut out = Ausgabe::default();
    out.wert("v", q / 3600. / a)
        .zwischenwert("luft", q / 3.6, "l/s");
    Ok(out)
}

fn druck(w: &Werte) -> R<Ausgabe> {
    let s = strecke(w)?;
    let mut offen = Vec::new();
    let rho = angabe(w, "strang/dichte", "kg/m³", "Luftdichte", &mut offen)?;
    let q = vorstufe(w, ".menge", LUFT)?;
    let v = vorstufe(w, ".v", "m/s")?;
    let laenge = w.get(&format!("{s}/laenge"), "m")?;

    // Druckgefälle, Reibungszahl oder Reibungszahl aus der Rauheit.
    let key = format!("{s}/druckgefaelle");
    let direkt = w.optional(&key, "Pa/m")?.is_some();
    let reibwert = if direkt {
        angabe(w, &key, "Pa/m", "Druckgefälle", &mut offen)?
    } else if w.schluessel().any(|k| k.ends_with(".lambda")) {
        vorstufe(w, ".lambda", "1")?
    } else {
        let key = format!("{s}/reibungszahl");
        angabe(w, &key, "1", "Reibungsangabe", &mut offen)?
    };
    let teile: Vec<String> = w
        .schluessel()
        .filter_map(|k| k.strip_suffix("/beiwert"))
        .map(String::from)
        .collect();
    if teile.is_empty() {
        offen.push("Einzelwiderstände".into());
    }
    let mut beiwerte = Vec::new();
    for t in &teile {
        let name = t.rsplit('/').next().unwrap_or(t);
        let was = format!("Beiwert {name}");
        beiwerte.push((
            name,
            angabe(w, &format!("{t}/beiwert"), "1", &was, &mut offen)?,
            w.get(&format!("{t}/anzahl"), "1")?,
            w.optional(&format!("{t}/bezug"), "m²")?,
        ));
    }
    for k in w.schluessel().filter(|k| k.contains("/stelle/")) {
        if w.get(k, "1")? != 1. {
            let p = k.rsplit('/').next().unwrap_or(k);
            offen.push(format!("Einzelwiderstand an {p}"));
        }
    }
    vollstaendig(&offen)?;

    let mut out = Ausgabe::default();
    let staudruck = rho * v * v / 2.;
    let gefaelle = if direkt {
        let bei = w.get(&format!("{s}/gefaelle_bei"), LUFT)?;
        if (bei - q).abs() > GENAU {
            return Err(format!(
                "Das Druckgefälle ist für {} m³/h belegt, die Strecke führt {} m³/h.",
                zahl(bei),
                zahl(q)
            ));
        }
        reibwert
    } else {
        let dh = vorstufe(w, ".durchmesser", "m")?;
        if (vorstufe(w, ".flaeche", "m²")? - vorstufe(w, ".frei", "m²")?).abs() > 1e-9 {
            out.warnung("Die Reibungszahl nutzt den hydraulischen Durchmesser aus den Innenmaßen und die Geschwindigkeit im belegten freien Querschnitt.");
        }
        reibwert / dh * staudruck
    };
    let reibung = gefaelle * laenge;
    let mut einzel = 0.;
    for (name, zeta, anzahl, bezug) in beiwerte {
        let pd = match bezug {
            Some(a) => {
                let v = q / 3600. / a;
                out.zwischenwert(&format!("v_{name}"), v, "m/s");
                rho * v * v / 2.
            }
            None => staudruck,
        };
        let dp = anzahl * zeta * pd;
        out.zwischenwert(name, dp, "Pa");
        einzel += dp;
    }
    out.wert("reibung", reibung)
        .wert("einzel", einzel)
        .wert("gesamt", reibung + einzel)
        .zwischenwert("staudruck", staudruck, "Pa")
        .zwischenwert("druckgefaelle", gefaelle, "Pa/m");
    Ok(out)
}

fn weg(w: &Werte) -> R<Ausgabe> {
    let mut summe = 0.;
    for k in w.schluessel() {
        summe += w.get(k, "Pa")?;
    }
    let mut out = Ausgabe::default();
    out.wert("gesamt", summe);
    Ok(out)
}
