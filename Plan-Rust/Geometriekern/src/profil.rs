use super::integral::Sum;
use super::*;
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Path {
    pub start: Point,
    pub edges: Vec<Edge>,
}
impl Path {
    pub fn new(start: Point) -> Self {
        Self {
            start,
            edges: vec![],
        }
    }
    pub fn end(&self) -> Point {
        self.edges.last().map(|e| e.end()).unwrap_or(self.start)
    }
    pub fn closed(&self) -> bool {
        !self.edges.is_empty() && self.end() == self.start
    }
    pub fn begin(&self, i: usize) -> Point {
        if i == 0 {
            self.start
        } else {
            self.edges[i - 1].end()
        }
    }
    pub fn curve(&self, i: usize) -> Result<Curve> {
        let edge = *self
            .edges
            .get(i)
            .ok_or_else(|| Issue::new(Problem::Empty))?;
        Curve::new(self.begin(i), edge)
    }
    pub fn polygon(input: &[Point]) -> Result<Self> {
        let start = input
            .first()
            .copied()
            .ok_or_else(|| Issue::new(Problem::Empty))?;
        if input.len() > MAX_EDGES + 1 {
            return Err(Issue::new(Problem::Budget));
        }
        let mut path = Self {
            start,
            edges: input[1..].iter().copied().map(Edge::line).collect(),
        };
        if !path.closed() {
            path.edges.push(Edge::line(start))
        }
        if path.edges.len() < 3 {
            return Err(Issue::new(Problem::Degenerate));
        }
        if path.edges.len() > MAX_EDGES {
            return Err(Issue::new(Problem::Budget));
        }
        Ok(path)
    }
    pub fn circle(center: Point, radius: f64) -> Result<Self> {
        if !center.valid() || !radius.is_finite() || radius < GAP {
            return Err(Issue::new(Problem::Arc));
        }
        let x = Point::new(radius, 0.);
        let y = x.normal();
        let ring = Self {
            start: center + x,
            edges: vec![
                Edge::arc(center + y, center - x),
                Edge::arc(center - y, center + x),
            ],
        };
        ring.curve(0)?;
        ring.curve(1)?;
        Ok(ring)
    }
    pub fn reversed(&self) -> Self {
        Self {
            start: self.end(),
            edges: self
                .edges
                .iter()
                .enumerate()
                .rev()
                .map(|(i, e)| e.reverse(self.begin(i)))
                .collect(),
        }
    }
    pub fn transform(&self, f: impl Fn(Point) -> Point) -> Self {
        Self {
            start: f(self.start),
            edges: self.edges.iter().map(|e| e.transform(&f)).collect(),
        }
    }
    pub fn polyline(&self, error: f64, limit: usize) -> Result<Vec<Point>> {
        let mut v = vec![self.start];
        for i in 0..self.edges.len() {
            self.curve(i)?.append(&mut v, error, limit)?
        }
        Ok(v)
    }
    pub fn split(&mut self, edge: usize, t: f64) -> Result<()> {
        if self.edges.len() >= MAX_EDGES {
            return Err(Issue::new(Problem::Budget));
        }
        let (a, b) = self.curve(edge)?.split(t)?;
        self.edges[edge] = a;
        self.edges.insert(edge + 1, b);
        Ok(())
    }
    pub fn is_inside(&self, p: Point) -> Result<bool> {
        if self.edges.len() > MAX_EDGES {
            return Err(Issue::new(Problem::Budget));
        }
        let spans = self.curves(0)?;
        schnitt::inside(&spans, p, &mut schnitt::Budget::new())
    }
    fn curves(&self, id: usize) -> Result<Vec<Curve>> {
        if self.edges.is_empty() {
            return Err(Index::new(id, 0).problem(Problem::Empty));
        }
        if !self.closed() {
            return Err(Index::new(id, self.edges.len() - 1).problem(Problem::Open));
        }
        (0..self.edges.len())
            .map(|i| self.curve(i).map_err(|e| e.place(Index::new(id, i))))
            .collect()
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub outside: Path,
    pub holes: Vec<Path>,
}
impl Profile {
    pub fn new(outside: Path) -> Self {
        Self {
            outside,
            holes: Vec::new(),
        }
    }
    pub fn rings(&self) -> impl Iterator<Item = &Path> {
        std::iter::once(&self.outside).chain(&self.holes)
    }
    pub fn get(&self, ring: usize) -> Option<&Path> {
        if ring == 0 {
            Some(&self.outside)
        } else {
            self.holes.get(ring - 1)
        }
    }
    pub fn get_mut(&mut self, ring: usize) -> Option<&mut Path> {
        if ring == 0 {
            Some(&mut self.outside)
        } else {
            self.holes.get_mut(ring - 1)
        }
    }
    pub fn transform(&self, f: impl Fn(Point) -> Point) -> Self {
        Self {
            outside: self.outside.transform(&f),
            holes: self.holes.iter().map(|r| r.transform(&f)).collect(),
        }
    }
    pub fn measure(&self) -> Result<Properties> {
        GeometryKernel::inspect(self)
    }
    /// Für ein bereits geprüftes Profil. Randpunkte geben ein eigenes Ergebnis.
    pub fn contains(&self, p: Point) -> Result<bool> {
        if !self.outside.is_inside(p)? {
            return Ok(false);
        }
        for path in &self.holes {
            if path.is_inside(p)? {
                return Ok(false);
            }
        }
        Ok(true)
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RingStats {
    pub signed_area: f64,
    pub center: Point,
    pub length: f64,
    pub bounds: Bounds,
}
impl RingStats {
    fn gather(v: &[Curve], id: usize) -> Result<Self> {
        let origin = v[0].start();
        let mut bounds = Bounds::new(origin);
        let (mut area, mut x, mut y, mut length) = (
            Sum::default(),
            Sum::default(),
            Sum::default(),
            Sum::default(),
        );
        for e in v {
            let part = e.integral(origin);
            area.put(part.area);
            x.put(part.moment.x);
            y.put(part.moment.y);
            length.put(e.length());
            let b = e.bounds();
            bounds.add(b.lo);
            bounds.add(b.hi);
        }
        let signed_area = area.value();
        let length = length.value();
        if signed_area.abs() < GAP * GAP || !signed_area.is_finite() || !length.is_finite() {
            return Err(Index::new(id, 0).problem(Problem::Degenerate));
        }
        let center = origin + Point::new(x.value(), y.value()) / signed_area;
        if !bounds.pad(GAP).contains(center) {
            return Err(Index::new(id, 0).problem(Problem::Unresolved));
        }
        Ok(Self {
            signed_area,
            center,
            length,
            bounds,
        })
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Properties {
    pub rings: Vec<RingStats>,
    pub gross: f64,
    pub deductions: f64,
    pub area: f64,
    pub center: Point,
    pub length: f64,
    pub bounds: Bounds,
}
pub struct GeometryKernel;
impl GeometryKernel {
    pub fn inspect(p: &Profile) -> Result<Properties> {
        if p.holes.len() >= MAX_RINGS || p.rings().map(|v| v.edges.len()).sum::<usize>() > MAX_EDGES
        {
            return Err(Issue::new(Problem::Budget));
        }
        let curves = p
            .rings()
            .enumerate()
            .map(|(k, r)| r.curves(k))
            .collect::<Result<Vec<_>>>()?;
        let mut budget = schnitt::Budget::new();
        schnitt::simple(&curves, &mut budget)?;
        let rings = curves
            .iter()
            .enumerate()
            .map(|(i, r)| RingStats::gather(r, i))
            .collect::<Result<Vec<_>>>()?;
        let origin = rings[0].center;
        let bounds = rings[0].bounds;
        let gross = rings[0].signed_area.abs();
        let (mut lost, mut x, mut y, mut length) = (
            Sum::default(),
            Sum::default(),
            Sum::default(),
            Sum::default(),
        );
        length.put(rings[0].length);
        for (i, h) in rings.iter().enumerate().skip(1) {
            let t = curves[i][0].start();
            let ix = Index::new(i, 0);
            if !bounds.contains(t)
                || !schnitt::inside(&curves[0], t, &mut budget).map_err(|e| e.place(ix))?
            {
                return Err(ix.problem(Problem::Outside));
            }
            for (j, other) in rings.iter().enumerate().skip(1) {
                if j != i
                    && other.bounds.contains(t)
                    && schnitt::inside(&curves[j], t, &mut budget).map_err(|e| e.place(ix))?
                {
                    return Err(ix.pair(Problem::Nested, Index::new(j, 0)));
                }
            }
            let a = h.signed_area.abs();
            lost.put(a);
            let d = h.center - origin;
            x.put(-a * d.x);
            y.put(-a * d.y);
            length.put(h.length);
        }
        let deductions = lost.value();
        let area = gross - deductions;
        if !area.is_finite() || area < GAP * GAP {
            return Err(Issue::new(Problem::Degenerate));
        }
        let center = origin + Point::new(x.value(), y.value()) / area;
        if !bounds.pad(GAP).contains(center) {
            return Err(Issue::new(Problem::Unresolved));
        }
        Ok(Properties {
            rings,
            gross,
            deductions,
            area,
            center,
            length: length.value(),
            bounds,
        })
    }
}
