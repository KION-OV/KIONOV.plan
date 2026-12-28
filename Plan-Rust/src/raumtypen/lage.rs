//! Lage eines Vorkommens: spiegeln, drehen, verschieben. Vielfache von 90°
//! rechnen ohne Rundung, damit gemeinsame Wände genau aufeinander liegen.
use super::*;

/// Ein Punkt des Typs wird zuerst an der Achse x = 0 gespiegelt, dann um den
/// Ursprung gedreht und zuletzt an `ursprung` gesetzt.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Lage {
    pub ursprung: Pt,
    /// Drehung in Grad. Positiv dreht von der x-Achse zur y-Achse.
    #[serde(default)]
    pub winkel: f64,
    #[serde(default)]
    pub gespiegelt: bool,
}
impl Lage {
    pub fn an(ursprung: Pt) -> Self {
        Self { ursprung, ..Self::default() }
    }
    /// Setzt die Ecke mit den kleinsten Koordinaten des gedrehten und
    /// gespiegelten Rahmens auf `ecke`.
    pub fn an_ecke(typ: &Typ, ecke: Pt, winkel: f64, gespiegelt: bool) -> Self {
        let l = Self { ursprung: Pt::default(), winkel, gespiegelt };
        let (lo, _) = l.rahmen(typ);
        Self { ursprung: ecke - lo, ..l }
    }
    pub(super) fn pruefe(&self) -> R<()> {
        let u = self.ursprung;
        if u.x.is_finite() && u.y.is_finite() && u.x.abs().max(u.y.abs()) <= 1e5 && self.winkel.is_finite() {
            Ok(())
        } else {
            Err("Die Lage liegt außerhalb des Zeichenbereichs. Koordinaten in Metern und den Winkel in Grad angeben.".into())
        }
    }
    fn drehung(&self) -> (f64, f64) {
        let w = self.winkel.rem_euclid(360.);
        if w == 0. {
            (1., 0.)
        } else if w == 90. {
            (0., 1.)
        } else if w == 180. {
            (-1., 0.)
        } else if w == 270. {
            (0., -1.)
        } else {
            (w.to_radians().cos(), w.to_radians().sin())
        }
    }
    pub fn richtung(&self, v: Pt) -> Pt {
        let (c, s) = self.drehung();
        let x = if self.gespiegelt { -v.x } else { v.x };
        Pt::new(c * x - s * v.y, s * x + c * v.y)
    }
    pub fn punkt(&self, p: Pt) -> Pt {
        self.ursprung + self.richtung(p)
    }
    pub fn zurueck(&self, q: Pt) -> Pt {
        let d = q - self.ursprung;
        let (c, s) = self.drehung();
        let x = c * d.x + s * d.y;
        Pt::new(if self.gespiegelt { -x } else { x }, c * d.y - s * d.x)
    }
    /// Winkel eines Möbels in rad. Bei einer Spiegelung bleibt die
    /// Vorderseite vorne, die Breite läuft dann in die Gegenrichtung.
    pub fn moebelwinkel(&self, w: f64) -> f64 {
        let d = self.winkel.to_radians();
        if self.gespiegelt {
            d - w
        } else {
            d + w
        }
    }
    pub fn moebelwinkel_zurueck(&self, w: f64) -> f64 {
        let d = self.winkel.to_radians();
        if self.gespiegelt {
            d - w
        } else {
            w - d
        }
    }
    /// Drehung eines Bauteils in Grad, sonst wie [`Self::moebelwinkel`].
    pub fn grad(&self, w: f64) -> f64 {
        (if self.gespiegelt { self.winkel - w } else { self.winkel + w }).rem_euclid(360.)
    }
    pub fn grad_zurueck(&self, w: f64) -> f64 {
        (if self.gespiegelt { self.winkel - w } else { w - self.winkel }).rem_euclid(360.)
    }
    /// Vielfaches von 90°.
    pub fn rechtwinklig(&self) -> bool {
        let r = self.winkel.rem_euclid(90.);
        r.min(90. - r) <= 1e-9
    }
    /// Vertauscht die Drehung die x- und die y-Richtung?
    pub fn quer(&self) -> bool {
        self.drehung().0.abs() < 0.5
    }
    /// Lage eines Raums in einem Geschosstyp, gesehen vom Projekt.
    pub fn nach(&self, innen: &Self) -> Self {
        let w = if self.gespiegelt { self.winkel - innen.winkel } else { self.winkel + innen.winkel };
        Self {
            ursprung: self.punkt(innen.ursprung),
            winkel: w.rem_euclid(360.),
            gespiegelt: self.gespiegelt != innen.gespiegelt,
        }
    }
    /// Umkehrung von [`Self::nach`].
    pub fn innen(&self, aussen: &Self) -> Self {
        let w = aussen.winkel - self.winkel;
        Self {
            ursprung: self.zurueck(aussen.ursprung),
            winkel: (if self.gespiegelt { -w } else { w }).rem_euclid(360.),
            gespiegelt: self.gespiegelt != aussen.gespiegelt,
        }
    }
    pub fn gleich(&self, o: &Self) -> bool {
        let dw = (self.winkel - o.winkel).rem_euclid(360.);
        self.ursprung.dist(o.ursprung) <= TOL && dw.min(360. - dw) <= 1e-9 && self.gespiegelt == o.gespiegelt
    }
    /// Umgebendes Rechteck des eingesetzten Typs.
    pub fn rahmen(&self, typ: &Typ) -> (Pt, Pt) {
        let (lo, hi) = typ.rahmen();
        let ecken = [lo, Pt::new(hi.x, lo.y), hi, Pt::new(lo.x, hi.y)].map(|p| self.punkt(p));
        ecken.iter().fold((ecken[0], ecken[0]), |(l, h), p| {
            (Pt::new(l.x.min(p.x), l.y.min(p.y)), Pt::new(h.x.max(p.x), h.y.max(p.y)))
        })
    }
    pub fn text(&self) -> String {
        let mut t = format!("x {} · y {} m", zahl(self.ursprung.x, 2), zahl(self.ursprung.y, 2));
        let w = self.winkel.rem_euclid(360.);
        if w != 0. {
            t += &format!(" · {}° gedreht", zahl(w, 1).trim_end_matches(",0"));
        }
        if self.gespiegelt {
            t += " · gespiegelt";
        }
        t
    }
}
