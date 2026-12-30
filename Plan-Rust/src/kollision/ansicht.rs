//! KOD-05 · Wartungsbereiche und Befunde im Grundriss.
use super::*;
use crate::app::{INK, RED, SUB, TEAL, WARNUNG, WHITE};
use eframe::egui::*;

pub(super) fn farbe(z: &Zustand) -> Color32 {
    match z {
        Zustand::Offen => RED,
        Zustand::Verfallen(_) | Zustand::Angefragt => WARNUNG,
        Zustand::Durchbruch(..) if z.offen() => RED,
        Zustand::Durchbruch(..) => WARNUNG,
        Zustand::Ausnahme => SUB,
    }
}

impl Plan {
    /// Bereiche stehen immer im Plan. Marken nur, wenn das Ergebnis zum
    /// gezeigten Planstand gehört.
    pub(crate) fn kollision_zeichnen(&self, p: &Painter, o: Pos2, scale: f32) {
        let angaben = &self.book.kollisionen;
        self.durchbruch_zeichnen(p, o, scale); // KOD-06
        if angaben.leer() && self.book.durchbruchsanfragen.leer() && self.kollision.wahl.is_none() {
            return;
        }
        let map = |a: Pt| o + vec2(a.x as f32, a.y as f32) * scale;
        let ebene = self.book.index();
        for (id, w) in &angaben.bereiche {
            let Ok((ix, q)) = raum(w, &self.book) else { continue };
            if ix != ebene {
                continue;
            }
            let ecken = q.ecken().map(map);
            p.add(Shape::convex_polygon(ecken.to_vec(), TEAL.gamma_multiply(0.08), Stroke::NONE));
            for i in 0..4 {
                let kante = [ecken[i], ecken[(i + 1) % 4]];
                p.extend(Shape::dashed_line(&kante, Stroke::new(1.2_f32, TEAL), 6., 4.));
            }
            let mitte = map((q.a + q.b) * 0.5);
            schrift(p, mitte, &format!("{} · {}", kennung(*id), w.name));
        }
        let Some(e) = self.kollision.dienst.aktuell(self.modellrevision()) else { return };
        let gewaehlt = |b: &Befund| self.kollision.wahl.as_ref() == Some(&b.schluessel);
        let hier = e.befunde.iter().filter(|b| b.ix == ebene);
        for b in hier.clone().filter(|b| !gewaehlt(b)).chain(hier.filter(|b| gewaehlt(b))) {
            let c = map(b.p);
            let farbe = farbe(&b.zustand);
            if gewaehlt(b) {
                schrift(p, c + vec2(0., -25.), &b.schluessel);
                p.circle_filled(c, 15., farbe.gamma_multiply(0.22));
            }
            p.circle(c, 8., WHITE, Stroke::new(1.8_f32, farbe));
            // Drei Zeichen, damit die Art auch ohne Farbe lesbar ist.
            let zeichen = match b.art {
                Art::Ueberschneidung => "×",
                Art::Wartung => "W",
                Art::Abstand => "A",
            };
            p.text(c, Align2::CENTER_CENTER, zeichen, FontId::proportional(11.), farbe);
        }
    }
}
fn schrift(p: &Painter, mitte: Pos2, text: &str) {
    let g = p.layout_no_wrap(text.to_owned(), FontId::proportional(11.), INK);
    let r = Rect::from_center_size(mitte, g.size());
    p.rect_filled(r.expand(2.), 3, WHITE.gamma_multiply(0.85));
    p.galley(r.min, g, INK);
}
