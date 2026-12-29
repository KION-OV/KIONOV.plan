use super::*;
use crate::detail_ui::button;

fn symbol(v: &Row, a: Pos2, b: Pos2, w: f32) -> Vec<Vec<Pos2>> {
    let delta = b - a;
    let normal = vec2(-delta.y, delta.x) * if v.item.back_swing { -1. } else { 1. };
    if v.item.kind == Kind::Window {
        let n = normal.normalized() * (w * 0.23);
        vec![vec![a + n, b + n, b - n, a - n, a + n], vec![a, b]]
    } else {
        let arc = (0..=32)
            .map(|k| {
                let (s, c) = (std::f32::consts::FRAC_PI_2 * k as f32 / 32.).sin_cos();
                a + delta * c + normal * s
            })
            .collect();
        vec![vec![a, a + normal], arc]
    }
}
impl Report {
    pub(super) fn bounds(&self, ix: usize) -> Rect {
        let mut b = Rect::NOTHING;
        for v in self.rows.iter().filter(|v| v.ix == ix) {
            for p in [v.item.a, v.item.b] {
                b.extend_with(pos2(p.x as f32, p.y as f32));
            }
        }
        for p in self.balkone.iter().filter(|z| z.ix == ix).flat_map(|z| &z.balkon.angabe.umriss) {
            b.extend_with(pos2(p.x as f32, p.y as f32));
        }
        b
    }
    fn scene(
        &self,
        ix: usize,
        stage: Stage,
        r: Rect,
        scale: Option<f32>,
    ) -> Vec<(&Row, Pos2, Pos2, f32)> {
        let b = self.bounds(ix);
        if !b.is_finite() {
            return Vec::new();
        }
        let s = scale
            .unwrap_or_else(|| (r.width() / (b.width() + 1.)).min(r.height() / (b.height() + 1.)));
        let map = |p: Pt| r.center() + (pos2(p.x as f32, p.y as f32) - b.center()) * s;
        let hosts: BTreeMap<_, _> = self
            .rows
            .iter()
            .filter(|v| v.ix == ix && v.item.kind == Kind::Wall)
            .map(|v| ((v.item.id, v.stage == Added), v.item.thick))
            .collect();
        let mut shown: Vec<_> = self
            .shown(ix, stage)
            .map(|v| {
                let a = map(v.item.a);
                let b = if matches!(v.item.kind, Kind::Air | Kind::Light) {
                    a
                } else {
                    map(v.item.b)
                };
                let w = if v.item.kind == Kind::Wall {
                    v.item.thick as f32 * s
                } else if v.item.kind.is_opening() {
                    hosts
                        .get(&(v.host, v.stage == Added))
                        .or_else(|| hosts.get(&(v.host, false)))
                        .copied()
                        .unwrap_or(0.15) as f32
                        * s
                } else {
                    6.
                };
                (v, a, b, if scale.is_some() { w } else { w.clamp(2., 40.) })
            })
            .collect();
        shown.sort_by_key(|(v, ..)| (v.item.kind != Kind::Wall, v.cut, v.stage as u8));
        shown
    }
    pub(super) fn svg(&self, ix: usize, stage: Stage, book: &Book) -> String {
        let bounds = self.bounds(ix);
        let (scale, n) = super::schnitte::paper_scale(bounds);
        let mut s = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="420mm" height="297mm" viewBox="0 0 4200 2970"><rect width="100%" height="100%" fill="white"/><g font-family="sans-serif" fill="#112033"><text x="160" y="160" font-size="68">KIONOV.plan   /   {}   /   {}   /   1:{n}</text><text x="160" y="260" font-size="38">Wände und Öffnungen · Entwurf · gestrichelt = Eingriff in die Wand · Referenz: {}</text><text x="160" y="2820" font-size="42">{}</text></g>"##,
            book.level_xml(ix),
            stage.title(),
            crate::papier::escape(book.phases.source()),
            stage.legend()
        );
        if bounds.is_finite() {
            for (a, name) in self.axes(book).into_iter().zip(["A", "B"]) {
                let map = |q: Pt| {
                    pos2(2100., 1485.) + (pos2(q.x as f32, q.y as f32) - bounds.center()) * scale
                };
                let (u, v) = (map(a.a), map(a.b));
                let _ = write!(
                    s,
                    r##"<svg x="100" y="350" width="4000" height="2250" viewBox="100 350 4000 2250"><line x1="{}" y1="{}" x2="{}" y2="{}" stroke="#718691" stroke-width="2" stroke-dasharray="30 12"/></svg><text x="{}" y="2650" font-family="sans-serif" font-size="34">{name}-{name}  ({:.2}, {:.2}) – ({:.2}, {:.2}) m</text>"##,
                    u.x,
                    u.y,
                    v.x,
                    v.y,
                    if name == "A" { 160 } else { 2100 },
                    a.a.x,
                    a.a.y,
                    a.b.x,
                    a.b.y
                );
            }
        }
        for (v, a, b, w) in self.scene(
            ix,
            stage,
            Rect::from_min_size(Pos2::ZERO, vec2(4200., 2970.)),
            Some(scale),
        ) {
            let color = if stage == Final {
                Stock.ink()
            } else {
                v.stage.ink()
            };
            let tip = v.label();
            if a == b {
                let _ = write!(
                    s,
                    r#"<circle cx="{}" cy="{}" r="6" fill="{color}"><title>{tip}</title></circle>"#,
                    a.x, a.y
                );
            } else {
                let dash = if v.cut {
                    r#"stroke-dasharray="8 4""#
                } else {
                    r#"stroke-linecap="square""#
                };
                if v.item.kind.is_opening() && !v.cut {
                    let _ = write!(
                        s,
                        r#"<line x1="{}" y1="{}" x2="{}" y2="{}" stroke="white" stroke-width="{}"/>"#,
                        a.x,
                        a.y,
                        b.x,
                        b.y,
                        w + 1.
                    );
                    for (n, path) in symbol(v, a, b, w).into_iter().enumerate() {
                        let coords = path
                            .iter()
                            .map(|p| format!("{},{}", p.x, p.y))
                            .collect::<Vec<_>>()
                            .join(" ");
                        let weight = if n == 0 { 3.5 } else { 1.7 };
                        let _ = write!(
                            s,
                            r#"<polyline points="{coords}" fill="none" stroke="{color}" stroke-width="{weight}"><title>{tip}</title></polyline>"#
                        );
                    }
                    continue;
                }
                let w = if v.cut { w * 0.8 } else { w };
                let _ = write!(
                    s,
                    r#"<line x1="{}" y1="{}" x2="{}" y2="{}" stroke="{color}" stroke-width="{w}" {dash}><title>{tip}</title></line>"#,
                    a.x, a.y, b.x, b.y
                );
            }
        }
        for (st, z, u) in self.balkonumrisse(ix, stage) {
            let map = |q: Pt| pos2(2100., 1485.) + (pos2(q.x as f32, q.y as f32) - bounds.center()) * scale;
            let coords = u.iter().map(|p| map(*p)).map(|p| format!("{},{}", p.x, p.y)).collect::<Vec<_>>().join(" ");
            let _ = write!(
                s,
                r#"<polyline points="{coords}" fill="none" stroke="{}" stroke-width="5"><title>{}</title></polyline>"#,
                st.ink(),
                crate::papier::escape(&z.label())
            );
        }
        self.outlines(ix,stage,Rect::from_min_size(Pos2::ZERO,vec2(4200.,2970.)),Some(scale),|st,label,stair,line|{
 let coords=line.iter().map(|p|format!("{},{}",p.x,p.y)).collect::<Vec<_>>().join(" ");
 let dash=if stair{""}else{r#"stroke-dasharray="14 8""#};
 let _=write!(s,r#"<polyline points="{coords}" fill="none" stroke="{}" stroke-width="2.5" {dash}><title>{}</title></polyline>"#,st.ink(),crate::papier::escape(label));
 });
        s.push_str("</svg>");
        s
    }
    pub(super) fn paint(&self, ui: &mut Ui, e: &mut Editor, stage: Stage, h: f32) {
        let (r, response) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click());
        let p = ui.painter_at(r);
        p.rect_filled(r, 6., PAPER);
        let mut best = 12.;
        let mut hit = None;
        for (v, a, b, w) in self.scene(e.ix, stage, r.shrink(8.), None) {
            let c = if stage == Final {
                Stock.color()
            } else {
                v.stage.color()
            };
            if e.selected.as_ref() == Some(&v.key) {
                p.line_segment([a, b], Stroke::new(w + 6., TEAL));
            }
            if a == b {
                p.circle_filled(a, 5., c);
            } else if v.cut {
                p.extend(Shape::dashed_line(
                    &[a, b],
                    Stroke::new((w * 0.8).max(2.), c),
                    4.,
                    3.,
                ));
            } else {
                if v.item.kind.is_opening() {
                    p.line_segment([a, b], Stroke::new(w + 1., WHITE));
                    for line in symbol(v, a, b, w) {
                        p.add(Shape::line(line, Stroke::new(1.3_f32, c)));
                    }
                } else {
                    let u = (b - a).normalized() * (w * 0.5);
                    let n = vec2(-u.y, u.x);
                    p.add(Shape::convex_polygon(
                        vec![a - u - n, b + u - n, b + u + n, a - u + n],
                        c,
                        Stroke::NONE,
                    ));
                }
            }
            if let Some(q) = response.interact_pointer_pos() {
                let t = ((q - a).dot(b - a) / (b - a).length_sq().max(0.001)).clamp(0., 1.);
                let d = q.distance(a + (b - a) * t);
                if d <= best {
                    best = d;
                    hit = Some(v.key.clone());
                }
            }
        }
        let (mitte, feld) = (self.bounds(e.ix), r.shrink(8.));
        let s = (feld.width() / (mitte.width() + 1.)).min(feld.height() / (mitte.height() + 1.));
        for (st, _, u) in self.balkonumrisse(e.ix, stage) {
            let map = |q: Pt| feld.center() + (pos2(q.x as f32, q.y as f32) - mitte.center()) * s;
            p.add(Shape::line(u.into_iter().map(map).collect(), Stroke::new(2_f32, st.color())));
        }
        self.outlines(e.ix, stage, r.shrink(8.), None, |st, _, stair, line| {
            let stroke = Stroke::new(1.1_f32, st.color());
            if stair {
                p.add(Shape::line(line, stroke));
            } else {
                p.extend(Shape::dashed_line(&line, stroke, 5., 3.));
            }
        });
        if response.clicked() {
            e.selected = hit;
        }
        if !self.edges.is_empty() {
            return;
        }
        p.text(
            r.left_top() + vec2(12., 10.),
            Align2::LEFT_TOP,
            stage.title(),
            FontId::proportional(14.),
            INK,
        );
    }
}

impl Plan {
    pub fn phases_ui(&mut self, c: &Context) {
        let mut e = std::mem::take(&mut self.phases);
        let unset = self.book.phases.is_empty();
        let width = crate::bereich::breite(c, 676.);
        let h = crate::bereich::hoehe(c, eframe::egui::Id::new("umbau"), 350., 190.);
        let mut save = false;
        let mut export = false;
        let mut close = false;
        let mut action = None;
        let live = Baseline::read(&self.doc, &self.book);
        let report = Report::compare(if unset { &live } else { &self.book.phases }, &live);
        let modal=crate::bereich::show(c, eframe::egui::Id::new("umbau"),|ui|{
            ui.set_width(width);
            if let Some(mut s)=e.studio.take(){
                match s.show(ui,self,crate::bereich::innen(c, eframe::egui::Id::new("umbau"), vec2(676.,420.)).y){
                    0=>e.studio=Some(s),
                    1=>{e.ix=self.book.index();e.selected=None;e.stage=Some(Compare);},
                    _=>close=true
                }
                return;
            }
            ui.horizontal(|ui|{
                ui.label(crate::bereich::titel(c, "Umbau"));
                if width < 740. {
                    ui.spacing_mut().item_spacing.x = 2.;
                } else {
                    ui.separator();
                }
                ComboBox::from_id_salt("phase.level").width(if width < 740. { 64. } else { 92. }).selected_text(self.book.level_name(e.ix)).show_ui(ui,|ui|{
                    for ix in 0..report.levels{if ui.selectable_value(&mut e.ix,ix,self.book.level_name(ix)).clicked(){e.selected=None;}}
                });
                for st in [Stock,Compare,Final,Removed,Added]{
                    if ui.add_enabled(!unset||st==Stock,SelectableLabel::new(e.stage.unwrap_or(Stock)==st,bold(st.title(),14.).color(INK))).clicked(){e.stage=Some(st);e.selected=None;}
                }
                ui.with_layout(Layout::right_to_left(Align::Center),|ui|{close=button(ui,104.,"Schließen",false).clicked();});
            });
            ui.separator();
            let stage=e.stage.unwrap_or(Stock);
            ui.horizontal_wrapped(|ui|{
             if button(ui,126.,"Umbauakte",true).clicked(){e.studio=Some(Box::new(studio::Studio::new(self)))}
             if button(ui,110.,"Lastabtrag",false).clicked(){self.tragwerksumbau.open=true;close=true;} // STR-09
             for (i,t) in ["Grundriss","Schnitt A–A","Schnitt B–B"].iter().enumerate(){ui.selectable_value(&mut e.cut,i,*t);}
             ui.separator();
             ui.label(stage.legend());
            });
            let rows:Vec<_>=report.lines(e.ix,stage).collect();
            let vol:f64=rows.iter().map(|r|r.wall).sum();
            ui.horizontal(|ui|{
                ui.allocate_ui_with_layout(vec2(width-384.,h),Layout::top_down(Align::Min),|ui|if e.cut==0{report.paint(ui,&mut e,stage,h)}else{report.paint_cut(ui,stage,h,report.axes(&self.book)[e.cut-1])});
                ui.allocate_ui_with_layout(vec2(370.,h),Layout::top_down(Align::Min),|ui|{
                    if matches!(stage,Compare|Final){
              let qty=|s|report.lines(e.ix,s).map(|r|r.wall).sum::<f64>();
              ui.label(bold(if stage==Compare{format!("Abbruch {:.3} · Neu {:.3} m³",qty(Removed),qty(Added))}else{format!("Endstand {:.3} m³",qty(Stock)-qty(Removed)+qty(Added))},15.));
             }else{ui.label(bold(format!("{vol:.3} m³ Wand   ·   {} Positionen",rows.len()),16.));}
                    ui.label(txt("Wandachse abzüglich Öffnungen"));
                    ui.separator();
                    ScrollArea::vertical().id_salt(("phase.rows",stage as u8,e.ix)).max_height(h-66.).auto_shrink([false,false]).show(ui,|ui|{
                        let balkone:Vec<_>=report.balkonliste(e.ix,stage).collect();
                        if report.balkone_offen.contains(&e.ix){ui.label(txt(balkone::HINWEIS));}
                        if rows.is_empty()&&balkone.is_empty(){ui.label(txt("Für diese Phase gibt es hier keine Änderungen."));}
                        for r in rows{
                            let selected=e.selected.as_ref()==Some(&r.key);
                            let click=ui.horizontal(|ui|{
                                let click=ui.selectable_label(selected,txt(format!("{} · {}",r.stage.title(),r.label())).color(INK)).clicked();
                                ui.with_layout(Layout::right_to_left(Align::Center),|ui|{ui.label(bold(r.amount(),13.));});click
                            }).inner;
                            if click{e.selected=(!selected).then(||r.key.clone());}
                        }
                        for z in balkone{
                            ui.horizontal(|ui|{
                                ui.label(txt(format!("{} · {}",z.stage.title(),z.label())).color(INK));
                                ui.with_layout(Layout::right_to_left(Align::Center),|ui|{ui.label(bold(z.amount(),13.));});
                            });
                        }
                    });
                });
            });
            if let Some(key)=&e.selected{
                let path=report.rows.iter().filter(|r|!r.cut&&&r.key==key).map(|v|format!("{}   {} {}   ({:.2} / {:.2})",v.stage.title(),name(v.item.kind),v.item.id,v.item.a.x,v.item.a.y)).collect::<Vec<_>>().join("    →    ");
                ui.label(bold(path,13.).color(TEAL)).on_hover_text(key);
            }else if unset{
                ui.label(txt("Halte den Bestand fest. Zeichne dann den Umbau im Grundriss und öffne diese Ansicht erneut."));
            }else{
                ui.label(txt("Wände, Türen, Fenster, Balkone und Technikpunkte. Geänderte Wände und Balkone gelten als Ersatz. Wähle eine Position für ihren Verlauf."));
            }
            ui.separator();
            if !unset&&!e.confirm{action=self.phase_tools(ui,&mut e,&live);}
            if unset||e.confirm{
             ui.horizontal_wrapped(|ui|{
              ui.label("Bestandsquelle");
              ui.add(TextEdit::singleline(&mut e.source).char_limit(64).desired_width(410.).hint_text("Optional · Plan-Nr., Bescheid und Datum"));
             });
            }else{
             ui.label(txt(format!("Referenz · {}",self.book.phases.source())));
            }
            if e.confirm{
                ui.horizontal(|ui|{
                    ui.label(bold("Bisherigen Bestand durch den aktuellen Entwurf ersetzen?",14.).color(RED));
                    if button(ui,120.,"Abbrechen",false).clicked(){e.confirm=false;}
                    save=button(ui,185.,"Bestand ersetzen",true).clicked();
                });
            }else{
                ui.horizontal(|ui|{
                    if e.remove.is_none()&&button(ui,210.,if unset{"Bestand festhalten"}else{"Bestand neu festlegen"},unset).clicked(){if unset{save=true}else{e.confirm=true;}}
                    if !unset&&e.remove.is_none(){
                        export=button(ui,244.,"Alle Pläne und CSV sichern",true).clicked();
                        ui.label(txt("A3 · Grundrisse und zwei Wandschnitte"));
                    }
                });
            }
            if !e.note.is_empty(){ui.add(Label::new(txt(&e.note)).truncate()).on_hover_text(&e.note);}
        });
        if let Some(op) = action {
            match self.phase_action(&mut e, op) {
                Ok(done) => {
                    close = done;
                    self.phases.overlay = done;
                }
                Err(err) => {
                    e.note = err;
                    e.remove = None;
                }
            }
        }
        if save {
            match self.record_stock(&e.source) {
                Ok(()) => {
                    e.confirm = false;
                    e.stage = Some(Compare);
                    e.selected = None;
                    e.note = "Bestand gesichert. Mit Strg+Z im Grundriss rückgängig machen.".into();
                }
                Err(err) => e.note = err,
            }
        }
        if export {
            if let Some(p) = rfd::FileDialog::new()
                .set_title("Zielordner für die Umbaupläne")
                .pick_folder()
            {
                e.note = match ausgabe::save_folder(&p, "Umbau", report.files(&self.book)) {
                    Ok(dest) => format!("Gesichert in {}", dest.display()),
                    Err(err) => err,
                };
            }
        }
        if !close && !modal.should_close() {
            self.phases = e;
        }
    }
}
