//! LAND-08 · Strecken und Stellplätze in das geplante Gelände einsetzen. Die
//! Ränder und Querschnitte werden Bruchkanten. Punkte darin übernehmen die
//! Höhe der Fläche, Grundstücksgrenze und gesperrte Punkte bleiben stehen.
use super::*;

/// So nah gilt ein Ort als vorhandener Punkt.
const ORT: f64 = 1e-5;

fn ort(q: V) -> Pt {
    Pt::new(q[0], q[1])
}
pub(super) fn stellplatz(s: &Stellplatz, boden: impl Fn(Pt) -> Option<f64>) -> R<[V; 4]> {
    let [a, b, c, d] = s.ecken();
    let (Some(za), Some(zb)) = (boden(a), boden(b)) else {
        return Err(format!("{} · Die Kante liegt nicht auf dem Gelände.", s.name));
    };
    let tief = s.gefaelle / 100. * s.tiefe;
    Ok([v(a, za), v(b, zb), v(c, zb - tief), v(d, za - tief)])
}
/// Anteil des Lots auf der Strecke a → b.
fn anteil(p: Pt, a: Pt, b: Pt) -> f64 {
    let (d, q) = (b - a, p - a);
    ((q.x * d.x + q.y * d.y) / (d.x * d.x + d.y * d.y).max(1e-18)).clamp(0., 1.)
}
/// Höhe im Feld zwischen zwei Querschnitten. Auf den Rändern genau linear.
fn hoehe([l0, r0]: [V; 2], [l1, r1]: [V; 2], p: Pt) -> f64 {
    let auf = |a: V, b: V| a[2] + (b[2] - a[2]) * anteil(p, ort(a), ort(b));
    for (a, b) in [(l0, l1), (r0, r1), (l0, r0), (l1, r1)] {
        if terrain::on(p, ort(a), ort(b)) {
            return auf(a, b);
        }
    }
    let (d0, d1) = (
        hang::lot(p, [ort(l0), ort(r0)]),
        hang::lot(p, [ort(l1), ort(r1)]),
    );
    auf(l0, r0) + (auf(l1, r1) - auf(l0, r0)) * d0 / (d0 + d1).max(1e-12)
}

struct Einbau<'a> {
    t: &'a mut Terrain,
    plot: Vec<Pt>,
    fest: HashSet<usize>,
    gesperrt: HashSet<usize>,
    /// Punkte der Anschlüsse, die am EG oder an einer festen Höhe hängen.
    gekoppelt: HashSet<usize>,
    /// Bereits eingesetzte Flächen mit ihrem Umriss.
    da: Vec<(String, Vec<Pt>)>,
    nummer: usize,
}
impl Einbau<'_> {
    fn punkt(&mut self, p: Pt, z: f64) -> R<usize> {
        if let Some(k) = self.t.points.iter().position(|n| n.p.dist(p) < ORT) {
            return Ok(k);
        }
        if self.t.points.len() >= terrain::PUNKTE {
            return Err(format!(
                "Mit den Verkehrsflächen hätte das Netz mehr als {} Punkte.",
                terrain::PUNKTE
            ));
        }
        let code = loop {
            self.nummer += 1;
            let c = format!("W{}", self.nummer);
            if !self.t.points.iter().any(|n| n.code == c) {
                break c;
            }
        };
        self.t.points.push(terrain::Node { code, p, z });
        Ok(self.t.points.len() - 1)
    }
    /// Querschnitte von links nach rechts in Laufrichtung.
    fn flaeche(&mut self, name: &str, quer: &[[V; 2]]) -> R<()> {
        let fehler = |t: String| format!("{name} · {t}");
        let ring = quer
            .iter()
            .map(|q| ort(q[0]))
            .chain(quer.iter().rev().map(|q| ort(q[1])))
            .collect::<Vec<_>>();
        platte::pruefe(&ring).map_err(&fehler)?;
        if !terrain::enclosed(&ring, &self.plot) {
            return Err(fehler("Die Fläche reicht über das Grundstück hinaus.".into()));
        }
        if !self.t.clear_of_holes(&ring) {
            return Err(fehler("Die Fläche liegt über einer Aussparung.".into()));
        }
        let vorher = self.t.clone();
        let tin = vorher.triangulate()?;
        // Wo eine frühere Fläche oder die Grenze liegt, bleibt die Höhe.
        let pruefe = |s: &Self, p: Pt, z: f64| -> R<()> {
            let alt = vorher.height(&tin, p).unwrap_or(z);
            if (alt - z).abs() <= hang::GLEICH {
                return Ok(());
            }
            let wo = format!("bei X {} · Y {}", netz::meter(p.x), netz::meter(p.y));
            let hoehen = format!(
                "Dort liegt das Gelände auf {} m, die Fläche braucht {} m.",
                netz::meter(alt),
                netz::meter(z)
            );
            if boundary(&vorher, p) {
                return Err(fehler(format!(
                    "Die Grundstücksgrenze {wo} bleibt fest. {hoehen}"
                )));
            }
            match s.da.iter().find(|(_, r)| terrain::inside(p, r)) {
                Some((n, _)) => Err(fehler(format!(
                    "Überdeckt „{n}“ {wo} mit anderer Höhe. {hoehen}"
                ))),
                None => Ok(()),
            }
        };
        for w in quer.windows(2) {
            let feld = [w[0][0], w[1][0], w[1][1], w[0][1]].map(ort);
            for k in 0..self.t.points.len() {
                let p = self.t.points[k].p;
                if !terrain::inside(p, &feld) {
                    continue;
                }
                let z = hoehe(w[0], w[1], p);
                pruefe(&*self, p, z)?;
                let n = &self.t.points[k];
                if (n.z - z).abs() > hang::GLEICH && self.gekoppelt.contains(&k) {
                    return Err(fehler(format!(
                        "Punkt {} gehört zu einem Anschluss und liegt auf {} m, die Fläche braucht dort {} m. Die Strecke am Anschluss enden lassen oder dessen Höhe ändern.",
                        n.code,
                        netz::meter(n.z),
                        netz::meter(z)
                    )));
                }
                if (n.z - z).abs() > hang::GLEICH
                    && (self.gesperrt.contains(&k) || self.fest.contains(&k))
                {
                    return Err(fehler(format!(
                        "Punkt {} ist auf {} m fest, die Fläche braucht dort {} m. Den Punkt freigeben oder die Strecke anders legen.",
                        n.code,
                        netz::meter(n.z),
                        netz::meter(z)
                    )));
                }
                if (n.z - z).abs() > 1e-9 && !boundary(&vorher, p) {
                    self.t.points[k].z = z;
                }
            }
        }
        // Ränder und Querschnitte als Kanten.
        let mut kanten: Vec<[V; 2]> = quer.to_vec();
        for w in quer.windows(2) {
            kanten.push([w[0][0], w[1][0]]);
            kanten.push([w[0][1], w[1][1]]);
        }
        // Auf der Grenze gilt genau die vorhandene Höhe.
        let am_ort = |p: Pt, z: f64| {
            let alt = vorher.height(&tin, p).filter(|_| boundary(&vorher, p));
            alt.unwrap_or(z)
        };
        for q in quer.iter().flatten() {
            pruefe(&*self, ort(*q), q[2])?;
            self.punkt(ort(*q), am_ort(ort(*q), q[2]))?;
        }
        for &[a, b] in &kanten {
            for &[i, j] in &vorher.breaks {
                let (c, d) = (vorher.points[i].p, vorher.points[j].p);
                if let Some(p) = terrain::crossing_point(ort(a), ort(b), c, d) {
                    let z = a[2] + (b[2] - a[2]) * anteil(p, ort(a), ort(b));
                    pruefe(&*self, p, z)?;
                    self.punkt(p, am_ort(p, z))?;
                }
            }
        }
        for [a, b] in kanten {
            let e = [self.punkt(ort(a), a[2])?, self.punkt(ort(b), b[2])?];
            let schon = |q: &[usize; 2]| *q == e || *q == [e[1], e[0]];
            if e[0] != e[1] && !self.t.breaks.iter().any(schon) {
                self.t.breaks.push(e);
            }
        }
        self.da.push((name.into(), ring));
        Ok(())
    }
}
impl Forms {
    /// Verkehrsflächen einsetzen. Alle Bruchkanten der Studie haben hier
    /// bereits gemeinsame Punkte.
    pub(in super::super) fn verkehr_einsetzen(&self, t: &mut Terrain) -> R<()> {
        let Some(v) = &self.verkehr else {
            return Ok(());
        };
        v.pruefen()?;
        let mut e = Einbau {
            plot: t.plot(),
            fest: self.festpunkte(),
            gesperrt: self
                .hang
                .iter()
                .flat_map(|h| h.gesperrt.keys().copied())
                .collect(),
            gekoppelt: self
                .hang
                .iter()
                .flat_map(|h| h.anschluesse.iter().zip(&h.variante().lagen))
                .filter(|(_, l)| !matches!(l.kopplung, hang::Kopplung::Unveraendert {}))
                .flat_map(|(a, _)| a.punkte.iter().copied())
                .collect(),
            da: vec![],
            nummer: 0,
            t,
        };
        for s in v.strecken.iter().filter(|s| s.gelaende) {
            let tin = e.t.triangulate()?;
            let achse = Achse::neu(s, |p| e.t.height(&tin, p))?;
            let quer = achse
                .stationen
                .iter()
                .map(|q| [q.links, q.rechts])
                .collect::<Vec<_>>();
            e.flaeche(&s.name, &quer)?;
        }
        for s in &v.stellplaetze {
            let tin = e.t.triangulate()?;
            let [a, b, c, d] = stellplatz(s, |p| e.t.height(&tin, p))?;
            // Der Stellplatz liegt rechts der Kante a → b.
            e.flaeche(&s.name, &[[a, d], [b, c]])?;
        }
        Ok(())
    }
    /// Grund, warum ein Punkt nur über die Verkehrsfläche beweglich ist.
    pub(in super::super) fn verkehr_sperrt(&self, s: &Study, k: usize) -> Option<&'static str> {
        s.verkehr
            .punkte
            .contains(&k)
            .then_some("liegt in einer Verkehrsfläche, unter „Wege & Zufahrt“ ändern")
    }
}
