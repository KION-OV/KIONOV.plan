//! LIVE-05 · Zugang des Überschlags zur Stahlbetonstütze.
//!
//! Gerechnet wird mit dem Verfahren mit Nennkrümmung aus [`Eingabe::fall`].
//! Beton, Bewehrung, Kriechen und Lagerung sind feste Startannahmen. Es
//! entsteht nie ein Nachweis und kein bestätigter Stand.
use super::*;

const FCK: f64 = 25.;
const DECKUNG: f64 = 25.;
const BUEGEL: f64 = 8.;
const STAEBE: [f64; 5] = [16., 20., 25., 28., 32.];

fn vorlage(b_mm: f64, h_mm: f64, laenge: f64) -> Eingabe {
    // Bis 40 cm Seitenlänge genügen Eckstäbe, sonst höchstens 30 cm Abstand.
    let je_seite = |x: f64| {
        if x <= 400. {
            2
        } else {
            ((x - 80.) / 300.).ceil() as usize + 1
        }
    };
    let (ny, nz) = (je_seite(b_mm), je_seite(h_mm));
    let anzahl = (2 * (ny + nz) - 4) as f64;
    let d = STAEBE
        .into_iter()
        .find(|d| anzahl * stahl(*d) >= 0.01 * b_mm * h_mm)
        .unwrap_or(STAEBE[4]);
    let s = (12. * d).min(300.).min(b_mm.min(h_mm));
    Eingabe {
        land: "DE".into(),
        region: "Überschlag".into(),
        regel: "DIN EN 1992-1-1:2011-01 mit NA:2013-04".into(),
        quelle: "Startannahmen des Überschlags".into(),
        annahmen: "Ausgesteiftes Gebäude, Stütze oben und unten gelenkig gehalten".into(),
        fck: FCK,
        fyk: 500.,
        gamma_c: 1.5,
        gamma_s: 1.15,
        alpha: 0.85,
        l0: [laenge; 2],
        phi: [2.; 2],
        korb: Korb {
            ny,
            nz,
            d,
            c: DECKUNG,
            buegel: BUEGEL,
            s,
            s_ende: 0.6 * s,
            abstand_min: 21.,
            innen: None,
        },
        grenzen: Grenzen::de(),
        braced: true,
        ..Default::default()
    }
}

/// STR-05 · Ausnutzung unter der Bemessungslast `n` in kN und den Momenten um
/// die lokalen Achsen y und z in kNm. Zusatzmomente aus Ausmitte und Knicken
/// kommen aus demselben Verfahren.
pub(crate) fn mit_biegung([b, h]: [f64; 2], laenge: f64, n: f64, m: [f64; 2]) -> R<f64> {
    let v = vorlage(b * 1000., h * 1000., laenge);
    let g = v.geometrie(&koerper(b, h, laenge))?;
    let mut z = v.fall(&g, "Überschlag", n.max(1.))?;
    let ort = z.ort(None, "", m[0], m[1]);
    z.merke(ort);
    Ok(z.massgebend.interaktion)
}
fn koerper(b: f64, h: f64, laenge: f64) -> Körper {
    Körper {
        b,
        h,
        rolle: crate::bilanz::Rolle::Tragend,
        punkte: Some([[0.; 3], [0., 0., laenge]]),
        ..Default::default()
    }
}

/// Größte mittige Bemessungslast in kN. Maße und Länge in m.
pub(crate) fn tragkraft(b: f64, h: f64, laenge: f64) -> R<f64> {
    let v = vorlage(b * 1000., h * 1000., laenge);
    let g = v.geometrie(&koerper(b, h, laenge))?;
    let passt = |n: f64| {
        v.fall(&g, "Überschlag", n).is_ok_and(|mut z| {
            let ort = z.ort(None, "", 0., 0.);
            z.merke(ort);
            g.stahl_mm2 >= z.as_min_mm2 && z.massgebend.interaktion <= 1.
        })
    };
    let zentrisch = (g.b_mm * g.h_mm * g.fcd_mpa + g.stahl_mm2 * g.fyd_mpa) / 1000.;
    let (mut lo, mut hi) = (1., zentrisch);
    for _ in 0..24 {
        let n = (lo + hi) / 2.;
        if passt(n) {
            lo = n;
        } else {
            hi = n;
        }
    }
    Ok(lo)
}
