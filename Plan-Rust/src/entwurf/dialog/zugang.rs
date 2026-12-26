//! ENT-01 und LAND-01. Außenkante der modellierten Öffnung im lokalen Messnetz.
use super::*;
use crate::gelaende::erdarbeit::entwurfsort::Survey;
use varianten::{Review, SIDES};

impl Review {
    pub(super) fn measure_entries(&mut self, survey: &Survey) {
        for entry in self.thresholds.iter_mut().chain(&mut self.sills) {
            let base = survey.datum + entry.sill;
            entry.range = survey.edge_levels(entry.points[0],entry.points[2])
                .map(|[low,high]| [base-high,base-low]);
            let z = entry.points.map(|p| survey.level(p));
            entry.delta = match z {
                [Some(a), Some(m), Some(b)] => Some([a, m, b].map(|h| base - h)),
                _ => None,
            };
        }
    }

    pub(super) fn sill_minimum(&self) -> Option<f64> {
        let mut min = f64::INFINITY;
        for e in &self.sills {
            min = min.min(e.range?[0]);
        }
        min.is_finite().then_some(min)
    }

    // Mittelpunkt der Extremhöhen minimiert den größten Betrag entlang aller Türen.
    pub(super) fn balance(&self, s: &Survey) -> Option<(f64, u64)> {
        if self.thresholds.is_empty() || s.xy.is_empty() {
            return None;
        }
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        for e in &self.thresholds {
            for gap in e.range? {
                lo = lo.min(gap);
                hi = hi.max(gap);
            }
        }
        let datum = ((s.datum - (lo + hi) * 0.5) * 1000.).round() / 1000.;
        let change = datum - s.datum;
        let worst = ((lo + change).abs().max((hi + change).abs()) * 1000.).round() as u64;
        (worst < self.worst_mm()? && (-10000.0..=10000.).contains(&datum)).then_some((datum, worst))
    }

    pub(super) fn worst_mm(&self) -> Option<u64> {
        if self.thresholds.is_empty() {
            return None;
        }
        let mut worst = 0_f64;
        for entry in &self.thresholds {
            for gap in entry.range? {
                worst = worst.max(gap.abs());
            }
        }
        Some((worst * 1000.).round() as u64)
    }
}

pub(super) fn rank(review: &Review, requested: Option<usize>) -> (bool, u64) {
    let mismatch = requested.is_some_and(|side| !review.thresholds.iter().any(|e| e.side == side));
    (mismatch, review.worst_mm().unwrap_or(u64::MAX))
}

impl Studio {
    // Nur beim Erzeugen neuer Varianten anheben. Änderungen am Gelände
    // und manuelle Korrekturen müssen anschließend denselben Wert einhalten.
    pub(super) fn fit_windows(&self, p: &Plan, floor: &mut Floor, brief: &varianten::Brief)
        -> R<(Proposal, Review)> {
        let Some(minimum) = brief.clearance else { return self.prepare(p, floor); };
        let (built, review) = self.measure_floor(p, floor)?;
        let mut levels = Vec::with_capacity(floor.windows.len());
        let mut changed = false;
        // Die Reihenfolge entspricht Floor::build, auch bei Innenfenstern.
        for win in built.doc.items.iter().filter(|w| w.kind == Kind::Window) {
            let mut sill = win.sill;
            if win.host as usize <= floor.hull.len() {
                let gap = review.sills.iter().find(|e| e.id == win.id).and_then(|e|e.range)
                    .ok_or("Außenfenster liegt nicht vollständig im Messnetz.")?;
                if let Some(mm) = crate::gelaende::erdarbeit::entwurfsort::raised_sill(
                    win, floor.height, gap, minimum, false,
                )? {
                    if brief.sill.is_some() {
                        return Err(format!("Fenster #{} · Vorgegebene Brüstung und Geländeabstand widersprechen sich.",win.id));
                    }
                    sill = f64::from(mm) / 1000.;
                    changed = true;
                }
            }
            levels.push([sill,win.height]);
        }
        if changed {
            floor.window_z = levels;
            return self.prepare(p, floor);
        }
        if review.sill_minimum().is_none() {
            return Err("Kein Außenfenster für den Geländeabstand.".into());
        }
        Ok((built,review))
    }

    // Änderungen der Lage betreffen auch die nicht geöffnete Vergleichsspalte.
    pub(super) fn recheck_location(&mut self, p: &Plan) -> R<()> {
        self.proposal = None;
        for v in &mut self.variants {
            for e in v.review.thresholds.iter_mut().chain(&mut v.review.sills) {
                e.delta = None;
                e.range = None;
            }
        }
        if self.variants.is_empty() {
            return Ok(());
        }
        self.change(p, self.chosen)?;
        for i in 0..self.variants.len() {
            if i == self.chosen {
                continue;
            }
            if let Ok((_, report)) = self.prepare(p, &self.variants[i].floor) {
                self.variants[i].review = report;
            }
        }
        Ok(())
    }
}

pub(super) fn show(ui: &mut Ui, review: &Review, s: &Survey) {
    if !review.sills.is_empty() {
        let label = match review.sill_minimum() {
            Some(m) if m <= 0. => format!("Fenster am Gelände · Kontakt prüfen · {:+.0} mm", m * 1000.),
            Some(m) => format!("Fenster über Gelände · mindestens {:.0} mm", m * 1000.),
            None => "Fenster · Messabdeckung fehlt".into(),
        };
        let color = if review.sill_minimum().is_some_and(|v| v > 0.) { TEAL } else { RED };
        ui.collapsing(egui::RichText::new(label).color(color), |ui| {
            ui.small("Unterkante der Öffnung minus Bestand über die gesamte Breite. Keine Angaben zum geplanten Gelände.");
            for w in &review.sills {
                let name = format!("Fenster #{} · {}", w.id, SIDES[w.side]);
                match w.range {
                    Some([a,b]) => {
                        ui.colored_label(if a <= 0. { RED } else { TEAL },
                            format!("{name} · {:+.0} bis {:+.0} mm", 1000.*a, 1000.*b));
                    }
                    None => { ui.colored_label(RED, format!("{name} · Messabdeckung fehlt")); }
                }
            }
        });
    }
    if review.thresholds.is_empty() {
        ui.small("Keine Außentür für den Höhenvergleich.");
        return;
    }
    ui.label(bold("Eingang am Hang", 14.).color(TEAL));
    ui.small("OK EG minus Gelände an der Außenkante in mm. Positive Werte liegen über Gelände.");
    if s.xy.is_empty() {
        ui.colored_label(RED, "Lage ungeprüft · keine Sortierung nach Gelände");
    }
    for e in &review.thresholds {
        let title = format!("Tür #{} · {}", e.id, SIDES[e.side]);
        if let (Some([a, m, b]), Some([lo,hi])) = (e.delta,e.range) {
            ui.label(format!("{title} · {:+.0} bis {:+.0} mm", 1000. * lo, 1000. * hi));
            ui.small(format!(
                "Pfosten {:+.0} / {:+.0} mm · Gelände Mitte {:.3} m",
                1000. * a,
                1000. * b,
                s.datum - m
            ));
        } else {
            ui.colored_label(RED, format!("{title} · Messabdeckung fehlt"));
        }
    }
    ui.small("Gesamte Türbreite im Messnetz. Podest, Schwelle und Zuwegung separat planen.");
}

#[cfg(test)]
mod tests {
    use super::*;
    fn setup() -> (Plan, Box<Studio>, Context) {
        let c = Context::default();
        let mut p = Plan::new(&c);
        p.replace(Doc::default(), "Neu");
        p.open_concept();
        let mut s = std::mem::take(&mut p.concept);
        let mut plot = Plot::measured(
            include_str!("../../../Test/LAND-01/Bestand.csv"),
            include_str!("../../../Test/ENT-01/H1-Kontrollen.csv"),
            "H1".into(),
        )
        .unwrap();
        plot.survey.as_mut().unwrap().datum = 640.12;
        s.plot = Some(plot);
        s.brief = "Wohnen 24 m², Küche 12 m², Bad 8 m², Schlafzimmer 16 m²".into();
        (p, s, c)
    }
    #[test]
    fn bruchlinie_zwischen_pfosten_und_mitte_steuert_eg() {
        let (p, mut studio, _) = setup();
        studio.local(&p, 12.,9.).unwrap();
        let data = "P;A;0;0;0\nP;B;1;0;2\nP;C;4;0;0\nP;D;4;4;0\nP;E;1;4;2\nP;F;0;4;0\nG;A;B;C;D;E;F\nB;B;E";
        let checks = "K;P1;0.5;1;1\nK;P2;2.5;1;1\nL;A;0;0\nL;C;4;0\nL;D;4;4";
        let mut survey = Survey::read(data,checks,"Bruchlinie".into()).unwrap();
        survey.datum = 0.;
        let r = &mut studio.variants[0].review;
        r.thresholds.truncate(1);
        r.thresholds[0].points = [Pt::new(0.,2.),Pt::new(2.,2.),Pt::new(4.,2.)];
        r.sills[0].points = r.thresholds[0].points;
        r.sills[0].sill = 1.5;
        r.measure_entries(&survey);
        assert!(r.thresholds[0].delta.unwrap().iter().all(|v| v.abs() < 1.5));
        assert_eq!(r.worst_mm(),Some(2000));
        assert_eq!(r.balance(&survey),Some((1.,1000)));
        assert_eq!(r.sills[0].range,Some([-0.5,1.5]));
    }

    #[test]
    fn slope_and_orientation() {
        let (p, mut s, _) = setup();
        s.local(&p, 12., 9.).unwrap();
        let r = &s.variants[0].review;
        let e = &r.thresholds[0];
        assert_eq!(e.side, 0);
        assert!((e.points[1].y - 0.35).abs() < 1e-8);
        let expected = 640.12 - (640.1 + 0.01 * e.points[1].x - 0.09 * 0.35);
        assert!((e.delta.unwrap()[1] - expected).abs() < 1e-7);
        assert!(s
            .variants
            .windows(2)
            .all(|a| a[0].review.worst_mm() <= a[1].review.worst_mm()));
        println!("H1 {:?} {:?} {:?}", e.points, e.delta, r.worst_mm());
        let survey = s.plot.as_mut().unwrap().survey.as_mut().unwrap();
        let (height, mm) = r.balance(survey).unwrap();
        assert_eq!((height, mm), (640.136, 5));
        survey.datum = height;
        s.recheck_location(&p).unwrap();
        assert_eq!(s.variants[0].review.worst_mm(), Some(mm));
        assert_eq!(
            s.proposal.as_ref().unwrap().book.site,
            s.plot
                .as_ref()
                .unwrap()
                .survey
                .as_ref()
                .unwrap()
                .site()
                .unwrap()
        );
        s.brief.push_str(", Eingang Süd");
        s.local(&p, 12., 9.).unwrap();
        assert_eq!(s.variants[0].review.thresholds[0].side, 2);
        let before: Vec<_> = s
            .variants
            .iter()
            .map(|v| v.review.thresholds[0].delta.unwrap()[1])
            .collect();
        s.plot.as_mut().unwrap().survey.as_mut().unwrap().datum += 0.1;
        s.shift[0] = 1.;
        s.recheck_location(&p).unwrap();
        for (old, v) in before.into_iter().zip(&s.variants) {
            let next = v.review.thresholds[0].delta.unwrap()[1];
            assert!((next - old - 0.09).abs() < 1e-7);
        }
        s.shift[0] = 50.;
        assert!(s.recheck_location(&p).is_err());
        assert!(s.proposal.is_none() && s.variants.iter().all(|v| v.review.worst_mm().is_none()));
        assert!(p.doc.items.is_empty());
    }
    #[test]
    fn height_button_changes_all_previews_without_editing_project() {
        let (mut p, mut s, c) = setup();
        s.local(&p, 12., 9.).unwrap();
        let before: Vec<_> = s
            .variants
            .iter()
            .map(|v| v.review.thresholds[0].delta.unwrap()[1])
            .collect();
        let mut frame = |events| {
            c.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        vec2(460., 1200.),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        s.controls(&mut p, ctx, ui).unwrap();
                    });
                },
            )
        };
        let _ = frame(vec![]);
        let out = frame(vec![]);
        let pos = out
            .shapes
            .iter()
            .find_map(|r| {
                let egui::Shape::Text(t) = &r.shape else {
                    return None;
                };
                (t.galley.text() == "OK EG auf 640.136 m setzen")
                    .then(|| t.pos + t.galley.size() * 0.5)
            })
            .expect("Vorschlag für EG-Höhe fehlt");
        for pressed in [true, false] {
            let _ = frame(vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                },
            ]);
        }
        assert_eq!(
            s.plot.as_ref().unwrap().survey.as_ref().unwrap().datum,
            640.136
        );
        assert_eq!(before.len(), s.variants.len());
        for (old, v) in before.into_iter().zip(&s.variants) {
            assert!((v.review.thresholds[0].delta.unwrap()[1] - old - 0.016).abs() < 1e-7);
        }
        assert!(p.doc.items.is_empty() && p.book.site.is_empty());
    }
    #[test]
    fn unchecked_or_missing_levels() {
        let (p, mut s, _) = setup();
        s.plot.as_mut().unwrap().survey.as_mut().unwrap().xy.clear();
        let normal =
            varianten::generate(&varianten::Brief::parse(&s.brief).unwrap(), 12., 9.).unwrap();
        s.local(&p, 12., 9.).unwrap();
        assert_eq!(s.variants[0].title, normal[0].title());
        let r = &mut s.variants[0].review;
        assert!(r
            .balance(s.plot.as_ref().unwrap().survey.as_ref().unwrap())
            .is_none());
        r.thresholds[0].points[0] = Pt::new(-200., -200.);
        r.measure_entries(s.plot.as_ref().unwrap().survey.as_ref().unwrap());
        assert!(r.worst_mm().is_none());
        assert_eq!(rank(r, None).1, u64::MAX);
        r.thresholds.clear();
        assert!(r.worst_mm().is_none());
    }
}
