//! Elektro- und Sanitärachsen im endlichen Gebäudeschnitt. Station und Höhe in Metern.
use super::*;
const EPS: f64 = 1e-7;
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Trace {
    Run([f64; 2], [f64; 2]),
    Crossing([f64; 2]),
    Node {
        at: [f64; 2],
        ix: usize,
        id: Id,
        device: bool,
    },
}
fn interpolate(a: [f64; 2], b: [f64; 2], t: f64) -> [f64; 2] {
    [a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])]
}
fn segment(a: [f64; 2], b: [f64; 2], u: f64, v: f64, range: [f64; 2]) -> Option<Trace> {
    let [lo, hi] = range;
    if u.abs() <= EPS && v.abs() <= EPS {
        let dx = b[0] - a[0];
        let (start, end) = if dx.abs() < EPS {
            if a[0] < lo - EPS || a[0] > hi + EPS {
                return None;
            }
            (0., 1.)
        } else {
            let (s, t) = ((lo - a[0]) / dx, (hi - a[0]) / dx);
            (s.min(t).max(0.), s.max(t).min(1.))
        };
        return (end > start).then(|| Trace::Run(interpolate(a, b, start), interpolate(a, b, end)));
    }
    // Endpunkte in der Ebene werden genau einmal als Netzknoten gezeichnet.
    if u.abs() <= EPS || v.abs() <= EPS || u.signum() == v.signum() {
        return None;
    }
    let at = interpolate(a, b, u / (u - v));
    (at[0] >= lo - EPS && at[0] <= hi + EPS).then_some(Trace::Crossing(at))
}
impl Network {
    pub(crate) fn service_section(
        &self,
        b: &Book,
        p: &crate::schnitt::Profil,
        lo: f64,
        hi: f64,
    ) -> Vec<(Trace,u32)> {
        let ink = |s| match s {
            Power => Some(0xb55a19),
            Water => Some(0x00867c),
            Drain => Some(0x365b9d),
            _ => None,
        };
        let mut out = Vec::new();
        if self.points.is_empty() || p.len <= EPS {
            return out;
        }
        let axis = (p.b - p.a) * (1. / p.len);
        let project = |n: &Node| {
            let r = n.p - p.a;
            (
                [r.x * axis.x + r.y * axis.y, n.height(b)],
                axis.x * r.y - axis.y * r.x,
            )
        };
        let range = [lo.max(0.), hi.min(p.len)];
        if range[1] <= range[0] {
            return out;
        }
        for l in self.links.values() {
            let (Some(a), Some(t)) = (self.points.get(&l.a), self.points.get(&l.b)) else {
                continue;
            };
            let Some(color)=ink(a.s) else { continue };
            if a.s != t.s || !a.level_ok(b) || !t.level_ok(b) {
                continue;
            }
            let (x, u) = project(a);
            let (y, v) = project(t);
            if let Some(trace) = segment(x, y, u, v, range) {
                out.push((trace,color));
            }
        }
        for n in self
            .points
            .values()
            .filter(|n| n.level_ok(b))
        {
            let Some(mut color)=ink(n.s) else { continue };
            let (at, h) = project(n);
            if h.abs() <= EPS && at[0] >= range[0] - EPS && at[0] <= range[1] + EPS {
                if self.module_problem(n.id,b).is_some(){color=0xbc271d;}
                out.push((Trace::Node {
                    at,
                    ix: n.ix,
                    id: n.id,
                    device: matches!(n.role, Socket | Switch | Source | Tap),
                },color));
            }
        }
        out
    }
    pub(crate) fn section_label(&self, id: Id) -> String {
        self.points.get(&id).map_or_else(String::new, |n| {
            if matches!(n.s,Water|Drain) {
                return format!("{} · {} #{} · {:+.0} mm ab FFB",n.s.title(),n.role.label(),id,n.z*1000.);
            }
            format!(
                "{} #{} · {:.0} mm über FFB",
                n.role.label(),
                id,
                n.z * 1000.
            )
        })
    }
}
impl Plan {
    pub(crate) fn select_network_node(&mut self, id: Id) {
        if self.network.pending() {
            self.note("Zuerst das offene Netz übernehmen oder verwerfen.", true);
            return;
        }
        self.open_network();
        if self.network.open && self.network.draft.points.contains_key(&id) {
            self.network.select(id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn leitungsachse_endlich_und_schraeg() {
        assert_eq!(
            segment([-1., 1.], [3., 5.], 0., 0., [0., 2.]),
            Some(Trace::Run([0., 2.], [2., 4.]))
        );
        assert_eq!(
            segment([3., 5.], [-1., 1.], 0., 0., [0., 2.]),
            Some(Trace::Run([2., 4.], [0., 2.]))
        );
        assert_eq!(
            segment([1., 2.], [3., 4.], -1., 3., [0., 2.]),
            Some(Trace::Crossing([1.5, 2.5]))
        );
        assert_eq!(segment([1., 2.], [3., 4.], -1., 3., [0., 1.]), None);
        assert_eq!(segment([1., 2.], [3., 4.], 0.01, 0.01, [0., 4.]), None);
    }
}
