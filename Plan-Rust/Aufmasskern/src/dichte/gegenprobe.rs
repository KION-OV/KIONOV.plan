//! Zweite unabhängige Tiefensuche in zwei weiteren Ausgangsbildern.
//! Alle drei Karten benutzen dieselbe Kamerabahn. Der Vergleich ist ein
//! Konsistenztest, keine unabhängige Maßkontrolle.
use super::*;
#[derive(Clone, Copy, Debug, Serialize, PartialEq)]
pub struct Match {
    pub pivot: usize,
    pub samples: u8,
    /// Abweichung im optischen Tiefenmaß der jeweiligen Gegenansicht in Prozent.
    pub difference: f32,
    pub distance: f32,
    pub neighbor: usize,
    pub pixel: P,
    pub depth: f64,
}
#[derive(Clone, Debug, Serialize)]
pub struct Check {
    pub others: [usize; 2],
    pub counts: [usize; 2],
    pub proof: Vec<[Option<Match>; 2]>,
}
impl Check {
    pub fn count(&self) -> usize {
        self.proof
            .iter()
            .filter(|v| v.iter().any(|q| q.is_some()))
            .count()
    }
    pub fn other(&self, k: usize) -> Option<Match> {
        self.proof
            .get(k)?
            .iter()
            .flatten()
            .copied()
            .min_by(|a, b| a.difference.abs().total_cmp(&b.difference.abs()))
    }
}
fn test(other: &Map, p: [f64; 3]) -> Option<Match> {
    let point = other.frame.camera(p);
    let at = other.lens.project(point)?;
    let ix = other.index(at)?;
    let [w, h] = other.grid;
    let x = ix % w;
    let y = ix / w;
    let mut trial = None::<Match>;
    let mut score = f64::INFINITY;
    let mut num = 0;
    for v in y.saturating_sub(1)..=(y + 1).min(h - 1) {
        for u in x.saturating_sub(1)..=(x + 1).min(w - 1) {
            let j = u + v * w;
            let Some(hit) = other.cells[j].hit() else {
                continue;
            };
            let pixel = other.pixel(j);
            let d = (at[0] - pixel[0]).hypot(at[1] - pixel[1]);
            let delta = hit.z / point[2] - 1.;
            if delta.abs() > 0.01 || d > 1.55 * other.settings.step as f64 {
                continue;
            }
            num += 1;
            let cost = d / other.settings.step as f64 + 100. * delta.abs();
            if cost < score {
                score = cost;
                trial = Some(Match {
                    pivot: other.settings.pivot,
                    samples: 0,
                    difference: (delta * 100.) as f32,
                    distance: d as f32,
                    neighbor: j,
                    pixel,
                    depth: hit.z,
                });
            }
        }
    }
    if num < 2 {
        return None;
    }
    let mut best = trial?;
    best.samples = num;
    Some(best)
}
pub fn verify(
    map: &Map,
    s: &Solution,
    images: &[Gray],
    mut progress: impl FnMut(usize, usize) -> Result<()>,
) -> Result<Check> {
    let n = images.len();
    let settings = map.settings;
    let pivot = settings.pivot;
    let (fresh, _) = prepare(s, images, map.lens, settings)?;
    if fresh.grid != map.grid
        || fresh.frame != map.frame
        || fresh.sources != map.sources
        || fresh.range != map.range
        || fresh.cells.len() != map.cells.len()
    {
        return Err(BAD.into());
    }
    let mut others = [pivot; 2];
    let center = V::from(map.frame.center);
    let diff =
        |a: usize, b: usize| (V::from(s.poses[a].center) - V::from(s.poses[b].center)).norm();
    // Stützansichten mit großer Basisspanne, bei kurzen Bahnen auch vom selben Ende.
    let mut score = -1.;
    for &a in &map.sources {
        for &b in &map.sources {
            if a >= b || a >= n || b >= n {
                continue;
            }
            let pa = V::from(s.poses[a].center) - center;
            let pb = V::from(s.poses[b].center) - center;
            let q = diff(a, b) + 0.75 * pa.norm().min(pb.norm());
            if q > score {
                score = q;
                others = [a, b];
            }
        }
    }
    if score <= 0. {
        return Err(MISSING.into());
    }
    let rows = map.grid[1] + 4;
    let mut proof = vec![[None, None]; map.cells.len()];
    let mut counts = [0; 2];
    for (k, &idx) in others.iter().enumerate() {
        let other = compute(
            s,
            images,
            map.lens,
            Settings {
                pivot: idx,
                ..settings
            },
            |v, _| progress(k * rows + v, 2 * rows),
        )?;
        counts[k] = other.count();
        for (i, line) in proof.iter_mut().enumerate() {
            if i % 1024 == 0 {
                progress(k * rows + rows - 1, 2 * rows)?
            }
            if let Some(point) = map.xyz(i) {
                line[k] = test(&other, point)
            }
        }
    }
    progress(2 * rows, 2 * rows)?;
    Ok(Check {
        others,
        counts,
        proof,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wechsel_der_quellkamera_und_zu_wenig_auflager() {
        let (s, g, l) = super::super::tests::setup(0.3);
        let map = compute(&s, &g, l, Settings { pivot: 1, step: 4 }, |_, _| Ok(())).unwrap();
        let c = verify(&map, &s, &g, |_, _| Ok(())).unwrap();
        assert_eq!(c.others, [0, 3]);
        assert!(c.count() > 500);
        let i = map.index([80., 56.]).unwrap();
        assert!(c.other(i).is_some());
        let mut modified = map.clone();
        let p = map.xyz(i).unwrap();
        let hit = map.cells[i];
        modified.cells.fill(Cell::Missing(Gap::Edge));
        modified.cells[i] = hit;
        assert!(test(&modified, p).is_none());
        modified.cells[i + 1] = hit;
        assert_eq!(test(&modified, p).unwrap().samples, 2);
        let mut wrong = p;
        wrong[2] *= 1.02;
        assert!(test(&modified, wrong).is_none());
        modified.settings.pivot = 2;
        assert!(verify(&modified, &s, &g, |_, _| Ok(())).is_err());
    }
}
