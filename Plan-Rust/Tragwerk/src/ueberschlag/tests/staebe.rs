//! LIVE-05 · Balken, Sparren, Träger und Stützen gegen die Handrechnung.
//! Sollwerte: Plan-Rust/Test/LIVE-05/Handrechnung.md, vor dem ersten Lauf
//! festgelegt.
use super::*;
use crate::{
    betontraeger::ueberschlag::balken,
    druckglied::ueberschlag::tragkraft,
    holzbau::ueberschlag::{druckstab, Holz},
};
use holzlage::{balkendecke, dachstuhl, formbeiwert, Dachklima, Fest};
use stab::Stab;

const SCHNEE: Dachklima = Dachklima { schnee: 0.68, hoch: false, wind: None };
const WOHNEN: Dauerlast = Dauerlast { kurz: false, psi2: 0.3 };

/// Sollwerte sind auf zwei Stellen gerundet.
#[track_caller]
fn auf_zwei(ist: f64, soll: f64) {
    assert!((ist - soll).abs() <= 0.01, "{ist} statt {soll}");
}
/// Zehn Balken 10/20 über 5,00 m zwischen zwei Wänden.
fn balkenfeld() -> (Balkenlage, Aufgabe, Vec<String>) {
    let a = Aufgabe {
        umriss: vec![[0., 0.], [6.25, 0.], [6.25, 5.], [0., 5.]],
        lager: vec![[[0., 0.], [6.25, 0.]], [[6.25, 5.], [0., 5.]]],
        nutzlast: 1.5,
        ..Default::default()
    };
    let b = Balkenlage {
        richtung: std::f64::consts::FRAC_PI_2,
        gewicht: 0.334 + 0.10 / 0.625,
        breite: 0.10,
        hoehe: 0.20,
        abstand: 0.625,
        balken: (0..10)
            .map(|i| 0.3125 + 0.625 * f64::from(i))
            .map(|x| [[x, 0.], [x, 5.]])
            .collect(),
        wechsel: vec![],
    };
    (b, a, vec!["Nord".into(), "Süd".into()])
}

#[test]
fn holzbalken_gegen_handrechnung() {
    let (b, a, namen) = balkenfeld();
    let l = balkendecke(&b, &a, &namen, 1.685, WOHNEN, true);
    assert_eq!((l.anzahl, l.ohne_auflager, l.offen.as_deref()), (10, 0, None));
    nah(l.spannweite, 5., 1e-9);
    let w = l.regel.as_ref().unwrap();
    auf_zwei(w.biegung, 1.03);
    auf_zwei(w.querkraft, 0.49);
    auf_zwei(w.durchbiegung, 1.79);
    assert_eq!(w.grund, Grund::Durchbiegung);
    nah(w.reicht.unwrap(), 0.26, 1e-9);
    assert_eq!(w.lager, namen);
    assert!(l.auswechslung.is_none());
    // Ohne Rechnung bleibt die Spannweite.
    let l = balkendecke(&b, &a, &namen, 1.685, WOHNEN, false);
    assert!(l.regel.is_none() && (l.spannweite - 5.).abs() < 1e-9);
}

#[test]
fn wechsel_belastet_die_nachbarbalken() {
    let (mut b, a, namen) = balkenfeld();
    // Zwei Balken enden an einem Wechsel zwischen dem dritten und sechsten.
    for i in [3, 4] {
        b.balken[i][1][1] = 2.;
    }
    b.wechsel.push([[b.balken[2][0][0], 2.], [b.balken[5][0][0], 2.]]);
    let l = balkendecke(&b, &a, &namen, 1.685, WOHNEN, true);
    assert_eq!((l.anzahl, l.ohne_auflager), (11, 0));
    let (regel, wechsel) = (l.regel.unwrap(), l.auswechslung.unwrap());
    auf_zwei(regel.durchbiegung, 1.79);
    assert!(wechsel.auslastung > regel.auslastung);
}

/// Satteldach 45° über 10 m, Kniestöcke an beiden Traufen.
fn satteldach(mittelpfette: bool) -> (Dachlage, Vec<Fest>) {
    let mut sparren = vec![];
    for i in 0..10 {
        let x = 0.8 * f64::from(i);
        for y in [0., 10.] {
            sparren.push(Sparren {
                art: Sparrenart::Sparren,
                von: [x, y, 1.4],
                bis: [x, 5., 6.4],
                einzug: 0.8,
            });
        }
    }
    let wand = |y: f64, token: &str| Fest {
        linie: [[-0.5, y], [8., y]],
        oben: 1.,
        anschluss: true,
        token: token.into(),
    };
    let mut fest = vec![wand(0., "Nord"), wand(10., "Süd")];
    if mittelpfette {
        for (y, token) in [(2.5, "Pfette Nord"), (7.5, "Pfette Süd")] {
            fest.push(Fest {
                oben: 3.5,
                anschluss: false,
                ..wand(y, token)
            });
        }
    }
    let d = Dachlage {
        breite: 0.08,
        hoehe: 0.20,
        abstand: 0.8,
        aufbau: 0.28,
        gewicht: 1.085,
        sparren,
        ..Default::default()
    };
    (d, fest)
}

#[test]
fn sparren_gegen_handrechnung() {
    let (d, fest) = satteldach(false);
    let (l, kraefte) = dachstuhl(&d, 0., &fest, SCHNEE, true);
    assert_eq!((l.anzahl, l.ohne_auflager, l.angenommen), (20, 0, true));
    nah(l.spannweite, 7.071, 1e-3);
    let w = l.regel.unwrap();
    auf_zwei(w.biegung, 0.96);
    auf_zwei(w.durchbiegung, 2.56);
    // Je Sparren eine Kraft an der Traufe. Das Auflager am First ist angenommen.
    assert_eq!(kraefte.len(), 20);
    for (nr, ort, [g, q]) in kraefte {
        assert!((ort[1] - [0., 10.][nr]).abs() < 1e-9);
        nah(g, 3.35, 0.005);
        nah(q, 0.68, 0.005);
    }
}

#[test]
fn mittelpfette_entlastet_die_sparren() {
    let (d, fest) = satteldach(true);
    let (l, kraefte) = dachstuhl(&d, 0., &fest, SCHNEE, true);
    nah(l.spannweite, 7.071 / 2., 1e-3);
    let eta = l.regel.unwrap().durchbiegung;
    assert!((2.56 / 10. ..=2.56 / 7.).contains(&eta), "{eta}");
    assert_eq!(kraefte.len(), 40);
}

#[test]
fn formbeiwert_fuer_schnee() {
    for (neigung, soll) in [(0., 0.8), (30., 0.8), (45., 0.4), (60., 0.), (70., 0.)] {
        assert!((formbeiwert(neigung) - soll).abs() < 1e-9);
    }
}

#[test]
fn stahlbetonstuetze_gegen_handrechnung() {
    nah(tragkraft(0.3, 0.3, 3.5).unwrap(), 1341., 0.01);
    nah(tragkraft(0.3, 0.3, 3.09).unwrap(), 1402., 0.01);
    nah(tragkraft(0.4, 0.4, 3.5).unwrap(), 2574., 0.01);
}

#[test]
fn holzstuetze_gegen_handrechnung() {
    let holz = Holz { b: 0.16, h: 0.16, bsh: true };
    auf_zwei(druckstab(&holz, 3., [60., 40.]).unwrap(), 0.50);
}

#[test]
fn unterzug_gegen_handrechnung() {
    let feld = Stab {
        laenge: 6.,
        lager: vec![0., 6.],
        strecken: vec![([0., 6.], [30., 10.])],
        ..Default::default()
    };
    let w = balken(0.3, 0.5, &feld).unwrap();
    auf_zwei(w.biegung, 0.79);
    auf_zwei(w.querkraft, 0.52);
    auf_zwei(w.schlankheit, 0.915);
}

#[test]
fn stab_haelt_das_gleichgewicht() {
    let s = Stab {
        laenge: 7.,
        lager: vec![1., 4., 6.],
        strecken: vec![([0., 7.], [2., 1.])],
        einzeln: vec![(4., [10., 0.]), (6.5, [0., 3.])],
        ..Default::default()
    };
    let r = s.reaktionen().unwrap();
    assert_eq!(r.len(), 3);
    let summe = r.iter().fold([0.; 2], |s, r| plus(s, *r));
    nah(summe[0], 24., 1e-9);
    nah(summe[1], 10., 1e-9);
    let kipplig = Stab {
        lager: vec![1.],
        ..s
    };
    assert!(kipplig.reaktionen().is_none());
}
