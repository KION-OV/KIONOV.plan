//! Seitenansicht des gerechneten Systems. Die Bauteilachsen kommen aus den
//! Stababschnitten. Ansicht und Kurven lesen dieselbe Station des Lastfalls.
use super::*;

pub(super) fn system(ui: &mut Ui, m: &Modell, teil: &str, wahl: &mut String, hoehe: f32) {
    let v = m.werte().and_then(|w| w.verlaeufe.get(teil));
    let station = v.and_then(|v| {
        let index = ui
            .data(|d| d.get_temp::<usize>(stelle::id(m, teil)))
            .unwrap_or(v.stationen.len().saturating_sub(1) / 2);
        v.stationen.get(index)
    });
    let (r, klick) = ui.allocate_exact_size(vec2(ui.available_width(), hoehe), Sense::click());
    let p = ui.painter_at(r);
    p.rect_filled(r, 3, NAVY);
    let Some(s) = m.staebe.iter().find(|s| s.bauteil == teil) else {
        return;
    };
    let richtung = if s.stuetze {
        if let Some(t) = m.staebe.iter().find(|t| !t.stuetze) {
            [t.bis[0] - t.von[0], t.bis[1] - t.von[1]]
        } else {
            [1., 0.]
        }
    } else {
        [s.bis[0] - s.von[0], s.bis[1] - s.von[1]]
    };
    let len = richtung[0].hypot(richtung[1]).max(1e-8);
    let proj = |q: [f64; 3]| {
        pos2(
            (((q[0] - s.von[0]) * richtung[0] + (q[1] - s.von[1]) * richtung[1]) / len) as f32,
            -(q[2] - s.von[2]) as f32,
        )
    };
    let mut rahmen = Rect::NOTHING;
    for stab in &m.staebe {
        rahmen.extend_with(proj(stab.von));
        rahmen.extend_with(proj(stab.bis));
    }
    let feld = r.shrink2(vec2(38., 55.));
    let faktor =
        (feld.width() / rahmen.width().max(0.01)).min(feld.height() / rahmen.height().max(0.01));
    let bild = |q| feld.center() + (proj(q) - rahmen.center()) * faktor;
    let mut naechster = None;
    let mut abstand = 12.;
    let mut marke = None;
    let linie = Color32::from_rgb(157, 181, 200);
    p.text(
        r.left_top() + vec2(12., 12.),
        Align2::LEFT_TOP,
        format!(
            "Seitenansicht · {}  /  {} Stäbe",
            kennung(teil),
            m.staebe.len()
        ),
        sem(13.),
        WHITE,
    );
    for aktiv in [false, true] {
        for t in m.staebe.iter().filter(|t| (t.bauteil == teil) == aktiv) {
            let a = bild(t.von);
            let b = bild(t.bis);
            let d = b - a;
            let l = d.length_sq();
            p.line_segment(
                [a, b],
                Stroke::new(
                    if aktiv { 5.0f32 } else { 2.0f32 },
                    if aktiv { AQUA } else { linie },
                ),
            );
            for (ort, gelenk) in [a, b].into_iter().zip(t.gelenke) {
                if gelenk {
                    p.circle(ort, 3.5, NAVY, Stroke::new(1.3f32, WHITE));
                }
            }
            if let Some(pos) = klick.interact_pointer_pos() {
                let u = ((pos - a).dot(d) / l.max(0.01)).clamp(0., 1.);
                let dist = pos.distance(a + d * u);
                if dist < abstand {
                    abstand = dist;
                    naechster = Some((&t.bauteil, t.ab + f64::from(u) * t.laenge()));
                }
            }
            if let Some(st) = station
                .filter(|st| aktiv && st.x >= t.ab - 1e-6 && st.x <= t.ab + t.laenge() + 1e-6)
            {
                marke = Some((a + d * ((st.x - t.ab) / t.laenge().max(1e-8)) as f32, st.x));
            }
        }
    }
    for l in m.lager.iter().filter(|l| l.art != Lagerart::Hilfe) {
        let q = bild(l.ort);
        if l.art == Lagerart::Decke {
            p.rect_stroke(
                Rect::from_center_size(q, vec2(12., 12.)),
                0,
                Stroke::new(1.0f32, linie),
                StrokeKind::Inside,
            );
        } else {
            p.add(Shape::convex_polygon(
                vec![q, q + vec2(-7., 10.), q + vec2(7., 10.)],
                linie,
                Stroke::NONE,
            ));
        }
    }
    if let Some((q, x)) = marke {
        p.circle(q, 5., NAVY, Stroke::new(2.0f32, AQUA));
        p.text(
            q - vec2(0., 11.),
            Align2::CENTER_BOTTOM,
            format!("{} m", zahl(x, 2)),
            sem(12.),
            AQUA,
        );
    }
    p.text(
        r.left_bottom() + vec2(12., -10.),
        Align2::LEFT_BOTTOM,
        "△ Fuß / Wand    □ Decke    ○ Gelenk",
        FontId::proportional(11.),
        linie,
    );
    if let Some((key, x)) = naechster {
        *wahl = key.clone();
        if let Some(v) = m.werte().and_then(|w| w.verlaeufe.get(key)) {
            if let Some((j, _)) = v
                .stationen
                .iter()
                .enumerate()
                .min_by(|(_, a), (_, b)| (a.x - x).abs().total_cmp(&(b.x - x).abs()))
            {
                ui.data_mut(|d| d.insert_temp(stelle::id(m, key), j));
                ui.ctx().request_repaint();
            }
        }
    }
}
