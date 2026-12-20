use super::*;
fn current_curve(g: &Profile, i: Index) -> Option<Curve> {
    g.get(i.ring)?.curve(i.edge).ok()
}
fn visit(g: &Profile, mut f: impl FnMut(Index, Curve)) {
    for (ring, path) in g.rings().enumerate() {
        for edge in 0..path.edges.len() {
            let ix = Index::new(ring, edge);
            if let Some(c) = current_curve(g, ix) {
                f(ix, c)
            }
        }
    }
}
fn edge(g: &Profile, q: Point, tol: f64) -> Option<Index> {
    let mut found = None;
    let mut best = tol;
    visit(g, |ix, c| {
        if !c.bounds().pad(best).contains(q) {
            return;
        }
        let h = c.nearest(q);
        if h.distance < best {
            best = h.distance;
            found = Some(ix)
        }
    });
    found
}
fn grip(sk: &Sketch, v: View, screen: Pos2) -> Option<(Index, Handle)> {
    if sk.tool != Tool::Select {
        return None;
    }
    let g = sk.geom.as_ref()?;
    let mut best = 10.;
    let mut found = None;
    let mut test = |ix: Index, h: Handle, q: Point| {
        let d = v.pos(q).distance(screen);
        if d < best {
            best = d;
            found = Some((ix, h))
        }
    };
    if let Some(k) = sk.selected {
        for (h, q) in sk.handles(k) {
            test(k, h, q)
        }
    }
    for (ring, path) in g.rings().enumerate() {
        if !path.edges.is_empty() {
            test(Index::new(ring, 0), Handle::Start, path.start)
        }
        for (edge, e) in path.edges.iter().enumerate() {
            test(Index::new(ring, edge), Handle::End, e.end())
        }
    }
    found
}
pub(in crate::profil) fn draw(ui: &mut Ui, pad: &mut Pad, plan: &Plan, size: egui::Vec2) {
    let (a, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let painter = ui.painter_at(a);
    painter.rect_filled(a, 2., PAPER);
    let sc = &mut pad.view;
    sc.area = a;
    if sc.fit {
        let shape = if let Some(r) = &pad.check {
            r.after.as_ref().or(r.before.as_ref()).map(|v| &v.shape)
        } else {
            pad.state.sketch.geom.as_ref()
        };
        let offer = pad.offer.as_ref().and_then(|o| o.recipe.profile().ok());
        sc.home(&plan.doc, offer.as_ref().or(shape))
    }
    let pointer = ui.input(|e| e.pointer.hover_pos());
    let hovered = pointer.filter(|&q| a.contains(q) && (resp.hovered() || resp.dragged()));
    if let Some(pt) = hovered {
        let dz = ui.input(|i| i.smooth_scroll_delta.y);
        if dz != 0. {
            sc.zoom(pt, (dz as f64 / 230.).exp())
        }
        if resp.double_clicked_by(PointerButton::Middle) {
            sc.fit = true
        }
    }
    let editable = pad.sheet.is_none() && pad.check.is_none() && !pad.prompt && !pad.expired;
    if resp.drag_started_by(PointerButton::Primary) {
        let start = ui.input(|i| i.pointer.press_origin()).or(pointer);
        pad.moving = false;
        if let Some(q) =
            start.filter(|_| editable && !pad.aim.armed && pad.state.sketch.tool == Tool::Select)
        {
            if pad.fields_dirty() {
                pad.error = "Zuerst die eingegebenen Werte übernehmen.".into()
            } else if let Some((i, h)) = grip(&pad.state.sketch, pad.view, q) {
                pad.drag = Some((i, h, pad.state.clone()));
                pad.state.sketch.select(Some(i))
            } else {
                pad.moving = true
            }
        } else if !editable {
            pad.moving = true
        }
    }
    if resp.dragged_by(PointerButton::Middle)
        || resp.dragged_by(PointerButton::Secondary)
        || pad.moving && resp.dragged_by(PointerButton::Primary)
    {
        let delta = resp.drag_delta();
        pad.view.center = pad.view.center - p(delta.x as f64, delta.y as f64) / pad.view.scale;
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
    }
    let view = pad.view;
    let mut indicator = None;
    if let Some(pt) = hovered {
        let mut v = view;
        if ui.input(|k| k.modifiers.alt) {
            v.snap = false
        }
        let screen = view.model(pt);
        let selecting = pad.state.sketch.tool == Tool::Select && pad.drag.is_none();
        let pointing = pad.aim.armed
            || ui.input(|i| i.key_pressed(egui::Key::F) || i.key_pressed(egui::Key::R));
        let (q, mode, skip) = if !editable || selecting && !pointing {
            (screen, String::new(), false)
        } else {
            super::praezision::target(
                ui,
                pad,
                v,
                plan,
                pt,
                resp.clicked_by(PointerButton::Primary),
            )
        };
        pad.pointer = format!("X {}   Y {} mm   {}", mm(q.x), mm(q.y), mode);
        if editable && !pad.moving {
            if skip {
                ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
                indicator = Some(q)
            } else if selecting {
                let grip = grip(&pad.state.sketch, view, pt);
                let found = grip
                    .map(|g| g.0)
                    .or_else(|| edge(pad.state.sketch.geom.as_ref()?, screen, 8. / view.scale));
                if grip.is_some() {
                    ui.ctx().set_cursor_icon(CursorIcon::Grab)
                } else if found.is_some() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand)
                }
                if resp.clicked_by(PointerButton::Primary) {
                    if pad.fields_dirty() {
                        pad.error = "Zuerst die geänderten Koordinaten anwenden.".into()
                    } else {
                        pad.state.sketch.select(found);
                        pad.refresh()
                    }
                }
            } else if let Some((ix, h, before)) = &pad.drag {
                ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                let mut sk = before.sketch.clone();
                sk.select(Some(*ix));
                if sk.reposition(*ix, *h, q).is_ok() {
                    pad.state.sketch = sk;
                    pad.result = pad.state.sketch.result();
                }
                indicator = Some(q)
            } else {
                ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
                if resp.clicked_by(PointerButton::Primary) {
                    pad.edit(|v| v.append(q));
                } else {
                    indicator = Some(q)
                }
            }
            if resp.clicked_by(PointerButton::Secondary) && !selecting {
                pad.state.sketch.select(pad.state.sketch.selected);
                pad.refresh()
            }
        }
    } else {
        pad.pointer.clear()
    }
    if resp.drag_stopped_by(PointerButton::Primary) || ui.input(|i| !i.pointer.primary_down()) {
        pad.moving = false;
        if let Some((_, _, before)) = pad.drag.take() {
            if hovered.is_none() {
                pad.state = before;
                pad.refresh()
            } else {
                pad.remember(before)
            }
        }
    }
    view.grid(&painter);
    view.plan(&painter, plan, pad.key_value());
    super::praezision::show(&painter, view, pad, hovered.is_some() && editable);
    if let Some(q) = pad
        .sheet
        .as_ref()
        .filter(|s| s.draw)
        .and_then(|s| s.target().ok())
    {
        indicator = Some(q)
    }
    super::kontur::scene(&painter, view, pad, indicator);
    super::kontur::work(&painter, view, pad);
    painter.rect_stroke(a, 2., Stroke::new(1.0_f32, EDGE), StrokeKind::Inside);
}
