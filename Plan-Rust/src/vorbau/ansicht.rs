//! Darstellung in Grundriss, Planblatt, Ansicht, Schnitt und 3D. Alles liest
//! dieselbe Auswertung.
use super::*;
use crate::app::{sem, Plan, INK, RED, WHITE};
use crate::baukoerper::dach::{innen, wand};
use crate::dacheinbau::Farbe;
use crate::planblatt::Drawing;
use eframe::egui::{pos2, vec2, Align2, Color32, Galley, Painter, Pos2, Rect, Shape, Stroke, Vec2};
use std::rc::Rc;
use std::sync::Arc;

const GRAU: u32 = 0x526775;
const TINTE: u32 = 0x24343d;
const BLAU: u32 = 0x137a87;

/// Das Dach liegt über der Schnittebene des Grundrisses und steht deshalb
/// gestrichelt. Ungültige Vorbauten sind rot.
pub(super) fn malen(p: &Painter, s: &Stand, scale: f32, betont: bool, map: impl Fn(Pt) -> Pos2) {
    if s.umriss.is_empty() {
        return;
    }
    let farbe = if s.gueltig() { INK } else { RED };
    let ring = |k: &[Pt]| -> Vec<Pos2> { k.iter().chain(k.first()).map(|q| map(*q)).collect() };
    let ecken: Vec<Pos2> = s.umriss.iter().map(|q| map(*q)).collect();
    if s.art == Art::Vordach || !s.gueltig() {
        let fuellung = if s.gueltig() { Color32::from_rgb(157, 202, 211) } else { RED };
        p.add(Shape::convex_polygon(ecken.clone(), fuellung.gamma_multiply(0.22), Stroke::NONE));
    }
    p.extend(Shape::dashed_line(&ring(&s.umriss), Stroke::new(1.4_f32, farbe), 7., 4.));
    for k in &s.teilung {
        p.extend(Shape::dashed_line(&ring(k), Stroke::new(0.7_f32, farbe.gamma_multiply(0.7)), 4., 4.));
    }
    if let Some([a, b]) = s.pfeil.map(|x| x.map(&map)) {
        let stift = Stroke::new(1.2_f32, Color32::from_rgb(19, 122, 135));
        p.line_segment([a, b], stift);
        for q in spitze(a, b, 7.) {
            p.line_segment([b, q], stift);
        }
    }
    if betont {
        p.add(Shape::closed_line(ecken, Stroke::new(3_f32, Color32::from_rgb(67, 213, 230))));
    }
    if let Some((r, g, farbe)) = schild(p, s, scale, map) {
        p.rect_filled(r, 2, WHITE.gamma_multiply(0.9));
        p.galley(r.min + vec2(4., 1.), g, farbe);
    }
}
/// Enden der beiden Striche einer Pfeilspitze in `b`.
fn spitze(a: Pos2, b: Pos2, laenge: f32) -> [Pos2; 2] {
    let d = (b - a).normalized();
    let n = Vec2::new(-d.y, d.x);
    [b - d * laenge + n * laenge * 0.5, b - d * laenge - n * laenge * 0.5]
}
/// Name vor der tiefen Kante. Im kleinen Maßstab fehlt der Platz dafür.
fn schild(p: &Painter, s: &Stand, scale: f32, map: impl Fn(Pt) -> Pos2) -> Option<(Rect, Arc<Galley>, Color32)> {
    if scale < 22. || s.umriss.is_empty() {
        return None;
    }
    let (text, farbe) = if s.gueltig() { (s.name.clone(), INK) } else { (format!("{} · ungültig", s.name), RED) };
    let g = p.layout_no_wrap(text, sem(11.), farbe);
    let ecken: Vec<Pos2> = s.umriss.iter().map(|q| map(*q)).collect();
    let mitte = ecken.iter().fold(Vec2::ZERO, |a, b| a + b.to_vec2()) / ecken.len() as f32;
    let unten = ecken.iter().map(|q| q.y).fold(f32::MIN, f32::max);
    let r = Align2::CENTER_TOP.anchor_size(pos2(mitte.x, unten + 6.), g.size());
    Some((r.expand2(vec2(4., 1.)), g, farbe))
}

impl Plan {
    pub(super) fn vorbau_revision(&self) -> [u64; 2] {
        [self.revision.epoch(), self.revision.current()]
    }
    /// Auswertung zum aktuellen Planstand. Gerechnet wird nur nach Änderungen.
    pub(crate) fn vorbau_stand(&self) -> Rc<Vec<Stand>> {
        let revision = self.vorbau_revision();
        let mut merker = self.vorbau.stand.borrow_mut();
        match &*merker {
            Some((r, a)) if *r == revision => a.clone(),
            _ => {
                let a = Rc::new(auswerten(&self.doc, &self.book));
                *merker = Some((revision, a.clone()));
                a
            }
        }
    }
    fn vorbau_hier(&self) -> Vec<Stand> {
        if self.book.vorbauten.is_empty() {
            return Vec::new();
        }
        let ix = self.book.index();
        self.vorbau_stand().iter().filter(|s| s.ebene == Some(ix)).cloned().collect()
    }
    /// Vorbauten des aktiven Geschosses im Grundriss.
    pub(crate) fn vorbau_zeichnen(&self, p: &Painter, o: Pos2, scale: f32) {
        for s in self.vorbau_hier() {
            malen(p, &s, scale, false, |a| o + vec2(a.x as f32, a.y as f32) * scale);
        }
    }
    /// Beschriftungen der Vorbauten, damit Raumschilder ausweichen.
    pub(crate) fn vorbau_schilder(&self, p: &Painter, o: Pos2, scale: f32) -> Vec<Rect> {
        let map = |a: Pt| o + vec2(a.x as f32, a.y as f32) * scale;
        self.vorbau_hier().iter().filter_map(|s| schild(p, s, scale, map)).map(|x| x.0).collect()
    }
    /// Vorbau unter dem Zeiger, als Nummer in der Auswertung.
    pub(crate) fn vorbau_bei(&self, q: Pt) -> Option<usize> {
        if self.book.vorbauten.is_empty() {
            return None;
        }
        let ix = self.book.index();
        self.vorbau_stand().iter().position(|s| s.ebene == Some(ix) && innen(&s.umriss, q))
    }
}

/// Grundriss auf dem Planblatt.
pub(crate) fn drucken(d: &mut Drawing, doc: &Doc, book: &Book, ebene: usize, mm: f32, at: impl Fn(Pt) -> Pos2) {
    if book.vorbauten.is_empty() {
        return;
    }
    for s in auswerten(doc, book).iter().filter(|s| s.ebene == Some(ebene) && s.gueltig()) {
        let mut ring = |k: &[Pt], breite: f32, farbe: u32| {
            for (i, a) in k.iter().enumerate() {
                striche(at(*a), at(k[(i + 1) % k.len()]), |a, b| d.line(a, b, breite, farbe));
            }
        };
        ring(&s.umriss, 0.25, TINTE);
        for k in &s.teilung {
            ring(k, 0.13, GRAU);
        }
        if let Some([a, b]) = s.pfeil.map(|x| x.map(&at)) {
            d.line(a, b, 0.18, BLAU);
            for q in spitze(a, b, 1.6) {
                d.line(b, q, 0.18, BLAU);
            }
        }
        let breite = s.werte.map_or(0., |w| w.breite) as f32 * mm;
        if crate::planblatt::width(&s.name, 2.2, false) + 1. <= breite {
            let k: Vec<Pos2> = s.umriss.iter().map(|q| at(*q)).collect();
            let x = k.iter().map(|q| q.x).sum::<f32>() / k.len() as f32;
            let y = k.iter().map(|q| q.y).fold(f32::MIN, f32::max) + 2.4;
            d.text(x, y, s.name.clone(), 2.2, TINTE, false, 0);
        }
    }
}
fn striche(a: Pos2, b: Pos2, mut linie: impl FnMut(Pos2, Pos2)) {
    let l = a.distance(b);
    if l < 0.01 {
        return;
    }
    let u = (b - a) / l;
    let mut s = 0.;
    while s < l {
        linie(a + u * s, a + u * (s + 1.4).min(l));
        s += 2.2;
    }
}

/// Dreiecke für die 3D-Ansicht. `gap` rückt Geschosse auseinander. Ohne
/// `dach` bleibt der Blick in den Wintergarten frei, das Vordach steht immer.
pub(crate) fn flaechen(
    doc: &Doc,
    book: &Book,
    gap: f64,
    single: Option<usize>,
    dach: bool,
    mut melden: impl FnMut([(Pt, f64); 3], [u8; 3]),
) {
    if book.vorbauten.is_empty() {
        return;
    }
    for s in auswerten(doc, book) {
        let Some(ix) = s.ebene.filter(|e| single.is_none_or(|x| x == *e)) else { continue };
        if s.art == Art::Wintergarten && !dach {
            continue;
        }
        let z = wand::hoehe_von(book, ix) + gap * ix as f64;
        for f in s.koerper.iter().flat_map(|k| k.dreiecke(z)) {
            melden(f.points, f.color);
        }
    }
}

/// Schnittfiguren entlang a → b mit Weg, Höhe über Projekt-Null und Farbe.
pub(crate) fn schnitt(doc: &Doc, book: &Book, a: Pt, b: Pt) -> Vec<(Vec<[f64; 2]>, u32)> {
    let mut out = Vec::new();
    if book.vorbauten.is_empty() {
        return out;
    }
    for s in auswerten(doc, book) {
        let Some(ix) = s.ebene else { continue };
        let z = wand::hoehe_von(book, ix);
        for k in &s.koerper {
            let p = k.schnitt(a, b, z);
            if !p.is_empty() {
                out.push((p, k.farbe.zahl()));
            }
        }
    }
    out
}

/// Umrisse in einer Fassadenansicht, von hinten nach vorn. `ax` gibt Weg und
/// Tiefe, eine größere Tiefe liegt näher am Betrachter. Höhen über
/// Projekt-Null.
pub(crate) fn ansicht(doc: &Doc, book: &Book, ax: impl Fn(Pt) -> (f64, f64)) -> Vec<(Vec<[f64; 2]>, u32)> {
    let mut out: Vec<(f64, Vec<[f64; 2]>, u32)> = Vec::new();
    if book.vorbauten.is_empty() {
        return Vec::new();
    }
    for s in auswerten(doc, book) {
        let Some(ix) = s.ebene else { continue };
        let z = wand::hoehe_von(book, ix);
        for k in &s.koerper {
            let tief = k.unten.iter().chain(&k.oben).map(|p| ax(p.0).1);
            let mitte = tief.sum::<f64>() / (2 * k.unten.len()) as f64;
            let umriss = k.ansicht(|p| ax(p).0, z);
            if umriss.len() >= 3 && !verdeckt(doc, book, &umriss, mitte, &ax) {
                out.push((mitte, umriss, k.farbe.zahl()));
            }
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out.into_iter().map(|(_, u, f)| (u, f)).collect()
}

/// Steht eine Wand davor, die das Teil ganz verdeckt? Fenster in dieser Wand
/// bleiben unberücksichtigt.
fn verdeckt(doc: &Doc, book: &Book, umriss: &[[f64; 2]], tiefe: f64, ax: &impl Fn(Pt) -> (f64, f64)) -> bool {
    let grenze = |k: usize| {
        let werte = umriss.iter().map(move |p| p[k]);
        [werte.clone().fold(f64::INFINITY, f64::min), werte.fold(f64::NEG_INFINITY, f64::max)]
    };
    let (s, h) = (grenze(0), grenze(1));
    // Reihen übereinander stehender Wände verdecken gemeinsam.
    let mut frei = vec![h];
    for ix in 0..book.house.as_ref().map_or(1, |x| x.levels.len()) {
        let plan = book.house.as_ref().map_or(doc, |x| x.doc(doc, ix));
        let z = wand::hoehe_von(book, ix);
        for w in plan.items.iter().filter(|w| w.kind == Kind::Wall) {
            let (a, b) = (ax(w.a), ax(w.b));
            if (a.1 + b.1) * 0.5 <= tiefe + 0.01 {
                continue;
            }
            let d = w.thick * 0.5;
            if a.0.min(b.0) - d > s[0] || a.0.max(b.0) + d < s[1] {
                continue;
            }
            let (u, o) = (z, z + w.height);
            frei = frei
                .into_iter()
                .flat_map(|[lo, hi]| [[lo, hi.min(u)], [lo.max(o), hi]])
                .filter(|[lo, hi]| hi - lo > 1e-6)
                .collect();
        }
    }
    frei.is_empty()
}

/// Kennwerte eines Vorbaus für die Spalte.
pub(super) fn kennwerte(book: &Book, s: &Stand) -> Vec<String> {
    let Some(w) = s.werte else { return Vec::new() };
    let mut out = vec![format!(
        "{} × {} m · Anschluss {} m · Traufe {} m",
        zahl(w.breite, 2),
        zahl(w.tiefe, 2),
        zahl(w.anschluss, 2),
        zahl(w.vorn, 2)
    )];
    out.push(format!("Dachfläche {} m² · Neigung {}°", zahl(w.dach, 2), zahl(w.neigung, 1)));
    if let Some(g) = w.glas {
        out.push(format!("Glas {} m² · Rahmen und Sprossen {} m²", zahl(g.glas, 2), zahl(g.rahmen, 2)));
    }
    let v = &book.vorbauten;
    let (teilung, entwaesserung) = match s.art {
        Art::Vordach => {
            let x = v.vordach(&s.id);
            out.extend(x.map(|x| format!("{} · {}", x.eindeckung.titel(), x.tragart.titel())));
            (x.and_then(|x| x.verglasung.as_ref()), x.and_then(|x| x.entwaesserung))
        }
        Art::Wintergarten => {
            let x = v.wintergarten(&s.id);
            out.extend(x.map(|x| format!("Raum {}", Wintergarten::waermetext(x.beheizt))));
            (x.map(|x| &x.dach), x.and_then(|x| x.entwaesserung))
        }
    };
    out.extend(teilung.map(Verglasung::text));
    if let Some(r) = w.raum {
        out.push(format!(
            "Raum {} m² · mittlere Höhe {} m · {} m³",
            zahl(r.flaeche, 2),
            zahl(r.hoehe, 2),
            zahl(r.volumen, 2)
        ));
        out.push(format!("Verglaste Wände: Glas {} m² · Rahmen {} m²", zahl(r.wandglas, 2), zahl(r.wandrahmen, 2)));
    }
    if let Some(e) = entwaesserung {
        out.push(format!("{} · Regenfläche {} m²", e.text(), zahl(w.regen, 2)));
    }
    out
}

/// Farbe für IFC, Glas ist dort durchsichtig.
pub(crate) fn glasig(f: Farbe) -> bool {
    f == Farbe::Glas
}
