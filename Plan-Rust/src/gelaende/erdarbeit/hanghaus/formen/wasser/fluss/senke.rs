//! LAND-11 · Senken mit Überlaufhöhe und Volumen.
//!
//! Vom Tiefpunkt aus steigt der Wasserspiegel, bis er an einer Stelle abfließt:
//! über einen Sattel, einen Bordstein, eine Schwelle oder die Grenze. Auf
//! ebenen Dreiecken liegt die niedrigste Stelle immer an einem Eckpunkt.
use super::*;
use std::{
    cmp::Reverse,
    collections::{BTreeSet, BinaryHeap, HashSet},
};

#[derive(Clone, Debug)]
pub(in super::super::super) struct Senke {
    /// Tiefster Punkt.
    pub ort: V,
    /// Überlaufhöhe. Ohne Angabe gibt es keinen Ablauf.
    pub spiegel: Option<f64>,
    /// Wohin das Wasser danach läuft und wo es übertritt.
    pub ueber: Option<(Ziel, V)>,
    pub volumen: f64,
    pub flaeche: f64,
    /// Wasserfläche beim Überlauf.
    pub wasser: Vec<Vec<V>>,
}
impl Senke {
    pub fn tiefe(&self) -> Option<f64> {
        self.spiegel.map(|s| s - self.ort[2])
    }
}
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Ort {
    Knoten(usize),
    Oeffnung(usize, usize),
}
struct Becken {
    spiegel: Option<f64>,
    ueber: Option<(Ziel, V)>,
    nass: Vec<usize>,
}
impl Lauf {
    fn fluten(&self, gruppe: &[usize]) -> Becken {
        let mut heap = BinaryHeap::new();
        for &p in gruppe {
            let k = self.tief[p];
            heap.push(Reverse((self.knoten[k].z, Ort::Knoten(k))));
        }
        let mut gesehen = HashSet::new();
        let mut nass = vec![];
        let mut stand = i64::MIN;
        while let Some(Reverse((h, ort))) = heap.pop() {
            stand = stand.max(h);
            let voll = |z: Ziel, k: usize, nass: Vec<usize>| Becken {
                spiegel: Some(stand as f64 / STUFE),
                ueber: Some((z, self.knoten[k].ort)),
                nass,
            };
            let k = match ort {
                Ort::Oeffnung(i, k) => return voll(Ziel::Oeffnung(i), k, nass),
                Ort::Knoten(k) => k,
            };
            if !gesehen.insert(k) {
                continue;
            }
            let q = &self.knoten[k];
            if let Some(z) = q.ziel.or(q.rand) {
                return voll(z, k, nass);
            }
            if q.z < stand {
                match self.ende[k].0 {
                    Ziel::Senke(p) if gruppe.contains(&p) => {}
                    z => return voll(z, k, nass),
                }
            }
            nass.push(k);
            for n in self.nachbarn(k) {
                heap.push(Reverse((stand.max(self.knoten[n].z), Ort::Knoten(n))));
            }
            for &(t, i) in &q.ecken {
                for e in [i, (i + 2) % 3] {
                    match self.rand[t][e] {
                        Rand::Sperre(hoehe, n, f) => {
                            // Derselbe Ort auf der anderen Seite.
                            let j = if e == i { (f + 1) % 3 } else { f };
                            let h = stufe(q.ort[2] + hoehe);
                            heap.push(Reverse((stand.max(h), Ort::Knoten(self.ecke[n][j]))));
                        }
                        Rand::Schwelle(o) => {
                            let h = self.oberkante[o].map_or(q.z, stufe).max(q.z);
                            heap.push(Reverse((stand.max(h), Ort::Oeffnung(o, k))));
                        }
                        _ => {}
                    }
                }
            }
        }
        Becken {
            spiegel: None,
            ueber: None,
            nass,
        }
    }
    /// Senken, die sich gegenseitig füllen, bilden zusammen eine größere.
    pub(super) fn senken_bilden(&mut self) {
        let n = self.tief.len();
        let mut von = (0..n).collect::<Vec<_>>();
        let mut gruppen = (0..n).map(|p| vec![p]).collect::<Vec<_>>();
        let mut becken = gruppen
            .iter()
            .map(|g| Some(self.fluten(g)))
            .collect::<Vec<Option<Becken>>>();
        // Senken, deren Überlauf in keinem Kreis endet.
        let mut fertig = vec![false; n];
        let mut start = 0;
        while start < n {
            let mut spur: Vec<usize> = vec![];
            let mut g = von[start];
            let kreis = loop {
                if fertig[g] {
                    break None;
                }
                if let Some(i) = spur.iter().position(|&s| s == g) {
                    break Some(i);
                }
                spur.push(g);
                match becken[g].as_ref().and_then(|b| b.ueber) {
                    Some((Ziel::Senke(p), _)) => g = von[p],
                    _ => break None,
                }
            };
            match kreis {
                None => {
                    for g in spur {
                        fertig[g] = true;
                    }
                    start += 1;
                }
                Some(i) => {
                    let ziel = spur[i];
                    for &g in &spur[i + 1..] {
                        let teil = std::mem::take(&mut gruppen[g]);
                        for &p in &teil {
                            von[p] = ziel;
                        }
                        gruppen[ziel].extend(teil);
                        becken[g] = None;
                    }
                    becken[ziel] = Some(self.fluten(&gruppen[ziel]));
                }
            }
        }
        let mut nummer = vec![0; n];
        let mut senken = vec![];
        for g in 0..n {
            let Some(b) = becken[g].take() else { continue };
            nummer[g] = senken.len();
            senken.push(self.senke(&gruppen[g], b));
        }
        self.senke_von = von.into_iter().map(|g| nummer[g]).collect();
        for s in &mut senken {
            if let Some((z, _)) = &mut s.ueber {
                *z = self.fertiges_ziel(*z);
            }
        }
        self.senken = senken;
        for i in 0..self.stuecke.len() {
            self.stuecke[i].ziel = self.fertiges_ziel(self.stuecke[i].ziel);
        }
    }
    fn senke(&self, gruppe: &[usize], b: Becken) -> Senke {
        let tiefster = gruppe
            .iter()
            .map(|&p| self.tief[p])
            .min_by_key(|&k| self.knoten[k].z)
            .unwrap_or(0);
        let mut s = Senke {
            ort: self.knoten[tiefster].ort,
            spiegel: b.spiegel,
            ueber: b.ueber,
            volumen: 0.,
            flaeche: 0.,
            wasser: vec![],
        };
        let Some(spiegel) = b.spiegel else {
            return s;
        };
        let dreiecke = b
            .nass
            .iter()
            .filter(|&&k| self.knoten[k].ort[2] < spiegel)
            .flat_map(|&k| self.knoten[k].ecken.iter().map(|e| e.0))
            .collect::<BTreeSet<_>>();
        for t in dreiecke {
            let ecken = schneide(&self.xyz(t), |q| spiegel - q[2]);
            for i in 1..ecken.len().saturating_sub(1) {
                let d = [ecken[0], ecken[i], ecken[i + 1]];
                let a = grundflaeche(&d);
                s.flaeche += a;
                s.volumen += a * d.iter().map(|q| spiegel - q[2]).sum::<f64>() / 3.;
            }
            if ecken.len() > 2 {
                s.wasser.push(ecken);
            }
        }
        s
    }
}
