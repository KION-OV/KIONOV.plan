use super::*;
struct Row {
    figure: Section,
    tag: Option<(String, Bounds)>,
}
pub(super) struct Drawing {
    bounds: Bounds,
    forms: Vec<Row>,
    tool: Section,
    headline: String,
    center: Option<Point>,
    axis: Option<[Point; 2]>,
    only_tool: bool,
    dimension: Option<Bounds>,
}
fn extent(q: &Section) -> Option<Bounds> {
    let mut list = q.rings.iter().flat_map(|r| r.points.iter().copied());
    let mut b = Bounds::new(list.next()?);
    list.for_each(|p| b.add(p));
    Some(b)
}
pub(super) fn horizontal(g: &Bake, i: usize, z: f64, stage: Stage) -> R<Drawing> {
    let v = g.shell(i, stage).horizontal(z).map_err(problem)?;
    let tool = g.tool.horizontal(z).map_err(problem)?;
    let mut bounds = extent(&g.source[i].horizontal(z).map_err(problem)?)
        .or_else(|| extent(&v))
        .or_else(|| extent(&tool))
        .ok_or("Hier liegt kein Querschnitt. Höhe ändern.")?;
    if let Some(q) = extent(&v) {
        bounds.add(q.lo);
        bounds.add(q.hi)
    }
    let dimension = extent(&tool);
    let center = dimension.map(|_| g.locate(z));
    let caption = if stage == Stage::Tool {
        g.result.tool_name.as_str()
    } else {
        g.result.targets[i].name.as_str()
    };
    let headline = format!("{caption} · {} · {}", meter(z), area(v.area));
    Ok(Drawing {
        bounds,
        forms: vec![Row {
            figure: v,
            tag: None,
        }],
        tool,
        headline,
        center,
        axis: None,
        only_tool: stage == Stage::Tool,
        dimension,
    })
}
pub(super) fn vertical(g: &Bake, stage: Stage) -> R<Drawing> {
    let draw = |q: &Boundary| -> R<Section> {
        let mut v = q.vertical(g.origin, g.axis).map_err(problem)?;
        for p in v.rings.iter_mut().flat_map(|r| r.points.iter_mut()) {
            p.y = -p.y
        }
        Ok(v)
    };
    let tool = draw(&g.tool)?;
    let mut bounds = extent(&tool);
    let mut forms = vec![];
    if stage != Stage::Tool {
        for (i, q) in g.result.targets.iter().enumerate() {
            let figure = draw(g.shell(i, stage))?;
            if let Some(b) = extent(&figure) {
                if let Some(ref mut ext) = bounds {
                    ext.add(b.lo);
                    ext.add(b.hi)
                } else {
                    bounds = Some(b)
                }
                let tag = Some((format!("{} · {}", q.floor, meter(-b.lo.y)), b));
                forms.push(Row { figure, tag });
            }
        }
    }
    let bounds = bounds.ok_or("Kein Querschnitt durch die Mittelachse des Werkzeugs.")?;
    let axis = Some([p(0., -g.base), p(g.delta.length(), -g.base - g.rise)]);
    let area_sum = if stage == Stage::Tool {
        tool.area
    } else {
        forms.iter().map(|r| r.figure.area).sum()
    };
    let headline = format!(
        "Werkzeugachse · {}° · {}",
        f(g.axis.angle().to_degrees(), 3),
        area(area_sum)
    );
    Ok(Drawing {
        bounds,
        forms,
        tool,
        headline,
        center: None,
        axis,
        only_tool: stage == Stage::Tool,
        dimension: None,
    })
}
pub(super) fn label(pen: &Painter, q: Pos2, align: Align2, text: &str, color: Color32) {
    let label = pen.layout_no_wrap(text.into(), sem(12.5), color);
    let bounds = align.anchor_size(q, label.size());
    pen.rect_filled(
        bounds.expand2(vec2(5., 2.)),
        3.,
        Color32::from_white_alpha(240),
    );
    pen.galley(bounds.min, label, color);
}
fn patch(pen: &Painter, d: &Section, at: &impl Fn(Point) -> Pos2, fill: Color32, edge: Color32) {
    if d.rings.is_empty() {
        return;
    }
    let paths = d
        .rings
        .iter()
        .map(|q| {
            q.points
                .iter()
                .chain(q.points.first())
                .copied()
                .map(at)
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    let mut mesh = egui::epaint::Mesh::default();
    crate::planbild::fill_segments(
        &mut mesh,
        paths.iter().flat_map(|r| r.windows(2)),
        pen.clip_rect(),
    );
    for v in &mut mesh.vertices {
        v.color = fill
    }
    if !mesh.indices.is_empty() {
        pen.add(Shape::mesh(mesh));
    }
    for path in paths {
        pen.add(Shape::line(path, Stroke::new(1.7_f32, edge)));
    }
}
fn dimension(pen: &Painter, a: Pos2, b: Pos2, d: Vec2, v: f64) {
    if a.distance(b) < 48. {
        return;
    }
    let line = Stroke::new(1.0_f32, OCHRE);
    let (a1, b1) = (a + d, b + d);
    pen.line_segment([a1, b1], line);
    for (x, y) in [(a, a1), (b, b1)] {
        pen.line_segment([x + d * 0.18, y + d * 0.14], line);
        pen.circle_filled(y, 2.1, OCHRE);
    }
    let name = format!("{} mm", f(v * 1000., 2));
    if a.distance(b) > 92. {
        label(pen, a1.lerp(b1, 0.5), Align2::CENTER_CENTER, &name, OCHRE)
    } else {
        let at = a1.lerp(b1, 0.5) + d * 0.66;
        label(
            pen,
            at,
            if d.x > 0. {
                Align2::LEFT_CENTER
            } else {
                Align2::CENTER_CENTER
            },
            &name,
            OCHRE,
        )
    }
}
impl Drawing {
    pub fn paint(&self, pen: &Painter, r: Rect, pan: Vec2, zoom: f32, move_tool: bool) -> f32 {
        let mid = self.bounds.middle();
        let size = self.bounds.size();
        let extra = if self.axis.is_some() && r.width() > 528. {
            112.
        } else {
            46.
        };
        let k = ((r.width() - extra).max(56.) as f64 / size.x.max(1e-8))
            .min((r.height() - 94.).max(32.) as f64 / size.y.max(1e-8))
            * zoom as f64;
        let at = |q: Point| {
            r.center() + pan + vec2(((q.x - mid.x) * k) as f32, ((q.y - mid.y) * k) as f32)
        };
        if !self.only_tool {
            for d in &self.forms {
                patch(pen, &d.figure, &at, FILL, TEAL)
            }
        }
        let tone = if self.only_tool {
            Color32::from_rgb(247, 214, 177)
        } else {
            Color32::from_rgba_unmultiplied(237, 150, 62, 69)
        };
        patch(pen, &self.tool, &at, tone, OCHRE);
        if let Some([a, b]) = self.axis {
            let u = at(a);
            let v = at(b);
            let d = (v - u).normalized() * 13.;
            pen.extend(Shape::dashed_line(
                &[u - d, v + d],
                Stroke::new(1.45_f32, OCHRE),
                6.,
                4.,
            ));
            for q in [u, v] {
                pen.circle_filled(q, 3., OCHRE);
                if r.width() > 465. {
                    label(
                        pen,
                        q + vec2(0., if q == u { 20. } else { -20. }),
                        Align2::CENTER_CENTER,
                        &meter(if q == u { -a.y } else { -b.y }),
                        OCHRE,
                    )
                }
            }
            let mut last = vec![];
            for q in &self.forms {
                if let Some((name, b)) = &q.tag {
                    let u = at(b.lo);
                    if !last.iter().any(|y: &f32| (*y - u.y).abs() < 27.) {
                        let w = (r.width() - 144.).max(3.);
                        let pos = pos2(u.x.max(r.left() + 6.).min(r.left() + w), u.y - 7.);
                        label(pen, pos, Align2::LEFT_BOTTOM, name, INK);
                        last.push(u.y)
                    }
                    if r.width() > 411. && b.size().y * k > 9. {
                        let v = at(b.hi);
                        pen.vline(v.x + 11., u.y..=v.y, Stroke::new(1_f32, TEAL));
                        for y in [u.y, v.y] {
                            pen.hline(v.x + 3.0..=v.x + 15., y, Stroke::new(1_f32, TEAL));
                        }
                        let h = format!("{} mm", f(b.size().y * 1000., 2));
                        label(pen, v + vec2(0., 6.), Align2::RIGHT_TOP, &h, TEAL);
                    }
                }
            }
        } else if let Some(b) = self.dimension {
            let lo = at(b.lo);
            let hi = at(b.hi);
            let c = pos2(hi.x, lo.y);
            dimension(pen, lo, c, vec2(0., -25.), b.size().x);
            dimension(pen, c, hi, vec2(25., 0.), b.size().y);
            if let Some(center) = self.center {
                let q = at(center);
                if move_tool {
                    pen.circle_filled(q, 11., Color32::WHITE);
                    pen.circle_stroke(q, 11., Stroke::new(1.6_f32, OCHRE));
                }
                for d in [vec2(7., 0.), vec2(0., 7.)] {
                    pen.line_segment([q - d, q + d], Stroke::new(1.6_f32, OCHRE));
                }
            }
        }
        if r.height() > 142. {
            label(
                pen,
                r.left_top() + vec2(8., 3.),
                Align2::LEFT_TOP,
                &self.headline,
                INK,
            );
            if r.width() > 414. {
                let title = if move_tool {
                    "Ziehen · 1 mm"
                } else if self.axis.is_some() {
                    "Werkzeug im Schnitt"
                } else {
                    "Werkzeug"
                };
                label(
                    pen,
                    r.right_bottom() - vec2(7., 1.),
                    Align2::RIGHT_BOTTOM,
                    title,
                    OCHRE,
                )
            }
        }
        k as f32
    }
}
