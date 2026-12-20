use super::super::geometrie::Ridge;
use super::*;
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Attic {
    host: String,
    dormer: Option<String>,
    light: Option<String>,
}
#[derive(Clone, Debug)]
pub(super) struct Roof {
    pub pitch: f64,
    pub ridge: f64,
    pub dormer: bool,
    pub light: bool,
    pub width: f64,
    pub offset: f64,
    pub window: f64,
    pub span: f64,
}
impl Default for Roof {
    fn default() -> Self {
        Self {
            pitch: 32.,
            ridge: 0.5,
            dormer: true,
            light: true,
            width: 2.,
            offset: 2.,
            window: 7.,
            span: 1.1,
        }
    }
}
impl Roof {
    pub(super) fn build(&self, b: &mut Book) -> R<String> {
        let h = b.house.as_ref().ok_or("Geschosse fehlen.")?;
        let [v] = b.volumes.bodies.as_mut_slice() else {
            return Err("Ein einzelnes Hausdach wählen.".into());
        };
        if v.kind != Kind::Roof || v.gable.is_none() || v.angle != 0. || h.levels.len() != 3 {
            return Err("H1 braucht ein Dach mit First in X-Richtung und Wandabschluss.".into());
        }
        let old = b.volumes.fit.as_ref().and_then(|f| f.attic.as_ref());
        let mut a = old.cloned().unwrap_or(Attic {
            host: v.id.clone(),
            dormer: None,
            light: None,
        });
        let before = (v.pitch, v.ridge, v.net());
        v.cuts
            .retain(|c| Some(&c.id) != a.dormer.as_ref() && Some(&c.id) != a.light.as_ref());
        v.pitch = self.pitch;
        v.ridge = self.ridge;
        v.z = h.levels[2].clear + h.roof.depth() + v.depth * v.area_factor() + 0.02;
        let x = h
            .roof
            .outline
            .iter()
            .map(|p| p.x)
            .fold(f64::INFINITY, f64::min);
        let y = h
            .roof
            .outline
            .iter()
            .map(|p| p.y)
            .fold(f64::NEG_INFINITY, f64::max)
            - 1.;
        for (slot, on, start, width, len) in [
            (&mut a.dormer, self.dormer, self.offset, self.width, 2.4),
            (&mut a.light, self.light, self.window, self.span, 1.5),
        ] {
            if !on {
                *slot = None;
                continue;
            }
            if !(0.5..=5.).contains(&width) || !start.is_finite() {
                return Err("Breite oder Lage der Dachöffnung prüfen.".into());
            }
            let mut c = Cut::new(Pt::new(x + start, y - len), Pt::new(x + start + width, y));
            if let Some(id) = slot.as_ref() {
                c.id = id.clone()
            }
            *slot = Some(c.id.clone());
            v.cuts.push(c);
        }
        v.check()?;
        let msg=format!("Dach {:.1}° → {:.1}° · First {:.0} → {:.0} % · netto {:.2} → {:.2} m² · Gaube {} · Dachfenster {}",before.0,v.pitch,before.1*100.,v.ridge*100.,before.2,v.net(),if self.dormer{format!("{:.2} m",self.width)}else{"aus".into()},if self.light{format!("{:.2} m",self.span)}else{"aus".into()});
        a.faces(b, 0.)?;
        b.volumes.fit.get_or_insert_with(Default::default).attic = Some(a);
        Ok(msg)
    }
}
type Vertex = (Pt, f64);
fn panel(out: &mut Vec<Face>, p: [Vertex; 4], color: [u8; 3]) {
    for ids in [[0, 1, 2], [0, 2, 3]] {
        out.push(Face {
            points: ids.map(|i| p[i]),
            color,
        });
    }
}
fn glass(out: &mut Vec<Face>, p: [Vertex; 4]) {
    let mid = |a: Vertex, b: Vertex, t: f64| (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
    let inset = std::array::from_fn(|i| mid(p[i], p[(i + 2) % 4], 0.085));
    for i in 0..4 {
        let j = (i + 1) % 4;
        panel(out, [p[i], p[j], inset[j], inset[i]], [61, 70, 78]);
    }
    panel(out, inset, [110, 166, 194]);
}
impl Attic {
    pub(super) fn spans(&self, b: &Book, a: Pt, end: Pt, out: &mut Vec<Span>) {
        let Some(v) = b.volumes.bodies.iter().find(|v| v.id == self.host) else {
            return;
        };
        if a.dist(end) < 1e-8 {
            return;
        }
        let dir = (end - a) * (1. / a.dist(end));
        let r = Ridge::new(v);
        for c in &v.cuts {
            let gaube = self.dormer.as_ref() == Some(&c.id);
            if !gaube && self.light.as_ref() != Some(&c.id) {
                continue;
            }
            let z = |x: f64| {
                let p = a + dir * x;
                v.z(b)
                    + if gaube {
                        r.height(c.lo) - 0.09 * (p.y - c.lo.y) / (c.hi.y - c.lo.y)
                    } else {
                        r.height(p)
                    }
            };
            for (x0, x1) in platte::strecken(&c.ring(), a, end) {
                out.push(Span {
                    x0,
                    x1,
                    z0: z(x0),
                    z1: z(x1),
                    depth: if gaube { 0.09 } else { 0.035 },
                    base: None,
                    kind: Kind::Roof,
                    wall: false,
                });
            }
        }
    }

    pub(super) fn settings(&self, h: &House, v: &Body) -> Roof {
        let mut s = Roof {
            pitch: v.pitch,
            ridge: v.ridge,
            dormer: false,
            light: false,
            ..Default::default()
        };
        let x = h
            .roof
            .outline
            .iter()
            .map(|p| p.x)
            .fold(f64::INFINITY, f64::min);
        for c in &v.cuts {
            if Some(&c.id) == self.dormer.as_ref() {
                s.dormer = true;
                s.width = c.hi.x - c.lo.x;
                s.offset = c.lo.x - x;
            }
            if Some(&c.id) == self.light.as_ref() {
                s.light = true;
                s.span = c.hi.x - c.lo.x;
                s.window = c.lo.x - x;
            }
        }
        s
    }

    pub(super) fn faces(&self, b: &Book, gap: f64) -> R<Vec<Face>> {
        let v = b
            .volumes
            .bodies
            .iter()
            .find(|v| {
                v.id == self.host && v.kind == Kind::Roof && v.angle == 0. && v.gable.is_some()
            })
            .ok_or("Dachbezug der Aufbauten prüfen.")?;
        let r = Ridge::new(v);
        let z = v.z(b) + gap * (v.ix(b).ok_or("Dachebene fehlt.")? + 1) as f64;
        let mut out = vec![];
        for (gaube, id) in [(true, &self.dormer), (false, &self.light)] {
            let Some(id) = id else { continue };
            let c = v
                .cuts
                .iter()
                .find(|c| &c.id == id)
                .ok_or("Verknüpfte Dachöffnung fehlt.")?;
            if c.hi.x - c.lo.x < 0.49 || c.hi.y - c.lo.y < 0.5 || r.split(c.lo, c.hi).is_some() {
                return Err("Öffnung zu klein oder über dem First.".into());
            }
            let p = c.ring().map(|q| (q, z + r.height(q)));
            if !gaube {
                glass(&mut out, p);
                continue;
            }
            let head = p[0].1 - 0.09;
            if head - p[2].1 < 0.65 {
                return Err(
                    "Gaube braucht mehr Gefälle zur Traufe. Neigung erhöhen oder Gaube abwählen."
                        .into(),
                );
            }
            let a = (p[3].0, head);
            let d = (p[2].0, head);
            for points in [[p[0], p[3], a], [p[1], d, p[2]]] {
                out.push(Face {
                    points,
                    color: [223, 219, 207],
                });
            }
            panel(&mut out, [p[0], p[1], d, a], [91, 96, 98]);
            glass(&mut out, [p[3], p[2], d, a]);
        }
        Ok(out)
    }
}
