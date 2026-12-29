//! LAND-02 · Freie Diagonalen. Ein Viereck aus zwei Dreiecken lässt sich auf
//! zwei Arten teilen. Ohne Bruchkante entscheidet die kürzere Verbindung,
//! fachlich ist aber beides möglich. Der Unterschied ist das Volumen des
//! Tetraeders aus den vier Ecken.
use super::*;
use std::collections::{HashMap, HashSet};

/// Kleinere Unterschiede gehen in der Anzeige unter.
const KLEIN: f64 = 0.005;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in super::super) struct Diagonale {
    pub kante: [usize; 2],
    pub gegen: [usize; 2],
    /// Änderung des Geländes nach dem Drehen, positiv bei mehr Boden.
    pub volumen: f64,
    /// Die Gegendiagonale ist höchstens doppelt so lang. Nur dann ist die
    /// Teilung wirklich offen, sonst trennt die Kante zwei Flächen.
    pub offen: bool,
}
impl Diagonale {
    fn dreiecke(&self) -> [[usize; 3]; 2] {
        self.gegen.map(|g| {
            let mut t = [self.kante[0], self.kante[1], g];
            t.sort_unstable();
            t
        })
    }
}

/// Innere Netzkanten ohne Zwang, deren Viereck beide Teilungen zulässt.
pub(in super::super) fn freie(t: &Terrain, tin: &[[usize; 3]]) -> Vec<Diagonale> {
    let zwang = t.zwangskanten();
    let mut seiten = HashMap::<(usize, usize), usize>::new();
    for &[a, b, c] in tin {
        for (u, v, w) in [(a, b, c), (b, c, a), (c, a, b)] {
            seiten.insert((u, v), w);
        }
    }
    let kreuz = |a: Pt, b: Pt, c: Pt| (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    let mut out = Vec::new();
    for (&(a, b), &c) in &seiten {
        let Some(&d) = seiten.get(&(b, a)).filter(|_| a < b) else {
            continue;
        };
        if zwang.contains(&(a, b)) {
            continue;
        }
        let [pa, pb, pc, pd] = [a, b, c, d].map(|k| t.points[k].p);
        // c liegt links, d rechts von a → b. Beide neuen Dreiecke müssen
        // rechtsläufig zu d → c bestehen.
        if kreuz(pd, pc, pa) < 1e-6 || kreuz(pc, pd, pb) < 1e-6 {
            continue;
        }
        let v = [b, c, d].map(|k| {
            let q = t.points[k].p - pa;
            [q.x, q.y, t.points[k].z - t.points[a].z]
        });
        let det = v[0][0] * (v[1][1] * v[2][2] - v[1][2] * v[2][1])
            - v[0][1] * (v[1][0] * v[2][2] - v[1][2] * v[2][0])
            + v[0][2] * (v[1][0] * v[2][1] - v[1][1] * v[2][0]);
        // Höhe beider Diagonalen an ihrem Schnittpunkt.
        let hoch = |i: usize, j: usize, anteil: f64| {
            t.points[i].z + (t.points[j].z - t.points[i].z) * anteil
        };
        let (l, r) = (kreuz(pd, pc, pa), kreuz(pd, pc, pb));
        let (m, n) = (kreuz(pa, pb, pc), kreuz(pa, pb, pd));
        let steigt = hoch(c, d, m / (m - n)) > hoch(a, b, l / (l - r));
        out.push(Diagonale {
            kante: [a, b],
            gegen: [c, d],
            volumen: det.abs() / 6. * if steigt { 1. } else { -1. },
            offen: pc.dist(pd) <= 2. * pa.dist(pb),
        });
    }
    out.sort_by(|x, y| (y.volumen.abs().total_cmp(&x.volumen.abs())).then(x.kante.cmp(&y.kante)));
    out
}
/// Freie Diagonalen neben den geänderten Punkten, die größte zuerst.
pub(super) fn neben(alt: &Study, neu: &Study) -> Vec<Diagonale> {
    let vorher = alt
        .surface
        .points
        .iter()
        .map(|n| (n.code.as_str(), n))
        .collect::<HashMap<_, _>>();
    let anders = neu
        .surface
        .points
        .iter()
        .enumerate()
        .filter(|(_, n)| vorher.get(n.code.as_str()) != Some(n))
        .map(|(i, _)| i)
        .collect::<HashSet<_>>();
    if anders.is_empty() {
        return vec![];
    }
    let mut v = freie(&neu.surface, &neu.tin);
    v.retain(|d| {
        d.offen
            && d.volumen.abs() >= KLEIN
            && d.kante.iter().chain(&d.gegen).any(|k| anders.contains(k))
    });
    v
}
impl Wirkung {
    /// Wie viel der Menge noch an der Wahl freier Diagonalen hängt. Unter
    /// einem Prozent der bewegten Menge entfällt der Hinweis.
    pub(in super::super) fn offen(&self, s: &Study) -> Option<String> {
        // Zwei Vierecke mit gemeinsamem Dreieck lassen sich nicht beide drehen.
        let mut belegt = HashSet::new();
        let mut summe = 0.;
        for d in &self.diagonalen {
            let t = d.dreiecke();
            if t.iter().all(|t| !belegt.contains(t)) {
                belegt.extend(t);
                summe += d.volumen.abs();
            }
        }
        let d = self.diagonalen.first()?;
        if summe < 0.01 * (self.abtrag + self.auftrag) {
            return None;
        }
        let [a, b] = d.kante.map(|k| s.surface.points[k].code.as_str());
        let v = meter(d.volumen.abs());
        Some(if self.diagonalen.len() == 1 {
            format!("Die Menge hängt noch an der freien Diagonale {a}–{b}. Gedreht ändert sie sich um {v} m³.")
        } else {
            format!(
                "Die Menge hängt noch an {} freien Diagonalen, zusammen bis zu {} m³. Den größten Anteil hat {a}–{b} mit {v} m³.",
                self.diagonalen.len(),
                meter(summe)
            )
        })
    }
}
impl Forms {
    /// Erzwingt die Gegendiagonale. Die Seiten des Vierecks bleiben stehen.
    pub(super) fn drehen(&mut self, s: &Study, [a, b]: [usize; 2]) -> R<Diagonale> {
        let name = |k: usize| &s.surface.points[k].code;
        let d = freie(&s.surface, &s.tin)
            .into_iter()
            .find(|d| gleich(&d.kante, a, b))
            .ok_or_else(|| {
                format!(
                    "{}–{} ist keine freie Diagonale. Bruchkanten, Ränder und einspringende Vierecke lassen sich nicht drehen.",
                    name(a),
                    name(b)
                )
            })?;
        if let Some(&k) = d.gegen.iter().find(|&&k| k >= s.ansprechbar) {
            return Err(format!(
                "{} ist ein berechneter Schnittpunkt. Diese Diagonale lässt sich nicht drehen.",
                name(k)
            ));
        }
        let [c, e] = d.gegen;
        self.kante(s, d.gegen, |_| false)?;
        for _ in 0..4 {
            let t = self.alter(s.grund.clone(), s.hill)?;
            let da = t
                .triangulate()?
                .into_iter()
                .flat_map(|[u, v, w]| [(u, v), (v, w), (w, u)])
                .flat_map(|(u, v)| [(u, v), (v, u)])
                .collect::<HashSet<_>>();
            let fehlt = [[a, c], [c, b], [b, e], [e, a]]
                .into_iter()
                .filter(|&[u, v]| !da.contains(&(u, v)))
                .collect::<Vec<_>>();
            if fehlt.is_empty() {
                return Ok(d);
            }
            for k in fehlt {
                self.kante(s, k, |_| false)?;
            }
        }
        Err("Die Diagonale lässt sich hier nicht drehen. Bruchkanten einzeln setzen.".into())
    }
}
