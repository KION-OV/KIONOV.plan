//! Gebäudeansicht und Änderungen an Geschossen. Bearbeitungswerte bleiben
//! Vorschau, bis die komplette Operation inklusive Folgeebenen bestätigt ist.
use crate::{
    app::*,
    bedienung::key,
    detail::Book,
    detail_ui::button,
    gebaeude::{elevation, Datum, House, Plane},
    inspektor::field,
    kern::*,
    platte,
    querschnitt::Axis,
    symbol::icon,
};
use eframe::egui::*;

pub(crate) mod aufbau;
mod stempel;
pub struct Bau {
    pub(crate) ausbau: Option<Box<crate::baukoerper::ausbau::Editor>>,
    settings: aufbau::Settings,
    pub gap: f32,
    pub cap: bool,
    pub inputs: Option<Edit>,
    pub outline: bool,
    pub(crate) order: crate::stapel::dialog::Editor,
}
impl Default for Bau {
    fn default() -> Self {
        Self {
            ausbau: Default::default(),
            settings: Default::default(),
            gap: 0.,
            cap: true,
            inputs: None,
            outline: true,
            order: Default::default(),
        }
    }
}
#[derive(Clone, PartialEq, Debug)]
pub struct Edit {
    pub datum: Datum,
    pub height: f64,
    pub thick: f64,
    pub roof: f64,
    pub ring: Vec<Pt>,
    pub cap: Vec<Pt>,
    /// BIM-04: Holzbalkendecke der aktiven Geschossplatte.
    pub holz: Option<crate::platte::balken::Balkenlage>,
}
impl Edit {
    pub fn from(h: &House) -> Self {
        let f = &h.levels[h.active];
        Self {
            datum: h.datum.clone(),
            height: f.clear,
            thick: f.plate.slab,
            roof: h.roof.slab,
            ring: f.plate.outline.clone(),
            cap: h.roof.outline.clone(),
            holz: f.plate.holz,
        }
    }
}
pub struct Revision {
    pub doc: Doc,
    pub book: Book,
    pub walls: usize,
    pub follows: Vec<String>,
}
fn m(v: f64) -> String {
    format!("{v:.3} m").replace('.', ",")
}
pub fn revise(doc: &Doc, book: &Book, e: &Edit) -> Result<Revision, String> {
    revise_layers(doc,book,e,None,false)
}
pub(crate) fn revise_layers(doc:&Doc, book:&Book,e:&Edit,layers:Option<[f64;3]>, fixed_floor:bool) -> Result<Revision,String> {
    let initial = doc;
    let mut doc = doc.clone();
    let mut b = book.clone();
    let h = b.house.as_mut().ok_or("Gebäudemodell fehlt.")?;
    let ix = h.active;
    let old = h.clone();
    e.datum.validate(h.levels.len())?;
    h.datum = e.datum.clone();
    let changed = (old.levels[ix].clear - e.height).abs() > 1e-7;
    let mut count = if changed {
        h.resize(&mut doc, ix, e.height)?
    } else {
        0
    };
    if let Some([finish, screed, impact]) = layers {
        if ![finish,screed,impact].iter().all(|v| v.is_finite() && *v >= 0.) {
            return Err("Ungültige Schichtdicke.".into());
        }
        let plate = &mut h.levels[ix].plate;
        plate.top = finish;
        plate.screed = screed;
        plate.finish = finish + screed + impact;
    }
    h.levels[ix].plate.slab = e.thick;
    h.levels[ix].plate.holzbalken(e.holz); // BIM-04
    h.levels[ix].plate.outline = e.ring.clone();
    h.roof.slab = e.roof;
    h.roof.outline = e.cap.clone();
    let mut follows = Vec::new();
    if fixed_floor {
        if ix == 0 || layers.is_none() {
            return Err("Fester Fertigfußboden erfordert eine Geschossdecke.".into());
        }
        let lower = ix - 1;
        let delta = h.levels[ix].plate.depth() - old.levels[ix].plate.depth();
        let clear = old.levels[lower].clear - delta;
        if delta.abs() > 1e-9 {
            for w in h.doc(&doc, lower).items.iter().filter(|w| w.kind == Kind::Wall) {
                let full = (w.height - old.levels[lower].clear).abs() < 1e-5;
                if !full && w.height >= clear - 1e-5 {
                    return Err(format!("Wand {} trifft die abgesenkte Decke. Höhe prüfen.", w.id));
                }
            }
            let n = h.resize(&mut doc, lower, clear)?;
            count += n;
            b.types.sync(&doc, Some(h));
            follows.push(format!("{} · lichte Höhe {} → {} · {n} Wände", h.name(lower),
                m(old.levels[lower].clear), m(clear)));
        }
    }
    h.check(&doc)?;
    if h.datum != old.datum {
        if h.datum.ground != old.datum.ground {
            follows.push(format!(
                "Neuer EG-Bezug an Stelle von {}",
                old.name(h.datum.ground)
            ));
        }
        for j in 0..h.levels.len() {
            if h.name(j) != old.name(j) {
                follows.push(format!("{} → {}", old.name(j), h.name(j)));
            }
        }
    }
    for p in &h.datum.planes {
        if let Some(prev) = old.datum.planes.iter().find(|q| q.label == p.label) {
            if prev != p || (old.plane_z(prev) - h.plane_z(p)).abs() > 0.00001 {
                follows.push(format!(
                    "{}   {} → {}",
                    p.label,
                    elevation(old.plane_z(prev)),
                    elevation(h.plane_z(p))
                ));
            }
        } else {
            follows.push(format!("{} neu   {}", p.label, elevation(h.plane_z(p))));
        }
    }
    for p in &old.datum.planes {
        if !h.datum.planes.iter().any(|q| q.label == p.label) {
            follows.push(format!("{} entfällt", p.label));
        }
    }
    if changed {
        follows.push(format!(
            "{count} Wände   {} → {}",
            m(old.levels[ix].clear),
            m(e.height)
        ))
    }
    if old.levels[ix].plate != h.levels[ix].plate {
        follows.push(
            format!("Platte   {:.2} → {:.2} m³", old.net_m3(ix), h.net_m3(ix)).replace('.', ","),
        );
        if ix == 0 {
            follows.push(format!(
                "UK Platte   {}",
                elevation(h.z(0) - h.levels[0].plate.depth())
            ))
        }
    }
    for j in 0..h.levels.len() {
        if (h.z(j) - old.z(j)).abs() > 0.00001 {
            follows.push(format!(
                "{}   {} → {}",
                h.name(j),
                elevation(old.z(j)),
                elevation(h.z(j))
            ))
        }
    }
    for s in &h.stairs {
        if (s.rise(h) - s.rise(&old)).abs() > 1e-8 {
            follows.push(
                format!(
                    "{}   ·   {:.1} → {:.1} mm je Stufe",
                    s.kennung().wort(),
                    s.rise(&old) * 1000.,
                    s.rise(h) * 1000.
                )
                .replace('.', ","),
            );
        }
        if (s.air(h) - s.air(&old)).abs() > 1e-8 {
            follows.push(
                format!("Unter der Decke   {:.3} → {:.3} m", s.air(&old), s.air(h))
                    .replace('.', ","),
            );
        }
    }
    if old.roof.outline != h.roof.outline {
        follows.push(
            format!("Dachfläche   {:.2} m²", platte::flaeche(&h.roof.outline)).replace('.', ","),
        )
    }
    if (h.top() - old.top()).abs() > 0.00001 {
        follows.push(format!(
            "Dach   {} → {}",
            elevation(old.top()),
            elevation(h.top())
        ))
    }
    let top = h.levels.len() - 1;
    let rise = h.levels[top].clear + h.roof.depth() - old.levels[top].clear - old.roof.depth();
    if rise.abs() > 1e-8 {
        for v in b.volumes.bodies.iter_mut().filter(|v| v.gable.is_some()) {
            v.z += rise;
            follows.push(format!(
                "{} · Traufe und First um {} verschoben",
                v.label,
                m(rise)
            ));
        }
        b.volumes.validate_levels(&b)?;
    }
    crate::schichten::kopf::check(initial, book, &doc, &b, Some(&mut follows))?;
    Ok(Revision {
        doc,
        book: b,
        walls: count,
        follows,
    })
}
fn height_settings(ui: &mut Ui, house: &House, e: &mut Edit) {
    let ix = house.active;
    let label = house.name(ix);
    ui.push_id(("Hoehenbezug",ix),|ui|{
        ui.collapsing(bold("Geschoss und Bezugsebenen",13.).color(TEAL),|ui|{
            let mut custom=e.datum.names.get(&ix).cloned().unwrap_or_default();
            ui.label(txt("Geschossname"));
            let field=ui.add(TextEdit::singleline(&mut custom).hint_text(&label).char_limit(24).desired_width(f32::INFINITY));
            if field.changed(){
                if custom.is_empty(){e.datum.names.remove(&ix);}else{e.datum.names.insert(ix,custom);}
            }
            ui.add_space(3.);
            if e.datum.ground==ix{
                ui.label(bold("Das ist das Erdgeschoss",13.).color(TEAL));
            }else if ui.button("Diese Ebene als EG festlegen").on_hover_text("Die Geschosse darunter werden zu Untergeschossen. Maße und Kennungen der Bauteile bleiben erhalten.").clicked(){
                e.datum.ground=ix;
            }
            ui.horizontal(|ui|{
                ui.label(txt("OK FFB EG"));
                ui.add(DragValue::new(&mut e.datum.offset).speed(0.005).fixed_decimals(3).suffix(" m").range(-10_000.0..=10_000.0));
            });
            ui.label(txt("Gemessen ab Projektnull. Die Höhe des EG bleibt bei Änderungen im Keller fest."));
            ui.separator();
            let mut remove=None;
            let labels:Vec<_>=(0..house.levels.len()).map(|i|e.datum.label(i,0,false)).collect();
            for (j,p) in e.datum.planes.iter_mut().enumerate(){
                ui.push_id(("Bezugsebene",j),|ui|{
                    ui.horizontal(|ui|{
                        ui.add(TextEdit::singleline(&mut p.label).desired_width((ui.available_width()-62.).max(60.)).char_limit(36));
                        if ui.small_button("Lösen").on_hover_text("Bezugsebene im Entwurf entfernen").clicked(){remove=Some(j)}
                    });
                    ui.horizontal(|ui|{
                        ComboBox::from_id_salt("Hoehenanker").width(110.)
                            .selected_text(p.anchor.and_then(|k|labels.get(k)).map_or("Projekt",String::as_str))
                            .show_ui(ui,|ui|{
                                ui.selectable_value(&mut p.anchor,None,"Projektnull");
                                for (i,t) in labels.iter().enumerate(){
                                    ui.selectable_value(&mut p.anchor,Some(i),t);
                                }
                            });
                        ui.add(DragValue::new(&mut p.offset).speed(0.005).fixed_decimals(3).range(-100_000.0..=100_000.0).suffix(" m"));
                    });
                    if let Some(old)=house.datum.planes.get(j){
                        ui.label(txt(format!("Im Modell   {}",elevation(house.plane_z(old)))));
                    }
                    ui.separator();
                });
            }
            if let Some(j)=remove{e.datum.planes.remove(j);}
            if ui.button("+ Bezugsebene").clicked(){
                let name=(1..).map(|k|format!("Bezug {k}")).find(|t|!e.datum.planes.iter().any(|p|&p.label==t)).unwrap();
                e.datum.planes.push(Plane{label:name,anchor:Some(ix),offset:0.});
            }
        });
    });
}
fn head(ui: &mut Ui, a: &str, b: &str) {
    ui.horizontal(|ui| {
        ui.label(bold(a, 14.));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(txt(b));
        });
    });
}
fn mm(ui: &mut Ui, label: &str, v: &mut f64) {
    ui.label(txt(label));
    let mut t = *v * 1000.;
    if ui
        .add_sized(
            [ui.available_width(), 29.],
            DragValue::new(&mut t)
                .range(120.0..=350.0)
                .speed(1.)
                .suffix(" mm"),
        )
        .changed()
    {
        *v = t.round() / 1000.
    }
}
fn plan_stamp(ui: &mut Ui, pts: &[Pt], doc: &Doc, height: f32, h: &House) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    if !ui.is_rect_visible(r) {
        return;
    }
    let pen = ui.painter_at(r);
    pen.rect_filled(r, 5, PAPER);
    let cached = stempel::cached(ui.ctx(), doc, pts, r.size());
    let (center, scale) = if let Some((c, k, _)) = &cached {
        (*c, *k)
    } else {
        let mut min = Pt::new(f64::INFINITY, f64::INFINITY);
        let mut max = Pt::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
        for p in pts.iter().copied().chain(
            doc.items
                .iter()
                .filter(|i| i.kind == Kind::Wall)
                .flat_map(|i| [i.a, i.b]),
        ) {
            min.x = min.x.min(p.x);
            min.y = min.y.min(p.y);
            max.x = max.x.max(p.x);
            max.y = max.y.max(p.y);
        }
        let scale = ((r.width() - 16.) / (max.x - min.x).max(0.1) as f32)
            .min((r.height() - 14.) / (max.y - min.y).max(0.1) as f32);
        ((min + max) * 0.5, scale)
    };
    let at = |q: Pt| r.center() + vec2((q.x - center.x) as f32, (q.y - center.y) as f32) * scale;
    for t in platte::dreiecke(pts) {
        pen.add(Shape::convex_polygon(
            t.into_iter().map(at).collect(),
            SOFT,
            Stroke::NONE,
        ));
    }
    if let Some((_, _, stamp)) = cached {
        pen.image(
            stamp.id(),
            r,
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            Color32::WHITE,
        );
    } else {
        for wall in doc.items.iter().filter(|i| i.kind == Kind::Wall) {
            pen.line_segment([at(wall.a), at(wall.b)], Stroke::new(1.1f32, SUB));
        }
    }
    pen.add(Shape::closed_line(
        pts.iter().copied().map(at).collect(),
        Stroke::new(1.6f32, TEAL),
    ));
    for s in h.treppen_in(h.active) {
        let (a, b) = s.hole();
        pen.rect(
            Rect::from_two_pos(at(a), at(b)),
            0,
            WHITE,
            Stroke::new(1.2f32, TEAL),
            StrokeKind::Middle,
        );
    }
    for p in pts {
        pen.circle_filled(at(*p), 2., TEAL);
    }
}
impl Plan {
    pub fn create_building(&mut self, copy: Option<bool>) -> Result<(), String> {
        self.floor_change_ready()?;
        let mut book = self.book.clone();
        let init = book.house.is_none();
        if init {
            // BIM-47: Ein Wintergarten hat eigene Platte und eigenes Dach.
            let ohne = crate::vorbau::ohne_vorbau(&self.doc, &book);
            let mut h = House::new(&ohne)?;
            // BIM-48: Neben einer Bogenwand folgt die Plattenkante dem Bogen.
            for p in [&mut h.levels[0].plate, &mut h.roof] {
                p.outline = crate::baukoerper::wandform::rand::gebogen(&ohne, &book, std::mem::take(&mut p.outline));
            }
            if let Some(first) = book.walls.values().next() {
                if book
                    .walls
                    .values()
                    .any(|s| (11..=14).any(|k| s.get(k) != first.get(k)))
                {
                    return Err("Bodenaufbauten der Wände unterscheiden sich. Zuerst eine gemeinsame Variante festlegen.".into());
                }
                h.levels[0].plate.assign(first);
            }
            book.house = Some(h);
            book.section
                .get_or_insert_with(|| Axis::middle(&self.doc, false));
        }
        let h = book.house.as_mut().unwrap();
        if let Some(copy) = copy {
            let von = h.levels.len() - 1;
            let source = h.doc(&self.doc, von).clone();
            h.add(&self.doc, copy)?;
            if copy {
                let mut nummern = std::collections::HashMap::new(); // BIM-35
                for (i, j) in source
                    .items
                    .iter()
                    .zip(&h.levels.last().unwrap().plan.items)
                {
                    nummern.insert(i.id, j.id);
                    book.types.copy(i.id, j.id);
                    book.oeffnungen.kopieren(i.id, j.id); // BIM-14
                    book.freiraeume.kopieren(i.id, j.id); // DET-02
                    if let Some(s) = book.walls.get(&i.id).cloned() {
                        book.walls.insert(j.id, s);
                    }
                    if let Some(s) = book.windows.get(&i.id).cloned() {
                        book.windows.insert(j.id, s);
                    }
                }
                crate::raumtypen::kopie::geschoss(&mut book, von, von + 1, &nummern);
            }
        }
        let h = book.house.as_ref().unwrap();
        h.check(&self.doc)?;
        let ix = h.levels.len() - 1;
        self.try_commit_all(self.doc.clone(), book, false)?;
        self.switch_floor(ix);
        self.height = self.current_height();
        self.bau.gap = 1.15;
        self.bau.cap = true;
        self.tool(Tool::Select);
        self.perspective = true;
        self.ng.agenda = false;
        Ok(())
    }
    pub fn level_picker(&mut self, ui: &mut Ui) {
        let Some(h) = &self.book.house else {
            if ui
                .button("Gebäude anlegen")
                .on_hover_text("Platten aus geschlossenen Außenwandachsen ableiten")
                .clicked()
            {
                if let Err(e) = self.create_building(None) {
                    self.note(e, true)
                }
            }
            return;
        };
        let mut ix = h.active;
        ComboBox::from_id_salt("geschosswahl")
            .selected_text(bold(h.name(h.active), 13.).color(TEAL))
            .width(82.)
            .show_ui(ui, |ui| {
                for j in (0..h.levels.len()).rev() {
                    ui.selectable_value(
                        &mut ix,
                        j,
                        format!("{}    {}", h.name(j), elevation(h.z(j))),
                    );
                }
            });
        if ix != h.active {
            self.switch_floor(ix);
        }
    }
    pub fn apply_revision(&mut self, c: &Context, d: Revision, with_ai: bool) {
        let h = d.book.house.as_ref().unwrap();
        let ix = h.active;
        let target = if d.walls > 0 {
            (ix + 1).min(h.levels.len() - 1)
        } else {
            ix
        };
        if let Err(e) = self.try_commit_all(d.doc, d.book, false) {
            self.note(e, true);
            return;
        }
        self.height = self.current_height();
        self.bau.inputs = None;
        if with_ai {
            match self.auto_plate(c, target) {
                Ok(id) => self.note(
                    format!(
                        "Geändert. Die KI bearbeitet den Anschluss an Wand {id} im {}.",
                        self.book.level_name(target)
                    ),
                    false,
                ),
                Err(e) => self.note(format!("Änderung übernommen. KI-Auftrag offen. {e}"), true),
            }
        } else {
            self.note(
                "Gebäudestand übernommen. Strg+Z nimmt die Änderung zurück.",
                false,
            )
        }
    }
    fn level_sidebar(&mut self, ui: &mut Ui, c: &Context) {
        let h = self.book.house.as_ref().unwrap();
        let ix = h.active;
        let f = &h.levels[ix];
        let mut next = ix;
        head(ui, "Geschosse", "OK Fertigfußboden");
        if ui.link("Geschosse anordnen …").clicked() {
            self.edit_stack();
            return;
        }
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 25.), Sense::hover());
        let pen = ui.painter();
        pen.text(
            r.left_center() + vec2(12., 0.),
            Align2::LEFT_CENTER,
            "Dachplatte",
            sem(12.),
            SUB,
        );
        pen.text(
            r.right_center() - vec2(11., 0.),
            Align2::RIGHT_CENTER,
            elevation(h.top()),
            sem(12.),
            SUB,
        );
        ScrollArea::vertical()
            .id_salt(("Geschosse", ix))
            .max_height(218.)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                for j in (0..h.levels.len()).rev() {
                    let (r, resp) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 36.), Sense::click());
                    let pen = ui.painter();
                    let on = ix == j;
                    let ink = if on { TEAL } else { INK };
                    pen.rect_filled(
                        r,
                        5,
                        if on {
                            SOFT
                        } else if resp.hovered() {
                            EDGE
                        } else {
                            PAPER
                        },
                    );
                    let a = r.left_center() + vec2(19., 0.);
                    for k in -1..=1 {
                        let u = a + vec2(0., k as f32 * 4.);
                        pen.line_segment(
                            [u - vec2(7., 0.), u + vec2(7., 0.)],
                            Stroke::new(if k == 1 { 2f32 } else { 1f32 }, ink),
                        );
                    }
                    pen.text(
                        a + vec2(20., 0.),
                        Align2::LEFT_CENTER,
                        h.name(j),
                        sem(14.),
                        ink,
                    );
                    pen.text(
                        r.right_center() - vec2(11., 0.),
                        Align2::RIGHT_CENTER,
                        elevation(h.z(j)),
                        sem(13.),
                        ink,
                    );
                    if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        next = j
                    }
                }
            });
        if next != ix {
            self.switch_floor(next);
            return;
        }
        ui.add_space(4.);
        ui.separator();
        let initial = Edit::from(h);
        let mut e = self.bau.inputs.clone().unwrap_or_else(|| initial.clone());
        height_settings(ui, h, &mut e);
        head(
            ui,
            &format!("{}   /   Höhen", h.name(ix)),
            "Wände bis UK Decke",
        );
        ui.columns(2, |col| {
            field(&mut col[0], "Lichte Höhe", &mut e.height, 0.5..=100., false);
            mm(
                &mut col[1],
                if ix == 0 {
                    "Bodenplatte"
                } else {
                    "Deckenplatte"
                },
                &mut e.thick,
            );
        });
        ui.horizontal_wrapped(|ui| {
            if ui.link(bold("+ 15 cm", 12.).color(TEAL)).clicked() {
                e.height = (e.height * 1000. + 150.).round() / 1000.;
            }
            if ui.link(bold("− 15 cm", 12.).color(TEAL)).clicked() {
                e.height = (e.height * 1000. - 150.).round() / 1000.;
            }
            if ix + 1 == h.levels.len() {
                ui.label(txt("Dach"));
                let mut value = e.roof * 1000.;
                if ui
                    .add(
                        DragValue::new(&mut value)
                            .range(120.0..=350.0)
                            .speed(1.)
                            .suffix(" mm"),
                    )
                    .changed()
                {
                    e.roof = value.round() / 1000.;
                }
            }
        });
        let plate = &f.plate;
        let changed = e != initial;
        if changed {
            self.bau.inputs = Some(e.clone());
            match revise(&self.doc, &self.book, &e) {
                Err(msg) => {
                    ui.label(bold(msg, 13.).color(RED));
                }
                Ok(change) => {
                    ui.label(bold("Folgeänderungen", 13.).color(TEAL));
                    for line in &change.follows {
                        ui.label(txt(line));
                    }
                    let mut apply = false;
                    let mut ai = false;
                    ui.horizontal(|ui|{
                        let w=(ui.available_width()-9.)/2.;
                        apply=button(ui,w,"Übernehmen",false).clicked();
                        ai=button(ui,w,"Mit KI-Variante",true).on_hover_text("Höhen übernehmen und anschließend eine Variante für den betroffenen Bodenaufbau zur Prüfung vorbereiten").clicked();
                    });
                    if apply || ai {
                        self.apply_revision(c, change, ai);
                        return;
                    }
                }
            }
            if ui.link("Eingaben zurücksetzen").clicked() {
                self.bau.inputs = None
            }
        } else {
            self.bau.inputs = None;
            if ix + 1 < h.levels.len() {
                ui.label(txt(format!(
                    "Geschosshöhe   {}   ·   Decke mit Aufbau   {:.0} mm",
                    m(h.z(ix + 1) - h.z(ix)),
                    h.levels[ix + 1].plate.depth() * 1000.
                )));
            }
        }
        ui.add_space(3.);
        ui.separator();
        head(
            ui,
            if ix == 0 {
                "Bodenplatte"
            } else {
                "Geschossdecke"
            },
            &format!("{} Eckpunkte", e.ring.len()),
        );
        let mut stats = plate.clone();
        stats.slab = e.thick;
        stats.outline = e.ring.clone();
        ui.horizontal(|ui| {
            ui.allocate_ui(vec2(112., 85.), |ui| {
                plan_stamp(ui, &e.ring, &self.doc, 85., h);
            });
            ui.vertical(|ui| {
                ui.label(bold(
                    format!("{:.2} m²", platte::flaeche(&e.ring) - h.cut_area(ix))
                        .replace('.', ","),
                    16.,
                ));
                ui.label(txt(format!(
                    "{:.2} m³ Beton",
                    stats.volume() - h.cut_area(ix) * e.thick
                )
                .replace('.', ",")));
                ui.label(txt(format!("Aufbau   {:.0} mm", plate.finish * 1000.)));
            });
        });
        if h.cut_area(ix) > 0. {
            ui.label(txt(format!(
                "Treppenöffnung   −{:.2} m² bereits abgezogen",
                h.cut_area(ix)
            )
            .replace('.', ",")));
        }
        let mut rebuild = false;
        let mut modify = false;
        CollapsingHeader::new("Kontur und Eckpunkte").id_salt(("Kontur",ix)).show(ui,|ui|{
            ui.label(txt("Die Kontur bleibt beim Verschieben einer Wand erhalten. Hier kannst du sie neu aus den Außenachsen ableiten."));
            if ui.button("Kontur aus Wandachsen").clicked(){rebuild=true}
            if ix==h.levels.len()-1&&ui.button("Diese Kontur für das Dach").clicked(){e.cap=e.ring.clone();modify=true}
            ui.label(txt("Punkte in Metern   ·   X und Y"));
            for (j,p) in e.ring.iter_mut().enumerate(){
                ui.horizontal(|ui|{
                    ui.label(txt(format!("{:02}",j+1)));
                    for t in [&mut p.x,&mut p.y]{
                        modify|=ui.add_sized(vec2(85.,26.),DragValue::new(t).fixed_decimals(3).speed(0.01).range(-100000.0..=100000.0)).changed();
                    }
                });
            }
        });
        if rebuild {
            match crate::baukoerper::wandform::rand::umriss(&crate::vorbau::ohne_vorbau(&self.doc, &self.book), &self.book) {
                Ok(pts) => {
                    e.ring = pts;
                    modify = true
                }
                Err(msg) => self.note(msg, true),
            }
        }
        if modify {
            self.bau.inputs = Some(e);
            c.request_repaint()
        }
        ui.separator();
        head(
            ui,
            "Anschluss",
            if ix > 0 {
                "D05   ·   Deckenrand"
            } else {
                "D04   ·   Sockel"
            },
        );
        // Die fachliche Suche berechnet einen Gebäudeschnitt. Sie ist nur beim Öffnen
        // nötig, nicht für jedes Bewegungsbild der 3D-Ansicht.
        if self.doc.items.iter().any(|i| i.kind == Kind::Wall) {
            ui.label(txt(
                "Eine Änderung am Bodenaufbau gilt für die ganze Platte.",
            ));
            if button(
                ui,
                ui.available_width(),
                "Aufbau von Hand bearbeiten",
                false,
            )
            .clicked()
            {
                if let Some(id) = self.plate_wall(ix) {
                    self.open_detail(id)
                } else {
                    self.note("Für den Anschluss fehlt eine passende Wand.", true)
                }
            }
        } else {
            ui.label(txt("Zeichne eine Außenwand für die Detailansicht."));
        }
    }

    pub fn house_mode(&self) -> bool {
        self.perspective
            && self.book.house.is_some()
            && self.proposal.is_none()
            && !self.ng.open
            && !self.section.open
    }
    pub fn building_ui(&mut self, c: &Context) {
        let toolbar = || {
            Frame::new()
                .fill(WHITE)
                .stroke(Stroke::new(1f32, EDGE))
                .inner_margin(Margin::symmetric(16, 0))
        };
        TopBottomPanel::top("Hausleiste")
            .exact_height(40.)
            .frame(toolbar())
            .show(c, |ui| {
                ui.horizontal_centered(|ui| {
                    self.ausbau_ui(ui, c);
                    ui.menu_button(bold("Geschosse", 13.), |ui| {
                        if ui.button("Geschosse anordnen …").clicked() {
                            ui.close_menu();
                            self.edit_stack();
                        }
                        ui.separator();
                        if let Some(level) = self.restorable_floor() {
                            if ui.button(format!("{level} wiederherstellen")).clicked() {
                                ui.close_menu();
                                match self.floor_change_ready() {
                                    Ok(()) => self.history(false),
                                    Err(msg) => self.note(msg, true),
                                }
                            }
                            ui.separator();
                        }
                        for (title, copy) in [
                            ("Obersten Grundriss kopieren", true),
                            ("Leere Ebene mit Platte", false),
                        ] {
                            if ui.button(title).clicked() {
                                ui.close_menu();
                                if let Err(msg) = self.create_building(Some(copy)) {
                                    self.note(msg, true)
                                }
                            }
                        }
                        let upper = self
                            .book
                            .house
                            .as_ref()
                            .map_or(0, |h| h.levels.len().saturating_sub(1));
                        if upper > 0 {
                            ui.separator();
                            let label = format!("{} löschen …", self.book.level_name(upper));
                            if ui
                                .button(RichText::new(label).color(RED))
                                .on_hover_text("Oberstes Geschoss. Änderungen zuerst prüfen.")
                                .clicked()
                            {
                                ui.close_menu();
                                self.remove_floor = true;
                            }
                        }
                    });
                    ui.separator();
                    let mut gap = self.bau.gap;
                    if key(
                        ui,
                        106.,
                        32.,
                        "cube",
                        "Kompakt",
                        gap == 0. && !self.view.single,
                        false,
                    )
                    .clicked()
                    {
                        if self.view.single {
                            self.view.overview();
                            self.view.single = false;
                        }
                        gap = 0.
                    }
                    if key(
                        ui,
                        116.,
                        32.,
                        "",
                        "Explodiert",
                        gap > 0. && !self.view.single,
                        false,
                    )
                    .clicked()
                    {
                        if self.view.single {
                            self.view.overview();
                            self.view.single = false;
                        }
                        gap = 1.15
                    }
                    if !self.view.single && ui.available_width() > 660. {
                        ui.add(Slider::new(&mut gap, 0.0..=3.0).show_value(false))
                            .on_hover_text("Zusätzlicher Abstand in der 3D-Ansicht");
                    }
                    if !self.view.single && ui.checkbox(&mut self.bau.cap, "Dach").changed()
                        || gap != self.bau.gap
                    {
                        self.bau.gap = gap;
                        self.view.renderer.invalidate()
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        for redo in [true, false] {
                            ui.add_enabled_ui(
                                if redo {
                                    !self.future.is_empty()
                                } else {
                                    !self.back.is_empty()
                                },
                                |ui| {
                                    if key(
                                        ui,
                                        31.,
                                        32.,
                                        if redo { "redo" } else { "undo" },
                                        "",
                                        false,
                                        false,
                                    )
                                    .clicked()
                                    {
                                        self.history(redo)
                                    }
                                },
                            );
                        }
                    });
                });
            });
        if self.book.house.is_none() {
            return;
        }
        if self.live.open {
            self.live_bar(c);
        } else {
        TopBottomPanel::bottom("Geschossauftrag").exact_height(50.).frame(toolbar()).show(c,|ui|{
            ui.horizontal_centered(|ui|{
                let r=ui.allocate_space(vec2(24.,30.)).1;
                icon(ui.painter(),r.center(),"ai",TEAL);
                if ui.button("Agenten").clicked() { self.live.open=true; }
                ui.add_space(6.);
                if let Some(w)=&self.ng.busy{
                    ui.spinner();ui.label(bold(format!("{}    ·    {}    ·    {} s",self.book.level_name(self.book.level(w.id)),w.original.base.title(),w.start.elapsed().as_secs()),13.).color(TEAL));
if ui.available_width()>474.{                    ui.label(txt("Du kannst weiterzeichnen."));}
                    ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                        if button(ui,173.,"Im Grundriss weiter",true).clicked(){self.perspective=false}
                    });
                }else if !self.ng.drafts.is_empty(){
                    ui.label(bold(format!("{} Entwurf offen",self.ng.drafts.len()),13.).color(TEAL));
                    ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                        if button(ui,179.,"Änderungen prüfen",true).clicked(){self.ng.agenda=true;}
                    });
                }else{
                    let h=self.book.house.as_ref().unwrap();
                    let ix=(h.active+1).min(h.levels.len()-1);
                    let p=&h.levels[ix].plate;
                    let a=((p.finish-p.screed-p.top)*1000.).round();
                    let b=(p.screed*1000.).round();
if ui.available_width()>812.{                    ui.label(txt(format!("{}    /    Variante für {}    ·    Trittschall {:.0} mm    ·    Estrich {:.0} mm",h.name(ix),if ix>0{"Deckenrand"}else{"Bodenplatte"},if a>95.{a-5.}else{a+5.},if b>95.{b-5.}else{b+5.})));}else if ui.available_width()>466.{ui.label(txt(format!("{}  ·  {}",h.name(ix),if ix>0{"Deckenrand"}else{"Bodenplatte"})));}
                    ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                        if button(ui,188.,"Parallel ausarbeiten",true).on_hover_text("Vorschlag für den übernommenen Modellstand anfordern").clicked(){
                            if let Err(e)=self.auto_plate(c,ix){self.note(e,true)}
                        }
                        if ui.available_width()>97. && button(ui,96.,"Manuell",false).on_hover_text("Den gleichen Anschluss selbst bearbeiten").clicked(){
                            if let Some(id)=self.plate_wall(ix){self.open_detail(id)}else{self.note("Für den Anschluss fehlt eine passende Wand.",true)}
                        }
                    });
                }
            });
        });
        }
        crate::raum::messfenster::mark("Werkzeugleisten");
        if self.inspector_open(c) {
            (if self.rahmen.cae.dock.eigenschaften_links{SidePanel::left("Hausdaten")}else{SidePanel::right("Hausdaten")})
                .resizable(true)
                .default_width(if c.screen_rect().width()<1200. {304.} else {340.})
                .width_range(286. ..=(c.screen_rect().width()*0.35).clamp(304.,580.))
                .frame(
                    Frame::new()
                        .fill(WHITE)
                        .stroke(Stroke::new(1f32, EDGE))
                        .inner_margin(Margin::symmetric(14, 12)),
                )
                .show(c, |ui| {
                    if self.ng.agenda {
                        self.tasks(ui);
                        return;
                    }
                    if self.tool == Tool::Select && self.sel.is_none()
                        && self.bau.inputs.is_none() && !self.group_active()
                        && self.cabinet_inspector(ui) {
                        return;
                    }
                    ScrollArea::vertical()
                        .id_salt(("Geschosse", self.book.index(), self.sel))
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            if self.sel.is_some()
                                && self.edit.is_some()
                                && self.bau.inputs.is_none()
                            {
                                let pending = self
                                    .edit
                                    .as_ref()
                                    .is_some_and(|i| crate::app::find(&self.doc, i.id) != Some(i));
                                ui.horizontal(|ui| {
                                    if ui
                                        .add_enabled(!pending, Button::new("‹ Geschosse"))
                                        .on_disabled_hover_text(
                                            "Änderung zuerst anwenden oder zurücksetzen.",
                                        )
                                        .clicked()
                                    {
                                        self.select(None);
                                    }
                                    ui.label(txt(self.book.level_name(self.book.index())));
                                });
                                if self.sel.is_some() {
                                    ui.add_space(8.);
                                    self.inspector(ui);
                                    ui.separator();
                                    ui.label(txt("Die Maße gelten für Grundriss, Schnitt und 3D."));
                                    if ui
                                        .add_enabled(
                                            !pending,
                                            Button::new("Im Grundriss bearbeiten"),
                                        )
                                        .clicked()
                                    {
                                        if let Some(id) = self.sel {
                                            self.run_entry_action(crate::einstieg::Action::Focus(
                                                self.book.index(),
                                                id,
                                            ))
                                        }
                                    }
                                }
                            } else if self.bau.inputs.is_some() || !self.hill_panel(ui) {
                                self.level_sidebar(ui, c);
                            }
                        });
                });
        }
        crate::raum::messfenster::mark("Geschosse");
        self.kennzahlenzeilen(c); // LIVE-01
        self.auswertung(c);
        CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(PAPER)
                    .inner_margin(Margin::symmetric(15, 9)),
            )
            .show(c, |ui| {
                let h = self.book.house.as_ref().unwrap();
                ui.horizontal(|ui| {
                    ui.label(bold("Gebäudemodell", 17.));
                    ui.label(bold(h.name(h.active), 13.).color(TEAL));
                    if ui.available_width() > 212. {
                        ui.label(txt(format!("   /   OK FFB   {}", elevation(h.z(h.active)))));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.available_width() > 176. {
                            ui.label(txt(format!(
                                "{} Geschosse   ·   {} Platten",
                                h.levels.len(),
                                h.levels.len()
                                    + 1
                                    + self
                                        .book
                                        .solids
                                        .0
                                        .iter()
                                        .filter(|(k, v)| v.purpose
                                            == crate::profilbau::Purpose::Floor
                                            && !self
                                                .book
                                                .cuts
                                                .0
                                                .values()
                                                .any(|q| q.tool.as_str() == k.as_str()))
                                        .count()
                            )));
                        }
                    });
                });
                let r = ui.available_rect_before_wrap();
                self.area = r;
                self.model(ui, r, true);
                crate::raum::messfenster::mark("Ansicht");
            });
    }
}
