//! LIVE-05 · Zugang des Überschlags zum Stahlbetonträger.
//!
//! Biegung kommt aus der Tragkurve [`Q::grenze`], der Schub aus
//! [`Balken::trag`]. Beton und Bewehrung sind feste Startannahmen. Es entsteht
//! nie ein Nachweis und kein bestätigter Stand.
use super::*;
use crate::ueberschlag::stab::Stab;
use bewehrung::ueberschlag::grenzschlankheit;

const FCK: f64 = 25.;
const FCTM: f64 = 2.6;
const DECKUNG: f64 = 25.;
const BUEGEL: f64 = 10.;
/// Längsstäbe unten und oben in mm.
const PHI: [f64; 2] = [20., 16.];
/// Lichter Stababstand in mm, Größtkorn 16 mm und 5 mm.
const LICHT: f64 = 21.;
const BEMESSUNG: [f64; 2] = [1.35, 1.5];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Werte {
    pub biegung: f64,
    pub querkraft: f64,
    pub schlankheit: f64,
}

fn vorlage(b_mm: f64, h_mm: f64) -> Balken {
    let unten = ((b_mm - 2. * (DECKUNG + BUEGEL) + LICHT) / (PHI[0] + LICHT)).floor();
    let rand = DECKUNG + BUEGEL + PHI[0] / 2.;
    let d = h_mm - rand;
    let cv = DECKUNG + BUEGEL;
    Balken {
        fck: FCK,
        fctm: FCTM,
        fcteff: FCTM,
        fctd: 0.85 * 1.8 / 1.5,
        acc: 0.85,
        gc: 1.5,
        fyk: 500.,
        gs: 1.15,
        anzahl: [unten.max(2.) as usize, 2],
        phi: PHI,
        deckung: DECKUNG,
        buegel: BUEGEL,
        abstand: 100.,
        rho_w: 0.16 * FCTM / 500.,
        // Druckranddeckung nach DIN EN 1992-1-1/NA zu 6.2.3 (1).
        z: (0.9 * d).min(d - cv - cv.min(30.)),
        cot: 1.2,
        nu: 0.75,
        tef: 2. * rand,
        anker: [1.; 2],
        linie: [1.; 2],
        verbund: [1.; 2],
        mind_l: 10.,
        ..Default::default()
    }
}

/// Bemisst ein Feld mit zwei Auflagern samt Überständen. Maße in m.
pub(crate) fn balken(b: f64, h: f64, feld: &Stab) -> R<Werte> {
    let (b_mm, h_mm) = (b * 1000., h * 1000.);
    let r = vorlage(b_mm, h_mm);
    if b_mm < 150. || r.z <= 0. {
        return Err("Der Querschnitt ist für einen Stahlbetonträger zu klein.".into());
    }
    let q = Q::neu(
        &Körper {
            b,
            h,
            e_gpa: 31.,
            ..Default::default()
        },
        &r,
    );
    // Zug unten ist im Kern ein negatives Moment.
    let widerstand = [q.grenze(0., false)?.my.abs(), q.grenze(0., true)?.my.abs()];
    let (mut moment, mut quer) = ([0_f64; 2], 0_f64);
    for stab in [feld.clone(), feld.ohne_ueberstand()] {
        for a in stab.verlauf(BEMESSUNG) {
            let null = a.v[0] / (a.v[0] - a.v[1]);
            for t in [0., 1., if null.is_finite() { null.clamp(0., 1.) } else { 0. }] {
                let [v, m] = a.wert(t);
                moment[usize::from(m < 0.)] = moment[usize::from(m < 0.)].max(m.abs());
                quer = quer.max(v.abs());
            }
        }
    }
    let biegung = [moment[0] / widerstand[0], moment[1] / widerstand[1]];
    // Schub ist linear in V. Mit 1 kN bleibt die Tragkurve sicher im Bereich.
    let probe = stabschnitt::Probe {
        x_m: 1.,
        element_index: 0,
        side: "right",
        values: [0., 0., 1., 0., 0., 0.],
    };
    let (_, aus) = r.trag(&q, &probe, true)?;
    let wert = |name: &str| {
        aus["shear"][name]
            .as_f64()
            .ok_or_else(|| "Der Schubwiderstand fehlt.".to_owned())
    };
    let schub = wert("interaction")?.max(wert("shearBothLegs")? / 2. / wert("AswPerLeg")?);
    let mut schlankheit = 0_f64;
    let [x0, x1] = [feld.lager[0], feld.lager[1]];
    for (l, k, lage) in [(x1 - x0, 1., 0), (x0, 0.4, 1), (feld.laenge - x1, 0.4, 1)] {
        let d = h_mm - q.c[lage];
        let stahl = q.bars[lage] * biegung[lage] / b;
        schlankheit = schlankheit.max(l * 1000. / d / grenzschlankheit(k, stahl, d));
    }
    Ok(Werte {
        biegung: biegung[0].max(biegung[1]),
        querkraft: quer * schub,
        schlankheit,
    })
}
