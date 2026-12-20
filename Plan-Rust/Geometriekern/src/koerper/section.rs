//! Exakte Querschnitte in Z und in der lokalen Profilebene.
//! Für kubische Konturen werden die monotonen Teilintervalle zuerst
//! abgetrennt. Kein Schnitt hängt von der Schrittweite des Anzeigegitters ab.
use super::*;

fn crossings(c: Curve, h: f64, top: bool, out: &mut Vec<f64>) {
    let mut parts = vec![0., 1.];
    c.extrema(|t| {
        if t > 0. && t < 1. {
            parts.push(t)
        }
    });
    parts.sort_by(f64::total_cmp);
    parts.dedup();
    // Dieselbe Schnitthöhe und ein analytisch berechnetes Extremum können
    // sich um Rundungsstellen unterscheiden. Nur die Teilgrenzen rasten ein.
    let snap = |v: f64| {
        if (v - h).abs() <= 32. * f64::EPSILON * v.abs().max(h.abs()).max(1.) {
            h
        } else {
            v
        }
    };
    let high = |v: f64| if top { v >= h } else { v > h };
    for pair in parts.windows(2) {
        let mut a = pair[0];
        let mut b = pair[1];
        let mut p = c.at(a);
        let mut q = c.at(b);
        p.y = snap(p.y);
        q.y = snap(q.y);
        let side = high(p.y);
        if side == high(q.y) {
            continue;
        }
        if p.y == h {
            out.push(p.x);
            continue;
        }
        if q.y == h {
            out.push(q.x);
            continue;
        }
        if matches!(c.edge(), Edge::Line { .. }) {
            out.push(p.x + (q.x - p.x) * ((h - p.y) / (q.y - p.y)));
            continue;
        }
        for _ in 0..60 {
            let t = (a + b) * 0.5;
            if a == t || t == b {
                break;
            }
            if high(c.at(t).y) == side {
                a = t
            } else {
                b = t
            }
        }
        out.push(c.at((a + b) * 0.5).x)
    }
}
impl Profile {
    /// Für waagerechte Grenzkanten gilt der rechtsseitige Grenzwert in Y,
    /// am äußersten Rand der linksseitige. Reine Berührung ergibt keine Länge.
    pub fn spans_at(&self, y: f64) -> R<Vec<[f64; 2]>> {
        let b = self.measure()?.bounds;
        if !bounded(y) {
            return Err(Error::Section);
        }
        if y < b.lo.y || y > b.hi.y {
            return Ok(vec![]);
        }
        let mut cuts = vec![];
        for r in self.rings() {
            for i in 0..r.edges.len() {
                crossings(r.curve(i)?, y, y == b.hi.y, &mut cuts)
            }
        }
        if cuts.len() % 2 != 0 {
            return Err(Error::Section);
        }
        cuts.sort_by(f64::total_cmp);
        let mut spans = Vec::<[f64; 2]>::new();
        for p in cuts.chunks_exact(2) {
            if p[1] - p[0] <= 1e-10 {
                continue;
            }
            if let Some(last) = spans.last_mut() {
                if (p[0] - last[1]).abs() <= 1e-10 {
                    last[1] = p[1];
                    continue;
                }
            }
            spans.push([p[0], p[1]]);
        }
        Ok(spans)
    }
}
fn sector(axis: Point, a: f64, b: f64, start: f64, angle: f64) -> R<Profile> {
    if angle.abs() == TAU {
        let mut v = Profile::new(Path::circle(axis, b)?);
        v.holes.push(Path::circle(axis, a)?);
        return Ok(v);
    }
    let q = |r: f64, t: f64| axis + Point::polar(start + angle * t) * r;
    let mut p = Path::new(q(a, 0.));
    p.edges.push(Edge::line(q(b, 0.)));
    let n = if angle.abs() > PI { 2 } else { 1 };
    for i in 0..n {
        p.edges.push(Edge::arc(
            q(b, (i as f64 + 0.5) / n as f64),
            q(b, (i + 1) as f64 / n as f64),
        ))
    }
    p.edges.push(Edge::line(q(a, 1.)));
    for i in (0..n).rev() {
        p.edges.push(Edge::arc(
            q(a, (i as f64 + 0.5) / n as f64),
            q(a, i as f64 / n as f64),
        ))
    }
    Ok(Profile::new(p))
}
impl Solid<'_> {
    /// Horizontalschnitt in lokalen Weltkoordinaten, inklusive Innenrändern.
    pub fn horizontal(&self, z: f64) -> R<Vec<Profile>> {
        if !bounded(z) {
            return Err(Error::Section);
        }
        let b = self.stats.bounds;
        let m = self.quantities;
        if z < m.z0 || z > m.z1 {
            return Ok(vec![]);
        }
        if let Motion::Extrude { offset, .. } = self.form.motion {
            let ratio = (z - self.form.base) / m.height;
            return Ok(vec![self.drawing.transform(|p| p + offset * ratio)]);
        }
        let h = if z == m.z1 {
            b.lo.y
        } else if z == m.z0 {
            b.hi.y
        } else {
            b.hi.y - (z - m.z0)
        };
        let spans = self.drawing.spans_at(h)?;
        if spans.len() > 384 {
            return Err(Error::Limit);
        }
        let mut rings = vec![];
        let mut left = 32768usize;
        for [a, c] in spans {
            if c - a <= GAP {
                return Err(Error::Section);
            }
            let q = match self.form.motion {
                Motion::Revolve {
                    axis,
                    inner,
                    start,
                    angle,
                } => sector(axis, a - b.lo.x + inner, c - b.lo.x + inner, start, angle)?,
                Motion::Sweep { offset } => {
                    let center = b.middle().x - offset;
                    let rail = self.rail.as_ref().ok_or(Error::MissingRail)?;
                    rail.strip(a - center, c - center)
                }
                _ => unreachable!(),
            };
            let n = q.rings().map(|p| p.edges.len()).sum::<usize>();
            left = left.checked_sub(n).ok_or(Error::Limit)?;
            q.measure()?;
            rings.push(q)
        }
        Ok(rings)
    }
    pub fn horizontal_area(&self, z: f64) -> R<f64> {
        self.horizontal(z)?
            .iter()
            .try_fold(0., |a, p| Ok(a + p.measure()?.area))
    }
}
