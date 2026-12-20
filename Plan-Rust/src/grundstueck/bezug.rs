//! Bezugssysteme für Kataster und Kontext. Gerechnet wird ausschließlich
//! lokal mit der Krüger-Reihe der transversalen Mercatorabbildung auf dem
//! GRS80. Für Gauß-Boaga (Monte Mario, Roma40) fehlt die amtliche
//! Datumsverschiebung. Diese Daten werden erkannt und gemeldet, aber nicht
//! in ein anderes System umgerechnet.
use serde::{Deserialize, Serialize};

type R<T> = Result<T, String>;
pub(crate) type XY = [f64; 2];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub(crate) enum Bezug {
    /// ETRS89 / UTM Zone 32N, EPSG:25832.
    Utm32,
    /// ETRS89 / UTM Zone 33N, EPSG:25833.
    Utm33,
    /// Monte Mario / Italy zone 1, EPSG:3003.
    GaussBoagaWest,
    /// Monte Mario / Italy zone 2, EPSG:3004.
    GaussBoagaOst,
    /// Geografische Koordinaten, Länge und Breite in Grad.
    Wgs84,
}

pub(crate) const ALLE: [Bezug; 5] = [
    Bezug::Utm32,
    Bezug::Utm33,
    Bezug::GaussBoagaWest,
    Bezug::GaussBoagaOst,
    Bezug::Wgs84,
];

/// Ergebnis der Erkennung eines Bezugstexts. Ein Alias ist fachlich
/// gleichwertig, wird im Bericht aber ausdrücklich genannt.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Erkannt {
    pub bezug: Bezug,
    /// Achsenfolge Breite vor Länge, etwa bei `urn:ogc:def:crs:EPSG::4326`.
    pub breite_zuerst: bool,
    pub hinweis: Option<String>,
}

impl Bezug {
    pub(crate) fn epsg(self) -> u32 {
        match self {
            Self::Utm32 => 25832,
            Self::Utm33 => 25833,
            Self::GaussBoagaWest => 3003,
            Self::GaussBoagaOst => 3004,
            Self::Wgs84 => 4326,
        }
    }
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Utm32 => "ETRS89 / UTM 32N",
            Self::Utm33 => "ETRS89 / UTM 33N",
            Self::GaussBoagaWest => "Monte Mario / Gauß-Boaga West",
            Self::GaussBoagaOst => "Monte Mario / Gauß-Boaga Ost",
            Self::Wgs84 => "WGS84 Länge/Breite",
        }
    }
    pub(crate) fn text(self) -> String {
        format!("EPSG:{} · {}", self.epsg(), self.name())
    }
    pub(crate) fn metrisch(self) -> bool {
        self != Self::Wgs84
    }
    pub(crate) fn gauss_boaga(self) -> bool {
        matches!(self, Self::GaussBoagaWest | Self::GaussBoagaOst)
    }
    /// Erkennt EPSG-Kennungen in den üblichen Schreibweisen von GeoJSON,
    /// GML und WFS. Unbekannte Systeme werden abgelehnt.
    pub(crate) fn erkennen(s: &str) -> R<Erkannt> {
        let t = s.trim();
        let low = t.to_ascii_lowercase();
        if low.contains("crs84") {
            return Ok(Erkannt {
                bezug: Self::Wgs84,
                breite_zuerst: false,
                hinweis: None,
            });
        }
        let digits: String = low
            .rsplit(|c: char| !c.is_ascii_digit())
            .find(|p| !p.is_empty())
            .unwrap_or("")
            .into();
        if !low.contains("epsg") || digits.is_empty() || digits.len() > 6 {
            return Err(format!(
                "Bezugssystem „{}“ nicht erkannt. EPSG:25832, 25833, 3003, 3004 oder 4326 angeben.",
                t.chars().take(80).collect::<String>()
            ));
        }
        // Die URN- und URL-Form legt für EPSG:4326 die Achsenfolge Breite,
        // Länge fest. Die Kurzform EPSG:4326 wird traditionell als Länge,
        // Breite geschrieben.
        let urn = low.starts_with("urn:") || low.starts_with("http");
        let code: u32 = digits.parse().map_err(|_| "EPSG-Kennung prüfen.")?;
        let alias = |b: Bezug, h: &str| Erkannt {
            bezug: b,
            breite_zuerst: false,
            hinweis: Some(h.to_owned()),
        };
        let r = match code {
            25832 => Erkannt { bezug: Self::Utm32, breite_zuerst: false, hinweis: None },
            25833 => Erkannt { bezug: Self::Utm33, breite_zuerst: false, hinweis: None },
            3003 => Erkannt { bezug: Self::GaussBoagaWest, breite_zuerst: false, hinweis: None },
            3004 => Erkannt { bezug: Self::GaussBoagaOst, breite_zuerst: false, hinweis: None },
            4326 | 4258 => Erkannt {
                bezug: Self::Wgs84,
                breite_zuerst: urn,
                hinweis: (code == 4258)
                    .then(|| "ETRS89 geografisch wie WGS84 behandelt. Unterschied unter 1 m.".into()),
            },
            6707 | 7791 => alias(Self::Utm32, "RDN2008 / UTM 32N wie ETRS89 / UTM 32N behandelt. Unterschied im Zentimeterbereich."),
            6708 | 7792 => alias(Self::Utm33, "RDN2008 / UTM 33N wie ETRS89 / UTM 33N behandelt. Unterschied im Zentimeterbereich."),
            32632 => alias(Self::Utm32, "WGS84 / UTM 32N wie ETRS89 / UTM 32N behandelt. Unterschied unter 1 m, vor Grenzarbeiten prüfen."),
            32633 => alias(Self::Utm33, "WGS84 / UTM 33N wie ETRS89 / UTM 33N behandelt. Unterschied unter 1 m, vor Grenzarbeiten prüfen."),
            31467 | 31468 | 5677 | 5678 | 4314 => {
                return Err(format!("EPSG:{code} (DHDN/Gauß-Krüger) ist nicht unterstützt. Kataster in ETRS89/UTM exportieren."))
            }
            _ => {
                return Err(format!(
                    "EPSG:{code} ist nicht unterstützt. EPSG:25832, 25833, 3003, 3004 oder 4326 verwenden."
                ))
            }
        };
        Ok(r)
    }
    /// Plausibler Wertebereich. Grob genug für Mitteleuropa und Italien,
    /// eng genug, um vertauschte Systeme sicher zu erkennen.
    pub(crate) fn plausibel(self, p: XY) -> bool {
        let [x, y] = p;
        match self {
            Self::Utm32 | Self::Utm33 => {
                (100_000.0..=900_000.).contains(&x) && (3_000_000.0..=8_000_000.).contains(&y)
            }
            Self::GaussBoagaWest => {
                (1_150_000.0..=1_850_000.).contains(&x) && (3_900_000.0..=5_300_000.).contains(&y)
            }
            Self::GaussBoagaOst => {
                (2_150_000.0..=2_850_000.).contains(&x) && (3_900_000.0..=5_300_000.).contains(&y)
            }
            Self::Wgs84 => (-180.0..=180.).contains(&x) && (-90.0..=90.).contains(&y),
        }
    }
    /// Welches unterstützte System passt zu den Werten? UTM 32 und 33 sind
    /// allein am Wertebereich nicht unterscheidbar und werden beide genannt.
    pub(crate) fn vermutet(p: XY) -> Vec<Bezug> {
        ALLE.into_iter().filter(|b| b.plausibel(p)).collect()
    }
    fn zentralmeridian(self) -> Option<f64> {
        match self {
            Self::Utm32 => Some(9.),
            Self::Utm33 => Some(15.),
            _ => None,
        }
    }
    /// UTM-Zone aus der Länge, beschränkt auf die beiden Zonen des Projekts.
    pub(crate) fn utm_fuer(laenge: f64) -> Bezug {
        if laenge < 12. {
            Self::Utm32
        } else {
            Self::Utm33
        }
    }
}

// GRS80
const A: f64 = 6_378_137.;
const F: f64 = 1. / 298.257_222_101;
const K0: f64 = 0.9996;
const E0: f64 = 500_000.;

struct Reihe {
    n: f64,
    a: f64,
    alpha: [f64; 3],
    beta: [f64; 3],
    delta: [f64; 3],
}
fn reihe() -> Reihe {
    let n = F / (2. - F);
    let (n2, n3) = (n * n, n * n * n);
    Reihe {
        n,
        a: A / (1. + n) * (1. + n2 / 4. + n2 * n2 / 64.),
        alpha: [
            n / 2. - 2. * n2 / 3. + 5. * n3 / 16.,
            13. * n2 / 48. - 3. * n3 / 5.,
            61. * n3 / 240.,
        ],
        beta: [
            n / 2. - 2. * n2 / 3. + 37. * n3 / 96.,
            n2 / 48. + n3 / 15.,
            17. * n3 / 480.,
        ],
        delta: [
            2. * n - 2. * n2 / 3. - 2. * n3,
            7. * n2 / 3. - 8. * n3 / 5.,
            56. * n3 / 15.,
        ],
    }
}

/// Gitterkoordinaten sowie Maßstabsfaktor und Meridiankonvergenz.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Abbildung {
    pub p: XY,
    /// Punktmaßstab der Abbildung, etwa 0,9996 am Zentralmeridian.
    pub faktor: f64,
    /// Winkel von Gitternord nach geografisch Nord im Uhrzeigersinn, Grad.
    pub konvergenz: f64,
}

/// Länge und Breite in Grad nach UTM 32N oder 33N.
pub(crate) fn utm(bezug: Bezug, laenge: f64, breite: f64) -> R<Abbildung> {
    let l0 = bezug.zentralmeridian().ok_or("Nur UTM 32N und 33N sind Ziele der Projektion.")?;
    if !(-80.0..=84.).contains(&breite) || !laenge.is_finite() || (laenge - l0).abs() > 12. {
        return Err(format!(
            "Länge {laenge:.4}° liegt zu weit außerhalb von {}.",
            bezug.name()
        ));
    }
    let r = reihe();
    let phi = breite.to_radians();
    let dl = (laenge - l0).to_radians();
    let c = 2. * r.n.sqrt() / (1. + r.n);
    let t = (phi.sin().atanh() - c * (c * phi.sin()).atanh()).sinh();
    let xi = (t / dl.cos()).atan();
    let eta = (dl.sin() / (1. + t * t).sqrt()).atanh();
    let (mut e, mut n, mut sigma, mut tau) = (eta, xi, 1., 0.);
    for (j, a) in r.alpha.iter().enumerate() {
        let k = 2. * (j + 1) as f64;
        e += a * (k * xi).cos() * (k * eta).sinh();
        n += a * (k * xi).sin() * (k * eta).cosh();
        sigma += k * a * (k * xi).cos() * (k * eta).cosh();
        tau += k * a * (k * xi).sin() * (k * eta).sinh();
    }
    let q = (1. - r.n) / (1. + r.n) * phi.tan();
    let faktor = K0 * r.a / A
        * ((1. + q * q) * (sigma * sigma + tau * tau) / (t * t + dl.cos().powi(2))).sqrt();
    let s = (1. + t * t).sqrt();
    let gamma = (tau * s + sigma * t * dl.tan()).atan2(sigma * s - tau * t * dl.tan());
    Ok(Abbildung {
        p: [E0 + K0 * r.a * e, K0 * r.a * n],
        faktor,
        // γ ist die Richtung von Gitternord, im Uhrzeigersinn ab geografisch
        // Nord gemessen. Gesucht ist die Gegenrichtung wie in der Vermessung.
        konvergenz: -gamma.to_degrees(),
    })
}

/// UTM 32N oder 33N nach Länge und Breite in Grad.
pub(crate) fn geografisch(bezug: Bezug, p: XY) -> R<XY> {
    let l0 = bezug.zentralmeridian().ok_or("Nur UTM lässt sich in Länge und Breite umrechnen.")?;
    if !bezug.plausibel(p) {
        return Err(format!("Koordinaten passen nicht zu {}.", bezug.name()));
    }
    let r = reihe();
    let xi = p[1] / (K0 * r.a);
    let eta = (p[0] - E0) / (K0 * r.a);
    let (mut x, mut y) = (xi, eta);
    for (j, b) in r.beta.iter().enumerate() {
        let k = 2. * (j + 1) as f64;
        x -= b * (k * xi).sin() * (k * eta).cosh();
        y -= b * (k * xi).cos() * (k * eta).sinh();
    }
    let chi = (x.sin() / y.cosh()).asin();
    let mut phi = chi;
    for (j, d) in r.delta.iter().enumerate() {
        phi += d * (2. * (j + 1) as f64 * chi).sin();
    }
    Ok([l0 + y.sinh().atan2(x.cos()).to_degrees(), phi.to_degrees()])
}

/// Rechnet einen Punkt zwischen den unterstützten Systemen um.
/// Gauß-Boaga bleibt ohne amtliche Datumsverschiebung bei sich.
pub(crate) fn umrechnen(von: Bezug, nach: Bezug, p: XY) -> R<XY> {
    if von == nach {
        return Ok(p);
    }
    if von.gauss_boaga() || nach.gauss_boaga() {
        return Err(format!(
            "{} → {}: Gauß-Boaga (Monte Mario/Roma40) erkannt. Die Datumsverschiebung braucht amtliche Gitter und ist nicht enthalten. Kataster im Zielsystem exportieren oder das Projekt in Gauß-Boaga führen.",
            von.name(),
            nach.name()
        ));
    }
    if !nach.metrisch() {
        return Err("Das Projekt braucht ein metrisches Zielsystem.".into());
    }
    let [l, b] = if von == Bezug::Wgs84 { p } else { geografisch(von, p)? };
    Ok(utm(nach, l, b)?.p)
}

/// Maßstab und Nordrichtung an einer Stelle im Zielsystem.
pub(crate) fn abbildung_bei(bezug: Bezug, p: XY) -> Option<Abbildung> {
    let [l, b] = geografisch(bezug, p).ok()?;
    utm(bezug, l, b).ok()
}
