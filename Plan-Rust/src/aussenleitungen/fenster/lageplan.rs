//! Lageplan mit Gelände, Baugrube, Stützmauer, Haus und Leitungen. Klicks
//! setzen Punkte im Formular oder wählen ein Teil.
use super::super::ansicht::{malen, muster, zeichnung};
use super::*;
use crate::app::{EDGE, SUB, TEAL, WARNUNG};

/// Ausschnitt des Lageplans. Der Ausgangswert zeigt alles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Blick {
    zoom: f32,
    verschub: Vec2,
    /// Lage des Nullpunkts und Bildpunkte je Meter im letzten Bild.
    pub lage: (Pos2, f32),
}
impl Default for Blick {
    fn default() -> Self {
        Self { zoom: 1., verschub: Vec2::ZERO, lage: (Pos2::ZERO, 1.) }
    }
}

pub(super) fn zeigen(ui: &mut Ui, groesse: Vec2, u: &Umfeld, e: &mut Editor) -> Option<Tat> {
    let (r, p) = ui.allocate_painter(groesse, Sense::click_and_drag());
    let flaeche = r.rect;
    p.rect_filled(flaeche, 9, WHITE);
    let Editor { bild, blick, wahl, formular, .. } = e;
    let bild = bild.as_ref()?;
    let (leitungen, ergebnis) = stand(u, bild);
    let neu = match &bild.vorschau {
        Some(Ok(v)) => v.teil,
        _ => None,
    };
    let gelaende = u.book.site.koordination().ok();
    let haus = super::super::lauf::hausumriss(u.book);

    let mut alle: Vec<Pt> = u.doc.items.iter().flat_map(|i| [i.a, i.b]).collect();
    alle.extend(gelaende.iter().flat_map(|k| k.grenze()));
    alle.extend(haus.iter().flatten().copied());
    alle.extend(ergebnis.laeufe.iter().flat_map(|l| l.stellen.iter().map(|s| s.ort)));
    alle.extend(leitungen.schaechte.values().map(|s| s.ort));
    let erster = alle.first().copied();
    let (min, max) = erster.map_or((Pt::new(0., 0.), Pt::new(20., 15.)), |a| {
        alle.iter().fold((a, a), |(lo, hi), q| {
            (Pt::new(lo.x.min(q.x), lo.y.min(q.y)), Pt::new(hi.x.max(q.x), hi.y.max(q.y)))
        })
    });
    let mitte = (min + max) * 0.5;
    let frei = (flaeche.size() - vec2(50., 60.)).max(vec2(20., 20.));
    let passend = (frei.x / ((max.x - min.x) as f32).max(1.)).min(frei.y / ((max.y - min.y) as f32).max(1.)).max(0.01);
    if r.dragged() {
        blick.verschub += r.drag_delta();
    }
    if let Some(zeiger) = r.hover_pos() {
        let alt = blick.zoom;
        blick.zoom = (alt * ui.input(|i| i.zoom_delta())).clamp(0.3, 60.);
        // Die Stelle unter dem Zeiger bleibt stehen.
        let ab = zeiger - flaeche.center() - blick.verschub;
        blick.verschub += ab * (1. - blick.zoom / alt);
    }
    let scale = passend * blick.zoom;
    let o = flaeche.center() + blick.verschub - vec2(mitte.x as f32, mitte.y as f32) * scale;
    blick.lage = (o, scale);
    let map = |q: Pt| o + vec2(q.x as f32, q.y as f32) * scale;
    let ring = |k: &[Pt], s: Stroke| {
        for (i, q) in k.iter().enumerate() {
            p.line_segment([map(*q), map(k[(i + 1) % k.len()])], s);
        }
    };
    let klein = FontId::proportional(11.);
    let schrift = |q: Pt, t: &str| {
        p.text(map(q) + vec2(4., 3.), Align2::LEFT_TOP, t, klein.clone(), SUB);
    };

    // PLN-07: Die Beschriftungen weichen Legende und Hinweisen aus.
    let lauf = crate::text::bildschirm::beginnen(&p);
    if let Some(k) = &gelaende {
        let grenze = k.grenze();
        ring(&grenze, Stroke::new(1_f32, SUB));
        for g in &k.gruben {
            let punkte: Vec<Pos2> = g.ring.iter().map(|q| map(*q)).collect();
            p.add(Shape::convex_polygon(punkte, WARNUNG.gamma_multiply(0.08), Stroke::new(1.2_f32, WARNUNG)));
            for v in &g.verbau {
                p.line_segment(v.map(map), Stroke::new(3_f32, INK));
            }
            let ecke = g.ring.iter().copied().min_by(|a, b| (a.x + a.y).total_cmp(&(b.x + b.y)));
            schrift(ecke.unwrap_or(mitte), &format!("{} · {} m", g.name, zahl(g.sohle, 2)));
        }
        for (i, m) in k.mauern.iter().enumerate() {
            p.line_segment([map(m.a), map(m.b)], Stroke::new((m.breite as f32 * scale).max(3.), SUB));
            schrift(m.a, &format!("Stützmauer {}", i + 1));
        }
    }
    if let Some(k) = &haus {
        ring(k, Stroke::new(2_f32, INK));
    }
    let gewaehlt = neu.or(*wahl);
    // Schutzraum der gewählten Leitung als Streifen.
    if let Some(Teil::Leitung(i)) = gewaehlt {
        let breite = leitungen.leitungen.get(&i).and_then(|l| l.vorgaben.schutzraum.as_ref());
        if let (Some(b), Some(l)) = (breite, ergebnis.lauf(i)) {
            let s = Stroke::new((b.wert * 2.) as f32 * scale, TEAL.gamma_multiply(0.12));
            for [x, y] in l.strecken() {
                p.line_segment([map(x.ort), map(y.ort)], s);
            }
        }
    }
    malen(&p, &zeichnung(leitungen, &ergebnis.laeufe), gewaehlt, scale, map);

    // Ortungen: angefordert gefüllt, vorgeschlagen offen.
    let raute = |q: Pt, voll: bool| {
        let m = map(q);
        let ecken = [vec2(0., -8.), vec2(8., 0.), vec2(0., 8.), vec2(-8., 0.)].map(|v| m + v).to_vec();
        let fuellung = if voll { WARNUNG } else { WHITE };
        p.add(Shape::convex_polygon(ecken, fuellung, Stroke::new(1.8_f32, WARNUNG)));
    };
    for b in &ergebnis.bedarf {
        raute(b.ort, false);
    }
    for a in leitungen.ortungen.values() {
        raute(a.ort, true);
    }
    if let Some(f) = formular {
        let k: Vec<Pos2> = f.punkte().into_iter().map(map).collect();
        if !matches!(bild.vorschau, Some(Ok(_))) && k.len() > 1 {
            p.add(Shape::line(k.clone(), Stroke::new(2_f32, TEAL)));
        }
        for (i, q) in k.iter().enumerate() {
            p.circle(*q, 4., WHITE, Stroke::new(2_f32, TEAL));
            p.text(*q + vec2(6., 6.), Align2::LEFT_TOP, i + 1, klein.clone(), TEAL);
        }
    }
    p.rect_stroke(flaeche, 9, Stroke::new(1_f32, EDGE), StrokeKind::Inside);

    crate::text::bildschirm::fest(&p, || {
        // Legende der Lagegenauigkeit.
        if flaeche.width() > 520. {
            let mut x = flaeche.left() + 12.;
            let y = flaeche.top() + 16.;
            for h in Herkunft::ALLE {
                let k = [pos2(x, y), pos2(x + 30., y)];
                let s = Stroke::new(1.8_f32, SUB);
                match muster(h) {
                    Some([a, b]) => p.extend(Shape::dashed_line(&k, s, a, b)),
                    None => {
                        p.line_segment(k, s);
                    }
                }
                let t = p.text(pos2(x + 36., y), Align2::LEFT_CENTER, h.titel(), klein.clone(), SUB);
                x = t.right() + 18.;
            }
            raute_legende(&p, pos2(x + 8., y), &klein);
        }
        let hinweis = match formular {
            Some(f) => f.klickhinweis(),
            None => "Klick wählt eine Leitung oder einen Schacht.",
        };
        p.text(flaeche.left_bottom() + vec2(10., -8.), Align2::LEFT_BOTTOM, hinweis, klein.clone(), SUB);
        if flaeche.width() > 700. {
            let t = "Ziehen verschiebt, Strg+Mausrad zoomt";
            p.text(flaeche.right_bottom() + vec2(-10., -8.), Align2::RIGHT_BOTTOM, t, klein.clone(), SUB);
        }
    });
    lauf.ordnen(&p, None);
    if blick.zoom != 1. || blick.verschub != Vec2::ZERO {
        let ort = Rect::from_min_size(flaeche.right_top() + vec2(-106., 8.), vec2(98., 30.));
        if ui.put(ort, Button::new("Alles zeigen")).clicked() {
            *blick = Blick::default();
            return None;
        }
    }
    r.clicked().then(|| r.interact_pointer_pos()).flatten().map(|q| {
        let q = (q - o) / scale;
        Tat::Klick(Pt::new(q.x as f64, q.y as f64))
    })
}

fn raute_legende(p: &Painter, m: Pos2, schrift: &FontId) {
    let ecken = [vec2(0., -6.), vec2(6., 0.), vec2(0., 6.), vec2(-6., 0.)].map(|v| m + v).to_vec();
    p.add(Shape::convex_polygon(ecken, WHITE, Stroke::new(1.6_f32, WARNUNG)));
    p.text(m + vec2(12., 0.), Align2::LEFT_CENTER, "Ortung nötig, gefüllt angefordert", schrift.clone(), SUB);
}
