//! STR-07: Wanddicke und Bewehrung suchen. Jeder Kandidat durchläuft den
//! Wandnachweis mit allen Kombinationen des bestätigten Laufs.
use super::*;
use crate::bemessung::{
    beton::{
        angabe, brand, erfolglos, grenze, mm, Brandstahl, LAEUFE, NEULAUF, RASTER, REIHE, STAEBE,
        WAND,
    },
    Auftrag, Vorschlag,
};
use std::collections::BTreeSet;

const ABSTAND: [f64; 7] = [250., 200., 175., 150., 125., 100., 75.];
/// Schritt und Zahl der Dicken ab dem Modellmaß.
const SCHRITT: f64 = 0.02;
const DICKEN: usize = 10;
/// Hinweise des Nachweises, die vom Kandidaten abhängen.
const ABLEHNEND: [&str; 4] = [
    "Querbewehrung für hohen",
    "Große Stababstände",
    "Querkraft im angeschnittenen",
    "Örtliche Kriterien",
];

#[derive(Clone, Copy)]
struct Kandidat {
    senkrecht: Stab,
    waagerecht: Stab,
    /// Größerer Durchmesser als in der Vorlage. Die dort angegebene
    /// Rissbewehrung gilt dafür nicht ohne Weiteres.
    beleg: bool,
}
impl Kandidat {
    /// Stahl beider Seiten in mm² je Meter, Summe beider Richtungen.
    fn stahl(&self) -> f64 {
        2. * (self.senkrecht.a() + self.waagerecht.a())
    }
}
fn kandidaten(vorlage: [f64; 2]) -> Vec<Kandidat> {
    let staebe = || {
        STAEBE
            .iter()
            .filter(|d| **d <= 25.)
            .flat_map(|&d| ABSTAND.iter().map(move |&s| Stab { d, s }))
    };
    let mut v: Vec<_> = staebe()
        .flat_map(|senkrecht| {
            staebe().map(move |waagerecht| Kandidat {
                senkrecht,
                waagerecht,
                beleg: waagerecht.d > vorlage[0] || senkrecht.d > vorlage[1],
            })
        })
        .collect();
    // Gleiche Stahlmenge: weniger und dafür dickere Stäbe.
    let stueck = |k: &Kandidat| 1. / k.senkrecht.s + 1. / k.waagerecht.s;
    v.sort_by(|a, b| {
        a.beleg
            .cmp(&b.beleg)
            .then(a.stahl().total_cmp(&b.stahl()))
            .then(stueck(a).total_cmp(&stueck(b)))
    });
    v
}

struct Befund {
    eta: f64,
    ort: (String, String),
    /// Ungenügende Stellen, je Fall eine. Schnittgrößen und Situation.
    stellen: Vec<([f64; 8], String)>,
    offen: Vec<String>,
    grund: Option<String>,
}
fn einzelnachweis(c: &Value) -> String {
    let mut bester = (-1f64, String::from("Wandnachweis"));
    let mut merke = |wert: &Value, name: String| {
        if let Some(x) = wert.as_f64().filter(|x| *x > bester.0) {
            bester = (x, name);
        }
    };
    for z in c["detailing"].as_array().into_iter().flatten() {
        merke(&z[3], z[0].as_str().unwrap_or_default().into());
    }
    merke(&c["diagonal"]["eta"], "Betondruckstrebe".into());
    merke(&c["etaShearSum"], "Querkraft ohne Schubbewehrung".into());
    for (i, d) in c["directions"].as_array().into_iter().flatten().enumerate() {
        let r = ["waagerecht", "senkrecht"][i.min(1)];
        merke(&d["etaN"], format!("Normalkraft {r}"));
        merke(&d["etaM"], format!("Biegung mit Normalkraft {r}"));
        merke(&d["etaConcrete"], format!("Betonspannung {r}"));
        for f in d["faces"].as_array().into_iter().flatten() {
            merke(&f["etaSteel"], format!("Stahlspannung {r}"));
            merke(&f["etaCrack"], format!("Rissbreite {r}"));
        }
    }
    bester.1
}
fn auswerten(r: &Value) -> R<Befund> {
    let zahl = |v: &Value| v.as_f64().unwrap_or_default();
    let leer = |v: &Value| v.as_array().is_some_and(Vec::is_empty);
    let faelle = r["cases"].as_array().ok_or("Fallergebnisse fehlen")?;
    let feld = zahl(&r["fieldPeak"]["eta"]);
    let mitte = zahl(&r["eta"]);
    let schub = r["fieldShear"]["eta"].as_f64();
    let eta = feld.max(mitte).max(schub.unwrap_or_default());
    let am_rand = schub.is_some_and(|x| x > feld.max(mitte));
    let key = if am_rand {
        &r["fieldShear"]["governingCaseRow"]
    } else if feld >= mitte {
        &r["fieldPeak"]["governingCaseRow"]
    } else {
        &r["governingCaseRow"]
    };
    let [i, j] = [0, 1].map(|n| key[n].as_u64().unwrap_or_default() as usize);
    let fall = &faelle.get(i).ok_or("Maßgebender Fall fehlt")?;
    let zeile = &fall["rows"][j];
    let name = if am_rand {
        "Querkraft · Schranke im Dreieck".into()
    } else if feld >= mitte {
        einzelnachweis(&zeile["fieldPeak"]["check"])
    } else {
        einzelnachweis(&zeile["check"])
    };
    let mut stellen = vec![];
    for f in faelle {
        if zahl(&f["fieldPeak"]["eta"]) <= 1. {
            continue;
        }
        let z = &f["rows"][f["fieldPeak"]["governingRow"].as_u64().unwrap_or_default() as usize];
        let p: Vec<_> = z["fieldPeak"]["wall"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_f64)
            .collect();
        if let (Ok(p), Some(art)) = (p.try_into(), f["combination"]["kind"].as_str()) {
            stellen.push((p, art.to_owned()));
        }
    }
    let mut offen: Vec<String> = r["open"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| x.as_str().map(str::to_owned))
        .collect();
    let ablehnend = offen
        .iter()
        .find(|x| ABLEHNEND.iter().any(|a| x.starts_with(a)))
        .cloned();
    let erfuellt = leer(&r["failedCaseElement"])
        && leer(&r["fieldPeak"]["failedCaseElement"])
        && leer(&r["fieldShear"]["failedCaseElement"])
        && schub.is_some()
        && eta <= 1.;
    let grund = if erfuellt {
        ablehnend
    } else {
        Some(ablehnend.unwrap_or_else(|| "Wandnachweis überschritten".into()))
    };
    offen.retain(|x| !ABLEHNEND.iter().any(|a| x.starts_with(a)));
    Ok(Befund {
        eta,
        ort: (
            fall["combination"]["case"]
                .as_str()
                .unwrap_or_default()
                .into(),
            name,
        ),
        stellen,
        offen,
        grund,
    })
}

pub(crate) fn suchen(a: &Auftrag, t: &Körper) -> R<Vorschlag> {
    let Some(vorlage) = &a.stand.betonwand else {
        return Ok(Vorschlag::offen(t, WAND, "Wandangaben fehlen."));
    };
    // Mehrere Abschnitte derselben Wand erhalten dieselbe Bewehrung.
    let abschnitte: Vec<usize> = (0..vorlage.waende.len())
        .filter(|&i| vorlage.waende[i].id == t.id)
        .collect();
    let groesst = |j: usize| {
        abschnitte
            .iter()
            .flat_map(|&i| vorlage.waende[i].stahl.iter().map(move |s| s[j].d))
            .fold(0., f64::max)
    };
    let referenz = [groesst(0), groesst(1)];
    let liste = kandidaten(referenz);
    let mut s = a.stand.system.clone();
    // Glatte Maße ab der nächsten vollen Stufe.
    let dicke_bei = |stufe: usize| {
        if stufe == 0 {
            t.b
        } else {
            ((t.b / SCHRITT + 1e-6).floor() + stufe as f64) * SCHRITT
        }
    };
    // Die Stäbe mit den geringsten Platzansprüchen. Scheitern sie bei jeder
    // Dicke, fehlt eine Angabe. Dann sofort melden.
    let mut fehlt = None;
    let brauchbar = (0..=DICKEN).any(|stufe| {
        let dicke = dicke_bei(stufe);
        for x in s.teile.iter_mut().filter(|x| x.id == t.id) {
            x.b = dicke;
        }
        let mut e = vorlage.clone();
        for &i in &abschnitte {
            let w = &mut e.waende[i];
            w.stahl = [[Stab {
                d: STAEBE[0],
                s: ABSTAND[0],
            }; 2]; 2];
            w.rand = w.rand.max(dicke);
        }
        abschnitte.iter().all(|&i| {
            let r = e.waende[i].basis(&e, &s, a.run).map(|_| ());
            r.map_err(|x| fehlt.get_or_insert(x).len()).is_ok()
        })
    });
    if !brauchbar {
        return Ok(Vorschlag::offen(
            t,
            WAND,
            fehlt.unwrap_or_else(|| "Wandangaben prüfen.".into()),
        ));
    }
    let mut geprueft = 0;
    let mut laeufe = 0;
    let mut gruende = BTreeSet::new();
    let mut beste: Option<(f64, (String, String))> = None;
    for stufe in 0..=DICKEN {
        let dicke = dicke_bei(stufe);
        for x in s.teile.iter_mut().filter(|x| x.id == t.id) {
            x.b = dicke;
        }
        let mut stellen: Vec<(usize, [f64; 8], String)> = vec![];
        'kandidat: for k in &liste {
            geprueft += 1;
            let mut e = vorlage.clone();
            for &i in &abschnitte {
                let w = &mut e.waende[i];
                w.stahl = [[k.waagerecht, k.senkrecht]; 2];
                w.rand = w.rand.max(dicke);
                w.stand.clear();
            }
            for &i in &abschnitte {
                if let Err(x) = e.waende[i].basis(&e, &s, a.run) {
                    gruende.insert(x);
                    continue 'kandidat;
                }
            }
            // Bekannte kritische Stellen zuerst, mit demselben Einzelnachweis.
            if let Some(n) = stellen
                .iter()
                .position(|(i, p, art)| !e.waende[*i].punkt(&e, 1000. * dicke, *p, art))
            {
                stellen[..=n].rotate_right(1);
                continue;
            }
            if laeufe >= LAEUFE {
                gruende.insert(format!(
                    "Suche nach {LAEUFE} vollständigen Nachweisen beendet. Dicke oder Bewehrung von Hand eingrenzen."
                ));
                return Ok(erfolglos(t, WAND, geprueft, beste, gruende));
            }
            laeufe += 1;
            let mut funde = vec![];
            for &i in &abschnitte {
                // Nur für die Rechnung. Der Vorschlag selbst bleibt unbestätigt.
                let mut w = e.waende[i].clone();
                w.stand = w.key(&e, a.run);
                let fund = w
                    .rechnen_mit(&e, &s, a.run, Some((a.netz, a.lauf)), &a.stand.system)
                    .and_then(|r| auswerten(&r));
                match fund {
                    Ok(f) => {
                        stellen.extend(f.stellen.iter().map(|(p, art)| (i, *p, art.clone())));
                        funde.push(f);
                    }
                    Err(x) => {
                        gruende.insert(x);
                        continue 'kandidat;
                    }
                }
            }
            let Some(f) = funde.iter().max_by(|x, y| x.eta.total_cmp(&y.eta)) else {
                continue;
            };
            if beste.as_ref().is_none_or(|b| f.eta < b.0) {
                beste = Some((f.eta, f.ort.clone()));
            }
            if let Some(x) = funde.iter().find_map(|f| f.grund.as_ref()) {
                gruende.insert(x.clone());
                continue;
            }
            let koerper = s.teile.iter().find(|x| x.id == t.id).ok_or("Wand fehlt")?;
            let feuer = brandlage(
                a,
                &s,
                koerper,
                &e.waende[abschnitte[0]],
                vorlage,
                abschnitte[0],
            )?;
            if !feuer.fehler.is_empty() {
                gruende.extend(feuer.fehler);
                continue;
            }
            let mut offen: BTreeSet<String> = funde.iter().flat_map(|f| f.offen.clone()).collect();
            offen.extend(feuer.offen);
            if k.beleg || stufe > 0 {
                offen.insert(format!(
                    "Die Rissbewehrung der Vorlage gilt für {} mm Dicke und Stäbe bis Ø {} / {}. Für {} mm und Ø {} / {} neu belegen.",
                    mm(1000. * t.b), mm(referenz[0]), mm(referenz[1]),
                    mm(1000. * dicke), mm(k.waagerecht.d), mm(k.senkrecht.d)
                ));
            }
            let text = |x: Stab| format!("Ø {} / {}", mm(x.d), mm(x.s));
            let bisher = |j: usize| {
                let v: BTreeSet<String> = abschnitte
                    .iter()
                    .flat_map(|&i| vorlage.waende[i].stahl.iter().map(move |s| text(s[j])))
                    .collect();
                v.into_iter().collect::<Vec<_>>().join(" · ")
            };
            let mut angaben = vec![
                angabe("Wanddicke", mm(1000. * t.b), mm(1000. * dicke), "mm", true),
                angabe(
                    "Senkrecht je Seite",
                    bisher(1),
                    text(k.senkrecht),
                    "mm",
                    false,
                ),
                angabe(
                    "Waagerecht je Seite",
                    bisher(0),
                    text(k.waagerecht),
                    "mm",
                    false,
                ),
            ];
            let alt = vorlage.waende[abschnitte[0]].rand;
            if alt < dicke {
                angaben.push(angabe(
                    "Breite der Randzone",
                    mm(1000. * alt),
                    mm(1000. * dicke),
                    "mm",
                    false,
                ));
            }
            let mut quellen = vec![
                REIHE.into(),
                RASTER.into(),
                format!(
                    "Regelwerte und Mindestdicke aus der Wandangabe · {} · {}",
                    vorlage.norm, vorlage.quelle
                ),
            ];
            quellen.extend(feuer.grenzen.iter().map(|x| grenze(x)));
            quellen.push(grenze(
                "Anschlüsse, Verankerung, Randbereiche und Gesamtstabilität gesondert.",
            ));
            if stufe > 0 {
                quellen.push(NEULAUF.into());
            }
            let ausnutzung = Some(f.eta);
            let massgebend = Some(f.ort.clone());
            e.waende.retain(|w| w.id == t.id);
            return Ok(Vorschlag {
                bauteil: t.id.clone(),
                nachweis: WAND,
                angaben,
                ausnutzung,
                massgebend,
                geprueft,
                quellen,
                offen: offen.into_iter().collect(),
                eingabe: json!(e),
            });
        }
    }
    Ok(erfolglos(t, WAND, geprueft, beste, gruende))
}

/// Senkrechte Stäbe eines Meterstreifens für den Brandnachweis.
fn brandlage(
    a: &Auftrag,
    s: &System,
    t: &Körper,
    w: &Wand,
    vorlage: &Eingabe,
    i: usize,
) -> R<crate::bemessung::beton::Brand> {
    let h = 1000. * t.b;
    let v = w.stahl[0][1];
    let stahl = [w.lage(0, 1), h - w.lage(1, 1)]
        .map(|y| crate::betonbrand::Reihe {
            n: (1000. / v.s).floor() as u32,
            d: v.d,
            x: v.s / 2.,
            y,
            teilung: v.s,
        })
        .into();
    let neu = Brandstahl {
        deckung: w.decke[0].min(w.decke[1]),
        buegel: 0.,
        stahl,
        geaendert: w.stahl != vorlage.waende[i].stahl
            || (t.b
                - a.stand
                    .system
                    .teile
                    .iter()
                    .find(|x| x.id == t.id)
                    .map_or(0., |x| x.b))
            .abs()
                > 1e-9,
    };
    let mut r = brand(a, s, a.netz, t, &neu)?;
    if w.decke[0] != w.decke[1] && r.eingabe.is_some() {
        r.offen
            .push("Brand · Bei ungleicher Betondeckung die beflammte Wandseite zuordnen.".into());
    }
    Ok(r)
}

#[cfg(test)]
#[path = "wand_tests.rs"]
mod tests;
