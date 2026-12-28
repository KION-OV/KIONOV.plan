//! LAND-13 · Umgebung in der vorhandenen Szene. Ihre Dreiecke stehen am Ende
//! von `volumes`. Bildausschnitt und Schnittkappen gelten nur für das eigene
//! Modell.
use super::{fokus, Scene, V};
use crate::{detail::Book, grundstueck::umgebung::koerper, kern::Doc};
use ansicht3d::Rgb;

impl Scene {
    pub(super) fn add_umfeld(&mut self, doc: &Doc, book: &Book) {
        let u = koerper::bilden(&book.site);
        let origin = fokus::origin(doc, book);
        self.umfeld = u.flaechen.len();
        self.volumes.extend(u.flaechen.iter().map(|f| (f.points.map(|(p, z)| V::from(p - origin).z(z as f32)), f.color)));
        self.umfeldbild = u.ebenen;
    }
    /// Freie Dreiecke, nach denen sich der Bildausschnitt richtet. Gibt es
    /// sonst nichts zu sehen, ist das die Umgebung selbst.
    pub(super) fn eigene(&self) -> &[([V; 3], Rgb)] {
        let n = self.volumes.len() - self.umfeld;
        let leer = n == 0 && self.bricks.is_empty() && self.decks.is_empty() && self.lines.is_empty() && self.markers.is_empty();
        if leer { &self.volumes } else { &self.volumes[..n] }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{fenster::umfeldprobe, Camera};
    use crate::app::Plan;
    use crate::grundstueck::umgebung::{Ebenenart, Vorgang};
    use crate::grundstueck::Schritt;
    use eframe::egui::Context;

    fn plan() -> Box<Plan> {
        let mut p = Box::new(Plan::new(&Context::default()));
        p.doc = Default::default();
        p.book = Default::default();
        p.grundstueck_beispiel().unwrap();
        p
    }

    /// Die Szene des Fensters enthält die Umgebung, der Ausschnitt nicht.
    #[test]
    fn umgebung_steht_in_der_szene_und_aendert_den_ausschnitt_nicht() {
        let mut p = plan();
        let mit = umfeldprobe(&p);
        assert!(mit.umfeld > 0);
        assert_eq!(mit.umfeldbild.len(), 4);
        // Nachbarhaus 200, First 8,50 m über Projekt-Null.
        let dach = mit.volumes[mit.volumes.len() - mit.umfeld..].iter().flat_map(|(t, _)| *t).any(|v| (v.0 + 12.).abs() < 1e-4 && (v.1 + 18.).abs() < 1e-4 && (v.2 - 8.5).abs() < 1e-4);
        assert!(dach);
        let namen: Vec<String> = p.book.site.grundstueck.as_ref().unwrap().ebenen.iter().map(|e| e.name.clone()).collect();
        p.grundstueck_anwenden(None, namen.into_iter().map(|ebene| Schritt::Umgebung(Vorgang::Sichtbar { ebene, an: false })).collect()).unwrap();
        let ohne = umfeldprobe(&p);
        assert_eq!((ohne.umfeld, ohne.umfeldbild.len()), (0, 0));
        assert_eq!(ohne.volumes.len(), mit.volumes.len() - mit.umfeld);
        let [a, b] = [&mit, &ohne].map(|s| Camera::new(s, -0.65, 0.69, 800, 600));
        assert_eq!(a.scale, b.scale);
        let q = super::V(10., -10., 3.);
        assert_eq!((a.project(q).0, a.project(q).1), (b.project(q).0, b.project(q).1));
    }
    #[test]
    fn projekt_ohne_grundstueck_behaelt_seine_szene() {
        let mut p = Box::new(Plan::new(&Context::default()));
        p.sample_house();
        let s = umfeldprobe(&p);
        assert_eq!((s.umfeld, s.umfeldbild.len()), (0, 0));
        assert_eq!(s.eigene().len(), s.volumes.len());
    }
    #[test]
    fn nur_eine_ebene_ausgeblendet() {
        let mut p = plan();
        let g = p.book.site.grundstueck.as_ref().unwrap();
        let ebene = g.ebenen.iter().find(|e| e.art == Ebenenart::Nachbar).unwrap().name.clone();
        p.grundstueck_anwenden(None, vec![Schritt::Umgebung(Vorgang::Sichtbar { ebene: ebene.clone(), an: false })]).unwrap();
        let s = umfeldprobe(&p);
        assert!(s.umfeld > 0 && s.umfeldbild.iter().all(|e| e.name != ebene));
    }
}
