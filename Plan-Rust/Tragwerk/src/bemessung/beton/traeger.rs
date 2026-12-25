//! STR-07: Trägerhöhe, Längsstäbe und Bügel suchen. Jeder Kandidat durchläuft
//! den Balkennachweis mit allen Kombinationen des bestätigten Laufs.
use super::*;
use crate::bemessung::{
    beton::{
        angabe, brand, erfolglos, grenze, mm, stabmass, Brandstahl, LAEUFE, NEULAUF, RASTER, REIHE,
        STAEBE, TRAEGER,
    },
    Auftrag, Vorschlag,
};

const BUEGEL: [f64; 3] = [8., 10., 12.];
const ABSTAND: [f64; 8] = [300., 250., 200., 175., 150., 125., 100., 75.];
const STUECK: std::ops::RangeInclusive<usize> = 2..=10;
const SCHRITT: f64 = 0.05;
const HOEHEN: usize = 10;
/// Hinweise, die der Balkennachweis bei jedem Ergebnis ausgibt.
const FEST: [&str; 2] = [
    "Knoten, tatsächliche Verankerung",
    "Biegelinie relativ zur Stabsehne",
];

#[derive(Clone, Copy)]
struct Kandidat {
    anzahl: [usize; 2],
    phi: [f64; 2],
    buegel: f64,
    abstand: f64,
}
fn kreis(d: f64) -> f64 {
    std::f64::consts::PI * d * d / 4.
}
impl Kandidat {
    fn einsetzen(&self, b: &mut Balken) {
        b.anzahl = self.anzahl;
        b.phi = self.phi;
        b.buegel = self.buegel;
        b.abstand = self.abstand;
        b.stand.clear();
    }
    fn laengs(&self, i: usize) -> f64 {
        self.anzahl[i] as f64 * kreis(self.phi[i])
    }
    /// Stahlvolumen je Länge in mm². Bügel mit mittlerem Umfang.
    fn stahl(&self, bw: f64, h: f64, deckung: f64) -> f64 {
        let umfang = 2. * (bw + h) - 8. * (deckung + self.buegel / 2.);
        self.laengs(0) + self.laengs(1) + kreis(self.buegel) * umfang / self.abstand
    }
    fn gruppe(&self) -> [usize; 5] {
        let z = |x: f64| x as usize;
        [
            self.anzahl[0],
            z(self.phi[0]),
            self.anzahl[1],
            z(self.phi[1]),
            z(self.buegel),
        ]
    }
}
fn kandidaten(bw: f64, h: f64, deckung: f64) -> Vec<Kandidat> {
    let lagen: Vec<_> = STAEBE
        .iter()
        .filter(|d| **d >= 12.)
        .flat_map(|&d| STUECK.map(move |n| (n, d)))
        .collect();
    let mut v = vec![];
    for &(n0, d0) in &lagen {
        for &(n1, d1) in &lagen {
            for buegel in BUEGEL {
                for abstand in ABSTAND {
                    let k = Kandidat {
                        anzahl: [n0, n1],
                        phi: [d0, d1],
                        buegel,
                        abstand,
                    };
                    v.push((k.stahl(bw, h, deckung), n0 + n1, k));
                }
            }
        }
    }
    v.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    v.into_iter().map(|x| x.2).collect()
}

/// Bekannte ungenügende Stelle: ein Schnitt oder die ganze Biegelinie.
#[derive(Clone, Copy, PartialEq)]
struct Stelle {
    fall: usize,
    schnitt: Option<usize>,
}
/// Vorprüfung mit denselben Einzelnachweisen. Sie sortiert nur aus. Für die
/// Zusage zählt immer der vollständige Lauf.
fn genuegt(
    b: &Balken,
    q: &Q,
    de: bool,
    laenge: f64,
    f: &stabschnitt::Fall,
    art: &str,
    schnitt: Option<usize>,
) -> bool {
    let lang = art == "SLS_QP";
    let Some(i) = schnitt else {
        let linie: Option<Vec<_>> = f
            .samples
            .iter()
            .map(|p| {
                let x = q.dienst(b, p.values[0], p.values[4], lang, de).ok()?;
                Some((p.x_m * 1000., x.k))
            })
            .collect();
        return linie.is_some_and(|l| {
            nachweis::biegelinie(&l, laenge * 1000.)
                .iter()
                .all(|w| w.abs() <= b.grenze[usize::from(lang)])
        });
    };
    let p = &f.samples[i];
    if art == "ULS_STR" {
        let ende = p.x_m <= 1e-8 || (laenge - p.x_m).abs() <= 1e-8;
        return b.trag(q, p, de).is_ok_and(|(eta, u)| {
            eta <= 1.
                && (!ende
                    || u["anchorage"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .all(|a| a["ratio"].as_f64().is_some_and(|r| r <= 1.)))
        });
    }
    q.dienst(b, p.values[0], p.values[4], lang, de)
        .is_ok_and(|x| {
            x.druck <= b.spann[usize::from(lang)] * b.fck
                && (0..2).all(|i| x.sigma[i].abs() <= b.spann[2] * b.fyk && x.wk[i] <= b.wmax)
        })
}

/// Größter Bedarf aus dem Momentengleichgewicht um den Druckrand in Nmm, je
/// Zugseite unten und oben. Eine reine Gleichgewichtsschranke: Betondruck
/// wirkt um den Druckrand nie günstig.
fn randmoment(serie: &[stabschnitt::Fall], arten: &[&str], h: f64, y: f64) -> [f64; 2] {
    let mut max = [0f64; 2];
    for (f, _) in serie.iter().zip(arten).filter(|x| *x.1 == "ULS_STR") {
        for p in &f.samples {
            let [n, m] = [p.values[0] * 1e3, p.values[4] * 1e6];
            max[0] = max[0].max(-m + n * (h - y));
            max[1] = max[1].max(m + n * y);
        }
    }
    max
}
fn gleichgewicht(k: &Kandidat, bedarf: [f64; 2], fyd: f64, deckung: f64, h: f64) -> bool {
    let c = k.phi.map(|d| deckung + k.buegel + d / 2.);
    let kraft = [0, 1].map(|i| k.laengs(i) * fyd);
    (0..2).all(|i| kraft[i] * (h - c[i]) + kraft[1 - i] * c[1 - i] >= bedarf[i])
}

struct Befund {
    eta: f64,
    ort: (String, String),
    /// Mindestlängsstahl je Lage und größter Bügelbedarf je Schenkel.
    mindest: [f64; 2],
    schub: f64,
    stellen: Vec<Stelle>,
    grund: Option<String>,
    offen: BTreeSet<String>,
}
fn einzelnachweis(c: &Value, art: &str) -> String {
    let mut bester = (-1f64, String::from("Balkennachweis"));
    let mut merke = |wert: Option<f64>, name: &str| {
        if let Some(x) = wert.filter(|x| *x > bester.0) {
            bester = (x, name.into());
        }
    };
    if art != "ULS_STR" {
        return "Spannung oder Rissbreite im Gebrauchszustand".into();
    }
    let s = &c["shear"];
    merke(
        s["interaction"].as_f64(),
        "Druckstrebe aus Querkraft und Torsion",
    );
    merke(
        s["requiredPerLeg"]
            .as_f64()
            .zip(s["AswPerLeg"].as_f64())
            .map(|(a, b)| a / b),
        "Bügelbewehrung",
    );
    for z in c["longitudinalChecks"].as_array().into_iter().flatten() {
        merke(z["ratio"].as_f64(), "Biegung mit Zugkraftdeckung");
    }
    for z in c["anchorage"].as_array().into_iter().flatten() {
        merke(z["ratio"].as_f64(), "Verankerung am Auflager");
    }
    merke(c["flange"]["ratio"].as_f64(), "Gurtanschluss");
    bester.1
}
fn auswerten(r: &Value) -> R<Befund> {
    let eta = r["maxRatio"].as_f64().ok_or("Keine endliche Ausnutzung")?;
    let g = &r["governing"];
    let faelle = r["cases"].as_array().ok_or("Fallergebnisse fehlen")?;
    let fall = g["case"].as_str().unwrap_or("alle Fälle").to_owned();
    let art = g["kind"].as_str().unwrap_or_default();
    let durch = faelle.iter().any(|c| {
        c["case"] == g["case"] && c["deflection"]["ratio"].as_f64().is_some_and(|x| x == eta)
    });
    let name = if let Some(x) = g["detail"].as_str() {
        x.to_owned()
    } else if durch {
        "Durchbiegung zur Stabsehne".into()
    } else {
        einzelnachweis(&g["station"]["check"], art)
    };
    let mut stellen = vec![];
    let mut grund = None;
    let mut schub = 0f64;
    for (i, c) in faelle.iter().enumerate() {
        for x in c["samples"].as_array().into_iter().flatten() {
            schub = schub.max(
                x["check"]["shear"]["requiredPerLeg"]
                    .as_f64()
                    .unwrap_or_default(),
            );
        }
        let linie = c["deflection"]["ratio"].as_f64().unwrap_or_default();
        if linie > 1. {
            stellen.push(Stelle {
                fall: i,
                schnitt: None,
            });
        }
        if c["peak"].as_f64().is_some_and(|p| p > 1. && p > linie) {
            if let Some(j) = c["criticalSample"].as_u64() {
                stellen.push(Stelle {
                    fall: i,
                    schnitt: Some(j as usize),
                });
            }
        }
        if let Some(x) = c["issues"].as_array().and_then(|a| a.first()?.as_str()) {
            grund = Some(x.to_owned());
        }
    }
    if grund.is_none() && (r["exceeded"] == true || eta > 1.) {
        grund = Some(format!("Überschritten · {name}"));
    }
    let offen: BTreeSet<String> = r["open"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| x.as_str().map(str::to_owned))
        .collect();
    if grund.is_none() && r["blockedCases"] == true {
        grund = offen
            .iter()
            .find(|x| x.ends_with("fehlt"))
            .cloned()
            .or_else(|| Some("Unvollständige Fallauswertung".into()));
    }
    Ok(Befund {
        eta,
        ort: (fall, name),
        mindest: [0, 1].map(|i| r["AsMin"][i].as_f64().unwrap_or_default()),
        schub,
        stellen,
        grund,
        offen,
    })
}

pub(crate) fn suchen(a: &Auftrag, t: &Körper) -> R<Vorschlag> {
    let Some(vorlage) = &a.stand.betontraeger else {
        return Ok(Vorschlag::offen(t, TRAEGER, FEHLT));
    };
    let Some(stelle) = vorlage.traeger.iter().position(|b| b.id == t.id) else {
        return Ok(Vorschlag::offen(t, TRAEGER, FEHLT));
    };
    let alt = &vorlage.traeger[stelle];
    if alt.raum.is_some() {
        return Ok(Vorschlag::offen(
            t,
            TRAEGER,
            "Räumlicher Bewehrungskorb mit eigenen Stablagen. Diese Lagen von Hand festlegen.",
        ));
    }
    let mut e = vorlage.clone();
    let mut s = a.stand.system.clone();
    let mut m = a.netz.clone();
    let ids: Vec<_> = (0..m.staebe.len())
        .filter(|&i| m.staebe[i].4 == t.id)
        .collect();
    // Schnittgrößen einmal lesen. Sie hängen nicht vom Kandidaten ab.
    let serie = match stabschnitt::auswerten(t, a.netz, a.lauf, &ids) {
        Ok(x) => x,
        Err(x) => return Ok(Vorschlag::offen(t, TRAEGER, x)),
    };
    let arten: Vec<&str> = serie
        .cases
        .iter()
        .map(|f| {
            m.design
                .iter()
                .find(|d| d.case == f.case)
                .map_or("", |d| d.kind)
        })
        .collect();
    let [p0, p1] = t.punkte.ok_or("Achse fehlt")?;
    let laenge = norm(minus(p1, p0));
    let de = vorlage.land == "DE";
    let steg = t.beton_gurt.as_ref().map_or(t.b, |g| g.steg_m);
    // Beim T-Profil gehören Querschnittswerte und Mitwirkung zum Beleg.
    let stufen = if t.beton_gurt.is_some() { 0 } else { HOEHEN };
    let hoehe = |stufe: usize| {
        if stufe == 0 {
            t.h
        } else {
            ((t.h / SCHRITT + 1e-6).floor() + stufe as f64) * SCHRITT
        }
    };
    // Der Korb mit den geringsten Platzansprüchen. Scheitert er bei jeder
    // Höhe, fehlt eine Angabe. Dann sofort melden.
    Kandidat {
        anzahl: [2; 2],
        phi: [12.; 2],
        buegel: BUEGEL[0],
        abstand: ABSTAND[ABSTAND.len() - 1],
    }
    .einsetzen(&mut e.traeger[stelle]);
    let mut fehlt = None;
    let brauchbar = (0..=stufen).any(|i| {
        let mut probe = s.clone();
        for x in probe.teile.iter_mut().filter(|x| x.id == t.id) {
            x.h = hoehe(i);
        }
        let r = e.traeger[stelle].basis(&e, &probe).map(|_| ());
        r.map_err(|x| fehlt.get_or_insert(x).len()).is_ok()
    });
    if !brauchbar {
        return Ok(Vorschlag::offen(
            t,
            TRAEGER,
            fehlt.unwrap_or_else(|| FEHLT.into()),
        ));
    }
    let mut geprueft = 0;
    let mut laeufe = 0;
    let mut gruende = BTreeSet::new();
    let mut beste: Option<(f64, (String, String))> = None;
    for stufe in 0..=stufen {
        let h = hoehe(stufe);
        if stufe > 0 {
            stabmass(&mut s, &mut m, &t.id, t.b, h);
        }
        let mut mindest = [0.; 2];
        let mut schub = 0f64;
        let mut stellen: Vec<Stelle> = vec![];
        let schwerpunkt = {
            let x = s
                .teile
                .iter()
                .find(|x| x.id == t.id)
                .ok_or("Träger fehlt")?;
            Q::neu(x, alt).y
        };
        let bedarf = randmoment(&serie.cases, &arten, 1000. * h, schwerpunkt);
        let mut ungenuegend = BTreeSet::<[usize; 5]>::new();
        for k in kandidaten(1000. * steg, 1000. * h, alt.deckung) {
            geprueft += 1;
            // Untergrenzen aus dem ersten vollständigen Lauf dieser Höhe. Sie
            // hängen dort nicht von der gewählten Bewehrung ab.
            if (0..2).any(|i| k.laengs(i) < mindest[i])
                || kreis(k.buegel) / k.abstand < schub
                || ungenuegend.contains(&k.gruppe())
                || !gleichgewicht(&k, bedarf, alt.fyk / alt.gs, alt.deckung, 1000. * h)
            {
                continue;
            }
            k.einsetzen(&mut e.traeger[stelle]);
            let b = &e.traeger[stelle];
            let q = match b.basis(&e, &s) {
                Ok((_, q)) => q,
                Err(x) => {
                    gruende.insert(x);
                    continue;
                }
            };
            let pruefe = |b: &Balken, z: &Stelle| {
                let i = z.fall;
                genuegt(b, &q, de, laenge, &serie.cases[i], arten[i], z.schnitt)
            };
            if let Some(n) = stellen.iter().position(|z| !pruefe(b, z)) {
                stellen[..=n].rotate_right(1);
                // Der Bügelabstand wirkt nur auf den Bügelnachweis. Reicht auch
                // der engste nicht, scheidet diese Längsbewehrung ganz aus.
                let mut eng = b.clone();
                eng.abstand = ABSTAND[ABSTAND.len() - 1];
                if stellen.iter().any(|z| !pruefe(&eng, z)) {
                    ungenuegend.insert(k.gruppe());
                }
                continue;
            }
            if laeufe >= LAEUFE {
                gruende.insert(format!(
                    "Suche nach {LAEUFE} vollständigen Nachweisen beendet. Höhe oder Bewehrung von Hand eingrenzen."
                ));
                return Ok(erfolglos(t, TRAEGER, geprueft, beste, gruende));
            }
            laeufe += 1;
            let f = match b.rechnen(&e, &s, &m, a.lauf).and_then(|r| auswerten(&r)) {
                Ok(f) => f,
                Err(x) => {
                    gruende.insert(x);
                    continue;
                }
            };
            for i in 0..2 {
                mindest[i] = f.mindest[i];
            }
            schub = f.schub;
            for z in f.stellen {
                if !stellen.contains(&z) {
                    stellen.push(z);
                }
            }
            if beste.as_ref().is_none_or(|b| f.eta < b.0) {
                beste = Some((f.eta, f.ort.clone()));
            }
            if let Some(x) = f.grund {
                gruende.insert(x);
                continue;
            }
            let koerper = s
                .teile
                .iter()
                .find(|x| x.id == t.id)
                .ok_or("Träger fehlt")?;
            // Stabachsen und Bügel müssen sich im Querschnitt auslegen lassen.
            if let Err(x) = e.raumkorb(koerper, "") {
                gruende.insert(x);
                continue;
            }
            let geaendert =
                stufe > 0 || alt.anzahl != k.anzahl || alt.phi != k.phi || alt.buegel != k.buegel;
            let c = b.deckung + b.buegel + k.phi[0] / 2.;
            let feuer = brand(
                a,
                &s,
                &m,
                koerper,
                &Brandstahl {
                    deckung: b.deckung,
                    buegel: b.buegel,
                    stahl: vec![crate::betonbrand::Reihe {
                        n: k.anzahl[0] as u32,
                        d: k.phi[0],
                        x: c,
                        y: c,
                        teilung: (q.bw - 2. * c) / (k.anzahl[0] - 1) as f64,
                    }],
                    geaendert,
                },
            )?;
            if !feuer.fehler.is_empty() {
                gruende.extend(feuer.fehler);
                continue;
            }
            let fest = |x: &str| FEST.iter().any(|a| x.starts_with(a));
            let mut offen: Vec<String> = f.offen.iter().filter(|x| !fest(x)).cloned().collect();
            offen.extend(feuer.offen);
            if stufe > 0 && !de {
                offen.push(format!(
                    "Mindestlängsbewehrung und Schubvorwerte gelten für {} mm Höhe. Für {} mm neu belegen.",
                    mm(1000. * t.h),
                    mm(1000. * h)
                ));
            }
            let lage = |n: usize, d: f64| format!("{n} Ø {}", mm(d));
            let abstand = |d: f64, s: f64| format!("Ø {} / {}", mm(d), mm(s));
            let angaben = vec![
                angabe("Breite", mm(1000. * t.b), mm(1000. * t.b), "mm", true),
                angabe("Höhe", mm(1000. * t.h), mm(1000. * h), "mm", true),
                angabe(
                    "Unten",
                    lage(alt.anzahl[0], alt.phi[0]),
                    lage(k.anzahl[0], k.phi[0]),
                    "mm",
                    false,
                ),
                angabe(
                    "Oben",
                    lage(alt.anzahl[1], alt.phi[1]),
                    lage(k.anzahl[1], k.phi[1]),
                    "mm",
                    false,
                ),
                angabe(
                    "Bügel zweischnittig",
                    abstand(alt.buegel, alt.abstand),
                    abstand(k.buegel, k.abstand),
                    "mm",
                    false,
                ),
            ];
            let mut quellen = vec![
                REIHE.into(),
                RASTER.into(),
                format!(
                    "Regelwerte, Hebelarm und größter Bügelabstand aus der Trägerangabe · {} · {}",
                    vorlage.norm, vorlage.beleg
                ),
            ];
            quellen.extend(f.offen.iter().filter(|x| fest(x)).map(|x| grenze(x)));
            quellen.extend(feuer.grenzen.iter().map(|x| grenze(x)));
            if stufe > 0 {
                quellen.push(NEULAUF.into());
            }
            e.traeger.retain(|b| b.id == t.id);
            return Ok(Vorschlag {
                bauteil: t.id.clone(),
                nachweis: TRAEGER,
                angaben,
                ausnutzung: Some(f.eta),
                massgebend: Some(f.ort),
                geprueft,
                quellen,
                offen,
                eingabe: json!(e),
            });
        }
    }
    Ok(erfolglos(t, TRAEGER, geprueft, beste, gruende))
}
const FEHLT: &str = "Trägerangaben fehlen. Material, Deckung, Verankerung, Kriechen, Grenzwerte und Belege unter Betonträger ergänzen.";

#[cfg(test)]
#[path = "traeger_tests.rs"]
mod tests;
