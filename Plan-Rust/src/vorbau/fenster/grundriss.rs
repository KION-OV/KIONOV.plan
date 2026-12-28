//! Grundriss im Arbeitsbereich: Wände des aktiven Geschosses mit allen
//! Vorbauten. Eine gültige Vorschau zeigt auch die neuen Wände.
use super::*;
use crate::app::{sem, EDGE, SUB, TEAL};
use crate::vorbau::ansicht::malen;

/// Ausschnitt. Der Ausgangswert zeigt das ganze Geschoss.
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
    let Editor { bild, blick, auswahl, formular, .. } = e;
    let bild = bild.as_ref()?;
    // Der Ausschnitt richtet sich nach dem übernommenen Stand mit Rand für
    // neue Vorbauten. So springt das Bild beim Eingeben nicht.
    let hier = |s: &&Stand| s.ebene == Some(bild.ebene);
    let punkte = bild.plan.items.iter().flat_map(|i| [i.a, i.b]);
    let punkte = punkte.chain(bild.bisher.iter().filter(hier).flat_map(|s| s.umriss.iter().copied()));
    let (mut min, mut max) = (Pt::new(f64::INFINITY, f64::INFINITY), Pt::new(f64::NEG_INFINITY, f64::NEG_INFINITY));
    for q in punkte {
        min = Pt::new(min.x.min(q.x), min.y.min(q.y));
        max = Pt::new(max.x.max(q.x), max.y.max(q.y));
    }
    if min.x > max.x {
        p.text(flaeche.center(), Align2::CENTER_CENTER, "Dieses Geschoss ist leer.", sem(14.), SUB);
        return None;
    }
    let rand = Pt::new(1.5, 1.5);
    (min, max) = (min - rand, max + rand);
    let mitte = (min + max) * 0.5;
    let frei = flaeche.size() - vec2(30., 60.);
    let passend = (frei.x / ((max.x - min.x) as f32).max(1.)).min(frei.y / ((max.y - min.y) as f32).max(1.)).max(0.01);
    if r.dragged() {
        blick.verschub += r.drag_delta();
    }
    if let Some(zeiger) = r.hover_pos() {
        let alt = blick.zoom;
        blick.zoom = (alt * ui.input(|i| i.zoom_delta())).clamp(0.4, 24.);
        // Die Stelle unter dem Zeiger bleibt stehen.
        let ab = zeiger - flaeche.center() - blick.verschub;
        blick.verschub += ab * (1. - blick.zoom / alt);
    }
    let scale = passend * blick.zoom;
    let o = flaeche.center() + blick.verschub - vec2(mitte.x as f32, mitte.y as f32) * scale;
    blick.lage = (o, scale);
    let map = |q: Pt| o + vec2(q.x as f32, q.y as f32) * scale;

    match &bild.vorschau {
        Some(Ok(w)) => {
            let plan = ohne_masse(&w.doc);
            crate::planbild::draw_layers(&p, &plan, &w.book, o, scale, None, &[], None);
        }
        _ => {
            crate::planbild::draw_layers(&p, &bild.plan, u.book, o, scale, None, &[], None);
        }
    }
    let gewaehlt = match (&*formular, &*auswahl) {
        (Some(f), _) => Some(f.id()),
        (None, Auswahl::Vorbau(id)) => Some(id.as_str()),
        _ => None,
    };
    for s in bild.gezeigt().iter().filter(hier) {
        malen(&p, s, scale, gewaehlt == Some(s.id.as_str()), map);
    }
    // Gewählte Stelle an der Wand mit der Richtung nach außen.
    let stelle = match (&*formular, &*auswahl) {
        (Some(f), _) => f.stelle(),
        (None, Auswahl::Wand(s)) => Some(*s),
        _ => None,
    };
    if let Some((s, f)) = stelle.and_then(|s| Some((s, Flucht::neu(u.doc, u.book, s.wand, s.seite)?))) {
        if f.ebene == bild.ebene {
            let (a, b) = (map(f.punkt(s.mitte, 0.)), map(f.punkt(s.mitte, 0.5)));
            p.line_segment([map(f.punkt(0., 0.)), map(f.punkt(f.laenge, 0.))], Stroke::new(3_f32, TEAL));
            p.arrow(a, b - a, Stroke::new(2_f32, TEAL));
            p.circle_filled(a, 5., TEAL);
        }
    }
    p.rect_stroke(flaeche, 9, Stroke::new(1_f32, EDGE), StrokeKind::Inside);
    let klein = FontId::proportional(11.);
    let hinweis = if formular.is_some() {
        "Klick neben eine Wand setzt Wand, Seite und Mitte."
    } else {
        "Klick neben eine Wand wählt die Seite für einen neuen Vorbau."
    };
    p.text(flaeche.left_bottom() + vec2(10., -8.), Align2::LEFT_BOTTOM, hinweis, klein.clone(), SUB);
    if flaeche.width() > 760. {
        let text = "Ziehen verschiebt, Strg+Mausrad zoomt";
        p.text(flaeche.right_bottom() + vec2(-10., -8.), Align2::RIGHT_BOTTOM, text, klein, SUB);
    }
    let klick = r.clicked().then(|| r.interact_pointer_pos()).flatten().map(|q| {
        let q = (q - o) / scale;
        Tat::Klick(Pt::new(q.x as f64, q.y as f64))
    });
    if blick.zoom != 1. || blick.verschub != Vec2::ZERO {
        let ort = Rect::from_min_size(flaeche.right_top() + vec2(-106., 8.), vec2(98., 30.));
        if ui.put(ort, Button::new("Alles zeigen")).clicked() {
            *blick = Blick::default();
            return None;
        }
    }
    klick
}
