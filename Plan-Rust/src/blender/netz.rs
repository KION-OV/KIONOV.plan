//! Indiziertes Dreiecksnetz in Projektmetern und seine Netzprüfung.
//! Umlaufsinn wie bei den Profilkörpern: Ein geschlossener Körper hat in
//! X rechts, Y unten, Z oben ein positives vorzeichenbehaftetes Volumen.
use super::*;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Netz {
    pub punkte: Vec<V>,
    pub flaechen: Vec<[u32; 3]>,
}

/// Kennwerte eines Netzes. `randkanten`, `mehrfach` und `gegenlaeufig`
/// zählen Kanten, `doppelt` Dreiecke und `lose` unbenutzte Punkte.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Zustand {
    pub randkanten: usize,
    pub mehrfach: usize,
    pub gegenlaeufig: usize,
    pub doppelt: usize,
    pub lose: usize,
    pub flaeche: f64,
    pub volumen: f64,
}
impl Zustand {
    pub fn geschlossen(&self) -> bool {
        self.randkanten + self.mehrfach + self.gegenlaeufig + self.doppelt == 0
    }
    pub fn volumentext(&self) -> String {
        if self.geschlossen() {
            format!("{} m³", zahl(self.volumen, 4))
        } else {
            "offenes Netz, kein Volumen".into()
        }
    }
}

pub(super) fn minus(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] - b[i])
}
pub(super) fn kreuz(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
pub(super) fn skalar(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub(super) fn laenge(a: V) -> f64 {
    skalar(a, a).sqrt()
}
/// Gleicher Umlaufsinn, unabhängig vom Startpunkt.
pub(super) fn geordnet([a, b, c]: [u32; 3]) -> [u32; 3] {
    if a <= b && a <= c {
        [a, b, c]
    } else if b <= a && b <= c {
        [b, c, a]
    } else {
        [c, a, b]
    }
}

impl Netz {
    pub fn dreieck(&self, f: [u32; 3]) -> [V; 3] {
        f.map(|i| self.punkte[i as usize])
    }
    /// Nur was die Datei selbst betrifft: Größe, Zahlen und Verweise.
    pub fn pruefe(&self) -> R<()> {
        if self.punkte.len() < 3 || self.flaechen.is_empty() {
            return Err("Das Netz ist leer.".into());
        }
        if self.flaechen.len() > MAX_TEIL || self.punkte.len() > 3 * MAX_TEIL {
            return Err(format!(
                "Ein Teil hat mehr als {MAX_TEIL} Dreiecke. In Blender vereinfachen."
            ));
        }
        if !self.punkte.iter().flatten().all(|v| v.abs() <= 1e6) {
            return Err("Netzpunkte liegen außerhalb des Projektbereichs.".into());
        }
        let n = self.punkte.len() as u32;
        if self
            .flaechen
            .iter()
            .any(|&[a, b, c]| a >= n || b >= n || c >= n || a == b || b == c || a == c)
        {
            return Err("Ein Dreieck verweist auf fehlende oder gleiche Punkte.".into());
        }
        Ok(())
    }
    /// Setzt gültige Verweise voraus, siehe [`Netz::pruefe`].
    pub fn zustand(&self) -> Zustand {
        let mut z = Zustand::default();
        let mut kanten = HashMap::<(u32, u32), [u32; 2]>::with_capacity(self.flaechen.len() * 2);
        let mut gesehen = HashSet::with_capacity(self.flaechen.len());
        let mut benutzt = vec![false; self.punkte.len()];
        let o = self.punkte.first().copied().unwrap_or_default();
        for &f in &self.flaechen {
            let [a, b, c] = self.dreieck(f).map(|p| minus(p, o));
            z.flaeche += laenge(kreuz(minus(b, a), minus(c, a))) * 0.5;
            z.volumen += skalar(a, kreuz(b, c)) / 6.;
            let mut ids = f;
            ids.sort_unstable();
            z.doppelt += usize::from(!gesehen.insert(ids));
            for k in 0..3 {
                let (u, v) = (f[k], f[(k + 1) % 3]);
                kanten.entry((u.min(v), u.max(v))).or_default()[usize::from(u > v)] += 1;
                benutzt[u as usize] = true;
            }
        }
        for [vor, zurueck] in kanten.into_values() {
            match vor + zurueck {
                1 => z.randkanten += 1,
                2 => z.gegenlaeufig += usize::from(vor != 1),
                _ => z.mehrfach += 1,
            }
        }
        z.lose = benutzt.iter().filter(|b| !**b).count();
        z
    }
    /// Dreiecke, deren kleinste Höhe unter der Dateiauflösung von 1 µm liegt.
    pub fn entartet(&self, auswahl: &[usize]) -> usize {
        auswahl
            .iter()
            .filter(|&&i| {
                let [a, b, c] = self.dreieck(self.flaechen[i]);
                let (u, v, w) = (minus(b, a), minus(c, a), minus(c, b));
                let lang = laenge(u).max(laenge(v)).max(laenge(w));
                laenge(kreuz(u, v)) <= lang * 1e-6
            })
            .count()
    }
    /// Entfernt Punkte, die kein Dreieck verwendet.
    pub fn ohne_lose(&mut self) {
        let mut ziel = vec![None; self.punkte.len()];
        let mut punkte = Vec::with_capacity(self.punkte.len());
        let mut benutzt = vec![false; self.punkte.len()];
        for &i in self.flaechen.iter().flatten() {
            benutzt[i as usize] = true;
        }
        for (i, p) in self.punkte.iter().enumerate() {
            if benutzt[i] {
                ziel[i] = Some(punkte.len() as u32);
                punkte.push(*p);
            }
        }
        for i in self.flaechen.iter_mut().flatten() {
            if let Some(neu) = ziel[*i as usize] {
                *i = neu;
            }
        }
        self.punkte = punkte;
    }
}
pub(super) fn grenzen<'a>(punkte: impl IntoIterator<Item = &'a V>) -> [V; 2] {
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for p in punkte {
        for i in 0..3 {
            lo[i] = lo[i].min(p[i]);
            hi[i] = hi[i].max(p[i]);
        }
    }
    [lo, hi]
}

/// Zerlegt eine ebene oder leicht gewölbte Vielecksfläche in `n − 2`
/// Dreiecke. Punkte auf einer Kante bleiben Ecken, sonst entstünden in
/// geschlossenen Körpern scheinbar offene Kanten.
pub(super) fn zerlegen(p: &[V], ring: &[u32]) -> Option<Vec<[u32; 3]>> {
    let n = ring.len();
    if let &[a, b, c] = ring {
        return Some(vec![[a, b, c]]);
    }
    if !(4..=256).contains(&n) || ring.iter().collect::<HashSet<_>>().len() != n {
        return None;
    }
    let o = p[ring[0] as usize];
    let q = ring
        .iter()
        .map(|&i| minus(p[i as usize], o))
        .collect::<Vec<V>>();
    let mut normale = [0f64; 3];
    for i in 0..n {
        let k = kreuz(q[i], q[(i + 1) % n]);
        for j in 0..3 {
            normale[j] += k[j];
        }
    }
    let k = (0..3usize).max_by(|&a, &b| normale[a].abs().total_cmp(&normale[b].abs()))?;
    let doppelt = normale[k].abs();
    if doppelt <= 0. || !doppelt.is_finite() {
        return None;
    }
    let dreh = normale[k].signum();
    // In dieser Ebene läuft der Ring immer gegen den Uhrzeigersinn.
    let eben = q
        .iter()
        .map(|a| [a[(k + 1) % 3], a[(k + 2) % 3] * dreh])
        .collect::<Vec<[f64; 2]>>();
    let flaeche = |a: usize, b: usize, c: usize| -> f64 {
        let (a, b, c) = (eben[a], eben[b], eben[c]);
        (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
    };
    let weit = |u: usize, v: usize| -> f64 {
        (eben[u][0] - eben[v][0]).powi(2) + (eben[u][1] - eben[v][1]).powi(2)
    };
    let eps = doppelt * 1e-12;
    let mut rest = (0..n).collect::<Vec<usize>>();
    let mut out = Vec::with_capacity(n - 2);
    while rest.len() > 3 {
        let m = rest.len();
        let mut bestes: Option<(f64, usize)> = None;
        for i in 0..m {
            let (a, b, c) = (rest[(i + m - 1) % m], rest[i], rest[(i + 1) % m]);
            let f = flaeche(a, b, c);
            if f <= eps {
                continue;
            }
            let guete = f / weit(a, b).max(weit(b, c)).max(weit(a, c));
            if bestes.is_some_and(|(g, _)| g >= guete) {
                continue;
            }
            let frei = rest.iter().all(|&r| {
                r == a
                    || r == b
                    || r == c
                    || flaeche(a, b, r) < -eps
                    || flaeche(b, c, r) < -eps
                    || flaeche(c, a, r) < -eps
            });
            if frei {
                bestes = Some((guete, i));
            }
        }
        let (_, i) = bestes?;
        out.push([
            ring[rest[(i + m - 1) % m]],
            ring[rest[i]],
            ring[rest[(i + 1) % m]],
        ]);
        rest.remove(i);
    }
    if flaeche(rest[0], rest[1], rest[2]) <= eps {
        return None;
    }
    out.push([ring[rest[0]], ring[rest[1]], ring[rest[2]]]);
    Some(out)
}
