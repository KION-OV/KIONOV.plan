//! LAND-11 · Wassermengen eines Regens auf den Einzugsgebieten.
//!
//! Volumen = Fläche · Abflussbeiwert · Regenhöhe. Volle Senken geben den Rest
//! an ihr nächstes Ziel weiter. Wann das Wasser dort ankommt, folgt daraus nicht.
use super::*;
use std::collections::{BTreeMap, BTreeSet};

/// Regenhöhe in Metern aus Regenspende in l/(s·ha) und Dauer in Minuten.
pub(in super::super::super) fn regenhoehe(spende: f64, dauer: f64) -> f64 {
    spende * dauer * 60. / 10_000. / 1000.
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(in super::super::super) struct Fuellung {
    pub zulauf: f64,
    pub bleibt: f64,
    pub ueber: f64,
}
/// Alle Mengen in m³.
#[derive(Clone, Debug, Default, PartialEq)]
pub(in super::super::super) struct Bilanz {
    pub gesamt: f64,
    /// Was am Ende ankommt, ohne das Wasser in den Senken.
    pub ziele: BTreeMap<Ziel, f64>,
    /// Eine Füllung je Senke.
    pub senken: Vec<Fuellung>,
}
impl Bilanz {
    #[cfg(test)]
    pub fn an(&self, z: Ziel) -> f64 {
        self.ziele.get(&z).copied().unwrap_or(0.)
    }
    pub fn in_senken(&self) -> f64 {
        self.senken.iter().map(|s| s.bleibt).sum()
    }
    /// Zulauf minus Verbleib. Null, wenn kein Wasser verloren geht.
    #[cfg(test)]
    pub fn rest(&self) -> f64 {
        self.gesamt - self.ziele.values().sum::<f64>() - self.in_senken()
    }
    fn dazu(&mut self, z: Ziel, v: f64) {
        match z {
            Ziel::Senke(i) => self.senken[i].zulauf += v,
            z => *self.ziele.entry(z).or_default() += v,
        }
    }
}
impl Lauf {
    /// Fehlt ein Abflussbeiwert, nennt der Fehler alle offenen Beläge.
    pub fn bilanz(
        &self,
        hoehe: f64,
        beiwert: impl Fn(u8) -> Option<f64>,
    ) -> Result<Bilanz, BTreeSet<u8>> {
        let offen = self
            .stuecke
            .iter()
            .map(|s| s.belag)
            .filter(|&b| beiwert(b).is_none())
            .collect::<BTreeSet<_>>();
        if !offen.is_empty() {
            return Err(offen);
        }
        let n = self.senken.len();
        let mut b = Bilanz {
            senken: vec![Fuellung::default(); n],
            ..Bilanz::default()
        };
        for s in &self.stuecke {
            let v = s.flaeche * beiwert(s.belag).unwrap_or(0.) * hoehe;
            b.gesamt += v;
            b.dazu(s.ziel, v);
        }
        // Jede Senke erst, wenn alle Zuläufe aus anderen Senken feststehen.
        let nach = |i: usize| match self.senken[i].ueber {
            Some((Ziel::Senke(j), _)) => Some(j),
            _ => None,
        };
        let mut warten = vec![0_usize; n];
        for j in (0..n).filter_map(nach) {
            warten[j] += 1;
        }
        let mut bereit = (0..n).filter(|&i| warten[i] == 0).collect::<Vec<_>>();
        while let Some(i) = bereit.pop() {
            let s = &self.senken[i];
            let zulauf = b.senken[i].zulauf;
            let bleibt = match s.ueber {
                Some(_) => zulauf.min(s.volumen),
                None => zulauf,
            };
            b.senken[i].bleibt = bleibt;
            b.senken[i].ueber = zulauf - bleibt;
            if let Some((z, _)) = s.ueber {
                b.dazu(z, zulauf - bleibt);
            }
            if let Some(j) = nach(i) {
                warten[j] -= 1;
                if warten[j] == 0 {
                    bereit.push(j);
                }
            }
        }
        Ok(b)
    }
}
