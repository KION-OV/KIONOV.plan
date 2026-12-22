//! Hauptflächen des Wandkörpers zwischen den realen Stoßkanten, ohne
//! Laibungsbekleidung und Plattenrand. Links/rechts in Planrichtung A → B.
use super::*;
#[cfg(test)]
mod tests;

#[derive(PartialEq)]
pub(crate) struct Profil {
    pub id: u32,
    pub length: f64,
    pub height: f64,
    thickness: f64,
    // Jede Seite hat ihre eigenen Anfangs- und Endstationen (Gehrung).
    ends: [[f64; 2]; 2],
    holes: Vec<(u32, [f64; 4])>,
    pub net: [f64; 2],
}

#[derive(Default, Clone, Copy)]
pub(crate) struct Aenderung {
    // Änderungen zur Ausgangsgeometrie in mm bzw. mm je Meter Höhe.
    pub rise: [i32; 2],
    pub lean: i32,
    // Zusätzliche Öffnungsweite rechts, je Pfosten in Richtung A bzw. B.
    pub splay: [i32; 2],
}

pub(crate) type Quad = [[f64; 3]; 4];

pub(crate) struct Koerper {
    pub sides: [Vec<Quad>; 2],
    pub edges: Vec<Quad>,
    pub reveals: Vec<Quad>,
    pub gross: [f64; 2],
    pub net: [f64; 2],
    pub volume: f64,
    pub clearance: Option<f64>,
}

#[derive(Debug, PartialEq)]
pub(crate) enum Fehler {
    Kopf,
    Oeffnung(u32),
}

impl Profil {
    pub fn lesen(doc: &Doc, book: &Book, wall: &Item) -> Option<Self> {
        let openings: Vec<_> = doc
            .items
            .iter()
            .filter(|o| o.kind.is_opening() && o.host == wall.id)
            .collect();
        let body = einzelwand(doc, book, wall, &openings)?;
        Self::messen(&body, wall, &openings)
    }

    pub fn messen(body: &Wand, w: &Item, openings: &[&Item]) -> Option<Self> {
        let length = w.a.dist(w.b);
        if w.kind != Kind::Wall
            || ![length, w.height, w.thick]
                .iter()
                .all(|v| v.is_finite() && *v > EPS)
        {
            return None;
        }
        let u = (w.b - w.a) * length.recip();
        let v = Pt::new(-u.y, u.x);
        let x = |p: Pt| dot(p - w.a, u);
        let y = |p: Pt| dot(p - w.a, v);
        let mut ends = [[f64::INFINITY, f64::NEG_INFINITY]; 2];
        let mut net = [0.; 2];
        // Die zwei Stirnkanten eines Schichtstücks können unterschiedlich
        // lang sein. Volumen / Dicke wäre an der Gehrung nur ein Mittelwert.
        for part in body.teile.iter().filter(|p| {
            !p.laibung
                && !matches!(
                    p.lage,
                    Lage::Randbeton | Lage::Randfuss | Lage::Randholz | Lage::Randdaemmung | Lage::Randputz
                )
        }) {
            let [a, b, c, d] = part.polygon;
            for (i, p, q, offset) in [(0, a, b, -0.5 * w.thick), (1, d, c, 0.5 * w.thick)] {
                if (y(p) - offset).abs() > EPS || (y(q) - offset).abs() > EPS {
                    continue;
                }
                let (l, r) = (x(p), x(q));
                if r < l - EPS {
                    return None;
                }
                ends[i][0] = ends[i][0].min(l);
                ends[i][1] = ends[i][1].max(r);
                net[i] += (r - l) * (part.oben - part.unten);
            }
        }
        let mut holes = Vec::new();
        for o in openings {
            if !o.kind.is_opening()
                || o.host != w.id
                || ![o.a, o.b]
                    .iter()
                    .all(|&p| y(p).abs() <= EPS && x(p).is_finite())
            {
                return None;
            }
            let (a, b) = (x(o.a), x(o.b));
            holes.push((o.id, [a.min(b), a.max(b), o.sill, o.sill + o.height]));
        }
        holes.sort_by(|a, b| a.1[0].total_cmp(&b.1[0]));
        let result = Self {
            id: w.id,
            length,
            height: w.height,
            thickness: w.thick,
            ends,
            holes,
            net,
        };
        // Nur Profile zulassen, deren Nulllage beide Modellflächen reproduziert.
        let reference = result.variante(Aenderung::default()).ok()?;
        for i in 0..2 {
            if !net[i].is_finite() || (net[i] - reference.net[i]).abs() > 1e-6 * net[i].max(1.) {
                return None;
            }
        }
        Some(result)
    }

    pub fn oeffnungen(&self) -> impl Iterator<Item = (u32, f64)> + '_ {
        self.holes.iter().map(|(id, [l, r, _, _])| (*id, r - l))
    }

    pub fn variante(&self, edit: Aenderung) -> Result<Koerper, Fehler> {
        let mm = |n: i32| f64::from(n) * 0.001;
        let [a, b] = edit.rise.map(mm);
        let h = |s: f64| self.height + a + (b - a) * s / self.length;
        let lean = mm(edit.lean);
        let [dl, dr] = edit.splay.map(mm);
        let factor = lean.hypot(1.);
        let point = |i: usize, x: f64, z: f64| [x, (i as f64 - 0.5) * self.thickness + z * lean, z];
        let lengths = self.ends.map(|[l, r]| r - l);
        if self
            .ends
            .iter()
            .flatten()
            .any(|&s| !s.is_finite() || h(s) <= EPS)
            || lengths.iter().any(|&l| l <= EPS)
        {
            return Err(Fehler::Kopf);
        }
        let gross = self
            .ends
            .map(|[l, r]| (r - l) * (h(l) + h(r)) * 0.5 * factor);
        let mut obj = Koerper {
            sides: Default::default(),
            edges: vec![],
            reveals: vec![],
            gross,
            net: gross,
            volume: 0.,
            clearance: None,
        };
        let [[p, q], [r, s]] = self.ends;
        // Grundfläche mit schrägen Stößen. Höhe ist affin in x, daher
        // exakt über die zwei Dreiecksschwerpunkte integrierbar.
        obj.volume = self.thickness / 6.
            * (lengths[0] * (h(p) + h(q) + h(s)) + lengths[1] * (h(p) + h(r) + h(s)));
        let cap = |[x, y]: [f64; 2], top: bool| {
            let mut face = [
                point(0, x, 0.),
                point(1, y, 0.),
                point(1, y, h(y)),
                point(0, x, h(x)),
            ];
            if !top {
                face.reverse()
            }
            face
        };
        obj.edges.extend([cap([p, r], false), cap([q, s], true)]);
        let mut start = [p, r];
        let span = |obj: &mut Koerper, l: [f64; 2], r: [f64; 2], hole: Option<(f64, f64)>| {
            let (low, high) = hole.unwrap_or((0., 0.));
            for i in 0..2 {
                let (x, y) = (l[i], r[i]);
                let mut strip = |z, za, zb| {
                    let mut face = [
                        point(i, x, z),
                        point(i, y, z),
                        point(i, y, zb),
                        point(i, x, za),
                    ];
                    if i == 1 {
                        face.reverse()
                    }
                    obj.sides[i].push(face);
                };
                if low > EPS {
                    strip(0., low, low)
                }
                strip(high, h(x), h(y));
            }
            let deck = |z: f64| {
                [
                    point(0, l[0], z),
                    point(0, r[0], z),
                    point(1, r[1], z),
                    point(1, l[1], z),
                ]
            };
            obj.edges.push([
                point(0, l[0], h(l[0])),
                point(0, r[0], h(r[0])),
                point(1, r[1], h(r[1])),
                point(1, l[1], h(l[1])),
            ]);
            if hole.is_none() || low > EPS {
                let mut base = deck(0.);
                base.reverse();
                obj.edges.push(base);
            }
            if hole.is_some() {
                if low > EPS {
                    obj.reveals.push(deck(low));
                }
                let mut head = deck(high);
                head.reverse();
                obj.reveals.push(head);
                for (pos, rev) in [(l, false), (r, true)] {
                    let [x, y] = pos;
                    let mut jamb = [
                        point(0, x, low),
                        point(1, y, low),
                        point(1, y, high),
                        point(0, x, high),
                    ];
                    if rev {
                        jamb.reverse()
                    }
                    obj.reveals.push(jamb);
                }
            }
        };
        for &(id, [l, r, low, high]) in &self.holes {
            let left = [l, l - dl];
            let right = [r, r + dr];
            if !(low >= 0. && high - low > EPS) {
                return Err(Fehler::Oeffnung(id));
            }
            for i in 0..2 {
                let gap = h(left[i]).min(h(right[i])) - high;
                if !(left[i] > start[i] + EPS
                    && right[i] > left[i] + EPS
                    && right[i] < self.ends[i][1] - EPS
                    && gap > EPS)
                {
                    return Err(Fehler::Oeffnung(id));
                }
                obj.clearance = Some(obj.clearance.map_or(gap, |m| m.min(gap)));
                let cut = (right[i] - left[i]) * (high - low);
                obj.net[i] -= cut * factor;
                obj.volume -= cut * self.thickness * 0.5;
            }
            span(&mut obj, start, left, None);
            span(&mut obj, left, right, Some((low, high)));
            start = right;
        }
        span(&mut obj, start, [q, s], None);
        Ok(obj)
    }
}
