use super::*;
mod abschnitt;
pub(super) mod anschluesse;
pub(super) mod erdbau; // LAND-06, LAND-07
pub(super) mod garten; // LAND-09
pub(super) mod netzwerk;
pub(super) mod wasser; // LAND-11
pub(super) mod wege;
use crate::app::{bold, INK, PAPER, RED, SUB, TEAL, WHITE};
use eframe::egui::{self, vec2, Context, Ui};
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Tool {
    Point,
    Bank,
    Wall,
    Pit,
    Edge,
    Bore,
    Phases,
    Layers,
    Proof,
    // LAND-02
    Contour,
    Hole,
    Zone,
    Query,
    // LAND-05
    Hang,
    // LAND-08
    Wege,
    // LAND-09
    Garten,
    // LAND-11
    Wasser,
}
pub(crate) struct Editor {
    pub(super) netz: netzwerk::Netz,
    pub(super) hang: anschluesse::Leiste,
    pub(super) wege: wege::Leiste,
    pub(super) garten: garten::Leiste,
    pub(super) wasser: wasser::Leiste,
    pub(super) erdbau: erdbau::Eingabe,
    netz_tasten: Option<bool>,
    uid: String,
    epoch: u64,
    pub(super) original: Forms,
    pub(super) item: usize,
    pub(super) drawing: Option<Vec<Pt>>,
    pub(super) corner: usize,
    pub(super) phase: u8,
    pub(super) section: bool,
    pub(super) section_x: f64,
    pub(super) placing: bool,
    pub(super) edge_from: Option<usize>,
    hill: bool,
    source: String,
    pub(super) stock_tin: Vec<[usize; 3]>,
    hint: String,
    pub(super) base: Site,
    pub(super) before: Study,
    pub(super) walls: Vec<(Pt, Pt)>,
    pub(super) params: Forms,
    pub(super) current: Study,
    pub(super) tool: Tool,
    pub(super) point: usize,
    pub(super) camera: super::ansicht::Orbit,
    pub(super) grid: bool,
    pub(super) excavation: bool,
    pub(super) original_view: bool,
    pub(super) drag: Option<super::ansicht::Drag>,
    pub(super) error: String,
    pub(super) review: bool,
    discard: bool,
    exit: bool,
}
fn number(ui: &mut Ui, label: &str, val: &mut f64, lo: f64, hi: f64, unit: &str) {
    ui.horizontal(|ui| {
        ui.label(label);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add(
                egui::DragValue::new(val)
                    .range(lo..=hi)
                    .speed(0.01)
                    .max_decimals(3)
                    .suffix(unit)
                    .custom_parser(|v| {
                        v.replace(',', ".")
                            .parse::<f64>()
                            .ok()
                            .filter(|v| v.is_finite())
                    }),
            );
        });
    });
}
fn xy(ui: &mut Ui, p: &mut Pt, name: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.strong(name);
        for (axis, x) in [("X ", &mut p.x), ("Y ", &mut p.y)] {
            ui.add(
                egui::DragValue::new(x)
                    .prefix(axis)
                    .suffix(" m")
                    .speed(0.05)
                    .range(-1e5..=1e5)
                    .max_decimals(2),
            );
        }
    });
}
impl Plan {
    pub(crate) fn open_terrain_tools(&mut self) {
        if self.land_tools.is_some() || !self.aussenbereich_offen() {
            return;
        }
        match Editor::new(self) {
            Ok(e) => {
                self.land_tools = Some(Box::new(e));
            }
            Err(e) => self.note(e, true),
        }
    }
    pub(crate) fn terrain_tools_ui(&mut self, c: &Context) {
        if let Some(mut e) = self.land_tools.take() {
            e.show(c, self);
            if !e.exit {
                self.land_tools = Some(e);
            }
        }
    }
}
impl Editor {
    pub(super) fn new(p: &Plan) -> R<Self> {
        if p.job.is_some() || p.proposal.is_some() {
            return Err("Offene Aufträge zuerst abschließen.".into());
        }
        let base = p.book.site.clone();
        let hill = base.hill_cm().is_some();
        let mut original = base.forms();
        original.reference = None;
        let current = Study::prepare(&base, &original)?;
        let before = Study::prepare(&base, &original)?;
        let walls = p
            .book
            .house
            .as_ref()
            .map(|house| {
                house
                    .doc(&p.doc, house.datum.ground)
                    .items
                    .iter()
                    .filter(|w| w.kind == Kind::Wall)
                    .map(|w| (w.a, w.b))
                    .collect()
            })
            .unwrap_or_default();
        let point = if hill {
            68
        } else {
            (0..current.surface.points.len())
                .find(|&k| movable(&current.surface, k))
                .unwrap_or(0)
        };
        let source = base.land.as_ref().unwrap().source.clone();
        let mut e = Self {
            netz: netzwerk::Netz::neu(&base, &original),
            hang: anschluesse::Leiste::neu(p),
            wege: wege::Leiste::neu(p),
            garten: garten::Leiste::neu(p),
            wasser: wasser::Leiste::neu(p),
            erdbau: Default::default(),
            netz_tasten: None,
            walls,
            before,
            uid: p.book.meta.uid.clone(),
            epoch: p.revision.epoch(),
            base,
            params: original.clone(),
            original,
            current,
            tool: Tool::Point,
            point,
            source,
            hill,
            stock_tin: p.book.site.land.as_ref().unwrap().triangulate()?,
            hint: String::new(),
            item: 0,
            drawing: None,
            corner: 0,
            phase: 0,
            section: false,
            section_x: bounds(&p.book.site.land.as_ref().unwrap()).0[0],
            placing: false,
            edge_from: None,
            camera: Default::default(),
            grid: false,
            excavation: false,
            original_view: false,
            error: String::new(),
            review: false,
            discard: false,
            exit: false,
            drag: None,
        };
        e.diagonalen_rechnen();
        Ok(e)
    }
    pub(crate) fn pending(&self) -> bool {
        self.params != self.original || self.drawing.is_some()
    }
    fn recalc(&mut self) {
        self.review = false;
        self.original_view = false;
        self.error.clear();
        self.hint.clear();
        let neu = Study::prepare(&self.base, &self.params)
            .and_then(|s| self.grenze_achten(&s).map(|_| s));
        match neu {
            Ok(s) => {
                if self.point >= s.ansprechbar || !movable(&s.surface, self.point) {
                    self.point = (0..s.ansprechbar)
                        .find(|&k| movable(&s.surface, k))
                        .unwrap_or(0)
                }
                self.current = s;
                self.linien_rechnen();
                self.diagonalen_rechnen();
            }
            Err(e) => self.error = e,
        }
        if !self.current.bills.iter().any(|b| b.phase == self.phase) {
            self.phase = 0;
        }
        if self.params.pit.is_empty() {
            self.excavation = false
        }
    }
    fn apply(&mut self, p: &mut Plan) -> R<()> {
        if self.drawing.is_some()
            || !self.pending()
            || !self.review
            || !self.error.is_empty()
            || p.book.site != self.base
        {
            return Err("Gelände oder Eingaben geändert. Neu prüfen.".into());
        }
        let fresh = Study::prepare(&self.base, &self.params)?;
        if fresh.site != self.current.site {
            return Err("Die Vorschau stimmt nicht mehr mit den Eingaben überein.".into());
        }
        let trial = panel::Trial {
            uid: self.uid.clone(),
            epoch: self.epoch,
            site: fresh.site,
        };
        trial.apply(p)?;
        p.perspective = true;
        p.view.single = false;
        p.select(None);
        p.workspace.inspector = Some(true);
        self.exit = true;
        Ok(())
    }
    fn close(&mut self) {
        if self.drawing.take().is_some() {
            self.netz.art = None;
            self.erdbau.ziel = None;
            self.hint.clear();
            return;
        }
        if self.review {
            self.review = false
        } else if self.discard {
            self.discard = false
        } else if self.pending() {
            self.discard = true
        } else {
            self.exit = true
        }
    }
    fn controls(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing = vec2(8., 8.);
        if self.drawing.is_some() {
            match self.netz.art {
                Some(art) => self.netz_zeichnen(ui, art),
                None => self.drawing_panel(ui),
            }
            return;
        }
        let mut auftrag = None;
        match self.tool {
            Tool::Phases => {
                self.phase_controls(ui);
                return;
            }
            Tool::Layers => {
                self.layer_controls(ui);
                return;
            }
            Tool::Proof => {
                self.stability_controls(ui);
                return;
            }
            Tool::Edge | Tool::Contour | Tool::Hole | Tool::Zone | Tool::Query => {
                self.netz_controls(ui);
                return;
            }
            Tool::Hang => {
                self.hang_controls(ui);
                return;
            }
            Tool::Wege => {
                self.wege_controls(ui);
                return;
            }
            Tool::Garten => {
                self.garten_controls(ui);
                return;
            }
            Tool::Wasser => {
                self.wasser_controls(ui);
                return;
            }
            _ => {}
        }
        let p = &mut self.params;
        let t = &self.current.surface;
        let (origin, w, h, _) = bounds(t);
        let mid = Pt::new(origin[0], origin[1]);
        let anchor = self
            .current
            .tin
            .iter()
            .map(|&[a, b, c]| (t.points[a].p + t.points[b].p + t.points[c].p) * (1. / 3.))
            .min_by(|a, b| a.dist(mid).total_cmp(&b.dist(mid)))
            .unwrap_or(mid);
        let center = if terrain::inside(mid, &t.plot()) {
            mid
        } else {
            anchor
        };
        let count = match self.tool {
            Tool::Bank => p.slope.len(),
            Tool::Wall => p.wall.len(),
            Tool::Pit => p.pit.len(),
            Tool::Bore => p.bores.len(),
            _ => 0,
        };
        self.item = self.item.min(count.saturating_sub(1));
        if count > 1 {
            ui.horizontal_wrapped(|ui| {
                ui.label("Auswahl");
                for i in 0..count {
                    ui.selectable_value(&mut self.item, i, (i + 1).to_string());
                }
            });
        }
        let item = self.item;
        match self.tool {
            Tool::Phases
            | Tool::Layers
            | Tool::Proof
            | Tool::Edge
            | Tool::Contour
            | Tool::Hole
            | Tool::Zone
            | Tool::Query
            | Tool::Hang
            | Tool::Wege
            | Tool::Garten
            | Tool::Wasser => unreachable!(),
            Tool::Bore => {
                ui.label(bold("Baugrund", 19.));
                ui.label("Tiefen in m unter Bestand. Angaben gelten nur am Bohrpunkt.");
                if let Some(b) = p.bores.get_mut(item) {
                    xy(ui, &mut b.at, "B");
                    ui.label("Quelle / Gutachten");
                    ui.text_edit_singleline(&mut b.source);
                    ui.label("Messdatum");
                    ui.text_edit_singleline(&mut b.date);
                    ui.strong("Schichten · Unterkante");
                    let mut remove = None;
                    for (i, (s, z)) in b.layers.iter_mut().enumerate() {
                        ui.horizontal(|ui| {
                            ui.add(egui::TextEdit::singleline(s).desired_width(96.));
                            ui.add(
                                egui::DragValue::new(z)
                                    .range(0.01..=1000.)
                                    .speed(0.05)
                                    .suffix(" m"),
                            );
                            if ui.button("−").on_hover_text("Schicht entfernen").clicked() {
                                remove = Some(i);
                            }
                        });
                    }
                    if let Some(i) = remove {
                        b.layers.remove(i);
                    }
                    if b.layers.len() < 32 && ui.button("Schicht ergänzen").clicked() {
                        b.layers
                            .push((String::new(), b.layers.last().map_or(1., |x| x.1 + 1.)));
                    }
                    let mut measured = b.water.is_some();
                    if ui.checkbox(&mut measured, "Grundwasser gemessen").changed() {
                        b.water = measured.then_some(0.);
                    }
                    if let Some(depth) = &mut b.water {
                        number(ui, "Wassertiefe", depth, -100., 1000., " m");
                        if let Some(z) = self
                            .base
                            .land
                            .as_ref()
                            .and_then(|stock| stock.height(&self.stock_tin, b.at))
                        {
                            ui.label(format!("Wasserspiegel {:.3} m", z - *depth));
                        }
                    } else {
                        ui.small("Grundwasserstand unbekannt");
                    }
                    if ui.button("Bohrung entfernen").clicked() {
                        p.bores.remove(item);
                    }
                }
                if count < 32 && ui.button("Bohrung anlegen").clicked() {
                    self.item = count;
                    p.bores.push(Bore {
                        at: center,
                        source: String::new(),
                        date: String::new(),
                        layers: vec![(String::new(), 1.)],
                        water: None,
                        mehr: Default::default(),
                    });
                }
            }
            Tool::Point => {
                ui.label(bold("Höhenpunkt", 19.));
                if self.placing {
                    ui.colored_label(TEAL, "Auf eine freie Stelle im Gelände klicken.");
                    if ui.button("Abbrechen").clicked() {
                        self.placing = false;
                    }
                } else if t.points.len() < terrain::PUNKTE && ui.button("Neuen Punkt setzen").clicked() {
                    self.placing = true;
                    self.original_view = false;
                    self.excavation = false;
                }
                if let Some(fest) = p.gesperrt(&self.current, self.point) {
                    if let Some(n) = t.points.get(self.point) {
                        ui.colored_label(SUB, format!("{} {fest}.", n.code));
                    }
                } else {
                    let n = &t.points[self.point];
                    ui.label(format!(
                        "{}   ·   X {:.2}   Y {:.2} m",
                        n.code, n.p.x, n.p.y
                    ));
                    let start = self.current.grund.points.len();
                    if self.point >= start {
                        if let Some(node) = p.nodes.get_mut(self.point - start) {
                            xy(ui, &mut node.p, "Lage");
                            number(ui, "Ausgangshöhe", &mut node.z, -1e5, 1e5, " m");
                        }
                        if ui.button("Punkt löschen").clicked() {
                            auftrag = Some(super::netz::Eingriff::PunktLoeschen {
                                punkt: n.code.clone(),
                            });
                        }
                    } else {
                        let mut lage = n.p;
                        xy(ui, &mut lage, "Lage");
                        if lage != n.p {
                            p.lege(&self.current.grund, self.point, lage);
                        }
                    }
                    let mut cm = f64::from(*p.changes.get(&self.point).unwrap_or(&0)) / 10.;
                    number(ui, "Versatz", &mut cm, -500., 500., " cm");
                    if ui.button("Punkt zurücksetzen").clicked() {
                        cm = 0.;
                        p.moves.remove(&self.point);
                    }
                    let mm = (cm * 10.).round() as i32;
                    if mm == 0 {
                        p.changes.remove(&self.point);
                    } else {
                        p.changes.insert(self.point, mm);
                    }
                    ui.label(bold(format!("Höhe   {:.3} m", n.z), 16.).color(TEAL));
                }
                ui.small("In 3D die Höhe ziehen, im Lageplan die Lage. Randhöhen bleiben fest. Der Versatz wirkt nach der Böschung.");
            }
            Tool::Bank => {
                ui.label(bold("Böschung", 19.));
                if let Some(b) = p.slope.get_mut(item) {
                    ui.label("A und B auf Höhenpunkte ziehen. A legt die Ausgangshöhe fest.");
                    ui.horizontal_wrapped(|ui| {
                        ui.selectable_value(&mut b.along_x, false, "Y-Richtung");
                        ui.selectable_value(&mut b.along_x, true, "X-Richtung");
                    });
                    number(ui, "Neigung", &mut b.grade, -150., 150., " %");
                    if let Ok((a, z)) = span(t, b.a, b.b) {
                        let run = if b.along_x { z.x - a.x } else { z.y - a.y };
                        ui.label(format!(
                            "Lauf {:.2} m   ·   ΔH {:+.2} m",
                            run,
                            run * b.grade / 100.
                        ));
                    }
                    if ui.button("Böschung entfernen").clicked() {
                        p.slope.remove(item);
                    }
                }
                if count < 32 && ui.button("Böschung anlegen").clicked() {
                    let free = |i: usize| {
                        p.slope.iter().all(|s| {
                            let q = t.points[i].p;
                            span(t, s.a, s.b).map_or(true, |(a, b)| {
                                q.x < a.x || q.x > b.x || q.y < a.y || q.y > b.y
                            })
                        })
                    };
                    let bis = self.current.ansprechbar;
                    let pair = (0..bis).filter(|&i| free(i)).find_map(|i| {
                        (0..bis)
                            .find(|&j| free(j) && span(t, i, j).is_ok())
                            .map(|j| (i, j))
                    });
                    if self.hill && count == 0 {
                        p.slope.push(Bank::default());
                        self.item = count;
                    } else if let Some((a, b)) = pair {
                        p.slope.push(Bank {
                            a,
                            b,
                            ..Default::default()
                        });
                        self.item = count;
                    } else {
                        self.hint =
                            "Zwei freie innere Punkte von links oben nach rechts unten setzen."
                                .into();
                    }
                }
                ui.small("Die Böschung passt die enthaltenen Höhenpunkte an. Verläufe dazwischen folgen dem Netz.");
            }
            Tool::Wall => {
                ui.label(bold("Stützmauer", 19.));
                if let Some(m) = p.wall.get_mut(item) {
                    ui.label("Endpunkte A und B ziehen. Der Mauerfuß folgt der Geländeachse.");
                    xy(ui, &mut m.a, "A");
                    xy(ui, &mut m.b, "B");
                    number(ui, "Höhe", &mut m.height, 0.1, 6., " m");
                    number(ui, "Dicke", &mut m.width, 0.1, 1.5, " m");
                    let len = m.a.dist(m.b);
                    ui.label(format!(
                        "{len:.2} m   ·   {:.2} m³ ohne Fundament",
                        len * m.width * m.height
                    ));
                    if ui.button("Mauer entfernen").clicked() {
                        p.wall.remove(item);
                    }
                }
                if count < 32 && ui.button("Mauer anlegen").clicked() {
                    let c = center + Pt::new(0., count as f64 * h * 0.06);
                    let d = Pt::new(w * 0.12, 0.);
                    p.wall.push(if self.hill && count == 0 {
                        Wall::default()
                    } else {
                        Wall {
                            a: c - d,
                            b: c + d,
                            ..Default::default()
                        }
                    });
                    self.item = count;
                }
            }
            Tool::Pit => {
                ui.label(bold("Baugrube", 19.));
                if count < 16 && ui.button("Freie Sohle zeichnen").clicked() {
                    self.start_outline();
                    return;
                }
                if let Some(q) = p.pit.get_mut(item) {
                    self.phase = q.phase;
                    abschnitt::outline_controls(ui, q, &mut self.corner);
                    if let Some(z) = q.reference.as_mut() {
                        number(ui, "Fester Bezug", z, -1e5, 1e5, " m");
                    }
                    number(ui, "Tiefe ab Bezug", &mut q.depth, 0.1, 10., " m");
                    number(ui, "Ausladung je m Höhe", &mut q.run, 0.1, 4., " m");
                    ui.label(format!("Sohle   {:.2} m", q.floor(self.current.site.datum)));
                    if ui.button("Grube entfernen").clicked() {
                        p.pit.remove(item);
                    }
                }
                if count < 16 && ui.button("Grube anlegen").clicked() {
                    let mut pit = Pit {
                        reference: None,
                        center: center + Pt::new(if count == 0 { 0. } else { w * 0.3 }, 0.),
                        width: (w * 0.16).clamp(0.25, 24.),
                        length: (h * 0.16).clamp(0.25, 24.),
                        depth: 1.5,
                        run: 0.5,
                        ..Pit::default()
                    };
                    if self.hill && count == 0 {
                        pit = Pit::default();
                    }
                    if self.hill && count == 1 {
                        pit = Pit {
                            center: Pt::new(15.5, 14.),
                            width: 2.,
                            length: 2.,
                            ..pit
                        };
                    }
                    if !self.hill {
                        // Höhe beim Platzieren einfrieren. Verschieben der
                        // Grube verändert die bereits geplante Sohle nicht.
                        pit.reference =
                            Some(t.height(&self.current.tin, pit.center).unwrap_or(origin[2]));
                    }
                    p.pit.push(pit);
                    self.excavation = true;
                    self.original_view = false;
                    self.item = count;
                }
            }
        }
        if let Some(e) = auftrag {
            self.eingriff(&e);
        }
        self.erdbau_controls(ui);
        if !self.hint.is_empty() {
            ui.colored_label(SUB, &self.hint);
        }
        ui.separator();
        if self.hill
            && ui
                .button("Hangvariante vorschlagen")
                .on_hover_text("Lokale Beispielwerte für alle vier Werkzeuge gemeinsam einsetzen.")
                .clicked()
        {
            self.item = 0;
            self.placing = false;
            self.params = Forms::study();
            self.excavation = true;
            self.tool = Tool::Pit;
        }
        if self.hill && ui.button("Hof mit zwei Gruben").on_hover_text("Lokale Variante mit zwei Mauern, zwei Böschungen, einer Bruchkante und einem synthetischen Bohrprofil.").clicked(){
            self.item=0;self.placing=false; self.edge_from=None;
            self.params=Forms::courtyard();self.excavation=true;self.tool=Tool::Pit;
        }
        if self.hill && ui.button("Bauphasen am Hang").on_hover_text("Zwei versetzte Gruben, fünf synthetische Bohrungen und ein Rechenbeispiel. Ersetzt die Vorschau.").clicked(){
            self.item=0;self.placing=false;self.edge_from=None;self.phase=2;
            self.params=Forms::stages();self.excavation=true;self.tool=Tool::Phases;
        }
        if self.pending() && ui.button("Zum Projektstand").clicked() {
            self.placing = false;
            self.edge_from = None;
            self.params = self.original.clone();
            self.excavation = false;
        }
        if self.original != Forms::default()
            && ui.button("Alle Formen und Bohrungen entfernen").clicked()
        {
            self.edge_from = None;
            self.placing = false;
            self.params = Forms::default();
        }
    }
    fn review_changes(&self, ui: &mut Ui) {
        let (old, new) = (&self.original, &self.params);
        let point = |p: Pt| format!("({:.2} / {:.2})", p.x, p.y);
        let mut row = |name: &str, a: Option<String>, b: Option<String>| {
            ui.strong(name);
            if let Some(s) = a {
                ui.colored_label(SUB, format!("Vorher   {s}"));
            }
            ui.colored_label(
                TEAL,
                b.map(|s| format!("Neu   {s}"))
                    .unwrap_or_else(|| "Entfällt".into()),
            );
        };
        for i in 0..old.slope.len().max(new.slope.len()) {
            if old.slope.get(i) == new.slope.get(i) {
                continue;
            }
            let describe = |b: Bank| {
                format!(
                    "{} → {} · {} · {:+.2} %",
                    self.current
                        .surface
                        .points
                        .get(b.a)
                        .unwrap_or_else(|| &self.before.surface.points[b.a])
                        .code,
                    self.current
                        .surface
                        .points
                        .get(b.b)
                        .unwrap_or_else(|| &self.before.surface.points[b.b])
                        .code,
                    if b.along_x { "X" } else { "Y" },
                    b.grade
                )
            };
            row(
                &format!("Böschung {}", i + 1),
                old.slope.get(i).copied().map(describe),
                new.slope.get(i).copied().map(describe),
            );
        }
        for i in 0..old.wall.len().max(new.wall.len()) {
            if old.wall.get(i) == new.wall.get(i) {
                continue;
            }
            let describe = |w: Wall| {
                format!(
                    "{} → {}\nL × H × D   {:.2} × {:.3} × {:.3} m",
                    point(w.a),
                    point(w.b),
                    w.a.dist(w.b),
                    w.height,
                    w.width
                )
            };
            row(
                &format!("Stützmauer {}", i + 1),
                old.wall.get(i).copied().map(describe),
                new.wall.get(i).copied().map(describe),
            );
        }
        for i in 0..old.pit.len().max(new.pit.len()) {
            if old.pit.get(i) == new.pit.get(i) {
                continue;
            }
            row(
                &format!("Baugrube {}", i + 1),
                old.pit.get(i).map(|q| q.describe(self.base.datum)),
                new.pit
                    .get(i)
                    .map(|q| q.describe(self.current.site.datum)),
            );
        }
        for id in 1..=16 {
            if old.flows.get(&id) != new.flows.get(&id) {
                row(
                    &format!("Mengen · Phase {id}"),
                    old.flows.get(&id).map(phasen::Flow::describe),
                    new.flows.get(&id).map(phasen::Flow::describe),
                );
            }
        }
        for i in 0..old.edges.len().max(new.edges.len()) {
            if old.edges.get(i) != new.edges.get(i) {
                let desc = |t: &Terrain, e: &[usize; 2]| {
                    format!("{} → {}", t.points[e[0]].code, t.points[e[1]].code)
                };
                row(
                    "Bruchkante",
                    old.edges.get(i).map(|e| desc(&self.before.surface, e)),
                    new.edges.get(i).map(|e| desc(&self.current.surface, e)),
                );
            }
        }
        // Hilfspunkte zählt die Zeile zur Bearbeitungsgrenze.
        let grund = self.current.grund.points.len();
        let eigene = |f: &Forms| {
            let hilf = f.hilfspunkte();
            f.nodes
                .iter()
                .enumerate()
                .filter(|(i, _)| !hilf.contains(&(grund + i)))
                .map(|(_, n)| n.clone())
                .collect::<Vec<_>>()
        };
        let (alt, neu) = (eigene(old), eigene(new));
        for i in 0..alt.len().max(neu.len()) {
            if alt.get(i) != neu.get(i) {
                let desc =
                    |n: &terrain::Node| format!("{} · {} · {:.3} m", n.code, point(n.p), n.z);
                row(
                    "Planungspunkt",
                    alt.get(i).map(desc),
                    neu.get(i).map(desc),
                );
            }
        }
        for (name, a, b) in self
            .netz_aenderungen()
            .into_iter()
            .chain(self.hang_aenderungen())
            .chain(self.wege_aenderungen())
            .chain(self.garten_aenderungen())
            .chain(self.wasser_aenderungen())
            .chain(self.erdbau_aenderungen())
        {
            row(&name, a, b);
        }
        for i in 0..old.bores.len().max(new.bores.len()) {
            if old.bores.get(i) != new.bores.get(i) {
                let desc = |b: &Bore| {
                    format!(
                        "{} · {} · {}\n{}\nGrundwasser {}",
                        point(b.at),
                        b.source,
                        b.date,
                        b.layers
                            .iter()
                            .map(|(s, z)| format!("{s} bis {z:.2} m"))
                            .collect::<Vec<_>>()
                            .join(", "),
                        b.water
                            .map(|z| format!("ab {z:.2} m"))
                            .unwrap_or_else(|| "unbekannt".into())
                    )
                };
                row(
                    &format!("Bohrung {}", i + 1),
                    old.bores.get(i).map(desc),
                    new.bores.get(i).map(desc),
                );
            }
        }
        for (i, p) in self.current.surface.points.iter().enumerate() {
            if old.changes.get(&i) != new.changes.get(&i) {
                let mm = |f: &Forms| f.changes.get(&i).copied().unwrap_or_default();
                ui.strong(format!("{} · Versatz {} → {} mm", p.code, mm(old), mm(new)));
                ui.label(format!(
                    "Höhe   {:.3} → {:.3} m",
                    self.before
                        .surface
                        .points
                        .get(i)
                        .map_or(p.z - f64::from(mm(new)) / 1000., |n| n.z),
                    p.z
                ));
            }
        }
    }
    fn balance(&self, ui: &mut Ui) {
        ui.separator();
        if !self.error.is_empty() {
            ui.colored_label(RED, &self.error);
            ui.label("Das Modell zeigt die letzte gültige Vorschau.");
            return;
        }
        for (i, b) in self.params.bores.iter().enumerate() {
            if let Some(depth) = b.water {
                let Some(z) = self
                    .base
                    .land
                    .as_ref()
                    .and_then(|stock| stock.height(&self.stock_tin, b.at))
                else {
                    ui.colored_label(RED, "Bohrung außerhalb der Bestandsmessung.");
                    continue;
                };
                for (j, pit) in self.params.pit.iter().enumerate() {
                    if terrain::inside(b.at, &pit.ring()) {
                        let delta = (z - depth) - pit.floor(self.current.site.datum);
                        ui.colored_label(
                            if delta >= 0. { RED } else { SUB },
                            format!(
                                "B{} · Wasser {:+.2} m zur Sohle von Grube {} · nur am Messpunkt",
                                i + 1,
                                delta,
                                j + 1
                            ),
                        );
                    }
                }
            }
        }
        ui.label(bold("Endgelände · m³", 16.));
        if let (Ok(a), Ok(b)) = (self.before.site.masses(), self.current.site.masses()) {
            egui::Grid::new("Landbilanz")
                .striped(true)
                .spacing(vec2(12., 7.))
                .show(ui, |ui| {
                    ui.strong("Menge");
                    ui.strong("Vorher");
                    ui.strong("Neu");
                    ui.end_row();
                    for (title, v, n) in [
                        ("Abtrag", a.cut, b.cut),
                        ("Auftrag", a.fill, b.fill),
                        ("Saldo", a.surplus, b.surplus),
                    ] {
                        ui.label(title);
                        ui.label(format!("{v:.2}"));
                        ui.colored_label(TEAL, format!("{n:.2}"));
                        ui.end_row();
                    }
                });
        }
        if let Some(prior) = &self.before.dig {
            ui.label(format!("Baugrube vorher   {:.2} m³", prior.volume));
        }
        if let Some(cut) = &self.current.dig {
            ui.add_space(6.);
            ui.label(bold(format!("Aushub · {:.2} m³", cut.volume), 16.));
            if cut.volumes.len() > 1 {
                for (i, v) in cut.volumes.iter().enumerate() {
                    ui.label(format!("Grube {}   {:.2} m³", i + 1, v));
                }
            }
            ui.label(format!(
                "Sohle {:.2} m²   ·   Eingriff {:.2} m²",
                cut.floor, cut.extent
            ));
            ui.small(
                "Aushub ab Endgelände. Überschneidungen zwischen Phasen werden nur einmal gezählt.",
            );
            if self.review {
                for b in &self.current.bills {
                    ui.label(format!(
                        "Phase {} · {:.2} m³ neu · {:.2} m³ Vorrat",
                        b.phase, b.volume, b.stored
                    ));
                }
                for (i, pit) in self.params.pit.iter().enumerate() {
                    if let Some(input) = &pit.proof {
                        ui.strong(format!("Grube {} · Vorprüfung", i + 1));
                        input.show(ui, pit);
                    }
                }
            }
        }
        if self.review {
            self.offene_punkte(ui);
        }
        ui.colored_label(
            egui::Color32::from_rgb(145, 71, 7),
            "Vorentwurf · Standsicherheitsnachweis offen. Baugrund, Wasser und Anschlüsse fachlich prüfen.",
        );
    }
    fn show(&mut self, c: &Context, p: &mut Plan) {
        let small = c.screen_rect().width() < 950.;
        if c.input(|i| i.key_pressed(egui::Key::Escape)) && !p.close_confirm {
            self.close();
        }
        if !self.review && !self.discard && self.drawing.is_none() && !c.wants_keyboard_input() {
            let taste = |k, shift| {
                c.input_mut(|i| {
                    let mut m = egui::Modifiers::COMMAND;
                    m.shift = shift;
                    i.consume_key(m, k)
                })
            };
            if taste(egui::Key::Y, false) || taste(egui::Key::Z, true) {
                self.netz_tasten = Some(true);
            } else if taste(egui::Key::Z, false) {
                self.netz_tasten = Some(false);
            }
        }
        egui::TopBottomPanel::top("Freiraumkopf")
            .exact_height(60.)
            .frame(egui::Frame::NONE.fill(WHITE).inner_margin(10.))
            .show(c, |ui| {
                ui.horizontal_centered(|ui| {
                    if p.workspace.brand(ui, small).clicked() {
                        self.close();
                    }
                    ui.separator();
                    ui.label(bold("Gelände in 3D", 18.));
                    ui.add_space(10.);
                    if !small {
                        ui.colored_label(
                            SUB,
                            if self.hill {
                                "Wohnhaus am Hang   /   H1".to_string()
                            } else {
                                self.source.chars().take(30).collect()
                            },
                        );
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Zurück zum Haus").clicked() {
                            self.close();
                        }
                        self.netz_schritte(ui);
                    });
                });
            });
        egui::TopBottomPanel::bottom("Freiraumstatus")
            .frame(egui::Frame::NONE.fill(WHITE).inner_margin(9.))
            .show(c, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if self.discard {
                        ui.label("Vorschau verwerfen?");
                        if ui.button("Verwerfen").clicked() {
                            self.exit = true;
                        }
                        if ui.button("Weiterarbeiten").clicked() {
                            self.discard = false;
                        }
                    } else if self.review {
                        if ui.button("Korrigieren").clicked() {
                            self.review = false;
                        }
                        if ui
                            .add(
                                egui::Button::new(bold("Gelände übernehmen", 14.).color(WHITE))
                                    .fill(INK)
                                    .min_size(vec2(172., 33.)),
                            )
                            .clicked()
                        {
                            if let Err(e) = self.apply(p) {
                                self.error = e;
                                self.review = false;
                            }
                        }
                        ui.label("Ein Schritt · Strg+Z");
                    } else {
                        if ui
                            .add_enabled(
                                self.pending() && self.error.is_empty() && self.drawing.is_none(),
                                egui::Button::new(bold("Änderungen prüfen", 14.).color(WHITE))
                                    .fill(INK)
                                    .min_size(vec2(164., 33.)),
                            )
                            .clicked()
                        {
                            self.review = true;
                            self.original_view = false;
                            self.phase = 0;
                            self.excavation = !self.params.pit.is_empty();
                        }
                        ui.colored_label(
                            SUB,
                            if self.pending() {
                                "Vorschau · Bestand bleibt unverändert"
                            } else {
                                "Projektstand · lokale Meter"
                            },
                        );
                    }
                });
            });
        let prev = self.params.clone();
        egui::SidePanel::right("Formen")
            .exact_width(if small { 268. } else { 335. })
            .resizable(false)
            .frame(egui::Frame::NONE.fill(WHITE).inner_margin(14.))
            .show(c, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt(("Formwerte", self.tool as u8, self.review))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        if self.review {
                            ui.label(bold("Änderungen prüfen", 18.));
                            self.wasser_vergleichen();
                            self.review_changes(ui);
                        } else {
                            ui.add_enabled_ui(!self.discard, |ui| self.controls(ui));
                        }
                        if self.review || matches!(self.tool, Tool::Proof | Tool::Phases) {
                            ui.add_enabled_ui(prev == self.params && !self.discard, |ui| {
                                self.report_button(ui)
                            });
                        }
                        self.balance(ui);
                    });
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(PAPER).inner_margin(13.))
            .show(c, |ui| {
                if small {
                    // Im kleinen Fenster zuerst die Leisten verdichten.
                    let s = ui.spacing_mut();
                    s.button_padding = vec2(6., 3.);
                    s.item_spacing = vec2(5., 5.);
                    s.interact_size.y = 26.;
                }
                ui.add_enabled_ui(
                    !self.discard && !self.review && self.drawing.is_none(),
                    |ui| {
                        ui.horizontal_wrapped(|ui| {
                            for (tool, name) in [
                                (Tool::Hang, "Anschlüsse"),
                                (Tool::Wege, "Wege & Zufahrt"),
                                (Tool::Garten, "Freianlagen"),
                                (Tool::Wasser, "Oberflächenwasser"),
                                (Tool::Point, "Höhenpunkt"),
                                (Tool::Edge, "Bruchkante"),
                                (Tool::Contour, "Höhenlinie"),
                                (Tool::Hole, "Aussparung"),
                                (Tool::Zone, "Bearbeitungsgrenze"),
                                (Tool::Query, "Abfrage"),
                                (Tool::Bank, "Böschung"),
                                (Tool::Wall, "Stützmauer"),
                                (Tool::Pit, "Baugrube"),
                                (Tool::Bore, "Baugrund"),
                                (Tool::Layers, "Schichten"),
                                (Tool::Phases, "Bauphasen"),
                                (Tool::Proof, "Nachweis"),
                            ] {
                                if ui
                                    .selectable_label(
                                        self.tool == tool,
                                        bold(name, if small { 12.5 } else { 14. }),
                                    )
                                    .clicked()
                                {
                                    self.tool = tool;
                                    self.netz_ruhig();
                                    self.item = 0;
                                    self.placing = false;
                                    self.edge_from = None;
                                    self.drag = None;
                                    self.original_view = false;
                                    self.excavation =
                                        matches!(tool, Tool::Pit | Tool::Phases | Tool::Proof)
                                            && !self.params.pit.is_empty();
                                    self.phase = if tool == Tool::Layers {
                                        self.current.bills.last().map_or(0, |b| b.phase)
                                    } else if tool == Tool::Phases {
                                        self.current.bills.first().map_or(0, |b| b.phase)
                                    } else {
                                        0
                                    };
                                }
                            }
                        });
                    },
                );
                ui.separator();
                if self.tool == Tool::Layers && !self.review {
                    ui.horizontal_wrapped(|ui| {
                        ui.strong("Baugrund · interpoliert");
                        ui.label(format!("{} Bohrungen", self.params.bores.len()));
                        if ui.button("Einpassen").clicked() {
                            self.camera = Default::default();
                        }
                    });
                } else {
                    ui.add_enabled_ui(self.drawing.is_none(), |ui| {
                        ui.horizontal_wrapped(|ui| {
                            self.netz_leiste(ui);
                            if ui.selectable_label(self.original_view, "Vorher").clicked() {
                                self.original_view = true;
                            }
                            if ui
                                .selectable_label(
                                    !self.original_view && !self.excavation,
                                    "Endgelände",
                                )
                                .clicked()
                            {
                                self.original_view = false;
                                self.excavation = false;
                            }
                            if self.current.dig.is_some()
                                && ui
                                    .selectable_label(
                                        !self.original_view && self.excavation,
                                        "Aushub",
                                    )
                                    .clicked()
                            {
                                self.excavation = true;
                                self.original_view = false;
                            }
                            if self.excavation
                                && !self.original_view
                                && self.current.bills.len() > 1
                            {
                                for b in &self.current.bills {
                                    if ui
                                        .selectable_label(
                                            self.phase == b.phase,
                                            format!("Phase {}", b.phase),
                                        )
                                        .clicked()
                                    {
                                        self.phase = b.phase;
                                        if matches!(self.tool, Tool::Pit | Tool::Proof) {
                                            self.item = self
                                                .params
                                                .pit
                                                .iter()
                                                .position(|q| q.phase == b.phase)
                                                .unwrap_or(0);
                                        }
                                    }
                                }
                            }
                            if self.original_view || !self.excavation {
                                ui.checkbox(&mut self.grid, "Dreiecksnetz");
                            }
                            if ui.button("Einpassen").clicked() {
                                self.camera = Default::default();
                                self.netz.plan = super::ansicht::Orbit::lageplan();
                            }
                            self.netz_leiste_ende(ui);
                        });
                    });
                }
                if self.zeigt_profil() {
                    egui::TopBottomPanel::bottom("Geländeprofil")
                        .exact_height(if small { 128. } else { 178. })
                        .frame(egui::Frame::NONE.inner_margin(egui::Margin {
                            top: 8,
                            ..Default::default()
                        }))
                        .show_inside(ui, |ui| self.profilbild(ui));
                }
                let interactive = !self.discard && !self.review && !self.original_view;
                self.viewport(ui, interactive);
            });
        if let Some(vor) = std::mem::take(&mut self.netz_tasten) {
            self.schritt(vor);
        }
        if self.params != prev {
            let phasen = self.params.phasen();
            self.params.flows.retain(|id, _| phasen.contains(id));
            self.recalc();
            c.request_repaint();
        }
        self.schritt_merken(c);
        if self.exit {
            c.request_repaint();
        }
    }
}
