//! ENT-04 · Blatt, Vorschlag und Modell zeichnen. Zustand und Unsicherheit
//! stehen auch als Text am Teil, nicht nur als Farbe.
use super::*;
use crate::app::{GUT, NAVY, TEAL};

/// Ausschnitt eines Blatts. Zoom 1 zeigt das ganze Blatt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Blick {
    zoom: f32,
    versatz: Vec2,
}
impl Default for Blick {
    fn default() -> Self {
        Self { zoom: 1., versatz: Vec2::ZERO }
    }
}

/// Umrechnung zwischen Blatt und Bildschirm.
#[derive(Clone, Copy, Debug)]
pub(super) struct Abbildung {
    ursprung: Pos2,
    /// Bildschirmpunkte je Einheit des Blatts.
    pub k: f32,
}
impl Abbildung {
    pub fn hin(&self, p: Pt) -> Pos2 {
        self.ursprung + vec2(p.x as f32, p.y as f32) * self.k
    }
    pub fn her(&self, p: Pos2) -> Pt {
        let v = (p - self.ursprung) / self.k;
        Pt::new(v.x as f64, v.y as f64)
    }
}

/// Fläche mit Bild. Das Mausrad ändert den Maßstab, Ziehen verschiebt.
pub(super) fn karte(
    ui: &mut Ui,
    groesse: Vec2,
    bild: Option<&TextureHandle>,
    mass: (f64, f64),
    blick: &mut Blick,
    schieben: bool,
) -> (Response, Abbildung, Painter) {
    let (feld, r) = ui.allocate_exact_size(groesse, Sense::click_and_drag());
    let maler = ui.painter_at(feld);
    maler.rect_filled(feld, 0, EDGE);
    let ganz = vec2(mass.0 as f32, mass.1 as f32);
    let passend = ((feld.width() - 16.) / ganz.x).min((feld.height() - 16.) / ganz.y).max(1e-6);
    if let Some(p) = r.hover_pos() {
        // Das Rad gilt hier dem Blatt und nicht dem Bereich darum.
        let rad = ui.input_mut(|i| std::mem::take(&mut i.smooth_scroll_delta).y);
        if rad != 0. {
            let neu = (blick.zoom * (rad * 0.003).exp()).clamp(1., 24.);
            let vom_rand = p - feld.center() - blick.versatz;
            blick.versatz -= vom_rand * (neu / blick.zoom - 1.);
            blick.zoom = neu;
        }
    }
    if schieben && r.dragged() {
        blick.versatz += r.drag_delta();
    }
    if r.double_clicked() {
        *blick = Blick::default();
    }
    let k = passend * blick.zoom;
    let grenze = ganz * k / 2.;
    blick.versatz = blick.versatz.clamp(-grenze, grenze);
    let blatt = Rect::from_center_size(feld.center() + blick.versatz, ganz * k);
    match bild {
        Some(t) => {
            maler.image(t.id(), blatt, Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)), Color32::WHITE);
        }
        None => {
            maler.rect_filled(blatt, 0, WHITE);
        }
    }
    (r, Abbildung { ursprung: blatt.min, k }, maler)
}

pub(super) fn marke(maler: &Painter, p: Pos2, text: &str) {
    maler.circle(p, 9., HAUPT, Stroke::new(2.0_f32, WHITE));
    maler.text(p, Align2::CENTER_CENTER, text, FontId::proportional(12.), WHITE);
}
pub(super) fn strecke(maler: &Painter, a: &Abbildung, punkte: &[Pt], name: &str) {
    if let [p, q] = punkte {
        maler.line_segment([a.hin(*p), a.hin(*q)], Stroke::new(2.5_f32, AQUA));
        schild(maler, a.hin((*p + *q) * 0.5) - vec2(0., 14.), name, INK);
    }
    for p in punkte {
        let p = a.hin(*p);
        maler.circle_stroke(p, 6., Stroke::new(2.0_f32, HAUPT));
        maler.circle_filled(p, 1.5, HAUPT);
    }
}
/// Kleine Beschriftung auf hellem Grund, damit sie über dem Plan lesbar bleibt.
fn schild(maler: &Painter, p: Pos2, text: &str, farbe: Color32) {
    if text.is_empty() {
        return;
    }
    let g = maler.layout_no_wrap(text.to_owned(), FontId::proportional(12.), farbe);
    let feld = Rect::from_center_size(p, g.size() + vec2(6., 2.));
    maler.rect_filled(feld, 3, WHITE.gamma_multiply(0.88));
    maler.galley(feld.min + vec2(3., 1.), g, farbe);
}

fn farbe(t: &Teil) -> Color32 {
    match &t.stand {
        Stand::Uebernommen(_) => NAVY,
        Stand::Verworfen => SUB,
        Stand::Angenommen => GUT,
        Stand::Vorschlag if t.unsicher.is_some() => WARNUNG,
        Stand::Vorschlag => TEAL,
    }
}
fn viereck(a: &Abbildung, p: Pt, q: Pt, breite: f64) -> Vec<Pos2> {
    let u = richtung(p, q);
    let n = Pt::new(-u.y, u.x) * (breite / 2.);
    vec![a.hin(p - n), a.hin(q - n), a.hin(q + n), a.hin(p + n)]
}
/// Achse einer Öffnung von Anfang bis Ende.
fn spanne(b: &Blatt, was: &Was) -> Option<(Pt, Pt, f64)> {
    let Was::Oeffnung { wand, mitte, breite, .. } = was else { return None };
    let Was::Wand { a, b: e, dicke } = &b.teil(*wand).ok()?.was else { return None };
    let u = richtung(*a, *e) * (breite / 2.);
    Some((*mitte - u, *mitte + u, *dicke))
}

pub(super) fn vorschlag(maler: &Painter, a: &Abbildung, b: &Blatt, wahl: Option<u32>) {
    let gewaehlt = |t: &Teil| Some(t.nr) == wahl;
    // Wände unten, darüber Treppen und Maße, zuletzt Öffnungen und Namen.
    let ebene = |t: &Teil| match t.was {
        Was::Wand { .. } => 0,
        Was::Treppe { .. } => 1,
        Was::Mass { .. } => 2,
        Was::Oeffnung { .. } => 3,
        Was::Raum { .. } => 4,
    };
    let mut teile: Vec<&Teil> = b.teile.iter().filter(|t| t.gilt() || gewaehlt(t)).collect();
    teile.sort_by_key(|t| (gewaehlt(t), ebene(t)));
    for t in teile {
        let f = farbe(t);
        let stift = Stroke::new(if gewaehlt(t) { 3.5_f32 } else { 1.5 }, if gewaehlt(t) { AQUA } else { f });
        let frage = if t.unsicher.is_some() && t.stand == Stand::Vorschlag { " ?" } else { "" };
        match &t.was {
            Was::Wand { a: p, b: q, dicke } => {
                maler.add(Shape::convex_polygon(viereck(a, *p, *q, *dicke), f.gamma_multiply(0.45), stift));
                if gewaehlt(t) || !frage.is_empty() {
                    schild(maler, a.hin((*p + *q) * 0.5), &format!("{}{frage}", t.name()), f);
                }
            }
            Was::Oeffnung { typ, anschlag, breite, .. } => {
                let Some((p, q, dicke)) = spanne(b, &t.was) else { continue };
                maler.add(Shape::convex_polygon(viereck(a, p, q, dicke), WHITE.gamma_multiply(0.85), stift));
                match typ {
                    Typ::Fenster => {
                        maler.line_segment([a.hin(p), a.hin(q)], Stroke::new(2.0_f32, f));
                    }
                    Typ::Tuer => {
                        if let Some(s) = anschlag {
                            let (band, u) = (if s.anfang { p } else { q }, richtung(p, q));
                            let n = Pt::new(-u.y, u.x) * if s.seite { *breite } else { -breite };
                            maler.line_segment([a.hin(band), a.hin(band + n)], Stroke::new(2.5_f32, f));
                        }
                    }
                    Typ::Offen | Typ::Luecke => {}
                }
                if gewaehlt(t) || !frage.is_empty() || *typ == Typ::Luecke {
                    schild(maler, a.hin((p + q) * 0.5), &format!("{}{frage}", t.name()), f);
                }
            }
            Was::Treppe { start, ende, breite, aufwaerts, .. } => {
                maler.add(Shape::convex_polygon(viereck(a, *start, *ende, *breite), f.gamma_multiply(0.18), stift));
                if let Some(auf) = aufwaerts {
                    let (p, q) = if *auf { (*start, *ende) } else { (*ende, *start) };
                    maler.arrow(a.hin(p), a.hin(q) - a.hin(p), Stroke::new(2.0_f32, f));
                }
                schild(maler, a.hin((*start + *ende) * 0.5), &format!("{}{frage}", t.name()), f);
            }
            Was::Mass { a: p, b: q, text } => {
                maler.line_segment([a.hin(*p), a.hin(*q)], stift);
                for p in [p, q] {
                    maler.circle_filled(a.hin(*p), 2.5, stift.color);
                }
                if gewaehlt(t) {
                    let text = if text.is_empty() { t.name() } else { format!("{} „{text}“", t.name()) };
                    schild(maler, a.hin((*p + *q) * 0.5) + vec2(0., 14.), &text, f);
                }
            }
            Was::Raum { punkt, name } => {
                let text = if name.is_empty() { format!("{} ?", t.name()) } else { format!("{name}{frage}") };
                schild(maler, a.hin(*punkt), &text, if gewaehlt(t) { INK } else { f });
            }
        }
    }
}

/// Schwere Hinweise und Stellen ohne Teil bekommen eine Marke.
pub(super) fn hinweise(maler: &Painter, a: &Abbildung, liste: &[pruefung::Hinweis]) {
    for h in liste.iter().filter(|h| h.schwer || h.teil.is_none()) {
        if let Some(p) = h.punkt {
            let p = a.hin(p) + vec2(0., -16.);
            maler.circle(p, 8., if h.schwer { RED } else { WARNUNG }, Stroke::new(1.5_f32, WHITE));
            maler.text(p, Align2::CENTER_CENTER, "!", FontId::proportional(12.), WHITE);
        }
    }
}

/// Zeichnet die Wände und Öffnungen eines anderen Blatts darüber.
pub(super) fn vergleich(maler: &Painter, a: &Abbildung, b: &Blatt, anderes: &Blatt) {
    let hin = |p: Pt| b.lage.zurueck(anderes.lage.punkt(p));
    let stift = Stroke::new(1.5_f32, RED);
    for t in anderes.teile.iter().filter(|t| t.gilt()) {
        let umriss = match &t.was {
            Was::Wand { a: p, b: q, dicke } => viereck(a, hin(*p), hin(*q), *dicke),
            w => match spanne(anderes, w) {
                Some((p, q, d)) => viereck(a, hin(p), hin(q), d),
                None => continue,
            },
        };
        maler.add(Shape::closed_line(umriss, stift));
    }
}

/// Teil unter dem Zeiger. Kleine Teile gehen vor.
pub(super) fn treffer(b: &Blatt, p: Pt, nah: f64) -> Option<u32> {
    let abstand = |a: Pt, e: Pt| {
        let t = (skalar(p - a, e - a) / skalar(e - a, e - a).max(1e-12)).clamp(0., 1.);
        p.dist(a + (e - a) * t)
    };
    b.teile
        .iter()
        .filter(|t| t.gilt())
        .filter_map(|t| {
            let (stufe, d) = match &t.was {
                Was::Oeffnung { .. } => {
                    let (a, e, dicke) = spanne(b, &t.was)?;
                    (0, abstand(a, e) - dicke / 2.)
                }
                Was::Raum { punkt, .. } => (1, p.dist(*punkt) - nah),
                Was::Mass { a, b, .. } => (2, abstand(*a, *b)),
                Was::Wand { a, b, dicke } => (3, abstand(*a, *b) - dicke / 2.),
                Was::Treppe { start, ende, breite, .. } => (4, abstand(*start, *ende) - breite / 2.),
            };
            (d <= nah * 0.6).then_some((stufe, d, t.nr))
        })
        .min_by(|x, y| x.0.cmp(&y.0).then(x.1.total_cmp(&y.1)))
        .map(|t| t.2)
}

/// Kleiner Grundriss des Modells. Ein Klick liefert die nächste Wandecke.
pub(super) fn modell(ui: &mut Ui, plan: &Doc, punkte: &[Passpunkt], blick: &mut Blick) -> Option<Pt> {
    let waende: Vec<&Item> = plan.items.iter().filter(|i| i.kind == Kind::Wall).collect();
    let (mut u, mut o) = (Pt::new(f64::INFINITY, f64::INFINITY), Pt::new(f64::NEG_INFINITY, f64::NEG_INFINITY));
    for p in waende.iter().flat_map(|w| [w.a, w.b]) {
        (u.x, u.y, o.x, o.y) = (u.x.min(p.x), u.y.min(p.y), o.x.max(p.x), o.y.max(p.y));
    }
    let rand = Pt::new(0.5, 0.5);
    let (u, o) = (u - rand, o + rand);
    let breite = ui.available_width().max(200.);
    let (r, a, maler) = karte(ui, vec2(breite, 220.), None, (o.x - u.x, o.y - u.y), blick, true);
    for w in &waende {
        let form = viereck(&a, w.a - u, w.b - u, w.thick);
        maler.add(Shape::convex_polygon(form, NAVY.gamma_multiply(0.6), Stroke::new(1.0_f32, NAVY)));
    }
    for (i, p) in punkte.iter().enumerate() {
        marke(&maler, a.hin(p.modell - u), &(i + 1).to_string());
    }
    let klick = r.interact_pointer_pos().filter(|_| r.clicked())?;
    let p = a.her(klick) + u;
    waende.iter().flat_map(|w| [w.a, w.b]).min_by(|x, y| x.dist(p).total_cmp(&y.dist(p)))
}
