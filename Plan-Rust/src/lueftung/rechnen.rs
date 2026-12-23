//! Luftmengen als Verbraucher des gemeinsamen Rechenstands (RECH-01).
//!
//! | Schritt | Inhalt |
//! |---|---|
//! | `feld_<raum>` | Summe und Unwucht der Räume, die über Wege mit offener Menge verbunden sind |
//! | `wege_<raum>` | offene Überströmmengen dieses Felds aus den Raumbilanzen |
//! | `ring_<raum>` | Umlauf in Raumverbünden mit geschlossenem Weg |
//! | `raum_<raum>` | Zu, Ab, Über ein, Über aus und Saldo |
//! | `geschoss_<nr>` | dieselbe Bilanz über alle Räume des Geschosses |
//!
//! Der Rechenstand kennt die Einheit m³/h nicht. Alle Luftmengen stehen dort
//! als Luftvolumen in m³ innerhalb der Bezugszeit von genau einer Stunde. Die
//! Bezugszeit ist eine eigene Eingabe und wird in jedem Schritt geprüft.
//!
//! Welche Eingaben ein Schritt liest, legt `aufbau` fest.
use super::*;
use crate::rechnung::{Ausgabe, Verfahren, Werte};
use std::collections::BTreeSet;

/// Beginn jeder Meldung über fehlende Raumwerte.
pub(super) const OFFEN: &str = "Eingaben offen";
pub(super) const LUFT: &str = "m³";
pub(super) const ZEIT: &str = "zeit/bezug";
pub(super) const FELD: (&str, u32) = ("Luftbilanz im Überströmfeld", 1);
pub(super) const WEGE: (&str, u32) = ("Überströmung aus Raumbilanzen", 1);
pub(super) const RING: (&str, u32) = ("Ringströmung im Raumverbund", 1);
pub(super) const RAUM: (&str, u32) = ("Raumluftbilanz", 1);
pub(super) const GESCHOSS: (&str, u32) = ("Luftbilanz am Geschoss", 1);

pub(super) const VERFAHREN: &[Verfahren] = &[
    Verfahren {
        name: FELD.0,
        version: FELD.1,
        rechne: feld,
    },
    Verfahren {
        name: WEGE.0,
        version: WEGE.1,
        rechne: ueberstroemung,
    },
    Verfahren {
        name: RING.0,
        version: RING.1,
        rechne: ring,
    },
    Verfahren {
        name: RAUM.0,
        version: RAUM.1,
        rechne: raum,
    },
    Verfahren {
        name: GESCHOSS.0,
        version: GESCHOSS.1,
        rechne: geschoss,
    },
];

fn bezug(w: &Werte) -> R<()> {
    if w.get(ZEIT, "h")? == 1. {
        Ok(())
    } else {
        Err("Bezugszeit der Luftmengen muss eine Stunde sein.".into())
    }
}
/// Zu- und Abluft aller Räume der Eingabeliste. Nennt alle offenen Werte.
fn raumwerte(w: &Werte) -> R<BTreeMap<String, (f64, f64)>> {
    let mut out = BTreeMap::new();
    let mut offen = Vec::new();
    for k in w.schluessel() {
        let Some((n, "da")) = k.strip_prefix("raum/").and_then(|t| t.split_once('/')) else {
            continue;
        };
        if w.get(k, "1")? != 1. {
            offen.push(format!("{n} fehlt im Modell"));
            continue;
        }
        let zu = w.optional(&format!("raum/{n}/zu"), LUFT)?;
        let ab = w.optional(&format!("raum/{n}/ab"), LUFT)?;
        match (zu, ab) {
            (Some(zu), Some(ab)) => {
                out.insert(n.to_string(), (zu, ab));
            }
            (Some(_), None) => offen.push(format!("{n} ohne Abluft")),
            (None, Some(_)) => offen.push(format!("{n} ohne Zuluft")),
            (None, None) => offen.push(format!("{n} ohne Zu- und Abluft")),
        }
    }
    if offen.is_empty() {
        Ok(out)
    } else {
        Err(format!("{OFFEN} · {}.", offen.join(", ")))
    }
}
#[derive(Clone, Debug)]
struct Kante {
    weg: String,
    von: String,
    nach: String,
    /// Fehlt nur bei Wegen, deren Menge der Schritt selbst ermittelt.
    menge: Option<f64>,
}
fn kanten(w: &Werte) -> R<Vec<Kante>> {
    let mut enden: BTreeMap<&str, [Option<&str>; 2]> = BTreeMap::new();
    let mut mengen: BTreeMap<&str, f64> = BTreeMap::new();
    for k in w.schluessel() {
        if let Some(t) = k.strip_prefix("weg/") {
            let mut teile = t.split('/');
            let (Some(n), Some(art)) = (teile.next(), teile.next()) else {
                return Err(format!("Eingabe {k} ist unbekannt."));
            };
            let e = enden.entry(n).or_default();
            match art {
                "passt" => {
                    if w.get(k, "1")? != 1. {
                        return Err(format!(
                            "{n} passt nicht mehr zum Modell. Tür und Räume prüfen."
                        ));
                    }
                }
                "von" => e[0] = teile.next(),
                "nach" => e[1] = teile.next(),
                "menge" => {
                    mengen.insert(n, w.get(k, LUFT)?);
                }
                _ => return Err(format!("Eingabe {k} ist unbekannt.")),
            }
        } else if let Some((s, n)) = k.rsplit_once('.') {
            if s.starts_with("wege_") {
                mengen.insert(n, w.get(k, LUFT)?);
            }
        }
    }
    enden
        .into_iter()
        .map(|(n, e)| match e {
            [Some(von), Some(nach)] => Ok(Kante {
                weg: n.into(),
                von: von.into(),
                nach: nach.into(),
                menge: mengen.get(n).copied(),
            }),
            _ => Err(format!("{n} ohne Anfang oder Ende.")),
        })
        .collect()
}

/// Überschuss je Raum aus Zuluft, Abluft und belegten Wegen.
fn quellen(raeume: &BTreeMap<String, (f64, f64)>, wege: &[Kante]) -> (BTreeMap<String, f64>, f64) {
    let mut q: BTreeMap<String, f64> = raeume
        .iter()
        .map(|(n, (zu, ab))| (n.clone(), zu - ab))
        .collect();
    let mut rand = 0.;
    for k in wege {
        let Some(v) = k.menge else { continue };
        if let Some(e) = q.get_mut(&k.von) {
            *e -= v;
            rand -= v;
        }
        if let Some(e) = q.get_mut(&k.nach) {
            *e += v;
            rand += v;
        }
    }
    (q, rand)
}

/// Räume, die über Wege mit offener Menge verbunden sind. Überströmung kann
/// Luft darin nur verteilen. Zu- und Abluft müssen sich insgesamt ausgleichen.
fn feld(w: &Werte) -> R<Ausgabe> {
    bezug(w)?;
    let raeume = raumwerte(w)?;
    let (q, rand) = quellen(&raeume, &kanten(w)?);
    let zu: f64 = raeume.values().map(|v| v.0).sum();
    let ab: f64 = raeume.values().map(|v| v.1).sum();
    let mut out = Ausgabe::default();
    for (n, v) in &q {
        out.zwischenwert(&format!("quelle_{n}"), *v, LUFT);
    }
    let unwucht = zu - ab + rand;
    out.wert("zu", zu)
        .wert("ab", ab)
        .wert("rand", rand)
        .wert("unwucht", unwucht);
    if unwucht.abs() > GENAU {
        out.warnung(format!("Unwucht {} m³/h.", saldo(unwucht)));
    }
    Ok(out)
}

/// Offene Mengen durch Abtragen der Endräume. Ein Raum mit nur einem offenen
/// Weg gibt über ihn genau seinen Überschuss ab. Bleiben Wege übrig, bilden
/// sie einen Ring und ihre Mengen sind nicht eindeutig.
fn ueberstroemung(w: &Werte) -> R<Ausgabe> {
    bezug(w)?;
    let raeume = raumwerte(w)?;
    let alle = kanten(w)?;
    let unwucht = w
        .schluessel()
        .find(|k| k.starts_with("feld_") && k.ends_with(".unwucht"))
        .ok_or("Feldbilanz fehlt.")?;
    let unwucht = w.get(unwucht, LUFT)?;
    if unwucht.abs() > GENAU {
        return Err(format!(
            "Unwucht {} m³/h. Überströmung innerhalb der verbundenen Räume kann das nicht ausgleichen.",
            saldo(unwucht)
        ));
    }
    let (mut q, _) = quellen(&raeume, &alle);
    let mut offen: Vec<&Kante> = alle.iter().filter(|k| k.menge.is_none()).collect();
    let mut out = Ausgabe::default();
    loop {
        let mut grad: BTreeMap<&str, usize> = BTreeMap::new();
        for k in offen.iter().copied() {
            *grad.entry(k.von.as_str()).or_default() += 1;
            *grad.entry(k.nach.as_str()).or_default() += 1;
        }
        let ende = |n: &str| grad.get(n) == Some(&1);
        let Some(i) = offen.iter().position(|k| ende(&k.von) || ende(&k.nach)) else {
            break;
        };
        let k = offen.remove(i);
        // Positiv in Wegrichtung von → nach.
        let (blatt, rest, vorzeichen) = if ende(&k.von) {
            (&k.von, &k.nach, 1.)
        } else {
            (&k.nach, &k.von, -1.)
        };
        let ueberschuss = q
            .insert(blatt.clone(), 0.)
            .ok_or_else(|| format!("{blatt} ohne Raumwerte."))?;
        *q.get_mut(rest)
            .ok_or_else(|| format!("{rest} ohne Raumwerte."))? += ueberschuss;
        let v = vorzeichen * ueberschuss;
        out.wert(&k.weg, v);
        if v < -GENAU {
            out.warnung(format!(
                "{} strömt mit {} m³/h entgegen der eingetragenen Richtung.",
                k.weg,
                zahl(-v)
            ));
        }
    }
    if !offen.is_empty() {
        let namen: Vec<&str> = offen.iter().map(|k| k.weg.as_str()).collect();
        return Err(format!(
            "Ringströmung. {} bilden einen geschlossenen Weg, ihre Mengen sind nicht eindeutig. Für einen Weg im Ring eine belegte Menge eintragen.",
            namen.join(", ")
        ));
    }
    Ok(out)
}

/// Positionen eines gerichteten Kreises in Strömungsrichtung.
fn kreis(k: &[(String, String, String, f64)]) -> Option<Vec<usize>> {
    let mut da: Vec<usize> = (0..k.len()).filter(|&i| k[i].3 > GENAU).collect();
    // Wege ohne Zulauf oder Weiterlauf gehören zu keinem Kreis.
    loop {
        let vorher = da.len();
        let von: BTreeSet<&str> = da.iter().map(|&i| k[i].1.as_str()).collect();
        let nach: BTreeSet<&str> = da.iter().map(|&i| k[i].2.as_str()).collect();
        da.retain(|&i| von.contains(k[i].2.as_str()) && nach.contains(k[i].1.as_str()));
        if da.len() == vorher {
            break;
        }
    }
    let mut weg = vec![*da.first()?];
    loop {
        let ziel = &k[*weg.last()?].2;
        if let Some(p) = weg.iter().position(|&i| k[i].1 == *ziel) {
            return Some(weg.split_off(p));
        }
        weg.push(*da.iter().find(|&&i| k[i].1 == *ziel)?);
    }
}

/// Luft, die im Kreis strömt. Jede Raumbilanz geht damit auf, trotzdem kommt
/// über diesen Anteil keine Außenluft in die Räume.
fn ring(w: &Werte) -> R<Ausgabe> {
    bezug(w)?;
    let mut k = Vec::new();
    for e in kanten(w)? {
        let v = e.menge.ok_or_else(|| format!("{} ohne Menge.", e.weg))?;
        k.push(if v >= 0. {
            (e.weg, e.von, e.nach, v)
        } else {
            (e.weg, e.nach, e.von, -v)
        });
    }
    let mut out = Ausgabe::default();
    let mut umlauf = 0.;
    // Jeder Durchgang nimmt mindestens einen Weg vollständig heraus.
    while let Some(i) = kreis(&k) {
        let menge = i.iter().map(|&i| k[i].3).fold(f64::INFINITY, f64::min);
        let namen: Vec<&str> = i.iter().map(|&i| k[i].0.as_str()).collect();
        out.warnung(format!(
            "Ringströmung {} m³/h über {}. Die Raumbilanzen gehen auf, der Umlauf bringt aber keine Außenluft.",
            zahl(menge),
            namen.join(", ")
        ));
        umlauf += menge;
        for j in i {
            k[j].3 -= menge;
        }
    }
    out.wert("umlauf", umlauf);
    Ok(out)
}

/// Ein- und ausströmende Luft über die Grenze der Räume in `raeume`.
fn ueber(w: &Werte, raeume: &BTreeMap<String, (f64, f64)>, out: &mut Ausgabe) -> R<(f64, f64)> {
    let (mut ein, mut aus) = (0., 0.);
    for k in kanten(w)? {
        let v = k.menge.ok_or_else(|| format!("{} ohne Menge.", k.weg))?;
        let hinaus = match (raeume.contains_key(&k.von), raeume.contains_key(&k.nach)) {
            (true, false) => v,
            (false, true) => -v,
            _ => continue,
        };
        if hinaus > 0. {
            aus += hinaus;
        } else {
            ein -= hinaus;
        }
        out.zwischenwert(&format!("hinaus_{}", k.weg), hinaus, LUFT);
    }
    Ok((ein, aus))
}
fn bilanz(w: &Werte, raeume: &BTreeMap<String, (f64, f64)>) -> R<Ausgabe> {
    let mut out = Ausgabe::default();
    let (ein, aus) = ueber(w, raeume, &mut out)?;
    let zu: f64 = raeume.values().map(|v| v.0).sum();
    let ab: f64 = raeume.values().map(|v| v.1).sum();
    let s = zu + ein - ab - aus;
    out.wert("zu", zu)
        .wert("ab", ab)
        .wert("ein", ein)
        .wert("aus", aus)
        .wert("saldo", s);
    if s.abs() > GENAU {
        out.warnung(format!("Unwucht {} m³/h.", saldo(s)));
    }
    Ok(out)
}

fn raum(w: &Werte) -> R<Ausgabe> {
    bezug(w)?;
    let raeume = raumwerte(w)?;
    let mut out = bilanz(w, &raeume)?;
    let n = raeume.keys().next().ok_or("Raumwerte fehlen.")?;
    if let Some(jetzt) = w.optional(&format!("raum/{n}/flaeche"), "m²")? {
        for (art, name) in [("zu", "Zuluft"), ("ab", "Abluft")] {
            if let Some(alt) = w.optional(&format!("raum/{n}/flaeche_{art}"), "m²")? {
                if (alt - jetzt).abs() > 0.005 {
                    out.warnung(format!(
                        "Raumfläche seit Eingabe der {name} von {} auf {} m² geändert. Sollwert prüfen.",
                        zahl(alt),
                        zahl(jetzt)
                    ));
                }
            }
        }
    }
    Ok(out)
}

fn geschoss(w: &Werte) -> R<Ausgabe> {
    bezug(w)?;
    let raeume = raumwerte(w)?;
    bilanz(w, &raeume)
}
