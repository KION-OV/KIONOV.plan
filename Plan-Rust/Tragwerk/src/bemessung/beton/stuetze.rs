//! STR-07: Stützenquerschnitt, Längsstäbe und Bügel suchen. Jeder Kandidat
//! durchläuft den Nachweis nach dem Nennkrümmungsverfahren mit allen
//! STR-Kombinationen des bestätigten Laufs.
use super::*;
use crate::bemessung::{
    beton::{
        angabe, brand, erfolglos, grenze, mm, stabmass, Brandstahl, LAEUFE, NEULAUF, RASTER, REIHE,
        STAEBE, STUETZE,
    },
    Auftrag, Vorschlag,
};
use std::collections::BTreeSet;

const BUEGEL: [f64; 4] = [6., 8., 10., 12.];
const STUECK: std::ops::RangeInclusive<usize> = 2..=6;
const SCHRITT: f64 = 0.05;
const STUFEN: usize = 6;
/// Bügelabstände auf volle Zentimeter abrunden.
const BUEGELRASTER: f64 = 10.;
const HALTERUNG: &str = "Halterung der Zwischenstäbe";
const SYNTHETISCH: &str = "Synthetische Einwirkungen";

#[derive(Clone, Copy)]
struct Kandidat {
    ny: usize,
    nz: usize,
    d: f64,
}
impl Kandidat {
    fn anzahl(&self) -> usize {
        2 * (self.ny + self.nz) - 4
    }
    fn stahl(&self) -> f64 {
        self.anzahl() as f64 * stahl(self.d)
    }
}
/// Zuerst nur Eckstäbe. Zwischenstäbe verlangen einen eigenen Beleg für
/// ihre Halterung und stehen deshalb danach.
fn kandidaten() -> Vec<Kandidat> {
    let mut v: Vec<_> = STUECK
        .flat_map(|ny| STUECK.map(move |nz| (ny, nz)))
        .flat_map(|(ny, nz)| STAEBE.iter().map(move |&d| Kandidat { ny, nz, d }))
        .collect();
    v.sort_by(|a, b| {
        (a.anzahl() > 4)
            .cmp(&(b.anzahl() > 4))
            .then(a.stahl().total_cmp(&b.stahl()))
            .then(a.anzahl().cmp(&b.anzahl()))
    });
    v
}
/// Querschnitte ab dem Modellmaß, nach Betonfläche geordnet.
fn querschnitte(b: f64, h: f64) -> Vec<[f64; 2]> {
    let stufe = |x: f64, i: usize| {
        if i == 0 {
            x
        } else {
            ((x / SCHRITT + 1e-6).floor() + i as f64) * SCHRITT
        }
    };
    let mut v: Vec<_> = (0..=STUFEN)
        .flat_map(|i| (0..=STUFEN).map(move |j| [stufe(b, i), stufe(h, j)]))
        .collect();
    let schlank = |x: &[f64; 2]| x[0].max(x[1]) / x[0].min(x[1]);
    v.sort_by(|x, y| {
        (x[0] * x[1])
            .total_cmp(&(y[0] * y[1]))
            .then(schlank(x).total_cmp(&schlank(y)))
    });
    v
}

/// Kleinster zulässiger Bügel und die größten Abstände, die der Nachweis für
/// diesen Stab und Querschnitt selbst als Grenze nennt.
fn korb(v: &mut Eingabe, t: &Körper, k: Kandidat) -> R<Geometrie> {
    v.korb.ny = k.ny;
    v.korb.nz = k.nz;
    v.korb.d = k.d;
    let mut fehler = String::new();
    for buegel in BUEGEL {
        v.korb.buegel = buegel;
        [v.korb.s, v.korb.s_ende] = [BUEGELRASTER; 2];
        match v.geometrie(t) {
            Ok(g) => {
                let runden = |x: f64| ((x + 1e-6) / BUEGELRASTER).floor() * BUEGELRASTER;
                v.korb.s = runden(g.max_buegel_mm);
                v.korb.s_ende = runden(0.6 * g.max_buegel_mm);
                return v.geometrie(t);
            }
            Err(x) => fehler = x,
        }
    }
    Err(fehler)
}

/// Gleiche Bedingung wie am vollständigen Nachweis, hier für einen Fall.
fn eingehalten(z: &Zeile) -> bool {
    z.status == "N–My–Mz rechnerisch eingehalten" && z.obere_grenze <= 1.
}

struct Befund {
    eta: f64,
    ort: (String, String),
    grund: Option<String>,
}
fn auswerten(n: &Nachweis, v: &Eingabe) -> Befund {
    let mut f = Befund {
        eta: n.geometrie.stahl_mm2 / (v.grenzen.rho_max * n.geometrie.b_mm * n.geometrie.h_mm),
        ort: ("alle Fälle".into(), "Höchstbewehrung".into()),
        grund: None,
    };
    for z in &n.faelle {
        // Obere Schranke zwischen den Stationen, nie kleiner als der Wert dort.
        for (eta, name) in [
            (
                z.obere_grenze,
                "Biegung in zwei Richtungen mit Normalkraft, 5.8.9 (5.39)",
            ),
            (
                z.as_min_mm2 / n.geometrie.stahl_mm2,
                "Mindestlängsbewehrung",
            ),
        ] {
            if eta > f.eta {
                f.eta = eta;
                f.ort = (z.fall.clone(), name.into());
            }
        }
        if !eingehalten(z) {
            f.grund = Some(format!("Überschritten · {}", f.ort.1));
        }
    }
    if let Some(x) = n
        .offen
        .iter()
        .find(|x| !x.starts_with(HALTERUNG) && !x.starts_with(SYNTHETISCH))
    {
        f.grund = Some(x.clone());
    }
    if n.faelle.is_empty() || f.eta > 1. {
        f.grund
            .get_or_insert_with(|| format!("Überschritten · {}", f.ort.1));
    }
    f
}

/// Umlaufende Stäbe als Reihen für den Brandnachweis.
fn reihen(v: &Eingabe, g: &Geometrie) -> Vec<crate::betonbrand::Reihe> {
    let k = &v.korb;
    let r = k.rand();
    let dy = (g.b_mm - 2. * r) / (k.ny - 1) as f64;
    let dz = (g.h_mm - 2. * r) / (k.nz - 1) as f64;
    (0..k.nz)
        .map(|j| {
            let voll = j == 0 || j + 1 == k.nz;
            crate::betonbrand::Reihe {
                n: if voll { k.ny as u32 } else { 2 },
                d: k.d,
                x: r,
                y: r + dz * j as f64,
                teilung: if voll { dy } else { g.b_mm - 2. * r },
            }
        })
        .collect()
}

pub(crate) fn suchen(a: &Auftrag, t: &Körper) -> R<Vorschlag> {
    let Some(vorlage) = a.stand.stuetzen.get(&t.id) else {
        return Ok(Vorschlag::offen(
            t,
            STUETZE,
            "Stützenangaben fehlen. Aussteifung, Knicklängen, Kriechen, Deckung, Regelwerte und Belege unter Stützen ergänzen.",
        ));
    };
    if vorlage.manuell {
        return Ok(Vorschlag::offen(
            t,
            STUETZE,
            "Die Stütze rechnet mit eingegebenen Schnittgrößen. Auf den Gebäudelauf umstellen.",
        ));
    }
    let mut v = vorlage.clone();
    v.bestaetigt.clear();
    let mut s = a.stand.system.clone();
    let mut m = a.netz.clone();
    let mut koerper = t.clone();
    let liste = kandidaten();
    // Fehlt eine Angabe, passt kein einziger Korb. Dann sofort melden.
    let mut fehlt = None;
    let brauchbar = querschnitte(t.b, t.h).into_iter().any(|[b, h]| {
        [koerper.b, koerper.h] = [b, h];
        STAEBE.iter().any(|&d| {
            korb(&mut v, &koerper, Kandidat { ny: 2, nz: 2, d })
                .map_err(|x| fehlt = Some(x))
                .is_ok()
        })
    });
    if !brauchbar {
        return Ok(Vorschlag::offen(
            t,
            STUETZE,
            fehlt.unwrap_or_else(|| "Stützenangaben prüfen.".into()),
        ));
    }
    // Schnittgrößen einmal lesen. Sie hängen nicht vom Kandidaten ab.
    let ids: Vec<_> = (0..m.staebe.len())
        .filter(|&i| m.staebe[i].4 == t.id)
        .collect();
    let serie = match stabschnitt::auswerten(t, a.netz, a.lauf, &ids) {
        Ok(x) => x,
        Err(x) => return Ok(Vorschlag::offen(t, STUETZE, x)),
    };
    let mut kritisch: Vec<usize> = vec![];
    let mut laeufe = 0;
    let mut geprueft = 0;
    let mut gruende = BTreeSet::new();
    let mut beste: Option<(f64, (String, String))> = None;
    for [b, h] in querschnitte(t.b, t.h) {
        let neu = b != t.b || h != t.h;
        [koerper.b, koerper.h] = [b, h];
        stabmass(&mut s, &mut m, &t.id, b, h);
        for &k in &liste {
            geprueft += 1;
            let g = match korb(&mut v, &koerper, k) {
                Ok(g) => g,
                Err(x) => {
                    gruende.insert(x);
                    continue;
                }
            };
            // Bekannte kritische Fälle zuerst, mit derselben Zeilenrechnung.
            if let Some(i) = kritisch.iter().position(|&i| {
                !automatische_zeile(&v, &g, &serie.cases[i]).is_ok_and(|z| eingehalten(&z))
            }) {
                kritisch[..=i].rotate_right(1);
                continue;
            }
            if laeufe >= LAEUFE {
                gruende.insert(format!(
                    "Suche nach {LAEUFE} vollständigen Nachweisen beendet. Querschnitt oder Bewehrung von Hand eingrenzen."
                ));
                return Ok(erfolglos(t, STUETZE, geprueft, beste, gruende));
            }
            laeufe += 1;
            // Mit gültigem Korb hängt ein Fehler nur noch an Modell und Lauf.
            let n = match berechnen(&v, &koerper, &s, Some((&m, a.lauf)), String::new()) {
                Ok(n) => n,
                Err(x) => return Ok(Vorschlag::offen(t, STUETZE, x)),
            };
            for z in n.faelle.iter().filter(|z| !eingehalten(z)) {
                if let Some(i) = serie.cases.iter().position(|f| f.case == z.fall) {
                    if !kritisch.contains(&i) {
                        kritisch.push(i);
                    }
                }
            }
            let f = auswerten(&n, &v);
            if beste.as_ref().is_none_or(|b| f.eta < b.0) {
                beste = Some((f.eta, f.ort.clone()));
            }
            if let Some(x) = f.grund {
                gruende.insert(x);
                continue;
            }
            // Stabachsen und Bügel müssen sich im Querschnitt auslegen lassen.
            if let Err(x) = v.raumkorb(&koerper, "") {
                gruende.insert(x);
                continue;
            }
            let (alt, wahl) = (&vorlage.korb, &v.korb);
            let feuer = brand(
                a,
                &s,
                &m,
                &koerper,
                &Brandstahl {
                    deckung: wahl.c,
                    buegel: wahl.buegel,
                    stahl: reihen(&v, &n.geometrie),
                    geaendert: neu || alt != wahl,
                },
            )?;
            if !feuer.fehler.is_empty() {
                gruende.extend(feuer.fehler);
                continue;
            }
            let mut offen: Vec<String> = n
                .offen
                .iter()
                .filter(|x| x.starts_with(HALTERUNG))
                .cloned()
                .collect();
            offen.extend(feuer.offen);
            let stab = |k: &Korb| format!("{} × {} Ø {}", k.ny, k.nz, mm(k.d));
            let buegel =
                |k: &Korb| format!("Ø {} / {} · Ende {}", mm(k.buegel), mm(k.s), mm(k.s_ende));
            let angaben = vec![
                angabe("Breite", mm(1000. * t.b), mm(1000. * b), "mm", true),
                angabe("Höhe", mm(1000. * t.h), mm(1000. * h), "mm", true),
                angabe("Randstäbe b × h", stab(alt), stab(wahl), "mm", false),
                angabe("Bügel", buegel(alt), buegel(wahl), "mm", false),
            ];
            let mut quellen = vec![
                REIHE.into(),
                RASTER.into(),
                format!(
                    "Bügelabstände aus den Grenzen des Nachweises, auf {} mm abgerundet.",
                    mm(BUEGELRASTER)
                ),
                format!(
                    "Regelwerte aus der Stützenangabe · {} · {}",
                    vorlage.regel, vorlage.quelle
                ),
            ];
            quellen.extend(
                n.offen
                    .iter()
                    .filter(|x| x.starts_with(SYNTHETISCH))
                    .map(|x| grenze(x)),
            );
            quellen.push(grenze(
                "Querkraft, Anschlüsse, Stöße und Gebrauchszustand der Stütze gesondert.",
            ));
            quellen.extend(feuer.grenzen.iter().map(|x| grenze(x)));
            if neu {
                quellen.push(NEULAUF.into());
            }
            return Ok(Vorschlag {
                bauteil: t.id.clone(),
                nachweis: STUETZE,
                angaben,
                ausnutzung: Some(f.eta),
                massgebend: Some(f.ort),
                geprueft,
                quellen,
                offen,
                // STR-18 erwartet die Eingabe dieser einen Stütze.
                eingabe: serde_json::json!(v),
            });
        }
    }
    Ok(erfolglos(t, STUETZE, geprueft, beste, gruende))
}

#[cfg(test)]
#[path = "stuetze_tests.rs"]
mod tests;
