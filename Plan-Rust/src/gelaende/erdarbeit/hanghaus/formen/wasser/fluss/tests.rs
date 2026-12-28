//! LAND-11 · Rechenkern an kleinen Flächen. Die Sollwerte stehen in den
//! Abschnitten 2 bis 5 von `Test/LAND-11/Handrechnung.md`.
use super::{
    regen::{regenhoehe, Bilanz},
    *,
};

#[track_caller]
fn nahe(ist: f64, soll: f64) {
    assert!((ist - soll).abs() < 1e-6, "{ist} statt {soll}");
}
fn ring(p: &[[f64; 2]]) -> Vec<Pt> {
    p.iter().map(|&[x, y]| Pt::new(x, y)).collect()
}
const QUADRAT: [[f64; 2]; 4] = [[0., 0.], [10., 0.], [10., 10.], [0., 10.]];

/// 10 × 10 m mit 5 % Gefälle nach Süden. Seite 2 ist die Südgrenze.
fn ebene() -> Eingabe {
    Eingabe {
        orte: QUADRAT.map(|[x, y]| [x, y, 100. - 0.05 * y]).to_vec(),
        tin: vec![[0, 1, 2], [0, 2, 3]],
        grenze: vec![ring(&QUADRAT)],
        belag: vec![0; 2],
        ..Default::default()
    }
}
fn mit_oeffnung(oberkante: f64) -> Eingabe {
    Eingabe {
        oeffnungen: vec![Oeffnung {
            punkte: ring(&[[4., 8.], [6., 8.]]),
            oberkante: Some(oberkante),
        }],
        ..ebene()
    }
}
fn mulde(ecke: f64) -> Eingabe {
    let z = [ecke, 101., 101., 101.];
    let mut orte = (0..4)
        .map(|i| [QUADRAT[i][0], QUADRAT[i][1], z[i]])
        .collect::<Vec<_>>();
    orte.push([5., 5., 100.]);
    Eingabe {
        orte,
        tin: (0..4).map(|i| [i, (i + 1) % 4, 4]).collect(),
        grenze: vec![ring(&QUADRAT)],
        belag: vec![0; 4],
        ..Default::default()
    }
}
fn an(l: &Lauf, z: Ziel) -> f64 {
    let v = l.stuecke.iter().filter(|s| s.ziel == z);
    v.map(|s| s.flaeche).sum()
}
fn regnet(l: &Lauf, spende: f64, dauer: f64) -> Bilanz {
    let b = l.bilanz(regenhoehe(spende, dauer), |_| Some(1.)).unwrap();
    nahe(b.rest(), 0.);
    b
}

#[test]
fn wasser_ebene_laeuft_ganz_nach_sueden() {
    let l = Lauf::neu(&ebene()).unwrap();
    nahe(an(&l, Ziel::Grenze(2)), 100.);
    nahe(l.flaeche(), 100.);
    assert!(l.senken.is_empty());
    let (weg, ziel) = l.verlauf(Pt::new(3., 1.)).unwrap();
    assert_eq!(ziel, Ziel::Grenze(2));
    let ende = weg.last().unwrap();
    nahe(ende[0], 3.);
    nahe(ende[1], 10.);
    nahe(ende[2], 99.5);
    assert!(weg.windows(2).all(|w| w[1][2] <= w[0][2] + 1e-9));
    assert!(l.verlauf(Pt::new(11., 1.)).is_none());
}

#[test]
fn wasser_senke_mit_volumen_und_ueberlauf() {
    let l = Lauf::neu(&mulde(100.5)).unwrap();
    assert_eq!(l.senken.len(), 1);
    let s = &l.senken[0];
    nahe(s.spiegel.unwrap(), 100.5);
    nahe(s.tiefe().unwrap(), 0.5);
    nahe(s.volumen, 6.25);
    nahe(s.flaeche, 37.5);
    nahe(an(&l, Ziel::Senke(0)), 100.);
    let (ziel, ort) = s.ueber.unwrap();
    assert!(matches!(ziel, Ziel::Grenze(0 | 3)), "{ziel:?}");
    nahe(ort[0], 0.);
    nahe(ort[1], 0.);
    assert_eq!(l.zuletzt(Ziel::Senke(0)), ziel);
    // 300 l/(s·ha) über 10 min bleiben ganz in der Senke.
    let b = regnet(&l, 300., 10.);
    nahe(b.gesamt, 1.8);
    nahe(b.in_senken(), 1.8);
    nahe(b.an(ziel), 0.);
    // 250 l/(s·ha) über 60 min laufen über.
    let b = regnet(&l, 250., 60.);
    nahe(b.gesamt, 9.);
    nahe(b.in_senken(), 6.25);
    nahe(b.an(ziel), 2.75);
    // Ein Ablauf am Tiefpunkt nimmt alles auf, die Senke entfällt.
    let e = Eingabe {
        auffang: vec![Auffang {
            punkte: ring(&[[5., 5.]]),
        }],
        ..mulde(100.5)
    };
    let l = Lauf::neu(&e).unwrap();
    assert!(l.senken.is_empty());
    nahe(an(&l, Ziel::Anlage(0)), 100.);
}

#[test]
fn wasser_bordstein_lenkt_um() {
    let offen = Lauf::neu(&mit_oeffnung(99.6)).unwrap();
    nahe(an(&offen, Ziel::Oeffnung(0)), 16.);
    nahe(offen.flaeche(), 100.);
    let e = Eingabe {
        sperren: vec![Sperre {
            a: Pt::new(2., 5.),
            b: Pt::new(8., 6.),
            hoehe: 0.12,
        }],
        ..mit_oeffnung(99.6)
    };
    let l = Lauf::neu(&e).unwrap();
    nahe(an(&l, Ziel::Oeffnung(0)), 5.);
    nahe(an(&l, Ziel::Grenze(2)), 95.);
    nahe(l.flaeche(), 100.);
}

#[test]
fn wasser_rinne_und_mulde_vor_der_oeffnung() {
    for (punkte, anlage, eigen) in [
        (ring(&[[4., 7.], [6., 7.]]), 14., 0.),
        (ring(&[[3., 5.], [7., 5.], [7., 7.], [3., 7.]]), 28., 8.),
    ] {
        let e = Eingabe {
            auffang: vec![Auffang { punkte }],
            ..mit_oeffnung(99.6)
        };
        let l = Lauf::neu(&e).unwrap();
        nahe(an(&l, Ziel::Anlage(0)), anlage);
        nahe(an(&l, Ziel::Oeffnung(0)), 2.);
        nahe(l.flaeche(), 100.);
        let v = l.stuecke.iter().filter(|s| s.eigen);
        nahe(v.map(|s| s.flaeche).sum(), eigen);
    }
}

#[test]
fn wasser_schwelle_haelt_es_draussen() {
    let l = Lauf::neu(&mit_oeffnung(99.65)).unwrap();
    nahe(an(&l, Ziel::Oeffnung(0)), 0.);
    let v = l.stuecke.iter().filter(|s| s.beruehrt == 1);
    nahe(v.map(|s| s.flaeche).sum(), 16.);
    nahe(an(&l, Ziel::Grenze(2)), 100.);
}

#[test]
fn wasser_ohne_beiwert_bleibt_offen() {
    let l = Lauf::neu(&Eingabe {
        belag: vec![1, 4],
        ..ebene()
    })
    .unwrap();
    let e = l.bilanz(0.018, |b| (b == 1).then_some(0.5)).unwrap_err();
    assert_eq!(e.into_iter().collect::<Vec<_>>(), [4]);
}
