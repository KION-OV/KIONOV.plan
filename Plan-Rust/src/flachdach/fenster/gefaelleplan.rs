//! Gefälleplan im Arbeitsbereich: Pfeile, Hoch- und Kehllinien, Dicken,
//! Notwege und die Wasserfläche bis zum Überlaufen. Der Plan des aktiven
//! Geschosses liegt blass darunter.
use super::*;
use crate::app::{sem, EDGE, SUB, TEAL};

/// Ausschnitt des Plans. Der Ausgangswert zeigt das ganze Dach.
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
    let Editor { bild, blick, auswahl, formular, dach, .. } = e;
    let bild = bild.as_ref()?;
    let book = bild.buch(u.book);
    let d = super::super::dach(book, dach).ok()?;
    let f = d.flaechen().ok()?;
    let punkte = || f.iter().flat_map(|x| x.ring.iter().copied()).chain(d.umriss.iter().copied());
    let min = punkte().reduce(|a, b| Pt::new(a.x.min(b.x), a.y.min(b.y)))?;
    let max = punkte().reduce(|a, b| Pt::new(a.x.max(b.x), a.y.max(b.y)))?;
    let mitte = (min + max) * 0.5;
    let frei = flaeche.size() - vec2(90., 80.);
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

    let mut blass = p.clone();
    blass.multiply_opacity(0.14);
    crate::planbild::draw_layers(&blass, u.doc, u.book, o, scale, None, &[], None);
    for x in &f {
        p.add(Shape::closed_line(x.ring.iter().map(|q| map(*q)).collect(), Stroke::new(1.8_f32, INK)));
    }
    // Außenkante der Attika.
    if d.attika.is_some() {
        p.add(Shape::closed_line(d.umriss.iter().map(|q| map(*q)).collect(), Stroke::new(1.2_f32, INK)));
    }
    let blau = ansicht::KEHLE;
    let mut belegt = Vec::new();
    let mut namen = Vec::new();
    for a in &d.ablaeufe {
        let at = map(a.ort);
        let name = p.layout_no_wrap(a.name.clone(), sem(11.), blau);
        let r = Align2::CENTER_BOTTOM.anchor_size(at + vec2(0., -10.), name.size()).expand(2.);
        belegt.extend([r, Rect::from_center_size(at, Vec2::splat(14.))]);
        namen.push((at, r, name));
    }
    if let Some((g, x)) = finden(book, dach).zip(bild.gezeigt()) {
        // Im Formular ist der bearbeitete Notweg hervorgehoben.
        let wahl = formular.as_ref().and_then(|f| f.weg_id()).or(auswahl.as_deref());
        ansicht::aufsicht(&p, d, g, &x.stand, wahl, true, belegt, &map);
    }
    for (at, r, name) in namen {
        p.circle_filled(at, 6., WHITE);
        p.circle_stroke(at, 6., Stroke::new(2.2_f32, blau));
        p.circle_filled(at, 2., blau);
        p.rect_filled(r, 3, WHITE.gamma_multiply(0.88));
        p.galley(r.min + vec2(2., 2.), name, blau);
    }
    if let Some(q) = formular.as_ref().and_then(|f| f.ort()) {
        p.circle_stroke(map(q), 9., Stroke::new(2_f32, TEAL));
    }
    p.rect_stroke(flaeche, 9, Stroke::new(1_f32, EDGE), StrokeKind::Inside);
    let hinweis = match formular {
        Some(f) => f.klickhinweis(),
        None => "Pfeile zeigen zum Ablauf, Zahlen die Dicke der Dämmung",
    };
    p.text(flaeche.left_bottom() + vec2(10., -8.), Align2::LEFT_BOTTOM, hinweis, FontId::proportional(11.), SUB);
    if flaeche.width() > 680. {
        p.text(
            flaeche.right_bottom() + vec2(-10., -8.),
            Align2::RIGHT_BOTTOM,
            "Ziehen verschiebt, Strg+Mausrad zoomt",
            FontId::proportional(11.),
            SUB,
        );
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
