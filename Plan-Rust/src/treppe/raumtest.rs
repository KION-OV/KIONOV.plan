//! BIM-16 · 3D-Körper der Formtreppen. Eingebunden in `raum` als Kindmodul.
use super::*;
use crate::treppe::{form::Abschnitt, probe};

fn flaeche(b: &Brick) -> f32 {
    (0..4)
        .map(|i| {
            let (p, q) = (b.floor[i], b.floor[(i + 1) % 4]);
            p.0 * q.1 - q.0 * p.1
        })
        .sum::<f32>()
        * 0.5
}
fn mitte(b: &Brick) -> V {
    b.floor.iter().fold(V::default(), |a, &p| a + p.z(0.)) * 0.25
}

#[test]
fn formtreppen_folgen_der_lauflinie_bis_zum_austritt() {
    for f in probe::FORMEN {
        let s = probe::treppe(f);
        let teile = s.abschnitte();
        let mut sc = Scene::default();
        stairs(&mut sc, &s, Pt::default(), probe::HOEHE);
        assert!(!sc.bricks.is_empty(), "{f:?}");
        // Alle Grundflächen gegen den Uhrzeigersinn und nie unter dem Fußboden.
        for b in &sc.bricks {
            assert!(flaeche(b) >= -1e-5, "{f:?} verkehrt");
            assert!(b.floor.iter().all(|p| p.2 >= 0.), "{f:?} unter FFB");
        }
        // Je Auftritt deckt die Trittfläche genau die Stufenfläche, auf Stufenhöhe.
        for (j, t) in teile.iter().enumerate() {
            let z = probe::oben(&s, j) as f32;
            let a: f32 = sc
                .bricks
                .iter()
                .filter(|b| b.color == STEP && (b.top - z).abs() < 1e-4)
                .map(flaeche)
                .sum();
            let soll = crate::treppe::form::Stufe { ecken: t.ecken.clone(), podest: t.podest }.flaeche();
            assert!((a as f64 - soll).abs() < 1e-3, "{f:?} Stufe {j}: {a} statt {soll}");
        }
        // Austritt: letzte Setzstufe endet auf Geschosshöhe an der Hinterkante.
        let austritt = sc
            .bricks
            .iter()
            .filter(|b| b.color == RISER && (b.top - probe::HOEHE as f32).abs() < 1e-4)
            .collect::<Vec<_>>();
        assert_eq!(austritt.len(), 1, "{f:?}");
        assert!((mitte(austritt[0]) - V::from(s.end)).len() < 0.03, "{f:?} Austritt");
        assert!(sc.bricks.iter().filter(|b| b.color == STEP).all(|b| b.top < probe::HOEHE as f32));
        // Wangen steigen bis zur Oberkante des Austritts.
        let wangen = sc.bricks.iter().filter(|b| b.color == STRINGER && b.rise > 0.);
        let hoch = wangen.map(|b| b.top).fold(0_f32, f32::max);
        assert!((hoch - probe::HOEHE as f32).abs() < 1e-4, "{f:?} Wange {hoch}");
    }
}

#[test]
fn podest_liegt_auf_seiner_stufenhoehe_und_ist_eben() {
    for f in [crate::treppe::form::Form::LPodest, crate::treppe::form::Form::UPodest] {
        let s = probe::treppe(f);
        let teile = s.abschnitte();
        let j = teile.iter().position(|t| t.podest).unwrap();
        let z = probe::oben(&s, j) as f32;
        let mut sc = Scene::default();
        stairs(&mut sc, &s, Pt::default(), probe::HOEHE);
        let podest: Vec<&Brick> = sc
            .bricks
            .iter()
            .filter(|b| b.color == STEP && (b.top - z).abs() < 1e-4)
            .collect();
        assert!(!podest.is_empty());
        for b in &podest {
            assert_eq!(b.rise, 0.);
            // Platte nach Bauart, hier Massiv mit 18 cm.
            assert!((b.top - b.floor[0].2 - 0.18).abs() < 1e-4, "{f:?}");
        }
        // Das Podest liegt in der Wendung: die Mitte der Lauflinie dort ist bedeckt.
        let knick = s.art.knicke[0];
        assert!(teile[j].ecken.iter().any(|p| p.dist(knick) < s.width), "{f:?}");
        assert!(j > 0 && j + 1 < teile.len());
    }
}

#[test]
fn gewendelte_treppen_haben_pfosten_und_keine_innenwange() {
    for f in [crate::treppe::form::Form::Viertel, crate::treppe::form::Form::Halb] {
        let s = probe::treppe(f);
        let mut sc = Scene::default();
        stairs(&mut sc, &s, Pt::default(), probe::HOEHE);
        let ecken = s.linie().innenecken();
        for c in &ecken {
            assert!(
                sc.bricks.iter().any(|b| b.color == STRINGER
                    && b.rise == 0.
                    && b.floor[0].2 == 0.
                    && (mitte(b) - V::from(*c)).len() < 1e-3),
                "{f:?} Pfosten"
            );
        }
        // Keilstufen treffen sich in der Innenecke, dort fehlt der Wangenzug.
        assert!(s
            .abschnitte()
            .iter()
            .any(|t| Abschnitt::laenge(&t.links).min(Abschnitt::laenge(&t.rechts)) < 1e-9));
    }
}

#[test]
fn gerade_treppe_bleibt_im_bisherigen_weg() {
    let s = crate::treppe::Stair::sample();
    let mut sc = Scene::default();
    stairs(&mut sc, &s, Pt::default(), 3.33);
    // Bisheriger Aufbau: ein Brett je Auftritt und je eine Setzstufe.
    assert_eq!(sc.bricks.iter().filter(|b| b.color == STEP).count(), s.rises - 1);
    assert_eq!(sc.bricks.iter().filter(|b| b.color == RISER).count(), s.rises);
    // Ohne Pfosten und ohne Podestplatte.
    assert!(sc.bricks.iter().all(|b| !(b.color == STRINGER && b.rise == 0. && b.floor[0].2 == 0. && b.top > 3.)));
}

#[test]
fn wange_am_podest_laeuft_waagrecht() {
    for f in [crate::treppe::form::Form::LPodest, crate::treppe::form::Form::UPodest] {
        let s = probe::treppe(f);
        let j = s.abschnitte().iter().position(|t| t.podest).unwrap();
        let z = probe::oben(&s, j) as f32;
        let rise = (probe::HOEHE / s.rises as f64) as f32;
        let mut sc = Scene::default();
        stairs(&mut sc, &s, Pt::default(), probe::HOEHE);
        let flach: Vec<&Brick> = sc
            .bricks
            .iter()
            .filter(|b| b.color == STRINGER && b.rise == 0. && (b.top - (z + rise)).abs() < 1e-4)
            .collect();
        assert!(flach.len() >= 2, "{f:?} {}", flach.len());
        for b in flach {
            assert!(b.floor.iter().all(|p| (p.2 - b.floor[0].2).abs() < 1e-5), "{f:?} Unterkante schief");
        }
        // Die Läufe steigen weiter.
        assert!(sc.bricks.iter().any(|b| b.color == STRINGER && b.rise > 0.));
    }
}

/// BIM-27: Die Decke bleibt an beiden Öffnungen frei, beide Läufe stehen.
#[test]
fn decke_mit_zwei_treppenoeffnungen() {
    let doc = crate::beispiel::haus();
    let mut h = crate::gebaeude::House::new(&doc).unwrap();
    h.add(&doc, true).unwrap();
    let stufen = |h: &crate::gebaeude::House| {
        let sc = building_scene(&doc, h, None, 0., true);
        sc.bricks.iter().filter(|b| b.color == STEP).count()
    };
    h.stairs = vec![crate::treppe::Stair::sample()];
    let eine = stufen(&h);
    h.stairs.push(crate::treppe::mehrfachtest::lauf_b());
    assert_eq!(stufen(&h), 2 * eine);
    let sc = building_scene(&doc, &h, None, 0., true);
    assert!(sc.decks[0].wells.is_empty() && sc.decks[2].wells.is_empty());
    let decke = &sc.decks[1];
    assert_eq!(decke.wells.len(), 2);
    let netto: f32 = decke
        .triangles
        .iter()
        .map(|[a, b, c]| (*b - *a).side().dot(*c - *a).abs() * 0.5)
        .sum();
    assert!((netto - 81.136).abs() < 0.001, "{netto}");
    // Kein Dreieck der Decke hat seinen Schwerpunkt über einer Öffnung.
    for t in &decke.triangles {
        let m = (t[0] + t[1] + t[2]) * (1. / 3.);
        for w in &decke.wells {
            assert!(!(m.0 > w[0].0 && m.0 < w[2].0 && m.1 > w[0].1 && m.1 < w[2].1));
        }
    }
}
