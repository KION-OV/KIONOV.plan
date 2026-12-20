//! Aufteilung an den Stützebenen des zweiten Prismas. Jede verbleibende
//! Zelle ist konvex. Der Schwerpunkt liegt damit im offenen Zellinneren.
use super::*;
struct Side {
    from: Point,
    to: Point,
    plane: Plane,
}
pub(super) struct Prism {
    base: f64,
    lift: V,
    top: Plane,
    bottom: Plane,
    sides: Vec<Side>,
    cuts: Vec<Plane>,
    pub(super) patches: Vec<Patch>,
    pub volume: f64,
}
impl Prism {
    pub fn make(shape: Operand<'_>, tool: bool, origin: V) -> R<Self> {
        let solid =
            GeometryKernel::construct(shape.drawing, shape.form, None).map_err(Error::Input)?;
        let Motion::Extrude { height, offset } = shape.form.motion else {
            return Err(Error::Motion);
        };
        let base = shape.form.base - origin.2;
        let lower = V(0., 0., base);
        let lift = V::from(offset, height);
        let bottom = Plane {
            point: lower,
            n: V(0., 0., -1.),
            source: Source {
                tool,
                surface: Surface::Bottom,
            },
        };
        let top = Plane {
            point: lower + lift,
            n: -bottom.n,
            source: Source {
                tool,
                surface: Surface::Top,
            },
        };
        let mut sides = vec![];
        let mut cuts = vec![bottom, top];
        let mut patches = vec![];
        let mut holes = vec![];
        let mut xy = vec![];
        for (ring, path) in shape.drawing.rings().enumerate() {
            if ring > 0 {
                holes.push(xy.len() / 2)
            }
            let signed: f64 = path
                .edges
                .iter()
                .enumerate()
                .map(|(i, e)| (path.begin(i) - path.start).cross(e.end() - path.start))
                .sum();
            let reverse = (signed < 0.) ^ (ring > 0);
            for (edge, e) in path.edges.iter().enumerate() {
                let (a, b) = (path.begin(edge) - origin.xy(), e.end() - origin.xy());
                xy.extend([a.x, a.y]);
                let (from, to) = if reverse { (b, a) } else { (a, b) };
                let p = V::from(from, base);
                let q = V::from(to, base);
                let n = (q - p).cross(lift).unit()?;
                let plane = Plane {
                    source: Source {
                        tool,
                        surface: Surface::Edge { ring, edge },
                    },
                    point: p,
                    n,
                };
                sides.push(Side { from, to, plane });
                patches.push(Patch {
                    plane,
                    corners: vec![p, q, q + lift, p + lift],
                });
                cuts.push(plane);
            }
        }
        let tris = earcutr::earcut(&xy, &holes, 2).map_err(|_| Error::Open)?;
        let mut area = 0.;
        for ids in tris.chunks_exact(3) {
            let mut corners = ids
                .iter()
                .map(|&i| V(xy[i * 2], xy[i * 2 + 1], base))
                .collect::<Vec<_>>();
            let a = (corners[1] - corners[0]).cross(corners[2] - corners[0]).2;
            if a == 0. {
                continue;
            }
            area += a.abs() * 0.5;
            if a < 0. {
                corners.swap(1, 2)
            }
            patches.push(Patch {
                plane: top,
                corners: corners.iter().map(|&p| p + lift).collect(),
            });
            corners.reverse();
            patches.push(Patch {
                plane: bottom,
                corners,
            });
        }
        let expected = solid.quantities.section_area;
        if (area - expected).abs() > 1e-8 * expected.max(GAP) {
            return Err(Error::Open);
        }
        Ok(Self {
            base,
            lift,
            top,
            bottom,
            sides,
            cuts,
            patches,
            volume: solid.quantities.volume,
        })
    }

    /// Die Materialseite wird an der wirklichen Fläche bestimmt. An
    /// deckungsgleichen Flächen ist kein seitlicher Probeschritt nötig.
    fn relation(&self, p: V, normal: V, eps: f64) -> R<Relation> {
        let z = p.2 - self.base;
        if z < -eps || z > self.lift.2 + eps {
            return Ok(Relation::Uniform(false));
        }
        let projected = p.xy() - self.lift.xy() * (z / self.lift.2);
        let mut inside = false;
        for side in &self.sides {
            let (a, b) = (side.from, side.to);
            let d = b - a;
            if side.plane.side(p).abs() <= eps {
                let q = (projected - a).dot(d) / d.len2();
                if (0.0..=1.).contains(&q) {
                    return Relation::on(side.plane, normal);
                }
            }
            if (a.y > projected.y) != (b.y > projected.y)
                && (projected.x - a.x) < d.x * (projected.y - a.y) / d.y
            {
                inside = !inside
            }
        }
        if inside {
            if z.abs() <= eps {
                return Relation::on(self.bottom, normal);
            }
            if (z - self.lift.2).abs() <= eps {
                return Relation::on(self.top, normal);
            }
        }
        Ok(Relation::Uniform(inside))
    }
    pub fn emit(
        &self,
        other: &Self,
        op: Operation,
        eps: f64,
        budget: &mut Budget,
        out: &mut Vec<Patch>,
    ) -> R<()> {
        for patch in &self.patches {
            let mut pass = vec![patch.corners.clone()];
            let mut next = Vec::new();
            for &plane in &other.cuts {
                next.clear();
                for cell in pass.drain(..) {
                    budget.spend(cell.len())?;
                    split(cell, plane, eps, &mut next)?;
                }
                std::mem::swap(&mut pass, &mut next);
                if pass.len() > MAX_FRAGMENTS {
                    return Err(Error::Complexity);
                }
            }
            for mut cell in pass {
                let mut plane = patch.plane;
                let is_tool = plane.source.tool;
                budget.spend(other.sides.len())?;
                let (other_in, other_out) = match other.relation(midpoint(&cell), plane.n, eps)? {
                    Relation::Uniform(x) => (x, x),
                    // Gemeinsame Flächen werden genau einmal ausgewertet.
                    Relation::Coincident(_) if is_tool => continue,
                    Relation::Coincident(same) => (same, !same),
                };
                let accepts = |v: bool, w: bool| {
                    if is_tool {
                        op.contains(w, v)
                    } else {
                        op.contains(v, w)
                    }
                };
                let a = accepts(true, other_in);
                let b = accepts(false, other_out);
                if a == b {
                    continue;
                }
                if b {
                    plane.n = -plane.n;
                    cell.reverse()
                }
                if out.len() >= MAX_FRAGMENTS {
                    return Err(Error::Complexity);
                }
                out.push(Patch {
                    plane,
                    corners: cell,
                })
            }
        }
        Ok(())
    }
}
enum Relation {
    Uniform(bool),
    Coincident(bool),
}
impl Relation {
    fn on(plane: Plane, normal: V) -> R<Self> {
        let v = normal.dot(plane.n);
        if v.abs() < 1. - 1e-11 {
            return Err(Error::Coincidence);
        }
        Ok(Self::Coincident(v > 0.))
    }
}
fn split(cell: Vec<V>, plane: Plane, eps: f64, list: &mut Vec<Vec<V>>) -> R<()> {
    let side = |p| {
        let v = plane.side(p);
        if v.abs() <= eps {
            0.
        } else {
            v
        }
    };
    let mut left = false;
    let mut right = false;
    for &p in &cell {
        let s = side(p);
        left |= s < 0.;
        right |= s > 0.;
    }
    if !left || !right {
        list.push(cell);
        return Ok(());
    }
    let mut a = vec![];
    let mut b = vec![];
    let mut prev = *cell.last().ok_or(Error::Open)?;
    let mut h = side(prev);
    for &p in &cell {
        let k = side(p);
        if h * k < 0. {
            let q = prev + (p - prev) * (h / (h - k));
            a.push(q);
            b.push(q);
        }
        if k <= 0. {
            a.push(p)
        }
        if k >= 0. {
            b.push(p)
        }
        prev = p;
        h = k;
    }
    if a.len() < 3 || b.len() < 3 {
        return Err(Error::Coincidence);
    }
    list.push(a);
    list.push(b);
    Ok(())
}
