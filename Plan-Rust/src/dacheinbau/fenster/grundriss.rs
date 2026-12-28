//! Dachaufsicht im Arbeitsbereich: Dachflächen, Linien und Einbauten. Der Plan
//! des aktiven Geschosses scheint blass durch.
use super::*;
use crate::app::{sem, EDGE, SUB, TEAL};
use crate::baukoerper::dach::Linienart;
use crate::dacheinbau::ansicht::malen;

const DACH: Color32 = Color32::from_rgb(236, 232, 224);
const GAUBE: Color32 = Color32::from_rgb(196, 188, 174);

/// Ausschnitt der Aufsicht. Der Ausgangswert zeigt alle Dächer.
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
    let (mut min, mut max) = (Pt::new(f64::INFINITY, f64::INFINITY), Pt::new(f64::NEG_INFINITY, f64::NEG_INFINITY));
    for q in bild.daecher.iter().flat_map(|d| d.flaechen.iter().flat_map(|f| &f.ring)) {
        min = Pt::new(min.x.min(q.x), min.y.min(q.y));
        max = Pt::new(max.x.max(q.x), max.y.max(q.y));
    }
    if min.x > max.x {
        p.text(flaeche.center(), Align2::CENTER_CENTER, "Das Dach hat keine sichtbare Fläche.", sem(14.), RED);
        return None;
    }
    let mitte = (min + max) * 0.5;
    let frei = flaeche.size() - vec2(70., 80.);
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

    for d in &bild.daecher {
        flaechen(&p, d, map);
    }
    // Der Plan liegt über der Füllung, damit die Räume unter dem Dach lesbar
    // bleiben.
    let mut blass = p.clone();
    blass.multiply_opacity(0.2);
    crate::planbild::draw_layers(&blass, &bild.plan, u.book, o, scale, None, &[], None);
    for d in &bild.daecher {
        dach(&p, d, scale, map);
    }
    let gewaehlt = match (&*formular, &*auswahl) {
        (Some(f), _) => Some(f.id()),
        (None, Auswahl::Einbau(id)) => Some(id.as_str()),
        _ => None,
    };
    for s in bild.gezeigt() {
        malen(&p, s, scale, gewaehlt == Some(s.einbau.id.as_str()), map);
    }
    // Gewählte Stelle, solange dort noch kein Einbau gezeichnet ist.
    let marke = match (&*formular, &*auswahl) {
        (Some(f), _) if !bild.gezeigt().iter().any(|s| s.einbau.id == f.id()) => f.marke(),
        (None, Auswahl::Ort(_, q)) => Some(*q),
        _ => None,
    };
    if let Some(q) = marke.map(map) {
        for d in [vec2(9., 0.), vec2(0., 9.)] {
            p.line_segment([q - d, q + d], Stroke::new(2.5_f32, TEAL));
        }
        p.circle_stroke(q, 6., Stroke::new(2_f32, TEAL));
    }
    p.rect_stroke(flaeche, 9, Stroke::new(1_f32, EDGE), StrokeKind::Inside);
    let klein = FontId::proportional(11.);
    let hinweis = if formular.is_some() {
        "Klick setzt die Mitte des Einbaus."
    } else if bild.bisher.is_empty() {
        "Klick wählt eine Stelle auf dem Dach."
    } else {
        "Klick wählt eine Stelle oder einen Einbau."
    };
    p.text(flaeche.left_bottom() + vec2(10., -8.), Align2::LEFT_BOTTOM, hinweis, klein.clone(), SUB);
    if flaeche.width() > 700. {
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

/// Füllung der Dachflächen.
fn flaechen(p: &Painter, d: &Dachbild, map: impl Fn(Pt) -> Pos2) {
    for f in &d.flaechen {
        // Konkave Umrisse gibt es beim Flachdach, deshalb in Dreiecken.
        let mut netz = Mesh::default();
        for t in crate::platte::dreiecke(&f.ring) {
            let i = netz.vertices.len() as u32;
            for q in t {
                netz.colored_vertex(map(q), DACH);
            }
            netz.add_triangle(i, i + 1, i + 2);
        }
        p.add(Shape::mesh(netz));
    }
}

/// Dachlinien, Gebäudeumriss, Gauben und Abläufe.
fn dach(p: &Painter, d: &Dachbild, scale: f32, map: impl Fn(Pt) -> Pos2) {
    for f in &d.flaechen {
        // Blass, damit auch die Trennlinie zweier Dachstücke zu sehen ist.
        let ring = f.ring.iter().map(|q| map(*q)).collect();
        p.add(Shape::closed_line(ring, Stroke::new(0.8_f32, EDGE)));
    }
    let mut haus: Vec<Pos2> = d.haus.iter().map(|q| map(*q)).collect();
    haus.extend(haus.first().copied());
    p.extend(Shape::dashed_line(&haus, Stroke::new(1_f32, SUB), 6., 4.));
    for l in &d.linien {
        let stift = match l.art {
            Linienart::First | Linienart::Knick | Linienart::Grat | Linienart::Kehle => Stroke::new(2_f32, INK),
            _ => Stroke::new(1.2_f32, SUB),
        };
        p.line_segment([map(l.a), map(l.b)], stift);
    }
    for (e, name) in &d.gauben {
        let e = e.map(&map);
        p.add(Shape::convex_polygon(e.to_vec(), GAUBE, Stroke::new(1.5_f32, INK)));
        if scale > 16. {
            let c = e.iter().fold(Vec2::ZERO, |a, b| a + b.to_vec2()) / 4.;
            p.text(c.to_pos2(), Align2::CENTER_CENTER, *name, sem(11.), INK);
        }
    }
    for (ort, name) in &d.ablaeufe {
        let at = map(*ort);
        p.circle_filled(at, 5., WHITE);
        p.circle_stroke(at, 5., Stroke::new(2_f32, TEAL));
        if scale > 24. {
            p.text(at + vec2(8., 0.), Align2::LEFT_CENTER, name, sem(10.), TEAL);
        }
    }
}
