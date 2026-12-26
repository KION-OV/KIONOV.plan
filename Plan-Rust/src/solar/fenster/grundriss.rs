//! Dachaufsicht im Arbeitsbereich: Dachflächen, Linien, Sperrflächen und
//! Module. Der Plan des aktiven Geschosses liegt blass darunter.
use super::*;
use crate::app::{sem, EDGE, SUB, TEAL};
use crate::baukoerper::dach::Linienart;
use crate::solar::ansicht::{self, malen, richtungspfeil, Betonung};
use crate::solar::flaeche::{brandstreifen, ebene};

const DACH: Color32 = Color32::from_rgb(236, 232, 224);
const FREI: Color32 = Color32::from_rgb(196, 188, 174);
const BRAND: Color32 = Color32::from_rgb(196, 98, 16);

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

/// Fußzeile der Aufsicht. Rote Module nennt sie nur, wenn welche da sind.
fn hinweis(felder: &[Feldstand]) -> &'static str {
    if felder.iter().any(|f| f.ungueltig() > 0) {
        "Rote Module passen nicht mehr. Klick wählt Dachfläche oder Modul."
    } else if felder.iter().any(|f| !f.plaetze.is_empty()) {
        "Klick wählt Dachfläche oder Modul."
    } else {
        "Klick wählt eine Dachfläche."
    }
}

pub(super) fn zeigen(ui: &mut Ui, groesse: Vec2, u: &Umfeld, e: &mut Editor) -> Option<Tat> {
    let (r, p) = ui.allocate_painter(groesse, Sense::click_and_drag());
    let flaeche = r.rect;
    p.rect_filled(flaeche, 9, WHITE);
    let Editor { bild, blick, auswahl, formular, .. } = e;
    let bild = bild.as_ref()?;
    let punkte = bild.daecher.iter().flat_map(|d| d.flaechen.iter().flat_map(|f| f.ring.iter().copied()));
    let (min, max) = ansicht::rahmen(punkte);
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

    let mut blass = p.clone();
    blass.multiply_opacity(0.25);
    crate::planbild::draw_layers(&blass, u.doc, u.book, o, scale, None, &[], None);
    let gewaehlt = formular.as_ref().and_then(Formular::flaeche).or_else(|| match &*auswahl {
        Auswahl::Flaeche(d, t, k) => Some((d.clone(), *t, *k)),
        _ => None,
    });
    for d in &bild.daecher {
        dach(&p, d, gewaehlt.as_ref().filter(|g| g.0 == d.id).map(|g| (g.1, g.2)), scale, map);
    }
    let b = bild.book(u.book);
    brand(&p, b, map);
    for f in &bild.gezeigt().felder {
        let betont = match (&*formular, &*auswahl) {
            (Some(x), _) => Betonung { feld: x.feld_id() == Some(&f.id), plaetze: &[] },
            (None, Auswahl::Feld(id, plaetze)) if *id == f.id => Betonung { feld: true, plaetze },
            _ => Betonung::default(),
        };
        malen(&p, f, scale, betont, map);
        if betont.feld && !f.plaetze.is_empty() {
            let (a, z) = ansicht::rahmen(f.plaetze.iter().flat_map(|x| x.ecken));
            // Neben dem Feld, damit kein Modul verdeckt wird.
            let ort = pos2(map(z).x.max(map(a).x) + 22., (map(a).y + map(z).y) * 0.5);
            richtungspfeil(&p, f, ort, 30., TEAL);
        }
    }
    p.rect_stroke(flaeche, 9, Stroke::new(1_f32, EDGE), StrokeKind::Inside);
    let klein = FontId::proportional(11.);
    p.text(
        flaeche.left_bottom() + vec2(10., -8.),
        Align2::LEFT_BOTTOM,
        hinweis(&bild.gezeigt().felder),
        klein.clone(),
        SUB,
    );
    if flaeche.width() > 700. {
        p.text(
            flaeche.right_bottom() + vec2(-10., -8.),
            Align2::RIGHT_BOTTOM,
            "Ziehen verschiebt, Strg+Mausrad zoomt",
            klein,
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
    for f in &d.flaechen {
        fuellen(&f.ring, DACH);
    }
    if let Some((teil, kante)) = wahl {
        for f in ebene(&d.flaechen, teil, kante) {
            fuellen(&f.ring, TEAL.gamma_multiply(0.18));
        }
    }
    for l in &d.linien {
        let stift = match l.art {
            Linienart::First | Linienart::Grat | Linienart::Kehle => Stroke::new(2_f32, INK),
            _ => Stroke::new(1.2_f32, SUB),
        };
        p.line_segment([map(l.a), map(l.b)], stift);
    }
    for (e, name) in &d.gauben {
        let e = e.map(&map);
        p.add(Shape::convex_polygon(e.to_vec(), FREI, Stroke::new(1.5_f32, INK)));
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

/// Brandschutzstreifen der Felder.
fn brand(p: &Painter, b: &Book, map: impl Fn(Pt) -> Pos2) {
    for f in &b.solar.felder {
        let Some(x) = f.angabe.brandschutz.as_ref().filter(|x| x.abstand > 0.) else { continue };
        let Some(d) = daecher(b).iter().find(|d| d.id == f.angabe.dach) else { continue };
        for k in &x.kanten {
            let Some(t) = d.teile.get(k.teil).filter(|t| k.kante < t.ring.len()) else { continue };
            let (a, q) = (t.ring[k.kante], t.ring[(k.kante + 1) % t.ring.len()]);
            p.line_segment([map(a), map(q)], Stroke::new(3_f32, BRAND));
            if let Ok(s) = brandstreifen(d, *k, x.abstand) {
                // Nur die Innenseite des Streifens.
                p.extend(Shape::dashed_line(&[map(s[3]), map(s[2])], Stroke::new(1.5_f32, BRAND), 6., 4.));
            }
        }
    }
}
