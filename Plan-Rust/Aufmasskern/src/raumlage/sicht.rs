//! Konservative Sichtprüfung. Ein Tiefensprung in einer kleinen Bildumgebung
//! markiert den Bereich zur Nachprüfung. Daraus folgt keine Wandgeometrie.
use super::*;
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Visibility {
    pub two_views: bool,
    pub narrow: bool,
    pub edge: Vec<usize>,
    /// Vor der Projektion des außerhalb seiner Beobachtungskette liegenden
    /// Punktes wurde ein näherer Punkt gemessen.
    pub hidden: Vec<usize>,
    pub conflict: Vec<usize>,
}
impl Visibility {
    pub fn good(&self) -> bool {
        !self.two_views && !self.narrow && self.edge.is_empty() && self.conflict.is_empty()
    }
    pub fn label(&self) -> &'static str {
        if !self.conflict.is_empty() {
            "Sichtkonflikt"
        } else if !self.edge.is_empty() {
            "Tiefensprung"
        } else if self.narrow {
            "Kleine Basis"
        } else if self.two_views {
            "Zwei Ansichten"
        } else {
            "Mehrfach beobachtet"
        }
    }
}
#[derive(Clone, Copy)]
struct Spot {
    p: Ray,
    z: f64,
    margin: f64,
}
impl Solution {
    pub fn visibility(&self) -> Vec<Visibility> {
        let mut flags = self
            .points
            .iter()
            .map(|p| Visibility {
                two_views: p.views.len() == 2,
                narrow: p.angle < 1.5 || p.peak > 1.5,
                edge: vec![],
                hidden: vec![],
                conflict: vec![],
            })
            .collect::<Vec<_>>();
        let mut by_view = vec![BTreeMap::<[i32; 2], Vec<Spot>>::new(); self.poses.len()];
        let locate = |p: Ray| p.map(|x| (x / 25.).floor() as i32);
        for p in &self.points {
            for o in &p.views {
                let c = self.poses[o.camera];
                let z = c.camera(p.xyz)[2];
                let [fx, fy] = c.frame.focal;
                let uv = [o.image.ray[0] * fx, o.image.ray[1] * fy];
                let margin = ((1. + o.error)
                    / (p.angle.to_radians().sin() * (fx + fy) * 0.5).max(0.1))
                .clamp(0.02, 0.2);
                by_view[o.camera]
                    .entry(locate(uv))
                    .or_default()
                    .push(Spot { p: uv, z, margin });
            }
        }
        for (i, p) in self.points.iter().enumerate() {
            let first = p.views[0].camera.saturating_sub(2);
            let last = (p.views.last().unwrap().camera + 3).min(self.poses.len());
            for k in first..last {
                let c = self.poses[k];
                let [x, y, z] = c.camera(p.xyz);
                if z <= 1e-6 {
                    continue;
                }
                let f = c.frame.focal;
                let uv = [x / z * f[0], y / z * f[1]];
                if uv.iter().any(|v| !v.is_finite() || v.abs() > 1e7) {
                    continue;
                }
                let observed = p.views.iter().any(|o| o.camera == k);
                let [a, b] = locate(uv);
                let mut edge = false;
                let mut blocked = false;
                for u in a - 1..=a + 1 {
                    for v in b - 1..=b + 1 {
                        let Some(spots) = by_view[k].get(&[u, v]) else {
                            continue;
                        };
                        for d in spots {
                            let dx = uv[0] - d.p[0];
                            let dy = uv[1] - d.p[1];
                            let dist = dx * dx + dy * dy;
                            if dist > 25. * 25. {
                                continue;
                            }
                            let rel = (z - d.z) / z.max(d.z);
                            if rel.abs() > 0.09_f64.max(d.margin * 2.) {
                                edge = true;
                            }
                            if dist < 5. * 5. && rel > 0.08_f64.max(2. * d.margin) {
                                blocked = true;
                            }
                        }
                    }
                }
                if observed {
                    if edge {
                        flags[i].edge.push(k)
                    }
                    if blocked {
                        flags[i].conflict.push(k)
                    }
                } else if blocked {
                    flags[i].hidden.push(k)
                }
            }
        }
        flags
    }
}
