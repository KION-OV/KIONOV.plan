//! BIM-11 · Lufträume und Rücksprünge öffnen die Geschossplatte im 3D-Bild:
//! Rohdecke, Bodenaufbau und Laibungen an der Kante.
use super::*;
use crate::teilgeschoss::platte as tp;

impl Deck {
    pub(super) fn oeffnen(&mut self, plate: &crate::gebaeude::Plate, origin: Pt, hole: Option<(Pt, Pt)>, loecher: &[Vec<Pt>]) {
        if loecher.is_empty() {
            return;
        }
        let local = |p: Pt| V::from(p - origin);
        let tris = tp::dreiecke(&tp::ringe(&plate.outline, hole, loecher));
        if tris.is_empty() {
            return;
        }
        self.triangles = tris.into_iter().map(|t| t.map(local)).collect();
        // Die Treppenöffnung bleibt in `well`. Hier stehen die übrigen Ränder.
        self.luft.clear();
        for (n, teil) in tp::ringe(&plate.outline, None, loecher).into_iter().enumerate() {
            for (i, r) in teil.into_iter().enumerate() {
                let r: Vec<V> = r.into_iter().map(local).collect();
                if n == 0 && i == 0 {
                    self.outline = r;
                } else {
                    self.luft.push((r, i > 0));
                }
            }
        }
        if let Some(faces) = self.finish.take() {
            let mut neu = Vec::with_capacity(faces.len());
            for f in faces.iter() {
                let p = f.triangle.map(|v| Pt::new(v.0 as f64 + origin.x, v.1 as f64 + origin.y));
                if f.horizontal {
                    let z = f.triangle[0].2;
                    neu.extend(tp::schneiden(p, loecher).into_iter().map(|t| f.mit(t.map(|q| local(q).z(z)))));
                } else {
                    let m = Pt::new((p[0].x + p[1].x + p[2].x) / 3., (p[0].y + p[1].y + p[2].y) / 3.);
                    if !loecher.iter().any(|l| crate::teilgeschoss::innen(l, m)) {
                        neu.push(f.mit(f.triangle));
                    }
                }
            }
            self.finish = Some(std::sync::Arc::new(neu));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::teilgeschoss::{Art, Auftrag};

    fn flaeche(d: &Deck) -> f32 {
        d.triangles
            .iter()
            .map(|[a, b, c]| ((b.0 - a.0) * (c.1 - a.1) - (c.0 - a.0) * (b.1 - a.1)).abs() / 2.)
            .sum()
    }
    fn rechteck(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<Pt> {
        vec![Pt::new(x0, y0), Pt::new(x1, y0), Pt::new(x1, y1), Pt::new(x0, y1)]
    }

    /// Abnahme: Ein Luftraum ohne mehrschichtige Decke ist im 3D-Bild offen.
    #[test]
    fn luftraum_oeffnet_die_geschossplatte_im_3d_bild() {
        let mut p = crate::teilgeschoss::plattentest::haus_ohne_decken();
        let bild = |p: &crate::app::Plan| {
            building_scene_with_book(&p.doc, p.book.house.as_ref().unwrap(), None, 0., false, &p.book)
        };
        let zu = bild(&p);
        assert!(zu.decks.iter().all(|d| d.luft.is_empty()));
        Auftrag::Bereich { art: Art::Luftraum, ebene: 0, bis: None, kontur: rechteck(0.5, 0.5, 4., 2.5) }
            .ausfuehren(&mut p)
            .unwrap();
        let offen = bild(&p);
        assert!((flaeche(&zu.decks[1]) - flaeche(&offen.decks[1]) - 7.).abs() < 1e-3);
        assert!((flaeche(&zu.decks[0]) - flaeche(&offen.decks[0])).abs() < 1e-3, "der Boden im EG bleibt");
        let d = &offen.decks[1];
        assert_eq!(d.luft.len(), 1);
        assert!(d.luft[0].1 && d.luft[0].0.len() == 4, "Laibung rund um den Luftraum");
        // Kein Dreieck der Platte oder des Bodenaufbaus liegt mehr im Luftraum.
        let origin = Pt::new(
            p.book.house.as_ref().unwrap().levels[0].plate.outline[0].x.round(),
            p.book.house.as_ref().unwrap().levels[0].plate.outline[0].y.round(),
        );
        let mitte = |t: &[V; 3]| Pt::new(((t[0].0 + t[1].0 + t[2].0) / 3.) as f64 + origin.x, ((t[0].1 + t[1].1 + t[2].1) / 3.) as f64 + origin.y);
        let drin = |q: Pt| q.x > 0.51 && q.x < 3.99 && q.y > 0.51 && q.y < 2.49;
        assert!(d.triangles.iter().all(|t| !drin(mitte(t))));
        if let Some(f) = &d.finish {
            assert!(f.iter().filter(|f| f.horizontal).all(|f| !drin(mitte(&f.triangle))));
        }
        // Rücksprung über die Ecke: Der Außenrand der Platte springt zurück.
        Auftrag::Bereich { art: Art::Ruecksprung, ebene: 0, bis: None, kontur: rechteck(-1., 6., 3., 9.) }
            .ausfuehren(&mut p)
            .unwrap();
        let eck = bild(&p);
        assert!(eck.decks[1].outline.len() > zu.decks[1].outline.len());
        assert!(flaeche(&eck.decks[1]) < flaeche(&offen.decks[1]) - 0.5);
    }

    /// Mehrere Geschosse: Jede Platte über dem Boden des Luftraums ist offen,
    /// mit und ohne Deckel, auch in der Explosionsansicht.
    #[test]
    fn luftraum_oeffnet_jede_platte_darueber() {
        let mut p = crate::teilgeschoss::plattentest::haus_ohne_decken();
        let mut book = p.book.clone();
        book.house.as_mut().unwrap().add(&p.doc, true).unwrap();
        let doc = p.doc.clone();
        p.load_project(doc, book, "Drei Geschosse");
        assert_eq!(p.book.house.as_ref().unwrap().levels.len(), 3);
        Auftrag::Bereich { art: Art::Luftraum, ebene: 0, bis: Some(2), kontur: rechteck(0.5, 0.5, 4., 2.5) }
            .ausfuehren(&mut p)
            .unwrap();
        let house = p.book.house.as_ref().unwrap();
        let voll = Deck::new(&house.levels[1].plate, Pt::default(), 0., false, false, None);
        for (cap, gap) in [(false, 0.), (true, 0.), (false, 1.5)] {
            let bild = building_scene_with_book(&p.doc, house, None, gap, cap, &p.book);
            assert!(bild.decks[0].luft.is_empty(), "der Boden im EG bleibt");
            for ix in [1, 2] {
                let d = &bild.decks[ix];
                assert_eq!(d.luft.len(), 1, "Platte {ix}, Deckel {cap}");
                assert!((flaeche(&voll) - flaeche(d) - 7.).abs() < 1e-3, "Platte {ix}");
            }
            if cap {
                assert!(bild.decks.last().unwrap().luft.is_empty(), "das Dach bleibt geschlossen");
            }
        }
    }
}
