//! Maßhaltige lokale Schnitte durch Deckenstirn und Traufe am südlichen Plattenrand.
//! x nach innen ab Außenputz, z nach oben, alle Koordinaten in mm.
use super::schichten::Layers;
use super::*;
use crate::detail::Spec;
use eframe::egui::{self, Color32, Ui};
#[derive(Clone, Copy)]
enum Material {
    Putz,
    Daemmung,
    Kern,
    Platte,
    Belag,
    Deckung,
}
use Material::*;
struct Band {
    poly: [[f64; 2]; 4],
    material: Material,
}
impl Band {
    fn strip(x: f64, end: f64, z: f64, top: f64, material: Material) -> Self {
        Self {
            poly: [[x, z], [end, z], [end, top], [x, top]],
            material,
        }
    }
    fn color(&self) -> Color32 {
        let [r, g, b] = match self.material {
            Putz => [65, 85, 98],
            Daemmung => [239, 191, 90],
            Kern => [183, 196, 200],
            Platte => [126, 150, 166],
            Belag => [181, 124, 80],
            Deckung => [55, 97, 111],
        };
        Color32::from_rgb(r, g, b)
    }
}
struct Detail {
    deck: Vec<Band>,
    eave: Vec<Band>,
    labels: [String; 4],
}
fn detail(p: &Plan, l: Layers, pitch: Option<f64>) -> R<Detail> {
    let b = &p.book;
    let h = b.house.as_ref().ok_or("Haus fehlt.")?;
    let v = b.volumes.bodies.first().ok_or("Dach fehlt.")?;
    let plate = &h.levels[1].plate;
    let south = |ring: &[Pt]| ring.iter().map(|p| p.y).fold(f64::NEG_INFINITY, f64::max);
    let y = south(&plate.outline);
    let w = h
        .doc(&p.doc, 1)
        .items
        .iter()
        .find(|i| i.kind == ItemKind::Wall && (i.a.y - y).abs() < 1e-6 && (i.b.y - y).abs() < 1e-6)
        .ok_or("Wand an der Südseite fehlt.")?;
    let s = b
        .walls
        .get(&w.id)
        .cloned()
        .unwrap_or_else(|| Spec::for_wall((w.thick * 1000.) as f32));
    let wall = w.thick * 1000.;
    let plaster = s.outside as f64;
    let start = plaster + l.wand as f64;
    let end = wall - s.inside as f64;
    let t = l.tritt as f64;
    let screed = (plate.finish - plate.top) * 1000. - t;
    let roof = v.depth * 1000.;
    let cover = roof - l.dach as f64 - 15.;
    let deg = pitch.unwrap_or(v.pitch);
    if !(1.0..=80.).contains(&deg) || start >= end || screed < 0. || cover < 0. {
        return Err("Schichtdicken oder Dachneigung prüfen.".into());
    }
    let k = deg.to_radians();
    let overhang = (south(&v.ring) - south(&h.roof.outline)) * 1000. - wall * 0.5;
    let bottom = |x: f64| 20. + (overhang + x) * k.tan();
    let mut deck = vec![];
    let mut eave = vec![];
    let low = -plate.finish * 1000.;
    let underside = low - plate.slab * 1000.;
    for (x, r, m) in [
        (0., plaster, Putz),
        (plaster, start, Daemmung),
        (start, end, Kern),
        (end, wall, Putz),
    ] {
        if x < start {
            deck.push(Band::strip(x, r, underside - 240., 240., m));
        } else {
            deck.push(Band::strip(x, r, underside - 240., underside, m));
            deck.push(Band::strip(x, r, low, 240., m));
        }
        let base = if x < start {
            -h.roof.slab * 1000. - 150.
        } else {
            0.
        };
        eave.push(Band {
            poly: [[x, base], [r, base], [r, bottom(r)], [x, bottom(x)]],
            material: m,
        });
    }
    let inside = wall + 470.;
    deck.push(Band::strip(start, inside, underside, low, Platte));
    deck.push(Band::strip(wall, inside, low, low + t, Daemmung));
    deck.push(Band::strip(wall, inside, low + t, low + t + screed, Kern));
    deck.push(Band::strip(wall, inside, low + t + screed, 0., Belag));
    eave.push(Band::strip(start, inside, -h.roof.slab * 1000., 0., Platte));
    eave.push(Band::strip(
        start,
        wall,
        -h.roof.slab * 1000. - 150.,
        -h.roof.slab * 1000.,
        Kern,
    ));
    let mut z = 0.;
    for (depth, material) in [(15., Putz), (l.dach as f64, Daemmung), (cover, Deckung)] {
        let next = z + depth / k.cos();
        let a = -overhang;
        eave.push(Band {
            poly: [
                [a, bottom(a) + z],
                [inside, bottom(inside) + z],
                [inside, bottom(inside) + next],
                [a, bottom(a) + next],
            ],
            material,
        });
        z = next;
    }
    Ok(Detail {
        deck,
        eave,
        labels: [
            format!(
                "Wand {} · {:.0} / {} / {:.0} / {:.0}",
                w.id,
                plaster,
                l.wand,
                end - start,
                s.inside
            ),
            format!(
                "Boden {:.0} / {:.0} / {}",
                plate.top * 1000.,
                screed,
                l.tritt
            ),
            format!("Dach 15 / {} / {:.0}", l.dach, cover),
            format!("Überstand {:.0} · {:.1}°", overhang, deg),
        ],
    })
}
pub(super) fn diagram(ui: &mut Ui, p: &Plan, l: Layers, pitch: Option<f64>) {
    let d = match detail(p, l, pitch) {
        Ok(v) => v,
        Err(e) => {
            ui.label(e);
            return;
        }
    };
    ui.horizontal(|ui| {
        for (j, (name, bands)) in [("EG · Deckenrand", &d.deck), ("OG · Traufe", &d.eave)]
            .into_iter()
            .enumerate()
        {
            ui.vertical(|ui| {
                ui.set_width(214.);
                ui.label(egui::RichText::new(name).strong());
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(210., 128.), egui::Sense::hover());
                let painter = ui.painter_at(rect);
                let mut lo = [f64::INFINITY; 2];
                let mut hi = [f64::NEG_INFINITY; 2];
                for a in bands.iter().flat_map(|b| b.poly) {
                    for k in 0..2 {
                        lo[k] = lo[k].min(a[k]);
                        hi[k] = hi[k].max(a[k]);
                    }
                }
                let scale = (204. / (hi[0] - lo[0])).min(122. / (hi[1] - lo[1]));
                for b in bands {
                    let points = b.poly.map(|[x, y]| {
                        rect.center()
                            + egui::vec2(
                                ((x - (lo[0] + hi[0]) * 0.5) * scale) as f32,
                                (((lo[1] + hi[1]) * 0.5 - y) * scale) as f32,
                            )
                    });
                    painter.add(egui::Shape::convex_polygon(
                        points.to_vec(),
                        b.color(),
                        egui::Stroke::new(0.45_f32, Color32::from_rgb(50, 74, 85)),
                    ));
                }
                for s in &d.labels[j * 2..j * 2 + 2] {
                    ui.small(format!("{s} · mm"));
                }
            });
        }
    });
}
#[cfg(test)]
pub(super) fn verify(p: &Plan) -> R<()> {
    let d = detail(p, Layers::default(), None)?;
    let pane = &d.eave[d.eave.len() - 2].poly;
    let roof = &p.book.volumes.bodies[0];
    assert!(((pane[3][1] - pane[0][1]) * roof.pitch.to_radians().cos() - 180.).abs() < 1e-6);
    assert_eq!(d.deck[1].poly[1][0], d.deck[6].poly[0][0]);
    assert_eq!(d.eave[1].poly[1][0], d.eave[4].poly[0][0]);
    assert!((d.eave[0].poly[3][1] - 20. - 450. * roof.pitch.to_radians().tan()).abs() < 1e-6);
    Ok(())
}
