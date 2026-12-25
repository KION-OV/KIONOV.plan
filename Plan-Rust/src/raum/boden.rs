//! Sichtbare Flächen des Bodenaufbaus und der Wandfüße. Alle Höhen sind absolut.
use super::*;
use crate::{gebaeude::Plate, platte::boden::Layout};

pub(super) struct Face {
    pub triangle: [V; 3],
    pub horizontal: bool,
    pub wall: bool,
    rgb: Rgb,
    finish: Option<Rgb>,
}

impl Face {
    /// BIM-11: Dieselbe Fläche mit anderem Dreieck, etwa nach dem Ausschnitt eines Luftraums.
    pub fn mit(&self, triangle: [V; 3]) -> Self {
        Self { triangle, horizontal: self.horizontal, wall: self.wall, rgb: self.rgb, finish: self.finish }
    }
    /// Lotrechte Seite unter dieser Deckfläche, etwa am Rand eines Luftraums.
    pub fn seite(&self, a: V, b: V, plate: &Plate) -> Vec<Self> {
        let z = self.triangle[0].2;
        let schichten = schichten(plate, z);
        let baender = if self.wall {
            vec![(schichten[2].0, z, self.rgb)]
        } else {
            schichten.to_vec()
        };
        baender
            .into_iter()
            .filter(|(lo, hi, _)| hi > lo)
            .flat_map(|(lo, hi, rgb)| {
                [[a.z(lo), b.z(lo), b.z(hi)], [a.z(lo), b.z(hi), a.z(hi)]].map(|triangle| Self {
                    triangle,
                    horizontal: false,
                    wall: self.wall,
                    rgb,
                    finish: None,
                })
            })
            .collect()
    }
    pub fn color(&self, surface: Rgb) -> Rgb {
        if self.horizontal && !self.wall {
            self.finish.unwrap_or(surface)
        } else {
            self.rgb
        }
    }
}
impl Deck {
    pub fn trim_top(&self) -> f32 {
        if self.finish.is_some() {
            self.joint
        } else {
            self.top
        }
    }
}

/// Belag, Estrich und Dämmung unter der Oberfläche z mit Unter- und Oberkante.
pub(super) fn schichten(plate: &Plate, z: f32) -> [(f32, f32, Rgb); 3] {
    let top = z - plate.top as f32;
    let screed = top - plate.screed as f32;
    let joint = z - plate.finish as f32;
    [
        (top, z, [211, 177, 128]),
        (screed, top, [203, 205, 202]),
        (joint, screed, [217, 190, 144]),
    ]
}

pub(super) fn mesh(
    mut layout: Layout,
    origin: Pt,
    plate: &Plate,
    z: f32,
    parts: Option<Vec<crate::platte::boden::belag::Part>>,
) -> Vec<Face> {
    let point = |p: Pt| V::from(p - origin);
    let mut faces = Vec::new();
    if let Some(parts) = parts {
        // Nur die Deckfläche teilen. Keine künstlichen Seitenwände an Materialwechseln.
        layout.floor.faces.clear();
        for part in parts {
            let finish = part.color();
            for t in part.field.faces {
                faces.push(Face {
                    triangle: t.map(|p| point(p).z(z)),
                    horizontal: true,
                    wall: false,
                    rgb: [164, 180, 189],
                    finish,
                });
            }
        }
    }
    let [belag, estrich, daemmung] = schichten(plate, z);
    let joint = daemmung.0;
    let separate = layout.lower_edges.is_some();
    let lower = crate::platte::boden::Field {
        faces: Vec::new(),
        sides: layout.lower_edges.unwrap_or_default(),
    };
    let fields = [
        (layout.floor, false, false, [164, 180, 189]),
        (lower, false, true, [164, 180, 189]),
    ];
    for (field, wall, under, color) in
        fields
            .into_iter()
            .chain(layout.layers.into_iter().map(|layer| {
                let color = match layer.rank {
                    1 => [230, 199, 139],
                    2 => [247, 248, 244],
                    _ => [164, 180, 189],
                };
                (layer.field, true, layer.raised, color)
            }))
    {
        for t in field.faces {
            faces.push(Face {
                triangle: t.map(|p| point(p).z(z)),
                horizontal: true,
                wall,
                rgb: color,
                finish: None,
            });
        }
        for (u, v) in field.sides {
            let (a, b) = (point(u), point(v));
            let mut side = |lo: f32, hi: f32, rgb| {
                if hi <= lo {
                    return;
                }
                for triangle in [[a.z(lo), b.z(lo), b.z(hi)], [a.z(lo), b.z(hi), a.z(hi)]] {
                    faces.push(Face {
                        triangle,
                        wall,
                        horizontal: false,
                        rgb,
                        finish: None,
                    });
                }
            };
            if wall && under {
                // Die Kante zum Belag wird von dessen Mantelfläche gebildet.
                continue;
            } else if wall {
                // Innere Grenzflächen sind bereits durch die Schichten des Bodens belegt.
                let middle = (u + v) * 0.5;
                if plate
                    .outline
                    .iter()
                    .zip(plate.outline.iter().cycle().skip(1))
                    .any(|(&s, &t)| (s.dist(middle) + middle.dist(t) - s.dist(t)).abs() < 1e-8)
                {
                    side(joint, z, color);
                }
            } else {
                if !under {
                    side(belag.0, belag.1, belag.2);
                }
                if under || !separate {
                    side(estrich.0, estrich.1, estrich.2);
                    side(daemmung.0, daemmung.1, daemmung.2);
                }
            }
        }
    }
    faces
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hanghaus_bodenwechsel_3d_und_materialliste() {
        let mut p = crate::app::Plan::new(&eframe::egui::Context::default());
        p.kitchen_wall_case().unwrap();
        let check = |p: &crate::app::Plan| {
            let scene = prepare(&p.doc, &p.book, None, 0., true);
            let h = p.book.house.as_ref().unwrap();
            let top = h.z(1) + h.levels[1].clear;
            let layers = scene
                .bricks
                .iter()
                .filter(|v| v.owner == 9 && v.skin)
                .collect::<Vec<_>>();
            let model = crate::schichten::modell(&p.doc, &p.book);
            let list = model[&9].mengen(9);
            assert_eq!(layers.len(), 3);
            for (part, qty) in layers.into_iter().zip(&list) {
                let [a, b, c, d] = part.floor;
                let area = (c - a).side().dot(d - b).abs() * 0.5;
                assert!((part.top as f64 - top).abs() < 1e-5);
                assert!((a.2 as f64 - h.z(1)).abs() < 1e-5);
                assert!((f64::from(area * (part.top - a.2)) - qty.volume).abs() < 1e-5);
            }
            let faces = scene.decks[1].finish.as_ref().unwrap();
            let mesh: f64 = faces
                .iter()
                .filter(|f| f.horizontal && !f.wall)
                .map(|face| {
                    let [a, b, c] = face.triangle;
                    ((b - a).side().dot(c - a).abs() * 0.5) as f64
                })
                .sum();
            let mut meta = crate::ausgabe::Meta::default();
            meta.lang = 2;
            let (t, _) = crate::mengen::materialien(&p.doc, &p.book, &meta);
            let row = t
                .rows
                .iter()
                .find(|r| r[1] == "P-02" && r[2] == "1")
                .unwrap();
            for (name, color) in [
                ("Feinsteinzeug", [204, 216, 218]),
                ("Eichenparkett", [193, 148, 96]),
                ("Naturstein", [169, 164, 151]),
            ] {
                let area: f64 = faces
                    .iter()
                    .filter(|f| f.horizontal && !f.wall && f.color([0; 3]) == color)
                    .map(|face| {
                        let [a, b, c] = face.triangle;
                        ((b - a).side().dot(c - a).abs() * 0.5) as f64
                    })
                    .sum();
                let amount = row[7]
                    .split_once(&format!("{name} "))
                    .unwrap()
                    .1
                    .split_whitespace()
                    .next()
                    .unwrap();
                assert!(area > 0. && (amount.parse::<f64>().unwrap() - area).abs() < 0.0001);
            }
            let table = row[5].parse::<f64>().unwrap();
            println!("EG Belag 3D {mesh:.6} m², Liste {table:.4} m²");
            assert!(mesh > 0. && (mesh - table).abs() < 0.0001);
            mesh
        };
        let original = check(&p);
        assert!(p.execute(&[crate::kern::Op::Move {
            id: 9,
            dx: 0.4,
            dy: 0.
        }]));
        check(&p);
        p.history(false);
        assert_eq!(original, check(&p));
    }

    #[test]
    fn hanghaus_aufbau_und_wandfuss_schliessen_ohne_lochverlust() {
        let (doc, book) = crate::gelaende::erdarbeit::hanghaus::project().unwrap();
        let h = book.house.as_ref().unwrap();
        let scene = prepare(&doc, &book, None, 0., true);
        for (i, f) in h.levels.iter().enumerate() {
            let deck = &scene.decks[i];
            let faces = deck.finish.as_ref().expect("Bodenaufbau fehlt");
            let mut areas = [0f64; 2];
            for face in faces.iter() {
                let [a, b, c] = face.triangle;
                if face.horizontal {
                    areas[face.wall as usize] += ((b - a).side().dot(c - a).abs() * 0.5) as f64;
                } else {
                    for p in [a, b, c] {
                        assert!(p.2 >= deck.joint - 1e-5 && p.2 <= deck.top + 1e-5);
                    }
                }
            }
            assert!(areas[0] > 0. && areas[1] > 0.);
            let area = crate::platte::flaeche(&f.plate.outline) - h.cut_area(i);
            assert!((areas[0] + areas[1] - area).abs() < 1e-4);
            println!(
                "{} Belag {:.3} m², Wandfuß {:.3} m²",
                h.name(i),
                areas[0],
                areas[1]
            );
        }
        assert!(scene.decks.last().unwrap().finish.is_none());
    }
}
