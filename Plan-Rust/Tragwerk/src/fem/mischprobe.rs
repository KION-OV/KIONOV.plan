//! Zylindrische Biegung eines Plattenstreifens auf einem Kragstab.
//! Bei ν = 0 sind die freien Längsränder mit der eindimensionalen
//! Mindlin-Lösung verträglich. Ein starrer Querarm gibt alle Lasten
//! auf das Stabende. Es gibt keine sonstige Lagerung der Platte.
use super::*;
const L: f64 = 4.;
const B: f64 = 2.;
const T: f64 = 0.20;
const E: f64 = 30e6;
const Q: f64 = 8.;
const N: f64 = 10.;
const X: f64 = 4. / 3.;
const Y: f64 = 0.137;
fn netz(n: usize, innen: bool, raster: bool) -> Result<(Netz, usize, usize), String> {
    use crate::system::Körper;
    use std::collections::{BTreeMap, BTreeSet};
    let mut m = Netz::default();
    m.innenrotation = innen;
    m.faelle.push("G".into());
    for id in ["P", "S"] {
        m.material.insert(id.into(), [E, 0.]);
    }
    let t = Körper {
        id: "P".into(),
        b: T,
        h: T,
        flaeche: true,
        ..Default::default()
    };
    let ring = vec![
        [0., -B / 2., 0.],
        [L, -B / 2., 0.],
        [L, B / 2., 0.],
        [0., B / 2., 0.],
    ];
    let mut anker = ring.clone();
    anker.extend([[0., 0., 0.], [L, 0., 0.]]);
    let umriss = BTreeMap::from([(&t.id, vec![ring])]);
    let r = crate::polygon::vernetzen(&umriss, &mut anker, &[], Some(1.), raster)?;
    let mut lasten = BTreeMap::new();
    r[&t.id].einbauen(&mut m, &t, n, &mut lasten, &mut BTreeSet::new())?;
    for (i, a) in lasten {
        m.lasten.push((i, 2, -Q * a, 0));
    }
    let index = |x: f64| m.punkte.iter().position(|&p| p == [x, 0., 0.]).unwrap();
    let (mitte, tip) = (index(0.), index(L));
    // Die Endzuglast liegt nur auf der Stirnkante. Die Nachbarlängen
    // bestimmen die Knotenbeiträge, auch im unregelmäßigen Raster.
    let mut ende = vec![];
    for (i, &p) in m.punkte.iter().enumerate() {
        if p[0] == L {
            ende.push((p[1], i));
        }
        if p[0] == 0. && i != mitte {
            m.arme.push(Arm {
                id: "P".into(),
                ziel: "S".into(),
                bezug: mitte,
                ende: i,
                vektor: p,
            });
        }
    }
    ende.sort_by(|x, y| x.0.total_cmp(&y.0));
    for q in ende.windows(2) {
        for &(_, i) in q {
            m.lasten.push((i, 0, N * (q[1].0 - q[0].0) / 2., 0));
        }
    }
    let start = m.knoten([-1., 0., 0.]);
    m.lager.insert(start);
    m.fix.insert(start, [true; 6]);
    m.staebe.push((start, mitte, 0.4, 0.5, "S".into()));
    Ok((m, mitte, tip))
}
fn soll(x: f64) -> [f64; 3] {
    [N, Q * (L - x).powi(2) / 2., -Q * (L - x)]
}
fn probe(n: usize, innen: bool, raster: bool) -> Result<[f64; 6], String> {
    let (m, kopf, spitze) = netz(n, innen, raster)?;
    let l = rechnen(&m, false)?;
    let f = &l.faelle[0];
    assert!(f.fehler < 1e-6 && f.arbeit.as_ref().unwrap().rest().abs() < 1e-7);
    let [p, m0] = [Q * B * L, Q * B * L * L / 2.];
    let ei = E * 0.4 * 0.5_f64.powi(3) / 12.;
    let beta = (p / 2. + m0) / ei;
    let w = (p / 3. + m0 / 2.) / ei;
    let tip = 1000.
        * (w + L * beta
            + Q * L.powi(4) / (8. * (E * T.powi(3) / 12.))
            + Q * L.powi(2) / (2. * (5. * E * T / 12.)));
    assert!(
        (f.reaktion[2] - p).abs() < 1e-6
            && (f.reaktion[4] + m0).abs() < 1e-6
            && (f.lager[0][4] + m0 + p).abs() < 1e-6,
        "Am Ursprung {:?}, am Stabfuß {:?}",
        f.reaktion,
        f.lager[0]
    );
    assert!((f.enden[0][10] - m0).abs() < 1e-6 && (f.enden[0][8] + p).abs() < 1e-6);
    assert!((f.u[kopf][2] + w * 1000.).abs() < 1e-6 && (f.drehung[kopf][1] - beta).abs() < 1e-9);
    let mut schnitt = [0.; 3];
    let mut lokal = None;
    let mut quadrat = [0.; 3];
    let mut untergrenze = 0.;
    let mut breite = 0.;
    let mut fl = 0.;
    for (i, (k, _, _)) in m.schalen.iter().enumerate() {
        let v = Verlauf::neu(&m, f, i)?;
        let a = m.punkte[k[0]];
        let b = m.punkte[k[1]];
        let c = m.punkte[k[2]];
        let area = norm(kreuz(abzug(b, a), abzug(c, a))) / 2.;
        // Qx = A + C y kann die Steigung dQx/dx = q nicht
        // abbilden. Die Bestapproximation ist eine lineare Regression
        // von x auf y über die Dreiecksfläche. Selbst unabhängig je
        // Element frei wählbare A und C können nicht besser sein.
        let kov = |i: usize, j: usize| {
            let differenz = |p: Punkt, k: usize| p[k] - (a[k] + b[k] + c[k]) / 3.;
            [a, b, c]
                .into_iter()
                .map(|p| differenz(p, i) * differenz(p, j))
                .sum::<f64>()
                / 12.
        };
        untergrenze += area * Q.powi(2) * (kov(0, 0) - kov(0, 1).powi(2) / kov(1, 1));
        let feld = |p| {
            let r = v.bei(p);
            [r[0], r[3], r[6]]
        };
        // Zwei Punkte je geschnittenem Teilintervall. Die Schnittlinie
        // trifft keinen Knoten, der Messpunkt liegt im offenen Dreieck.
        let mut yy = vec![];
        for (u, w) in [(a, b), (b, c), (c, a)] {
            if (u[0] - X) * (w[0] - X) < 0. {
                yy.push(u[1] + (w[1] - u[1]) * (X - u[0]) / (w[0] - u[0]));
            }
        }
        if yy.len() == 2 {
            let h = (yy[1] - yy[0]).abs() / 2.;
            breite += 2. * h;
            for s in [-1., 1.] {
                let y = (yy[0] + yy[1]) / 2. + s * h / 3_f64.sqrt();
                let r = feld([X, y, 0.]);
                for j in 0..3 {
                    schnitt[j] += h * r[j] / B;
                }
            }
            if (Y - yy[0]) * (Y - yy[1]) < 0. {
                assert!(lokal.replace(feld([X, Y, 0.])).is_none());
            }
        }
        // Exaktes Quadratintegral des Feldfehlers bis Grad vier.
        for (t, w) in [
            (0.445948490915965, 0.223381589678011),
            (0.091576213509771, 0.109951743655322),
        ] {
            for u in [a, b, c] {
                let r = std::array::from_fn(|j| t * (a[j] + b[j] + c[j]) + (1. - 3. * t) * u[j]);
                let z = feld(r);
                for j in 0..3 {
                    quadrat[j] += area * w * (z[j] - soll(r[0])[j]).powi(2);
                }
            }
        }
        fl += area;
    }
    let rms = quadrat.map(|v| (v / fl).sqrt());
    let grenze = (untergrenze / fl).sqrt();
    assert!(grenze > 0. && rms[2] + 1e-10 >= grenze);
    let lokal = lokal.unwrap();
    let dw = -f.u[spitze][2] - tip;
    assert!((breite - B).abs() < 1e-9 && (fl - L * B).abs() < 1e-9 && rms[0] < 1e-6);
    println!("n={n} innen={innen} raster={raster} dW={dw:.6} Schnitt {schnitt:.5?} lokal {lokal:.5?} RMS {rms:.5?} Qx-Untergrenze {grenze:.6}");
    Ok([
        dw.abs(),
        rms[1],
        rms[2],
        (schnitt[1] - soll(X)[1]).abs(),
        (schnitt[2] - soll(X)[2]).abs(),
        (lokal[2] - soll(X)[2]).abs(),
    ])
}
#[test]
fn kragstreifen_mit_stab() -> Result<(), String> {
    println!("Soll bei x={X:.4} m · Nx, Mx, Qx {:.6?}", soll(X));
    for innen in [false, true] {
        let mut schub = [0.; 4];
        for raster in [false, true] {
            let mut vorher = [f64::INFINITY; 6];
            for (j, n) in [1, 2, 4, 8].into_iter().enumerate() {
                let jetzt = probe(n, innen, raster)?;
                assert!(jetzt[1] < vorher[1] && jetzt[2] < vorher[2]);
                if !raster {
                    schub[j] = jetzt[2];
                }
                if raster && !innen {
                    assert!(jetzt[2] < schub[j]);
                }
                if n == 8 {
                    // Schnittziel wie im Gebäudelauf. Keine Übertragung
                    // der Aussage auf das gesamte Feld oder den Messpunkt.
                    assert!(jetzt[4] <= 0.01 + 0.01 * soll(X)[2].abs());
                    assert!(
                        jetzt[0]
                            < 0.001 + 0.01 * 1000. * Q * L.powi(4) / (8. * (E * T.powi(3) / 12.))
                    );
                }
                vorher = jetzt;
            }
        }
    }
    Ok(())
}
