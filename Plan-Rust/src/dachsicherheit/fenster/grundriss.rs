//! Dachaufsicht im Arbeitsbereich: Dachflächen, erreichbare Bereiche, offene
//! und abgedeckte Dachränder und alle Bauteile. Der Plan des aktiven
//! Geschosses liegt blass darunter.
use super::*;
use crate::app::{sem, EDGE, GUT, SUB, TEAL};
use crate::baukoerper::dach::Linienart;
use crate::dachsicherheit::ansicht::{malen, rgb};
use crate::dachsicherheit::koerper::ORANGE;

const DACH: Color32 = Color32::from_rgb(236, 232, 224);
const FREI: Color32 = Color32::from_rgb(196, 188, 174);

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
    let ecken = || bild.daecher.iter().flat_map(|d| d.haut.f.iter().flat_map(|f| f.ring.iter()));
    if ecken().next().is_none() {
        p.text(flaeche.center(), Align2::CENTER_CENTER, "Das Dach hat keine sichtbare Fläche.", sem(14.), RED);
        return None;
    }
    let spanne = |wert: fn(&Pt) -> f64| {
        ecken().map(wert).fold((f64::MAX, f64::MIN), |(lo, hi), x| (lo.min(x), hi.max(x)))
    };
    let ((x0, x1), (y0, y1)) = (spanne(|p| p.x), spanne(|p| p.y));
    let mitte = vec2((x0 + x1) as f32, (y0 + y1) as f32) * 0.5;
    let frei = flaeche.size() - vec2(70., 80.);
    let passend = (frei.x / ((x1 - x0) as f32).max(1.)).min(frei.y / ((y1 - y0) as f32).max(1.)).max(0.01);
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
    let o = flaeche.center() + blick.verschub - mitte * scale;
    blick.lage = (o, scale);
    let map = |q: Pt| o + vec2(q.x as f32, q.y as f32) * scale;

    let mut blass = p.clone();
    blass.multiply_opacity(0.25);
    crate::planbild::draw_layers(&blass, u.doc, u.book, o, scale, None, &[], None);
    let gewaehlt = formular.as_ref().and_then(Formular::flaeche).or_else(|| match &*auswahl {
        Auswahl::Flaeche(d, t, k) if formular.is_none() => Some((d.clone(), *t, *k)),
        _ => None,
    });
    for d in &bild.daecher {
        dach(&p, d, gewaehlt.as_ref().filter(|g| g.0 == d.dach.id).map(|g| (g.1, g.2)), scale, map);
    }
    let wahl = match (&*formular, &*auswahl) {
        (Some(f), _) => f.bauteil_id(),
        (None, Auswahl::Bauteil(id)) => Some(id.as_str()),
        _ => None,
    };
    let stand = bild.gezeigt();
    for d in &stand.daecher {
        bereiche(&p, d, map);
    }
    // Freiraum um Anschlagpunkte, Wege zeichnet `malen`.
    for b in bild.belegt.iter().filter(|b| b.ort.is_some() && !b.ring.is_empty()) {
        let mut ring: Vec<Pos2> = b.ring.iter().map(|q| map(*q)).collect();
        ring.push(ring[0]);
        p.extend(Shape::dashed_line(&ring, Stroke::new(1_f32, SUB), 4., 3.));
    }
    for d in &stand.daecher {
        raender(&p, d, map);
        malen(&p, d, scale, wahl, map);
    }
    if let Some(f) = formular {
        entwurf(&p, f, stand, map);
    }
    p.rect_stroke(flaeche, 9, Stroke::new(1_f32, EDGE), StrokeKind::Inside);
    legende(&p, flaeche, stand);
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

/// Vom Anschlagpunkt aus erreichbare Dachfläche.
fn bereiche(p: &Painter, d: &Dachstand, map: impl Fn(Pt) -> Pos2) {
    for x in d.punkte.iter().filter(|x| x.bereich.len() > 2) {
        let farbe = rgb(ORANGE).gamma_multiply(0.1);
        // Der Bereich ist vom Punkt aus überall sichtbar, aber nicht konvex.
        let mut netz = Mesh::default();
        netz.colored_vertex(map(x.ort), farbe);
        for q in &x.bereich {
            netz.colored_vertex(map(*q), farbe);
        }
        let n = x.bereich.len() as u32;
        for i in 0..n {
            netz.add_triangle(0, 1 + i, 1 + (i + 1) % n);
        }
        p.add(Shape::mesh(netz));
        let mut ring: Vec<Pos2> = x.bereich.iter().map(|q| map(*q)).collect();
        ring.push(ring[0]);
        p.add(Shape::line(ring, Stroke::new(0.8_f32, rgb(ORANGE).gamma_multiply(0.5))));
    }
}

/// Abgedeckter Dachrand grün, offener rot. Ohne vollständige Angaben bleibt
/// er ohne Farbe.
fn raender(p: &Painter, d: &Dachstand, map: impl Fn(Pt) -> Pos2) {
    if !d.geprueft {
        return;
    }
    for r in &d.rand {
        p.line_segment([map(r.a), map(r.b)], Stroke::new(3_f32, GUT));
        for (a, b, _) in &r.offen {
            p.line_segment([map(*a), map(*b)], Stroke::new(5_f32, RED));
        }
    }
}

/// Gesetzte Stellen eines Formulars, auch wenn noch Angaben fehlen.
fn entwurf(p: &Painter, f: &Formular, a: &Auswertung, map: impl Fn(Pt) -> Pos2) {
    let stift = Stroke::new(2_f32, TEAL);
    let mut kette: Vec<Pt> = f.stellen();
    for id in f.seilpunkte() {
        kette.extend(a.daecher.iter().flat_map(|d| &d.punkte).find(|x| x.id == *id).map(|x| x.ort));
    }
    for w in kette.windows(2) {
        p.line_segment([map(w[0]), map(w[1])], stift);
    }
    for q in &kette {
        p.circle_stroke(map(*q), 9., stift);
    }
    for s in f.strecken() {
        p.line_segment([map(s.von), map(s.bis)], stift);
    }
}

fn legende(p: &Painter, flaeche: Rect, a: &Auswertung) {
    let klein = FontId::proportional(11.);
    let mut ort = flaeche.left_bottom() + vec2(10., -8.);
    let mut wort = |t: &str, farbe: Color32| {
        let r = p.text(ort, Align2::LEFT_BOTTOM, t, klein.clone(), farbe);
        ort.x = r.right() + 14.;
    };
    if a.daecher.iter().any(|d| d.geprueft) {
        wort("Dachrand abgedeckt", GUT);
        wort("Dachrand offen", RED);
    } else {
        wort("Klick wählt Dachfläche oder Bauteil.", SUB);
    }
    if flaeche.width() > 700. {
        let ort = flaeche.right_bottom() + vec2(-10., -8.);
        p.text(ort, Align2::RIGHT_BOTTOM, "Ziehen verschiebt, Strg+Mausrad zoomt", klein, SUB);
    }
}

/// Dachflächen, Dachlinien, Gauben und Abläufe.
fn dach(p: &Painter, d: &Dachbild, wahl: Option<(usize, usize)>, scale: f32, map: impl Fn(Pt) -> Pos2) {
    let fuellen = |ring: &[Pt], farbe: Color32| {
        // Konkave Umrisse gibt es beim Flachdach, deshalb in Dreiecken.
        let mut netz = Mesh::default();
        for t in crate::platte::dreiecke(ring) {
            let i = netz.vertices.len() as u32;
            for q in t {
                netz.colored_vertex(map(q), farbe);
            }
            netz.add_triangle(i, i + 1, i + 2);
        }
        p.add(Shape::mesh(netz));
    };
    for f in &d.haut.f {
        fuellen(&f.ring, DACH);
        if wahl == Some((f.teil, f.kante)) {
            fuellen(&f.ring, TEAL.gamma_multiply(0.18));
        }
    }
    for l in &d.linien {
        let stift = match l.art {
            Linienart::First | Linienart::Knick | Linienart::Grat | Linienart::Kehle => Stroke::new(2_f32, INK),
            _ => Stroke::new(1.2_f32, SUB),
        };
        p.line_segment([map(l.a), map(l.b)], stift);
    }
    for (e, name) in &d.haut.gauben {
        let e = e.map(&map);
        p.add(Shape::convex_polygon(e.to_vec(), FREI, Stroke::new(1.5_f32, INK)));
        if scale > 16. {
            let c = e.iter().fold(Vec2::ZERO, |a, b| a + b.to_vec2()) / 4.;
            p.text(c.to_pos2(), Align2::CENTER_CENTER, *name, sem(11.), INK);
        }
    }
    for a in &d.dach.ablaeufe {
        p.circle_filled(map(a.ort), 5., WHITE);
        p.circle_stroke(map(a.ort), 5., Stroke::new(2_f32, TEAL));
    }
}
