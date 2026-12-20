use super::*;
use crate::{
    app::{bold, sem, txt, AQUA, INK, NAVY, RED, SOFT, SUB, TEAL, WHITE},
    detail_ui::button,
};
use eframe::egui::*;
#[derive(Default)]
pub(crate) struct Panel {
    pub open: bool,
    view: Option<Box<View>>,
}
impl Panel {
    pub fn pending(&self) -> bool {
        self.view
            .as_ref()
            .is_some_and(|v| v.confirm || !v.note.trim().is_empty())
    }
}
struct View {
    set: Study,
    active: Role,
    row: usize,
    detail: bool,
    unresolved: bool,
    confirm: bool,
    discard: bool,
    name: String,
    date: String,
    note: String,
    info: String,
    bad: bool,
}
fn here(r: &Record) -> Option<u32> {
    if r.check == Check::Missing {
        return None;
    }
    match &r.obs.segment {
        Segment::Element { id, .. } => Some(*id),
        _ => None,
    }
}
fn map(ui: &mut Ui, r: &Record, p: &Plan, w: f32, h: f32) {
    let Some([a, b]) = r.current else { return };
    let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let pa = ui.painter_at(rect);
    pa.rect_filled(rect, 5., NAVY);
    let at = here(r);
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let dz = b[2] - a[2];
    let section = at.is_none() && dz.abs() > dx.hypot(dy) * 0.45;
    let u = if section && dy.abs() > dx.abs() { 1 } else { 0 };
    let v = if section { 2 } else { 1 };
    let scale = (((w - 82.) as f64 / (a[u] - b[u]).abs().max(0.1))
        .min((h - 58.) as f64 / (a[v] - b[v]).abs().max(0.1)))
    .min(1800.);
    let pos = |x: [f64; 3]| {
        rect.center()
            + vec2(
                ((x[u] - (a[u] + b[u]) * 0.5) * scale) as f32,
                ((x[v] - (a[v] + b[v]) * 0.5) * scale * if section { -1. } else { 1. }) as f32,
            )
    };
    let heading = if let Some(id) = at {
        let level = p.book.level(id);
        let d = p.book.plan(&p.doc, id);
        for i in d.items.iter().filter(|i| i.kind == crate::kern::Kind::Wall) {
            let start = pos([i.a.x, i.a.y, 0.]);
            let end = pos([i.b.x, i.b.y, 0.]);
            if Rect::from_two_pos(start, end).intersects(rect) {
                pa.line_segment(
                    [start, end],
                    Stroke::new(
                        (i.thick * scale).clamp(2., 11.) as f32,
                        Color32::from_rgb(63, 84, 108),
                    ),
                );
            }
        }
        format!("{}    ·    #{id}", p.book.level_name(level))
    } else if section {
        format!(
            "Messgruppe    ·    Schnitt {}–Z",
            if u == 0 { "X" } else { "Y" }
        )
    } else {
        "Messgruppe    ·    X–Y".into()
    };
    let c = if r.unresolved() {
        Color32::from_rgb(255, 195, 96)
    } else {
        AQUA
    };
    let one = pos(a);
    let two = pos(b);
    pa.line_segment([one, two], Stroke::new(2.4_f32, c));
    let dir = (two - one).normalized();
    for (pt, name, t) in [(one, "A", -1.), (two, "B", 1.)] {
        pa.circle_filled(pt, 4., c);
        pa.circle_stroke(pt, 5., Stroke::new(1f32, WHITE));
        pa.text(
            pt + dir * (t * 16.),
            Align2::CENTER_CENTER,
            name,
            sem(12.),
            WHITE,
        );
    }
    pa.text(
        rect.left_top() + vec2(9., 6.),
        Align2::LEFT_TOP,
        heading,
        sem(12.),
        WHITE,
    );
    pa.text(
        rect.right_bottom() - vec2(9., 6.),
        Align2::RIGHT_BOTTOM,
        mm(r.predicted_mm),
        sem(12.),
        c,
    );
}
fn coord(v: [f64; 3]) -> String {
    v.iter().map(|&x| n(x)).collect::<Vec<_>>().join(" / ")
}
fn describe(ui: &mut Ui, r: &Record, p: &Plan, h: f32) {
    ScrollArea::vertical()
        .id_salt(("Kontrollstrecke", &r.obs.id))
        .auto_shrink([false, false])
        .max_height(h)
        .show(ui, |ui| {
            let w = (ui.available_width() - 12.).max(60.);
            ui.set_width(w);
            ui.label(bold(&r.obs.location, 16.));
            ui.label(txt(format!(
                "{}    ·    {}",
                r.obs.source.label(),
                r.obs.evidence
            )));
            if r.current.is_some() {
                map(ui, r, p, w, (h * 0.34).clamp(120., 210.));
            }
            ui.add_space(3.);
            ui.label(
                bold(format!("{}    ·    Δ {}", r.status(), mm(r.error_mm)), 15.)
                    .color(if r.unresolved() { RED } else { TEAL }),
            );
            ui.label(txt(r.next()).color(INK).size(13.));
            ui.separator();
            let o = &r.obs;
            ui.label(txt(format!(
                "Vor Ort oder Referenz    {} ± {} mm",
                n(o.measured_mm),
                n(o.sigma_mm)
            )));
            ui.label(txt(format!(
                "Modell    {}    ·    {}",
                mm(r.predicted_mm),
                o.id
            )));
            if let Some(v) = &o.verification {
                ui.label(txt(format!("Vor-Ort-Vermerk    {v}")).color(INK));
            }
            if let Some(v) = &o.sight {
                ui.label(txt(v).color(RED));
            }
            let frame = if here(r).is_some() {
                "Projekt in m"
            } else if r.obs.segment.metric() {
                "Messgruppe in m"
            } else {
                "Bildraum vor Skalierung"
            };
            if let Some([a, b]) = r.current {
                ui.label(txt(format!(
                    "{frame}    ·    {}\nA    {}\nB    {}",
                    o.frame,
                    coord(a),
                    coord(b)
                )));
            }
            if let Segment::Element { position, .. } = o.segment {
                if r.moved {
                    ui.label(
                        txt(format!(
                            "Ursprüngliche Lage in m\nA    {}\nB    {}",
                            coord([position[0], position[1], position[4]].map(|x| x as f64 / 1e6)),
                            coord([position[2], position[3], position[4]].map(|x| x as f64 / 1e6))
                        ))
                        .color(RED),
                    );
                }
            }
            if !o.segment.metric() {
                ui.label(txt(format!(
                    "Maßstab    {}",
                    r.factor
                        .map(|v| format!("{v:.7}").replace('.', ","))
                        .unwrap_or("fehlt".into())
                )));
            }
        });
}
impl View {
    fn new(p: &Plan, group: Option<String>, role: Role) -> R<Self> {
        Ok(Self {
            set: Study::new(p, group)?,
            active: role,
            row: 0,
            detail: false,
            unresolved: false,
            confirm: false,
            discard: false,
            name: String::new(),
            date: ausgabe::calendar(),
            note: String::new(),
            info: String::new(),
            bad: false,
        })
    }
    fn error(&mut self, s: String) {
        self.info = s;
        self.bad = true;
    }
    fn update(&mut self, p: &Plan, group: Option<String>) {
        match Study::new(p, group) {
            Ok(s) => {
                self.set = s;
                self.row = 0;
                self.detail = false;
                self.unresolved = false;
                self.info.clear();
                self.bad = false;
            }
            Err(e) => self.error(e),
        }
    }
    fn active(&self) -> &RecordSet {
        &self.set.tests[index(self.active)]
    }
    fn current(&self) -> Option<&Record> {
        self.active()
            .rows
            .get(self.row)
            .filter(|r| !self.unresolved || r.unresolved())
    }
    fn head(&mut self, ui: &mut Ui, p: &Plan, narrow: bool) {
        let mut group = self.set.group.clone();
        ui.horizontal(|ui| {
            ui.label(bold("Maßkontrolle", 19.));
            ComboBox::from_id_salt("Kontrollgruppe")
                .width(if narrow { 171. } else { 239. })
                .selected_text(group.as_deref().unwrap_or("Alle Messgruppen"))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut group, None, "Alle Messgruppen");
                    for v in &self.set.groups {
                        ui.selectable_value(&mut group, Some(v.clone()), v);
                    }
                });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if narrow {
                    ui.selectable_value(&mut self.detail, true, "Messort");
                    ui.selectable_value(&mut self.detail, false, "Liste");
                } else if ui.button("Erneut prüfen").clicked() {
                    self.update(p, self.set.group.clone());
                }
            });
        });
        if group != self.set.group {
            self.update(p, group);
        }
        ui.separator();
        ui.columns(3, |u| {
            for (k, r) in ROLES.iter().enumerate() {
                let t = &self.set.tests[k];
                let label = match r {
                    Building => "Gebäude    ±20 mm",
                    Detail => "Detail    ±5 mm",
                    Fabrication => "Fertigung    einzeln",
                    _ => unreachable!(),
                };
                let response = u[k].selectable_label(
                    *r == self.active,
                    bold(label, 13.).color(if *r == self.active { TEAL } else { INK }),
                );
                if response.clicked() {
                    self.active = *r;
                    self.detail = false;
                    self.unresolved = false;
                    self.row = 0;
                    self.info.clear();
                    self.bad = false;
                }
                u[k].label(txt(t.count.text()).color(INK));
                u[k].label(txt(t.status()).color(if t.approved() {
                    TEAL
                } else if t.last.is_some() || t.count.not_ready + t.count.above > 0 {
                    RED
                } else {
                    SUB
                }));
            }
        });
        ui.separator();
    }
    fn list(&mut self, ui: &mut Ui) {
        let a = &self.set.tests[index(self.active)];
        ui.horizontal(|ui| {
            ui.label(bold(name(self.active), 15.));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .checkbox(&mut self.unresolved, "Nur offene Maße")
                    .changed()
                {
                    self.row = 0;
                }
            });
        });
        let info = if self.active == Fabrication {
            format!(
                "{} ohne gültigen Nachweis",
                a.count.not_ready + a.count.retired
            )
        } else {
            format!(
                "P95    {}    ·    Maximum    {}    ·    {} zur Skalierung",
                mm(a.count.p95),
                mm(a.count.largest),
                a.scales.len()
            )
        };
        ui.label(txt(info));
        let len = if self.unresolved {
            a.rows.partition_point(|r| r.unresolved())
        } else {
            a.rows.len()
        };
        if len == 0 {
            ui.label(txt(if self.unresolved {
                "Keine offenen Maße."
            } else {
                "Für diese Gruppe fehlen die Kontrollmaße."
            }));
            return;
        }
        ScrollArea::vertical()
            .id_salt(("Prüfbuch", index(self.active), self.unresolved))
            .max_height(ui.available_height())
            .auto_shrink([false, false])
            .show_rows(ui, 46., len, |ui, range| {
                for i in range {
                    let r = &a.rows[i];
                    let (rect, resp) = ui
                        .allocate_exact_size(vec2(ui.available_width() - 10., 46.), Sense::click());
                    let pa = ui.painter_at(rect);
                    if resp.hovered() || i == self.row {
                        pa.rect_filled(rect, 3., SOFT);
                    }
                    if i == self.row {
                        pa.rect_filled(Rect::from_min_size(rect.min, vec2(3., 46.)), 2., TEAL);
                    }
                    let w = rect.width() - 125.;
                    let text = pa.with_clip_rect(Rect::from_min_size(rect.min, vec2(w, 46.)));
                    text.text(
                        rect.left_top() + vec2(10., 6.),
                        Align2::LEFT_TOP,
                        &r.obs.location,
                        sem(13.),
                        INK,
                    );
                    text.text(
                        rect.left_bottom() + vec2(10., -5.),
                        Align2::LEFT_BOTTOM,
                        &r.obs.evidence,
                        FontId::proportional(12.),
                        SUB,
                    );
                    let tone = if r.unresolved() { RED } else { TEAL };
                    pa.text(
                        rect.right_top() + vec2(-7., 6.),
                        Align2::RIGHT_TOP,
                        mm(r.error_mm),
                        sem(13.),
                        tone,
                    );
                    let t = if r.status().chars().count() > 19 {
                        "Prüfen"
                    } else {
                        r.status()
                    };
                    pa.text(
                        rect.right_bottom() - vec2(7., 5.),
                        Align2::RIGHT_BOTTOM,
                        t,
                        FontId::proportional(12.),
                        SUB,
                    );
                    if resp
                        .on_hover_text(format!("{}    ·    {}", r.obs.location, r.status()))
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked()
                    {
                        self.row = i;
                        self.detail = true;
                    }
                }
            });
    }
    fn review(&mut self, ui: &mut Ui, w: f32, h: f32) {
        let q = &self.set.tests[index(self.active)];
        ui.label(bold("Maßkontrolle bestätigen", 19.));
        ui.label(txt(q.part.title()).size(14.).color(INK));
        ui.separator();
        ScrollArea::vertical().id_salt("Prüfvermerk").max_height(h+54.).auto_shrink([false,false]).show(ui,|ui|{
            ui.set_width(w-12.);
            if q.synthetic{ui.label(bold("Übungsdaten    ·    keine Prüfung eines realen Gebäudes",14.).color(RED));}
            ui.label(bold(q.count.text(),15.));
            ui.label(txt(format!("{}    ·    {} zur Skalierung    ·    P95 {}",q.count.reason(self.active),q.scales.len(),mm(q.count.p95))));
            if let Some(old)=&q.last{
                ui.label(txt(format!("Bisher    {} vom {}    ·    {}    ·    {}",old.name,old.date,old.count.text(),old.note)));
            }
            let target=if q.rows.len()==1{"ein Maß".into()}else{format!("{} Maße",q.rows.len())};
            ui.label(txt(format!("Prüfvermerk für {target} speichern. Die Geometrie bleibt unverändert. Kein Auftrag zur Fertigung.")).color(INK));
            ui.columns(2,|c|{
                c[0].label(txt("Verantwortliche Person"));
                c[0].add(TextEdit::singleline(&mut self.name).char_limit(96).desired_width(f32::INFINITY).hint_text("Name"));
                c[1].label(txt("Prüfdatum"));
                c[1].add(TextEdit::singleline(&mut self.date).char_limit(10).desired_width(f32::INFINITY).hint_text("JJJJ-MM-TT"));
            });
            ui.label(txt("Vermerk zum Prüfumfang und zu verbleibenden Abweichungen"));
            ui.add(TextEdit::singleline(&mut self.note).char_limit(240).desired_width(f32::INFINITY));
            ui.add_space(5.);
            ui.label(txt(format!("Datenstand    {}",q.fingerprint)));
            ui.separator();
            ui.label(bold("Einbezogene Maße",14.));
            for v in q.rows.iter().take(100){
                let txt=format!("{}    ·    {}    ·    {}    ·    Δ {}",v.obs.location,v.obs.evidence,v.status(),mm(v.error_mm));
                ui.label(RichText::new(txt).size(12.).color(if v.unresolved(){RED}else{INK}));
            }
            if q.rows.len()>100{ui.label(txt("Die ersten 100 Maße sind hier sichtbar. Die Liste und der Kontrollbericht enthalten alle Maße."));}
        });
    }
    fn body(&mut self, ui: &mut Ui, p: &Plan, w: f32, h: f32) {
        if self.confirm {
            self.review(ui, w, h);
            return;
        }
        let narrow = w < 846.;
        self.head(ui, p, narrow);
        let left = if narrow { w } else { (w * 0.46).max(382.) };
        ui.horizontal_top(|ui| {
            if !narrow || !self.detail {
                ui.allocate_ui_with_layout(vec2(left, h), Layout::top_down(Align::Min), |ui| {
                    ui.set_width(left);
                    ui.set_height(h);
                    self.list(ui);
                });
            }
            if !narrow || self.detail {
                let b = ui.available_width();
                ui.allocate_ui_with_layout(vec2(b, h), Layout::top_down(Align::Min), |ui| {
                    ui.set_width(b);
                    ui.set_height(h);
                    if let Some(q) = self.current() {
                        describe(ui, q, p, h)
                    } else {
                        ui.label(txt(
                            "Kontrollmaß im Feldbuch ergänzen oder die Gruppe wechseln.",
                        ));
                    }
                });
            }
        });
    }
    fn finish(&mut self, p: &Plan, msg: String, bad: bool) {
        if bad {
            self.error(msg);
            return;
        }
        self.confirm = false;
        self.note.clear();
        self.update(p, self.set.group.clone());
        self.info = msg;
    }
}
enum Next {
    Close,
    Field(Option<String>),
    Object(u32),
    Dispatch(Box<Request>),
}
impl View {
    fn foot(&mut self, ui: &mut Ui, w: f32) -> Option<Next> {
        let mut next = None;
        ui.separator();
        let a = &self.set.tests[index(self.active)];
        let msg = if !self.info.is_empty() {
            self.info.clone()
        } else if a.approved() {
            let q = a.last.as_ref().unwrap();
            format!(
                "Bestätigt    ·    {}    ·    {}    ·    {}",
                q.date, q.name, q.note
            )
        } else {
            a.count.reason(self.active)
        };
        let title = if self.discard {
            "Prüfvermerk verwerfen?".to_owned()
        } else {
            msg
        };
        ui.add_sized(
            vec2(w - 5., 21.),
            Label::new(txt(&title).color(if self.bad || self.discard { RED } else { SUB }))
                .truncate(),
        )
        .on_hover_text(title);
        if self.discard {
            ui.horizontal(|ui| {
                if ui.button("Vermerk behalten").clicked() {
                    self.discard = false;
                }
                if ui.button("Ja, verwerfen").clicked() {
                    self.discard = false;
                    self.confirm = false;
                    self.note.clear();
                    self.info.clear();
                }
            });
        } else if self.confirm {
            ui.horizontal(|ui| {
                if button(ui, 127., "Zurück", false).clicked() {
                    if self.note.trim().is_empty() {
                        self.confirm = false;
                        self.info.clear();
                    } else {
                        self.discard = true;
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if button(ui, 190., "Prüfstand bestätigen", true).clicked() {
                        match Request::new(
                            &self.set,
                            self.active,
                            &self.name,
                            &self.date,
                            &self.note,
                            None,
                        ) {
                            Ok(t) => next = Some(Next::Dispatch(Box::new(t))),
                            Err(e) => self.error(e),
                        }
                    }
                });
            });
        } else {
            let can = a.count.enough(self.active) && !a.approved();
            ui.horizontal(|ui| {
                if button(ui, 97., "Zum Plan", false).clicked() {
                    next = Some(Next::Close);
                }
                if ui.button("Bericht …").clicked() {
                    if let Some(path) = rfd::FileDialog::new()
                        .set_title("Kontrollbericht für die gewählte Kategorie")
                        .pick_folder()
                    {
                        match Request::new(&self.set, self.active, "", "", "", Some(path)) {
                            Ok(t) => next = Some(Next::Dispatch(Box::new(t))),
                            Err(e) => self.error(e),
                        }
                    }
                }
                if let Some(id) = self.current().and_then(here) {
                    if ui.button(format!("Zeigen #{id}")).clicked() {
                        next = Some(Next::Object(id));
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add_enabled_ui(can, |ui| button(ui, 135., "Stand prüfen", true))
                        .inner
                        .on_disabled_hover_text(
                            "Ziel, unabhängige Maße und Vor-Ort-Nachweise einzeln prüfen.",
                        )
                        .clicked()
                    {
                        self.confirm = true;
                        self.info.clear();
                        self.bad = false;
                    }
                    if ui.button("Feldbuch").clicked() {
                        next = Some(Next::Field(self.current().map(|r| r.obs.id.clone())));
                    }
                });
            });
        }
        next
    }
}
impl Plan {
    pub(crate) fn open_checks(&mut self, id: Option<&str>) {
        if self.proposal.is_some() || self.job.is_some() || self.survey.pending() {
            self.note("Bitte zuerst die aktuelle Bearbeitung abschließen.", false);
            return;
        }
        let o = self.book.survey.observations.iter().find(|o| {
            if let Some(id) = id {
                o.id == id
            } else {
                matches!(o.segment,Segment::Element{id,..} if Some(id)==self.sel)
            }
        });
        let role = o.map_or(
            Building,
            |o| if o.role == Scale { Building } else { o.role },
        );
        match View::new(self, None, role) {
            Err(e) => self.note(e, true),
            Ok(mut v) => {
                if let Some(s) = o {
                    v.row = v
                        .active()
                        .rows
                        .iter()
                        .position(|q| q.obs.id == s.id)
                        .unwrap_or(0);
                }
                self.inspections = Panel {
                    open: true,
                    view: Some(Box::new(v)),
                };
            }
        }
    }
    pub(crate) fn check_feedback(&mut self, msg: String, bad: bool) {
        if let Some(mut view) = self.inspections.view.take() {
            view.finish(self, msg, bad);
            self.inspections.view = Some(view);
        }
    }
    pub(crate) fn checks_ui(&mut self, c: &Context) {
        let Some(mut view) = self.inspections.view.take() else {
            self.inspections.open = false;
            return;
        };
        let mut next = None;
        let modal = crate::bereich::show(c, eframe::egui::Id::new("Bestandskontrolle"), |ui| {
            let w = crate::bereich::breite(c, 530.);
            let h = crate::bereich::hoehe(c, eframe::egui::Id::new("Bestandskontrolle"), 284., 146.);
            ui.set_width(w);
            ui.add_enabled_ui(!view.discard, |ui| view.body(ui, self, w, h));
            next = view.foot(ui, w);
        });
        if next.is_none() && modal.should_close() {
            if view.confirm {
                view.discard = !view.discard;
            } else {
                next = Some(Next::Close)
            }
        }
        match next {
            Some(Next::Object(id)) => {
                let ix = self.book.level(id);
                if (ix == self.book.index() || self.switch_floor(ix))
                    && find(&self.doc, id).is_some()
                {
                    self.select(Some(id));
                    if self.perspective {
                        self.aim_selection()
                    }
                    self.inspections = Default::default();
                    return;
                }
                view.error("Bezug fehlt. Die Strecke im Feldbuch prüfen.".into())
            }
            Some(Next::Close) => {
                self.inspections = Default::default();
                return;
            }
            Some(Next::Field(id)) => {
                self.inspections = Default::default();
                self.open_survey();
                self.survey.from_control(id);
                return;
            }
            Some(Next::Dispatch(q)) => {
                match self.checked_release(c, crate::aufnahme::dialog::ReleaseAction::Control(q)) {
                    Ok(Some(msg)) => view.finish(self, msg, false),
                    Err(e) => view.error(e),
                    Ok(None) => view.info = "Originale werden geprüft …".into(),
                }
            }
            None => {}
        }
        self.inspections.view = Some(view);
    }
}
pub(crate) fn screen(p: &mut Plan, k: usize) -> R<()> {
    if k == 52 {
        p.impact = Default::default();
        probe::trial(p)?;
    }
    if k == 55 {
        probe::request(p, Detail)?.run(p)?;
    }
    let active = match k {
        52 => Building,
        53 => Fabrication,
        _ => Detail,
    };
    let mut view = View::new(p, None, active)?;
    view.detail = k == 53 || k == 55;
    if k == 54 {
        view.confirm = true;
        view.name = "Interne Übungsprüfung".into();
        view.note = "Fensterbreite mit dem unabhängigen Beispielmaß M-03 abgeglichen.".into();
    }
    p.inspections = Panel {
        open: true,
        view: Some(Box::new(view)),
    };
    Ok(())
}
