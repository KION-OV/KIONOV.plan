//! ENT-04 · Lage eines Blatts im Modell. Gedreht und verschoben wird starr.
//! Weicht der Maßstab ab, wird das gemeldet und nicht still ausgeglichen.
use super::{masse::meter, R};
use crate::kern::Pt;
use serde::{Deserialize, Serialize};

/// Ein Blattpunkt wird erst gedreht, dann verschoben.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Lage {
    /// Drehung in Grad, im Plan im Uhrzeigersinn.
    pub grad: f64,
    pub versatz: Pt,
}
impl Lage {
    pub fn punkt(&self, p: Pt) -> Pt {
        self.gedreht(p) + self.versatz
    }
    /// Punkt des Modells auf dem Blatt.
    pub fn zurueck(&self, p: Pt) -> Pt {
        Self { grad: -self.grad, versatz: Pt::default() }.gedreht(p - self.versatz)
    }
    fn gedreht(&self, p: Pt) -> Pt {
        // Viertelkreise ohne Rundungsrest, damit Wände achsparallel bleiben.
        let (s, c) = match self.grad.rem_euclid(360.) {
            0. => (0., 1.),
            90. => (1., 0.),
            180. => (0., -1.),
            270. => (-1., 0.),
            g => g.to_radians().sin_cos(),
        };
        Pt::new(c * p.x - s * p.y, s * p.x + c * p.y)
    }
    pub(super) fn pruefe(&self) -> R<()> {
        let v = self.versatz;
        if !self.grad.is_finite() || self.grad.abs() > 360. || !(v.x.abs() <= 10_000. && v.y.abs() <= 10_000.) {
            return Err("Die Lage des Blatts ist ungültig.".into());
        }
        Ok(())
    }
}

/// Derselbe Punkt auf dem Blatt und im Modell, zum Beispiel eine Hausecke.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Passpunkt {
    pub blatt: Pt,
    pub modell: Pt,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Ausgleich {
    pub lage: Lage,
    /// Restabweichung je Punkt in Metern.
    pub rest: Vec<f64>,
    /// Länge im Modell durch Länge auf dem Blatt.
    pub massstab: f64,
}
impl Ausgleich {
    pub fn groesster(&self) -> f64 {
        self.rest.iter().copied().fold(0., f64::max)
    }
    pub fn text(&self) -> String {
        let mut t = format!("größte Restabweichung {} m", meter(self.groesster()));
        if (self.massstab - 1.).abs() > 0.005 {
            t.push_str(&format!(", Maßstab weicht um {:.1} % ab", (self.massstab - 1.) * 100.).replace('.', ",").replace('-', "−"));
        }
        t
    }
}

/// Starre Lage mit den kleinsten Fehlerquadraten. Bis ein halbes Grad neben
/// einem Viertelkreis gilt der Viertelkreis.
pub(crate) fn ausgleich(punkte: &[Passpunkt]) -> R<Ausgleich> {
    if punkte.len() < 2 {
        return Err("Zum Ausrichten mindestens zwei gemeinsame Punkte setzen.".into());
    }
    if punkte.iter().any(|p| [p.blatt.x, p.blatt.y, p.modell.x, p.modell.y].iter().any(|v| !v.is_finite() || v.abs() > 10_000.)) {
        return Err("Die gemeinsamen Punkte brauchen Koordinaten in Metern.".into());
    }
    let n = 1. / punkte.len() as f64;
    let mitte = |f: fn(&Passpunkt) -> Pt| punkte.iter().fold(Pt::default(), |s, p| s + f(p)) * n;
    let (b, m) = (mitte(|p| p.blatt), mitte(|p| p.modell));
    let (mut gleich, mut quer, mut weit_b, mut weit_m) = (0., 0., 0., 0.);
    for p in punkte {
        let (u, v) = (p.blatt - b, p.modell - m);
        gleich += u.x * v.x + u.y * v.y;
        quer += u.x * v.y - u.y * v.x;
        weit_b += u.x * u.x + u.y * u.y;
        weit_m += v.x * v.x + v.y * v.y;
    }
    if (weit_b * n).sqrt() < 0.25 || (weit_m * n).sqrt() < 0.25 {
        return Err("Die gemeinsamen Punkte liegen zu dicht beieinander.".into());
    }
    let mut grad = quer.atan2(gleich).to_degrees();
    let viertel = (grad / 90.).round() * 90.;
    if (grad - viertel).abs() <= 0.5 {
        grad = viertel;
    }
    let mut lage = Lage { grad: grad.rem_euclid(360.), versatz: Pt::default() };
    lage.versatz = m - lage.punkt(b);
    let rest = punkte.iter().map(|p| lage.punkt(p.blatt).dist(p.modell)).collect();
    let massstab = (weit_m / weit_b).sqrt();
    if !(0.8..=1.25).contains(&massstab) {
        return Err("Blatt und Modell haben einen verschiedenen Maßstab. Kontrollmaß und Punkte prüfen.".into());
    }
    Ok(Ausgleich { lage, rest, massstab })
}
