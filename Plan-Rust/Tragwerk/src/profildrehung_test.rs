//! STR-11 · Vergleichsrechnung zur Profildrehung an einer Kragstütze. Maßstab
//! sind die geschlossene Lösung der schiefen Biegung und derselbe Stab mit
//! getauschten Maßen, den der Rechenkern schon vorher ohne Drehung kannte.
use crate::{
    fem::{self, biegelinie::Linie, Lauf, Netz, Punkt},
    polygon::dot,
    stabschnitt::{achsen, auswerten, gedreht},
    system::{kreuz, Körper, System},
};

const H: f64 = 3.;
const E: f64 = 210e6;
const KOPF: Punkt = [7., -4., 0.];
const LINIE: Punkt = [2., 3., 0.];
const MASS: [f64; 2] = [0.12, 0.3];

fn nah(ist: f64, soll: f64, rel: f64) {
    assert!(
        (ist - soll).abs() <= rel * (1. + soll.abs()),
        "{ist:.12} statt {soll:.12}"
    );
}
/// Unten eingespannt, zwei Elemente. Fall 0 Kopflast, Fall 1 Streckenlast.
fn stuetze([b, h]: [f64; 2], grad: f64) -> (Netz, Lauf) {
    let mut m = Netz::default();
    m.faelle = vec!["Kopf".into(), "Strecke".into()];
    m.basisanzahl = 2;
    m.material.insert("S".into(), [E, 0.3]);
    let k = [0., H / 2., H].map(|z| m.knoten([0., 0., z]));
    m.staebe = vec![
        (k[0], k[1], b, h, "S".into()),
        (k[1], k[2], b, h, "S".into()),
    ];
    m.lager.insert(k[0]);
    m.fix.insert(k[0], [true; 6]);
    m.lasten = vec![(k[2], 0, KOPF[0], 0), (k[2], 1, KOPF[1], 0)];
    m.linien.insert("S".into(), vec![[0.; 3], LINIE]);
    if grad != 0. {
        m.profildrehung.insert("S".into(), grad);
    }
    let l = fem::rechnen(&m, false).unwrap();
    (m, l)
}
fn koerper([b, h]: [f64; 2], grad: f64) -> Körper {
    Körper {
        id: "S".into(),
        punkte: Some([[0.; 3], [0., 0., H]]),
        versatz: Some([0.; 3]),
        b,
        h,
        profildrehung: grad,
        ..Default::default()
    }
}

/// Legt ein Modell längs Welt-x samt Lagern und Lasten auf Welt-z um. Aus lokal
/// z wird Welt-y, also 90° Profildrehung. Alle Nachweise müssen gleich bleiben.
pub(crate) fn aufstellen(s: &mut System) {
    let um = |[x, y, z]: Punkt| [y, z, x];
    for t in &mut s.teile {
        t.punkte = t.punkte.map(|p| p.map(um));
        t.profildrehung = 90.;
    }
    for l in &mut s.lager {
        l.ort = um(l.ort);
        let [x, y, z, rx, ry, rz] = l.fix;
        l.fix = [y, z, x, ry, rz, rx];
    }
    for l in &mut s.lasten {
        l.v = um(l.v);
        l.punkt = l.punkt.map(um);
    }
}

#[test]
fn achsen_bleiben_rechtwinklig_und_ohne_drehung_gleich() {
    for d in [[0., 0., 3.], [0., 0., -2.], [4., 1., 0.], [1., 2., 3.]] {
        assert_eq!(gedreht(d, 0.), achsen(d));
        let [x, y, z] = achsen(d);
        assert_eq!(gedreht(d, 90.), [x, z, y.map(|v| 0. - v)]);
        for grad in [-135., -90., -30., 12.5, 45., 90., 180.] {
            let [a, b, c] = gedreht(d, grad);
            assert_eq!(a, x);
            nah(dot(b, c), 0., 1e-14);
            nah(dot(kreuz(b, c), a), 1., 1e-14);
            nah(dot(c, z), grad.to_radians().cos(), 1e-14);
        }
    }
    // Lotrecht nach oben dreht die lokale z-Achse im Grundriss gegen den
    // Uhrzeigersinn von Welt-x aus.
    let [_, _, z] = gedreht([0., 0., 1.], 30.);
    nah(z[0], 30_f64.to_radians().cos(), 1e-14);
    nah(z[1], 0.5, 1e-14);
}

#[test]
fn vierteldrehung_entspricht_getauschten_massen() {
    let [b, h] = MASS;
    let (m, l) = stuetze([b, h], 90.);
    let (n, v) = stuetze([h, b], 0.);
    for (x, y) in l.faelle.iter().zip(&v.faelle) {
        for (p, q) in
            x.u.iter()
                .chain(&x.drehung)
                .zip(y.u.iter().chain(&y.drehung))
        {
            (0..3).for_each(|j| nah(p[j], q[j], 1e-9));
        }
        for (p, q) in x.lager.iter().zip(&y.lager) {
            (0..6).for_each(|j| nah(p[j], q[j], 1e-9));
        }
        // Dieselben Kräfte, nur auf die gedrehten Achsen bezogen: y → z, z → −y.
        for (p, q) in x.enden.iter().zip(&y.enden) {
            for o in [0, 3, 6, 9] {
                nah(p[o], q[o], 1e-9);
                nah(p[o + 1], q[o + 2], 1e-9);
                nah(p[o + 2], -q[o + 1], 1e-9);
            }
        }
    }
    // Größte Biegespannung am Fuß als Größe, die nicht von den Achsen abhängt.
    let sigma = |m: &Netz, l: &Lauf, mass: [f64; 2], grad: f64| -> Vec<f64> {
        let r = auswerten(&koerper(mass, grad), m, l, &[0, 1]).unwrap();
        let [_, iy, iz, _] = Netz::rechteck(mass[0], mass[1]);
        r.cases
            .iter()
            .map(|c| {
                let w = c.samples[0].values;
                w[4].abs() * mass[1] / 2. / iy + w[5].abs() * mass[0] / 2. / iz
            })
            .collect()
    };
    let (a, c) = (sigma(&m, &l, [b, h], 90.), sigma(&n, &v, [h, b], 0.));
    assert!(a.iter().all(|s| *s > 1.));
    a.iter().zip(&c).for_each(|(x, y)| nah(*x, *y, 1e-9));
}

#[test]
fn schiefe_biegung_trifft_die_geschlossene_loesung() {
    let [b, h] = MASS;
    let [_, iy, iz, _] = Netz::rechteck(b, h);
    for grad in [0., 30., -67.5, 90.] {
        let (m, l) = stuetze(MASS, grad);
        let [_, y, z] = gedreht([0., 0., 1.], grad);
        // Verschiebung in mm für eine Last in ihren beiden Hauptrichtungen.
        let weg = |q: Punkt, nenner: f64, potenz: i32| -> Punkt {
            std::array::from_fn(|j| {
                1000. * H.powi(potenz) / (nenner * E)
                    * (dot(q, z) * z[j] / iy + dot(q, y) * y[j] / iz)
            })
        };
        for (fall, soll) in [(0, weg(KOPF, 3., 3)), (1, weg(LINIE, 8., 4))] {
            let ist = l.faelle[fall].u[2];
            (0..2).for_each(|j| nah(ist[j], soll[j], 1e-8));
        }
        // Biegelinie im Feld: w(L/2) = 5/16 · w(L) bei Kopflast.
        let mitte = Linie::neu(&m, &l.faelle[0], 0, 0).unwrap().u(1.);
        let kopf = weg(KOPF, 3., 3);
        (0..2).for_each(|j| nah(mitte[j], 0.3125 * kopf[j], 1e-8));
        let viertel = Linie::neu(&m, &l.faelle[0], 0, 0).unwrap().u(0.5);
        (0..2).for_each(|j| nah(viertel[j], 11. / 128. * kopf[j], 1e-8));
        // Einspannmoment in den gedrehten Achsen und im Raum.
        let r = auswerten(&koerper(MASS, grad), &m, &l, &[0, 1]).unwrap();
        let w = r.cases[0].samples[0].values;
        nah(w[4].abs(), dot(KOPF, z).abs() * H, 1e-8);
        nah(w[5].abs(), dot(KOPF, y).abs() * H, 1e-8);
        nah(l.faelle[0].reaktion[0].abs(), KOPF[0].abs(), 1e-8);
        nah(l.faelle[0].reaktion[1].abs(), KOPF[1].abs(), 1e-8);
    }
}

#[test]
fn schnittgroessen_verlangen_dieselbe_drehung_wie_das_netz() {
    let (m, l) = stuetze(MASS, 30.);
    for grad in [0., -30., 90.] {
        let e = auswerten(&koerper(MASS, grad), &m, &l, &[0, 1])
            .err()
            .unwrap();
        assert!(e.contains("widersprüchlich"), "{e}");
    }
}
