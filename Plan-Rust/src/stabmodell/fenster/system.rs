//! Seitenansicht des gerechneten Systems. Die Bauteilachsen kommen aus den
//! Stababschnitten. Ansicht und Kurven lesen dieselbe Station des Lastfalls.
use super::*;

pub(super) fn system(
    ui: &mut Ui,
    m: &Modell,
    teil: &str,
    wahl: &mut String,
    hoehe: f32,
    fall: usize,
    geschoss: &str,
) {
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
    let lasten = super::lastorte::an(m, teil, fall);
    if let Some(x) = super::lastorte::pfeile(ui, r, &klick, &lasten, bild, richtung, len, geschoss)
    {
        naechster = Some((&s.bauteil, x));
    }
    if let Some((q, x)) = marke {
        p.circle(q, 5., NAVY, Stroke::new(2.0f32, AQUA));
        p.text(
            q + vec2(0., 11.),
            Align2::CENTER_TOP,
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

pub(super) fn profil(ui: &mut Ui, book: &Book, teil: &str) {
    use crate::stuetze::Querschnitt;
    let Some((art, n)) = teil.split_once('/') else {
        return;
    };
    let Ok(n) = n.parse::<u32>() else { return };
    let (q, stoff, typ, lage) = match art {
        "stuetze" => {
            let Some(s) = book.tragwerk.stuetzen.get(&n) else {
                return;
            };
            (
                &s.querschnitt,
                &s.stoff,
                &s.typ,
                format!(
                    "Fuß X {} · Y {} m · {}°",
                    zahl(s.fuss.x, 2),
                    zahl(s.fuss.y, 2),
                    zahl(s.drehung, 1)
                ),
            )
        }
        "traeger" => {
            let Some(t) = book.tragwerk.traeger.get(&n) else {
                return;
            };
            (
                &t.querschnitt,
                &t.stoff,
                &t.typ,
                format!(
                    "L {} m · {} mm unter Decke",
                    zahl(t.laenge(), 3),
                    zahl(t.unter_decke * 1000., 1)
                ),
            )
        }
        _ => return,
    };
    let (b, h) = (q.breite() as f32, q.tiefe() as f32);
    if b <= 0. || h <= 0. {
        return;
    }
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(144., 124.), Sense::hover());
        let p = ui.painter_at(r);
        let k = (88. / b).min(88. / h);
        let f = Rect::from_center_size(r.center() - vec2(15., 10.), vec2(b * k, h * k));
        let farbe = Color32::from_rgb(125, 160, 179);
        if matches!(q, Querschnitt::Rund { .. }) {
            p.circle_filled(f.center(), f.width() / 2., farbe);
        } else if let Some([_, _, s, t]) = q.profil() {
            for y in [f.top(), f.bottom() - k * t as f32] {
                p.rect_filled(
                    Rect::from_min_size(pos2(f.left(), y), vec2(f.width(), k * t as f32)),
                    0,
                    farbe,
                );
            }
            p.rect_filled(
                Rect::from_center_size(f.center(), vec2(k * s as f32, f.height())),
                0,
                farbe,
            );
        } else {
            p.rect_filled(f, 0, farbe);
        }
        let st = Stroke::new(1f32, TEAL);
        p.hline(f.x_range(), f.bottom() + 5., st);
        p.vline(f.right() + 5., f.y_range(), st);
        p.text(
            f.center_bottom() + vec2(0., 8.),
            Align2::CENTER_TOP,
            format!("{:.0}", b * 1000.),
            sem(12.),
            TEAL,
        );
        p.text(
            f.right_center() + vec2(8., 0.),
            Align2::LEFT_CENTER,
            format!("{:.0}", h * 1000.),
            sem(12.),
            TEAL,
        );
        ui.vertical(|ui| {
            ui.label(bold(format!("{} · {}", kennung(teil), q.text()), 14.));
            ui.label(txt(
                crate::stuetze::stoff(stoff).map_or_else(|| "Baustoff offen".into(), |s| s.name)
            ));
            ui.label(txt(lage));
            ui.label(txt(format!("Planmodell · {} · Maße in mm", typ)));
        });
    });
}

/// Szenario des Referenzbüros. Die beiden ausgewiesenen Stationen an
/// der Einzellast bleiben mit demselben Lastfall vergleichbar.
impl Editor {
    pub(crate) fn sprung_vergleichen(&self, c: &Context, x: f64) -> bool {
        let Some((_, Ok(Some(modelle)))) = &self.stand else {
            return false;
        };
        let teil = self.bauteil.as_str();
        for m in modelle {
            let Some(v) = m.werte().and_then(|w| w.verlaeufe.get(teil)) else {
                continue;
            };
            if let Some(j) = v
                .stationen
                .windows(2)
                .position(|s| s[0].x == s[1].x && (s[0].x - x).abs() < 1e-6)
            {
                let key = stelle::id(m, teil);
                c.data_mut(|d| {
                    d.insert_temp(key, j);
                    d.insert_temp(key.with("Vergleich"), (j + 1, self.fall));
                });
                return true;
            }
        }
        false
    }
}

/// Lage im tatsächlichen Geschoss. Auch ein zweites, unabhängiges System
/// desselben Geschosses bleibt über den Grundriss erreichbar.
pub(super) fn lage(
    ui: &mut Ui,
    p: &Plan,
    modelle: &[Modell],
    geschoss: usize,
    teil: &str,
) -> Option<String> {
    let doc = p
        .book
        .house
        .as_ref()
        .map_or(&p.doc, |h| h.doc(&p.doc, geschoss));
    let staebe: Vec<_> = modelle
        .iter()
        .filter(|m| m.geschoss == geschoss)
        .flat_map(|m| &m.staebe)
        .collect();
    let xy = |q: [f64; 3]| pos2(q[0] as f32, q[1] as f32);
    let ort = |q: crate::kern::Pt| pos2(q.x as f32, q.y as f32);
    let mut rahmen = Rect::NOTHING;
    for s in &staebe {
        rahmen.extend_with(xy(s.von));
        rahmen.extend_with(xy(s.bis));
    }
    for w in doc
        .items
        .iter()
        .filter(|w| w.kind == crate::kern::Kind::Wall)
    {
        rahmen.extend_with(ort(w.a));
        rahmen.extend_with(ort(w.b));
    }
    let (r, klick) = ui.allocate_exact_size(vec2(ui.available_width(), 164.), Sense::click());
    let pen = ui.painter_at(r);
    pen.rect_filled(r, 2, PAPER);
    let k = ((r.width() - 28.) / rahmen.width().max(0.1))
        .min((r.height() - 34.) / rahmen.height().max(0.1));
    let bild = |z: Pos2| r.center() + vec2(0., 8.) + (z - rahmen.center()) * k;
    pen.text(
        r.left_top() + vec2(7., 4.),
        Align2::LEFT_TOP,
        format!("Lage · {}", p.book.level_name(geschoss)),
        sem(12.),
        INK,
    );
    for w in doc
        .items
        .iter()
        .filter(|w| w.kind == crate::kern::Kind::Wall)
    {
        pen.line_segment(
            [bild(ort(w.a)), bild(ort(w.b))],
            Stroke::new((k * w.thick as f32).clamp(1., 4.), Color32::from_gray(191)),
        );
    }
    let mut nah = None;
    let mut abstand = 10.;
    for aktiv in [false, true] {
        for s in staebe.iter().filter(|s| (s.bauteil == teil) == aktiv) {
            let a = bild(xy(s.von));
            let b = bild(xy(s.bis));
            let d = b - a;
            let farbe = if aktiv { TEAL } else { NAVY };
            if s.stuetze {
                pen.circle_filled(a, if aktiv { 5. } else { 3. }, farbe);
            } else {
                pen.line_segment(
                    [a, b],
                    Stroke::new(if aktiv { 4.0f32 } else { 2.0f32 }, farbe),
                );
            }
            if let Some(pos) = klick.hover_pos() {
                let dist = pos
                    .distance(a + d * ((pos - a).dot(d) / d.length_sq().max(0.01)).clamp(0., 1.));
                if dist < abstand {
                    abstand = dist;
                    nah = Some(s.bauteil.as_str());
                }
            }
        }
    }
    let ziel = nah?;
    klick
        .on_hover_text(format!("{} auswählen", kennung(ziel)))
        .clicked()
        .then(|| ziel.to_owned())
}
