//! Gemeinsame Skala beider Reihen. Unterhalb der Pixelauflösung je
//! Intervall kleinsten und größten Wert in ihrer zeitlichen Reihenfolge zeigen.
use super::{zeit, Auswahl, Bilanz, Hour, Lang, Reihe};
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Sense, Shape, Stroke, Ui};
pub(super) const TINTE: [Color32; 2] = [
    Color32::from_rgb(0, 116, 132),
    Color32::from_rgb(178, 81, 31),
];

fn auszug(n: usize, spalten: usize, wert: impl Fn(usize) -> f64) -> Vec<usize> {
    let mut basis = Vec::with_capacity(n.min(2 * spalten + 2));
    if n == 0 {
        return basis;
    }
    if n <= spalten * 2 {
        return (0..n).collect();
    }
    basis.push(0);
    for j in 0..spalten {
        let start = j * n / spalten;
        let end = (j + 1) * n / spalten;
        let (mut tief, mut hoch) = (start, start);
        for k in start + 1..end {
            if wert(k) < wert(tief) {
                tief = k;
            }
            if wert(k) > wert(hoch) {
                hoch = k;
            }
        }
        basis.push(tief.min(hoch));
        basis.push(tief.max(hoch));
    }
    basis.push(n - 1);
    basis.dedup();
    basis
}
pub(super) fn zeichnen(
    ui: &mut Ui,
    l: Lang,
    w: &[Hour],
    a: Auswahl,
    reihen: [Option<Reihe<'_>>; 2],
    z: [Option<Bilanz>; 2],
    stunde: &mut usize,
) {
    let n = a.bis - a.von + 1;
    let (mut unten, mut oben) = (f64::INFINITY, f64::NEG_INFINITY);
    for b in z.iter().flatten() {
        unten = unten.min(b.tief);
        oben = oben.max(b.hoch);
    }
    if !unten.is_finite() || ui.available_width() < 180. {
        return;
    }
    if a.art.einheit() == "kWh" {
        unten = unten.min(0.);
    }
    let rand = ((oben - unten) * 0.07).max(if a.art.einheit() == "kWh" { 0.001 } else { 0.1 });
    if unten != 0. || oben == 0. {
        unten -= rand;
    }
    oben += rand;
    let (rect, antwort) =
        ui.allocate_exact_size(vec2(ui.available_width(), 158.), Sense::click_and_drag());
    let plot = egui::Rect::from_min_max(rect.min + vec2(65., 10.), rect.max - vec2(10., 23.));
    let p = ui.painter_at(rect);
    let farbe = ui.visuals().text_color();
    let linie = ui.visuals().widgets.noninteractive.bg_stroke.color;
    let text = FontId::proportional(11.);
    let x = |i: usize| {
        if n == 1 {
            plot.center().x
        } else {
            plot.left() + plot.width() * i as f32 / (n - 1) as f32
        }
    };
    let y = |v: f64| plot.bottom() - plot.height() * ((v - unten) / (oben - unten)) as f32;
    let index = |px: f32| {
        ((px - plot.left()).clamp(0., plot.width()) / plot.width() * (n - 1) as f32).round()
            as usize
    };
    for i in 0..=4 {
        let v = unten + (oben - unten) * i as f64 / 4.;
        p.hline(plot.x_range(), y(v), Stroke::new(1.0_f32, linie));
        p.text(
            pos2(plot.left() - 6., y(v)),
            Align2::RIGHT_CENTER,
            l.num(v, if oben - unten < 0.05 { 4 } else { 2 }),
            text.clone(),
            farbe,
        );
    }
    for (j, m) in reihen.iter().enumerate() {
        let (Some(r), Some(_)) = (m, z[j]) else {
            continue;
        };
        let wert = |i: usize| a.art.wert(&r.werte[a.von - 1 + i]);
        let punkte: Vec<_> = auszug(n, plot.width() as usize, wert)
            .into_iter()
            .map(|i| pos2(x(i), y(wert(i))))
            .collect();
        if punkte.len() > 1 {
            if j == 0 {
                p.add(Shape::line(punkte, Stroke::new(2.0_f32, TINTE[j])));
            } else {
                p.extend(Shape::dashed_line(
                    &punkte,
                    Stroke::new(1.7_f32, TINTE[j]),
                    6.,
                    4.,
                ));
            }
        }
    }
    if let Some(q) = antwort
        .interact_pointer_pos()
        .filter(|_| antwort.clicked() || antwort.dragged())
    {
        *stunde = a.von + index(q.x);
    }
    let hover = antwort
        .hover_pos()
        .filter(|q| plot.contains(*q))
        .map(|q| a.von + index(q.x));
    let cursor = |nr: usize, breit: f32| {
        let px = x(nr - a.von);
        p.vline(px, plot.y_range(), Stroke::new(breit, farbe));
        for (i, r) in reihen.iter().enumerate() {
            if let (Some(q), Some(_)) = (r, z[i]) {
                let v = a.art.wert(&q.werte[nr - 1]);
                p.circle_filled(pos2(px, y(v)), if i == 0 { 4. } else { 2.6 }, TINTE[i]);
            }
        }
    };
    cursor(*stunde, 1.3);
    if let Some(i) = hover {
        if i != *stunde {
            cursor(i, 0.6);
        }
        antwort.on_hover_ui(|ui| {
            ui.label(format!("{} UTC", zeit(w, i)));
            for (j, r) in reihen.iter().enumerate() {
                if let (Some(q), Some(_)) = (r, z[j]) {
                    ui.colored_label(
                        TINTE[j],
                        format!(
                            "{}   {} {}",
                            ["A", "B"][j],
                            l.num(a.art.wert(&q.werte[i - 1]), 4),
                            a.art.einheit()
                        ),
                    );
                }
            }
        });
    }
    p.text(
        pos2(plot.left(), rect.bottom() - 1.),
        Align2::LEFT_BOTTOM,
        zeit(w, a.von),
        text.clone(),
        farbe,
    );
    if n > 1 && plot.width() > 237. {
        p.text(
            pos2(plot.right(), rect.bottom() - 1.),
            Align2::RIGHT_BOTTOM,
            zeit(w, a.bis),
            text,
            farbe,
        );
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn spitzen_zwischen_zwei_bildpunkten_bleiben_sichtbar() {
        let a = super::auszug(8760, 113, |j| match j {
            4321 => -8.,
            4322 => 48.,
            _ => 20.,
        });
        assert_eq!(a.first(), Some(&0));
        assert_eq!(a.last(), Some(&8759));
        assert!(a.windows(2).all(|p| p[0] < p[1]));
        assert!(a.contains(&4321) && a.contains(&4322) && a.len() <= 228);
    }
}
