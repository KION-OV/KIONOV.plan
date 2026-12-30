//! Tangentiale Kreisbögen auf der Rohrachse, getrennt von den editierbaren Knickpunkten.
use super::{
    raster::{geglaettet, laenge},
    Pt,
};

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Verlauf {
    pub punkte: Vec<Pt>,
    pub laenge: f64,
    pub boegen: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Engstelle {
    pub ort: Pt,
    pub maximum: f64,
}

/// An jedem Knick beansprucht der Bogen auf beiden Schenkeln r·tan(|φ|/2).
/// Benachbarte Bögen teilen sich den dazwischenliegenden geraden Abschnitt.
/// Die beiden Rohrenden sind offen, auch wenn sie im Plan zusammenfallen.
pub(super) fn runden(weg: &[Pt], radius: f64) -> Result<Verlauf, Engstelle> {
    let p = geglaettet(weg);
    if p.len() < 2 {
        return Err(Engstelle {
            ort: p.first().copied().unwrap_or_default(),
            maximum: 0.,
        });
    }
    let mut winkel = vec![0.; p.len()];
    let mut bedarf = vec![0.; p.len()];
    for (j, w) in p.windows(3).enumerate() {
        let a = w[1] - w[0];
        let b = w[2] - w[1];
        let phi = (a.x * b.y - a.y * b.x).atan2(a.x * b.x + a.y * b.y);
        if std::f64::consts::PI - phi.abs() < 1e-9 {
            return Err(Engstelle {
                ort: w[1],
                maximum: 0.,
            });
        }
        winkel[j + 1] = phi;
        bedarf[j + 1] = (0.5 * phi.abs()).tan();
    }
    let mut grenze = Engstelle {
        ort: p[0],
        maximum: f64::INFINITY,
    };
    for (j, w) in p.windows(2).enumerate() {
        let faktor = bedarf[j] + bedarf[j + 1];
        if faktor <= 0. {
            continue;
        }
        let maximum = w[0].dist(w[1]) / faktor;
        if maximum < grenze.maximum {
            grenze = Engstelle {
                ort: (w[0] + w[1]) * 0.5,
                maximum,
            };
        }
    }
    if radius > grenze.maximum + 1e-10 {
        return Err(grenze);
    }

    let mut aus = Verlauf {
        punkte: vec![p[0]],
        laenge: laenge(&p),
        boegen: 0,
    };
    for (j, w) in p.windows(3).enumerate() {
        let phi = winkel[j + 1];
        if phi.abs() < 1e-10 {
            continue;
        }
        let ein = (w[1] - w[0]) * w[0].dist(w[1]).recip();
        let an = w[1] - ein * (radius * bedarf[j + 1]);
        let mitte = an + Pt::new(-ein.y, ein.x) * (radius * phi.signum());
        let v = an - mitte;
        // Für Zeichnung und Flächenkontrolle maximal 0,25 mm Stichhöhe.
        let schritt = 2. * (1. - 0.00025 / radius).clamp(-1., 1.).acos();
        let n = (phi.abs() / schritt).ceil().max(2.) as usize;
        for i in 0..=n {
            let (s, c) = (phi * i as f64 / n as f64).sin_cos();
            let q = mitte + Pt::new(c * v.x - s * v.y, s * v.x + c * v.y);
            if q.dist(*aus.punkte.last().unwrap()) > 1e-9 {
                aus.punkte.push(q);
            }
        }
        aus.laenge += radius * (phi.abs() - 2. * bedarf[j + 1]);
        aus.boegen += 1;
    }
    let ende = *p.last().unwrap();
    if ende.dist(*aus.punkte.last().unwrap()) > 1e-9 {
        aus.punkte.push(ende);
    }
    Ok(aus)
}

#[test]
fn zwei_bogen_teilen_einen_schenkel() {
    let p = [
        Pt::default(),
        Pt::new(0.5, 0.),
        Pt::new(1., 0.),
        Pt::new(1., 0.1),
        Pt::new(0., 0.1),
    ];
    let v = runden(&p, 0.05).unwrap();
    assert_eq!(v.boegen, 2);
    assert!((v.laenge - (1.9 + std::f64::consts::PI * 0.05)).abs() < 1e-10);
    assert!(v.punkte.windows(2).all(|a| a[0].dist(a[1]) > 1e-9));
    let eng = runden(&p, 0.051).unwrap_err();
    assert!((eng.maximum - 0.05).abs() < 1e-10 && eng.ort == Pt::new(1., 0.05));
    assert_eq!(runden(&[p[0], p[1], p[0]], 0.02).unwrap_err().maximum, 0.);
}
