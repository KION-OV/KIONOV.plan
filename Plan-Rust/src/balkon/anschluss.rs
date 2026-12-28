//! Anschluss an Wand und Decke, abgeleitet aus der Lage des Umrisses.
//!
//! Eine Kante liegt an einer Wand, wenn sie höchstens 1 cm vor deren
//! Außenfläche verläuft. Kragt die Platte von der Decke aus, führt dort Beton
//! durch Putz und Dämmung bis an den Kern der Wand. Randdämmung und Randputz
//! der Geschossplatte sind an dieser Stelle offen, damit nichts doppelt zählt.
use super::koerper::{aussen, Koerper, Teil};
use super::*;
use crate::detail::Spec;
use crate::kern::{Doc, Item, Kind};
use crate::schichten::{Lage as Wandlage, Stueck};

/// Größter Abstand zwischen Kante und Wandfläche.
const NAH: f64 = 0.01;
/// Kürzeste Strecke, die als Anschluss oder freie Kante zählt.
const KURZ: f64 = 0.05;

fn dot(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}

/// Teil einer Kante, der an einer Wand liegt.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Strecke {
    pub kante: usize,
    pub wand: u32,
    /// Bereich entlang der Kante.
    pub t: [f64; 2],
    /// Bereich entlang der Wandachse.
    pub x: [f64; 2],
    pub a: Pt,
    pub b: Pt,
    /// Richtung von der Wandfläche zum Wandkern.
    hinein: Pt,
    /// Putz und Dämmung vor dem Kern. `None` ohne bekannten Aufbau oder auf
    /// der Innenseite der Wand.
    pub vor_kern: Option<f64>,
}
impl Strecke {
    /// Höhenbereich, in dem Platte und Rohdecke aneinanderliegen.
    pub fn ueberdeckung(&self, book: &Book, a: &Angabe, h: &Hoehen) -> Option<[f64; 2]> {
        let p = &book.house.as_ref()?.levels.get(a.ebene)?.plate;
        if p.holz.is_some() {
            return None;
        }
        let z = h.z(a.ebene);
        let (oben, unten) = a.platte(h);
        let o = oben.z(self.a).min(oben.z(self.b)).min(z - p.finish);
        let u = unten.z(self.a).max(z - p.depth());
        (o - u > 1e-3).then_some([u, o])
    }
    /// Beton und thermische Trennung in der Fassade einer auskragenden Platte.
    pub fn koerper(&self, book: &Book, a: &Angabe, h: &Hoehen) -> Vec<Koerper> {
        let mut out = Vec::new();
        let Some(tief) = self.vor_kern.filter(|t| *t > 1e-3 && a.lagerung == Some(Lagerung::Auskragend)) else {
            return out;
        };
        let Some([unten, oben]) = self.ueberdeckung(book, a, h) else { return out };
        let mut neu = |teil, von: f64, bis: f64| {
            if bis - von > 1e-6 {
                let (n, m) = (self.hinein * von, self.hinein * bis);
                out.push(Koerper {
                    teil,
                    ring: ausrichten(vec![self.a + n, self.b + n, self.b + m, self.a + m]),
                    oben: koerper::Ebene::eben(oben),
                    unten: koerper::Ebene::eben(unten),
                });
            }
        };
        let trennung = a.trennung.unwrap_or(0.).min(tief);
        neu(Teil::Anschluss, 0., tief - trennung);
        neu(Teil::Trennung, tief - trennung, tief);
        out
    }
}

/// Putz und Dämmung der Wand, wenn ihr Aufbau zur Wanddicke passt.
fn vor_kern(book: &Book, w: &Item) -> Option<f64> {
    let mm = (w.thick * 1000.) as f32;
    let s = book.walls.get(&w.id).cloned().unwrap_or_else(|| Spec::for_wall(mm));
    let passt = (s.total() - mm).abs() < 0.05 && s.range().is_ok() && !s.partition();
    passt.then(|| (s.outside + s.insulation) as f64 / 1000.)
}

/// Strecken der Kanten, die an dieser Wand liegen.
fn an_wand(book: &Book, a: &Angabe, w: &Item) -> Vec<Strecke> {
    let len = w.a.dist(w.b);
    if w.kind != Kind::Wall || len < KURZ || w.thick < EPS {
        return Vec::new();
    }
    let u = (w.b - w.a) * len.recip();
    // Wie im Schichtmodell liegt die Außenseite rechts der Achsnormalen.
    let v = Pt::new(-u.y, u.x);
    let halb = w.thick * 0.5;
    let mut out = Vec::new();
    for kante in 0..a.umriss.len() {
        let (p, q) = a.kante(kante);
        let n = aussen((p, q));
        let richtung = dot(n, v);
        if richtung.abs() < 0.9999 {
            continue;
        }
        // Zeigt die Kante gegen +v, liegt der Balkon auf der Seite −v.
        let seite = -richtung.signum();
        if (dot(p - w.a, v) - seite * halb).abs() > NAH {
            continue;
        }
        let (xp, xq) = (dot(p - w.a, u), dot(q - w.a, u));
        // An einer Außenecke reicht die Wandfläche über das Achsende hinaus.
        let lo = xp.min(xq).max(-halb);
        let hi = xp.max(xq).min(len + halb);
        if hi - lo < KURZ {
            continue;
        }
        let t = |x: f64| (x - xp).abs();
        let (mut t0, mut t1) = (t(lo), t(hi));
        if t0 > t1 {
            (t0, t1) = (t1, t0);
        }
        let d = (q - p) * p.dist(q).recip();
        out.push(Strecke {
            kante,
            wand: w.id,
            t: [t0, t1],
            x: [lo, hi],
            a: p + d * t0,
            b: p + d * t1,
            hinein: n,
            vor_kern: if seite < 0. { vor_kern(book, w) } else { None },
        });
    }
    out
}

/// Alle Anschlüsse eines Balkons an Wände seines Geschosses.
pub(crate) fn strecken(doc: &Doc, book: &Book, a: &Angabe) -> Vec<Strecke> {
    let plan = match &book.house {
        Some(h) if a.ebene < h.levels.len() => h.doc(doc, a.ebene),
        Some(_) => return Vec::new(),
        None => doc,
    };
    let mut out: Vec<Strecke> = plan.items.iter().flat_map(|w| an_wand(book, a, w)).collect();
    out.sort_by(|x, y| x.kante.cmp(&y.kante).then(x.t[0].total_cmp(&y.t[0])));
    out
}

/// Vereinigte Bereiche einer Kante, die an Wänden liegen.
fn belegt(an: &[Strecke], kante: usize) -> Vec<[f64; 2]> {
    let mut out: Vec<[f64; 2]> = Vec::new();
    for s in an.iter().filter(|s| s.kante == kante) {
        match out.last_mut() {
            Some(l) if s.t[0] <= l[1] + 1e-6 => l[1] = l[1].max(s.t[1]),
            _ => out.push(s.t),
        }
    }
    out
}
/// Länge des Anschlusses an einer Kante.
pub(super) fn belegte_laenge(an: &[Strecke], kante: usize) -> f64 {
    belegt(an, kante).iter().map(|[u, o]| o - u).sum()
}
/// Bereiche einer Kante, die an keiner Wand liegen.
pub(super) fn freie(a: &Angabe, an: &[Strecke], kante: usize) -> Vec<[f64; 2]> {
    let (p, q) = a.kante(kante);
    let l = p.dist(q);
    let mut out = Vec::new();
    let mut ab = 0.;
    for [u, o] in belegt(an, kante).into_iter().chain([[l, l]]) {
        if u - ab >= KURZ {
            out.push([ab, u]);
        }
        ab = o.max(ab);
    }
    out
}

/// Außenseite einer Wand mit Türen und bodentiefen Fenstern.
pub(super) struct Aussenseite {
    pub id: u32,
    pub a: Pt,
    pub b: Pt,
    pub zugaenge: Vec<(Pt, Pt)>,
}
/// Außenseiten der Wände eines Geschosses, vor denen keine Geschossplatte
/// liegt.
pub(super) fn aussenflaechen(doc: &Doc, book: &Book, ebene: usize) -> Vec<Aussenseite> {
    let Some(haus) = book.house.as_ref().filter(|h| ebene < h.levels.len()) else { return Vec::new() };
    let (plan, umriss) = (haus.doc(doc, ebene), &haus.levels[ebene].plate.outline);
    let mut out = Vec::new();
    for w in plan.items.iter().filter(|w| w.kind == Kind::Wall && w.a.dist(w.b) > KURZ) {
        let u = (w.b - w.a) * w.a.dist(w.b).recip();
        let ab = Pt::new(u.y, -u.x) * (w.thick * 0.5);
        if crate::teilgeschoss::innen(umriss, (w.a + w.b) * 0.5 + ab * 1.2) {
            continue;
        }
        let zugaenge = plan.items.iter().filter(|o| o.kind.is_opening() && o.host == w.id && o.sill < 0.05);
        out.push(Aussenseite {
            id: w.id,
            a: w.a + ab,
            b: w.b + ab,
            zugaenge: zugaenge.map(|o| (o.a + ab, o.b + ab)).collect(),
        });
    }
    out
}

/// Öffnet Randdämmung und Randputz einer Wand, wo ein auskragender Balkon an
/// die Decke anschließt. Höhen der Stücke liegen über dem Fertigfußboden.
pub(crate) fn rand_oeffnen(teile: &mut Vec<Stueck>, book: &Book, w: &Item) {
    if book.balkone.is_empty() {
        return;
    }
    let Some(haus) = &book.house else { return };
    let ebene = haus.position(w.id);
    let h = Hoehen::aus(book);
    let null = h.z(ebene);
    for b in book.balkone.auf(ebene).filter(|b| b.angabe.lagerung == Some(Lagerung::Auskragend)) {
        for s in an_wand(book, &b.angabe, w).iter().filter(|s| s.vor_kern.is_some()) {
            if let Some([u, o]) = s.ueberdeckung(book, &b.angabe, &h) {
                let mut neu = Vec::with_capacity(teile.len() + 4);
                for t in teile.drain(..) {
                    aussparen(&mut neu, t, w, s.x, [u - null, o - null]);
                }
                *teile = neu;
            }
        }
    }
}
/// Zerlegt ein Stück des Deckenrands um den Ausschnitt. Seine Ecken laufen
/// außen entlang der Achse und innen zurück.
fn aussparen(out: &mut Vec<Stueck>, s: Stueck, w: &Item, x: [f64; 2], z: [f64; 2]) {
    if !matches!(s.lage, Wandlage::Randdaemmung | Wandlage::Randputz) || s.unten >= z[1] || s.oben <= z[0] {
        out.push(s);
        return;
    }
    let u = (w.b - w.a) * w.a.dist(w.b).recip();
    let [a, b, c, d] = s.polygon;
    let lage = |p: Pt| dot(p - w.a, u);
    // Punkt auf der Außen- oder Innenkante bei dieser Achslage.
    let auf = |p: Pt, q: Pt, x: f64| {
        let (sp, sq) = (lage(p), lage(q));
        p + (q - p) * ((x - sp) / (sq - sp).max(EPS)).clamp(0., 1.)
    };
    let (lo, hi) = (lage(a).min(lage(d)), lage(b).max(lage(c)));
    let (von, bis) = (x[0].max(lo), x[1].min(hi));
    if bis - von <= EPS {
        out.push(s);
        return;
    }
    let [a0, a1] = [von, bis].map(|x| auf(a, b, x));
    let [d0, d1] = [von, bis].map(|x| auf(d, c, x));
    let mut neu = |polygon: [Pt; 4], unten: f64, oben: f64| {
        let breit = polygon[0].dist(polygon[1]).max(polygon[3].dist(polygon[2])) > 1e-6;
        if breit && oben - unten > 1e-6 {
            out.push(Stueck { polygon, unten, oben, ..s });
        }
    };
    neu([a, a0, d0, d], s.unten, s.oben);
    neu([a1, b, c, d1], s.unten, s.oben);
    neu([a0, a1, d1, d0], s.unten, z[0].max(s.unten));
    neu([a0, a1, d1, d0], z[1].min(s.oben), s.oben);
}
