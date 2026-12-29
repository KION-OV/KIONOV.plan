//! LAND-13 · Lage eines Luftbilds im Gitter. Pixel zählen von der linken
//! oberen Bildecke nach rechts (u) und nach unten (v).
use super::*;

impl Luftbild {
    pub(crate) fn meter_je_px(&self) -> f64 {
        self.massstab as f64 * 0.0254 / self.karte.dpi
    }
    /// Richtung von Bild rechts und Bild oben, jeweils als Ost und Nord.
    fn achsen(&self) -> [XY; 2] {
        let (s, c) = self.nord.to_radians().sin_cos();
        [[c, -s], [s, c]]
    }
    /// Gitterkoordinate eines Pixels.
    pub(crate) fn gitter(&self, u: f64, v: f64) -> XY {
        let m = self.meter_je_px();
        let [rechts, oben] = self.achsen();
        let o = self.karte.ursprung;
        std::array::from_fn(|i| o[i] + u * m * rechts[i] - v * m * oben[i])
    }
    /// Pixel an einer Gitterkoordinate, auch außerhalb des Bilds.
    #[cfg(test)]
    pub(crate) fn pixel(&self, p: XY) -> [f64; 2] {
        let m = self.meter_je_px();
        let [rechts, oben] = self.achsen();
        let d = [p[0] - self.karte.ursprung[0], p[1] - self.karte.ursprung[1]];
        [(d[0] * rechts[0] + d[1] * rechts[1]) / m, -(d[0] * oben[0] + d[1] * oben[1]) / m]
    }
    /// Bildecken im Uhrzeigersinn ab links oben.
    pub(crate) fn ecken(&self) -> [XY; 4] {
        let (w, h) = (self.karte.breite_px as f64, self.karte.hoehe_px as f64);
        [self.gitter(0., 0.), self.gitter(w, 0.), self.gitter(w, h), self.gitter(0., h)]
    }
}
