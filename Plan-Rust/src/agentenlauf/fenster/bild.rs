//! Der Schnitt verläuft parallel zur Wand durch die Rohöffnung. Alle drei
//! Projektionen lesen die beiden vom Kern geprüften Öffnungskanten.
use super::*;
use crate::app::{EDGE, INK, PAPER, SUB, TEAL};

pub(super) fn zeigen(g: &Gespraech, p: &Plan, ui: &mut Ui) -> Option<Fenster> {
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(vec2(w, 180.), Sense::hover());
    let pen = ui.painter_at(r);
    pen.rect_filled(r, 8., PAPER);
    let mut wahl = None;
    let alle: Vec<_> = g.kandidaten().collect();
    let id = g
        .fokus
        .filter(|id| g.gewaehlt().contains(id))
        .or_else(|| g.gewaehlt().first().copied());
    if let Some((f, d)) = id
        .and_then(|id| {
            Some((
                alle.iter().find(|f| f.alt.id == id)?,
                g.bild.as_ref()?.diff.iter().find(|d| d.alt.id == id)?,
            ))
        })
        .filter(|_| g.ansicht != 0)
    {
        let wand = &f.wand;
        let len = wand.a.dist(wand.b);
        let x = |q: Pt| (q.x - wand.a.x) * (wand.b.x - wand.a.x) / len + (q.y - wand.a.y) * (wand.b.y - wand.a.y) / len;
        let mitte = (x(d.alt.a) + x(d.alt.b)) / 2.;
        let halb = (d.neu.a.dist(d.neu.b) * 0.85).max(wand.height * 0.68);
        let a = (mitte - halb).max(0.);
        let b = (mitte + halb).min(len);
        let drei = g.ansicht == 2;
        let k = if drei { 0.22 } else { 0. };
        let scale = ((w - 40.) as f64 / (b - a + wand.thick)).min(135. / (wand.height + k * (b - a) + wand.thick));
        let pt = |u: f64, y: f64, z: f64| {
            r.center()
                + vec2(
                    ((u - (a + b) / 2. + y * 0.72) * scale) as f32,
                    ((wand.height / 2. - z - y * 0.60 + k * (u - (a + b) / 2.)) * scale) as f32,
                )
        };
        let poly = |punkte: [Pos2; 4], farbe| {
            pen.add(Shape::convex_polygon(punkte.to_vec(), farbe, Stroke::new(0.8f32, SUB)));
        };
        let (l, h) = (x(d.neu.a).min(x(d.neu.b)), x(d.neu.a).max(x(d.neu.b)));
        let (u, o) = (d.neu.sill, d.neu.sill + d.neu.height);
        for (x1, x2, z1, z2) in [
            (a, l, 0., wand.height),
            (h, b, 0., wand.height),
            (l, h, 0., u),
            (l, h, o, wand.height),
        ] {
            poly([pt(x1, 0., z1), pt(x2, 0., z1), pt(x2, 0., z2), pt(x1, 0., z2)], EDGE);
        }
        let blass = Color32::from_rgb(180, 226, 231);
        if drei {
            let t = wand.thick;
            for (x1, x2, z) in [(a, b, wand.height), (l, h, u)] {
                poly(
                    [pt(x1, 0., z), pt(x2, 0., z), pt(x2, t, z), pt(x1, t, z)],
                    Color32::WHITE,
                );
            }
            for (x, z1, z2) in [(b, 0., wand.height), (l, u, o)] {
                poly([pt(x, 0., z1), pt(x, t, z1), pt(x, t, z2), pt(x, 0., z2)], blass);
            }
        }
        for item in [&d.alt, &d.neu] {
            let color = if item == &d.alt { SUB } else { TEAL };
            for q in [item.a, item.b] {
                pen.line_segment([pt(x(q), 0., u), pt(x(q), 0., o)], Stroke::new(2f32, color));
            }
        }
        pen.text(
            r.center_bottom() - vec2(0., 3.),
            Align2::CENTER_BOTTOM,
            format!("F-{:02}   {} → {}", f.alt.id, mm(&d.alt), mm(&d.neu)),
            FontId::proportional(12.),
            INK,
        );
        return None;
    }
    let ix = g.ebene.filter(|i| *i != usize::MAX).unwrap_or(p.book.index());
    let doc = crate::listen::plan(&p.doc, &p.book, ix);
    let mut bounds = Rect::NOTHING;
    let pos = |q: Pt| pos2(q.x as f32, q.y as f32);
    for o in doc.items.iter().chain(alle.iter().map(|f| &f.alt)) {
        bounds.extend_with(pos(o.a));
        bounds.extend_with(pos(o.b));
    }
    if !bounds.is_finite() {
        return None;
    }
    let scale = ((r.width() - 46.) / bounds.width().max(0.1)).min((r.height() - 44.) / bounds.height().max(0.1));
    let pt = |q: Pt| r.center() + (pos(q) - bounds.center()) * scale;
    for o in doc.items.iter().filter(|o| o.kind == Kind::Wall) {
        pen.line_segment([pt(o.a), pt(o.b)], Stroke::new((o.thick as f32 * scale).max(1.), SUB));
    }
    let mut markiert = BTreeSet::new();
    for f in alle {
        let id = f.alt.id;
        let a = pt(f.alt.a);
        let b = pt(f.alt.b);
        let m = a + (b - a) * 0.5;
        let neu = g.bild.as_ref().and_then(|b| b.diff.iter().find(|d| d.alt.id == id));
        let farbe = if g.gewaehlt().contains(&id) { TEAL } else { SUB };
        if let Some(d) = neu {
            pen.line_segment([pt(d.neu.a), pt(d.neu.b)], Stroke::new(8f32, TEAL));
        }
        pen.line_segment(
            [a, b],
            Stroke::new(
                if neu.is_some() { 3f32 } else { 6f32 },
                if neu.is_some() { Color32::WHITE } else { farbe },
            ),
        );
        if markiert.insert((m.x.round() as i32, m.y.round() as i32)) {
            let hit = ui
                .interact(
                    Rect::from_center_size(m, vec2(22., 22.)),
                    ui.id().with(("fenster", id)),
                    Sense::click(),
                )
                .on_hover_text(f.name(&p.book));
            if hit.clicked() {
                wahl = Some(f.clone())
            }
            if hit.hovered() || Some(id) == g.fokus {
                pen.circle_stroke(m, 10., Stroke::new(1.5f32, INK));
            }
            if g.ebene.is_some() {
                let versatz = (m - r.center()).normalized() * 14.;
                pen.text(
                    m + versatz,
                    Align2::CENTER_CENTER,
                    format!("{id}"),
                    FontId::proportional(11.),
                    INK,
                );
            }
        }
    }
    wahl
}

impl Plan {
    /// Direkt an der Öffnung bleibt das gezeichnete Fenster sichtbar.
    /// Nur das Schild nimmt den Klick für die noch offene Rückfrage an.
    pub(crate) fn fenster_markieren(&mut self, ui: &mut Ui, pen: &Painter, map: impl Fn(Pt) -> Pos2) {
        let g = &self.agentenlauf.fenster;
        if !self.rahmen.agent.offen || !g.aktiv || g.stand != Some(marke(self)) {
            return;
        }
        let mut klick = None;
        let mut schilder = Vec::<Rect>::new();
        let kandidaten = g.kandidaten().filter(|f| f.ebene == self.book.index());
        let fragen = g.garten && g.seite.is_none() || g.bad_offen() || g.auswahl.contains(&0);
        let ids = g.gewaehlt();
        for f in kandidaten {
            let id = f.alt.id;
            let mitte = map(f.alt.a).lerp(map(f.alt.b), 0.5);
            if !pen.clip_rect().contains(mitte) {
                continue;
            }
            let farbe = if ids.contains(&id) { TEAL } else { SUB };
            let neu = g.bild.as_ref().and_then(|b| b.diff.iter().find(|d| d.alt.id == id));
            let (a, b) = neu.map_or((f.alt.a, f.alt.b), |d| (d.neu.a, d.neu.b));
            let richtung = if let Some(s) = f.seite {
                let rad = (s as f32 / 100.).to_radians();
                vec2(rad.cos(), rad.sin())
            } else {
                vec2(0., -1.)
            };
            let abstand = richtung * 13.;
            let strich = Stroke::new(2.5f32, farbe);
            pen.line_segment([map(a) + abstand, map(b) + abstand], strich);
            for punkt in [a, b] {
                pen.line_segment([map(punkt) + richtung * 9., map(punkt) + richtung * 17.], strich);
            }
            if let Some(d) = neu {
                for (alt, nach) in [(d.alt.a, d.neu.a), (d.alt.b, d.neu.b)] {
                    pen.line_segment([map(alt), map(nach)], Stroke::new(6f32, farbe));
                }
            }
            let text = if !ids.contains(&id) {
                format!("F-{id:02} · bleibt")
            } else if neu.is_some() {
                format!("F-{id:02} · {:+} mm", g.delta.unwrap_or_default())
            } else {
                format!("F-{id:02}")
            };
            let font = FontId::proportional(12.);
            let breite = pen.layout_no_wrap(text.clone(), font.clone(), farbe).size().x + 14.;
            let mut r = Rect::from_center_size(
                mitte + richtung * (29. + richtung.x.abs() * breite * 0.5),
                vec2(breite, 22.),
            );
            if !pen.clip_rect().contains_rect(r) {
                r = Rect::from_center_size(mitte - richtung * (29. + richtung.x.abs() * breite * 0.5), r.size());
            }
            if schilder.iter().any(|a| a.intersects(r)) {
                continue;
            }
            schilder.push(r);
            pen.rect_filled(r, 5., farbe);
            pen.text(r.center(), Align2::CENTER_CENTER, text, font, Color32::WHITE);
            if fragen
                && ui
                    .interact(r, ui.id().with(("Fensterrückfrage", id)), Sense::click())
                    .on_hover_text(f.name(&self.book))
                    .clicked()
            {
                klick = Some(f.clone())
            }
        }
        if let Some(f) = klick {
            let mut g = std::mem::take(&mut self.agentenlauf.fenster);
            g.waehlen(&f);
            g.neu(self, Some(ui.ctx()));
            self.agentenlauf.fenster = g;
        }
    }
}
