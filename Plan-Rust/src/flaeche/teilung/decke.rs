//! Aufbaumaße am geschnittenen Bauteil. Entwurf und Gebäudestand bleiben getrennt.
use super::*;
use crate::{
    ebenen::{revise_layers, Edit, Revision},
    gebaeude::{elevation, House, Plate},
    platte::balken::Balkenlage,
    schnittbild::Pick,
};

/// Schichtmaße in mm. BIM-04: dazu die Balkenlage einer Holzbalkendecke.
#[derive(Clone, Copy, PartialEq)]
struct Layers([f64; 4], Option<Balkenlage>);
impl Layers {
    fn read(p: &Plate) -> Self {
        Self([p.top, p.screed, p.finish - p.top - p.screed, p.slab].map(|v| v * 1000.), p.holz)
    }
    fn depth(self) -> f64 {
        self.0.iter().sum::<f64>() / 1000.
    }
}
pub(super) struct Draft {
    ix: usize,
    roof: bool,
    epoch: u64,
    fixed_floor: bool,
    original: Layers,
    next: Layers,
    effects: Result<Vec<String>, String>,
}
impl Draft {
    fn new(h: &House, roof: bool, epoch: u64) -> Self {
        let ix = h.active;
        let original = Layers::read(if roof { &h.roof } else { &h.levels[ix].plate });
        Self {
            ix,
            roof,
            epoch,
            fixed_floor: false,
            original,
            next: original,
            effects: Ok(vec![]),
        }
    }
    fn revision(&self, p: &Plan) -> Result<Revision, String> {
        let h = p.book.house.as_ref().ok_or("Gebäudemodell fehlt.")?;
        if self.ix != h.active
            || self.epoch != p.revision.epoch()
            || p.job.is_some()
            || p.proposal.is_some()
        {
            return Err("Modellstand geändert oder Auftrag aktiv. Platte neu auswählen.".into());
        }
        let mut edit = Edit::from(h);
        let [top, screed, impact, slab] = self.next.0.map(|mm| mm / 1000.);
        let layers = if self.roof {
            edit.roof = slab;
            None
        } else {
            edit.thick = slab;
            // BIM-04: Die Balkenlage bestimmt die Dicke der Rohdecke.
            edit.holz = self.next.1;
            Some([top, screed, impact])
        };
        let r = revise_layers(&p.doc, &p.book, &edit, layers, self.fixed_floor)?;
        crate::platte::boden::check(&r.doc, &r.book)?;
        Ok(r)
    }
}
impl Panes {
    pub(crate) fn clear_plate(&mut self) {
        self.slab = None;
    }
}
impl Plan {
    pub(crate) fn plate_draft_dirty(&self) -> bool {
        self.plate_selected()
            && self
                .section
                .panes
                .slab
                .as_ref()
                .is_some_and(|s| s.next != s.original)
    }
    pub(crate) fn plate_selected(&self) -> bool {
        self.section.panes.section_visible()
            && !self.perspective
            && !self.ng.agenda
            && self.proposal.is_none()
            && self.section.panes.slab.as_ref().is_some_and(|s| {
                s.ix == self.book.index()
                    && self.book.house.is_some()
                    && self.revision.epoch() == s.epoch
            })
    }
    pub(crate) fn plate_highlight(&self, ix: usize, kind: Pick) -> bool {
        self.plate_selected()
            && self.section.panes.slab.as_ref().is_some_and(|s| {
                ix == s.ix && kind == if s.roof { Pick::Roof } else { Pick::Plate }
            })
    }
    pub(crate) fn pick_plate(&mut self, roof: bool) {
        self.tool(Tool::Select);
        self.select(None);
        self.section.panes.slab = self
            .book
            .house
            .as_ref()
            .map(|h| Draft::new(h, roof, self.revision.epoch()));
        self.fit = true;
    }
    pub(crate) fn reselect_plate(&mut self, roof: bool, fixed: bool) {
        self.pick_plate(roof);
        if let Some(d) = &mut self.section.panes.slab {
            d.fixed_floor = fixed;
        }
    }
    fn apply_plate(&mut self, d: &Draft) -> Result<(), String> {
        let r = d.revision(self)?;
        self.try_commit_all(r.doc, r.book, true)?;
        self.reselect_plate(d.roof, d.fixed_floor);
        Ok(())
    }
    pub(crate) fn plate_inspector(&mut self, ui: &mut Ui) {
        let Some(mut d) = self.section.panes.slab.take() else {
            return;
        };
        let Some(h) = self.book.house.as_ref() else {
            return;
        };
        let name = if d.roof {
            "Dachplatte"
        } else if d.ix == 0 {
            "Bodenplatte"
        } else {
            "Geschossdecke"
        };
        let title = if d.roof {
            name.to_string()
        } else {
            format!("{name} · {}", h.name(d.ix))
        };
        ui.label(bold(title, 16.));
        let p = if d.roof {
            &h.roof
        } else {
            &h.levels[d.ix].plate
        };
        let z = if d.roof { h.top() } else { h.z(d.ix) };
        let cut = if d.roof { 0. } else { h.cut_area(d.ix) };
        let area = crate::platte::flaeche(&p.outline) - cut;
        ui.label(txt(format!(
            "OK {}    UK {}",
            elevation(z),
            elevation(z - p.depth())
        )));
        if cut > 0. {
            ui.label(txt(format!("Treppenöffnung −{cut:.2} m²").replace('.', ",")));
        }
        ui.add_space(6.);
        let before = d.next;
        ui.push_id(("Platte", d.ix, d.roof, d.epoch), |ui| {
            let colors = [
                Color32::from_rgb(206, 162, 100),
                Color32::from_rgb(177, 181, 183),
                Color32::from_rgb(228, 186, 95),
                Color32::from_rgb(115, 142, 155),
            ];
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 18.), Sense::hover());
            let mut x = r.left();
            for (i, &v) in d.next.0.iter().enumerate() {
                let w = r.width() * (v / (1000. * d.next.depth())) as f32;
                ui.painter().rect_filled(
                    Rect::from_min_size(pos2(x, r.top()), vec2(w, r.height())),
                    0,
                    colors[i],
                );
                x += w;
            }
            Grid::new("Schichten").spacing(vec2(7., 8.)).show(ui, |ui| {
                for (i, (label, min, max)) in [
                    ("Belag", 5., 35.),
                    ("Estrich", 35., 100.),
                    ("Trittschalldämmung", 10., 100.),
                    ("Rohplatte", 120., 350.),
                ]
                .into_iter()
                .enumerate()
                .skip(if d.roof { 3 } else { 0 })
                {
                    let (r, _) = ui.allocate_exact_size(vec2(9., 14.), Sense::hover());
                    ui.painter().rect_filled(r, 1, colors[i]);
                    let holz = i == 3 && d.next.1.is_some();
                    ui.label(if holz { "Rohdecke aus Balkenlage" } else { label });
                    ui.add_enabled(
                        !holz,
                        DragValue::new(&mut d.next.0[i])
                            .range(min..=max)
                            .speed(1.)
                            .suffix(" mm"),
                    );
                    ui.end_row();
                }
            });
            if !d.roof {
                holzbalken(ui, &mut d.next);
            }
        });
        let was_fixed = d.fixed_floor;
        if !d.roof && d.ix > 0 {
            ui.checkbox(&mut d.fixed_floor, "OK Fertigfußboden halten")
                .on_hover_text("Die lichte Höhe darunter und raumhohe Wände folgen der Deckenunterkante.");
        }
        if before != d.next || was_fixed != d.fixed_floor {
            d.effects = d.revision(self).map(|r| r.follows);
        }
        ui.separator();
        ui.label(bold(
            format!("{:.1} mm   ·   {area:.2} m² netto", 1000. * d.next.depth()).replace('.', ","),
            14.,
        ));
        if let Some(b) = &d.next.1 {
            // Mit Wechseln an Treppenloch und Luftraum.
            let lfm = b.verlegen(&p.outline, &crate::platte::balken::im_geschoss(h, &self.book, d.ix)).laufmeter();
            ui.label(txt(format!(
                "Holzbalken {lfm:.2} lfm · {:.3} m³",
                lfm * b.breite * b.hoehe
            )
            .replace('.', ",")));
        } else {
            ui.label(txt(format!(
                "Rohplatte {:.3} m³",
                area * d.next.0[3] / 1000.
            )
            .replace('.', ",")));
        }
        if d.next != d.original {
            match &d.effects {
                Ok(lines) => {
                    for line in lines {
                        ui.label(line);
                    }
                }
                Err(e) => {
                    ui.colored_label(RED, e);
                }
            }
        }
        let mut apply = false;
        ui.horizontal(|ui| {
            if ui.button("Verwerfen").clicked() {
                d.next = d.original;
                d.effects = Ok(vec![]);
            }
            apply = ui
                .add_enabled(
                    d.next != d.original && d.effects.is_ok(),
                    Button::new("Aufbau anwenden"),
                )
                .clicked();
        });
        if !self.talking() && ui.add_enabled(d.next==d.original,Button::new("Mit dem KI-Agenten bearbeiten"))
            .on_hover_text("ChatGPT-Plan · Schichtmaße und letzte fünf Dialoge · direkte Änderungen mit Rücknahme")
            .clicked() {
            if let Err(e)=self.start_slab_talk(d.roof, d.fixed_floor) {self.note(e,true);}
        }
        if apply {
            match self.apply_plate(&d) {
                Ok(()) => return,
                Err(e) => d.effects = Err(e),
            }
        }
        self.section.panes.slab = Some(d);
    }
}

/// BIM-04: Holzbalkendecke ein- und ausschalten und die Balkenlage bemessen.
fn holzbalken(ui: &mut Ui, next: &mut Layers) {
    let mut an = next.1.is_some();
    ui.add_space(4.);
    if ui
        .checkbox(&mut an, "Holzbalkendecke")
        .on_hover_text("Untersicht, Balkenlage mit Einschub und Beplankung statt Stahlbetonplatte.")
        .changed()
    {
        next.1 = an.then(Balkenlage::default);
    }
    let Some(b) = &mut next.1 else { return };
    Grid::new("Balkenlage").spacing(vec2(7., 6.)).show(ui, |ui| {
        let mm = |ui: &mut Ui, label: &str, v: &mut f64, lo: f64, hi: f64| {
            let mut x = *v * 1000.;
            ui.label(label);
            if ui.add(DragValue::new(&mut x).range(lo..=hi).speed(1.).suffix(" mm")).changed() {
                *v = x / 1000.;
            }
            ui.end_row();
        };
        mm(ui, "Balkenbreite", &mut b.breite, 60., 300.);
        mm(ui, "Balkenhöhe", &mut b.hoehe, 100., 320.);
        mm(ui, "Achsabstand", &mut b.abstand, 210., 1250.);
        mm(ui, "Einschub · Dämmung", &mut b.fuellung, 0., 320.);
        mm(ui, "Beplankung", &mut b.beplankung, 12., 60.);
        mm(ui, "Untersicht", &mut b.untersicht, 0., 80.);
        ui.label("Balkenrichtung");
        ui.add(DragValue::new(&mut b.richtung).range(-180.0..=180.).speed(1.).suffix(" °"));
        ui.end_row();
    });
    if let Err(e) = b.pruefe() {
        ui.colored_label(RED, e);
    }
    next.0[3] = b.dicke() * 1000.;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn feste_hoehe_decke_am_hang() {
        let mut p = Plan::new(&Context::default());
        p.request_hill();
        p.split_section();
        assert!(p.switch_floor(2));
        p.pick_plate(false);
        let before = p.book.clone();
        let old = before.house.as_ref().unwrap();
        let mut d = p.section.panes.slab.take().unwrap();
        d.fixed_floor = true;
        d.next.0[3] += 20.;
        d.next.0[1] += 5.;
        let preview = d.revision(&p).unwrap();
        assert!(preview.walls > 0);
        assert!(preview.follows.iter().any(|s| s.contains("Unter der Decke")));
        assert_eq!(p.book, before);
        p.apply_plate(&d).unwrap();
        let h = p.book.house.as_ref().unwrap();
        for j in 0..h.levels.len() {
            assert!((h.z(j) - old.z(j)).abs() < 1e-8);
        }
        let stair = h.stair(1).unwrap();
        assert!((stair.air(old) - stair.air(h) - 0.025).abs() < 1e-8);
        let clear = old.levels[1].clear - 0.025;
        assert!((h.levels[1].clear - clear).abs() < 1e-8);
        for w in old.doc(&p.doc, 1).items.iter().filter(|w| w.kind == Kind::Wall) {
            let new = find(h.doc(&p.doc, 1), w.id).unwrap();
            let expected = if (w.height - old.levels[1].clear).abs() < 1e-5 { clear } else { w.height };
            assert!((new.height - expected).abs() < 1e-8);
        }
        p.history(false);
        assert_eq!(p.book, before);
    }
    #[test]
    fn deckenaufbau_am_hang_mit_treppenloch_und_ruecknahme() {
        let mut p = Plan::new(&Context::default());
        p.request_hill();
        p.split_section();
        assert!(p.switch_floor(2));
        p.pick_plate(false);
        let before = p.book.clone();
        let old = before.house.as_ref().unwrap();
        let net = crate::platte::flaeche(&old.levels[2].plate.outline) - old.cut_area(2);
        assert!(old.cut_area(2) > 0.);
        let mut d = p.section.panes.slab.take().unwrap();
        d.next.0[3] = 90.;
        assert!(p.apply_plate(&d).is_err());
        assert_eq!(p.book, before);
        d.next = d.original;
        d.next.0[3] += 20.;
        d.next.0[1] += 5.;
        let preview = d.revision(&p).unwrap();
        assert!(preview.follows.iter().any(|v| v.contains("Treppe")));
        assert_eq!(p.book, before);
        p.apply_plate(&d).unwrap();
        let h = p.book.house.as_ref().unwrap();
        assert!((h.z(2) - old.z(2) - 0.025).abs() < 1e-8);
        assert!((h.net_m3(2) - old.net_m3(2) - 0.02 * net).abs() < 1e-8);
        assert_eq!(h.cut_area(2), old.cut_area(2));
        assert!(p.apply_plate(&d).is_err());
        let (_, round) =
            crate::detail::decode(crate::detail::encode(&p.doc, &p.book).as_bytes()).unwrap();
        assert_eq!(round.house, p.book.house);
        p.history(false);
        assert_eq!(p.book, before);
        p.history(true);
        assert_eq!(p.book.house, round.house);
    }
    #[test]
    fn dachplatte_fuehrt_dach_mit_ohne_bodenaufbau() {
        let mut p = Plan::new(&Context::default());
        p.request_hill();
        p.split_section();
        assert!(p.switch_floor(2));
        p.pick_plate(true);
        let mut d = p.section.panes.slab.take().unwrap();
        let before = p.book.clone();
        d.next.0[3] += 10.;
        p.apply_plate(&d).unwrap();
        let h = p.book.house.as_ref().unwrap();
        assert_eq!(h.roof.finish, 0.);
        assert!((h.top() - before.house.as_ref().unwrap().top() - 0.01).abs() < 1e-8);
        for (new, old) in p.book.volumes.bodies.iter().zip(&before.volumes.bodies) {
            if old.gable.is_some() {
                assert!((new.z - old.z - 0.01).abs() < 1e-8);
            }
        }
    }
}
