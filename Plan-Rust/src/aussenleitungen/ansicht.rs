//! Darstellung im Grundriss, auf dem Planblatt, im Gebäudeschnitt und in 3D.
//! Alle Ansichten lesen dieselben aufgelösten Leitungen. Ohne Höhe gibt es eine
//! Linie im Grundriss, aber keinen Körper in Schnitt und 3D.
use super::lauf::{kreuzung, Stelle, ACHSE};
use super::*;
use crate::app::{INK, TEAL, WHITE};
use crate::kern::Doc;
use crate::planblatt::Drawing;
use eframe::egui::*;

/// Ecken eines Rohrquerschnitts.
const ECKEN: usize = 12;
/// Rand um das Haus auf dem Planblatt in m.
const BLATTRAND: f64 = 3.;

pub(super) fn farbe(c: u32) -> Color32 {
    let [_, r, g, b] = c.to_be_bytes();
    Color32::from_rgb(r, g, b)
}
fn rgb(c: u32) -> [u8; 3] {
    let [_, r, g, b] = c.to_be_bytes();
    [r, g, b]
}
pub(super) fn ton(l: &Leitung) -> u32 {
    if l.zustand == Zustand::Stillgelegt { 0x7d8794 } else { l.sparte.farbe() }
}

/// Strich und Lücke in Punkten je Lagegenauigkeit. Gemessen ist durchgezogen.
pub(super) fn muster(h: Herkunft) -> Option<[f32; 2]> {
    match h {
        Herkunft::Gemessen => None,
        Herkunft::Plan => Some([10., 4.]),
        Herkunft::Vermutet => Some([3., 4.]),
    }
}

pub(super) enum Form {
    Linie { a: Pt, b: Pt, farbe: u32, kraeftig: bool, muster: Option<[f32; 2]> },
    Kreis { ort: Pt, radius: f64, farbe: u32 },
    /// Punkt ohne bekannte Tiefe.
    Offen { ort: Pt, farbe: u32 },
    Text { ort: Pt, text: String, farbe: u32 },
}

pub(super) fn zeichnung(e: &Aussenleitungen, laeufe: &[Lauf]) -> Vec<(Teil, Vec<Form>)> {
    let mut out = Vec::new();
    for l in laeufe {
        let Some(d) = e.leitungen.get(&l.id) else { continue };
        let c = ton(d);
        let mut f = Vec::new();
        for [a, b] in l.strecken() {
            let [von, bis] = [a.station.max(l.aussen[0]), b.station.min(l.aussen[1])];
            if bis - von < EPS {
                continue;
            }
            f.push(Form::Linie {
                a: l.ort(von),
                b: l.ort(bis),
                farbe: c,
                kraeftig: d.zustand == Zustand::Geplant,
                muster: muster(a.lage.herkunft.max(b.lage.herkunft)),
            });
        }
        f.extend(l.stellen.iter().filter(|s| s.hoehe.is_none()).map(|s| Form::Offen { ort: s.ort, farbe: c }));
        // Beschriftung in der Mitte der längsten Strecke.
        let lang = l.strecken().max_by(|x, y| (x[1].station - x[0].station).total_cmp(&(y[1].station - y[0].station)));
        if let Some([a, b]) = lang {
            let masse = d.aussen.map_or(String::new(), |v| format!(" Ø {}", zahl(v * 1000., 0)));
            let text = format!("{} {}{masse}", d.sparte.kuerzel(), Teil::Leitung(l.id).kennung());
            f.push(Form::Text { ort: (a.ort + b.ort) * 0.5, text, farbe: c });
        }
        out.push((Teil::Leitung(l.id), f));
    }
    for (&i, s) in &e.schaechte {
        let c = s.sparte.farbe();
        let radius = s.durchmesser.unwrap_or(0.6) / 2.;
        let mut f = vec![Form::Kreis { ort: s.ort, radius, farbe: c }];
        if s.sohle.is_none() {
            f.push(Form::Offen { ort: s.ort, farbe: c });
        }
        f.push(Form::Text { ort: s.ort + Pt::new(radius, -radius), text: Teil::Schacht(i).kennung(), farbe: c });
        out.push((Teil::Schacht(i), f));
    }
    out
}

/// Zeichnet am Bildschirm. `wahl` ist hervorgehoben.
pub(super) fn malen(p: &Painter, formen: &[(Teil, Vec<Form>)], wahl: Option<Teil>, scale: f32, map: impl Fn(Pt) -> Pos2) {
    for (t, formen) in formen {
        let gewaehlt = wahl == Some(*t);
        for f in formen {
            match f {
                Form::Linie { a, b, farbe: c, kraeftig, muster } => {
                    let k = [map(*a), map(*b)];
                    if gewaehlt {
                        p.line_segment(k, Stroke::new(8_f32, TEAL.gamma_multiply(0.25)));
                    }
                    let s = Stroke::new(if *kraeftig { 2.6_f32 } else { 1.6 }, farbe(*c));
                    match muster {
                        Some([strich, luecke]) => p.extend(Shape::dashed_line(&k, s, *strich, *luecke)),
                        None => {
                            p.line_segment(k, s);
                        }
                    }
                }
                Form::Kreis { ort, radius, farbe: c } => {
                    let r = (*radius as f32 * scale).max(4.);
                    p.circle(map(*ort), r, WHITE, Stroke::new(if gewaehlt { 3_f32 } else { 1.8 }, farbe(*c)));
                }
                Form::Offen { ort, farbe: c } => {
                    p.circle(map(*ort), 7., WHITE, Stroke::new(1.4_f32, farbe(*c)));
                    p.text(map(*ort), Align2::CENTER_CENTER, "?", FontId::proportional(11.), INK);
                }
                Form::Text { ort, text, farbe: c } => {
                    let g = p.layout_no_wrap(text.clone(), FontId::proportional(11.), farbe(*c));
                    let r = Rect::from_min_size(map(*ort) + vec2(6., -g.size().y - 4.), g.size());
                    p.rect_filled(r.expand(2.), 3, WHITE.gamma_multiply(0.85));
                    p.galley(r.min, g, INK);
                }
            }
        }
    }
}

/// Außenleitungen stehen in den Geschossen bis zum Erdgeschoss.
fn im_grundriss(b: &Book, ebene: usize) -> bool {
    b.house.as_ref().is_none_or(|h| ebene == 0 || h.z(ebene) < 0.01)
}

impl crate::app::Plan {
    pub(crate) fn aussenleitungen_zeichnen(&self, p: &Painter, o: Pos2, scale: f32) {
        if self.book.aussenleitungen.leer() || !im_grundriss(&self.book, self.book.index()) {
            return;
        }
        let formen = zeichnung(&self.book.aussenleitungen, &laeufe(&self.doc, &self.book));
        malen(p, &formen, None, scale, |a| o + vec2(a.x as f32, a.y as f32) * scale);
    }
}

/// Teil der Strecke im Rechteck.
fn beschnitten(a: Pt, b: Pt, lo: Pt, hi: Pt) -> Option<[Pt; 2]> {
    let d = b - a;
    let (mut s, mut t) = (0_f64, 1_f64);
    for (von, weg, min, max) in [(a.x, d.x, lo.x, hi.x), (a.y, d.y, lo.y, hi.y)] {
        if weg.abs() < EPS {
            if von < min || von > max {
                return None;
            }
            continue;
        }
        let (u, v) = ((min - von) / weg, (max - von) / weg);
        s = s.max(u.min(v));
        t = t.min(u.max(v));
    }
    (t - s > 1e-6).then(|| [a + d * s, a + d * t])
}

/// Planblatt. Gedruckt wird der Bereich um das Haus, der Lageplan steht im
/// Arbeitsbereich der Leitungen.
pub(crate) fn drucken(d: &mut Drawing, doc: &Doc, b: &Book, ebene: usize, at: impl Fn(Pt) -> Pos2) {
    if b.aussenleitungen.leer() || !im_grundriss(b, ebene) {
        return;
    }
    let mut rand: Vec<Pt> = doc.items.iter().flat_map(|i| [i.a, i.b]).collect();
    rand.extend(b.house.iter().flat_map(|h| h.levels.get(ebene)).flat_map(|l| l.plate.outline.iter().copied()));
    let Some(&erster) = rand.first() else { return };
    let (lo, hi) = rand.iter().fold((erster, erster), |(l, h), p| {
        (Pt::new(l.x.min(p.x), l.y.min(p.y)), Pt::new(h.x.max(p.x), h.y.max(p.y)))
    });
    let r = Pt::new(BLATTRAND, BLATTRAND);
    let (lo, hi) = (lo - r, hi + r);
    let drin = |p: Pt| (lo.x..=hi.x).contains(&p.x) && (lo.y..=hi.y).contains(&p.y);
    for (_, formen) in zeichnung(&b.aussenleitungen, &laeufe(doc, b)) {
        for f in formen {
            match f {
                Form::Linie { a, b, farbe, kraeftig, muster } => {
                    let Some([a, b]) = beschnitten(a, b, lo, hi) else { continue };
                    let (a, b) = (at(a), at(b));
                    let w = if kraeftig { 0.5 } else { 0.3 };
                    let lang = a.distance(b);
                    let [strich, luecke] = muster.map_or([lang.max(0.1), 0.], |m| m.map(|v| v * 0.3));
                    let mut s = 0.;
                    while s < lang {
                        let bis = (s + strich).min(lang);
                        d.line(a.lerp(b, s / lang), a.lerp(b, bis / lang), w, farbe);
                        s = bis + luecke.max(1e-3);
                    }
                }
                Form::Kreis { ort, radius, farbe } if drin(ort) => {
                    let r = at(ort).distance(at(ort + Pt::new(radius, 0.)));
                    d.circle(at(ort), r.max(0.8), farbe, 0.35);
                }
                Form::Offen { ort, farbe } if drin(ort) => {
                    let m = at(ort);
                    d.text(m.x, m.y - 1.2, "Tiefe ?", 2., farbe, false, 0);
                }
                Form::Text { ort, text, farbe } if drin(ort) => {
                    let m = at(ort);
                    d.text(m.x, m.y + 2.6, text, 2.2, farbe, false, 0);
                }
                _ => {}
            }
        }
    }
}

/// Teile für den Gebäudeschnitt: Umriss aus Station und Höhe über Projekt-Null.
pub(crate) type Schnittteil = (Vec<[f64; 2]>, u32);

/// Rohre und Schächte in einer senkrechten Ebene von `a` nach `b`.
pub(crate) fn schnitt(d: &Doc, b: &Book, von: Pt, bis: Pt) -> Vec<Schnittteil> {
    let e = &b.aussenleitungen;
    let mut out = Vec::new();
    let lang = von.dist(bis);
    if e.leer() || lang < EPS {
        return out;
    }
    let null = b.site.projektnull();
    let achse = (bis - von) * (1. / lang);
    for l in laeufe(d, b) {
        let leitung = &e.leitungen[&l.id];
        let Some(da) = leitung.aussen else { continue };
        for [p, q] in l.strecken() {
            let (Some(zp), Some(zq)) = (p.kote[ACHSE], q.kote[ACHSE]) else { continue };
            let Some([t, u]) = kreuzung([p.ort, q.ort], [von, bis]) else { continue };
            let s = p.station + (q.station - p.station) * t;
            if !(l.aussen[0] - EPS..=l.aussen[1] + EPS).contains(&s) {
                continue;
            }
            // Das Rohr endet an der Schachtwand. Im Schacht steht kein Rohr.
            let ort = p.ort + (q.ort - p.ort) * t;
            let im_schacht = |s: &Stelle| {
                let Some(Anschluss::Schacht(i)) = &s.an else { return false };
                e.schaechte.get(i).is_some_and(|x| x.durchmesser.is_some_and(|dm| x.ort.dist(ort) < dm / 2.))
            };
            if im_schacht(p) || im_schacht(q) {
                continue;
            }
            let richtung = (q.ort - p.ort) * (1. / p.ort.dist(q.ort));
            // Schräg geschnitten wird der Kreis zur Ellipse.
            let quer = (richtung.x * achse.y - richtung.y * achse.x).abs().max(0.05);
            let (m, z) = (u * lang, zp + (zq - zp) * t - null);
            let ring = (0..ECKEN).map(|i| {
                let w = i as f64 / ECKEN as f64 * std::f64::consts::TAU;
                [m + w.cos() * da / 2. / quer, z + w.sin() * da / 2.]
            });
            out.push((ring.collect(), ton(leitung)));
        }
    }
    for s in e.schaechte.values() {
        let (Some(dm), Some(o), Some(u)) = (s.durchmesser, &s.deckel, &s.sohle) else { continue };
        let w = s.ort - von;
        let (m, neben) = (w.x * achse.x + w.y * achse.y, (w.x * achse.y - w.y * achse.x).abs());
        if neben >= dm / 2. || m < 0. || m > lang {
            continue;
        }
        let halb = ((dm / 2.).powi(2) - neben * neben).sqrt();
        let (unten, oben) = (u.z - null, o.z - null);
        out.push((vec![[m - halb, unten], [m + halb, unten], [m + halb, oben], [m - halb, oben]], 0xcfd6d3));
    }
    out
}
/// Tiefster und höchster Punkt der geschnittenen Teile.
pub(crate) fn spanne(teile: &[Schnittteil]) -> Option<(f64, f64)> {
    let z = teile.iter().flat_map(|(q, _)| q.iter().map(|p| p[1]));
    z.fold(None, |s, z| Some(s.map_or((z, z), |(u, o): (f64, f64)| (u.min(z), o.max(z)))))
}

type Dreieck = [(Pt, f64); 3];
/// Mantel und Deckel eines Rohrs zwischen zwei Achspunkten.
fn rohr(a: [f64; 3], b: [f64; 3], radius: f64, f: &mut impl FnMut(Dreieck)) {
    let d: [f64; 3] = std::array::from_fn(|i| b[i] - a[i]);
    let n = d.iter().map(|v| v * v).sum::<f64>().sqrt();
    if n < EPS {
        return;
    }
    let d = d.map(|v| v / n);
    let flach = d[0].hypot(d[1]);
    // Zwei Richtungen quer zur Achse.
    let u = if flach < 1e-9 { [1., 0., 0.] } else { [-d[1] / flach, d[0] / flach, 0.] };
    let v = [d[1] * u[2] - d[2] * u[1], d[2] * u[0] - d[0] * u[2], d[0] * u[1] - d[1] * u[0]];
    let ring = |m: [f64; 3], i: usize| {
        let (s, c) = ((i % ECKEN) as f64 / ECKEN as f64 * std::f64::consts::TAU).sin_cos();
        let p: [f64; 3] = std::array::from_fn(|k| m[k] + radius * (c * u[k] + s * v[k]));
        (Pt::new(p[0], p[1]), p[2])
    };
    let mitte = |m: [f64; 3]| (Pt::new(m[0], m[1]), m[2]);
    for i in 0..ECKEN {
        let (p, q, r, s) = (ring(a, i), ring(a, i + 1), ring(b, i + 1), ring(b, i));
        f([p, q, r]);
        f([p, r, s]);
        f([mitte(a), q, p]);
        f([mitte(b), s, r]);
    }
}
/// Körper einer Leitung über Projekt-Null, soweit Höhen und Durchmesser da sind.
pub(crate) fn rohrkoerper(l: &Lauf, aussen: f64, null: f64, mut f: impl FnMut(Dreieck)) {
    for [von, bis] in l.abschnitte(l.aussen) {
        let (Some(za), Some(zb)) = (l.kote(ACHSE, von), l.kote(ACHSE, bis)) else { continue };
        let (a, b) = (l.ort(von), l.ort(bis));
        rohr([a.x, a.y, za - null], [b.x, b.y, zb - null], aussen / 2., &mut f);
    }
}
pub(crate) fn schachtkoerper(s: &Schacht, null: f64, mut f: impl FnMut(Dreieck)) {
    if let (Some(dm), Some(o), Some(u)) = (s.durchmesser, &s.deckel, &s.sohle) {
        rohr([s.ort.x, s.ort.y, u.z - null], [s.ort.x, s.ort.y, o.z - null], dm / 2., &mut f);
    }
}
/// Alle Körper für 3D, Höhen über Projekt-Null.
pub(crate) fn flaechen(d: &Doc, b: &Book, einzeln: Option<usize>, mut f: impl FnMut(Dreieck, [u8; 3])) {
    let e = &b.aussenleitungen;
    if e.leer() || einzeln.is_some_and(|i| !im_grundriss(b, i)) {
        return;
    }
    let null = b.site.projektnull();
    for l in laeufe(d, b) {
        let leitung = &e.leitungen[&l.id];
        if let Some(da) = leitung.aussen {
            rohrkoerper(&l, da, null, |t| f(t, rgb(ton(leitung))));
        }
    }
    for s in e.schaechte.values() {
        schachtkoerper(s, null, |t| f(t, [150, 158, 160]));
    }
}
