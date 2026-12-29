//! Durchbrüche im Grundriss: durchgezogen, wenn die Öffnung im Modell ist,
//! sonst gestrichelt.
use super::*;
use crate::app::{GUT, INK, RED, TEAL, WARNUNG, WHITE};
use eframe::egui::*;

pub(super) fn farbe(s: &Stand) -> Color32 {
    match s {
        Stand::Angefragt => WARNUNG,
        Stand::Zugestimmt => TEAL,
        Stand::Hergestellt => GUT,
        Stand::Abgelehnt | Stand::NeuPruefen(_) => RED,
    }
}

impl Plan {
    /// Zeichnet nur, wenn die Lagen zum gezeigten Planstand gehören.
    pub(crate) fn durchbruch_zeichnen(&self, p: &Painter, o: Pos2, scale: f32) {
        let seite = &self.kollision.durchbruch;
        let Some((revision, eintraege)) = &seite.eintraege else { return };
        if *revision != self.modellrevision() {
            return;
        }
        let ebene = self.book.index();
        for e in eintraege {
            let Some((_, umriss)) = e.ort.as_ref().filter(|(ix, _)| *ix == ebene) else { continue };
            let ecken: Vec<Pos2> = umriss.iter().map(|q| o + vec2(q.x as f32, q.y as f32) * scale).collect();
            let farbe = farbe(&e.stand);
            let stark = if seite.wahl == Some(e.id) { 2.6_f32 } else { 1.6 };
            p.add(Shape::convex_polygon(ecken.clone(), farbe.gamma_multiply(0.1), Stroke::NONE));
            for (a, b) in ecken.iter().zip(ecken.iter().cycle().skip(1)) {
                if e.offen {
                    p.line_segment([*a, *b], Stroke::new(stark, farbe));
                } else {
                    p.extend(Shape::dashed_line(&[*a, *b], Stroke::new(stark, farbe), 5., 3.));
                }
            }
            // Der Zustand steht auch im Text, nicht nur in der Farbe.
            let zusatz = match e.stand {
                Stand::Angefragt => " angefragt",
                Stand::Abgelehnt => " abgelehnt",
                Stand::Zugestimmt => " zugestimmt",
                Stand::Hergestellt => "",
                Stand::NeuPruefen(_) => " neu prüfen",
            };
            let g = p.layout_no_wrap(format!("{}{zusatz}", kennung(e.id)), FontId::proportional(11.), INK);
            let unten = ecken.iter().fold(ecken[0], |a, b| pos2(a.x.max(b.x), a.y.max(b.y)));
            let r = Rect::from_min_size(unten + vec2(5., 4.), g.size());
            p.rect_filled(r.expand(2.), 3, WHITE.gamma_multiply(0.85));
            p.galley(r.min, g, INK);
        }
    }
}
