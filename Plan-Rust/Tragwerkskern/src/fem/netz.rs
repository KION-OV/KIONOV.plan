//! Netz des Gebäudemodells. Gleich liegende Knoten werden gemeinsam genutzt.
use super::{abzug, norm, Punkt};
use std::collections::{BTreeSet, HashMap};
#[cfg(test)]
mod p27;
#[cfg(test)]
pub(super) use p27::aufbauen;
pub type Achse = (usize, usize, f64, f64, String);
pub type Feld = (Vec<usize>, f64, String);
/// Knotenanteil einer Flächenlast auf einem Rechteck, nur für den Prüfkörper P27.
pub(super) fn flaechenlast(q: f64, a: f64, b: f64) -> f64 {
    q * a * b / 4.
}
#[derive(Default, Clone)]
pub struct Netz {
    pub innenrotation: bool,
    pub design: Vec<crate::norm::Fall>,
    pub regelstand: String,
    pub iteration: Option<crate::system::Iteration>,
    pub verhalten: std::collections::BTreeMap<usize, crate::system::Verhalten>,
    pub kontakt: std::collections::BTreeMap<(usize, usize), i8>,
    pub punkte: Vec<Punkt>,
    pub arme: Vec<super::Arm>,
    pub staebe: Vec<Achse>,
    pub schalen: Vec<Feld>,
    pub segmentbasis: std::collections::BTreeMap<usize, [Punkt; 3]>,
    pub segmentlast: HashMap<usize, Vec<Punkt>>,
    pub rahmen: HashMap<String, [Punkt; 3]>,
    pub lager: BTreeSet<usize>,
    /// Lagerknoten ausschließlich aus Linienlagern oder Flächenbettung.
    /// Ein zusätzliches Punktlager am selben Knoten behält sein eigenes Zeichen.
    pub verteilt: BTreeSet<usize>,
    /// Über reale Teilflächen integrierte Bettungen. Die Freiheitsgrade
    /// bleiben auch bei einem Teilkontakt die der ursprünglichen Schale.
    pub polster: Vec<crate::polster::Feld>,
    pub lasten: Vec<(usize, usize, f64, usize)>,
    /// Resultierende jeder Eingabezeile im globalen Nullpunkt, kN / kNm.
    pub eingabezeilen: Vec<[f64; 6]>,
    pub sonderlasten: std::collections::BTreeMap<usize, [f64; 6]>,
    pub faelle: Vec<String>,
    pub basisanzahl: usize,
    pub linien: HashMap<String, Vec<Punkt>>,
    pub material: HashMap<String, [f64; 2]>,
    /// Lokale Membran-, Biege- und Schubsteifigkeit je ebener Schale in kN, m.
    pub orthotrop: HashMap<String, [[f64; 8]; 8]>,
    /// [A, Iy, Iz, J, G] in m², m⁴ und kN/m². Ohne Eintrag gilt das
    /// isotrope Vollrechteck mit den im Element gespeicherten Abmessungen.
    pub querschnitte: HashMap<String, [f64; 5]>,
    pub frei: HashMap<usize, [bool; 2]>,
    pub fix: HashMap<usize, [bool; 6]>,
    pub federn: HashMap<usize, [f64; 6]>,
    index: HashMap<[i64; 3], usize>,
}
impl Netz {
    pub fn rechteck(b: f64, h: f64) -> [f64; 4] {
        super::element::rechteck(b, h)
    }
    pub fn basis(&self, i: usize, id: &str) -> Option<&[Punkt; 3]> {
        self.segmentbasis.get(&i).or_else(|| self.rahmen.get(id))
    }
    pub fn bezug(&self, i: usize) -> String {
        let ids: BTreeSet<_> = self
            .staebe
            .iter()
            .filter(|(a, b, ..)| *a == i || *b == i)
            .map(|t| t.4.as_str())
            .chain(
                self.schalen
                    .iter()
                    .filter(|(q, ..)| q.contains(&i))
                    .map(|t| t.2.as_str()),
            )
            .chain(
                self.arme
                    .iter()
                    .filter(|a| a.bezug == i || a.ende == i)
                    .map(|a| a.id.as_str()),
            )
            .collect();
        format!(
            "K{i} bei {:.5?} m · {}",
            self.punkte[i],
            ids.into_iter().collect::<Vec<_>>().join(", ")
        )
    }
    pub fn knoten(&mut self, p: Punkt) -> usize {
        let key = p.map(|x| (x * 1e9).round() as i64);
        *self.index.entry(key).or_insert_with(|| {
            self.punkte.push(key.map(|x| x as f64 / 1e9));
            self.punkte.len() - 1
        })
    }
}

impl Netz {
    /// Breitensuche ab allen Lagern. Der Weg ist topologisch, keine Kraftaufteilung.
    pub fn pfad(&self, id: &str) -> Vec<usize> {
        let mut graph = vec![Vec::new(); self.punkte.len()];
        let mut ziel = BTreeSet::new();
        let mut kante = |a: usize, b: usize, k: &str| {
            graph[a].push(b);
            graph[b].push(a);
            if id == k {
                ziel.extend([a, b]);
            }
        };
        for (a, b, _, _, k) in &self.staebe {
            kante(*a, *b, k);
        }
        for (q, _, k) in &self.schalen {
            for (&a, &b) in q.iter().zip(q.iter().cycle().skip(1)) {
                kante(a, b, k);
            }
        }
        for arm in &self.arme {
            kante(arm.bezug, arm.ende, "");
        }
        let mut queue = std::collections::VecDeque::new();
        let mut parent = vec![None; graph.len()];
        for &i in &self.lager {
            queue.push_back(i);
            parent[i] = Some(i)
        }
        while let Some(i) = queue.pop_front() {
            if ziel.contains(&i) {
                let mut weg = vec![i];
                let mut k = i;
                while let Some(j) = parent[k] {
                    if j == k {
                        break;
                    }
                    weg.push(j);
                    k = j;
                }
                return weg;
            }
            for &j in &graph[i] {
                if parent[j].is_none() {
                    parent[j] = Some(i);
                    queue.push_back(j);
                }
            }
        }
        vec![]
    }
    pub fn pruefen(&self) -> Result<(), String> {
        let mut graph = vec![Vec::new(); self.punkte.len()];
        let mut kante = |a: usize, b: usize| {
            graph[a].push(b);
            graph[b].push(a)
        };
        for (a, b, w, h, id) in &self.staebe {
            if *w <= 0. || *h <= 0. || a == b {
                return Err(format!("{id} · Achse oder Querschnitt ungültig"));
            }
            kante(*a, *b);
        }
        for (index, (q, t, id)) in self.schalen.iter().enumerate() {
            if let &[i, j, k] = q.as_slice() {
                let [a, b, c] = [i, j, k].map(|r| self.punkte[r]);
                let n = super::kreuz(abzug(b, a), abzug(c, a));
                if *t <= 0.
                    || self
                        .basis(index, id)
                        .is_none_or(|achsen| crate::polygon::dot(n, achsen[2]) <= 1e-10)
                {
                    return Err(format!("{id} · ungültiges Dreieck bei {i}"));
                }
                kante(i, j);
                kante(j, k);
                kante(k, i);
                continue;
            }
            let [a, b, c, d] = [q[0], q[1], q[2], q[3]].map(|i| self.punkte[i]);
            let u = abzug(b, a);
            let v = abzug(d, a);
            if *t <= 0.
                || norm(super::kreuz(u, v)) < 1e-10
                || norm(abzug(abzug(c, d), u)) > 1e-7
                || u.into_iter().zip(v).map(|(x, y)| x * y).sum::<f64>().abs() > 1e-8
            {
                return Err(format!("{id} · verzerrtes Rechteck bei Knoten {}", q[0]));
            }
            for i in 0..4 {
                kante(q[i], q[(i + 1) % 4]);
            }
        }
        let mut gekoppelt = BTreeSet::new();
        if !self.arme.is_empty() {
            super::arm::Bindung::neu(self)?;
            for arm in &self.arme {
                kante(arm.bezug, arm.ende);
                gekoppelt.insert((arm.bezug.min(arm.ende), arm.bezug.max(arm.ende)));
            }
        }
        let mut besucht = self.lager.clone();
        let mut offen: Vec<_> = besucht.iter().copied().collect();
        while let Some(i) = offen.pop() {
            for &j in &graph[i] {
                if besucht.insert(j) {
                    offen.push(j)
                }
            }
        }
        for (q, _, id) in &self.schalen {
            if !besucht.contains(&q[0]) {
                return Err(format!(
                    "{id} · kein Lastpfad zum Lager bei Knoten {}",
                    q[0]
                ));
            }
        }
        for (a, _, _, _, id) in &self.staebe {
            if !besucht.contains(a) {
                return Err(format!("{id} · Anschluss zum Lager fehlt bei Knoten {a}"));
            }
        }
        // 20-mm-Würfel sind breiter als der Prüfbereich. Alle in Frage
        // kommenden Paare liegen im selben Würfel oder in einem der 26
        // Nachbarn. Den exakten Abstand und Ausnahmen erst am Paar prüfen.
        let mut raster = HashMap::<[i64; 3], Vec<usize>>::with_capacity(self.punkte.len());
        for (i, &p) in self.punkte.iter().enumerate() {
            if p.iter().any(|v| !v.is_finite() || v.abs() > 1e9) {
                return Err(format!(
                    "Knoten {i} außerhalb des räumlichen Rechenbereichs."
                ));
            }
            let z = p.map(|x| (x * 50.).floor() as i64);
            let mut fund = None;
            for dx in -1..=1 {
                for dy in -1..=1 {
                    for dz in -1..=1 {
                        if let Some(q) = raster.get(&[z[0] + dx, z[1] + dy, z[2] + dz]) {
                            for &j in q {
                                let dist = norm(abzug(p, self.punkte[j]));
                                if dist <= 0.01200001
                                    && !gekoppelt.contains(&(j, i))
                                    && fund.is_none_or(|(k, _)| j < k)
                                {
                                    fund = Some((j, dist));
                                }
                            }
                        }
                    }
                }
            }
            if let Some((j, dist)) = fund {
                return Err(format!(
                    "{} und {} · Abstand {:.2} mm. Kopplung ungeklärt.",
                    self.bezug(j),
                    self.bezug(i),
                    dist * 1000.
                ));
            }
            raster.entry(z).or_default().push(i);
        }
        Ok(())
    }
}

#[test]
fn abstand_auch_ueber_raumzellengrenzen() {
    let mut m = Netz::default();
    for xyz in [
        [-0.002, -0.002, -0.002],
        [0.002, 0.002, 0.002],
        [0.018, 0.018, 0.018],
    ] {
        let i = m.knoten(xyz);
        m.lager.insert(i);
    }
    assert!(m.pruefen().unwrap_err().contains("Abstand"));
    m.punkte[1] = [0.01000002, -0.002, -0.002];
    m.pruefen().unwrap();
    m.punkte[1] = [0.00999999, -0.002, -0.002];
    assert!(m.pruefen().unwrap_err().contains("Abstand"));
}
