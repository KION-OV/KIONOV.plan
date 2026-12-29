//! Sollwerte: Plan-Rust/Test/LIVE-02/Handrechnung.md, vor dem ersten Lauf
//! festgelegt.
use super::*;

mod staebe;
mod standort_test;

const AUFLAST: f64 = 1.685;
const RAUM: [P2; 4] = [[0., 0.], [7.2, 0.], [7.2, 5.], [0., 5.]];

fn waende(ring: &[P2]) -> Vec<[P2; 2]> {
    (0..ring.len())
        .map(|i| [ring[i], ring[(i + 1) % ring.len()]])
        .collect()
}
fn raum() -> Aufgabe {
    Aufgabe {
        umriss: RAUM.to_vec(),
        lager: waende(&RAUM),
        nutzlast: 1.5,
        ..Default::default()
    }
}
fn loesung(a: &Aufgabe) -> Loesung {
    loesen(a, true, &AtomicBool::new(false)).unwrap()
}
#[track_caller]
fn nah(ist: f64, soll: f64, anteil: f64) {
    assert!(
        (ist - soll).abs() <= anteil * soll.abs(),
        "{ist} statt {soll}"
    );
}

#[test]
fn raum_ohne_mittelwand() {
    let l = loesung(&raum());
    assert_eq!(l.bereiche.len(), 1);
    let f = &l.bereiche[0];
    assert_eq!((f.achse, f.k, f.krag), (1, 1., false));
    nah(f.laenge, 5., 1e-9);
    let b = l.bemessen(0.18, AUFLAST).unwrap();
    assert_eq!(b.nachweis, Nachweis::Biegeschlankheit);
    nah(b.auslastung, 32.258 / 35., 1e-3);
    nah(b.feldmoment[1], 19.85, 0.04);
    nah(b.feldmoment[0], 11.45, 0.06);
    assert!(b.querkraft > 0.15 && b.querkraft <= 0.37, "{}", b.querkraft);
    assert_eq!(b.reicht, Some(0.17));
    // Gleichgewicht: 1,35 · 6,185 + 1,5 · 1,5 auf 36 m².
    let summe: f64 = l
        .lager
        .iter()
        .map(|f| 1.35 * 6.185 * f[0] + 1.35 * f[1] + 1.5 * f[2])
        .sum();
    nah(summe, 381.6, 1e-3);
}

#[test]
fn mittelwand_senkt_die_auslastung() {
    let ohne = loesung(&raum()).bemessen(0.18, AUFLAST).unwrap();
    let mut a = raum();
    a.lager.push([[3.6, 0.], [3.6, 5.]]);
    let l = loesung(&a);
    assert!(l
        .bereiche
        .iter()
        .all(|f| f.achse == 0 && f.k == 1.3 && (f.laenge - 3.6).abs() < 1e-9));
    let mit = l.bemessen(0.18, AUFLAST).unwrap();
    nah(mit.schlankheit, 23.226 / 45.5, 1e-3);
    assert!(mit.auslastung < ohne.auslastung);
    assert!(mit.stuetzmoment[0] > ohne.stuetzmoment[0]);
}

#[test]
fn wand_auf_dem_feld_belastet_die_decke() {
    let ohne = loesung(&raum()).bemessen(0.18, AUFLAST).unwrap();
    let mut a = raum();
    a.linien.push(([[3.6, 0.], [3.6, 5.]], [20., 5.]));
    let l = loesung(&a);
    nah(l.summe[1], 100., 1e-9);
    nah(l.lager.iter().map(|f| f[1]).sum(), 100., 1e-6);
    let mit = l.bemessen(0.18, AUFLAST).unwrap();
    assert!(mit.feldmoment[1] > ohne.feldmoment[1]);
    assert!(mit.auslastung >= 0.92);
}

#[test]
fn einachsige_decke_ist_zu_duenn() {
    let mut a = raum();
    a.lager = vec![[[0., 0.], [0., 5.]], [[7.2, 0.], [7.2, 5.]]];
    let l = loesung(&a);
    nah(l.bereiche[0].laenge, 7.2, 1e-9);
    let b = l.bemessen(0.18, AUFLAST).unwrap();
    assert!(b.schlankheit >= 1.327, "{}", b.schlankheit);
    nah(b.feldmoment[0], 10.6 * 7.2 * 7.2 / 8., 0.04);
    assert!(b.reicht.is_none_or(|h| h >= 0.24));
}

#[test]
fn gedrehter_grundriss_gleiches_ergebnis() {
    let w = -0.5;
    let mut a = raum();
    a.umriss = RAUM.map(|p| raster::drehen(p, w)).to_vec();
    a.lager = waende(&a.umriss);
    let gerade = loesung(&raum()).bemessen(0.18, AUFLAST).unwrap();
    let schief = loesung(&a).bemessen(0.18, AUFLAST).unwrap();
    nah(schief.auslastung, gerade.auslastung, 1e-3);
    nah(schief.feldmoment[1], gerade.feldmoment[1], 1e-3);
}

#[test]
fn decke_ohne_standsicheres_auflager() {
    let mut a = raum();
    a.lager = vec![[[0., 0.], [0., 5.]]];
    let l = loesung(&a);
    assert_eq!(l.raster.lose.len(), 1);
    assert!(l.bereiche.is_empty());
}

#[test]
fn holzbalken_tragen_nur_in_balkenrichtung() {
    let mut a = raum();
    a.balken = Some(0.);
    let l = loesung(&a);
    nah(l.bereiche[0].laenge, 7.2, 1e-9);
    // Linke und rechte Wand nehmen je die Hälfte, die Längswände nichts.
    nah(l.lager[1][0], 18., 1e-9);
    nah(l.lager[3][0], 18., 1e-9);
    assert_eq!((l.lager[0][0], l.lager[2][0]), (0., 0.));
}

#[test]
fn abbruch_und_schluessel() {
    assert!(loesen(&raum(), true, &AtomicBool::new(true)).is_err());
    let mut a = raum();
    let alt = a.schluessel();
    assert_eq!(alt, raum().schluessel());
    a.nutzlast = 2.;
    assert_ne!(alt, a.schluessel());
}
