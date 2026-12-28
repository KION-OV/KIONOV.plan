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
    /// Gleiches Stück in Bauart, Maß, Material und Höhe.
    pub(crate) fn gleiche_ausfuehrung(&self, o: &Self) -> bool {
        self.asset == o.asset
            && self.shop == o.shop
            && self.family == o.family
            && self.finish == o.finish
            && self.size == o.size
            && self.offset == o.offset
    }
}
