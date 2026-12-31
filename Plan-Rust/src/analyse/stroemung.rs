//! Stationäre, vorgegebene Entnahmen. Kein Druckabgleich und keine Auslegung.
use super::rechenstand::{lauf, parameter, REGEL};
use super::*;
use crate::netze::analyse::{segments, Segment};
use crate::rechnung::{Art, Ausgabe, Eingabe, Rechenmodell, Rechenstand, Verfahren, Werte};
use std::collections::BTreeMap;
use std::f64::consts::PI;
pub(super) type Flows = BTreeMap<String, Result<Vec<Row>, String>>;
#[derive(Serialize, Debug)]
pub(super) struct Row {
    pub model: Segment,
    pub computed: [Loss; 2],
}
#[derive(Serialize, Debug)]
pub(super) struct Loss {
    pub hydraulic_m: f64,
    pub velocity_m_s: f64,
    pub reynolds: f64,
    pub friction: f64,
    pub section_pa: f64,
    pub path_pa: f64,
}
pub(super) fn factor(re: f64, relative: f64, iterations: usize) -> Result<f64, String> {
    if !re.is_finite() || re <= 0. || !(0.0..=0.1).contains(&relative) {
        return Err("Reynoldszahl oder Rauheit außerhalb des Modells.".into());
    }
    if re < 2300. {
        return Ok(64. / re);
    }
    if re < 4000. {
        return Err("Übergangsströmung. Keine eindeutige Reibungszahl.".into());
    }
    // Colebrook in 1/sqrt(f). Begrenzte Iteration ohne Ersatzwert.
    let mut inv = 7.;
    for _ in 0..iterations {
        let next = -2. * (relative / 3.7 + 2.51 * inv / re).log10();
        if (next - inv).abs() < 1e-10 {
            return Ok(1. / (next * next));
        }
        inv = next;
    }
    Err("Rohrreibung konvergiert nicht.".into())
}
struct Abschnitt {
    laenge: f64,
    menge: f64,
    breite: f64,
    // Kanalhöhe bei Luft, bei runden Flüssigkeitsleitungen entfällt sie.
    hoehe: Option<f64>,
    rho: f64,
    nu: f64,
    rough: f64,
    zeta: f64,
}
fn verlust(l: Abschnitt, scale: f64) -> Result<Loss, String> {
    let Abschnitt {
        laenge,
        menge,
        breite,
        hoehe,
        rho,
        nu,
        rough,
        zeta,
    } = l;
    if !(laenge > 0. && menge > 0. && scale > 0.) {
        return Err("Länge oder Last fehlt.".into());
    }
    let w = breite * 0.001 * scale;
    let (a, d, q) = if let Some(h) = hoehe {
        let h = h * 0.001 * scale;
        (w * h, 2. * w * h / (w + h), menge / 3600.)
    } else {
        (PI * w * w / 4., w, menge / 3_600_000.)
    };
    let v = q / a;
    let re = v * d / (nu * 1e-6);
    let f = factor(re, rough * 0.001 / d, 50)?;
    let dp = (f * laenge / d + zeta) * rho * v * v / 2.;
    if !dp.is_finite() {
        return Err("Kein endlicher Wert.".into());
    }
    Ok(Loss {
        hydraulic_m: d,
        velocity_m_s: v,
        reynolds: re,
        friction: f,
        section_pa: dp,
        path_pa: dp,
    })
}
const METHODE: (&str, u32) = ("Darcy-Weisbach mit 64/Re oder Colebrook und Wegsumme", 1);
pub(super) const VERFAHREN: Verfahren = Verfahren {
    name: METHODE.0,
    version: METHODE.1,
    rechne: weg,
};
pub(super) fn kennung(id: u32, variante: &str) -> String {
    format!("druck/{id}/{variante}")
}

pub(super) fn ergaenzen(r: &mut Rechenmodell, s: &Settings, d: &Doc, b: &Book) {
    // Die bestehende Netzprüfung liefert ausschließlich bestätigte, gerichtete
    // Stränge. Ein unvollständiges System liefert keine ersatzweisen Nullwerte.
    for rows in segments(d, b).into_values().flatten() {
        let via: BTreeMap<_, _> = rows.iter().map(|l| (l.child, l.id)).collect();
        for l in rows {
            let objekt = format!("netz/leitung/{}", l.id);
            let system = crate::netze::gesamt::netz_der_strecke(b, l.id);
            let mut keys = Vec::new();
            for (name, v, u) in [
                ("von", l.parent as f64, "1"),
                ("nach", l.child as f64, "1"),
                ("laenge", l.length_m, "m"),
                ("breite", l.size_mm[0], "mm"),
                ("last", l.load, l.unit.as_str()),
                ("volumenstrom", l.design, l.unit.as_str()),
                ("hoehe", l.size_mm[1], "mm"),
            ] {
                if name == "hoehe" && !l.air {
                    continue;
                }
                let art = if matches!(name, "last" | "volumenstrom") {
                    Art::Randbedingung
                } else {
                    Art::Geometrie
                };
                let k = format!("{objekt}/{name}");
                r.eingabe(
                    &k,
                    Eingabe::neu(
                        art,
                        v,
                        u,
                        &objekt,
                        &hash(&(&system, l.parent, l.child, v, u)),
                    ),
                );
                keys.push(k);
            }
            let start = if l.air { 0 } else { 2 };
            let medium = if l.air { "luft" } else { "fluid" };
            parameter(r, &mut keys, s, 4, start, &format!("netz/{medium}/dichte"));
            parameter(
                r,
                &mut keys,
                s,
                4,
                start + 1,
                &format!("netz/{medium}/viskositaet"),
            );
            parameter(r, &mut keys, s, 4, 4, "netz/rauheit");
            parameter(r, &mut keys, s, 4, 5, "netz/zeta");
            for v in ["a", "b"] {
                let mut eingaben = keys.clone();
                if v == "b" {
                    parameter(r, &mut eingaben, s, 4, 6, "netz/querschnitt_b");
                }
                if let Some(id) = via.get(&l.parent) {
                    eingaben.push(format!("{}.weg", kennung(*id, v)));
                }
                let methode = if v == "a" { METHODE } else { VARIANTE };
                r.schritt(
                    &kennung(l.id, v),
                    methode,
                    REGEL,
                    eingaben,
                    &[
                        ("durchmesser", "m"),
                        ("geschwindigkeit", "m/s"),
                        ("reynolds", "1"),
                        ("reibung", "1"),
                        ("strecke", "Pa"),
                        ("weg", "Pa"),
                    ],
                );
            }
        }
    }
}

const VARIANTE: (&str, u32) = ("Darcy-Weisbach mit geändertem Querschnitt und Wegsumme", 1);
pub(super) const VERFAHREN_B: Verfahren = Verfahren {
    name: VARIANTE.0,
    version: VARIANTE.1,
    rechne: |w| druck(w, w.get("netz/querschnitt_b", "%")? * 0.01),
};
fn weg(w: &Werte) -> Result<Ausgabe, String> {
    druck(w, 1.)
}

fn druck(w: &Werte, scale: f64) -> Result<Ausgabe, String> {
    let k = w
        .schluessel()
        .find_map(|k| k.strip_suffix("/volumenstrom"))
        .ok_or("Volumenstrom fehlt.")?;
    let get = |feld: &str, u: &str| w.get(&format!("{k}/{feld}"), u);
    let air = w.0[&format!("{k}/volumenstrom")].einheit == "m³/h";
    let medium = if air { "luft" } else { "fluid" };
    let l = Abschnitt {
        laenge: get("laenge", "m")?,
        menge: get("volumenstrom", if air { "m³/h" } else { "l/h" })?,
        breite: get("breite", "mm")?,
        hoehe: if air { Some(get("hoehe", "mm")?) } else { None },
        rho: w.get(&format!("netz/{medium}/dichte"), "kg/m³")?,
        nu: w.get(&format!("netz/{medium}/viskositaet"), "mm²/s")?,
        rough: w.get("netz/rauheit", "mm")?,
        zeta: w.get("netz/zeta", "1")?,
    };
    let mut x = verlust(l, scale)?;
    // Ohne Vorgänger beginnt der Weg an der bestätigten Zentrale.
    if let Some(vor) = w.schluessel().find(|k| k.ends_with(".weg")) {
        x.path_pa += w.get(vor, "Pa")?;
    }
    let mut out = Ausgabe::default();
    out.wert("durchmesser", x.hydraulic_m)
        .wert("geschwindigkeit", x.velocity_m_s)
        .wert("reynolds", x.reynolds)
        .wert("reibung", x.friction)
        .wert("strecke", x.section_pa)
        .wert("weg", x.path_pa);
    Ok(out)
}

pub(super) fn lesen(d: &Doc, b: &Book, r: &Rechenstand) -> Result<Flows, String> {
    let branches = segments(d, b);
    if branches.is_empty() {
        return Err("Ein bestätigtes Luft- oder Flüssigkeitsnetz mit Entnahmen anlegen.".into());
    }
    let row = |model: Segment| -> Result<Row, String> {
        let get = |v: &str| -> Result<Loss, String> {
            let werte = &lauf(r, &kennung(model.id, v))
                .map_err(|e| format!("Strecke {} · {e}", model.id))?
                .werte;
            Ok(Loss {
                hydraulic_m: werte["durchmesser"].0,
                velocity_m_s: werte["geschwindigkeit"].0,
                reynolds: werte["reynolds"].0,
                friction: werte["reibung"].0,
                section_pa: werte["strecke"].0,
                path_pa: werte["weg"].0,
            })
        };
        let computed = [get("a")?, get("b")?];
        Ok(Row { model, computed })
    };
    Ok(branches
        .into_iter()
        .map(|(name, rows)| {
            let result = rows.and_then(|rows| {
                if rows.is_empty() {
                    return Err("Keine verbundenen Strecken.".into());
                }
                rows.into_iter().map(row).collect()
            });
            (name, result)
        })
        .collect())
}

#[cfg(test)]
pub(super) fn loss(l: &Segment, scale: f64, params: &[f64; 7]) -> Result<Loss, String> {
    let i = if l.air { 0 } else { 2 };
    verlust(
        Abschnitt {
            laenge: l.length_m,
            menge: l.design,
            breite: l.size_mm[0],
            hoehe: l.air.then_some(l.size_mm[1]),
            rho: params[i],
            nu: params[i + 1],
            rough: params[4],
            zeta: params[5],
        },
        scale,
    )
}

#[derive(Default)]
pub(super) struct Netze {
    pub hinweise: Vec<String>,
    pub strecken: BTreeMap<String, Vec<u32>>,
}

pub(super) fn uebersicht(d: &Doc, b: &Book) -> Netze {
    let gruppen = segments(d, b);
    let mut netze = Netze::default();
    if gruppen.is_empty() {
        netze
            .hinweise
            .push("Kein bestätigter Luft- oder Flüssigkeitsweg mit Entnahmen vorhanden.".into());
    }
    for (name, gruppe) in gruppen {
        match gruppe {
            Err(e) => netze.hinweise.push(format!("{name} · {e}")),
            Ok(v) if v.is_empty() => netze
                .hinweise
                .push(format!("{name} · Keine verbundenen Strecken.")),
            Ok(v) => {
                netze
                    .strecken
                    .insert(name, v.iter().map(|l| l.id).collect());
            }
        }
    }
    netze
}
