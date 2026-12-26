//! Lokaler Entwurf einer Treppe. Der Plan bleibt bis zur Übernahme unverändert.
use super::{
    mehrlauf::{de, Clash, Layout as Flight},
    *,
};
use crate::{
    app::{bold, sem, txt, INK, NAVY, PAPER, RED, SUB, TEAL, WHITE},
    detail_ui::button,
    gebaeude::elevation,
    stufen::{propose_turn, TurnMeasures},
};
use eframe::egui::*;
use std::sync::mpsc::{Receiver, TryRecvError};

type Job = (Turn, Receiver<Result<TurnMeasures, String>>);
pub(super) struct State {
    original: Option<Turn>,
    pub current: Turn,
    adding: bool,
    remove: bool,
    task: String,
    pub(super) variants: Vec<Turn>,
    job: Option<Job>,
    error: String,
}
fn rect(x: f64, y: f64, w: f64, h: f64) -> Vec<Pt> {
    vec![
        Pt::new(x, y),
        Pt::new(x + w, y),
        Pt::new(x + w, y + h),
        Pt::new(x, y + h),
    ]
}
impl State {
    pub fn pending(&self) -> bool {
        self.job.is_some() || self.remove || self.original.as_ref() != Some(&self.current)
    }
    fn existing(t: &Turn) -> Self {
        Self {
            original: Some(t.clone()),
            current: t.clone(),
            adding: false,
            remove: false,
            task: String::new(),
            variants: Vec::new(),
            job: None,
            error: String::new(),
        }
    }
    fn new(v: &mut Volumes, d: &Doc, b: &Book, example: bool) -> Self {
        if !example {
            if let Some(t) = v.turns.first() {
                return Self::existing(t);
            }
            if let Some(plate) = v
                .bodies
                .iter()
                .filter(|p| p.kind == Kind::Slab && p.z(b) > 0.5)
                .max_by(|p, q| p.z(b).total_cmp(&q.z(b)))
            {
                let mut s = Self::existing(&Turn::new(plate));
                s.original = None;
                return s;
            }
        }
        let x = d
            .items
            .iter()
            .filter(|w| w.kind == crate::kern::Kind::Wall)
            .map(|w| w.a.x.max(w.b.x))
            .chain(v.bodies.iter().flat_map(|v| v.ring.iter().map(|q| q.x)))
            .fold(0., f64::max);
        let ring = rect(x, 1., 5.8, 6.6);
        let mut lower = Body::new(Kind::Slab, ring.clone(), b);
        lower.label = "Treppenhaus · Antritt".into();
        lower.level = Some(b.identity.part("storey", 0));
        let mut upper = Body::new(Kind::Slab, ring, b);
        upper.label = "Treppenhaus · Austritt".into();
        if b.house.as_ref().is_some_and(|h| h.levels.len() > 1) {
            upper.level = Some(b.identity.part("storey", 1));
        } else {
            upper.level = None;
            upper.z = 3.12;
        }
        let mut t = Turn::new(&upper);
        t.base = Some(lower.id.clone());
        v.bodies.extend([lower, upper]);
        let mut s = Self::existing(&t);
        s.original = None;
        s.adding = true;
        s
    }
    fn candidate(&self, v: &Volumes) -> Result<Volumes, String> {
        if self.remove {
            let mut result = v.clone();
            result.remove_turn(&self.current.id);
            Ok(result)
        } else {
            v.with_turn(&self.current)
        }
    }
    pub(super) fn generate(&mut self, req: Option<TurnMeasures>) -> Result<(), String> {
        let mut t = self.current.clone();
        let mut form = "beide".to_owned();
        if let Some(r) = req {
            form = r.form;
            t.count = r.steigungen;
            t.first = t.count / 2;
            t.going = r.auftritt_mm as f64 / 1000.;
            t.width = r.breite_mm as f64 / 1000.;
            t.head = r.freiraum_mm as f64 / 1000.;
            t.landing = r.podest_mm as f64 / 1000.;
        }
        t.check()?;
        self.variants.clear();
        for f in [Form::L, Form::U] {
            if form != "beide" && form != format!("{f:?}") {
                continue;
            }
            t.form = f;
            self.variants.push(t.clone());
            let mut mirror = t.clone();
            mirror.right = !mirror.right;
            self.variants.push(mirror);
        }
        if self.variants.is_empty() {
            return Err("Als Form L, U oder beide wählen.".into());
        }
        Ok(())
    }
    fn poll(&mut self, c: &Context) {
        let Some((before, rx)) = self.job.as_ref() else {
            return;
        };
        let answer = match rx.try_recv() {
            Ok(answer) => answer,
            Err(TryRecvError::Disconnected) => Err("Der lokale Auftrag wurde beendet.".into()),
            Err(TryRecvError::Empty) => {
                c.request_repaint_after(std::time::Duration::from_millis(250));
                return;
            }
        };
        let stale = before != &self.current;
        self.job = None;
        self.error = if stale {
            "Manuelle Änderung beibehalten. Bitte die Varianten neu anfordern.".into()
        } else {
            answer
                .and_then(|m| self.generate(Some(m)))
                .err()
                .unwrap_or_default()
        };
    }
}
fn xy(p: Pt) -> Vec2 {
    vec2(p.x as f32, p.y as f32)
}
fn stroke(w: f32, c: Color32) -> Stroke {
    Stroke::new(w, c)
}
fn ink(
    ui: &mut Ui,
    v: &Volumes,
    b: &Book,
    t: &Turn,
    f: &Flight,
    clash: Option<&Clash>,
    h: f32,
) -> Option<Pt> {
    let w = ui.available_width();
    let (r, res) = ui.allocate_exact_size(vec2(w, h * 0.57), Sense::click());
    let p = ui.painter_at(r);
    p.rect_filled(r, 6, PAPER);
    let Some(plate) = v.bodies.iter().find(|p| p.id == t.host) else {
        return None;
    };
    let mut bounds = Rect::NOTHING;
    for q in &plate.ring {
        bounds.extend_with(xy(*q).to_pos2());
    }
    for q in f.cut.ring() {
        bounds.extend_with(xy(q).to_pos2());
    }
    let k = ((r.width() - 95.) / bounds.width().max(0.1))
        .min((r.height() - 26.) / bounds.height().max(0.1));
    let o = r.center() - bounds.center().to_vec2() * k;
    let at = |q| o + xy(q) * k;
    p.add(Shape::closed_line(
        plate.ring.iter().copied().map(at).collect(),
        stroke(1.7, SUB),
    ));
    let cut = Rect::from_two_pos(at(f.cut.lo), at(f.cut.hi));
    p.rect_filled(cut, 1, Color32::from_rgb(209, 235, 239));
    p.rect_stroke(cut, 1, stroke(1.4, TEAL), StrokeKind::Middle);
    for hole in plate.cuts.iter().filter(|c| c.id != t.cut) {
        p.rect_stroke(
            Rect::from_two_pos(at(hole.lo), at(hole.hi)),
            0,
            stroke(1.5, RED),
            StrokeKind::Middle,
        );
    }
    for (i, s) in f.steps.iter().enumerate() {
        let q = Rect::from_two_pos(at(s.lo), at(s.hi));
        let hit = clash.is_some_and(|c| c.step == i);
        p.rect_filled(
            q,
            0,
            if hit {
                Color32::from_rgb(247, 188, 171)
            } else if s.land {
                Color32::from_rgb(245, 219, 179)
            } else {
                WHITE
            },
        );
        p.rect_stroke(
            q,
            0,
            stroke(0.95, if hit { RED } else { INK }),
            StrokeKind::Middle,
        );
        if s.land && q.width() > 55. {
            p.text(q.center(), Align2::CENTER_CENTER, "Podest", sem(11.), INK);
        }
    }
    let path = f.line.map(at);
    p.add(Shape::line(path.to_vec(), stroke(1.7, TEAL)));
    p.circle_filled(path[0], 3.7, TEAL);
    let dir = (path[3] - path[2]).normalized();
    p.arrow(path[3] - dir * 16., dir * 16., stroke(2., TEAL));
    p.text(
        r.min + vec2(11., 9.),
        Align2::LEFT_TOP,
        "GRUNDRISS",
        sem(11.),
        SUB,
    );
    p.text(
        r.min + vec2(11., 27.),
        Align2::LEFT_TOP,
        format!("Öffnung\n{} m²", de(f.cut.area())),
        sem(12.),
        TEAL,
    );
    p.text(
        r.right_top() + vec2(-10., 9.),
        Align2::RIGHT_TOP,
        format!(
            "{} × {} m",
            de(f.cut.hi.x - f.cut.lo.x),
            de(f.cut.hi.y - f.cut.lo.y)
        ),
        sem(11.5),
        SUB,
    );
    if let Some(c) = clash {
        p.circle_filled(at(c.p), 8., RED);
        p.text(at(c.p), Align2::CENTER_CENTER, "!", sem(12.), WHITE);
    }
    let next = res
        .interact_pointer_pos()
        .filter(|_| res.clicked())
        .map(|pt| {
            let p = (pt - o) / k;
            Pt::new(
                (p.x as f64 * 20.).round() / 20.,
                (p.y as f64 * 20.).round() / 20.,
            )
        });
    let (r, _) = ui.allocate_exact_size(vec2(w, h * 0.43 - 6.), Sense::hover());
    let p = ui.painter_at(r);
    p.rect_filled(r, 6, PAPER);
    p.text(
        r.min + vec2(11., 8.),
        Align2::LEFT_TOP,
        "ABWICKLUNG  ·  BEWEGUNGSRAUM",
        sem(11.),
        SUB,
    );
    let (a, c) = t.lengths();
    let len = a + c + t.landing;
    let k = ((r.width() - 115.) / len as f32)
        .min((r.height() - 42.) / (f.high - f.low + t.head + 0.25) as f32);
    let at = |x: f64, z: f64| {
        pos2(
            r.center().x + (x - 0.5 * len) as f32 * k,
            r.bottom() - 14. - (z - f.low) as f32 * k,
        )
    };
    let mut cur = 0.;
    let mut edges = Vec::new();
    for (i, s) in f.steps.iter().enumerate() {
        let x = cur + if s.land { t.landing } else { t.going };
        let head = Rect::from_two_pos(at(cur, s.z), at(x, s.z + t.head));
        let conflict = clash.is_some_and(|q| q.step == i);
        let fill = if conflict {
            Color32::from_rgb(247, 193, 179)
        } else {
            Color32::from_rgb(215, 237, 239)
        };
        p.rect_filled(head, 0, fill);
        p.line_segment(
            [head.left_top(), head.right_top()],
            stroke(1.2, if conflict { RED } else { TEAL }),
        );
        let step = Rect::from_two_pos(
            at(cur, s.z),
            at(x, s.z - if s.land { 0.16 } else { f.height + 0.035 }),
        );
        p.rect_filled(
            step,
            0,
            if s.land {
                Color32::from_rgb(203, 148, 85)
            } else {
                INK
            },
        );
        edges.push(at(cur, s.z + t.guard.height));
        if s.land {
            edges.push(at(x, s.z + t.guard.height));
        }
        cur = x;
    }
    if t.guard.enabled {
        edges.push(at(len, f.high + t.guard.height));
        p.add(Shape::line(edges, stroke(1.8, SUB)));
    }
    p.rect_filled(
        Rect::from_two_pos(at(len, f.high), at(len + 0.7, f.high - plate.depth)),
        0,
        SUB,
    );
    p.line_segment([at(-0.75, f.low), at(0., f.low)], stroke(2., INK));
    p.text(
        at(-0.75, f.low) - vec2(5., 8.),
        Align2::RIGHT_CENTER,
        elevation(f.low),
        sem(11.),
        SUB,
    );
    p.text(
        at(len, f.high) + vec2(7., -8.),
        Align2::LEFT_BOTTOM,
        elevation(f.high),
        sem(11.),
        SUB,
    );
    if let Some(c) = clash {
        let x = c.step as f64 * t.going
            + if c.step >= t.first {
                t.landing - t.going
            } else {
                0.
            };
        let point = at(x + t.going * 0.5, c.z);
        p.circle_filled(point, 7., RED);
        p.text(point, Align2::CENTER_CENTER, "!", sem(11.), WHITE);
    }
    let _ = b;
    next
}
fn number(ui: &mut Ui, label: &str, n: &mut f64, lo: f64, hi: f64) {
    ui.horizontal(|ui| {
        ui.label(txt(label));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            super::dialog::value(ui, n, lo, hi, " m")
        });
    });
}
fn options(ui: &mut Ui, s: &mut State, v: &Volumes, b: &Book) {
    let t = &mut s.current;
    ui.horizontal(|ui| {
        ui.selectable_value(&mut t.form, Form::L, "L-Treppe");
        ui.selectable_value(&mut t.form, Form::U, "U-Treppe");
        ui.separator();
        ui.selectable_value(&mut t.right, true, "Rechts");
        ui.selectable_value(&mut t.right, false, "Links");
    });
    let current = v
        .bodies
        .iter()
        .find(|p| p.id == t.host)
        .map(|p| p.label.clone())
        .unwrap_or_default();
    ComboBox::from_id_salt("mehrlauf_ziel")
        .width(ui.available_width() - 8.)
        .selected_text(format!("Bis   ·   {current}"))
        .show_ui(ui, |ui| {
            for p in v.bodies.iter().filter(|v| v.kind == Kind::Slab) {
                ui.selectable_value(
                    &mut t.host,
                    p.id.clone(),
                    format!("{}   ·   {}", p.label, elevation(p.z(b))),
                );
            }
        });
    let lower = v
        .bodies
        .iter()
        .find(|p| Some(&p.id) == t.base.as_ref())
        .map(|p| p.label.as_str())
        .unwrap_or("Freie Kote");
    ComboBox::from_id_salt("mehrlauf_start")
        .width(ui.available_width() - 8.)
        .selected_text(format!("Von   ·   {lower}"))
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut t.base, None, "Freie Kote");
            for p in v
                .bodies
                .iter()
                .filter(|v| v.kind != Kind::Roof && v.id != t.host)
            {
                ui.selectable_value(
                    &mut t.base,
                    Some(p.id.clone()),
                    format!("{}   ·   {}", p.label, elevation(p.z(b))),
                );
            }
        });
    if t.base.is_none() {
        number(ui, "Antritt ab Projekt-Null", &mut t.start_z, -500., 2000.);
    }
    ui.horizontal(|ui| {
        ui.label(txt("Steigungen"));
        if ui.add(DragValue::new(&mut t.count).range(6..=60)).changed() {
            t.first = t.count / 2;
        }
        ui.label(txt("bis Podest"));
        ui.add(DragValue::new(&mut t.first).range(3..=t.count - 3));
    });
    number(ui, "Auftritt", &mut t.going, 0.11, 0.6);
    number(ui, "Laufbreite", &mut t.width, 0.4, 3.);
    number(ui, "Podesttiefe", &mut t.landing, 0.4, 4.);
    if t.form == Form::U {
        number(ui, "Laufabstand", &mut t.gap, 0., 2.);
    }
    number(ui, "Freiraum über Stufe", &mut t.head, 0.5, 4.);
    ui.horizontal(|ui| {
        ui.checkbox(&mut t.guard.enabled, "Geländer");
        if t.guard.enabled {
            ui.label(txt("Höhe"));
            super::dialog::value(ui, &mut t.guard.height, 0.3, 2., " m");
        }
    });
    ui.separator();
    ui.horizontal(|ui| {
        ui.label(bold("Podesteintritt", 13.));
        if ui.button("90° drehen").clicked() {
            t.direction = (t.direction + 1) % 4;
        }
    });
    super::dialog::point(ui, &mut t.pivot);
    ui.label(txt("Klick im Grundriss setzt die Mitte am Podesteintritt."));
    if s.original.is_some() {
        ui.checkbox(&mut s.remove, "Treppe mit Öffnung entfernen");
    }
}
impl Plan {
    fn begin_turn(&mut self, sample: bool) {
        if self.volumes.pending() {
            self.note("Den offenen Baukörperentwurf erst abschließen.", true);
            return;
        }
        let mut e = Editor::start(&self.doc, &self.book);
        e.turn = Some(State::new(&mut e.draft, &self.doc, &self.book, sample));
        *self.volumes = e;
    }
    pub fn open_turns(&mut self) {
        self.begin_turn(false)
    }
    pub fn sample_turns(&mut self) {
        self.begin_turn(true)
    }
    pub(super) fn turns_ui(&mut self, c: &Context, mut e: Box<Editor>) {
        let mut s = e.turn.take().unwrap();
        s.poll(c);
        let w = (c.screen_rect().width() - 72.).clamp(790., 1170.);
        let h = (c.screen_rect().height() - 284.).clamp(286., 565.);
        let mut close = false;
        let mut discard = false;
        let mut apply = false;
        let before = s.current.clone();
        let response=Modal::new(Id::new("podesttreppe")).frame(Frame::new().fill(WHITE).inner_margin(17).corner_radius(14)).show(c,|ui|{
            ui.set_width(w);
            ui.horizontal(|ui|{
                ui.label(bold("Podesttreppe",21.).color(NAVY));
                ui.label(txt(if s.adding{"Vorschau mit zwei neuen freien Platten"}else{"Zwei Läufe  ·  Öffnung an der gewählten Platte"}));
                if !e.draft.turns.is_empty()&&!s.pending(){
                    ComboBox::from_id_salt("treppenwahl").selected_text(s.current.form.label()).show_ui(ui,|ui|{
                        for (i,t) in e.draft.turns.iter().enumerate(){
                            if ui.selectable_label(t.id==s.current.id,format!("T {:02} · {}",i+1,t.form.label())).clicked(){s=State::existing(t);}
                        }
                    });
                    if ui.button("+ Neu").clicked(){
                        if let Some(v)=e.draft.bodies.iter().find(|p|p.id==s.current.host){
                            s=State::existing(&Turn::new(v));s.original=None;
                        }
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center),|ui|{close=crate::bedienung::key(ui,30.,29.,"close","",false,false).clicked();});
            });
            ui.separator();
            let candidate=s.candidate(&e.draft);
            let layout=s.current.layout(&e.draft,&self.book);
            let clash=if let (Ok(v),Ok(f))=(&candidate,&layout){f.clash(&s.current,v,&self.book)}else{None};
            let issue=candidate.as_ref().map_err(Clone::clone).and_then(|v|v.validate().and_then(|_|v.validate_levels(&self.book))).err();
            ui.horizontal_top(|ui|{
                ui.allocate_ui_with_layout(vec2(w-334.,h),Layout::top_down(Align::Min),|ui|{
                    if let Ok(ref f)=layout{
                        if let Some(p)=ink(ui,&e.draft,&self.book,&s.current,f,clash.as_ref(),h){s.current.pivot=p;}
                    }else if let Err(ref err)=layout{
                        ui.label(bold(err,14.).color(RED));
                    }
                });
                ui.allocate_ui_with_layout(vec2(321.,h),Layout::top_down(Align::Min),|ui|{
                    ScrollArea::vertical().id_salt("mehrlauf_optionen").max_height(h).auto_shrink([false,false]).show(ui,|ui|{
                        ui.set_width(300.);options(ui,&mut s,&e.draft,&self.book);
                    });
                });
            });
            ui.separator();
            if let Some(error)=issue.as_ref(){ui.label(bold(error,13.).color(RED));}
            else if s.remove{ui.label(bold("Die beiden Platten bleiben erhalten. Die Öffnung wird geschlossen.",13.).color(RED));}
            else if let Ok(ref f)=layout{
                ui.label(bold(format!("Höhe {} m   ·   {} × {} m   ·   Geländer mit Pfosten {} m   ·   Freiraum {} m geprüft",de(f.high-f.low),s.current.count,de(f.height),de(f.rail_length()),de(s.current.head)),13.).color(TEAL));
            }
            ui.horizontal(|ui|{
                if ui.button("Varianten berechnen").clicked(){s.error=s.generate(None).err().unwrap_or_default();}
                ui.add_sized(vec2((ui.available_width()-150.).max(230.),29.),TextEdit::singleline(&mut s.task)
                    .hint_text("Beispiel für den lokalen Agenten · 20 Steigungen, 27 cm Auftritt, L und U"));
                if s.job.is_some(){
                    ui.spinner();if ui.button("Abbrechen").clicked(){s.job=None;}
                }else if ui.add_enabled(!s.task.trim().is_empty()&&layout.is_ok()&&!s.remove,Button::new("Agent fragen")).clicked(){
                    if self.job.is_some()||self.st.job.is_some()||self.ng.busy.is_some()||self.out.job.is_some(){s.error="Der lokale Agent ist beschäftigt.".into();}
                    else if let Ok(f)=layout {
                        s.variants.clear();s.error.clear();
                        s.job=Some((s.current.clone(),propose_turn(c,self.server.clone(),&s.current,f.high-f.low,&s.task)));
                    }
                }
            });
            if !s.variants.is_empty(){ui.horizontal_wrapped(|ui|{
                for t in &s.variants {
                    let result=e.draft.with_turn(t).and_then(|v|v.validate().and_then(|_|v.validate_levels(&self.book)));
                    let label=format!("{:?} {}  ·  {} × {} mm{}",t.form,if t.right{"rechts"}else{"links"},t.count,(t.going*1000.).round(),if result.is_err(){"  !"}else{""});
                    if ui.selectable_label(t==&s.current,label).on_hover_text(result.err().unwrap_or_else(||"Als Vorschau wählen".into())).clicked(){s.current=t.clone();}
                }
            });}
            if !s.error.is_empty(){ui.label(bold(&s.error,12.).color(RED));}
            ui.horizontal(|ui|{
                ui.label(txt("Entwurfsprüfung gegen Platten und Dach. Kein Norm- oder Tragfähigkeitsnachweis."));
                ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                    apply=ui.add_enabled_ui(s.pending()&&issue.is_none()&&s.job.is_none(),|ui|button(ui,144.,if s.remove{"Entfernen"}else{"Übernehmen"},true)).inner.clicked();
                    discard=button(ui,136.,if s.pending(){"Verwerfen"}else{"Schließen"},false).clicked();
                });
            });
        });
        if discard {
            return;
        }
        if close || response.should_close() {
            if !s.pending() {
                return;
            }
            s.error = "Bitte die Vorschau übernehmen oder verwerfen.".into();
        } else if apply {
            let result = s.candidate(&e.draft).and_then(|v| {
                let mut proposal = Editor::start(&self.doc, &self.book);
                proposal.base = e.base.clone();
                proposal.draft = v;
                proposal.apply(self)
            });
            match result {
                Ok(()) => return,
                Err(msg) => s.error = msg,
            }
        } else if s.current != before {
            s.error.clear();
        }
        e.turn = Some(s);
        self.volumes = e;
    }
}
