//! BIM-35 · Zuordnung eines Bauteils zu seinem Bauteiltyp für Raumtypen.
use super::*;
use crate::detail::Spec;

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
    /// Wandtypen des Projekts mit Nummer, Name und Dicke in Metern.
    pub(crate) fn wandtypen(&self) -> Vec<(u32, String, f64)> {
        let waende = self.definitions.iter().filter(|(_, d)| d.kind == Kind::Wall);
        waende.map(|(nr, d)| (*nr, d.name.clone(), d.mm[0] / 1000.)).collect()
    }
    /// Name, Dicke in Metern und Schichten eines Wandtyps.
    pub(crate) fn wandaufbau(&self, nummer: u32) -> Option<(String, f64, Option<Spec>)> {
        let d = self.definitions.get(&nummer).filter(|d| d.kind == Kind::Wall)?;
        let schichten = d.assembly.as_ref().map(|a| {
            let mut s = Spec::for_wall(a.mm() as f32);
            a.write(&mut s);
            s
        });
        Some((d.name.clone(), d.mm[0] / 1000., schichten))
    }
    pub(crate) fn gleiche_definition(&self, o: &Self, nummer: u32) -> bool {
        self.definitions.get(&nummer) == o.definitions.get(&nummer)
    }
}
