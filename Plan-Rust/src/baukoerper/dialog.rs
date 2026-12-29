use super::*;
use crate::{
    app::{bold, sem, txt, EDGE, NAVY, PAPER, RED, SUB, TEAL, WHITE},
    detail_ui::button,
    gebaeude::{elevation, name},
};
use eframe::egui::*;

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Tool {
    #[default]
    Edit,
    Draw,
    Hole,
    Section,
}
#[derive(Default)]
pub struct Editor {
    pub open: bool,
    pub(super) base: Option<(Doc, Book)>,
    pub(super) turn: Option<super::treppenfenster::State>,
    pub(super) draft: Volumes,
    selected: usize,
    vertex: usize,
    cut: Option<usize>,
    tool: Tool,
    path: Vec<Pt>,
    section: Option<(Pt, Pt)>,
    error: String,
    center: Option<Pt>,
    fitting: Vec2,
    moving: Option<usize>,
    zoom: f32,
    confirm: bool,
}
impl Editor {
    pub fn pending(&self) -> bool {
        self.open
            && (self.turn.as_ref().is_some_and(|x| x.pending())
                || !self.path.is_empty()
                || self
                    .base
                    .as_ref()
                    .is_some_and(|(_, b)| self.draft != b.volumes))
    }
    pub(super) fn start(d: &Doc, b: &Book) -> Self {
        Self {
            open: true,
            base: Some((d.clone(), b.clone())),
            draft: b.volumes.clone(),
            selected: b
                .volumes
                .bodies
                .iter()
                .position(|v| v.kind == Kind::Roof)
                .unwrap_or(0),
            zoom: 1.,
            ..Default::default()
        }
    }
    fn cancel(&mut self) {
        self.tool = Tool::Edit;
        self.path.clear();
        self.error.clear();
        self.confirm = false;
    }
    fn choose(&mut self, n: usize) {
        self.cancel();
        self.selected = n;
        self.vertex = 0;
        self.cut = None;
    }
    fn add(&mut self, v: Body) {
        let n = self.draft.bodies.len();
        self.draft.bodies.push(v);
        self.choose(n);
        self.center = None;
        self.zoom = 1.;
    }
    fn finish(&mut self) -> Result<(), String> {
        let mut v = self
            .draft
            .bodies
            .get(self.selected)
            .ok_or("Bitte eine Platte wählen.")?
            .clone();
        match self.tool {
            Tool::Draw => {
                v.ring = self.path.clone();
            }
            Tool::Hole => {
                if self.path.len() != 2 {
                    return Err("Zwei gegenüberliegende Ecken setzen.".into());
                }
                v.cuts.push(Cut::new(self.path[0], self.path[1]));
                self.cut = Some(v.cuts.len() - 1);
            }
            Tool::Section => {
                if self.path.len() != 2 || self.path[0].dist(self.path[1]) < 0.05 {
                    return Err("Die Schnittlinie ist zu kurz.".into());
                }
                self.section = Some((self.path[0], self.path[1]));
                self.cancel();
                return Ok(());
            }
            Tool::Edit => return Ok(()),
        }
        v.check()?;
        self.draft.bodies[self.selected] = v;
        self.vertex = 0;
        self.cancel();
        Ok(())
    }
    pub(super) fn apply(&self, p: &mut Plan) -> Result<(), String> {
        let (old, b) = self.base.as_ref().ok_or("Vorschau fehlt.")?;
        if !b.equivalent(old, &p.book, &p.doc) {
            return Err("Der Plan wurde geändert. Bitte die Vorschau neu öffnen.".into());
        }
        if self.tool != Tool::Edit {
            return Err("Das Zeichenwerkzeug zuerst abschließen oder abbrechen.".into());
        }
        self.draft.validate()?;
        self.draft.validate_levels(&p.book)?;
        let mut book = p.book.clone();
        book.volumes = self.draft.clone();
        p.try_commit_all(p.doc.clone(), book, false)?;
        p.section.cache = None;
        p.view.renderer.invalidate();
        p.bau.outline = true;
        p.fit = true;
        if self.draft.bodies.iter().any(|v| v.kind == Kind::Roof) {
            p.bau.cap = true;
        }
        Ok(())
    }
}
fn xy(p: Pt) -> Vec2 {
    vec2(p.x as f32, p.y as f32)
}
fn rect(d: &Doc, b: &Book) -> Vec<Pt> {
    b.house
        .as_ref()
        .map(|h| h.levels[h.active].plate.outline.clone())
        .or_else(|| super::wandform::rand::umriss(d, b).ok())
        .unwrap_or_else(|| {
            vec![
                Pt::new(0., 0.),
                Pt::new(8., 0.),
                Pt::new(8., 6.),
                Pt::new(0., 6.),
            ]
        })
}
fn color(k: Kind) -> Color32 {
    match k {
        Kind::Slab => TEAL,
        Kind::Basement => Color32::from_rgb(76, 99, 127),
        Kind::Roof => Color32::from_rgb(147, 88, 45),
    }
}
pub(super) fn value(ui: &mut Ui, n: &mut f64, lo: f64, hi: f64, suffix: &str) {
    ui.add(
        DragValue::new(n)
            .speed(if suffix == "°" { 0.5 } else { 0.01 })
            .range(lo..=hi)
            .max_decimals(3)
            .custom_formatter(|n, _| {
                format!("{n:.3}")
                    .trim_end_matches('0')
                    .trim_end_matches('.')
                    .replace('.', ",")
            })
            .custom_parser(|s| {
                s.trim()
                    .replace(',', ".")
                    .parse::<f64>()
                    .ok()
                    .filter(|x| x.is_finite())
            })
            .suffix(suffix),
    );
}
fn field(ui: &mut Ui, title: &str, n: &mut f64, lo: f64, hi: f64) {
    ui.horizontal(|ui| {
        ui.label(txt(title));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            value(ui, n, lo, hi, " m")
        });
    });
}
pub(super) fn point(ui: &mut Ui, q: &mut Pt) {
    ui.horizontal(|ui| {
        ui.label(txt("X"));
        value(ui, &mut q.x, -100000., 100000., " m");
        ui.label(txt("Y"));
        value(ui, &mut q.y, -100000., 100000., " m");
    });
}
fn inspect(ui: &mut Ui, s: &mut Editor, b: &Book) {
    let Some(v) = s.draft.bodies.get_mut(s.selected) else {
        ui.label(bold("Erster Baukörper", 16.));
        ui.label(txt("Oben Platte, Untergeschoss oder Dach anlegen. Die aktuelle Kontur dient als Ausgangspunkt."));
        return;
    };
    ui.add_sized(
        vec2(ui.available_width(), 27.),
        TextEdit::singleline(&mut v.label).char_limit(56),
    );
    ui.horizontal(|ui| {
        ui.label(bold(v.kind.label(), 13.).color(color(v.kind)));
        ui.label(txt(format!(
            "{} Ecken  ·  {} Öffnungen",
            v.ring.len(),
            v.cuts.len()
        )));
    });
    let old = v.z(b);
    if v.kind != Kind::Basement {
        ComboBox::from_id_salt("bauform_bezug")
            .width(ui.available_width() - 8.)
            .selected_text(format!(
                "Bezug    ·    {}",
                v.ix(b).map_or_else(|| "Projekt-Null".into(), name)
            ))
            .show_ui(ui, |ui| {
                if ui
                    .selectable_label(v.level.is_none(), "Projekt-Null")
                    .clicked()
                {
                    v.level = None;
                    v.z = old;
                }
                for ix in 0..b.house.as_ref().map_or(1, |h| h.levels.len()) {
                    let z = b.house.as_ref().map_or(0., |h| h.z(ix));
                    if ui
                        .selectable_label(
                            v.ix(b) == Some(ix),
                            format!("{}  ·  {}", b.level_name(ix), elevation(z)),
                        )
                        .clicked()
                    {
                        v.level = Some(b.identity.part("storey", ix));
                        v.z = old - z;
                    }
                }
            });
    }
    field(
        ui,
        if v.kind == Kind::Roof {
            "Traufe ab Bezug"
        } else {
            "Oberkante ab Bezug"
        },
        &mut v.z,
        -500.,
        2000.,
    );
    field(ui, "Dicke senkrecht", &mut v.depth, 0.02, 3.);
    if v.kind == Kind::Basement {
        field(ui, "Lichte Höhe", &mut v.clear, 0.3, 16.);
        field(ui, "Außenwand", &mut v.wall, 0.05, 1.5);
    }
    if v.kind == Kind::Roof {
        ui.horizontal(|ui| {
            ui.label(txt("Neigung"));
            value(ui, &mut v.pitch, 1., 80., "°");
            ui.label(txt("First"));
            value(ui, &mut v.angle, 0., 180., "°");
        });
        let mut at = 100. * v.ridge;
        ui.horizontal(|ui| {
            ui.label(txt("Firstlage ab Rand"));
            value(ui, &mut at, 5., 95., " %");
        });
        if (at - v.ridge * 100.).abs() > 1e-8 {
            v.ridge = at * 0.01;
        }
        let mut closed = v.gable.is_some();
        if ui
            .checkbox(&mut closed, "Giebel und Dachrand schließen")
            .changed()
        {
            v.gable = closed.then_some(0.36);
        }
        if let Some(t) = v.gable.as_mut() {
            field(ui, "Wanddicke", t, 0.08, 1.5);
            match v.gable(b) {
                Ok(Some(g)) => {
                    ui.label(
                        bold(
                            format!("Außen {:.2} m²   ·   {:.3} m³", g.facade, g.volume),
                            13.,
                        )
                        .color(TEAL),
                    );
                    ui.label(txt(format!(
                        "Auflager {} / {}",
                        elevation(g.low),
                        elevation(g.high)
                    )));
                }
                Ok(None) => {}
                Err(e) => {
                    ui.label(txt(e).color(RED));
                }
            }
        }
    }
    let top = v.z(b);
    ui.label(txt(if v.kind == Kind::Roof {
        format!(
            "Traufe {}   ·   First {}",
            elevation(top),
            elevation(top + v.summit())
        )
    } else {
        format!(
            "OK {}   ·   UK {}",
            elevation(top),
            elevation(top - v.depth)
        )
    }));
    ui.separator();
    if let Some(i) = s.cut.filter(|&i| i < v.cuts.len()) {
        ui.horizontal(|ui| {
            ui.label(bold(format!("Aussparung {}", i + 1), 13.));
            if ui.button("Zur Kontur").clicked() {
                s.cut = None;
            }
        });
        if s.draft.turns.iter().any(|t| t.cut == v.cuts[i].id) {
            ui.label(txt(
                "Die Öffnung folgt der Podesttreppe. Änderungen sind unter L- / U-Treppe möglich.",
            ));
        } else {
            let c = &mut v.cuts[i];
            point(ui, &mut c.lo);
            point(ui, &mut c.hi);
            if ui.button("Aussparung entfernen").clicked() {
                v.cuts.remove(i);
                s.cut = None;
            }
        }
    } else if !v.ring.is_empty() {
        s.vertex = s.vertex.min(v.ring.len() - 1);
        ui.horizontal(|ui| {
            ui.label(bold(
                format!("Ecke {} von {}", s.vertex + 1, v.ring.len()),
                13.,
            ));
            if ui.button("‹").clicked() {
                s.vertex = (s.vertex + v.ring.len() - 1) % v.ring.len();
            }
            if ui.button("›").clicked() {
                s.vertex = (s.vertex + 1) % v.ring.len();
            }
            if v.ring.len() > 3 && ui.button("Entfernen").clicked() {
                v.ring.remove(s.vertex);
                s.vertex = s.vertex.min(v.ring.len() - 1);
            }
        });
        point(ui, &mut v.ring[s.vertex]);
        if ui.button("Ecke auf Folgekante einfügen").clicked() && v.ring.len() < 128 {
            let q = (v.ring[s.vertex] + v.ring[(s.vertex + 1) % v.ring.len()]) * 0.5;
            s.vertex += 1;
            v.ring.insert(s.vertex, q);
        }
    }
    if !v.cuts.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.label(txt("Öffnungen"));
            for i in 0..v.cuts.len() {
                if ui
                    .selectable_label(s.cut == Some(i), format!("{:02}", i + 1))
                    .clicked()
                {
                    s.cut = Some(i);
                }
            }
        });
    }
    ui.separator();
    if let Err(e) = v.check() {
        ui.label(bold(e, 12.).color(RED));
    } else {
        let units = if v.kind == Kind::Roof {
            "Dachfläche geneigt"
        } else {
            "Plattenfläche"
        };
        let abzug = super::dach::abzug(b, v); // BIM-13
        let brutto = super::dach::brutto(b, v); // BIM-36
        let netto = brutto - abzug;
        ui.label(txt(format!(
            "{units}   ·   {brutto:.2} − {abzug:.2} m²"
        )
        .replace('.', ",")));
        ui.label(
            bold(
                format!(
                    "{netto:.2} m² netto    ·    {:.3} m³",
                    netto * v.depth
                )
                .replace('.', ","),
                15.,
            )
            .color(TEAL),
        );
        if v.kind == Kind::Basement {
            ui.label(txt(format!(
                "Kellerwände zusätzlich {:.3} m³",
                v.wall_volume()
            )
            .replace('.', ",")));
        }
    }
    let (copy, remove) = ui
        .horizontal_wrapped(|ui| {
            (
                ui.button("Kopieren").clicked(),
                ui.button(if s.confirm {
                    "Wirklich entfernen?"
                } else {
                    "Entfernen"
                })
                .clicked(),
            )
        })
        .inner;
    if copy {
        let mut clone = v.clone();
        clone.id = uid();
        for c in &mut clone.cuts {
            c.id = uid();
        }
        clone.label = format!("{} Kopie", clone.label.chars().take(49).collect::<String>());
        s.add(clone);
    }
    if remove {
        if s.confirm {
            s.draft.bodies.remove(s.selected);
            s.choose(s.selected.saturating_sub(1));
        } else {
            s.confirm = true;
        }
    }
}
fn shape(
    p: &Painter,
    v: &Body,
    b: &Book,
    map: impl Fn(Pt) -> Pos2 + Copy,
    active: bool,
    fill: bool,
) {
    if v.ring.len() < 3 {
        return;
    }
    let col = if active {
        color(v.kind)
    } else {
        SUB.gamma_multiply(0.65)
    };
    if fill && active && v.check().is_ok() {
        for t in v.triangles() {
            p.add(Shape::convex_polygon(
                t.map(map).to_vec(),
                col.gamma_multiply(0.14),
                Stroke::NONE,
            ));
        }
    }
    let stroke = Stroke::new(if active { 1.8f32 } else { 1. }, col);
    p.add(Shape::closed_line(
        v.ring.iter().copied().map(map).collect(),
        stroke,
    ));
    if v.kind == Kind::Basement {
        if let Ok(r) = v.inner() {
            p.add(Shape::closed_line(r.into_iter().map(map).collect(), stroke));
        }
    }
    if let Ok(Some(g)) = v.gable(b) {
        for ring in [g.outer, g.inner] {
            p.add(Shape::closed_line(
                ring.into_iter().map(map).collect(),
                Stroke::new(1.05f32, TEAL),
            ));
        }
    }
    for (a, b) in v.ridge_lines() {
        p.line_segment([map(a), map(b)], stroke);
    }
    for c in &v.cuts {
        p.add(Shape::closed_line(c.rand().into_iter().map(map).collect(), stroke));
        if c.form.is_empty() {
            p.line_segment([map(c.lo), map(c.hi)], Stroke::new(0.8f32, col));
        }
    }
}
pub(crate) fn overlay(p: &Painter, b: &Book, o: Pos2, k: f32) {
    let map = |a: Pt| o + xy(a) * k;
    for f in &b.volumes.footings.items {
        if f.base.resolve(b).is_ok_and(|d| d.level == b.index()) {
            let stroke = Stroke::new(1.05_f32, Color32::from_rgb(89, 124, 145));
            for part in f.parts() {
                p.add(Shape::closed_line(part.footprint.map(map).to_vec(), stroke));
            }
        }
    }
    for v in b.volumes.bodies.iter().filter(|v| {
        b.house.is_none()
            || v.ix(b) == Some(b.index())
            || (v.kind == Kind::Basement && b.index() == 0)
            || v.level.is_none()
                && (v.z - b.house.as_ref().map_or(0., |h| h.z(h.active))).abs() < 0.1
    }) {
        shape(
            p,
            v,
            b,
            map,
            v.kind != Kind::Basement || b.house.is_none(),
            false,
        );
    }
    for t in &b.volumes.turns {
        let level = |id: &str| {
            b.volumes
                .bodies
                .iter()
                .find(|v| v.id == id)
                .and_then(|v| v.ix(b))
                .unwrap_or(0)
        };
        if level(&t.host) != b.index() && t.base.as_deref().map_or(0, level) != b.index() {
            continue;
        }
        if let Ok(f) = t.layout(&b.volumes, b) {
            for step in &f.steps {
                let r = Rect::from_two_pos(map(step.lo), map(step.hi));
                p.rect_filled(
                    r,
                    0,
                    if step.land {
                        Color32::from_rgb(248, 232, 206)
                    } else {
                        WHITE
                    },
                );
                p.rect_stroke(r, 0, Stroke::new(1f32, NAVY), StrokeKind::Middle);
            }
            let path = f.line.map(map);
            p.add(Shape::line(path.to_vec(), Stroke::new(1.6f32, TEAL)));
            p.circle_filled(path[0], 3.5, TEAL);
            let delta = (path[3] - path[2]).normalized() * 14.;
            p.arrow(path[3] - delta, delta, Stroke::new(1.8f32, TEAL));
        }
    }
}
impl Plan {
    pub fn open_volumes(&mut self) {
        if !self.volumes.open {
            *self.volumes = Editor::start(&self.doc, &self.book);
        }
    }
    pub fn open_gable(&mut self) {
        if self.volumes.open {
            return;
        }
        self.open_volumes();
        let s = &mut self.volumes;
        let roof = s
            .draft
            .bodies
            .iter()
            .position(|v| v.gable.is_some())
            .or_else(|| s.draft.bodies.iter().position(|v| v.kind == Kind::Roof));
        if let Some(i) = roof {
            s.choose(i);
            let v = &mut s.draft.bodies[i];
            v.gable.get_or_insert(0.36);
            if let Some(h) = self.book.house.as_ref() {
                let edge = &h.roof.outline;
                if !edge.is_empty() {
                    let (mut lo, mut hi) = (edge[0], edge[0]);
                    for p in edge {
                        lo.x = lo.x.min(p.x);
                        hi.x = hi.x.max(p.x);
                        lo.y = lo.y.min(p.y);
                        hi.y = hi.y.max(p.y);
                    }
                    let (sn, cs) = v.angle.to_radians().sin_cos();
                    let mid = (lo + hi) * 0.5;
                    let arm = Pt::new(cs, sn)
                        * (0.5 * ((hi.x - lo.x) * cs.abs() + (hi.y - lo.y) * sn.abs()) + 1.);
                    s.section = Some((mid - arm, mid + arm));
                }
            }
        } else {
            s.error = "Zuerst ein Satteldach über der oberen Platte zeichnen.".into();
        }
    }
    pub fn volumes_ui(&mut self, c: &Context) {
        let mut s = std::mem::take(&mut self.volumes);
        if !s.open {
            return;
        }
        if s.turn.is_some() {
            self.turns_ui(c, s);
            return;
        }
        if s.base.is_none() {
            *s = Editor::start(&self.doc, &self.book);
        }
        let mut apply = false;
        let mut close = false;
        let mut reset = false;
        let mut turns = false;
        let w = (c.screen_rect().width() - 76.).clamp(546., 1200.);
        let h = (c.screen_rect().height() - if w < 845. { 315. } else { 246. }).clamp(245., 650.);
        let modal=Modal::new(Id::new("freier_baukoerper")).frame(Frame::new().fill(WHITE).inner_margin(17).corner_radius(14)).show(c,|ui|{
            ui.set_width(w);
            ui.horizontal_wrapped(|ui|{
                ui.label(bold("Baukörper",21.).color(NAVY));
                if w>810.{ui.label(txt(format!("{} im Entwurf",s.draft.bodies.len())));}
                turns=ui.add_enabled(!s.pending(),Button::new("L- / U-Treppe")).on_hover_text("Zuerst offene Plattenänderungen abschließen.").clicked();
                for kind in [Kind::Slab,Kind::Basement,Kind::Roof]{
                    if ui.button(format!("+ {}",kind.label())).clicked(){s.add(Body::new(kind,rect(&self.doc,&self.book),&self.book));}
                }
                if s.draft.bodies.is_empty()&&ui.button("L-Dach als Beispiel").clicked(){s.draft=Volumes::sample(&self.book);s.choose(2);s.center=None;s.section=None;s.zoom=1.;}
                ui.with_layout(Layout::right_to_left(Align::Center),|ui|{close=crate::bedienung::key(ui,30.,29.,"close","",false,false).clicked();});
            });
            ui.separator();
            ui.horizontal_wrapped(|ui|{
                ComboBox::from_id_salt("freier_baukoerper_auswahl").width(208.)
                    .selected_text(s.draft.bodies.get(s.selected).map_or("Körper wählen",|v|v.label.as_str())).show_ui(ui,|ui|{
                        let mut pick=None;
                        for (n,v) in s.draft.bodies.iter().enumerate(){if ui.selectable_label(n==s.selected,format!("{:02}   {}  ·  {}",n+1,v.label,elevation(v.z(&self.book)))).clicked(){pick=Some(n);}}
                        if let Some(n)=pick{s.choose(n);}
                    });
                ui.add_enabled_ui(!s.draft.bodies.is_empty(),|ui|{
                    for (tool,title) in [(Tool::Edit,"Ecken"),(Tool::Draw,"Neue Kontur"),(Tool::Hole,"Aussparung"),(Tool::Section,"Schnitt")]{if ui.selectable_label(s.tool==tool,title).clicked(){s.cancel();s.tool=tool;}}
                    if s.tool==Tool::Draw&&ui.add_enabled(s.path.len()>=3,Button::new("Schließen")).clicked(){if let Err(e)=s.finish(){s.error=e;}}
                    if s.tool!=Tool::Edit&&ui.button("Abbrechen").clicked(){s.cancel();}
                    if ui.button("Einpassen").clicked(){s.center=None;s.zoom=1.;}
                });
            });
            ui.horizontal_top(|ui|{
                ui.allocate_ui_with_layout(vec2(w-312.,h),Layout::top_down(Align::Min),|ui|canvas(ui,&mut s,&self.doc,&self.book,h));
                ui.allocate_ui_with_layout(vec2(300.,h),Layout::top_down(Align::Min),|ui|{
                    ScrollArea::vertical().id_salt("baukoerper_werte").max_height(h).auto_shrink([false,false]).show(ui,|ui|{
                        ui.set_width(280.);inspect(ui,&mut s,&self.book);
                    });
                });
            });
            ui.separator();
            if s.error.is_empty(){
                ui.label(txt(match s.tool {
                    Tool::Edit=>"Ecke anklicken, ziehen oder rechts genau bemaßen. Mausrad zoomt. Die Übernahme ist ein gemeinsamer Undo-Schritt.",
                    Tool::Draw=>"Ecken anklicken. Zum Abschließen auf den Startpunkt oder auf Schließen klicken.",
                    Tool::Hole=>"Zwei gegenüberliegende Ecken setzen. Der Ausschnitt gehört nur zum gewählten Körper.",
                    Tool::Section=>"Start- und Endpunkt der Schnittlinie setzen. Die Vorschau schneidet alle freien Körper."
                }));
            }else{ui.label(bold(&s.error,12.).color(RED));}
            ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                apply=ui.add_enabled_ui(s.pending()&&s.tool==Tool::Edit,|ui|button(ui,144.,"Übernehmen",true)).inner.clicked();
                if s.pending(){reset=button(ui,176.,"Entwurf verwerfen",false).clicked();}else{close|=button(ui,128.,"Schließen",false).clicked();}
            });
        });
        if turns {
            self.open_turns();
            return;
        }
        if reset {
            *s = Editor::start(&self.doc, &self.book);
        }
        if close || modal.should_close() {
            if !s.pending() {
                return;
            }
            s.error = "Bitte den Entwurf übernehmen oder ausdrücklich verwerfen.".into();
        } else if apply {
            match s.apply(self) {
                Ok(()) => return,
                Err(e) => s.error = e,
            }
        }
        self.volumes = s;
    }
}
fn canvas(ui: &mut Ui, s: &mut Editor, d: &Doc, b: &Book, h: f32) {
    let (r, response) = ui.allocate_exact_size(
        vec2(ui.available_width(), h * 0.67),
        Sense::click_and_drag(),
    );
    let p = ui.painter_at(r);
    p.rect_filled(r, 6, PAPER);
    let mut bounds = Rect::NOTHING;
    for v in &s.draft.bodies {
        for &q in &v.ring {
            bounds.extend_with(xy(q).to_pos2());
        }
    }
    for w in &d.items {
        bounds.extend_with(xy(w.a).to_pos2());
        bounds.extend_with(xy(w.b).to_pos2());
    }
    if !bounds.is_finite() {
        bounds = Rect::from_min_max(pos2(0., 0.), pos2(8., 6.));
    }
    let centre = Pt::new(bounds.center().x as f64, bounds.center().y as f64);
    if s.center.is_none() {
        s.fitting = bounds.size();
    }
    let center = *s.center.get_or_insert(centre);
    let k = ((r.width() - 82.) / s.fitting.x.max(1.)).min((r.height() - 44.) / s.fitting.y.max(1.))
        * s.zoom;
    let o = r.center() - xy(center) * k;
    let map = |p| o + xy(p) * k;
    let pt = |p: Pos2| {
        let v = (p - o) / k;
        Pt::new(
            (v.x as f64 * 20.).round() / 20.,
            (v.y as f64 * 20.).round() / 20.,
        )
    };
    if response.hovered() {
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll != 0. {
            let factor = (scroll * 0.006).exp();
            let next = (s.zoom * factor).clamp(0.12, 12.);
            let anchor = pt(response.hover_pos().unwrap_or(r.center()));
            s.center = Some(anchor + (center - anchor) * (s.zoom / next) as f64);
            s.zoom = next;
        }
    }
    if !d.items.is_empty() {
        crate::planbild::draw(&p, d, o, k, None, &[], None);
    }
    if s.section.is_none() {
        let oblique = s.draft.bodies.iter().any(|v| v.kind == Kind::Roof);
        s.section = Some((
            Pt::new(
                bounds.left() as f64 - 0.8,
                if oblique {
                    bounds.bottom() as f64 + 0.25
                } else {
                    centre.y
                },
            ),
            Pt::new(
                bounds.right() as f64 + 0.8,
                if oblique {
                    centre.y - bounds.height() as f64 * 0.13
                } else {
                    centre.y
                },
            ),
        ));
    }
    if let Some((a, z)) = s.section {
        p.line_segment([map(a), map(z)], Stroke::new(1.1f32, TEAL));
        for q in [a, z] {
            p.circle_filled(map(q), 9., TEAL);
            p.text(map(q), Align2::CENTER_CENTER, "A", sem(11.), WHITE);
        }
    }
    for (i, v) in s
        .draft
        .bodies
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != s.selected)
    {
        let _ = i;
        shape(&p, v, b, map, false, false);
    }
    if let Some(v) = s.draft.bodies.get_mut(s.selected) {
        shape(&p, v, b, map, true, true);
        if s.tool == Tool::Edit {
            for (i, &q) in v.ring.iter().enumerate() {
                p.circle(
                    map(q),
                    if i == s.vertex { 5. } else { 3.5 },
                    WHITE,
                    Stroke::new(1.8f32, color(v.kind)),
                );
            }
            if response.clicked() || response.drag_started() {
                let at = ui
                    .input(|i| i.pointer.press_origin())
                    .or(response.interact_pointer_pos())
                    .unwrap_or(r.center());
                s.moving = v.ring.iter().position(|&q| map(q).distance(at) < 10.);
                if let Some(i) = s.moving {
                    s.vertex = i;
                    s.cut = None;
                } else if let Some(i) = v
                    .cuts
                    .iter()
                    .position(|c| Rect::from_two_pos(map(c.lo), map(c.hi)).contains(at))
                {
                    s.cut = Some(i);
                }
            }
            if response.dragged() {
                if let Some(q) = response.interact_pointer_pos() {
                    if let Some(v) = s.moving.and_then(|i| v.ring.get_mut(i)) {
                        *v = pt(q);
                    } else {
                        let delta = response.drag_delta() / k;
                        s.center = Some(center - Pt::new(delta.x as f64, delta.y as f64));
                    }
                }
            }
        } else if let Some(pos) = response.hover_pos() {
            let point = pt(pos);
            let mut path = s.path.clone();
            path.push(point);
            if path.len() > 1 {
                if s.tool == Tool::Hole {
                    p.rect_stroke(
                        Rect::from_two_pos(map(path[0]), map(point)),
                        0,
                        Stroke::new(1.8f32, TEAL),
                        StrokeKind::Middle,
                    );
                } else {
                    p.add(Shape::line(
                        path.iter().copied().map(map).collect(),
                        Stroke::new(1.8f32, TEAL),
                    ));
                }
            }
            for q in path {
                p.circle_filled(map(q), 3.7, TEAL);
            }
            if response.clicked() {
                s.error.clear();
                let close =
                    s.tool == Tool::Draw && s.path.len() >= 3 && pos.distance(map(s.path[0])) < 10.;
                if !close {
                    s.path.push(point);
                }
                if close || s.tool != Tool::Draw && s.path.len() == 2 {
                    if let Err(e) = s.finish() {
                        s.error = e;
                        if !close {
                            s.path.pop();
                        }
                    }
                }
            }
        }
    }
    p.text(
        r.min + vec2(10., 7.),
        Align2::LEFT_TOP,
        "GRUNDRISS  ·  5 cm",
        sem(11.),
        SUB,
    );
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), h * 0.33 - 7.), Sense::hover());
    let p = ui.painter_at(r);
    p.rect_filled(r, 6, PAPER);
    p.text(
        r.min + vec2(10., 7.),
        Align2::LEFT_TOP,
        "SCHNITT A–A",
        sem(11.),
        SUB,
    );
    if let Some((a, z)) = s.section {
        let spans = s.draft.sections(b, a, z);
        let mut low = 0f64;
        let mut high = 0f64;
        for v in &spans {
            low = low.min(v.underside(v.z0.min(v.z1)));
            high = high.max(v.z0.max(v.z1));
        }
        let k = ((r.width() - 66.) / a.dist(z).max(0.5) as f32)
            .min((r.height() - 33.) / (high - low).max(0.5) as f32);
        let length = a.dist(z);
        let at = |x: f64, z: f64| {
            r.center()
                + vec2(
                    (x - length * 0.5) as f32 * k,
                    7. - (z - (high + low) * 0.5) as f32 * k,
                )
        };
        p.line_segment([at(0., 0.), at(a.dist(z), 0.)], Stroke::new(1f32, EDGE));
        for v in spans {
            let poly = vec![
                at(v.x0, v.z0),
                at(v.x1, v.z1),
                at(v.x1, v.underside(v.z1)),
                at(v.x0, v.underside(v.z0)),
            ];
            let c = if v.wall { SUB } else { color(v.kind) };
            p.add(Shape::convex_polygon(
                poly,
                c.gamma_multiply(0.3),
                Stroke::new(1.1f32, c),
            ));
        }
        if s.draft.bodies.is_empty() {
            p.text(
                r.center(),
                Align2::CENTER_CENTER,
                "Bauteil hinzufügen, um den Schnitt zu prüfen.",
                sem(12.),
                SUB,
            );
        }
    }
}
