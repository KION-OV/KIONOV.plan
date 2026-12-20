//! Konservative Randprüfung. Kurven werden in längs der Sehne monotone
//! Abschnitte zerlegt. Jeder Abschnitt speichert eine obere Schranke für
//! den Abstand zur Sehne. In Grenzfällen werden beide Kurven nachverfolgt.
//! Bei erschöpftem Arbeitsbudget gibt es kein positives Prüfergebnis.
use super::*;

pub(super) struct Budget(usize);
impl Budget {
    pub fn new() -> Self {
        Self(4_000_000)
    }
    fn step(&mut self) -> Result<()> {
        if self.0 == 0 {
            return Err(Issue::new(Problem::Budget));
        }
        self.0 -= 1;
        Ok(())
    }
}
pub(super) fn point_segment(p: Point, a: Point, b: Point) -> f64 {
    let d = b - a;
    let n = d.len2();
    if n <= 1e-28 {
        return p.dist(a);
    }
    let t = ((p - a).dot(d) / n).clamp(0., 1.);
    ((p - a) - d * t).length()
}
fn sides(x: f64, y: f64) -> bool {
    (x < 0. && y > 0.) || (x > 0. && y < 0.)
}
fn distance(a: Point, b: Point, c: Point, d: Point) -> (f64, bool) {
    if sides((b - a).cross(c - a), (b - a).cross(d - a))
        && sides((d - c).cross(a - c), (d - c).cross(b - c))
    {
        return (0., true);
    }
    let v = point_segment(c, a, b)
        .min(point_segment(d, a, b))
        .min(point_segment(a, c, d))
        .min(point_segment(b, c, d));
    (v, false)
}
#[derive(Clone, Copy)]
struct Span {
    id: Index,
    index: usize,
    curve: Curve,
    low: f64,
    high: f64,
    a: Point,
    b: Point,
    dev: f64,
    bounds: Bounds,
}
impl Span {
    fn new(curve: Curve, id: Index, low: f64, high: f64) -> Self {
        let a = curve.at(low);
        let b = curve.at(high);
        let dev = curve.flatness(low, high);
        let mut bounds = Bounds::new(a);
        bounds.add(b);
        Self {
            id,
            index: 0,
            curve,
            low,
            high,
            a,
            b,
            dev,
            bounds: bounds.pad(dev + GAP),
        }
    }
    fn halves(self) -> (Self, Self) {
        let t = (self.low + self.high) * 0.5;
        (
            Self::new(self.curve, self.id, self.low, t),
            Self::new(self.curve, self.id, t, self.high),
        )
    }
    fn forward(self, direction: Point) -> bool {
        let positive = |v: Point| v.dot(direction) > 1e-14;
        match self.curve.edge() {
            Edge::Line { .. } => positive(self.b - self.a),
            Edge::Arc { .. } => {
                let arc = self.curve.circle.unwrap();
                (self.high - self.low) * arc.sweep.abs() <= PI * 0.5 + 1e-13
                    && positive(self.curve.derivative(self.low))
                    && positive(self.curve.derivative(self.high))
            }
            Edge::Cubic { .. } => {
                let [a, b, c, d] = self.curve.controls(self.low, self.high);
                positive(b - a) && (c - b).dot(direction) >= 0. && positive(d - c)
            }
        }
    }
    fn pieces(self, out: &mut Vec<Span>, depth: u8, budget: &mut Budget) -> Result<()> {
        budget.step()?;
        if depth > 36 || out.len() > 131_072 {
            return Err(self.id.problem(Problem::Budget));
        }
        let stride = self.b - self.a;
        if self.dev <= 0.0002 && stride.unit().is_some_and(|u| self.forward(u)) {
            let mut s = self;
            s.index = out.len();
            out.push(s);
            return Ok(());
        }
        if depth > 0 && self.dev <= 1e-10 && stride.length() < GAP * 0.01 {
            return Err(self.id.problem(Problem::Cusp));
        }
        let (l, r) = self.halves();
        l.pieces(out, depth + 1, budget)?;
        r.pieces(out, depth + 1, budget)
    }
}
fn disjoint(a: Span, b: Span, depth: u8, budget: &mut Budget) -> Result<()> {
    if !a.bounds.overlaps(b.bounds) {
        return Ok(());
    }
    budget.step()?;
    let (dist, proper) = distance(a.a, a.b, b.a, b.b);
    let dev = a.dev + b.dev;
    if dist > dev + GAP {
        return Ok(());
    }
    if dist + dev <= GAP {
        return Err(a.id.pair(
            if proper {
                Problem::Crossing
            } else {
                Problem::Touch
            },
            b.id,
        ));
    }
    if depth > 58 || dev < 1e-10 {
        return Err(a.id.pair(Problem::Unresolved, b.id));
    }
    let (p, q) = if a.dev >= b.dev { (a, b) } else { (b, a) };
    let (l, r) = p.halves();
    disjoint(l, q, depth + 1, budget)?;
    disjoint(r, q, depth + 1, budget)
}
fn adjacent(a: Span, b: Span, depth: u8, budget: &mut Budget) -> Result<()> {
    budget.step()?;
    // Beide Kurven müssen zu beiden Seiten einer Geraden durch den Knoten
    // liegen. Das verhindert auch ein unmittelbares Zurücklaufen.
    let u = a
        .curve
        .derivative(a.high)
        .unit()
        .ok_or_else(|| a.id.problem(Problem::Cusp))?;
    let v = b
        .curve
        .derivative(b.low)
        .unit()
        .ok_or_else(|| b.id.problem(Problem::Cusp))?;
    let axis = (u + v)
        .unit()
        .ok_or_else(|| a.id.pair(Problem::Cusp, b.id))?;
    if a.forward(axis) && b.forward(axis) {
        return Ok(());
    }
    if depth >= 24 || a.a.dist(a.b).min(b.a.dist(b.b)) < 2. * GAP {
        return Err(a.id.pair(Problem::Cusp, b.id));
    }
    let (l, r) = a.halves();
    let (s, t) = b.halves();
    disjoint(l, b, 0, budget)?;
    disjoint(r, t, 0, budget)?;
    adjacent(r, s, depth + 1, budget)
}
pub(super) fn simple(curves: &[Vec<Curve>], budget: &mut Budget) -> Result<()> {
    let mut list = vec![];
    let mut rings = vec![];
    for (ring, v) in curves.iter().enumerate() {
        let start = list.len();
        for (edge, &curve) in v.iter().enumerate() {
            Span::new(curve, Index::new(ring, edge), 0., 1.).pieces(&mut list, 0, budget)?;
        }
        let end = list.len();
        if end - start < 3 {
            return Err(Index::new(ring, 0).problem(Problem::Degenerate));
        }
        rings.push((start, end - 1))
    }
    list.sort_unstable_by(|a, b| {
        a.bounds
            .lo
            .x
            .total_cmp(&b.bounds.lo.x)
            .then(a.index.cmp(&b.index))
    });
    for (i, &a) in list.iter().enumerate() {
        for &b in &list[i + 1..] {
            if b.bounds.lo.x > a.bounds.hi.x {
                break;
            }
            budget.step()?;
            if !a.bounds.overlaps(b.bounds) {
                continue;
            }
            if a.id.ring == b.id.ring {
                let (s, e) = rings[a.id.ring];
                if a.index + 1 == b.index || (a.index == e && b.index == s) {
                    adjacent(a, b, 0, budget)?;
                    continue;
                }
                if b.index + 1 == a.index || (b.index == e && a.index == s) {
                    adjacent(b, a, 0, budget)?;
                    continue;
                }
            }
            disjoint(a, b, 0, budget)?
        }
    }
    Ok(())
}
/// Außerhalb der Fehlerhülle eines Abschnitts ist die Sehne
/// homotop zum Original. Nur Hüllen mit dem Prüfpunkt werden verfeinert.
fn ray(s: Span, p: Point, budget: &mut Budget, depth: u8) -> Result<bool> {
    budget.step()?;
    let (a, b) = (s.a, s.b);
    let dist = point_segment(p, a, b);
    if dist > s.dev + GAP {
        return Ok((a.y > p.y) != (b.y > p.y) && ((b - a).cross(p - a) > 0.) == (b.y > a.y));
    }
    if dist + s.dev <= GAP {
        return Err(s.id.problem(Problem::Touch));
    }
    if depth > 40 || s.dev < 1e-10 {
        return Err(s.id.problem(Problem::Unresolved));
    }
    let (a, b) = s.halves();
    Ok(ray(a, p, budget, depth + 1)? ^ ray(b, p, budget, depth + 1)?)
}
pub(super) fn inside(curves: &[Curve], p: Point, budget: &mut Budget) -> Result<bool> {
    if !p.valid() {
        return Err(Issue::new(Problem::Coordinate));
    }
    let mut hits = false;
    for (index, &c) in curves.iter().enumerate() {
        hits ^= ray(Span::new(c, Index::new(0, index), 0., 1.), p, budget, 0)?;
    }
    Ok(hits)
}
