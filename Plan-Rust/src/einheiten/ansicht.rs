//! Farbiger Plan der Nutzungseinheiten. Farbe steht nie allein: Jeder Raum
//! trägt die Nummer seiner Einheit, der größte Raum den ganzen Namen.
use super::rechnung::Ergebnis;
use crate::app::{Plan, INK, TEAL, WHITE};
use crate::brandschutz::formen;
use crate::kern::Pt;
use eframe::egui::{epaint::Mesh, vec2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke};
use std::collections::BTreeMap;

/// Ton je Einheit. Wiederholt sich nach acht, die Nummer bleibt eindeutig.
pub(crate) fn ton(id: u32) -> Color32 {
    const T: [[u8; 3]; 8] = [
        [0, 120, 140],
        [150, 90, 180],
        [70, 130, 60],
        [176, 104, 10],
        [60, 90, 190],
        [170, 60, 110],
        [110, 100, 50],
        [90, 105, 125],
    ];
    let [r, g, b] = T[(id as usize).wrapping_sub(1) % T.len()];
    Color32::from_rgb(r, g, b)
}

pub(crate) fn fuellung(p: &Painter, kontur: &[Pt], farbe: Color32, map: &dyn Fn(Pt) -> Pos2) {
    let mut mesh = Mesh::default();
    for t in crate::platte::dreiecke(kontur) {
        let i = mesh.vertices.len() as u32;
        for q in t {
            mesh.colored_vertex(map(q), farbe);
        }
        mesh.add_triangle(i, i + 1, i + 2);
    }
    p.add(Shape::mesh(mesh));
}
pub(crate) fn marke(p: &Painter, at: Pos2, text: &str, farbe: Color32) {
    let g = p.layout_no_wrap(text.into(), FontId::proportional(11.), WHITE);
    let r = Rect::from_center_size(at, g.size() + vec2(8., 4.));
    p.rect_filled(r, 4_f32, farbe);
    p.galley(r.min + vec2(4., 2.), g, WHITE);
}

/// Größter Raum je Einheit im Geschoss. Dort steht der ganze Name.
pub(super) fn hauptraeume(s: &Ergebnis, ebene: usize) -> BTreeMap<u32, &str> {
    let mut out: BTreeMap<u32, (&str, f64)> = BTreeMap::new();
    for r in s.raeume.iter().filter(|r| r.ebene == ebene) {
        let Some(id) = r.einheit else { continue };
        let e = out.entry(id).or_insert((&r.key, r.flaeche));
        if r.flaeche > e.1 {
            *e = (&r.key, r.flaeche);
        }
    }
    out.into_iter().map(|(id, (key, _))| (id, key)).collect()
}

impl Plan {
    pub(crate) fn einheiten_zeichnen(&self, p: &Painter, o: Pos2, scale: f32) {
        let angaben = &self.book.einheiten;
        // Beim Wählen im Plan sieht man immer, was schon zugeordnet ist.
        let ausgeblendet = angaben.verborgen && self.einheiten.wahl_fuer().is_none();
        if ausgeblendet || (angaben.liste.is_empty() && !self.einheiten.fenster) {
            return;
        }
        let map = |q: Pt| o + vec2(q.x as f32, q.y as f32) * scale;
        let s = self.einheiten_stand();
        let ebene = self.book.index();
        let haupt = hauptraeume(&s, ebene);
        let kurz = |id: u32| {
            angaben.liste.get(&id).map_or_else(String::new, |e| {
                if e.nummer.is_empty() {
                    e.kennung()
                } else {
                    e.nummer.clone()
                }
            })
        };
        let rand = |ring: &[Pt], farbe: Color32, breite: f32| {
            let punkte: Vec<Pos2> = ring.iter().map(|q| map(*q)).collect();
            p.add(Shape::closed_line(punkte, Stroke::new(breite, farbe)));
        };
        for r in s.raeume.iter().filter(|r| r.ebene == ebene) {
            if let Some(id) = r.einheit {
                fuellung(p, &r.punkte, ton(id).gamma_multiply(0.24), &map);
                let ganz = haupt.get(&id) == Some(&r.key.as_str());
                let text = match angaben.liste.get(&id) {
                    Some(e) if ganz => e.titel(),
                    _ => kurz(id),
                };
                // Unter dem Raumstempel, damit Name und Fläche lesbar bleiben.
                marke(p, map(r.mitte) + vec2(0., 30.), &text, ton(id));
            }
            if self.einheiten.hervorgehoben(&r.key) {
                rand(&r.punkte, TEAL, 3.);
            }
        }
        for f in s.freie.iter().filter(|f| f.ebene == ebene) {
            let farbe = f.einheit.map_or(INK, ton);
            for form in &f.form {
                if let Some(ring) = form.first() {
                    let ring = formen::punkte(ring);
                    if f.einheit.is_some() {
                        fuellung(p, &ring, farbe.gamma_multiply(0.12), &map);
                    }
                    if self.einheiten.hervorgehoben(&f.key) {
                        rand(&ring, TEAL, 3.);
                    }
                }
            }
            if let (Some(id), Some(art)) = (f.einheit, f.art) {
                marke(p, map(f.mitte), &format!("{} · {}", kurz(id), art.titel()), farbe);
            }
        }
    }
}
