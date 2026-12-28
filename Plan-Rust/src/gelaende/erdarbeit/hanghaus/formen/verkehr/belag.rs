//! LAND-08 · Belagsfarben im Geländebild, gleich im 3D-Editor und am Haus.
//!
//! Strecken und Stellplätze haben eigene Beläge. Beim Beispiel H1 bleiben
//! Zufahrt, Zugang und Terrasse auch mit gekoppelten Anschlüssen erkennbar,
//! solange die Außenanlagen auf ihrem Raster liegen.
use super::*;

pub(in crate::gelaende) const ASPHALT: [u8; 3] = [145, 155, 161];
pub(in crate::gelaende) const PFLASTER: [u8; 3] = [217, 209, 187];
pub(in crate::gelaende) const STELLPLATZ: [u8; 3] = [176, 186, 178];
/// Terrasse im Beispiel H1 und Farbe jeder Terrasse aus LAND-09.
pub(in crate::gelaende) const TERRASSE: [u8; 3] = [196, 159, 117];

#[derive(Default)]
pub(in crate::gelaende) struct Belaege {
    h1: bool,
    /// LAND-09 · Eine eigene Terrasse löst die gezeichnete aus H1 ab.
    terrasse: bool,
    flaechen: Vec<(Vec<Pt>, [u8; 3])>,
}
impl Belaege {
    pub(in super::super) fn neu(h1: bool, forms: &Forms, stand: &Stand) -> Self {
        let mut flaechen = vec![];
        if let Some(v) = &forms.verkehr {
            let platz = v.stellplaetze.iter();
            flaechen.extend(platz.map(|s| (s.ecken().to_vec(), STELLPLATZ)));
            // Ohne angepasstes Gelände fehlen die Kanten, an denen die Farbe
            // endet. Dann zeigt nur der Umriss die Strecke.
            for (s, a) in v.strecken.iter().zip(&stand.achsen).rev() {
                if s.gelaende {
                    let farbe = match s.nutzung {
                        Nutzung::Fahrt => ASPHALT,
                        Nutzung::Gang => PFLASTER,
                    };
                    flaechen.push((a.ring(), farbe));
                }
            }
        }
        Self {
            h1,
            terrasse: forms.garten.as_ref().is_some_and(|g| g.hat_terrasse()),
            flaechen,
        }
    }
    /// Farbe eines Geländedreiecks. `None` ist Grünfläche.
    pub(in crate::gelaende) fn farbe(&self, p: [V; 3]) -> Option<[u8; 3]> {
        let [x, y] = [0, 1].map(|i| (p[0][i] + p[1][i] + p[2][i]) / 3.);
        self.flaechen
            .iter()
            .find(|(r, _)| terrain::inside(Pt::new(x, y), r))
            .map(|(_, f)| *f)
            .or_else(|| cover(p).filter(|f| self.h1 && !(self.terrasse && *f == TERRASSE)))
    }
}
impl Forms {
    /// Ist das gespeicherte Ausgangsnetz das Raster der Außenanlagen H1? Die
    /// Höhen zählen nicht, die Beläge hängen allein an der Lage.
    pub(in super::super) fn h1_raster(&self, land: &Terrain) -> bool {
        let Some((Target::Points(t), _)) = &self.reference else {
            return false;
        };
        let (Ok(h1), Ok(messung)) = (design(0), survey()) else {
            return false;
        };
        t.source == h1.source
            && land == messung
            && t.points.len() == h1.points.len()
            && t.points.iter().zip(&h1.points).all(|(a, b)| a.p == b.p)
    }
}
impl Site {
    /// Beläge auf dem sichtbaren Gelände am Haus.
    pub(in crate::gelaende) fn belaege(&self, t: &Terrain, tin: &[[usize; 3]]) -> Belaege {
        if !self.work.as_ref().is_some_and(|w| w.design_3d) {
            return Belaege::default();
        }
        let forms = self.forms();
        let h1 = self.land.as_ref().is_some_and(|l| forms.h1_raster(l)) || self.hill_cover();
        let stand = Stand::neu(&forms, t, tin).unwrap_or_default();
        Belaege::neu(h1, &forms, &stand)
    }
}
