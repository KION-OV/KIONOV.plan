//! Zwei Läufe mit gemeinsamem Podest. Das obere freie Plattenbauteil ist
//! Eigentümer der Öffnung. Angrenzende Platten bleiben unverändert.
use super::geometrie::{divide, Ridge};
use super::*;
use crate::treppe::rect;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Form {
    L,
    U,
}
impl Form {
    pub fn label(self) -> &'static str {
        match self {
            Self::L => "L-Treppe",
            Self::U => "U-Treppe",
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Guard {
    pub id: String,
    pub height: f64,
    pub enabled: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Turn {
    pub id: String,
    pub form: Form,
    pub host: String,
    pub base: Option<String>,
    pub cut: String,
    pub start_z: f64,
    pub pivot: Pt,
    pub direction: usize,
    pub right: bool,
    pub width: f64,
    pub count: usize,
    pub first: usize,
    pub going: f64,
    pub landing: f64,
    pub gap: f64,
    pub head: f64,
    pub guard: Guard,
}
#[derive(Clone, Copy, Debug)]
pub(crate) struct Step {
    pub lo: Pt,
    pub hi: Pt,
    pub z: f64,
    pub land: bool,
}
#[derive(Clone, Copy)]
pub(crate) struct Rail {
    pub a: Pt,
    pub b: Pt,
    pub z0: f64,
    pub z1: f64,
}
pub(crate) struct Layout {
    pub low: f64,
    pub high: f64,
    pub height: f64,
    pub steps: Vec<Step>,
    pub rails: Vec<Rail>,
    pub cut: Cut,
    pub line: [Pt; 4],
}
pub(crate) struct Clash {
    pub message: String,
    pub p: Pt,
    pub z: f64,
    pub step: usize,
}

impl Turn {
    pub fn new(plate: &Body) -> Self {
        let (mut lo, mut hi) = (plate.ring[0], plate.ring[0]);
        for &q in &plate.ring {
            lo = Pt::new(lo.x.min(q.x), lo.y.min(q.y));
            hi = Pt::new(hi.x.max(q.x), hi.y.max(q.y));
        }
        Self {
            id: uid(),
            form: Form::U,
            host: plate.id.clone(),
            base: None,
            cut: uid(),
            start_z: 0.,
            pivot: (lo + hi) * 0.5 + Pt::new(0.55, -0.75),
            direction: 0,
            right: true,
            width: 1.,
            count: 18,
            first: 9,
            going: 0.265,
            landing: 1.15,
            gap: 0.18,
            head: 2.1,
            guard: Guard {
                id: uid(),
                height: 1.,
                enabled: true,
            },
        }
    }
    pub fn check(&self) -> Result<(), String> {
        if self.direction >= 4
            || !(6..=60).contains(&self.count)
            || self.first < 3
            || self.first > self.count - 3
            || !(0.40..=3.).contains(&self.width)
            || !(0.11..=0.6).contains(&self.going)
            || !(self.width..=4.).contains(&self.landing)
            || !(0.0..=2.).contains(&self.gap)
            || !(0.5..=4.).contains(&self.head)
            || !(0.30..=2.).contains(&self.guard.height)
            || !(-500.0..=2000.).contains(&self.start_z)
            || !(-1e5..=1e5).contains(&self.pivot.x)
            || !(-1e5..=1e5).contains(&self.pivot.y)
        {
            return Err("Maße prüfen. Beide Läufe brauchen mindestens drei Steigungen und das Podest mindestens die Laufbreite.".into());
        }
        Ok(())
    }
    fn at(&self, x: f64, y: f64) -> Pt {
        let y = if self.right { y } else { -y };
        self.pivot
            + match self.direction {
                0 => Pt::new(x, y),
                1 => Pt::new(-y, x),
                2 => Pt::new(-x, -y),
                _ => Pt::new(y, -x),
            }
    }
    pub fn lengths(&self) -> (f64, f64) {
        (
            (self.first.saturating_sub(1)) as f64 * self.going,
            self.count.saturating_sub(self.first + 1) as f64 * self.going,
        )
    }
    pub fn opening(&self) -> Cut {
        let (x, y) = self.lengths();
        let w = self.width * 0.5;
        let (left, right) = match self.form {
            Form::L => (-x - 0.05, w + y),
            Form::U => (-y, 3. * w + self.gap + 0.05),
        };
        let (lo, hi) = rect(
            self.at(left, -w - 0.05),
            self.at(self.landing + 0.05, right),
        );
        Cut {
            id: self.cut.clone(),
            lo,
            hi,
            form: Vec::new(),
        }
    }
    pub fn layout(&self, vol: &Volumes, b: &Book) -> Result<Layout, String> {
        self.check()?;
        let plate = vol
            .bodies
            .iter()
            .find(|p| p.id == self.host && p.kind == Kind::Slab)
            .ok_or("Die obere freie Platte fehlt.")?;
        let low = if let Some(id) = &self.base {
            vol.bodies
                .iter()
                .find(|p| p.id == *id && p.kind != Kind::Roof)
                .ok_or("Die untere Platte fehlt.")?
                .z(b)
        } else {
            self.start_z
        };
        let high = plate.z(b);
        if !(0.5..=12.).contains(&(high - low)) {
            return Err("Die Austrittsplatte muss 0,50 bis 12 m über dem Antritt liegen.".into());
        }
        let height = (high - low) / self.count as f64;
        let g = self.going;
        let (a, c) = self.lengths();
        let w = self.width * 0.5;
        let mid = self.width + self.gap;
        let z = |n: usize| low + height * n as f64;
        let extent = if self.form == Form::L { w } else { mid + w };
        let mut steps = Vec::new();
        let mut push = |i, x, y, u, v| {
            let (lo, hi) = rect(self.at(x, y), self.at(u, v));
            steps.push(Step {
                lo,
                hi,
                z: z(i),
                land: i == self.first,
            });
        };
        for j in 1..self.first {
            let x = (j - 1) as f64 * g - a;
            push(j, x, -w, x + g, w);
        }
        push(self.first, 0., -w, self.landing, extent);
        for j in 1..self.count - self.first {
            let u = (j - 1) as f64 * g;
            let n = self.first + j;
            match self.form {
                Form::L => push(n, self.landing - self.width, w + u, self.landing, w + u + g),
                Form::U => push(n, -u - g, mid - w, -u, mid + w),
            }
        }
        let line = [
            self.at(-a, 0.),
            self.at(self.landing - w, 0.),
            if self.form == Form::L {
                self.at(self.landing - w, w)
            } else {
                self.at(self.landing - w, mid)
            },
            if self.form == Form::L {
                self.at(self.landing - w, w + c)
            } else {
                self.at(-c, mid)
            },
        ];
        let mut rails = Vec::new();
        if self.guard.enabled {
            let pod = z(self.first);
            let mut segment = |a: Pt, b: Pt, x: f64, y: f64| {
                let h = self.guard.height;
                let n = a.dist(b).ceil().max(1.) as usize;
                if a.dist(b) < 1e-6 {
                    return;
                }
                rails.push(Rail {
                    a,
                    b,
                    z0: x + h,
                    z1: y + h,
                });
                for k in 0..=n {
                    let t = k as f64 / n as f64;
                    let p = a + (b - a) * t;
                    let bottom = x + (y - x) * t;
                    if !rails.iter().any(|r| r.a == p && r.b == p) {
                        rails.push(Rail {
                            a: p,
                            b: p,
                            z0: bottom,
                            z1: bottom + h,
                        });
                    }
                }
            };
            for side in [-w, w] {
                segment(self.at(-a, side), self.at(0., side), z(1), pod);
                match self.form {
                    Form::L => segment(
                        self.at(self.landing - w + side, w),
                        self.at(self.landing - w + side, w + c),
                        z(self.first + 1),
                        high,
                    ),
                    Form::U => segment(
                        self.at(0., mid + side),
                        self.at(-c, mid + side),
                        z(self.first + 1),
                        high,
                    ),
                }
            }
            segment(self.at(0., -w), self.at(self.landing, -w), pod, pod);
            segment(
                self.at(self.landing, -w),
                self.at(self.landing, extent),
                pod,
                pod,
            );
            if self.form == Form::U {
                segment(self.at(self.landing, extent), self.at(0., extent), pod, pod);
            }
        }
        Ok(Layout {
            low,
            high,
            height,
            steps,
            rails,
            cut: self.opening(),
            line,
        })
    }
}
/// Die exakte Schnittmenge der Bewegungszone mit einem Plattendreieck.
/// Auch bei geneigten Dachflächen werden die beiden Koten separat beschnitten.
fn obstacle(
    tris: &[[Pt; 3]],
    s: Step,
    head: f64,
    top: impl Fn(Pt) -> f64,
    thickness: f64,
) -> Option<(Pt, f64)> {
    for tri in tris {
        let mut poly = tri.to_vec();
        for n in 0..6 {
            poly = divide(&poly, |p| match n {
                0 => p.x - s.lo.x,
                1 => s.hi.x - p.x,
                2 => p.y - s.lo.y,
                3 => s.hi.y - p.y,
                4 => top(p) - s.z - 1e-7,
                _ => s.z + head - top(p) + thickness - 1e-7,
            })[1]
                .clone();
            if poly.len() < 3 {
                break;
            }
        }
        if poly.len() >= 3 && platte::flaeche(&poly) > 1e-8 {
            let p =
                poly.iter().copied().fold(Pt::default(), |a, b| a + b) * (1. / poly.len() as f64);
            return Some((p, (top(p) - thickness).max(s.z)));
        }
    }
    None
}
impl Layout {
    pub fn clash(&self, t: &Turn, vol: &Volumes, b: &Book) -> Option<Clash> {
        let hit = |title: &str, tri: &[[Pt; 3]], z: f64, depth: f64, ridge: Option<Ridge>| {
            for (i, &step) in self.steps.iter().enumerate() {
                if let Some((p, h)) = obstacle(
                    tri,
                    step,
                    t.head,
                    |p| z + ridge.map_or(0., |r| r.height(p)),
                    depth,
                ) {
                    return Some(Clash {
                        p,
                        z: h,
                        step: i,
                        message: format!(
                            "{} trifft {}. Frei {} m statt {} m.",
                            title,
                            if step.land {
                                "Podest".into()
                            } else {
                                format!("Stufe {}", i + 1)
                            },
                            de(h - step.z),
                            de(t.head)
                        ),
                    });
                }
            }
            None
        };
        for v in &vol.bodies {
            if let Some(x) = hit(
                &v.label,
                &v.triangles(),
                v.z(b),
                v.depth * v.area_factor(),
                Some(Ridge::new(v)),
            ) {
                return Some(x);
            }
            if v.kind == Kind::Basement {
                if let Ok(inner) = v.inner() {
                    for i in 0..inner.len() {
                        let j = (i + 1) % inner.len();
                        let (a, c, d, e) = (v.ring[i], v.ring[j], inner[j], inner[i]);
                        if let Some(x) = hit(
                            &v.label,
                            &[[a, c, d], [d, e, a]],
                            v.z(b) + v.clear,
                            v.clear,
                            None,
                        ) {
                            return Some(x);
                        }
                    }
                }
            }
        }
        if let Some(h) = &b.house {
            for (i, lv) in h.levels.iter().enumerate() {
                let triangles = match i.checked_sub(1).and_then(|i| h.stair(i)) {
                    Some(s) => {
                        let (lo, hi) = s.hole();
                        platte::mit_loch(&lv.plate.outline, lo, hi)
                    }
                    None => platte::dreiecke(&lv.plate.outline),
                };
                if let Some(x) = hit(
                    &format!("Platte {}", b.level_name(i)),
                    &triangles,
                    h.z(i),
                    lv.plate.depth(),
                    None,
                ) {
                    return Some(x);
                }
            }
            if let Some(x) = hit(
                "Dachplatte",
                &platte::dreiecke(&h.roof.outline),
                h.top(),
                h.roof.depth(),
                None,
            ) {
                return Some(x);
            }
        }
        None
    }
    pub fn rail_length(&self) -> f64 {
        self.rails
            .iter()
            .map(|r| r.a.dist(r.b).hypot(r.z1 - r.z0))
            .sum()
    }
    pub fn mesh(&self, rail: bool, offset: f64) -> Vec<Face> {
        let mut faces = Vec::new();
        let mut block =
            |lo: Pt, hi: Pt, high0: f64, high1: f64, dx: bool, depth: f64, color: [u8; 3]| {
                let p = [lo, Pt::new(hi.x, lo.y), hi, Pt::new(lo.x, hi.y)];
                let high = if dx {
                    [high0, high1, high1, high0]
                } else {
                    [high0, high0, high1, high1]
                };
                let upper = std::array::from_fn::<_, 4, _>(|i| (p[i], high[i] + offset));
                let lower = upper.map(|(p, z)| (p, z - depth));
                let mut side = |a, b, c, d| {
                    faces.push(Face {
                        points: [a, b, c],
                        color,
                    });
                    faces.push(Face {
                        points: [c, d, a],
                        color,
                    });
                };
                side(upper[0], upper[1], upper[2], upper[3]);
                side(lower[3], lower[2], lower[1], lower[0]);
                for i in 0..4 {
                    let j = (i + 1) % 4;
                    side(lower[i], lower[j], upper[j], upper[i]);
                }
            };
        if rail {
            for r in &self.rails {
                let (lo, hi) = rect(r.a, r.b);
                let d = Pt::new(0.021, 0.021);
                if r.a == r.b {
                    block(lo - d, hi + d, r.z1, r.z1, true, r.z1 - r.z0, [52, 85, 101]);
                } else {
                    let (u, v) = if lo == r.a {
                        (r.z0, r.z1)
                    } else {
                        (r.z1, r.z0)
                    };
                    block(lo - d, hi + d, u, v, lo.x < hi.x, 0.045, [42, 71, 94]);
                }
            }
        } else {
            for s in &self.steps {
                block(
                    s.lo,
                    s.hi,
                    s.z,
                    s.z,
                    true,
                    if s.land { 0.16 } else { self.height + 0.035 },
                    if s.land {
                        [195, 133, 81]
                    } else {
                        [223, 178, 124]
                    },
                );
            }
        }
        faces
    }
}
pub(super) fn de(x: f64) -> String {
    format!("{x:.3}").replace('.', ",")
}
impl Volumes {
    pub fn remove_turn(&mut self, uid: &str) {
        if let Some(i) = self.turns.iter().position(|q| q.id == uid) {
            let t = self.turns.remove(i);
            if let Some(v) = self.bodies.iter_mut().find(|v| v.id == t.host) {
                v.cuts.retain(|c| c.id != t.cut);
            }
        }
    }
    pub fn with_turn(&self, t: &Turn) -> Result<Volumes, String> {
        t.check()?;
        let mut v = self.clone();
        v.remove_turn(&t.id);
        let host = v
            .bodies
            .iter_mut()
            .find(|v| v.id == t.host && v.kind == Kind::Slab)
            .ok_or("Eine obere Platte wählen.")?;
        host.cuts.push(t.opening());
        v.turns.push(t.clone());
        Ok(v)
    }
    pub fn check_turns(&self, b: &Book) -> Result<(), String> {
        for t in &self.turns {
            let l = t.layout(self, b)?;
            if let Some(hit) = l.clash(t, self, b) {
                return Err(hit.message);
            }
        }
        Ok(())
    }
}
