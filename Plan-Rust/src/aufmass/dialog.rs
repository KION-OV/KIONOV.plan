use super::*;
use crate::{
    app::{bold, txt, INK, RED, SOFT, SUB, TEAL},
    detail_ui::button,
};
use eframe::egui::*;

#[derive(Clone, PartialEq)]
struct Form {
    location: String,
    frame: String,
    evidence: String,
    role: Role,
    source: Source,
    measured: f64,
    sigma: f64,
    points: [[f64; 3]; 2],
    metric: bool,
    link: Option<Segment>,
    onsite: String,
}
impl Default for Form {
    fn default() -> Self {
        Self {
            location: String::new(),
            frame: "Projekt".into(),
            evidence: String::new(),
            role: Building,
            source: Source::Laser,
            measured: 0.,
            sigma: 2.,
            points: [[0.; 3]; 2],
            metric: true,
            link: None,
            onsite: String::new(),
        }
    }
}
impl Form {
    fn build(&self) -> SurveyObservation {
        SurveyObservation {
            id: crate::ausgabe::uid(),
            mobile: None,
            sight: None,
            location: self.location.trim().into(),
            frame: self.frame.trim().into(),
            role: self.role,
            source: self.source,
            evidence: self.evidence.trim().into(),
            measured_mm: self.measured,
            sigma_mm: self.sigma,
            verification: (self.role == Fabrication
                && (self.metric || self.link.is_some())
                && matches!(self.source, Source::Laser | Source::Tape)
                && !self.onsite.trim().is_empty())
            .then(|| self.onsite.trim().into()),
            segment: self.link.clone().unwrap_or(Segment::Points {
                a: self.points[0],
                b: self.points[1],
                metric: self.metric,
            }),
        }
    }
}
#[derive(Default)]
pub(crate) struct Editor {
    pub open: bool,
    saved: Survey,
    draft: Survey,
    form: Form,
    pristine: Form,
    selected: Option<String>,
    note: String,
    filter: String,
    show_form: bool,
    pending_remove: Option<String>,
    results: Option<std::sync::Arc<Vec<Evaluation>>>,
    discard: bool,
    editing: Option<usize>,
    new_sample: bool,
}
fn numeric(ui: &mut Ui, v: &mut f64, digits: usize, speed: f64) {
    ui.add_sized(
        [ui.available_width().min(180.), 29.],
        DragValue::new(v)
            .speed(speed)
            .fixed_decimals(digits)
            .custom_formatter(move |v, _| format!("{v:.digits$}").replace('.', ","))
            .custom_parser(|s| {
                s.trim()
                    .replace(',', ".")
                    .parse::<f64>()
                    .ok()
                    .filter(|v| v.is_finite())
            }),
    );
}
fn read_number(n: Option<f64>) -> String {
    n.map_or("offen".into(), |x| format!("{x:.1} mm").replace('.', ","))
}
fn result(ui: &mut Ui, v: &Evaluation) {
    let color = if v.state.attention() { RED } else { TEAL };
    ui.label(bold(v.state.title(), 15.).color(color));
    ui.label(txt(format!(
        "Modell    {}      ·      Differenz    {}",
        read_number(v.predicted_mm),
        read_number(v.error_mm)
    )));
    if let Some(scale) = v.scale.filter(|s| (*s - 1.).abs() > 1e-10) {
        ui.label(txt(
            format!("Maßstab in dieser Gruppe   × {scale:.7}").replace('.', ",")
        ));
    }
}
impl Editor {
    pub(crate) fn from_control(&mut self, selected: Option<String>) {
        if let Some(q) = selected {
            if self.draft.observations.iter().any(|a| a.id == q) {
                self.selected = Some(q);
            }
        }
    }
    pub(crate) fn evidence_result(&mut self, note: String) {
        self.results = None;
        self.note = note;
    }
    pub fn pending(&self) -> bool {
        self.open && (self.saved != self.draft || self.form != self.pristine)
    }
    fn begin(&mut self, plan: &Plan) {
        self.new_sample = false;
        self.editing = None;
        self.discard = false;
        let mut f = Form::default();
        f.location = plan.book.level_name(plan.book.index());
        if let Some(i) = plan.sel.and_then(|id| find(&plan.doc, id)).filter(|i| {
            i.a.dist(i.b) > 0.00001
                && matches!(
                    i.kind,
                    crate::kern::Kind::Wall
                        | crate::kern::Kind::Window
                        | crate::kern::Kind::Door
                        | crate::kern::Kind::Line
                        | crate::kern::Kind::Dim
                )
        }) {
            f.location = format!("{} · {} #{}", f.location, crate::app::name(i.kind), i.id);
            f.link = Some(Segment::element(i, &plan.book));
        }
        self.form = f.clone();
        self.pristine = f;
        self.show_form = true;
        self.note.clear();
        self.pending_remove = None;
    }
    fn remeasure(&mut self, ix: usize, p: &Plan) -> Result<(), String> {
        let obs = self
            .draft
            .observations
            .get(ix)
            .ok_or("Das alte Maß fehlt.")?;
        if obs.mobile.is_some() || obs.image_owned() {
            return Err(
                "Das Maß stammt aus einer Aufnahme. Bitte die ursprüngliche Zuordnung prüfen."
                    .into(),
            );
        }
        let current = match &obs.segment {
            Segment::Element {
                id, key: stored, ..
            } => {
                let x=find(p.book.plan(&p.doc,*id),*id).filter(|_|key(&p.book,*id)==*stored).ok_or("Der Bauteilbezug fehlt. Die Beobachtung nicht auf ein Ersatzbauteil übertragen.")?;
                Some(Segment::element(x, &p.book))
            }
            _ => None,
        };
        self.adjust(ix);
        self.new_sample = true;
        self.form.evidence.clear();
        self.form.measured = 0.;
        self.form.link = current;
        self.form.onsite.clear();
        self.pristine = self.form.clone();
        Ok(())
    }
    fn adjust(&mut self, index: usize) {
        self.new_sample = false;
        let Some(o) = self.draft.observations.get(index) else {
            return;
        };
        let (points, metric, link) = match &o.segment {
            Segment::Points { a, b, metric } => ([*a, *b], *metric, None),
            part => ([[0.; 3]; 2], true, Some(part.clone())),
        };
        let f = Form {
            location: o.location.clone(),
            frame: o.frame.clone(),
            evidence: o.evidence.clone(),
            role: o.role,
            source: o.source,
            measured: o.measured_mm,
            sigma: o.sigma_mm,
            points,
            metric,
            link,
            onsite: String::new(),
        };
        self.form = f.clone();
        self.pristine = f;
        self.show_form = true;
        self.editing = Some(index);
        self.discard = false;
        self.note.clear();
        self.pending_remove = None;
    }
    fn stage(&mut self) -> Result<(), String> {
        let mut obs = self.form.build();
        if let Some(ix) = self.editing {
            let old = self.draft.observations.get(ix).ok_or("Messung fehlt.")?;
            if old.mobile.is_some() {
                return Err("Das Original bleibt unverändert. Die Zuordnung kann entfernt und separat neu angelegt werden.".into());
            }
            if self.new_sample {
                if normalized(&obs.evidence) == normalized(&old.evidence) {
                    return Err("Bitte für die neue Messung einen eigenen Beleg angeben.".into());
                }
                if obs.role != old.role || normalized(&obs.frame) != normalized(&old.frame) {
                    return Err(
                        "Die neue Messung muss dieselbe Rolle und Messgruppe behalten.".into(),
                    );
                }
            } else {
                obs.id = old.id.clone();
            }
            let original = std::mem::replace(&mut self.draft.observations[ix], obs);
            if let Err(e) = self.draft.validate() {
                self.draft.observations[ix] = original;
                return Err(e);
            }
            self.selected = Some(self.draft.observations[ix].id.clone());
        } else {
            let id = obs.id.clone();
            self.draft.add(obs)?;
            self.selected = Some(id);
        }
        self.discard = false;
        self.editing = None;
        self.results = None;
        self.filter.clear();
        self.form = Form::default();
        self.pristine = self.form.clone();
        self.show_form = false;
        self.note.clear();
        Ok(())
    }
    fn input(&mut self, ui: &mut Ui, p: &Plan) {
        ui.label(bold(
            if self.editing.is_some() {
                if self.new_sample {
                    "Neu messen · eigener Beleg"
                } else {
                    "Messung korrigieren"
                }
            } else {
                "Neue Messung"
            },
            16.,
        ));
        if let Some(o) = self.editing.and_then(|i| self.draft.observations.get(i)) {
            ui.label(txt(format!(
                "Bisher    {} ± {}    ·    {}",
                read_number(Some(o.measured_mm)),
                read_number(Some(o.sigma_mm)),
                o.evidence
            )));
            if o.verification.is_some() {
                ui.label(
                    bold(
                        "Bei einer Korrektur das Fertigungsmaß neu prüfen und dokumentieren.",
                        12.,
                    )
                    .color(RED),
                );
            }
        }
        let f = &mut self.form;
        ui.label(txt("Ort oder Bauteil"));
        ui.add(
            TextEdit::singleline(&mut f.location)
                .char_limit(72)
                .desired_width(f32::INFINITY)
                .hint_text("EG · Südseite"),
        );
        ui.columns(2, |u| {
            u[0].label(txt("Messgruppe"));
            u[0].add(
                TextEdit::singleline(&mut f.frame)
                    .char_limit(48)
                    .desired_width(f32::INFINITY),
            );
            u[1].label(txt("Beleg"));
            u[1].add(
                TextEdit::singleline(&mut f.evidence)
                    .char_limit(96)
                    .desired_width(f32::INFINITY)
                    .hint_text("z. B. M-01"),
            );
        });
        ui.columns(2, |u| {
            ComboBox::from_id_salt("Quelle")
                .width((u[0].available_width() - 6.).max(118.))
                .selected_text(f.source.label())
                .show_ui(&mut u[0], |ui| {
                    for s in [
                        Source::Laser,
                        Source::Tape,
                        Source::Scan,
                        Source::Photo,
                        Source::Video,
                    ] {
                        ui.selectable_value(&mut f.source, s, s.label());
                    }
                });
            ComboBox::from_id_salt("Aufgabe")
                .width((u[1].available_width() - 6.).max(114.))
                .selected_text(f.role.title())
                .show_ui(&mut u[1], |ui| {
                    for role in [Building, Detail, Fabrication, Scale] {
                        if role != Scale || f.link.is_none() {
                            if ui
                                .selectable_value(&mut f.role, role, role.title())
                                .changed()
                                && role == Scale
                            {
                                f.metric = false;
                                if f.frame == "Projekt" {
                                    f.frame = "Aufnahme 01".into();
                                }
                            }
                        }
                    }
                });
        });
        if let Some(Segment::Element { id, initial_mm, .. }) = &f.link {
            ui.label(
                bold(
                    format!(
                        "Planbezug   #{id}    ·    {}",
                        read_number(Some(*initial_mm))
                    ),
                    13.,
                )
                .color(TEAL),
            );
            if ui.link("Stattdessen zwei Punkte erfassen").clicked() {
                f.link = None;
            }
        } else {
            ui.label(txt("Strecke   ·   Start und Ende jeweils X, Y, Z"));
            let unit = if f.metric {
                "Meter"
            } else {
                "Rekonstruktionseinheiten"
            };
            ui.add_enabled(
                f.role != Scale,
                Checkbox::new(&mut f.metric, "Punkte bereits metrisch"),
            );
            ui.label(txt(unit));
            for (ix, row) in f.points.iter_mut().enumerate() {
                ui.push_id(ix, |ui| {
                    ui.columns(3, |u| {
                        for (v, ui) in row.iter_mut().zip(u) {
                            numeric(ui, v, 4, 0.01);
                        }
                    });
                });
            }
        }
        ui.columns(2, |u| {
            u[0].label(txt("Gemessen (mm)"));
            numeric(&mut u[0], &mut f.measured, 2, 1.);
            u[1].label(txt("Unsicherheit (mm)"));
            numeric(&mut u[1], &mut f.sigma, 2, 0.1);
        });
        if f.role == Fabrication
            && (f.metric || f.link.is_some())
            && matches!(f.source, Source::Tape | Source::Laser)
        {
            ui.label(txt("Separater Vor-Ort-Vermerk, falls geprüft"));
            ui.add(
                TextEdit::singleline(&mut f.onsite)
                    .hint_text("Datum und Prüfbeleg")
                    .desired_width(f32::INFINITY)
                    .char_limit(96),
            );
        }
        ui.add_space(5.);
        let obs = f.build();
        if obs.validate().is_ok() {
            let item = match &obs.segment {
                Segment::Element {
                    id, key: stored, ..
                } if key(&p.book, *id) == *stored => find(p.book.plan(&p.doc, *id), *id).map(|i| {
                    (
                        i,
                        p.book.house.as_ref().map_or(0., |h| h.z(p.book.level(*id))),
                    )
                }),
                _ => None,
            };
            let factor = Survey::fit(
                self.draft
                    .observations
                    .iter()
                    .enumerate()
                    .filter(|(ix, _)| Some(*ix) != self.editing)
                    .map(|(_, o)| o)
                    .chain(std::iter::once(&obs)),
            );
            result(ui, &Survey::assess(&obs, &factor, item));
            if let (Some((i, _)), Some(segment)) = (item, &f.link) {
                let current = Segment::element(i, &p.book);
                if segment != &current
                    && ui
                        .button("Aktuelle Bauteillage nach Neuaufmaß setzen")
                        .clicked()
                {
                    f.link = Some(current);
                    f.onsite.clear();
                }
            }
        }
        let mut stage = false;
        let mut cancel = false;
        ui.horizontal(|ui| {
            stage = ui
                .add_enabled_ui(self.editing.is_none() || self.form != self.pristine, |ui| {
                    button(ui, 147., "Vormerken", true)
                })
                .inner
                .clicked();
            cancel = ui.button("Zurück").clicked();
        });
        if stage {
            if let Err(e) = self.stage() {
                self.note = e;
            }
        } else if cancel {
            self.form = self.pristine.clone();
            self.note.clear();
            self.show_form = false;
            self.editing = None;
        }
    }
    fn list(&mut self, ui: &mut Ui, values: &[Evaluation], height: f32) {
        ui.add(
            TextEdit::singleline(&mut self.filter)
                .desired_width(f32::INFINITY)
                .hint_text("Ort oder Beleg suchen"),
        );
        let q = normalized(&self.filter);
        ScrollArea::vertical()
            .id_salt("Aufmaßorte")
            .max_height(height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let mut empty = true;
                for (o, v) in self.draft.observations.iter().zip(values) {
                    if !q.is_empty()
                        && !normalized(&format!("{} {} {}", o.location, o.evidence, o.frame))
                            .contains(&q)
                    {
                        continue;
                    }
                    empty = false;
                    let active = self.selected.as_deref() == Some(o.id.as_str()) && !self.show_form;
                    let title = if v.state.attention() {
                        format!("!   {}", o.location)
                    } else {
                        o.location.clone()
                    };
                    let label = format!(
                        "{}\n{}  ·  {}",
                        title,
                        o.evidence,
                        read_number(Some(o.measured_mm))
                    );
                    let a = ui
                        .add_sized(
                            [ui.available_width(), 54.],
                            Button::new(RichText::new(&label).size(13.).color(if active {
                                TEAL
                            } else {
                                INK
                            }))
                            .frame(false)
                            .fill(if active { SOFT } else { Color32::TRANSPARENT })
                            .wrap(),
                        )
                        .on_hover_text(label);
                    if a.clicked() {
                        if self.show_form && self.form != self.pristine {
                            self.note = "Neue Messung vormerken oder mit Zurück verwerfen.".into();
                        } else {
                            self.selected = Some(o.id.clone());
                            self.show_form = false;
                            self.note.clear();
                            self.pending_remove = None;
                        }
                    }
                }
                if empty {
                    ui.add_space(15.);
                    ui.label(txt(if q.is_empty() {
                        "Noch keine Messung. Beginne mit einem bekannten Maß."
                    } else {
                        "Kein Treffer"
                    }));
                }
            });
    }
    fn detail(&mut self, ui: &mut Ui, values: &[Evaluation], p: &Plan) {
        let Some((ix, o)) = self
            .draft
            .observations
            .iter()
            .enumerate()
            .find(|(_, o)| Some(&o.id) == self.selected.as_ref())
        else {
            ui.label(bold("Messung auswählen", 16.));
            ui.label(txt("Wähle im Grundriss oder in 3D ein Bauteil für ein verbundenes Maß. Ohne Auswahl kannst du eine Strecke frei eingeben."));
            return;
        };
        let v = &values[ix];
        let id = o.id.clone();
        ui.label(bold(&o.location, 17.));
        ui.label(txt(format!("{}    ·    {}", o.role.title(), o.frame)));
        ui.add_space(8.);
        ui.label(bold(
            format!(
                "{}    ±    {}",
                read_number(Some(o.measured_mm)),
                read_number(Some(o.sigma_mm))
            ),
            18.,
        ));
        ui.label(txt(format!("{}    ·    {}", o.source.label(), o.evidence)));
        if let Some(note) = &o.sight {
            ui.label(
                txt(format!(
                    "{note} · Endpunkte in der Bildfolge prüfen und vor Ort nachmessen."
                ))
                .color(RED),
            );
        }
        ui.separator();
        result(ui, v);
        if let Some(t) = o.role.limit() {
            ui.label(txt(format!("Entwicklungsziel   ±{t} mm")));
        }
        if let Some(value) = &o.verification {
            ui.label(txt(format!("Prüfvermerk    {value}")));
        }
        match &o.segment {
            Segment::Points { a, b, .. } => {
                let coords = |p: &[f64; 3]| {
                    format!("{:.3} / {:.3} / {:.3}", p[0], p[1], p[2]).replace('.', ",")
                };
                ui.label(txt(format!("A    {}\nB    {}", coords(a), coords(b))));
                if o.role == Scale {
                    ui.label(txt("Nur für diese Messgruppe. Diese Strecke zählt nicht als unabhängige Kontrolle."));
                }
            }
            Segment::Element { id, initial_mm, .. } => {
                ui.label(txt(format!(
                    "Bauteil #{id}    ·    Beim Erfassen {}",
                    read_number(Some(*initial_mm))
                )));
                if let Some(path) = p
                    .book
                    .object_path(&p.doc, *id)
                    .filter(|_| v.state != Check::Missing)
                {
                    ui.label(txt(path));
                }
            }
        }
        ui.label(RichText::new(format!("ID   {}", id)).color(SUB).size(11.));
        ui.add_space(12.);
        if o.image_owned() {
            ui.label(txt("Strecke aus der Bildfolge. Punktzuordnung, Beleg und Rolle unter Raumtiefe → Ausgleich & Maße bearbeiten."));
            return;
        }
        let mut again = false;
        let edit = if let Some(k) = &o.mobile {
            ui.label(txt(k.label(&p.book.media)));
            ui.label(txt(
                "Zum Ändern die Zuordnung entfernen und das korrigierte Original neu zuordnen.",
            ));
            false
        } else {
            let mut edit = false;
            ui.horizontal_wrapped(|ui|{
                edit=ui.button("Messung korrigieren …").clicked();
                again=ui.button("Neu messen …").on_hover_text("Kontrolle durch eine neue Messung mit eigener Nummer und eigenem Beleg ersetzen.").clicked();
            });
            edit
        };
        if self.pending_remove.as_ref() == Some(&id) {
            ui.label(txt(
                "Dieses Maß entfernen und die Messgruppe neu auswerten?",
            ));
            if ui.button("Entfernen vormerken").clicked() {
                self.draft.observations.remove(ix);
                self.results = None;
                self.selected = self.draft.observations.first().map(|o| o.id.clone());
                self.pending_remove = None;
            }
        } else if ui.button("Messung entfernen …").clicked() {
            self.pending_remove = Some(id);
            ui.scroll_to_cursor(Some(Align::BOTTOM));
        }
        if again {
            if let Err(msg) = self.remeasure(ix, p) {
                self.note = msg
            }
        } else if edit {
            self.adjust(ix);
        }
    }
}
impl Plan {
    pub(crate) fn open_survey(&mut self) {
        if self.proposal.is_some() || self.job.is_some() {
            self.note("Den laufenden Entwurf zuerst prüfen.", false);
            return;
        }
        let s = &self.book.survey;
        let mut e = Editor {
            open: true,
            saved: s.clone(),
            draft: s.clone(),
            selected: s
                .observations
                .iter()
                .find(|o| matches!(o.segment,Segment::Element{id,..} if Some(id)==self.sel))
                .or_else(|| s.observations.first())
                .map(|o| o.id.clone()),
            ..Default::default()
        };
        if s.is_empty() {
            e.begin(self);
        }
        self.survey = e;
    }
    pub(super) fn commit_survey(&mut self, e: &Editor) -> Result<(), String> {
        if self.book.survey != e.saved || self.proposal.is_some() || self.job.is_some() {
            return Err("Der Aufmaßstand hat sich geändert. Bitte erneut öffnen.".into());
        }
        e.draft.validate()?;
        let mut next = self.book.clone();
        next.survey = e.draft.clone();
        next.images.check_measures(&next.survey)?;
        self.try_commit_all(self.doc.clone(), next, false)
    }
    pub(crate) fn survey_ui(&mut self, c: &Context) {
        let mut e = std::mem::take(&mut self.survey);
        let mut media = false;
        let mut camera = false;
        let mut scans = false;
        let mut images = false;
        let mut bridges = false;
        let mut evidence = false;
        let mut checks = false;
        let mut close = false;
        let mut save = false;
        let values = e
            .results
            .get_or_insert_with(|| std::sync::Arc::new(e.draft.for_plan(self)))
            .clone();
        let modal =
            crate::bereich::show(c, eframe::egui::Id::new("Messbuch"), |ui| {
                let w = crate::bereich::breite(c, 530.);
                let rest = if w < 900. { 320. } else { 288. };
                let height =
                    crate::bereich::hoehe(c, eframe::egui::Id::new("Messbuch"), rest, 210.);
                ui.set_width(w);
                let pending = e.pending();
                let mut sources = |ui: &mut Ui| {
                    if ui
                        .add_enabled(!pending, Button::new("Aufnahmen …"))
                        .on_disabled_hover_text("Zuerst Änderungen übernehmen oder verwerfen.")
                        .clicked()
                    {
                        media = true;
                    }
                    if ui
                        .add_enabled(!pending, Button::new("Kameraprofil"))
                        .on_disabled_hover_text("Zuerst Änderungen übernehmen oder verwerfen.")
                        .clicked()
                    {
                        camera = true;
                    }
                    if ui
                        .add_enabled(!pending, Button::new("Laserscans"))
                        .on_disabled_hover_text("Zuerst Änderungen übernehmen oder verwerfen.")
                        .clicked()
                    {
                        scans = true;
                    }
                    if ui
                        .add_enabled(!pending, Button::new("Bildfolge"))
                        .on_disabled_hover_text("Zuerst Änderungen übernehmen oder verwerfen.")
                        .clicked()
                    {
                        images = true;
                    }
                    if ui
                        .add_enabled(!pending, Button::new("Übergänge"))
                        .on_disabled_hover_text("Zuerst Änderungen übernehmen oder verwerfen.")
                        .clicked()
                    {
                        bridges = true;
                    }
                };
                ui.horizontal(|ui| {
                    ui.label(crate::bereich::titel(c, "Aufmaß"));
                    if w >= 900. {
                        sources(ui);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add_enabled(!e.show_form, Button::new("+ Messung"))
                            .clicked()
                        {
                            e.begin(self);
                        }
                        if ui
                            .add_enabled(
                                !e.pending() && !e.saved.is_empty(),
                                Button::new("CSV sichern …"),
                            )
                            .clicked()
                        {
                            if e.saved != self.book.survey {
                                e.note =
                                    "Das Feldbuch hat sich geändert. Bitte erneut öffnen.".into();
                                return;
                            }
                            if let Some(parent) = rfd::FileDialog::new()
                                .set_title("Ordner für den lokalen Messbericht")
                                .pick_folder()
                            {
                                match self.checked_release(
                                    c,
                                    crate::aufnahme::dialog::ReleaseAction::Measurements(parent),
                                ) {
                                    Ok(Some(note)) => e.note = note,
                                    Ok(None) => e.note.clear(),
                                    Err(err) => e.note = err,
                                }
                            }
                        }
                    });
                });
                if w < 900. {
                    ui.horizontal(|ui| sources(ui));
                }
                ui.separator();
                ui.columns(3, |cols| {
                    for (col, role) in cols[0..2].iter_mut().zip([Building, Detail]) {
                        let r = e.draft.accuracy(&values, role);
                        col.label(bold(
                            format!(
                                "{}   ±{:.0} mm",
                                if role == Detail { "Detail" } else { "Gebäude" },
                                role.limit().unwrap()
                            ),
                            13.,
                        ));
                        let a = col.label(txt(r.summary()));
                        a.on_hover_text(format!(
                            "95. Perzentil   {}   ·   {} ungeklärt",
                            read_number(r.p95),
                            r.missing
                        ));
                    }
                    let pending = values.iter().filter(|v| v.state.attention()).count();
                    cols[2].label(bold("Nachmessen oder prüfen", 13.));
                    cols[2].label(
                        bold(format!("{pending} von {}", values.len()), 14.)
                            .color(if pending > 0 { RED } else { TEAL }),
                    );
                });
                ui.separator();
                ui.horizontal_top(|ui| {
                    ui.set_max_height(height + 38.);
                    ui.allocate_ui_with_layout(
                        vec2(w * 0.36, height + 37.),
                        Layout::top_down(Align::Min),
                        |ui| e.list(ui, &values, height),
                    );
                    let (rule, _) = ui.allocate_exact_size(vec2(1., height + 32.), Sense::hover());
                    ui.painter().vline(
                        rule.center().x,
                        rule.y_range(),
                        Stroke::new(1f32, Color32::from_rgb(218, 228, 234)),
                    );
                    ui.allocate_ui_with_layout(
                        vec2(ui.available_width(), height + 37.),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ScrollArea::vertical()
                                .auto_shrink([false, false])
                                .id_salt(("Messwert", &e.selected, e.show_form))
                                .max_height(height + 30.)
                                .show(ui, |ui| {
                                    if e.show_form {
                                        e.input(ui, self)
                                    } else {
                                        e.detail(ui, &values, self)
                                    }
                                });
                        },
                    );
                });
                ui.separator();
                if !e.note.is_empty() {
                    ui.add(
                        Label::new(bold(&e.note, 12.).color(
                            if e.note.starts_with("Gesichert in ") {
                                TEAL
                            } else {
                                RED
                            },
                        ))
                        .truncate(),
                    )
                    .on_hover_text(&e.note);
                }
                if e.discard && e.pending() {
                    ui.label(bold("Vorgemerkte Messungen wirklich verwerfen?", 13.).color(RED));
                }
                let dirty = e.draft != e.saved;
                let old: BTreeMap<_, _> = e.saved.observations.iter().map(|o| (&o.id, o)).collect();
                let added = e
                    .draft
                    .observations
                    .iter()
                    .filter(|o| !old.contains_key(&o.id))
                    .count();
                let changed = e
                    .draft
                    .observations
                    .iter()
                    .filter(|o| old.get(&o.id).is_some_and(|a| *a != *o))
                    .count();
                let removed = e.saved.observations.len() + added - e.draft.observations.len();
                ui.horizontal(|ui| {
                    if dirty {
                        ui.label(txt(format!(
                            "+{added}   ·   −{removed}   ·   {changed} korrigiert"
                        )));
                    } else {
                        checks = ui
                            .add_enabled(!e.pending(), Button::new("Maßkontrolle"))
                            .clicked();
                        evidence = ui
                            .add_enabled(!e.pending(), Button::new("Bauteilquellen"))
                            .clicked();
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        save = ui
                            .add_enabled_ui(dirty && e.form == e.pristine, |ui| {
                                button(ui, 143., "Übernehmen", true)
                            })
                            .inner
                            .clicked();
                        if button(
                            ui,
                            119.,
                            if e.pending() {
                                if e.discard {
                                    "Ja, verwerfen"
                                } else {
                                    "Verwerfen"
                                }
                            } else {
                                "Schließen"
                            },
                            false,
                        )
                        .clicked()
                        {
                            if e.pending() && !e.discard {
                                e.discard = true
                            } else {
                                close = true
                            }
                        }
                        if e.discard && ui.button("Zurück").clicked() {
                            e.discard = false;
                        }
                    });
                });
            });
        if save {
            match self.commit_survey(&e) {
                Ok(()) => close = true,
                Err(err) => e.note = err,
            }
        }
        if checks && !e.pending() {
            self.open_checks(e.selected.as_deref());
            return;
        }
        if evidence && !e.pending() {
            let id = e
                .saved
                .observations
                .iter()
                .find(|o| Some(&o.id) == e.selected.as_ref())
                .and_then(|o| match &o.segment {
                    Segment::Element {
                        id, key: stored, ..
                    } if key(&self.book, *id) == *stored => Some(*id),
                    _ => None,
                });
            self.sources_from_survey(id.or(self.sel));
            return;
        }
        if bridges && !e.pending() {
            self.open_bridges();
            return;
        }
        if images && !e.pending() {
            self.open_images(c);
            return;
        }
        if scans && !e.pending() {
            self.open_scans(c);
            return;
        }
        if camera && !e.pending() {
            self.open_camera();
            return;
        }
        if media && !e.pending() {
            self.open_recordings(c);
            return;
        }
        if !close && (!modal.should_close() || e.pending()) {
            self.survey = e;
        }
    }
}

#[cfg(test)]
mod corrections {
    use super::*;
    fn residence() -> Plan {
        let mut p = Plan::new(&Context::default());
        let (d, b) = crate::wohnhaus::project().unwrap();
        p.show_residence(d, b);
        p.open_survey();
        p
    }
    #[test]
    fn neues_mass_erhaelt_einen_neuen_beleg_ohne_die_stichprobe_zu_vergroessern() {
        let mut p = residence();
        let mut e = std::mem::take(&mut p.survey);
        let old = e.saved.observations[1].clone();
        e.remeasure(1, &p).unwrap();
        assert_eq!(e.form.measured, 0.);
        e.form.measured = 5998.;
        e.form.evidence = old.evidence.clone();
        assert!(e.stage().is_err());
        assert_eq!(e.draft, e.saved);
        e.form.evidence = "Neue örtliche Messung B-17".into();
        e.stage().unwrap();
        assert_ne!(e.draft.observations[1].id, old.id);
        assert_eq!(e.draft.observations.len(), e.saved.observations.len());
        p.commit_survey(&e).unwrap();
        assert_eq!(p.book.survey.observations[1].measured_mm, 5998.);
        p.history(false);
        assert_eq!(p.book.survey.observations[1], old);
    }
    #[test]
    fn messwert_aendern_fehler_und_ruecknahme() {
        let mut p = residence();
        let initial = p.book.survey.clone();
        let mut e = std::mem::take(&mut p.survey);
        e.adjust(1);
        assert!(!e.pending());
        e.form.measured = 5991.;
        e.form.evidence = e.saved.observations[0].evidence.clone();
        assert!(e.stage().is_err());
        assert_eq!(e.draft, initial);
        assert!(e.pending());
        e.form.evidence = "Neue Gegenmessung".into();
        e.stage().unwrap();
        assert_eq!(initial, p.book.survey);
        assert_eq!(e.draft.observations[1].id, initial.observations[1].id);
        assert_eq!(e.draft.observations[1].measured_mm, 5991.);
        assert_eq!(e.draft.evaluate(&p.doc, &p.book)[1].state, Check::Within);
        p.commit_survey(&e).unwrap();
        assert_eq!(p.book.survey, e.draft);
        assert!(p.commit_survey(&e).is_err());
        p.history(false);
        assert_eq!(p.book.survey, initial);
        p.history(true);
        assert_eq!(p.book.survey, e.draft);
    }
    #[test]
    fn nachweis_bleibt_bei_neuer_messung_nicht_bestaetigt() {
        let mut p = residence();
        let mut e = std::mem::take(&mut p.survey);
        e.adjust(3);
        e.form.onsite = "Test · eigenes Messprotokoll".into();
        e.stage().unwrap();
        assert_eq!(e.draft.evaluate(&p.doc, &p.book)[3].state, Check::Confirmed);
        e.adjust(3);
        e.form.measured = 1600.5;
        e.stage().unwrap();
        assert_eq!(
            e.draft.evaluate(&p.doc, &p.book)[3].state,
            Check::Unverified
        );
        assert!(e.draft.observations[3].verification.is_none());
    }
    #[test]
    fn manuell_an_bauteil_gebunden_und_lokal_gesichert() {
        let mut p = residence();
        p.select(Some(124));
        let mut e = std::mem::take(&mut p.survey);
        e.begin(&p);
        assert!(matches!(
            e.form.link,
            Some(Segment::Element { id: 124, .. })
        ));
        e.form.evidence = "Ost 01".into();
        e.form.measured = 1750.;
        e.form.role = Detail;
        e.stage().unwrap();
        p.commit_survey(&e).unwrap();
        assert_eq!(
            p.book
                .survey
                .evaluate(&p.doc, &p.book)
                .last()
                .unwrap()
                .state,
            Check::Within
        );
        let path = std::env::temp_dir().join(format!("{}.kplan", crate::ausgabe::uid()));
        crate::modellkern::save(&path, &p.doc, &p.book, None).unwrap();
        let (d, b, _) = crate::modellkern::load(&path).unwrap();
        let _ = std::fs::remove_file(path);
        assert_eq!(b.survey, e.draft);
        assert_eq!(
            b.survey.evaluate(&d, &b).last().unwrap().state,
            Check::Within
        );
    }
}
