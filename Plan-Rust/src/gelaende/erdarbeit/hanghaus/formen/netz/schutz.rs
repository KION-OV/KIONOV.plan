//! LAND-02 · Was die Bearbeitungsgrenze außerhalb festhält: das Netz, die
//! Stützmauern und die Baugruben zum Zeitpunkt des Setzens.
use super::*;
use std::collections::{HashMap, HashSet};

/// So nah darf die Grenze an einem Punkt nicht vorbeilaufen.
const ABSTAND: f64 = 0.001;
/// Zwei Orte gelten als derselbe Punkt.
const ORT: f64 = 1e-5;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Fest {
    /// Eigens angelegte Punkte. Ihre Höhe ist endgültig.
    pub punkte: Vec<usize>,
    /// Netzkanten außerhalb, die keine Bruchkanten sind.
    pub kanten: Vec<[usize; 2]>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mauern: Vec<Wall>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gruben: Vec<Pit>,
}

fn abstand(p: Pt, a: Pt, b: Pt) -> f64 {
    let d = b - a;
    let s = ((p.x - a.x) * d.x + (p.y - a.y) * d.y) / (d.x * d.x + d.y * d.y);
    p.dist(a + d * s.clamp(0., 1.))
}
/// Liegt das Dreieck in der Grenze? Berührungen zählen als innerhalb.
fn darin(tri: [Pt; 3], ring: &[Pt]) -> bool {
    let m = (tri[0] + tri[1] + tri[2]) * (1. / 3.);
    terrain::enclosed(&tri.map(|p| p + (m - p) * 1e-6), ring)
}
impl Wall {
    fn grundriss(&self) -> [Pt; 4] {
        let d = self.b - self.a;
        let h = Pt::new(-d.y, d.x) * (self.width / 2. / self.a.dist(self.b));
        [self.a - h, self.b - h, self.b + h, self.a + h]
    }
}
impl Pit {
    /// Der Nachweis gehört nicht zur Lage der Grube.
    fn lage(&self) -> Self {
        Self {
            proof: None,
            ..self.clone()
        }
    }
    /// Aushub mit allen Flanken innerhalb der Grenze.
    fn innerhalb(&self, t: &Terrain, tin: &[[usize; 3]], datum: f64, ring: &[Pt]) -> R<bool> {
        let cut = grube::group(std::slice::from_ref(self), t, tin, datum)?;
        Ok(cut.iter().flat_map(|c| &c.steps).all(|s| {
            s.pieces
                .iter()
                .all(|(oben, _)| darin(oben.map(|q| Pt::new(q[0], q[1])), ring))
        }))
    }
}

impl Zone {
    /// Alle Punkte, auf die sich die Grenze stützt.
    pub(super) fn punkte(&self) -> impl Iterator<Item = usize> + '_ {
        self.ring
            .iter()
            .chain(self.cuts.iter().flat_map(|(e, c)| e.iter().chain(c)))
            .chain(
                self.fest
                    .iter()
                    .flat_map(|f| f.punkte.iter().chain(f.kanten.iter().flatten())),
            )
            .copied()
    }
    /// Ein Punkt entfällt, die folgenden rücken nach.
    pub(super) fn entferne(&mut self, k: usize) {
        if let Some(f) = &mut self.fest {
            f.punkte.retain(|&i| i != k);
        }
        let fest = self
            .fest
            .iter_mut()
            .flat_map(|f| f.punkte.iter_mut().chain(f.kanten.iter_mut().flatten()));
        for i in self
            .ring
            .iter_mut()
            .chain(
                self.cuts
                    .iter_mut()
                    .flat_map(|(e, c)| e.iter_mut().chain(c)),
            )
            .chain(fest)
        {
            if *i > k {
                *i -= 1;
            }
        }
    }
}

impl Forms {
    fn fest(&self) -> Option<&Fest> {
        self.zone.as_ref()?.fest.as_ref()
    }
    /// Von der Grenze angelegte Punkte mit endgültiger Höhe.
    pub(in super::super) fn festpunkte(&self) -> HashSet<usize> {
        self.fest()
            .map(|f| f.punkte.iter().copied().collect())
            .unwrap_or_default()
    }
    /// Hilfspunkte des festgehaltenen Netzes, ohne die Ecken der Grenze.
    pub(in super::super) fn hilfspunkte(&self) -> HashSet<usize> {
        let mut v = self.festpunkte();
        for k in self.zone.iter().flat_map(|z| &z.ring) {
            v.remove(k);
        }
        v
    }
    /// Schützt die Grenze auch Mauern und Baugruben?
    pub(in super::super) fn schuetzt_bauten(&self) -> bool {
        self.fest().is_some()
    }
    /// Bruchkanten ohne die nur festgehaltenen Netzkanten.
    pub(in super::super) fn bruchkanten(&self, t: &Terrain) -> Vec<[usize; 2]> {
        let Some(f) = self.fest() else {
            return t.breaks.clone();
        };
        let nur = f.kanten.iter().copied().collect::<HashSet<_>>();
        t.breaks
            .iter()
            .copied()
            .filter(|e| !nur.contains(e))
            .collect()
    }
    /// Stücke einer eigenen Kante, wenn die Grenze sie teilt.
    pub(super) fn stuecke(&self, e: [usize; 2]) -> Vec<[usize; 2]> {
        let teile = self
            .zone
            .as_ref()
            .filter(|z| z.fest.is_some())
            .and_then(|z| z.cuts.iter().find(|(k, _)| *k == e));
        let Some((_, mitte)) = teile else {
            return vec![e];
        };
        let v = [&[e[0]], mitte.as_slice(), &[e[1]]].concat();
        v.windows(2).map(|w| [w[0], w[1]]).collect()
    }

    /// Hält das Netz außerhalb fest. Wo eine Netzkante die Grenze kreuzt,
    /// entsteht ein Punkt auf der Fläche. So bleibt sie dort genau gleich.
    /// `zwang` nennt die Kanten, die auch ohne die Grenze gelten.
    pub(super) fn einfrieren(
        &mut self,
        s: &Study,
        ids: &[usize],
        zwang: &HashSet<(usize, usize)>,
    ) -> R<Fest> {
        let t = &s.surface;
        let ring = ids.iter().map(|&k| self.stelle(s, k)).collect::<Vec<_>>();
        let seiten = || ring.iter().zip(ring.iter().cycle().skip(1));
        for n in &t.points {
            let ecke = ring.iter().any(|q| q.dist(n.p) < ORT);
            if !ecke
                && seiten().any(|(&a, &b)| !terrain::on(n.p, a, b) && abstand(n.p, a, b) < ABSTAND)
            {
                return Err(format!(
                    "Die Grenze läuft weniger als 1 mm an Punkt {} vorbei. Den Punkt als Ecke wählen oder Abstand halten.",
                    n.code
                ));
            }
        }
        let grund = s.grund.points.len();
        let mut belegt = t
            .points
            .iter()
            .chain(&self.nodes)
            .map(|n| n.code.clone())
            .collect::<HashSet<_>>();
        let mut nummer = 1;
        let mut neu = ids
            .iter()
            .map(|&k| (k, self.stelle(s, k)))
            .collect::<Vec<_>>();
        let mut setze = |f: &mut Self, p: Pt, z: f64| -> R<usize> {
            if let Some((k, _)) = neu.iter().find(|(_, q)| q.dist(p) < ORT) {
                return Ok(*k);
            }
            let k = grund + f.nodes.len();
            if k >= PUNKTE {
                return Err(format!(
                    "Mit dieser Grenze hätte das Netz mehr als {PUNKTE} Punkte."
                ));
            }
            while !belegt.insert(format!("BG{nummer}")) {
                nummer += 1;
            }
            f.nodes.push(terrain::Node {
                code: format!("BG{nummer}"),
                p,
                z,
            });
            neu.push((k, p));
            Ok(k)
        };
        let kanten = s
            .tin
            .iter()
            .flat_map(|&[a, b, c]| [(a, b), (b, c), (c, a)])
            .map(|(a, b)| (a.min(b), a.max(b)))
            .collect::<BTreeSet<_>>();
        // Berechnete Schnittpunkte außerhalb werden zu festen Punkten.
        let mut ersatz = HashMap::new();
        let mut fest = Fest::default();
        for (a, b) in kanten {
            let (p, q) = (&t.points[a], &t.points[b]);
            let laenge = p.p.dist(q.p);
            let mut teile = vec![(0., p.p, Some(a)), (laenge, q.p, Some(b))];
            let ecken = ring.iter().copied().filter(|&r| terrain::on(r, p.p, q.p));
            let schnitte = seiten().filter_map(|(&c, &d)| terrain::crossing_point(p.p, q.p, c, d));
            for r in ecken.chain(schnitte) {
                if teile.iter().all(|(_, o, _)| o.dist(r) >= ORT) {
                    teile.push((p.p.dist(r), r, None));
                }
            }
            teile.sort_by(|x, y| x.0.total_cmp(&y.0));
            for w in teile.windows(2) {
                if terrain::inside((w[0].1 + w[1].1) * 0.5, &ring) {
                    continue;
                }
                let mut enden = [0; 2];
                for (k, &(l, ort, punkt)) in enden.iter_mut().zip(w) {
                    *k = match punkt {
                        Some(i) if i < s.ansprechbar => i,
                        Some(i) => match ersatz.get(&i) {
                            Some(&n) => n,
                            None => {
                                let n = setze(self, ort, t.points[i].z)?;
                                ersatz.insert(i, n);
                                n
                            }
                        },
                        None => setze(self, ort, p.z + (q.z - p.z) * (l / laenge))?,
                    };
                }
                // Auch Punkte, an denen nur Bruchkanten hängen, bleiben fest.
                fest.punkte.extend(enden.iter().filter(|&&k| k >= grund));
                if enden[0] != enden[1] && !zwang.contains(&(a, b)) {
                    fest.kanten.push(enden);
                }
            }
        }
        for w in &self.wall {
            if !terrain::enclosed(&w.grundriss(), &ring) {
                fest.mauern.push(*w);
            }
        }
        for g in &self.pit {
            if !g.innerhalb(t, &s.tin, s.site.datum, &ring)? {
                fest.gruben.push(g.lage());
            }
        }
        Ok(fest)
    }
    /// Mauern und Baugruben: Neues bleibt ganz innerhalb der Grenze, was beim
    /// Setzen außerhalb lag oder hinausreichte, bleibt unverändert.
    pub(in super::super) fn bauten_pruefen(
        &self,
        t: &Terrain,
        tin: &[[usize; 3]],
        datum: f64,
    ) -> R<()> {
        let (Some(fest), Some(ring)) = (self.fest(), self.zonenring(t)) else {
            return Ok(());
        };
        let weg = |was: &str| {
            Err(format!("{was} reicht über die Bearbeitungsgrenze hinaus und bleibt deshalb unverändert. Zum Ändern zuerst die Grenze aufheben."))
        };
        if fest.mauern.iter().any(|w| !self.wall.contains(w)) {
            return weg("Eine Stützmauer");
        }
        let gruben = self.pit.iter().map(Pit::lage).collect::<Vec<_>>();
        if fest.gruben.iter().any(|g| !gruben.contains(g)) {
            return weg("Eine Baugrube");
        }
        for (i, w) in self.wall.iter().enumerate() {
            if !fest.mauern.contains(w) && !terrain::enclosed(&w.grundriss(), &ring) {
                return Err(format!(
                    "Stützmauer {} liegt nicht vollständig innerhalb der Bearbeitungsgrenze.",
                    i + 1
                ));
            }
        }
        for (i, g) in gruben.iter().enumerate() {
            if !fest.gruben.contains(g) && !g.innerhalb(t, tin, datum, &ring)? {
                return Err(format!(
                    "Baugrube {} reicht mit ihren Flanken über die Bearbeitungsgrenze hinaus.",
                    i + 1
                ));
            }
        }
        Ok(())
    }
}
