//! LAND-11 · Dreiecksnetz, in das sich Punkte und Linien einsetzen lassen.
//!
//! Neue Punkte liegen auf der vorhandenen Fläche. Das Gelände ändert sich
//! dadurch nicht, nur die Dreiecke werden kleiner. Teildreiecke merken sich,
//! aus welchem Dreieck sie stammen, und behalten dessen Gefälle.
use super::*;

/// So nah gilt ein Ort als vorhandener Punkt.
pub(super) const NAH: f64 = 1e-4;

/// Was an einer eingesetzten Linie geschieht.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Linie {
    /// Bordstein oder Mauer mit Höhe über dem Gelände.
    Sperre(f64),
    Oeffnung(usize),
    Anlage(usize),
}
impl Linie {
    /// Eine Rinne geht vor eine Öffnung, diese vor einen Bordstein.
    fn mit(self, alt: Self) -> Self {
        match (self, alt) {
            (Self::Sperre(a), Self::Sperre(b)) => Self::Sperre(a.max(b)),
            (Self::Sperre(_), b) => b,
            (a, Self::Sperre(_)) => a,
            (Self::Oeffnung(_), Self::Anlage(k)) => Self::Anlage(k),
            (a, _) => a,
        }
    }
}

pub(super) fn kreuz(a: Pt, b: Pt) -> f64 {
    a.x * b.y - a.y * b.x
}
pub(super) fn skalar(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}
pub(super) fn lage(q: &V) -> Pt {
    Pt::new(q[0], q[1])
}

pub(super) struct Masche {
    pub orte: Vec<V>,
    pub dreiecke: Vec<[usize; 3]>,
    /// Nummer des Dreiecks im übergebenen Netz.
    pub herkunft: Vec<usize>,
    pub linien: HashMap<(usize, usize), Linie>,
    an: Vec<Vec<usize>>,
}
impl Masche {
    pub fn neu(orte: &[V], tin: &[[usize; 3]]) -> Self {
        let mut an = vec![vec![]; orte.len()];
        for (t, d) in tin.iter().enumerate() {
            for &k in d {
                an[k].push(t);
            }
        }
        Self {
            orte: orte.to_vec(),
            dreiecke: tin.to_vec(),
            herkunft: (0..tin.len()).collect(),
            linien: HashMap::new(),
            an,
        }
    }
    pub fn ort(&self, k: usize) -> Pt {
        lage(&self.orte[k])
    }
    fn schluessel(a: usize, b: usize) -> (usize, usize) {
        (a.min(b), a.max(b))
    }
    pub fn linie(&self, a: usize, b: usize) -> Option<Linie> {
        self.linien.get(&Self::schluessel(a, b)).copied()
    }
    fn merke(&mut self, a: usize, b: usize, l: Linie) {
        self.linien
            .entry(Self::schluessel(a, b))
            .and_modify(|alt| *alt = l.mit(*alt))
            .or_insert(l);
    }
    fn neuer_ort(&mut self, q: V) -> usize {
        self.orte.push(q);
        self.an.push(vec![]);
        self.orte.len() - 1
    }
    /// Setzt auf der Kante u – v einen Punkt in der Nähe von p ein.
    fn teile_kante(&mut self, u: usize, v: usize, p: Pt) -> usize {
        let (a, b) = (self.orte[u], self.orte[v]);
        let (pa, d) = (lage(&a), lage(&b) - lage(&a));
        let s = (skalar(p - pa, d) / skalar(d, d)).clamp(0., 1.);
        let x = self.neuer_ort(std::array::from_fn(|i| a[i] + (b[i] - a[i]) * s));
        let betroffen = self.an[u]
            .iter()
            .copied()
            .filter(|&t| self.dreiecke[t].contains(&v))
            .collect::<Vec<_>>();
        for t in betroffen {
            let alt = self.dreiecke[t];
            let ersetze = |weg: usize| alt.map(|k| if k == weg { x } else { k });
            let neu = self.dreiecke.len();
            // t behält u, das neue Dreieck behält v.
            self.dreiecke[t] = ersetze(v);
            self.dreiecke.push(ersetze(u));
            self.herkunft.push(self.herkunft[t]);
            self.an[v].retain(|&k| k != t);
            self.an[v].push(neu);
            self.an[x].extend([t, neu]);
            if let Some(&w) = alt.iter().find(|&&k| k != u && k != v) {
                self.an[w].push(neu);
            }
        }
        if let Some(l) = self.linien.remove(&Self::schluessel(u, v)) {
            self.linien.insert(Self::schluessel(u, x), l);
            self.linien.insert(Self::schluessel(x, v), l);
        }
        x
    }
    fn teile_dreieck(&mut self, t: usize, p: Pt) -> usize {
        let [a, b, c] = self.dreiecke[t];
        let q = [a, b, c].map(|k| self.ort(k));
        let zwei = kreuz(q[1] - q[0], q[2] - q[0]);
        let u = kreuz(q[2] - q[1], p - q[1]) / zwei;
        let w = kreuz(q[0] - q[2], p - q[2]) / zwei;
        let z = u * self.orte[a][2] + w * self.orte[b][2] + (1. - u - w) * self.orte[c][2];
        let x = self.neuer_ort([p.x, p.y, z]);
        let n = self.dreiecke.len();
        self.dreiecke[t] = [a, b, x];
        self.dreiecke.extend([[b, c, x], [c, a, x]]);
        self.herkunft.extend([self.herkunft[t]; 2]);
        self.an[c].retain(|&k| k != t);
        self.an[a].push(n + 1);
        self.an[b].push(n);
        self.an[c].extend([n, n + 1]);
        self.an[x].extend([t, n, n + 1]);
        x
    }
    /// Kleinster Abstand zu den Kanten, innen positiv, mit der Nummer der Kante.
    fn abstand(&self, t: usize, p: Pt) -> (f64, usize) {
        let q = self.dreiecke[t].map(|k| self.ort(k));
        let mut kleinster = (f64::INFINITY, 0);
        for i in 0..3 {
            let (a, d) = (q[i], q[(i + 1) % 3] - q[i]);
            let w = kreuz(d, p - a) / skalar(d, d).sqrt();
            if w < kleinster.0 {
                kleinster = (w, i);
            }
        }
        kleinster
    }
    /// Dreieck an einem Ort. Außerhalb des Geländes gibt es keines.
    pub fn dreieck(&self, p: Pt) -> Option<usize> {
        let mut bestes = (-NAH, None);
        for t in 0..self.dreiecke.len() {
            let w = self.abstand(t, p).0;
            if w > bestes.0 {
                bestes = (w, Some(t));
            }
        }
        bestes.1
    }
    /// Vorhandener oder neuer Punkt an einem Ort.
    pub fn punkt(&mut self, p: Pt) -> Option<usize> {
        let nah = (0..self.orte.len())
            .map(|k| (self.ort(k).dist(p), k))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .filter(|(d, _)| *d < NAH);
        if let Some((_, k)) = nah {
            return Some(k);
        }
        let t = self.dreieck(p)?;
        let (w, i) = self.abstand(t, p);
        if w < NAH {
            let d = self.dreiecke[t];
            Some(self.teile_kante(d[i], d[(i + 1) % 3], p))
        } else {
            Some(self.teile_dreieck(t, p))
        }
    }
    /// Führt eine Linie auf Dreieckskanten von a nach b.
    pub fn strecke(&mut self, a: usize, b: usize, art: Option<Linie>) -> R<()> {
        let mut c = a;
        for _ in 0..200_000 {
            if c == b {
                return Ok(());
            }
            let n = self.weiter(c, b)?;
            if let Some(l) = art {
                self.merke(c, n, l);
            }
            c = n;
        }
        Err("Eine Linie lässt sich nicht in das Gelände einsetzen.".into())
    }
    /// Nächster Punkt auf dem Weg von c nach b. Beide Punkte verbindet eine Kante.
    fn weiter(&mut self, c: usize, b: usize) -> R<usize> {
        let p = self.ort(c);
        let r = self.ort(b) - p;
        let len = skalar(r, r).sqrt();
        let mut auf: Option<(f64, usize)> = None;
        let mut gegen = None;
        for &t in &self.an[c] {
            let d = self.dreiecke[t];
            let i = d.iter().position(|&k| k == c).unwrap_or(0);
            let (u, w) = (d[(i + 1) % 3], d[(i + 2) % 3]);
            if u == b || w == b {
                return Ok(b);
            }
            for k in [u, w] {
                let q = self.ort(k) - p;
                let (vor, quer) = (skalar(q, r) / len, kreuz(r, q).abs() / len);
                if quer < NAH && vor > 0. && vor < len && auf.is_none_or(|(x, _)| vor < x) {
                    auf = Some((vor, k));
                }
            }
            if kreuz(self.ort(u) - p, r) > 0. && kreuz(r, self.ort(w) - p) > 0. {
                gegen = Some((u, w));
            }
        }
        if let Some((_, k)) = auf {
            return Ok(k);
        }
        let (u, w) = gegen.ok_or("Eine Linie verlässt das Gelände.")?;
        let (a, d) = (self.ort(u), self.ort(w) - self.ort(u));
        let x = p + r * (kreuz(a - p, d) / kreuz(r, d));
        if x.dist(a) < NAH {
            return Ok(u);
        }
        if x.dist(self.ort(w)) < NAH {
            return Ok(w);
        }
        Ok(self.teile_kante(u, w, x))
    }
}
