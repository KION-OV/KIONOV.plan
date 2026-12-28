//! Grundriss einer Ebene mit Rampen, Schächten und Aufzügen. Klicks setzen
//! Punkte im Formular oder wählen ein Bauteil.
use super::*;
use crate::app::{EDGE, SUB, TEAL};

/// Ausschnitt des Grundrisses. Der Ausgangswert zeigt die ganze Ebene.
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

/// Umschließendes Rechteck von Plan, Platte und Bauteilen.
fn rahmen(doc: &Doc, book: &Book, ebene: usize) -> Option<(Pt, Pt)> {
    let mut p: Vec<Pt> = doc.items.iter().flat_map(|i| [i.a, i.b]).collect();
    if let Some(h) = &book.house {
        p.extend(h.levels.get(ebene).iter().flat_map(|l| l.plate.outline.iter().copied()));
    }
    p.extend(ansicht::rechtecke(book, ebene).into_iter().flat_map(|(a, b)| [a, b]));
    let erster = *p.first()?;
    Some(p.iter().fold((erster, erster), |(a, b), q| {
        (Pt::new(a.x.min(q.x), a.y.min(q.y)), Pt::new(b.x.max(q.x), b.y.max(q.y)))
    }))
}

pub(super) fn zeigen(ui: &mut Ui, groesse: Vec2, u: &Umfeld, e: &mut Editor) -> Option<Tat> {
    let (r, p) = ui.allocate_painter(groesse, Sense::click_and_drag());
    let flaeche = r.rect;
    p.rect_filled(flaeche, 9, WHITE);
    let Editor { bild, blick, wahl, formular, ebene, .. } = e;
    let (ebene, bild) = (*ebene, bild.as_ref()?);
    let (book, neu) = match &bild.vorschau {
        Some(Ok(v)) => (&v.book, v.bauteil),
        _ => (u.book, None),
    };
    let doc = u.book.house.as_ref().map_or(u.doc, |h| h.doc(u.doc, ebene));
    let (min, max) = rahmen(doc, u.book, ebene).unwrap_or((Pt::new(0., 0.), Pt::new(10., 8.)));
    let mitte = (min + max) * 0.5;
    let frei = flaeche.size() - vec2(70., 90.);
    let passend = (frei.x / ((max.x - min.x) as f32).max(1.)).min(frei.y / ((max.y - min.y) as f32).max(1.)).max(0.01);
    if r.dragged() {
        blick.verschub += r.drag_delta();
    }
    if let Some(zeiger) = r.hover_pos() {
        let alt = blick.zoom;
        blick.zoom = (alt * ui.input(|i| i.zoom_delta())).clamp(0.3, 24.);
        // Die Stelle unter dem Zeiger bleibt stehen.
        let ab = zeiger - flaeche.center() - blick.verschub;
        blick.verschub += ab * (1. - blick.zoom / alt);
    }
    let scale = passend * blick.zoom;
    let o = flaeche.center() + blick.verschub - vec2(mitte.x as f32, mitte.y as f32) * scale;
    blick.lage = (o, scale);
    let map = |q: Pt| o + vec2(q.x as f32, q.y as f32) * scale;

    if let Some(k) = u.book.house.as_ref().and_then(|h| h.levels.get(ebene)).map(|l| &l.plate.outline) {
        let mut ring: Vec<Pos2> = k.iter().map(|q| map(*q)).collect();
        ring.extend(ring.first().copied());
        p.extend(Shape::dashed_line(&ring, Stroke::new(1_f32, SUB), 6., 4.));
    }
    let mut blass = p.clone();
    blass.multiply_opacity(0.45);
    crate::planbild::draw_layers(&blass, doc, u.book, o, scale, None, &[], None);
    if let Some(h) = &u.book.house {
        for s in &h.stairs {
            if s.lower == ebene || s.lower + 1 == ebene && s.art.ziel.is_none() {
                crate::treppen_ui::draw_stair(&blass, o, scale, s, s.lower != ebene, false);
            }
        }
    }
    ansicht::malen(&p, book, ebene, scale, neu.or(*wahl), map);
    if let Some(f) = formular {
        let k: Vec<Pos2> = f.punkte().into_iter().map(map).collect();
        for q in &k {
            p.circle_filled(*q, 4., WHITE);
            p.circle_stroke(*q, 4., Stroke::new(2_f32, TEAL));
        }
        if !matches!(bild.vorschau, Some(Ok(_))) && k.len() > 1 {
            p.add(Shape::line(k, Stroke::new(2_f32, TEAL)));
        }
    }
    p.rect_stroke(flaeche, 9, Stroke::new(1_f32, EDGE), StrokeKind::Inside);
    let klein = FontId::proportional(11.);
    let hinweis = if formular.is_some() {
        "Klick setzt einen Punkt im Raster von 5 cm."
    } else {
        "Klick wählt ein Bauteil."
    };
    p.text(flaeche.left_bottom() + vec2(10., -8.), Align2::LEFT_BOTTOM, hinweis, klein.clone(), SUB);
    if flaeche.width() > 620. {
        let t = "Ziehen verschiebt, Strg+Mausrad zoomt";
        p.text(flaeche.right_bottom() + vec2(-10., -8.), Align2::RIGHT_BOTTOM, t, klein, SUB);
    }
    let klick = r.clicked().then(|| r.interact_pointer_pos()).flatten().map(|q| {
        let q = (q - o) / scale;
        Tat::Klick(Pt::new(q.x as f64, q.y as f64))
    });

    // Ebene wählen, ohne das Formular zu verlassen.
    let anzahl = u.book.house.as_ref().map_or(1, |h| h.levels.len());
    let mut tat = None;
    let name = befund::geschoss(u.book, ebene);
    let ort = Rect::from_min_size(flaeche.left_top() + vec2(8., 8.), vec2(220., 30.));
    ui.scope_builder(UiBuilder::new().max_rect(ort), |ui| {
        ComboBox::from_id_salt("erschliessung-ebene").selected_text(name).width(200.).show_ui(ui, |ui| {
            for i in (0..anzahl).rev() {
                if ui.selectable_label(i == ebene, befund::geschoss(u.book, i)).clicked() {
                    tat = Some(Tat::Ebene(i));
                }
            }
        });
    });
    if blick.zoom != 1. || blick.verschub != Vec2::ZERO {
        let ort = Rect::from_min_size(flaeche.right_top() + vec2(-106., 8.), vec2(98., 30.));
        if ui.put(ort, Button::new("Alles zeigen")).clicked() {
            *blick = Blick::default();
            return None;
        }
    }
    tat.or(klick)
}
