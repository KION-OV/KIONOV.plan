//! Transfer of the storey datum, openings and CAD solids into the shared shell.
use super::{hash, huelle, Book, Model, Pt};
use crate::{
    baukoerper::Kind,
    library::joints::{Body, Storey},
    platte,
};
fn xy(p: Pt) -> [f64; 2] {
    [p.x, p.y]
}
fn ring(v: &[Pt]) -> Vec<[f64; 2]> {
    v.iter().copied().map(xy).collect()
}
impl Model {
    pub(super) fn envelope(&mut self, book: &Book) {
        let s = &mut self.shell;
        s.boundary = book.analysis.boundary.clone();
        if !s.boundary.empty() {
            self.fingerprint = hash(&(&self.fingerprint, &s.boundary));
        }
        if let Some(h) = &book.house {
            s.ground = h.datum.ground;
            for (i, l) in h.levels.iter().enumerate() {
                s.levels.push(Storey {
                    id: book.identity.part("storey", i),
                    name: book.level_name(i).to_string(),
                    z: h.z(i),
                    clear: l.clear,
                    slab: l.plate.depth(),
                    outline: ring(&l.plate.outline),
                });
                for t in h.laeufe(i) {
                    let (a, b) = t.hole();
                    s.voids.entry(i + 1).or_default().push(vec![
                        xy(a),
                        [b.x, a.y],
                        xy(b),
                        [a.x, b.y],
                    ]);
                }
            }
        } else if let Some(z) = self.zones.first() {
            s.levels.push(Storey {
                id: book.identity.part("storey", 0),
                name: book.level_name(0).to_string(),
                z: z.z,
                clear: z.height,
                slab: 0.,
                outline: vec![],
            });
        }
        for v in &book.volumes.bodies {
            let (sin, cos) = v.angle.to_radians().sin_cos();
            let (lo, hi) = v
                .ring
                .iter()
                .map(|p| -p.x * sin + p.y * cos)
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), d| {
                    (a.min(d), b.max(d))
                });
            let kind = match v.kind {
                Kind::Roof => "roof",
                Kind::Basement => "basement",
                Kind::Slab => "slab",
            };
            s.bodies.push(Body {
                id: v.id.clone(),
                name: v.label.clone(),
                kind: kind.into(),
                floor: v.ix(book),
                z: v.z(book)
                    - if v.kind == Kind::Roof {
                        v.depth * v.area_factor()
                    } else {
                        0.
                    },
                depth: v.depth,
                ring: ring(&v.ring),
                holes: v.cuts.iter().map(|c| ring(&c.rand())).collect(),
                pitch: v.pitch,
                normal: [-sin, cos],
                ridge: lo + (hi - lo) * v.ridge,
                area: crate::baukoerper::dach::brutto(book, v) - crate::baukoerper::dach::abzug(book, v), // BIM-13
            });
        }
        let last = s.levels.len().saturating_sub(1);
        if s.boundary
            .unheated
            .iter()
            .any(|id| !self.zones.iter().any(|z| &z.id == id))
            || s.boundary
                .buried
                .iter()
                .any(|w| !self.faces.iter().any(|f| f.wall == *w && f.to.is_none()))
        {
            self.gap(
                0,
                None,
                Pt::default(),
                "Randbedingungen ohne Bauteil. Unter Anschlüsse neu zuordnen.",
            );
        }
        if self.shell.boundary.insulated_roof.is_some() && !self.apply_roof(last) {
            self.gap(last,None,Pt::default(),"Dach muss am obersten Geschoss liegen, die Raumachsen abdecken und ohne Ausschnitt über der Decke liegen. Sonst horizontale Decke wählen.");
        }
        self.joints = crate::joint_geometry!(&*self, |o: &huelle::Opening| o.kind
            == crate::kern::Kind::Window)
        .scan(&self.shell, &self.parts);
    }
    fn apply_roof(&mut self, last: usize) -> bool {
        let Some(v) = self.shell.roof(last) else {
            return false;
        };
        if !v.holes.is_empty() || self.shell.voids.contains_key(&last) {
            return false;
        }
        let path: Vec<_> = v.ring.iter().map(|p| Pt::new(p[0], p[1])).collect();
        let cover = platte::dreiecke(&path);
        let mut budget = 2_000_000usize;
        for z in self.zones.iter().filter(|z| z.floor == last) {
            let t = platte::dreiecke(&z.axes);
            let Some(left) = budget.checked_sub(t.len() * cover.len()) else {
                return false;
            };
            budget = left;
            if t.is_empty()
                || z.axes
                    .iter()
                    .any(|p| v.level(xy(*p)) < z.z + z.height - 1e-6)
                || (huelle::intersect(&t, &cover, &[]) - platte::flaeche(&z.axes)).abs() > 1e-5
            {
                return false;
            }
        }
        for d in &mut self.horizontal {
            if d.top && d.to.is_none() && !d.junction && self.zones[d.from].floor == last {
                d.area /= v.pitch.to_radians().cos();
            }
        }
        for z in self.zones.iter_mut().filter(|z| z.floor == last) {
            z.volume = platte::dreiecke(&z.contour)
                .into_iter()
                .map(|t| v.volume(t.map(xy), z.z))
                .sum();
        }
        for f in &mut self.faces {
            let z = &self.zones[f.from];
            if z.floor == last {
                let extra = v.extra(xy(f.a), xy(f.b), z.z + z.height);
                f.gross += extra;
                f.opaque += extra;
            }
        }
        true
    }
}
