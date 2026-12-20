//! Parallelversatz im Grundriss. Vorschau und Übernahme teilen denselben Rechengang.
use crate::{
    app::*,
    detail_ui::button,
    kern::{self, Doc, Item, Kind, Op, Pt},
};
use eframe::egui::*;

#[derive(Clone, Debug)]
pub struct Offset {
    pub id: u32,
    pub mm: u32,
    pub copies: u32,
    pub right: bool,
    pub clear: bool,
    pub only_line: bool,
    pub wall_mm: u32,
}
impl Offset {
    fn new(it: &Item) -> Self {
        Self {
            id: it.id,
            mm: 1200,
            copies: 1,
            right: true,
            clear: false,
            only_line: it.kind == Kind::Line,
            wall_mm: (it.thick * 1000.).round().clamp(10., 2000.) as u32,
        }
    }
    fn axis(&self, it: &Item) -> (Pt, f64, f64) {
        let dir = (it.b - it.a) * (1. / it.a.dist(it.b));
        let n = Pt::new(-dir.y, dir.x) * if self.right { 1. } else { -1. };
        let air = self.mm as f64 / 1000.;
        let w = self.wall_mm as f64 / 1000.;
        if self.clear && !self.only_line {
            (n, air + (w + it.thick) * 0.5, air + w)
        } else {
            (n, air, air)
        }
    }
    fn variants(&self, it: &Item) -> Vec<Item> {
        let (n, d, step) = self.axis(it);
        (0..self.copies.min(64))
            .map(|k| {
                let shift = n * (d + k as f64 * step);
                let mut item = it.clone();
                item.id = 0;
                item.a = it.a + shift;
                item.b = it.b + shift;
                if self.only_line {
                    item.kind = Kind::Line;
                    item.thick = 0.;
                    item.sill = 0.;
                    item.height = 0.;
                } else {
                    item.thick = self.wall_mm as f64 / 1000.;
                }
                item
            })
            .collect()
    }
    fn preview(&self, p: &Plan) -> Result<Doc, String> {
        let it = find(&p.doc, self.id)
            .filter(|it| matches!(it.kind, Kind::Wall | Kind::Line))
            .ok_or("Bitte Wand oder Linie auswählen.")?;
        if self.mm == 0
            || self.copies == 0
            || self.copies > 64
            || (!self.only_line && (it.kind != Kind::Wall || self.wall_mm == 0))
        {
            return Err("Maße und Anzahl prüfen.".into());
        }
        let mut ops = Vec::new();
        let delta = it.b - it.a;
        let x = delta * (1. / it.a.dist(it.b));
        let y = Pt::new(-x.y, x.x);
        let dot = |a: Pt, b: Pt| a.x * b.x + a.y * b.y;
        for (j, copy) in self.variants(it).into_iter().enumerate() {
            if j > 0 && !self.only_line && self.axis(it).2 < copy.thick - 1e-8 {
                return Err("Die Wandkopien würden sich überlagern.".into());
            }
            for w in p.doc.items.iter().filter(|v| v.kind == copy.kind) {
                let a = w.a - copy.a;
                let b = w.b - copy.a;
                let lo = dot(a, x).min(dot(b, x));
                let hi = dot(a, x).max(dot(b, x));
                let sep = if self.only_line {
                    1e-7
                } else {
                    (copy.thick + w.thick) * 0.5 - 1e-8
                };
                if dot(a, y).abs() < sep
                    && dot(b, y).abs() < sep
                    && dot(w.b - w.a, y).abs() < 1e-7
                    && lo < it.a.dist(it.b) - 1e-7
                    && hi > 1e-7
                {
                    return Err(format!(
                        "Kopie {} überlagert {} {}. Abstand oder Seite ändern.",
                        j + 1,
                        name(w.kind),
                        w.id
                    ));
                }
            }
            if !self.only_line {
                for o in p.doc.items.iter().filter(|o| o.kind.is_opening()) {
                    let a = o.a - copy.a;
                    let b = o.b - copy.a;
                    let tol = (o.thick + copy.thick) * 0.5;
                    if dot(a, x).max(dot(b, x)) >= -tol
                        && dot(a, x).min(dot(b, x)) <= it.a.dist(it.b) + tol
                        && dot(a, y).min(dot(b, y)) < copy.thick / 2.
                        && dot(a, y).max(dot(b, y)) > -copy.thick / 2.
                    {
                        return Err(format!(
                            "Kopie {} trifft auf {} {}. Lage prüfen.",
                            j + 1,
                            name(o.kind),
                            o.id
                        ));
                    }
                }
            }
            ops.push(Op::Add { item: copy });
        }
        p.checked_plan(kern::apply(&p.doc, &ops)?)
    }
}
impl Plan {
    pub fn open_offset(&mut self) {
        if self.job.is_some() || self.proposal.is_some() {
            self.note("Zuerst den offenen Zeichenauftrag abschließen.", false);
            return;
        }
        if let Some(it) = self
            .sel
            .and_then(|id| find(&self.doc, id))
            .filter(|it| matches!(it.kind, Kind::Wall | Kind::Line))
        {
            self.offset = Some(Offset::new(it));
        } else {
            self.note("Für den Versatz eine Wand oder Linie auswählen.", false);
        }
    }
    pub fn offset_dialog(&mut self, c: &Context) {
        let Some(mut o) = self.offset.take() else {
            return;
        };
        let Some(it) = find(&self.doc, o.id) else {
            return;
        };
        let mut close = false;
        let mut result = None;
        let resp=Modal::new(Id::new("versatz")).frame(Frame::new().inner_margin(20).fill(WHITE).corner_radius(14)).show(c,|ui|{
            let width=(c.screen_rect().width()-110.).clamp(720.,1030.);
            let height=(c.screen_rect().height()-190.).clamp(365.,515.);
            ui.set_width(width);ui.label(bold(format!("Parallelversatz    /    {} {:02}",name(it.kind),o.id),20.));
            ui.label(txt("Wähle die Seite direkt in der Zeichnung. Das Original bleibt an seinem Ort."));
            ui.add_space(10.);
            ui.horizontal_top(|ui|{
                let (r,pointer)=ui.allocate_exact_size(vec2(width-287.,height),Sense::click());
                let painter=ui.painter().with_clip_rect(r);
                painter.rect_filled(r,6,PAPER);
                let mut min=it.a;let mut max=min;
                let copies=o.variants(it);
                for i in self.doc.items.iter().filter(|i|matches!(i.kind,Kind::Line|Kind::Wall)).chain(&copies){
                    for q in [i.a,i.b]{min.x=min.x.min(q.x);min.y=min.y.min(q.y);max.x=max.x.max(q.x);max.y=max.y.max(q.y);}
                }
                let k=((r.width()-84.)/(max.x-min.x).max(0.5) as f32).min((r.height()-94.)/(max.y-min.y).max(0.5) as f32);
                let at=|q:Pt|r.center()+vec2((q.x-(max.x+min.x)/2.) as f32,(q.y-(max.y+min.y)/2.) as f32)*k;
                let draw=|i:&Item,col|{painter.line_segment([at(i.a),at(i.b)],Stroke::new(if i.kind==Kind::Wall{(i.thick as f32*k).max(2.)}else{2.},col));};
                for i in self.doc.items.iter().filter(|i|matches!(i.kind,Kind::Wall|Kind::Line)){draw(i,Color32::from_rgb(180,195,207));}
                draw(it,NAVY);
                for i in self.doc.items.iter().filter(|i|i.kind.is_opening()){
                    painter.line_segment([at(i.a),at(i.b)],Stroke::new((i.thick as f32*k).max(2.),WHITE));
                    painter.line_segment([at(i.a),at(i.b)],Stroke::new(1f32,SUB));
                }
                if let Some(pos)=pointer.interact_pointer_pos().filter(|_|pointer.clicked()){
                    let u=at(it.b)-at(it.a);let v=pos-at(it.a);
                    o.right=u.x*v.y-u.y*v.x>0.;
                }
                let ok=o.preview(self).is_ok();
                let color=if ok{TEAL}else{RED};
                for copy in &copies{draw(copy,color);}
                let a=at((it.a+it.b)*0.5); let b=at((copies[0].a+copies[0].b)*0.5);
                painter.arrow(a,b-a,Stroke::new(1.6f32,color));
                painter.circle_filled(a,3.,NAVY);
                painter.text(r.left_top()+vec2(16.,15.),Align2::LEFT_TOP,"Bestand",sem(12.),NAVY);
                painter.text(r.right_top()+vec2(-16.,15.),Align2::RIGHT_TOP,format!("{} × Vorschau",o.copies),sem(12.),color);
                painter.text(r.center_bottom()-vec2(0.,13.),Align2::CENTER_BOTTOM,format!("Erste Achse   {:.0} mm",1000.*o.axis(it).1),sem(13.),color);
                ui.vertical(|ui|{
                    ui.set_width(265.);
                    ui.spacing_mut().item_spacing.y=9.;
                    ui.label(bold("Geometrie",16.));
                    if it.kind==Kind::Wall{
                        ui.horizontal(|ui|{
                            ui.selectable_value(&mut o.only_line,false,"Wand");
                            ui.selectable_value(&mut o.only_line,true,"Linie");
                        });
                    }
                    ui.horizontal(|ui|{
                        ui.label(txt("Seite"));
                        ui.selectable_value(&mut o.right,false,"Links");
                        ui.selectable_value(&mut o.right,true,"Rechts");
                    });
                    if !o.only_line{
                        ui.horizontal(|ui|{
                            ui.selectable_value(&mut o.clear,false,"Achsmaß");
                            ui.selectable_value(&mut o.clear,true,"Lichtes Maß");
                        });
                        ui.horizontal(|ui|{ui.label(txt("Wandstärke"));ui.add(DragValue::new(&mut o.wall_mm).range(1..=20000).suffix(" mm"));});
                    }
                    ui.horizontal(|ui|{ui.label(txt("Abstand"));ui.add(DragValue::new(&mut o.mm).range(1..=1000000).suffix(" mm"));});
                    ui.horizontal(|ui|{ui.label(txt("Anzahl"));ui.add(DragValue::new(&mut o.copies).range(1..=64));});
                    ui.separator();
                    ui.label(bold(format!("Gesamtlänge   {:.3} m",it.a.dist(it.b)*o.copies as f64).replace('.',","),14.).color(TEAL));
                    ui.label(txt(if o.only_line{"Alle Linien bleiben einzeln bearbeitbar."}else{"Neue Wände übernehmen die Höhe. Öffnungen und Schichtaufbauten werden nicht kopiert."}));
                    if let Err(e)=o.preview(self){ui.label(txt(e).color(RED));}
                });
            });
            ui.separator();
            ui.horizontal(|ui|{
                ui.label(txt("Links und rechts gelten in Zeichenrichtung."));
                ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                    let next=o.preview(self);
                    if ui.add_enabled_ui(next.is_ok(),|ui|button(ui,183.,"Versatz übernehmen",true)).inner.clicked(){result=next.ok();}
                    if button(ui,110.,"Verwerfen",false).clicked(){close=true;}
                });
            });
        });
        if let Some(doc) = result {
            let last = doc.items.last().map(|it| it.id);
            self.commit(doc);
            self.select(last);
            self.fit = true;
            self.note(
                format!(
                    "{} Kopien angelegt. Strg+Z nimmt die ganze Reihe zurück.",
                    o.copies
                ),
                false,
            );
        } else if !close && !resp.should_close() {
            self.offset = Some(o);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn plan() -> Plan {
        let mut p = Plan::new(&Context::default());
        p.replace(
            Doc {
                items: vec![Item {
                    id: 1,
                    a: Pt::new(1., 1.),
                    b: Pt::new(4., 5.),
                    thick: 0.36,
                    ..Default::default()
                }],
            },
            "Probe",
        );
        p
    }
    #[test]
    fn sloped_wall_and_clear_spacing() {
        let mut p = plan();
        let mut o = Offset::new(&p.doc.items[0]);
        o.clear = true;
        o.wall_mm = 120;
        o.mm = 1200;
        o.copies = 2;
        let d = o.preview(&p).unwrap();
        assert_eq!(d.items.len(), 3);
        assert!((d.items[0].a.dist(d.items[1].a) - 1.44).abs() < 1e-8);
        assert!((d.items[1].a.dist(d.items[2].a) - 1.32).abs() < 1e-8);
        assert!((d.items[1].a.x + 0.152).abs() < 1e-8);
        p.commit(d);
        p.history(false);
        assert_eq!(p.doc.items.len(), 1);
    }
    #[test]
    fn reject_overlap_and_ensure_detached_lines() {
        let p = plan();
        let mut o = Offset::new(&p.doc.items[0]);
        o.mm = 65;
        assert!(o.preview(&p).is_err());
        o.only_line = true;
        o.right = false;
        o.copies = 3;
        let d = o.preview(&p).unwrap();
        assert_eq!(d.items[3].kind, Kind::Line);
        assert!(d.items[3].a.x > 1.);
        assert_eq!(p.doc.items.len(), 1);
    }
}
