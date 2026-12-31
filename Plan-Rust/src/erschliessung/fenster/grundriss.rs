//! Grundriss einer Ebene mit Rampen, Schächten und Aufzügen. Klicks setzen
//! Punkte im Formular oder wählen ein Bauteil. Zeichenfläche, Unterlage und
//! Bedienung nutzt auch der Arbeitsbereich für Balkone.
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
pub(crate) fn rahmen(doc: &Doc, book: &Book, ebene: usize, bauteile: Vec<(Pt, Pt)>) -> (Pt, Pt) {
    let mut p: Vec<Pt> = doc.items.iter().flat_map(|i| [i.a, i.b]).collect();
    if let Some(h) = &book.house {
        p.extend(h.levels.get(ebene).iter().flat_map(|l| l.plate.outline.iter().copied()));
    }
    p.extend(bauteile.into_iter().flat_map(|(a, b)| [a, b]));
    let Some(erster) = p.first().copied() else { return (Pt::new(0., 0.), Pt::new(10., 8.)) };
    p.iter().fold((erster, erster), |(a, b), q| {
        (Pt::new(a.x.min(q.x), a.y.min(q.y)), Pt::new(b.x.max(q.x), b.y.max(q.y)))
    })
}

/// Zeichenfläche mit Verschub und Zoom.
pub(crate) struct Tafel {
    r: Response,
    pub p: Painter,
    /// Nullpunkt des Plans und Bildpunkte je Meter.
    pub o: Pos2,
    pub scale: f32,
}
impl Tafel {
    pub fn neu(ui: &mut Ui, groesse: Vec2, blick: &mut Blick, (min, max): (Pt, Pt)) -> Self {
        let (r, p) = ui.allocate_painter(groesse, Sense::click_and_drag());
        let flaeche = r.rect;
        p.rect_filled(flaeche, 9, WHITE);
        let mitte = (min + max) * 0.5;
        let frei = flaeche.size() - vec2(70., 90.);
        let passend =
            (frei.x / ((max.x - min.x) as f32).max(1.)).min(frei.y / ((max.y - min.y) as f32).max(1.)).max(0.01);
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
        Self { r, p, o, scale }
    }
    pub fn map(&self, q: Pt) -> Pos2 {
        self.o + vec2(q.x as f32, q.y as f32) * self.scale
    }
}

/// Plattenrand, Wände und Treppen der Ebene als blasse Unterlage.
pub(crate) fn unterlage(t: &Tafel, doc: &Doc, book: &Book, ebene: usize) {
    if let Some(k) = book.house.as_ref().and_then(|h| h.levels.get(ebene)).map(|l| &l.plate.outline) {
        let mut ring: Vec<Pos2> = k.iter().map(|q| t.map(*q)).collect();
        ring.extend(ring.first().copied());
        t.p.extend(Shape::dashed_line(&ring, Stroke::new(1_f32, SUB), 6., 4.));
    }
    let mut blass = t.p.clone();
    blass.multiply_opacity(0.45);
    crate::planbild::draw_layers(&blass, doc, book, t.o, t.scale, None, &[], None);
    if let Some(h) = &book.house {
        for s in &h.stairs {
            if s.lower == ebene || s.lower + 1 == ebene && s.art.ziel.is_none() {
                crate::treppen_ui::draw_stair(&blass, t.o, t.scale, s, s.lower != ebene, false);
            }
        }
    }
}

/// Rahmen, Hinweis, Geschosswahl und „Alles zeigen“. Liefert die neu gewählte
/// Ebene und die Stelle eines Klicks.
pub(crate) fn bedienung(
    ui: &mut Ui,
    t: &Tafel,
    book: &Book,
    ebene: usize,
    id: &str,
    hinweis: &str,
    blick: &mut Blick,
) -> (Option<usize>, Option<Pt>) {
    let flaeche = t.r.rect;
    t.p.rect_stroke(flaeche, 9, Stroke::new(1_f32, EDGE), StrokeKind::Inside);
    let klein = FontId::proportional(11.);
    t.p.text(flaeche.left_bottom() + vec2(10., -8.), Align2::LEFT_BOTTOM, hinweis, klein.clone(), SUB);
    if flaeche.width() > 620. {
        let text = "Ziehen verschiebt, Strg+Mausrad zoomt";
        t.p.text(flaeche.right_bottom() + vec2(-10., -8.), Align2::RIGHT_BOTTOM, text, klein, SUB);
    }
    let klick = t.r.clicked().then(|| t.r.interact_pointer_pos()).flatten().map(|q| {
        let q = (q - t.o) / t.scale;
        Pt::new(q.x as f64, q.y as f64)
    });

    // Ebene wählen, ohne das Formular zu verlassen.
    let anzahl = book.house.as_ref().map_or(1, |h| h.levels.len());
    let mut wechsel = None;
    let name = befund::geschoss(book, ebene);
    let ort = Rect::from_min_size(flaeche.left_top() + vec2(8., 8.), vec2(220., 30.));
    ui.scope_builder(UiBuilder::new().max_rect(ort), |ui| {
        ComboBox::from_id_salt(id).selected_text(name).width(200.).show_ui(ui, |ui| {
            for i in (0..anzahl).rev() {
                if ui.selectable_label(i == ebene, befund::geschoss(book, i)).clicked() {
                    wechsel = Some(i);
                }
            }
        });
    });
    if blick.zoom != 1. || blick.verschub != Vec2::ZERO {
        let ort = Rect::from_min_size(flaeche.right_top() + vec2(-106., 8.), vec2(98., 30.));
        if ui.put(ort, Button::new("Alles zeigen")).clicked() {
            *blick = Blick::default();
            return (None, None);
        }
    }
    (wechsel, klick)
}

pub(super) fn zeigen(ui: &mut Ui, groesse: Vec2, u: &Umfeld, e: &mut Editor) -> Option<Tat> {
    let Editor { bild, blick, wahl, formular, ebene, .. } = e;
    let (ebene, bild) = (*ebene, bild.as_ref()?);
    let (book, neu) = match &bild.vorschau {
        Some(Ok(v)) => (&v.book, v.bauteil),
        _ => (u.book, None),
    };
    let doc = u.book.house.as_ref().map_or(u.doc, |h| h.doc(u.doc, ebene));
    let t = Tafel::neu(ui, groesse, blick, rahmen(doc, u.book, ebene, ansicht::rechtecke(doc, u.book, ebene)));
    unterlage(&t, doc, u.book, ebene);
    ansicht::malen(&t.p, doc, book, ebene, t.scale, neu.or(*wahl), |q| t.map(q));
    if let Some(f) = formular {
        let k: Vec<Pos2> = f.punkte().into_iter().map(|q| t.map(q)).collect();
        for q in &k {
            t.p.circle_filled(*q, 4., WHITE);
            t.p.circle_stroke(*q, 4., Stroke::new(2_f32, TEAL));
        }
        if !matches!(bild.vorschau, Some(Ok(_))) && k.len() > 1 {
            t.p.add(Shape::line(k, Stroke::new(2_f32, TEAL)));
        }
    }
    let hinweis = if formular.is_some() {
        "Klick setzt einen Punkt im Raster von 5 cm."
    } else {
        "Klick wählt ein Bauteil."
    };
    let (wechsel, klick) = bedienung(ui, &t, u.book, ebene, "erschliessung-ebene", hinweis, blick);
    wechsel.map(Tat::Ebene).or(klick.map(Tat::Klick))
}
