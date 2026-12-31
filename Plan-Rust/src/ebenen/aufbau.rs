//! Vom bestätigten Geschossentwurf zum Haus. Erst die Freigabe ändert den Plan.
use super::*;
use crate::baukoerper::{Body, Kind as Shape};
type R<T> = Result<T, String>;
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Settings {
    ug: f64,
    og: f64,
    pitch: f64,
    edge: f64,
    rotate: bool,
}
impl Settings {
    pub(crate) fn eingabe(&mut self, ui: &mut Ui) {
        let s = self;
        for (label, v, range, suffix) in [
            ("Keller · lichte Höhe", &mut s.ug, 2.1..=5., " m"),
            ("Obergeschoss · lichte Höhe", &mut s.og, 2.1..=5., " m"),
            ("Dachneigung", &mut s.pitch, 5.0..=65., "°"),
            ("Überstand ab Achsrahmen", &mut s.edge, 0.2..=2., " m"),
        ] {
            ui.horizontal_wrapped(|ui| {
                ui.add(DragValue::new(v).range(range).speed(0.01).suffix(suffix));
                ui.label(label);
            });
        }
        ui.checkbox(&mut s.rotate, "First um 90° drehen");
    }
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            ug: 2.55,
            og: 2.70,
            pitch: 30.,
            edge: 0.6,
            rotate: false,
        }
    }
}
pub(crate) fn boundary(w: &Item, ring: &[Pt]) -> bool {
    ring.iter()
        .zip(ring.iter().cycle().skip(1))
        .any(|(&a, &b)| {
            let on = |p: Pt| (p.dist(a) + p.dist(b) - a.dist(b)).abs() < 1e-8;
            on(w.a) && on(w.b)
        })
}
fn slab(b: &Book) -> R<&Body> {
    let [s] = b.volumes.bodies.as_slice() else {
        return Err("Ein einzelner Entwurf mit Bodenplatte ist erforderlich.".into());
    };
    if b.house.is_some()
        || s.kind != Shape::Slab
        || s.label != "Bodenplatte · Entwurf"
        || !s.cuts.is_empty()
        || s.z.abs() > 1e-8
        || s.ix(b) != Some(0)
    {
        return Err("Freie oder bereits bearbeitete Platten separat planen.".into());
    }
    Ok(s)
}
pub(crate) fn prepare(doc: &Doc, b: &Book, s: Settings) -> R<(Doc, Book)> {
    let base = slab(b)?;
    if !(2.1..=5.).contains(&s.ug)
        || !(2.1..=5.).contains(&s.og)
        || !(5.0..=65.).contains(&s.pitch)
        || !(0.2..=2.).contains(&s.edge)
    {
        return Err("Höhen, Dachneigung und Überstand prüfen.".into());
    }
    let mut h = House::new(doc)?;
    let ring = &h.roof.outline;
    if (platte::flaeche(ring) - platte::flaeche(&base.ring)).abs() > 1e-6
        || !crate::gelaende::contains_path(ring, &base.ring)
        || !crate::gelaende::contains_path(&base.ring, ring)
    {
        return Err(
            "Grundriss und Bodenplatte stimmen nicht mehr überein. Außenkontur prüfen.".into(),
        );
    }
    let mut exterior = std::collections::HashSet::new();
    let mut thickness = None;
    for wall in doc
        .items
        .iter()
        .filter(|w| w.kind == Kind::Wall && boundary(w, ring))
    {
        if (wall.height - h.levels[0].clear).abs() > 1e-6 {
            return Err(format!("Außenwand {} erreicht die Decke nicht.", wall.id));
        }
        if thickness.is_some_and(|t: f64| (t - wall.thick).abs() > 1e-6) {
            return Err(
                "Für den durchgehenden Giebel einheitliche Außenwandstärken wählen.".into(),
            );
        }
        thickness = Some(wall.thick);
        exterior.insert(wall.id);
    }
    let thick = thickness.ok_or("Keine geschlossene Außenwand gefunden.")?;
    let mut next = b.clone();
    next.volumes.bodies.clear();
    h.add(doc, true)?;
    h.add(doc, true)?;
    let cellar = h.levels.pop().unwrap();
    h.levels.insert(0, cellar);
    // Die vorhandene Handskizze gehört weiterhin zum Erdgeschoss.
    for vorlage in &mut next.skizzen {
        vorlage.level = 1;
    }
    h.active = 1;
    h.datum.ground = 1;
    h.levels[0].plate.slab = base.depth;
    let mut d = doc.clone();
    for (ix, height) in [(0, s.ug), (2, s.og)] {
        let plan = &mut h.levels[ix].plan;
        let mut keep = std::collections::HashSet::new();
        for (old, new) in doc.items.iter().zip(&plan.items) {
            let outside = exterior.contains(&old.host);
            let copy = match old.kind {
                Kind::Wall => true,
                Kind::Window => ix == 2,
                Kind::Door => !outside,
                _ => false,
            };
            if !copy {
                continue;
            }
            keep.insert(new.id);
            next.types.copy(old.id, new.id);
            if let Some(foot) = b.feet.get(&old.id) { next.feet.insert(new.id, *foot); }
            if let Some(v) = b.walls.get(&old.id) {
                next.walls.insert(new.id, v.clone());
            }
            if let Some(v) = b.windows.get(&old.id) {
                next.windows.insert(new.id, v.clone());
            }
            next.glaswaende.kopieren(old.id, new.id); // BIM-47
            next.oeffnungen.kopieren(old.id, new.id); // DET-05
            next.freiraeume.kopieren(old.id, new.id);
        }
        plan.items.retain(|i| keep.contains(&i.id));
        h.resize(&mut d, ix, height)?;
    }
    h.check(&d)?;
    let outline = &h.roof.outline;
    let mut lo = outline[0];
    let mut hi = lo;
    for p in outline {
        lo.x = lo.x.min(p.x);
        lo.y = lo.y.min(p.y);
        hi.x = hi.x.max(p.x);
        hi.y = hi.y.max(p.y)
    }
    let a = lo - Pt::new(s.edge, s.edge);
    let c = hi + Pt::new(s.edge, s.edge);
    let deck = h.roof.depth();
    next.house = Some(h);
    next.identity = b
        .identity
        .reordered(doc, b, &d, &next, &[None, Some(0), None])?;
    next.rooms.reorder_levels(&[Some(1)]);
    next.network.reorder_levels(b, &[Some(1)])?;
    next.sheets.reorder_levels(b, &[Some(1)]);
    let mut roof = Body::new(
        Shape::Roof,
        vec![a, Pt::new(c.x, a.y), c, Pt::new(a.x, c.y)],
        &next,
    );
    if !b.site.covers_roof(&roof.ring) {
        return Err("Dach überschreitet die Grundstücksgrenze. Überstand oder Lage prüfen.".into());
    }
    roof.level = Some(next.identity.part("storey", 2));
    roof.label = "Satteldach · Wohnhaus".into();
    roof.angle = if s.rotate { 90. } else { 0. };
    roof.pitch = s.pitch;
    roof.gable = Some(thick);
    roof.z = s.og + deck + roof.depth * roof.area_factor() + 0.02;
    next.volumes.bodies.push(roof);
    next.section.get_or_insert_with(|| Axis::middle(&d, false));
    next.sync(&d);
    next.volumes.validate()?;
    next.volumes.validate_levels(&next)?;
    crate::bindungen::follow(doc, b, &mut d, &mut next)?;
    let mut net = std::mem::take(&mut next.network);
    net.update(&d, &next)?;
    next.network = net;
    crate::raumdaten::reconcile(doc, b, &d, &mut next);
    crate::detail::validate_geometry_edit(&d, &next)?;
    crate::modellkern::BuildingModel::new(&d, &next)?;
    Ok((d, next))
}
impl Plan {
    pub(crate) fn build_house_menu(&mut self, ui: &mut Ui) {
        if slab(&self.book).is_err() {
            return;
        }
        ui.menu_button(bold("Haus aufbauen", 13.).color(TEAL), |ui| {
            self.house_preview(ui)
        });
    }
    fn house_preview(&mut self, ui: &mut Ui) {
        ui.set_width(332.);
        ui.label(bold("Vom Erdgeschoss zum Wohnhaus", 16.));
        let mut s = self.bau.settings;
        s.eingabe(ui);
        self.bau.settings = s;
        if self.job.is_some() || self.proposal.is_some() {
            ui.label("Zuerst den laufenden Vorschlag abschließen.");
            return;
        }
        match prepare(&self.doc, &self.book, s) {
            Err(e) => {
                ui.colored_label(RED, e);
            }
            Ok((d, b)) => {
                let h = b.house.as_ref().unwrap();
                ui.separator();
                for ix in (0..3).rev() {
                    ui.label(format!(
                        "{}    OK FFB {}    ·    {} Objekte",
                        h.name(ix),
                        elevation(h.z(ix)),
                        h.doc(&d, ix).items.len()
                    ));
                }
                ui.label(format!(
                    "OK Dachplatte {} · Giebel geschlossen",
                    elevation(h.top())
                ));
                ui.label("Die Bodenplatte wandert unter den Keller. Zwei Geschossdecken und ein Satteldach kommen hinzu.");
                ui.label("Außentüren bleiben im EG. Das OG übernimmt Fenster und Innenwände. Der Keller erhält Innenwände und Innentüren.");
                ui.colored_label(
                    SUB,
                    "Vorentwurf · Treppen, Kellerbelichtung, Gründung und Aushub separat planen.",
                );
                if ui.button("Haus als einen Schritt übernehmen").clicked() {
                    ui.close_menu();
                    match self.commit_identified(d, b, false) {
                        Ok(()) => {
                            self.bau.inputs = None;
                            self.bau.gap = 0.;
                            self.bau.cap = true;
                            self.height = self.current_height();
                            self.fit = true;
                            self.perspective = true;
                            self.note("Wohnhaus aufgebaut · Strg+Z nimmt alle Geschosse gemeinsam zurück.",false)
                        }
                        Err(e) => self.note(e, true),
                    }
                }
            }
        }
    }
}
