//! LIVE-06 · Schnee und Wind am Standort gegen die Handrechnung.
//! Sollwerte: Plan-Rust/Test/LIVE-06/Handrechnung.md, vor dem ersten Lauf
//! festgelegt.
use super::*;
use holzlage::{dachstuhl, Dachklima, Fest};
use standort::{schnee_am_boden, schneezone_der_provinz, windzone_der_provinz, Windansatz, DE, IT};

/// Satteldach 30°, 8,00 × 8,08 m, Traufe 3,00 m, elf Sparrenpaare 8/20.
fn dach() -> (Dachlage, Vec<Fest>) {
    let first = 3. + 4. * 30_f64.to_radians().tan();
    let sparren = (0..11)
        .flat_map(|i| [(i, 0.), (i, 8.)])
        .map(|(i, x)| {
            let y = 0.8 * f64::from(i);
            Sparren {
                art: Sparrenart::Sparren,
                von: [x, y, 3.],
                bis: [4., y, first],
                einzug: 0.8,
            }
        })
        .collect();
    let wand = |x: f64, token: &str| Fest {
        linie: [[x, -0.5], [x, 8.5]],
        oben: 2.7,
        anschluss: true,
        token: token.into(),
    };
    let d = Dachlage {
        breite: 0.08,
        hoehe: 0.20,
        abstand: 0.8,
        aufbau: 0.28,
        gewicht: 1.085,
        sparren,
        ..Default::default()
    };
    (d, vec![wand(0., "West"), wand(8., "Ost")])
}
fn rechnen(land: &str, zone: &str, hoehe: f64, wind: Option<Windansatz>) -> Holzlage {
    let (d, fest) = dach();
    let klima = Dachklima {
        schnee: 0.8 * schnee_am_boden(land, zone, hoehe).unwrap(),
        hoch: hoehe > standort::LANGER_SCHNEE,
        wind: wind.as_ref(),
    };
    dachstuhl(&d, 0., &fest, klima, true).0
}
fn windzone(land: &str, zone: &str, gelaende: &str, hoehe: f64) -> Windansatz {
    Windansatz::Zone {
        land: land.into(),
        zone: zone.into(),
        gelaende: gelaende.into(),
        hoehe,
    }
}

#[test]
fn schnee_am_boden_gegen_handrechnung() {
    for (land, zone, hoehe, soll) in [
        (DE, "2", 300., 0.890),
        (DE, "3", 800., 4.762),
        (DE, "1a", 500., 1.044),
        (IT, "I-A", 1200., 5.167),
        (IT, "I-A", 262., 1.570),
        (IT, "I-A", 150., 1.50),
        (IT, "I-M", 600., 2.691),
        (IT, "II", 600., 2.173),
        (IT, "III", 600., 1.304),
    ] {
        let ist = schnee_am_boden(land, zone, hoehe).unwrap();
        assert!((ist - soll).abs() < 6e-4, "{land} {zone} {hoehe}: {ist} statt {soll}");
    }
    assert!(schnee_am_boden(IT, "I-A", 1600.).is_err());
    assert!(schnee_am_boden(DE, "I-A", 300.).is_err());
    assert!(schnee_am_boden("AT", "2", 300.).is_err());
}

#[test]
fn provinz_ergibt_nur_eindeutige_zonen() {
    for name in ["Bozen", "Provinz Bozen", "Südtirol", "Autonome Provinz Bozen – Südtirol", "Bolzano/Alto Adige"] {
        assert_eq!(schneezone_der_provinz(name), Some("I-A"), "{name}");
        assert_eq!(windzone_der_provinz(name), Some("1"), "{name}");
    }
    assert_eq!(schneezone_der_provinz("Forlì-Cesena"), Some("I-M"));
    assert_eq!(windzone_der_provinz("Venezia"), None);
    for name in ["", "Bayern", "Bozen, Verona"] {
        assert_eq!(schneezone_der_provinz(name), None, "{name}");
    }
}

#[test]
fn winddruck_gegen_tabellen_und_handrechnung() {
    let q = |a: Windansatz, h: f64| a.druck(h);
    nah(q(windzone(DE, "2", "", 300.), 5.3).unwrap(), 0.65, 1e-9);
    nah(q(windzone(DE, "2", "", 300.), 12.).unwrap(), 0.80, 1e-9);
    // NA.A.2: über 800 m Faktor 0,2 + 0,9.
    nah(q(windzone(DE, "2", "", 900.), 5.3).unwrap(), 0.65 * 1.1, 1e-9);
    assert!(q(windzone(DE, "2", "", 1200.), 5.3).is_err());
    assert!(q(windzone(DE, "4N", "", 0.), 12.).is_err());
    nah(q(windzone(IT, "1", "D", 1200.), 5.3).unwrap(), 0.7446, 1e-3);
    nah(q(windzone(IT, "1", "D", 300.), 5.3).unwrap(), 0.767, 1e-3);
    assert!(q(windzone(IT, "1", "", 300.), 5.3).is_err());
    assert!(q(windzone("AT", "1", "", 300.), 5.3).is_err());
    assert!(q(Windansatz::Wert(0.), 5.3).is_err());
}

/// Dasselbe Dach an beiden Orten, zuerst nur mit Schnee.
#[test]
fn gleiches_dach_an_zwei_orten() {
    for (land, zone, hoehe, soll) in [(DE, "2", 300., [0.526, 0.274, 0.887]), (IT, "I-A", 1200., [1.635, 0.849, 2.228])] {
        let w = rechnen(land, zone, hoehe, None).regel.unwrap();
        for (ist, soll) in [w.biegung, w.querkraft, w.durchbiegung].into_iter().zip(soll) {
            assert!((ist - soll).abs() <= 0.01, "{land}: {ist} statt {soll}");
        }
    }
}

#[test]
fn wind_drueckt_und_hebt_wie_von_hand() {
    let a = rechnen(DE, "2", 300., Some(windzone(DE, "2", "", 300.)));
    let b = rechnen(IT, "I-A", 1200., Some(windzone(IT, "1", "D", 1200.)));
    for (l, nachweise, qp, abheben) in [
        (&a, [0.628, 0.333, 0.996], 0.65, [1.767, 0.623]),
        (&b, [1.570, 0.823, 2.404], 0.745, [2.273, 0.962]),
    ] {
        assert_eq!((l.anzahl, l.ohne_auflager, l.wind_offen.as_deref()), (22, 0, None));
        let w = l.regel.as_ref().unwrap();
        for (ist, soll) in [w.biegung, w.querkraft, w.durchbiegung].into_iter().zip(nachweise) {
            assert!((ist - soll).abs() <= 0.01, "{ist} statt {soll}");
        }
        let v = l.wind.as_ref().unwrap();
        nah(v.druck, qp, 1e-3);
        nah(v.hoehe, 5.309, 1e-3);
        nah(v.abheben, abheben[0], 0.01);
        nah(v.regel, abheben[1], 0.01);
        // Am First ist das Auflager angenommen und hat keine Kennung.
        assert_eq!(v.lager, None);
    }
}

#[test]
fn unbekannte_dachform_laesst_den_wind_offen() {
    let (mut d, fest) = dach();
    d.sparren[0].art = Sparrenart::Schraeg;
    let wind = Windansatz::Wert(0.65);
    let klima = Dachklima { schnee: 0.68, hoch: false, wind: Some(&wind) };
    let (l, _) = dachstuhl(&d, 0., &fest, klima, true);
    assert!(l.wind.is_none() && l.wind_offen.is_some());
    // Ohne Rechnung gibt es weder Wert noch Lücke.
    let (l, _) = dachstuhl(&d, 0., &fest, klima, false);
    assert!(l.wind.is_none() && l.wind_offen.is_none());
}
