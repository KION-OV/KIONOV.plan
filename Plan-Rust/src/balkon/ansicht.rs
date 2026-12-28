//! Darstellung der Balkone: Grundriss am Bildschirm und im Druck, Körper für
//! 3D, Schnittflächen und Gebäudeansicht.
use super::anschluss::strecken;
use super::koerper::{alle, aussen, schwerpunkt};
use super::*;
use crate::erschliessung::{formen_drucken, formen_malen, Form};
use crate::kern::{Doc, Kind};
use crate::planblatt::Drawing;
use eframe::egui::{Painter, Pos2, Rect};

const TINTE: u32 = 0x24343d;
const GRAU: u32 = 0x7b8a92;
const FLAECHE: u32 = 0xf1ece3;

fn dot(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}
fn grenzen(p: &[Pt]) -> (Pt, Pt) {
    let start = (Pt::new(f64::MAX, f64::MAX), Pt::new(f64::MIN, f64::MIN));
    p.iter().fold(start, |(lo, hi), p| {
        (Pt::new(lo.x.min(p.x), lo.y.min(p.y)), Pt::new(hi.x.max(p.x), hi.y.max(p.y)))
    })
}

/// Grundriss eines Balkons: Fläche, Kante, Geländer, Gefällepfeil und Kennung.
pub(super) fn plan(doc: &Doc, book: &Book, b: &Balkon) -> Vec<Form> {
    let a = &b.angabe;
    let ring: Vec<Pt> = a.umriss.iter().chain(a.umriss.first()).copied().collect();
    let linie = |punkte: Vec<Pt>, farbe, kraeftig| Form::Linie { punkte, farbe, kraeftig, gestrichelt: false };
    let mut f = vec![Form::Flaeche(a.umriss.clone(), FLAECHE), linie(ring, GRAU, false)];
    let an = strecken(doc, book, a);
    for (i, [t0, t1]) in a.gelaenderstrecken(&an) {
        let (p, q) = a.kante(i);
        let d = (q - p) * p.dist(q).recip();
        f.push(linie(vec![p + d * t0, p + d * t1], TINTE, true));
    }
    let m = schwerpunkt(&a.umriss);
    let (lo, hi) = grenzen(&a.umriss);
    let mut text = b.kennung().text();
    if let Some(g) = a.gefaelle {
        let n = aussen(a.kante(g.nach));
        let tief = a.umriss.iter().map(|p| dot(n, *p - m)).fold(0., f64::max);
        let (von, bis) = (m + n * (tief * 0.35), m + n * (tief * 0.8));
        if g.prozent > 0. && von.dist(bis) > 0.05 {
            f.push(linie(vec![von, bis], GRAU, false));
            f.push(Form::Pfeil { ort: bis, von, breite: tief.min(1.5) });
        }
        text = format!("{text} · {} %", zahl(g.prozent, 1));
    }
    f.push(Form::Text { ort: m, text, platz: hi.x - lo.x });
    f
}

/// Zeichnet die Balkone einer Ebene. `wahl` hebt einen hervor.
pub(super) fn malen(p: &Painter, doc: &Doc, book: &Book, ebene: usize, scale: f32, wahl: Option<u32>, map: impl Fn(Pt) -> Pos2) {
    for b in book.balkone.auf(ebene) {
        formen_malen(p, plan(doc, book, b), scale, wahl == Some(b.id), &map);
    }
}

/// Grundriss auf Papier. `mm` sind Millimeter je Meter.
pub(crate) fn drucken(d: &mut Drawing, doc: &Doc, book: &Book, ebene: usize, mm: f32, avoid: &mut Vec<Rect>, at: impl Fn(Pt) -> Pos2) {
    for b in book.balkone.auf(ebene) {
        formen_drucken(d, plan(doc, book, b), mm, &at);
    }
    avoid.extend(rechtecke(book, ebene).into_iter().map(|(lo, hi)| Rect::from_two_pos(at(lo), at(hi))));
}

/// Umschließendes Rechteck je Balkon, für Bildausschnitt und Textplätze.
pub(crate) fn rechtecke(book: &Book, ebene: usize) -> Vec<(Pt, Pt)> {
    book.balkone.auf(ebene).map(|b| grenzen(&b.angabe.umriss)).collect()
}

/// Dreiecke für die 3D-Ansicht. In der Explosionsansicht rückt jede Ebene um
/// `gap` nach oben, `single` zeigt nur eine Ebene.
pub(crate) fn flaechen(doc: &Doc, book: &Book, gap: f64, single: Option<usize>, mut f: impl FnMut([(Pt, f64); 3], [u8; 3])) {
    for (b, koerper) in alle(doc, book) {
        let ebene = b.angabe.ebene;
        if single.is_some_and(|e| e != ebene) {
            continue;
        }
        for k in koerper {
            let c = k.teil.farbe();
            let farbe = [(c >> 16) as u8, (c >> 8) as u8, c as u8];
            k.dreiecke(gap * ebene as f64, |t| f(t, farbe));
        }
    }
}

/// Schnittflächen als Vierecke aus Abstand ab A und absoluter Höhe.
pub(crate) fn schnitt(doc: &Doc, book: &Book, a: Pt, b: Pt) -> Vec<([[f64; 2]; 4], u32)> {
    alle(doc, book)
        .flat_map(|(_, k)| k)
        .flat_map(|k| k.schnitt(a, b).into_iter().map(move |q| (q, k.teil.farbe())))
        .collect()
}
/// Tiefster und höchster geschnittener Punkt.
pub(crate) fn spanne(teile: &[([[f64; 2]; 4], u32)]) -> Option<(f64, f64)> {
    crate::erschliessung::spanne(teile)
}

/// Sichtbares Rechteck in der Gebäudeansicht.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Ansichtsteil {
    /// Waagrechte Ansichtskoordinate von und bis.
    pub s: [f64; 2],
    pub z: [f64; 2],
    pub farbe: u32,
}
/// Balkone in der Gebäudeansicht, von hinten nach vorn. `ax` liefert die
/// waagrechte Koordinate und die Tiefe, größere Tiefe liegt näher am
/// Betrachter. Wände desselben Geschosses und darunter verdecken, was hinter
/// ihnen liegt.
pub(crate) fn ansicht(doc: &Doc, book: &Book, ax: impl Fn(Pt) -> (f64, f64)) -> Vec<Ansichtsteil> {
    let mut out: Vec<(f64, Ansichtsteil)> = Vec::new();
    for (b, koerper) in alle(doc, book) {
        let e = b.angabe.ebene;
        let tiefe = |ring: &[Pt]| ring.iter().map(|p| ax(*p).1).fold(f64::MIN, f64::max);
        let vorn = tiefe(&b.angabe.umriss);
        // Die Platte liegt vor den Wänden über und unter ihr.
        let mut davor: Vec<[f64; 2]> = Vec::new();
        for i in e.saturating_sub(1)..=e {
            let plan = book.house.as_ref().map_or(doc, |h| h.doc(doc, i));
            for w in plan.items.iter().filter(|w| w.kind == Kind::Wall) {
                let (p, q) = (ax(w.a), ax(w.b));
                if (p.1 + q.1) * 0.5 > vorn {
                    // Eine quer stehende Wand verdeckt nur ihre Dicke.
                    let rand = if (p.0 - q.0).abs() < 0.01 { w.thick * 0.5 } else { 0. };
                    davor.push([p.0.min(q.0) - rand, p.0.max(q.0) + rand]);
                }
            }
        }
        davor.sort_by(|a, b| a[0].total_cmp(&b[0]));
        for k in koerper {
            if matches!(k.teil, Teil::Anschluss | Teil::Trennung) {
                continue;
            }
            let s = k.ring.iter().map(|p| ax(*p).0);
            let (lo, hi) = s.fold((f64::MAX, f64::MIN), |(u, o), s| (u.min(s), o.max(s)));
            let (unten, oben) = k.hoehen();
            let vorn = tiefe(&k.ring);
            let mut teil = |von: f64, bis: f64| {
                if bis - von > 1e-6 {
                    out.push((vorn, Ansichtsteil { s: [von, bis], z: [unten, oben], farbe: k.teil.farbe() }));
                }
            };
            let mut ab = lo;
            for [u, o] in &davor {
                teil(ab, u.min(hi));
                ab = ab.max(*o);
            }
            teil(ab, hi);
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out.into_iter().map(|(_, t)| t).collect()
}
