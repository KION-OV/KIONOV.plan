//! BIM-35 · Zuordnung eines Bauteils zu seinem Bauteiltyp für Raumtypen.
use super::*;

impl TypeBook {
    /// Nummer des Bauteiltyps und die lokal gehaltenen Maße.
    pub(crate) fn zuordnung(&self, id: u32) -> Option<(u32, u8)> {
        self.links.get(&id).map(|l| (l.source, l.local))
    }
    /// Setzt oder löst die Zuordnung. Ein fehlender Bauteiltyp bleibt gelöst.
    pub(crate) fn zuordnen(&mut self, id: u32, kind: Kind, bezug: Option<(u32, u8)>) {
        match bezug.filter(|(n, _)| self.definitions.get(n).is_some_and(|d| d.kind == kind)) {
            Some((source, local)) => {
                self.links.insert(id, Link { source, local });
            }
            None => {
                self.links.remove(&id);
            }
        }
    }
    pub(crate) fn gleiche_definition(&self, o: &Self, nummer: u32) -> bool {
        self.definitions.get(&nummer) == o.definitions.get(&nummer)
    }
}
