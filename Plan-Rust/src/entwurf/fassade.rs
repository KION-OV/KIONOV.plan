//! Eine Außenachse durch Kreissehnen ersetzen. Alle Öffnungen bleiben
//! gerade. Innenachsen werden bis zum tatsächlichen Schnitt verlängert.
use super::*;

fn cross(a: Pt, b: Pt) -> f64 {
    a.x * b.y - a.y * b.x
}
fn xy(p: Pt) -> XY {
    [p.x, p.y]
}

impl Floor {
    pub(super) fn bow(&self, index: usize, rise: f64, parts: usize) -> R<Self> {
        self.validate()?;
        let n = self.hull.len();
        if index >= n || !(2..=16).contains(&parts) || !rise.is_finite() {
            return Err("Wand und Segmentzahl prüfen.".into());
        }
        let a = point(self.hull[index]);
        let b = point(self.hull[(index + 1) % n]);
        let length = a.dist(b);
        if !(0.05..=length * 0.45).contains(&rise) {
            return Err(format!(
                "Stichhöhe zwischen 0,05 und {:.2} m wählen.",
                length * 0.45
            ));
        }
        let axis = (b - a) * (1. / length);
        let sign = self
            .edges()
            .take(n)
            .map(|[a, b]| cross(point(a), point(b)))
            .sum::<f64>()
            .signum();
        let outward = Pt::new(axis.y, -axis.x) * sign;
        let radius = length * length / (8. * rise) + rise / 2.;
        let station = |p: Pt| {
            let v = p - a;
            v.x * axis.x + v.y * axis.y
        };
        let on_arc = |x: f64| {
            a + axis * x
                + outward * ((radius * radius - (x - length / 2.).powi(2)).sqrt() - radius + rise)
        };
        // Knicke innerhalb der Leibung oder unmittelbar neben ihr weglassen.
        let margin = self.wall_widths_m[0] * 0.5;
        let mut nodes = vec![a];
        for i in 1..parts {
            let x = length * i as f64 / parts as f64;
            if self
                .doors
                .iter()
                .chain(&self.windows)
                .any(|&(wall, at, width)| {
                    wall == index + 1 && (x - at).abs() <= width / 2. + margin
                })
            {
                continue;
            }
            nodes.push(on_arc(x));
        }
        nodes.push(b);
        if nodes.len() < 3 {
            return Err("Die Öffnungen belegen alle Knickpunkte. Mehr Teilungen wählen.".into());
        }
        let added = nodes.len() - 2;
        if n + added > 32 {
            return Err("Zu viele Ecken. Weniger Teilungen wählen.".into());
        }
        let mut next = self.clone();
        next.hull.splice(
            index + 1..index + 1,
            nodes[1..nodes.len() - 1].iter().copied().map(xy),
        );
        for (host, at, width) in next.windows.iter_mut().chain(&mut next.doors) {
            if *host == index + 1 {
                let (j, pair) = nodes
                    .windows(2)
                    .enumerate()
                    .find(|(_, pair)| station(pair[1]) + 1e-8 >= *at)
                    .ok_or("Öffnung außerhalb der Wand.")?;
                let run = station(pair[1]) - station(pair[0]);
                let len = pair[0].dist(pair[1]);
                *at = (*at - station(pair[0])) * len / run;
                if at.min(len - *at) < *width / 2. - 1e-8 {
                    return Err("Eine Öffnung schneidet den Wandknick.".into());
                }
                *host += j;
            } else if *host > index + 1 {
                *host += added
            }
        }
        for (i, wall) in next.walls.iter_mut().enumerate() {
            let [p, q] = wall.map(point);
            for (end, start) in [p, q].into_iter().enumerate() {
                if quelle::distance(start, a, b) > 1e-6
                    || start.dist(a) < 1e-6
                    || start.dist(b) < 1e-6
                {
                    continue;
                }
                let dir = (start - [q, p][end]) * (1. / p.dist(q));
                let dist = nodes
                    .windows(2)
                    .filter_map(|pair| {
                        let v = pair[1] - pair[0];
                        let den = cross(dir, v);
                        if den.abs() < 1e-9 {
                            return None;
                        }
                        let t = cross(pair[0] - start, v) / den;
                        let s = cross(pair[0] - start, dir) / den;
                        (t >= 0. && (-1e-8..=1. + 1e-8).contains(&s)).then_some(t)
                    })
                    .min_by(f64::total_cmp)
                    .ok_or("Innenwand erreicht die neue Außenachse nicht.")?;
                wall[end] = xy(start + dir * dist);
                if end == 0 {
                    for (host, at, _) in next.windows.iter_mut().chain(&mut next.doors) {
                        if *host == next.hull.len() + i + 1 {
                            *at += dist
                        }
                    }
                }
            }
        }
        let min = next.hull.iter().fold(Pt::new(0., 0.), |lo, &v| {
            Pt::new(lo.x.min(v[0]), lo.y.min(v[1]))
        });
        let local = |v: &mut XY| *v = xy(point(*v) - min);
        next.hull.iter_mut().for_each(local);
        next.walls.iter_mut().flatten().for_each(local);
        for (p, _) in &mut next.rooms {
            local(p)
        }
        let old = self.extent();
        let new = next.extent();
        // Das unveränderte Haus bleibt bei der Platzierung am selben Ort.
        next.rebase = xy(point(self.rebase) + min);
        next.center_delta = xy(point(self.center_delta) + (point(new) - point(old)) * 0.5);
        let error = nodes
            .windows(2)
            .map(|p| radius - (radius * radius - p[0].dist(p[1]).powi(2) / 4.).sqrt())
            .fold(0., f64::max);
        next.note=format!("Wand {} · {} gerade Segmente · Radius {:.3} m · größte Abweichung vom Kreis {:.1} mm. Öffnungen und Anschlüsse prüfen.",index+1,added+1,radius,error*1000.);
        next.validate()?;
        Ok(next)
    }
}
