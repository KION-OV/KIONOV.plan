//! BIM-35 · Lage und Ausführung eines Möbels für Raumtypen.
use super::*;

impl Piece {
    pub(crate) fn mitte(&self) -> Pt {
        self.centre
    }
    pub(crate) fn winkel(&self) -> f64 {
        self.angle
    }
    /// Dasselbe Stück an einer anderen Stelle.
    pub(crate) fn an_stelle(&self, id: String, level: String, centre: Pt, angle: f64) -> Self {
        Self { id, level, centre, angle, automatic: false, ..self.clone() }
    }
    /// Dasselbe Stück seitenverkehrt, die Vorderseite bleibt vorne. Türen
    /// wechseln den Anschlag, Spüle und Schenkel die Seite. Zweimal gespiegelt
    /// ergibt wieder das Ausgangsstück.
    pub(crate) fn gespiegelt(&self) -> Self {
        let mut n = self.clone();
        if let Some(a) = &mut n.asset {
            a.spiegeln();
        } else if let Some(s) = &mut n.shop {
            s.spiegeln();
        } else if self.family == Family::Kitchen {
            n.gespiegelt = !self.gespiegelt;
        }
        n
    }
    /// Mitte der Spüle ab der linken Seite in m.
    #[cfg(test)]
    pub(crate) fn probe_spuele(&self) -> f64 {
        self.shop.as_ref().unwrap().sink_bay().unwrap().1
    }
    /// Gleiches Stück in Bauart, Maß, Material und Höhe.
    pub(crate) fn gleiche_ausfuehrung(&self, o: &Self) -> bool {
        self.asset == o.asset
            && self.shop == o.shop
            && self.family == o.family
            && self.finish == o.finish
            && self.size == o.size
            && self.offset == o.offset
            && self.gespiegelt == o.gespiegelt
    }
}

/// Küchenzeile mit Spülenschrank links für Prüffälle.
#[cfg(test)]
pub(crate) fn probe_kueche(b: &Book, ix: usize, mitte: Pt) -> Piece {
    let mut p = Piece::new(Family::Kitchen, b.identity.part("storey", ix));
    werkstatt::kuechenzeile().install(&mut p).unwrap();
    p.centre = mitte;
    p
}
/// Ein Ecksofa, ein Schrank mit ungleichen Fächern und eine einfache
/// Küchenzeile. Keines davon ist in sich symmetrisch.
#[cfg(test)]
pub(crate) fn probe_unsymmetrisch(b: &Book) -> Vec<Piece> {
    let level = b.identity.part("storey", 0);
    let mut out: Vec<Piece> = ["S05", "R05"].iter().map(|k| assets::probe(k, level.clone())).collect();
    out.push(Piece::new(Family::Kitchen, level));
    out
}
