//! Vorschau eines Netzes. Geänderte Dreiecke sind farbig gefüllt und
//! zusätzlich umrandet, damit die Farbe nicht allein steht.
use super::netz::{grenzen, kreuz, laenge, minus, skalar};
use super::*;
use crate::app::{EDGE, PAPER, SUB, WARNUNG};
use eframe::egui::{
    epaint::Mesh, vec2, Align2, Color32, FontId, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui,
    Vec2,
};

/// Höchstens so viele umrandete Dreiecke je Bild.
const MAX_RAND: usize = 4000;

#[derive(Clone, Copy, Debug)]
pub(super) struct Blick {
    gier: f64,
    neigung: f64,
    zoom: f64,
}
impl Default for Blick {
    fn default() -> Self {
        Self {
            gier: 0.6,
            neigung: 0.55,
            zoom: 1.,
        }
    }
}
impl Blick {
    /// Bildschirm rechts, Bildschirm unten, Tiefe zum Betrachter.
    fn drehen(&self, [x, y, z]: V) -> V {
        let (s, c) = self.gier.sin_cos();
        let (t, u) = self.neigung.sin_cos();
        let (a, b) = (c * x + s * y, c * y - s * x);
        [a, b * t - z * u, b * u + z * t]
    }
}

fn ton(grund: [u8; 3], n: V) -> Color32 {
    let l = laenge(n);
    // Offene Flächen sind von beiden Seiten sichtbar.
    let hell = if l > 0. {
        0.62 + 0.38 * (skalar(n, [0.36, 0.48, 0.8]) / l).abs()
    } else {
        1.
    };
    let [r, g, b] = grund.map(|v| (v as f64 * hell) as u8);
    Color32::from_rgb(r, g, b)
}

/// `rahmen` hält den Ausschnitt beim Wechsel zwischen zwei Ständen fest.
pub(super) fn zeichnen(
    ui: &mut Ui,
    groesse: Vec2,
    blick: &mut Blick,
    netz: Option<&Netz>,
    betont: &[usize],
    rahmen: Option<&Netz>,
) {
    let (r, antwort) = ui.allocate_exact_size(groesse, Sense::click_and_drag());
    let p = ui.painter_at(r.intersect(ui.clip_rect()));
    p.rect_filled(r, 10, PAPER);
    p.rect_stroke(r, 10, Stroke::new(1f32, EDGE), StrokeKind::Inside);
    let Some(n) = netz else {
        p.text(
            r.center(),
            Align2::CENTER_CENTER,
            "Ein Teil auswählen",
            FontId::proportional(14.),
            SUB,
        );
        return;
    };
    if antwort.dragged() {
        let d = antwort.drag_delta();
        blick.gier += d.x as f64 * 0.008;
        blick.neigung = (blick.neigung + d.y as f64 * 0.008).clamp(-1.5, 1.57);
    }
    if antwort.hovered() {
        blick.zoom = (blick.zoom * ui.input(|i| i.zoom_delta()) as f64).clamp(0.2, 40.);
    }
    if antwort.double_clicked() {
        *blick = Blick::default();
    }
    malen(&p, r, blick, n, betont, rahmen);
    p.text(
        r.left_bottom() + vec2(10., -8.),
        Align2::LEFT_BOTTOM,
        "Ziehen dreht, Strg+Mausrad zoomt, Doppelklick passt ein",
        FontId::proportional(12.),
        SUB,
    );
}

fn malen(
    p: &eframe::egui::Painter,
    r: Rect,
    blick: &Blick,
    n: &Netz,
    betont: &[usize],
    rahmen: Option<&Netz>,
) {
    let [lo, hi] = grenzen(
        n.punkte
            .iter()
            .chain(rahmen.into_iter().flat_map(|q| &q.punkte)),
    );
    let mitte: V = std::array::from_fn(|i| (lo[i] + hi[i]) * 0.5);
    let weit = laenge(minus(hi, lo)).max(1e-6);
    let mass = (r.width().min(r.height()) as f64 - 48.).max(20.) / weit * blick.zoom;
    let gedreht = n
        .punkte
        .iter()
        .map(|q| blick.drehen(minus(*q, mitte)))
        .collect::<Vec<V>>();
    let ort = |i: u32| -> Pos2 {
        let q = gedreht[i as usize];
        r.center() + vec2((q[0] * mass) as f32, (q[1] * mass) as f32)
    };
    let mut hervor = vec![false; n.flaechen.len()];
    for &i in betont {
        if let Some(h) = hervor.get_mut(i) {
            *h = true;
        }
    }
    let tiefe = |f: [u32; 3]| f.iter().map(|&i| gedreht[i as usize][2]).sum::<f64>();
    let mut folge = n
        .flaechen
        .iter()
        .enumerate()
        .map(|(i, f)| (tiefe(*f), i))
        .collect::<Vec<(f64, usize)>>();
    folge.sort_by(|a, b| a.0.total_cmp(&b.0));

    let mut bild = Mesh::default();
    let mut raender = Vec::new();
    for (_, i) in folge {
        let f = n.flaechen[i];
        let [a, b, c] = n.dreieck(f);
        let grund = if hervor[i] {
            [222, 142, 62]
        } else {
            [186, 199, 212]
        };
        let farbe = ton(grund, kreuz(minus(b, a), minus(c, a)));
        let ab = bild.vertices.len() as u32;
        let ecken = f.map(ort);
        for e in ecken {
            bild.colored_vertex(e, farbe);
        }
        bild.add_triangle(ab, ab + 1, ab + 2);
        if hervor[i] && raender.len() < MAX_RAND {
            raender.push(ecken);
        }
    }
    p.add(Shape::mesh(bild));
    for [a, b, c] in raender {
        p.add(Shape::closed_line(
            vec![a, b, c],
            Stroke::new(1f32, WARNUNG),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Von Hand: Der Blick senkrecht von oben zeigt den Grundriss.
    #[test]
    fn blick_von_oben_zeigt_den_grundriss() {
        let b = Blick {
            gier: 0.,
            neigung: std::f64::consts::FRAC_PI_2,
            zoom: 1.,
        };
        let q = b.drehen([1., 2., 3.]);
        for (ist, soll) in q.iter().zip([1., 2., 3.]) {
            assert!((ist - soll).abs() < 1e-12, "{q:?}");
        }
        // Waagrecht von vorn: rechts bleibt X, oben ist Z, vorn ist Y.
        let b = Blick { neigung: 0., ..b };
        assert_eq!(b.drehen([1., 2., 3.]), [1., -3., 2.]);
    }
}
