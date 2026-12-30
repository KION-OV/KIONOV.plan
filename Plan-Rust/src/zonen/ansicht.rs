//! Zonen im Grundriss und in 3D. Farbe steht nie allein: Jeder Raum trägt die
//! Kennung seiner Zone, der größte Raum je Geschoss den Namen. Unbeheizte Zonen
//! sind grau. Ein Vorschlag ist blasser und so beschriftet.
use super::stand::{Raumwert, Stufe, Ziel, Zonenstand, Zonenwert};
use crate::app::{Plan, TEAL, WARNUNG, WHITE};
use crate::einheiten::ansicht::{fuellung, marke, ton};
use crate::kern::Pt;
use eframe::egui::{epaint::Mesh, vec2, Align2, Color32, FontId, Painter, Pos2, Shape, Stroke};
use std::collections::BTreeMap;

pub(super) fn farbe(z: &Zonenwert) -> Color32 {
    if z.konditionierung.beheizt() || z.konditionierung.gekuehlt() {
        // Der achte Ton ist grau und bleibt den unbeheizten Zonen.
        ton((z.id.max(1) - 1) % 7 + 1)
    } else {
        ton(8)
    }
}
fn text(s: &Zonenstand, z: &Zonenwert, haupt: bool) -> String {
    let zusatz = if s.vorschlag { " (Vorschlag)" } else { "" };
    if haupt {
        format!("{} · {}{zusatz}", z.kennung(), z.name)
    } else {
        z.kennung()
    }
}
/// Größter Raum je Zone und Geschoss.
fn hauptraeume(s: &Zonenstand) -> BTreeMap<(usize, usize), usize> {
    let mut out: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    for (i, r) in s.raeume.iter().enumerate() {
        let Some(z) = r.zone else { continue };
        let e = out.entry((r.ix, z)).or_insert(i);
        if r.flaeche > s.raeume[*e].flaeche {
            *e = i;
        }
    }
    out
}

impl Plan {
    pub(crate) fn zonen_zeichnen(&self, p: &Painter, o: Pos2, scale: f32) {
        let Some(s) = self.zonen.hintergrund.stand() else { return };
        let map = |q: Pt| o + vec2(q.x as f32, q.y as f32) * scale;
        let ebene = self.book.index();
        let haupt = hauptraeume(&s);
        let deckung = if s.vorschlag { 0.14 } else { 0.26 };
        let rand = |r: &Raumwert, farbe: Color32, breite: f32| {
            let punkte: Vec<Pos2> = r.kontur.iter().map(|q| map(*q)).collect();
            p.add(Shape::closed_line(punkte, Stroke::new(breite, farbe)));
        };
        for (i, r) in s.raeume.iter().enumerate().filter(|(_, r)| r.ix == ebene) {
            // Unter dem Raumstempel, damit Name und Fläche lesbar bleiben.
            let ort = map(r.mitte) + vec2(0., 30.);
            match s.raumzone(i) {
                Some(z) => {
                    let c = farbe(z);
                    fuellung(p, &r.kontur, c.gamma_multiply(deckung), &map);
                    let gross = r.zone.is_some_and(|z| haupt.get(&(ebene, z)) == Some(&i));
                    marke(p, ort, &text(&s, z, gross), c);
                }
                None => {
                    rand(r, WARNUNG, 2.);
                    marke(p, ort, "ohne Zone", WARNUNG);
                }
            }
            if self.zonen.hervorgehoben(&s, i) {
                rand(r, TEAL, 3.);
            }
        }
        for b in s.befunde.iter().filter(|b| b.stufe == Stufe::Offen) {
            let ort = match b.ziel {
                Some(Ziel::Ort { ix, punkt }) if ix == ebene => punkt,
                Some(Ziel::Bauteil { ix, id }) if ix == ebene => {
                    let Some(w) = self.doc.items.iter().find(|i| i.id == id) else { continue };
                    (w.a + w.b) * 0.5
                }
                _ => continue,
            };
            // Räume ohne Zone sind schon beschriftet.
            if s.raeume.iter().any(|r| r.ix == ebene && r.zone.is_none() && r.mitte == ort) {
                continue;
            }
            p.circle(map(ort), 8., WHITE, Stroke::new(1.5f32, WARNUNG));
            p.text(map(ort), Align2::CENTER_CENTER, "!", FontId::proportional(12.), WARNUNG);
        }
    }

    /// Farbige Raumböden über dem 3D-Bild.
    pub(crate) fn zonen_raum(&self, p: &Painter, bild: impl Fn(Pt, f64) -> Option<Pos2>) {
        if !self.zonen_sichtbar() || bild(Pt::default(), 0.).is_none() {
            return;
        }
        let Some(s) = self.zonen.hintergrund.stand() else { return };
        let einzeln = (self.view.single && self.book.house.is_some()).then(|| self.book.index());
        let gap = self.bau.gap.max(0.) as f64;
        let haupt = hauptraeume(&s);
        for (i, r) in s.raeume.iter().enumerate().filter(|(_, r)| einzeln.is_none_or(|e| e == r.ix)) {
            let z = r.fussboden + r.ix as f64 * gap;
            let c = s.raumzone(i).map_or(WARNUNG, farbe);
            let mut mesh = Mesh::default();
            for t in crate::platte::dreiecke(&r.kontur) {
                let ecken = t.map(|q| bild(q, z));
                if let [Some(a), Some(b), Some(d)] = ecken {
                    let k = mesh.vertices.len() as u32;
                    for q in [a, b, d] {
                        mesh.colored_vertex(q, c.gamma_multiply(0.34));
                    }
                    mesh.add_triangle(k, k + 1, k + 2);
                }
            }
            p.add(Shape::mesh(mesh));
            let Some(at) = bild(r.mitte, z) else { continue };
            match s.raumzone(i) {
                Some(zone) if r.zone.is_some_and(|z| haupt.get(&(r.ix, z)) == Some(&i)) => {
                    marke(p, at, &text(&s, zone, true), c);
                }
                Some(_) => {}
                None => marke(p, at, "ohne Zone", WARNUNG),
            }
        }
    }
}
