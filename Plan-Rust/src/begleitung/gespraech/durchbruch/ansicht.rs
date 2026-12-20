use super::*;

const AMBER: Color32 = Color32::from_rgb(181, 87, 11);

fn vector(p: Pt) -> Vec2 {
    vec2(p.x as f32, p.y as f32)
}

fn overlay(pen: &Painter, center: Pos2, x: Vec2, y: Vec2, ends: [Pos2; 2], width: f32) {
    pen.line_segment(ends, Stroke::new(width.max(2.), TEAL));
    let path = [
        center - x - y,
        center + x - y,
        center + x + y,
        center - x + y,
        center - x - y,
    ];
    pen.extend(Shape::dashed_line(
        &path,
        Stroke::new(1.8_f32, AMBER),
        5.,
        3.,
    ));
    pen.circle_filled(center, 3.8, WHITE);
    pen.circle_filled(center, 2.4, TEAL);
}

impl Review {
    fn show(&self, p: &mut Plan, ui: &mut Ui, it: bool) {
        let Some((q, drawing)) = &self.view else {
            ui.colored_label(AMBER, stale(it));
            return;
        };
        let [w, h] = q.size;
        let z = q.z * 1000.;
        let level = p.book.level_label(q.floor, usize::from(it), true);
        ui.horizontal_wrapped(|ui| {
            ui.label(bold(format!("{level} · W-{:02}", q.wall), 14.).color(INK));
            ui.label(format!(
                "{} #{}",
                if it { "Linea" } else { "Leitung" },
                q.link
            ));
            ui.colored_label(AMBER, if it { "Aperta" } else { "Offen" });
        });
        ui.horizontal_wrapped(|ui| {
            ui.strong(format!("{w:.0} × {h:.0} mm"));
            if let Some(mm)=self.clearance_mm() {
                let label=if it { "Architrave" } else { "Sturz" };
                ui.colored_label(TEAL,format!("{label} · {mm:.0} mm"))
                    .on_hover_text(if it { "Dal margine del foro all’architrave più vicino alla stessa quota." }
                        else { "Von der Außenkante der Reserve zum nächsten Sturz auf Höhe der Anfrage." });
            }
            ui.small(if it {
                "margini inclusi · nessun taglio"
            } else {
                "inkl. Reserve · kein Ausschnitt"
            });
        });
        let height = ((ui.available_height() - 58.) * 0.5).clamp(98., 310.);
        for section in [false, true] {
            let caption = match (it, section) {
                (false, false) => format!(
                    "Grundriss · Achse {:.0} mm ab Wandanfang",
                    q.station * 1000.
                ),
                (true, false) => {
                    format!("Pianta · asse {:.0} mm da inizio parete", q.station * 1000.)
                }
                (false, true) => format!(
                    "Schnitt · UK {:+.0} · OK {:+.0} mm ab FFB",
                    z - h / 2.,
                    z + h / 2.
                ),
                (true, true) => format!(
                    "Sezione · da {:+.0} a {:+.0} mm dal finito",
                    z - h / 2.,
                    z + h / 2.
                ),
            };
            ui.label(RichText::new(caption).size(12.).color(SUB));
            let (r, response) =
                ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
            let pen = ui.painter_at(r);
            let center = r.center();
            pen.rect_filled(r, 0., WHITE);
            let hover = response.hover_pos().filter(|_| p.live.listening());
            if !section {
                let doc = p.book.plan(&p.doc, q.wall);
                let reach=self.edge.map_or(0.,|x|x.abs() as f32 * 2.45);
                let px = r.height().min(r.width()) /
                    (1.7_f32.max((q.depth + w * 0.001) as f32 * 1.35).max(reach));
                let o = center - vector(q.center) * px;
                let local = |v: Pos2| {
                    q.center
                        + Pt::new((v.x - center.x) as f64, (v.y - center.y) as f64)
                            * (1. / px as f64)
                };
                let hit = hover.and_then(|v| crate::kern::hit(doc, local(v), 4. / px as f64));
                if let Some(v) = hover {
                    p.live.sample_reference(doc, q.floor, hit, p.sel, local(v));
                }
                crate::planbild::draw_inner(&pen, doc, Some(&p.book), o, px, None, &[], hit);
                overlay(
                    &pen,
                    center,
                    vector(q.tangent) * (w as f32 * 0.0005 * px),
                    vector(q.normal) * (q.depth as f32 * 0.5 * px),
                    q.ends.map(|v| center + vector(v - q.center) * px),
                    q.service[0] as f32 * 0.001 * px,
                );
                if let Some(edge)=self.edge {
                    // Projektion der Sturzkante über die Wand, in der
                    // Richtung der Achse auch bei gedrehten Wänden.
                    let u=vector(q.tangent)*px;
                    let v=vector(q.normal)*(q.depth as f32*0.5*px);
                    let a=center+u*(edge.signum() as f32*w as f32*0.0005);
                    let b=center+u*(edge as f32);
                    pen.line_segment([b-v,b+v],Stroke::new(1.7_f32,INK));
                    let offset=vector(q.normal)*(v.length()+6.);
                    pen.line_segment([a+offset,b+offset],Stroke::new(1.5_f32,TEAL));
                    for x in [a,b] {
                        pen.line_segment([x+v,x+offset+vector(q.normal)*3.],Stroke::new(1_f32,TEAL));
                    }
                }
            } else {
                let [x, ff, k] = drawing.2.planes[q.floor];
                let px = (r.width() / (1.6_f32.max(q.depth as f32 * 1.5)))
                    .min(r.height() / (1.05_f32.max(h as f32 * 0.0015)));
                let scale = px / k;
                let origin = center - vec2(x, ff - q.z as f32 * k) * scale;
                drawing.0.paint(
                    &pen,
                    Rect::from_min_size(origin, vec2(1000., 520.) * scale),
                    true,
                );
                overlay(
                    &pen,
                    center,
                    vec2(q.depth as f32 * 0.5 * px, 0.),
                    vec2(0., h as f32 * 0.0005 * px),
                    q.span.map(|s| center + vec2(s as f32 * px, 0.)),
                    q.service[1] as f32 * 0.001 * px,
                );
                if let Some(v) = hover {
                    let hit = drawing
                        .2
                        .targets
                        .iter()
                        .rev()
                        .find_map(|&(ix, kind, a, b)| {
                            let corner = |pt: [f32; 2]| origin + vec2(pt[0], pt[1]) * scale;
                            if let schnittbild::Pick::Item(id) = kind {
                                if Rect::from_two_pos(corner(a), corner(b)).contains(v) {
                                    return Some((ix, id));
                                }
                            }
                            None
                        });
                    p.sample_model(hit, v);
                }
            }
            pen.rect_stroke(r, 0., Stroke::new(1_f32, EDGE), StrokeKind::Inside);
            #[cfg(test)]
            ui.ctx()
                .data_mut(|d| d.insert_temp(Id::new(("Anfrage", section)), r));
        }
    }
}

impl Plan {
    pub(crate) fn review_window(&mut self, c: &Context) {
        let Some(mut review) = self.live.talk.review.take() else {
            return;
        };
        let Some(at) = self
            .book
            .network
            .requests()
            .iter()
            .position(|q| *q == review.ticket)
        else {
            return;
        };
        let it = self.live.talk.italian;
        let count = self.book.network.requests().len();
        let mut open = true;
        let mut next = None;
        let screen = c.screen_rect();
        Window::new(if it {
            "Richiesta di foro"
        } else {
            "Durchbruchsanfrage"
        })
        .id(Id::new("Durchbruchsanfrage"))
        .open(&mut open)
        .default_pos(pos2((screen.center().x - 145.).max(8.), 95.))
        .default_size(vec2(336., 400.))
        .min_size(vec2(270., 325.))
        .show(c, |ui| {
            if count > 1 {
                ui.horizontal(|ui| {
                    if ui.small_button("‹").clicked() {
                        next = Some((at + count - 1) % count);
                    }
                    ui.label(format!("{} / {count}", at + 1));
                    if ui.small_button("›").clicked() {
                        next = Some((at + 1) % count);
                    }
                });
            }
            review.refresh(self);
            review.show(self, ui, it);
        });
        if open {
            if let Some(i) = next {
                review = Review::new(&self.book.network.requests()[i]);
            }
            self.live.talk.review = Some(review);
        }
    }
}
