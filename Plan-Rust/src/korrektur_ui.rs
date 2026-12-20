//! Einzelprüfung einer Rohöffnung im Gebäudemodell.
use crate::{
    app::*,
    detail_ui::button,
    kern::{Item, Kind},
    korrektur, prueflauf,
};
use eframe::egui::*;

fn elevation(ui: &mut Ui, was: &Item, now: &Item) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 195.), Sense::hover());
    let p = ui.painter();
    p.rect_filled(r, 6, PAPER);
    let visual_w = was.a.dist(was.b).max(now.a.dist(now.b)) as f32;
    let k = (105. / ((was.sill + was.height) as f32)).min(r.width() * 0.32 / visual_w);
    let line = |a, b, col| {
        p.line_segment([a, b], Stroke::new(1.2f32, col));
    };
    for (f, item, title, col) in [
        (0.25, was, "Gezeichnet", INK),
        (0.75, now, "Vorschau", TEAL),
    ] {
        let mid = r.left() + r.width() * f;
        let y = r.bottom() - 36.;
        let w = item.a.dist(item.b) as f32 * k;
        let z = y - item.sill as f32 * k;
        let h = item.height as f32 * k;
        let wall = Rect::from_min_max(
            pos2(mid - r.width() * 0.21, r.top() + 32.),
            pos2(mid + r.width() * 0.21, y),
        );
        p.rect_filled(wall, 0, if f < 0.5 { EDGE } else { SOFT });
        let hole = Rect::from_min_max(pos2(mid - w * 0.5, z - h), pos2(mid + w * 0.5, z));
        p.rect_filled(hole, 0, WHITE);
        p.rect_stroke(hole, 0, Stroke::new(1.6f32, col), StrokeKind::Inside);
        line(wall.left_bottom(), wall.right_bottom(), col);
        let desc = if item.kind == Kind::Door {
            line(hole.left_bottom(), hole.right_top(), col);
            format!("Breite   {:.0} mm", item.a.dist(item.b) * 1000.)
        } else {
            line(hole.center_top(), hole.center_bottom(), col);
            format!("Brüstung   {:.0} mm", item.sill * 1000.)
        };
        p.text(
            pos2(mid, r.top() + 15.),
            Align2::CENTER_CENTER,
            title,
            sem(13.),
            col,
        );
        p.text(
            pos2(mid, y + 17.),
            Align2::CENTER_CENTER,
            desc,
            sem(14.),
            col,
        );
    }
}
impl Plan {
    pub fn opening_dialog(&mut self, c: &Context) {
        let Some((issue, mut goal)) = self.out.fix.take() else {
            return;
        };
        let Some(item) = find(self.book.plan(&self.doc, issue.id), issue.id) else {
            return;
        };
        let door = item.kind == Kind::Door;
        let target = if door {
            self.book.meta.door_mm
        } else {
            self.book.meta.sill_mm
        };
        let mut close = false;
        let mut change = None;
        let resp=Modal::new(Id::new("oeffnung_pruefen")).show(c,|ui|{
            ui.set_width(506.);
            ui.label(bold(format!("{}    /    {}",self.book.level_name(issue.ix),issue.title),18.));
            ui.label(txt(if door{"Die Türmitte bleibt fest. Beide Laibungen verschieben sich gleich weit."}else{"Der Sturz bleibt fest. Das Fenster wird niedriger. Die Sohlbank wandert nach oben."}));
            ui.add_space(6.);
            ui.horizontal(|ui|{
                ui.label(bold(if door{"Rohbreite"}else{"Brüstung"},14.));
                ui.add(DragValue::new(&mut goal).range(1..=5000).suffix(" mm").speed(1));
                ui.label(txt(format!("Projektziel   {}",issue.target)));
                if ui.button("Ziel einsetzen").clicked(){goal=target}
            });
            ui.add_space(6.);
            let proposal=korrektur::prepare(&self.doc,&self.book,&issue,goal);
            match &proposal{
                Ok((d,b,s))=>{
                    if let Some(after)=find(b.plan(d,issue.id),issue.id){elevation(ui,item,after);}
                    ui.add_space(4.);ui.label(bold(s,13.));
                    let left=prueflauf::issues(d,b,&b.meta);
                    ui.label(txt(format!("{} Hinweise nach Übernahme. Grundriss, Mengen und Modell ändern sich gemeinsam.",left.len())));
                    if goal<target{ui.label(txt("Dieses Maß liegt weiterhin unter dem Projektziel.").color(RED));}
                }
                Err(s)=>{ui.label(txt(s).color(RED));}
            }
            ui.add_space(8.);
            ui.horizontal(|ui|{
                if button(ui,182.,"Verwerfen",false).clicked(){close=true;}
                if ui.add_enabled_ui(proposal.is_ok(),|ui|button(ui,310.,"Öffnung ändern",true)).inner.clicked(){change=proposal.ok();}
            });
        });
        if let Some((doc, book, _)) = change {
            if let Err(e) = self.try_commit_all(doc, book, true) {
                self.note(e, true);
                return;
            }
            self.out.local = None;
            self.out.last_folder.clear();
            self.note(
                format!(
                    "{} geändert. Strg+Z nimmt die Änderung zurück.",
                    issue.title
                ),
                false,
            );
        } else if !close && !resp.should_close() {
            self.out.fix = Some((issue, goal))
        }
    }
}
