//! Vom bestätigten Geschossentwurf zum Haus. Erst die Freigabe ändert den Plan.
use super::*;
use crate::baukoerper::{Body, Kind as Shape};
type R<T> = Result<T, String>;
mod vorschlag;
pub(crate) use vorschlag::Settings;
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
    let anzahl = s.anzahl()?;
    let eg = usize::from(s.keller);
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
        if s.sattel && thickness.is_some_and(|t: f64| (t - wall.thick).abs() > 1e-6) {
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
    h.add_floors(doc, true, anzahl - 1)?;
    if s.keller {
        // Das gespeicherte EG bleibt das aktive Original. Eine Kopie unterstellen.
        h.levels.rotate_right(1);
    }
    for vorlage in &mut next.skizzen {
        vorlage.level = eg;
    }
    h.active = eg;
    h.datum.ground = eg;
    h.levels[0].plate.slab = base.depth;
    let mut d = doc.clone();
    for ix in (0..anzahl).filter(|i| *i != eg) {
        let height = if ix < eg { s.ug } else { s.og };
        let plan = &mut h.levels[ix].plan;
        let mut keep = std::collections::HashSet::new();
        for (old, new) in doc.items.iter().zip(&plan.items) {
            let outside = exterior.contains(&old.host);
            let copy = match old.kind {
                Kind::Wall => true,
                Kind::Window => ix > eg,
                Kind::Door => !outside,
                _ => false,
            };
            if !copy {
                continue;
            }
            keep.insert(new.id);
            next.types.copy(old.id, new.id);
            if let Some(foot) = b.feet.get(&old.id) {
                next.feet.insert(new.id, *foot);
            }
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
    next.house = Some(h);
    let mut order = vec![None; anzahl];
    order[eg] = Some(0);
    next.identity = b.identity.reordered(doc, b, &d, &next, &order)?;
    next.rooms.reorder_levels(&[Some(eg)]);
    next.network.reorder_levels(b, &[Some(eg)])?;
    next.sheets.reorder_levels(b, &[Some(eg)]);
    vorschlag::dach(&mut next, s, thick)?;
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
                ScrollArea::vertical()
                    .id_salt("Aufbau_Ebenen")
                    .max_height(142.)
                    .show(ui, |ui| {
                        for ix in (0..h.levels.len()).rev() {
                            ui.label(format!(
                                "{}    OK FFB {}    ·    {} Objekte",
                                h.name(ix),
                                elevation(h.z(ix)),
                                h.doc(&d, ix).items.len()
                            ));
                        }
                    });
                ui.label(format!("OK Dachplatte {}", elevation(h.top())));
                s.umfang(ui);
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
