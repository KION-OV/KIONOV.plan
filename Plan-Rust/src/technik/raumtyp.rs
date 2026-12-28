//! BIM-35 · Stromkreis oder Luftsystem eines Punkts in einem Raumtyp.
use super::*;

/// Zuordnung ohne die Nummer des Bauteils. Ein Zwischenpunkt steht in den
/// Koordinaten des Typs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub(crate) struct Kreis(Node);

impl Kreis {
    pub fn gleich(&self, o: &Self) -> bool {
        let (a, b) = (&self.0, &o.0);
        let via = match (a.via, b.via) {
            (Some(p), Some(q)) => p.dist(q) <= 1e-6,
            (p, q) => p.is_none() && q.is_none(),
        };
        via && (a.air, a.group, a.value, a.bend) == (b.air, b.group, b.value, b.bend)
    }
    /// An einer Drehung um 90° tauschen „erst quer“ und „erst längs“.
    fn gelegt(&self, id: u32, lage: impl Fn(Pt) -> Pt, quer: bool) -> Self {
        let bend = match self.0.bend {
            Bend::Across if quer => Bend::Down,
            Bend::Down if quer => Bend::Across,
            b => b,
        };
        Self(Node { id, bend, via: self.0.via.map(lage), ..self.0.clone() })
    }
}

impl Systems {
    pub(crate) fn kreis(&self, id: u32, lage: impl Fn(Pt) -> Pt, quer: bool) -> Option<Kreis> {
        self.get(id).map(|n| Kreis(n.clone()).gelegt(0, lage, quer))
    }
    /// Ein neuer Punkt kommt ans Ende seines Kreises.
    pub(crate) fn kreis_setzen(&mut self, id: u32, kreis: Option<&Kreis>, lage: impl Fn(Pt) -> Pt, quer: bool) {
        let Some(k) = kreis.map(|k| k.gelegt(id, lage, quer).0) else {
            self.nodes.retain(|n| n.id != id);
            return;
        };
        match self.get_mut(id) {
            Some(n) => *n = k,
            None => self.nodes.push(k),
        }
    }
}

/// Leuchte mit Leistung im Stromkreis 1.
#[cfg(test)]
pub(crate) fn probe_leuchte(s: &mut Systems, id: u32, watt: f64) {
    s.nodes.push(Node { value: watt, ..Node::new(id, false, 1) });
}
/// Leistung aller Leuchten in W.
#[cfg(test)]
pub(crate) fn probe_watt(s: &Systems) -> f64 {
    s.nodes.iter().filter(|n| !n.air).map(|n| n.value).sum()
}
