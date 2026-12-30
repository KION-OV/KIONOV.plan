//! STR-05 · Übergibt die Schnittgrößen an die vorhandenen Nachweise.
//!
//! Träger gehen Feld für Feld mit ihren Lasten und Endmomenten in den
//! Überschlag. Vorher wird verglichen, ob daraus derselbe Verlauf entsteht wie
//! im Rechenkern. Stützen gehen mit Normalkraft und Biegung hinein.
use super::{
    rechnung::{Verlauf, GLEICH},
    Modell, Nachweis, Zustand, GEBRAUCH, P2, TRAGFAEHIGKEIT,
};
use crate::{
    holzbau::ueberschlag::Dauerlast,
    plan::{Bauteil, Plan},
    ueberschlag::{
        bauteile::{bemessen, grundwert, stuetze_mit_biegung, LAST_FEHLT},
        stab::Stab as Feld,
        Ergebnis, GAMMA,
    },
};

/// Bis hierher in kN und kNm bleiben Nebenwirkungen unerwähnt.
const GERING: f64 = 0.5;

pub(super) fn ergaenzen(m: &mut Modell, p: &Plan, u: &Ergebnis) {
    let dauer = u.dauer.get(&m.geschoss).copied().unwrap_or(Dauerlast { kurz: false, psi2: 0.6 });
    let mut aus = vec![];
    if let Zustand::Gerechnet(w) = &m.zustand {
        for token in m.bauteile() {
            let (Some(i), Some(v)) = (p.index(token), w.verlaeufe.get(token)) else { continue };
            let t = &p.teile[i];
            aus.push(match m.auflagerstellen.get(token) {
                Some(lager) => traeger(t, m, v, lager, dauer),
                None => stuetze(t, m, v),
            });
        }
    }
    if let Zustand::Gerechnet(w) = &mut m.zustand {
        w.nachweise = aus;
    }
}

fn stuetze(t: &Bauteil, m: &Modell, v: &Verlauf) -> Nachweis {
    let fuss = v.stationen.first().map_or([0.; 2], |s| [-s.werte[0].n, -s.werte[1].n]);
    let moment: P2 = std::array::from_fn(|i| v.groesster(TRAGFAEHIGKEIT, |s| s.m[i])[1].abs());
    let mut wert = stuetze_mit_biegung(t, fuss, moment, m.last_fehlt);
    if m.verschieblich && wert.offen.is_none() {
        wert.auslastung = None;
        wert.reicht = None;
        wert.offen = Some("Die Decke hält dieses Geschoss nicht. Das Ausknicken mit seitlicher Verschiebung prüft der Überschlag nicht.".into());
    }
    let mut hinweise = vec![];
    if moment.iter().any(|m| *m > GERING) && wert.auslastung.is_some() {
        hinweise.push("Der Nachweis enthält die Biegung aus dem Stabmodell.".to_owned());
    }
    let quer = (0..2).map(|i| v.groesster(TRAGFAEHIGKEIT, |s| s.v[i])[1].abs()).fold(0., f64::max);
    if quer > 10. * GERING {
        hinweise.push(format!("Die Querkraft von {} kN ist im Nachweis nicht enthalten.", zahl(quer)));
    }
    Nachweis { wert, hinweise }
}
fn zahl(x: f64) -> String {
    format!("{x:.1}").replace('.', ",")
}

fn traeger(t: &Bauteil, m: &Modell, v: &Verlauf, lager: &[f64], dauer: Dauerlast) -> Nachweis {
    let mut wert = grundwert(t, false);
    let mut hinweise = vec![];
    let neben = [
        ("Normalkraft", "kN", v.groesster(TRAGFAEHIGKEIT, |s| s.n)[1]),
        ("Biegung zur Seite", "kNm", v.groesster(TRAGFAEHIGKEIT, |s| s.m[1])[1]),
        ("Torsion", "kNm", v.groesster(TRAGFAEHIGKEIT, |s| s.t)[1]),
    ];
    for (name, einheit, x) in neben {
        if x.abs() > GERING {
            hinweise.push(format!("{name} bis {} {einheit} ist im Nachweis nicht enthalten.", zahl(x.abs())));
        }
    }
    let felder = felder(m, &t.token, v, lager);
    for f in &felder {
        let last = f.last();
        wert.last += GAMMA[0] * last[0] + GAMMA[1] * last[1];
        wert.laenge = wert.laenge.max(f.spannweite());
    }
    if felder.is_empty() {
        wert.laenge = v.laenge();
        wert.offen = Some("Für einen Kragträger mit nur einem Auflager gibt es keinen Überschlag.".into());
    } else if m.last_fehlt {
        wert.offen = Some(LAST_FEHLT.into());
    } else if !stimmt(&felder, v, lager) {
        wert.offen = Some("Die Schnittgrößen lassen sich nicht vollständig an den Nachweis übergeben.".into());
    } else {
        bemessen(t, &felder, dauer, &mut wert);
    }
    Nachweis { wert, hinweise }
}

/// Zerlegt den Träger an den Auflagern. Überstände gehören zum Endfeld.
pub(super) fn felder(m: &Modell, token: &str, v: &Verlauf, lager: &[f64]) -> Vec<Feld> {
    let laenge = v.laenge();
    let n = lager.len();
    // Streckenlasten laufen über den ganzen Träger, ein Stab genügt.
    let erster = m.staebe.iter().find(|s| s.bauteil == token).map_or("", |s| &s.id);
    let mut strecke = [0.; 2];
    for l in m.lasten.iter().filter(|l| l.punkt.is_none() && l.stab == erster) {
        strecke[usize::from(l.veraenderlich)] -= l.wert[2];
    }
    // G und Q unmittelbar neben einer Stelle, außerhalb des Trägers null.
    let ufer = |x: f64, davor: bool, wert: fn(&super::Schnitt) -> f64| -> P2 {
        if davor && x < GLEICH || !davor && x > laenge - GLEICH {
            return [0.; 2];
        }
        v.ufer(x, davor).map_or([0.; 2], |s| [wert(&s.werte[0]), wert(&s.werte[1])])
    };
    let sprung = |x: f64, wert: fn(&super::Schnitt) -> f64| -> P2 {
        let (a, b) = (ufer(x, true, wert), ufer(x, false, wert));
        [b[0] - a[0], b[1] - a[1]]
    };
    let mut knoten: Vec<f64> = vec![];
    for s in &v.stationen {
        let innen = knoten.last().is_none_or(|k| s.x - k > GLEICH);
        let doppelt = v.stationen.iter().filter(|q| (q.x - s.x).abs() < GLEICH).count() > 1;
        if innen && (doppelt || s.x < GLEICH || s.x > laenge - GLEICH) {
            knoten.push(s.x);
        }
    }
    (1..n)
        .map(|i| {
            let (a, b) = (lager[i - 1], lager[i]);
            let von = if i == 1 { 0. } else { a };
            let bis = if i + 1 == n { laenge } else { b };
            let einzeln = knoten
                .iter()
                .filter(|&&x| x > von - GLEICH && x < bis + GLEICH)
                .filter(|&&x| lager.iter().all(|l| (l - x).abs() > GLEICH))
                .map(|&x| (x - von, sprung(x, |s| s.v[0]).map(|v| -v)))
                .filter(|(_, p)| p.iter().any(|p| p.abs() > 1e-6))
                .collect();
            // Ohne Überstand beginnt und endet das Feld mit seinem Endmoment.
            let links = if von < a { sprung(a, |s| s.m[0]) } else { ufer(a, false, |s| s.m[0]) };
            let rechts = if bis > b { sprung(b, |s| s.m[0]).map(|m| -m) } else { ufer(b, true, |s| s.m[0]) };
            Feld {
                laenge: bis - von,
                lager: vec![a - von, b - von],
                strecken: vec![([0., bis - von], strecke)],
                einzeln,
                rand: [links, rechts],
            }
        })
        .collect()
}
/// Vergleicht Querkraft und Moment der Felder mit dem Rechenkern.
pub(super) fn stimmt(felder: &[Feld], v: &Verlauf, lager: &[f64]) -> bool {
    let groesste = |i: fn(&super::Schnitt) -> f64| v.groesster(GEBRAUCH, i)[1].abs();
    let (quer, moment) = (groesste(|s| s.v[0]), groesste(|s| s.m[0]));
    let grenze = |x: f64| 0.05_f64.max(0.002 * x);
    felder.iter().enumerate().all(|(i, f)| {
        let von = if i == 0 { 0. } else { lager[i] };
        f.verlauf([1., 1.]).iter().all(|a| {
            [(a.a, a.wert(0.), false), (a.b, a.wert(1.), true)].into_iter().all(|(x, [q, m], davor)| {
                let Some(s) = v.ufer(von + x, davor) else { return false };
                let ist = s.werte[GEBRAUCH];
                (ist.v[0] - q).abs() <= grenze(quer) && (ist.m[0] - m).abs() <= grenze(moment)
            })
        })
    })
}
