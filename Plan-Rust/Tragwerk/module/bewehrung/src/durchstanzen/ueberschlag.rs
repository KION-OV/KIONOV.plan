//! LIVE-05 · Zugang des Überschlags zum Durchstanzen.
//!
//! Gerechnet wird mit [`rechnen`] und den deutschen Regeln. Beton und obere
//! Bewehrung sind dieselben Startannahmen wie bei der Decke. Es entsteht nie
//! ein Nachweis und kein bestätigter Stand.
use super::*;

/// Zuschlag 1,4 auf vRd,c mit Bügeln, DIN EN 1992-1-1/NA zu 6.4.5 (3).
pub const HOECHSTENS: f64 = 1.4;
/// Kleinste Dicke in m für Durchstanzbewehrung, DIN EN 1992-1-1/NA 9.3.2 (1).
pub const MINDESTDICKE: f64 = 0.20;
/// Lasterhöhungsbeiwert am Wandende, DIN EN 1992-1-1/NA zu 6.4.3 (6).
pub const BETA_WANDENDE: f64 = 1.35;
const STAB: f64 = 10.;
const TEILUNG: f64 = 100.;
const FALL: &str = "Überschlag";

/// Lasteinleitung unter der Decke, Achse und Ringe im Grundriss in m.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stelle {
    pub achse: [f64; 2],
    /// Drehung der ersten Seite gegen die x-Achse in rad.
    pub winkel: f64,
    pub masse_mm: [f64; 2],
    pub rund: bool,
    /// Beiwert β. Ohne Angabe gilt er nach der Lage der Stütze.
    pub beta: Option<f64>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wert {
    /// Innen, Rand oder Ecke.
    pub lage: &'static str,
    /// vEd in N/mm² je kN Last samt β.
    pub je_kn: f64,
    /// Widerstand ohne Durchstanzbewehrung in N/mm².
    pub vrdc: f64,
}
/// Mittlere Nutzhöhe der beiden oberen Lagen in mm.
pub fn nutzhoehe(dicke_mm: f64) -> f64 {
    let rand = crate::flaechenstahl::ueberschlag::RAND_MM;
    dicke_mm - rand - STAB / 2.
}

pub fn pruefen(dicke_mm: f64, ringe: &[Vec<[f64; 2]>], s: &Stelle) -> R<Wert> {
    let (sin, cos) = s.winkel.sin_cos();
    let ringe_mm: Vec<Vec<P>> = ringe
        .iter()
        .map(|r| {
            r.iter()
                .map(|p| {
                    let [x, y] = [(p[0] - s.achse[0]) * 1000., (p[1] - s.achse[1]) * 1000.];
                    [cos * x + sin * y, cos * y - sin * x]
                })
                .collect()
        })
        .collect();
    pruefe_ringe(&ringe_mm)?;
    let innen = crate::flaechenstahl::ueberschlag::RAND_MM;
    let lage = |rand: f64| [STAB, TEILUNG, rand];
    let faelle = [FALL.to_owned()];
    let k = Kontext {
        land: "DE",
        region: FALL,
        dicke_mm,
        ringe_mm: &ringe_mm,
        lagen: [lage(innen), lage(innen + STAB), lage(innen), lage(innen + STAB)],
        faelle: &faelle,
    };
    let as_oben = 1000. * as_mm(STAB) / TEILUNG;
    let mut stuetze = Stuetze {
        name: FALL.into(),
        form: if s.rund { "Kreis" } else { "Rechteck" }.into(),
        cx: s.masse_mm[0],
        cy: s.masse_mm[1],
        as_x: as_oben,
        as_y: as_oben,
        detail: "Obere Lagen durchgehend, Annahme".into(),
        deckung: 20.,
        ..Default::default()
    };
    let d = nutzhoehe(dicke_mm);
    let lage = match Gebiet::neu(&k, &stuetze, d)?.schnitt(2. * d)?.rang {
        0 => "Innen",
        1 => "Rand",
        _ => "Ecke",
    };
    stuetze.lage = lage.into();
    // Mit 1 kN bleibt der Schnitt unter vRd,c, das Ergebnis ist linear.
    stuetze.lasten = vec![Last {
        fall: FALL.into(),
        quelle: "Einheitslast des Überschlags".into(),
        v: 1.,
        mx: Some(0.),
        my: Some(0.),
        q: Some(0.),
        flaeche: 0.,
        // Beiwerte bei annähernd gleichen Stützweiten, NA zu 6.4.3 (6).
        beta: s.beta.unwrap_or(match lage {
            "Innen" => 1.10,
            "Rand" => 1.4,
            _ => 1.5,
        }),
        kx: 0.6,
        ky: 0.6,
    }];
    let mut v = Eingabe {
        ausgabe: crate::flaechenstahl::ueberschlag::NORM.into(),
        generation: 1,
        fck: 25.,
        fyk: 500.,
        gamma_c: 1.5,
        gamma_s: 1.15,
        alpha_cc: 0.85,
        at: None,
        stuetzen: vec![stuetze],
        stand: String::new(),
    };
    v.stand = stand(&v, &k);
    let e = rechnen(&v, &k)?;
    let [je_kn, vrdc] = *e.werte.first().ok_or("Der Rundschnitt fehlt.")?;
    Ok(Wert { lage, je_kn, vrdc })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Test/LIVE-05/Handrechnung.md, Abschnitt 5.
    #[test]
    fn innenstuetze_und_wandende_gegen_handrechnung() {
        let ring = vec![vec![[-10., -10.], [10., -10.], [10., 10.], [-10., 10.]]];
        let mut s = Stelle {
            achse: [0.; 2],
            winkel: 0.,
            masse_mm: [300.; 2],
            rund: false,
            beta: None,
        };
        let w = pruefen(300., &ring, &s).unwrap();
        assert_eq!(w.lage, "Innen");
        assert!((w.vrdc - 0.4442).abs() < 1e-3, "{w:?}");
        assert!((600. * w.je_kn - 0.532).abs() < 0.003, "{w:?}");
        assert!((600. * w.je_kn / w.vrdc - 1.20).abs() < 0.01, "{w:?}");
        s.masse_mm = [480., 240.];
        s.beta = Some(BETA_WANDENDE);
        let w = pruefen(300., &ring, &s).unwrap();
        assert!((2. * 150. * w.je_kn / w.vrdc - 0.70).abs() < 0.01, "{w:?}");
        // Eine gedrehte Wand in gedrehter Decke ändert nichts.
        let gedreht: Vec<Vec<[f64; 2]>> = ring
            .iter()
            .map(|r| r.iter().map(|p| [0.8 * p[0] - 0.6 * p[1], 0.6 * p[0] + 0.8 * p[1]]).collect())
            .collect();
        s.winkel = 0.6_f64.atan2(0.8);
        let g = pruefen(300., &gedreht, &s).unwrap();
        assert!((g.je_kn - w.je_kn).abs() < 1e-9, "{g:?}");
    }
    #[test]
    fn am_deckenrand_steigt_die_beanspruchung() {
        let ring = vec![vec![[-0.3, -10.], [10., -10.], [10., 10.], [-0.3, 10.]]];
        let s = Stelle {
            achse: [0.; 2],
            winkel: 0.,
            masse_mm: [300.; 2],
            rund: false,
            beta: None,
        };
        let w = pruefen(300., &ring, &s).unwrap();
        assert_eq!(w.lage, "Rand");
        assert!(w.je_kn > 0.532 / 600.);
        // Ragt die Stütze über den Rand, bleibt die Stelle offen.
        let kurz = vec![vec![[-0.1, -10.], [10., -10.], [10., 10.], [-0.1, 10.]]];
        assert!(pruefen(300., &kurz, &s).is_err());
    }
}
