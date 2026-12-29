//! Ruhende Häuser und Gebäudefugen in Grundriss, Schnitt und 3D.
//!
//! Wände, Platten, Dächer und Baukörper der anderen Häuser stehen mit ihren
//! wahren Maßen im Bild, Ausbau und Technik nicht. Bearbeiten lässt sich immer
//! das Haus in der Zeichnung.
use super::fuge::{verschneiden, Lauf, Messung, Teil};
use super::*;
use crate::app::{sem, Plan, INK, SUB, WHITE};
use crate::baukoerper::Face;
use crate::kern::Kind;
use crate::platte;
use eframe::egui::{vec2, Align2, Color32, Painter, Pos2, Shape, Stroke};
use i_overlay::core::overlay_rule::OverlayRule;
use std::rc::Rc;

const WAND: [u8; 3] = [226, 224, 217];
const PLATTE: [u8; 3] = [195, 202, 206];
const GLAS: [u8; 3] = [110, 166, 194];
/// Füllung der Fuge, auch im IFC.
pub(crate) const FUGE: [u8; 3] = [214, 164, 92];

fn einheit(a: Pt, b: Pt) -> Pt {
    (b - a) * a.dist(b).recip()
}
fn quad(s: [f64; 2], z: [f64; 2]) -> Vec<Pt> {
    vec![Pt::new(s[0], z[0]), Pt::new(s[1], z[0]), Pt::new(s[1], z[1]), Pt::new(s[0], z[1])]
}

/// Senkrechter Körper aus Flächen in (s, z), in der Dicke `t` entlang `n`.
fn koerper(teile: &[Teil], o: Pt, u: Pt, n: Pt, t: f64, color: [u8; 3]) -> Vec<Face> {
    let p = |q: Pt, tiefe: f64| (o + u * q.x + n * tiefe, q.y);
    let mut out = Vec::new();
    for [a, b, c] in crate::teilgeschoss::platte::dreiecke(teile) {
        out.push(Face { points: [p(a, 0.), p(b, 0.), p(c, 0.)], color });
        out.push(Face { points: [p(a, t), p(c, t), p(b, t)], color });
    }
    for r in teile.iter().flatten() {
        for (a, b) in r.iter().zip(r.iter().cycle().skip(1)) {
            out.push(Face { points: [p(*a, 0.), p(*b, 0.), p(*b, t)], color });
            out.push(Face { points: [p(*a, 0.), p(*b, t), p(*a, t)], color });
        }
    }
    out
}
/// Fuge als Körper in Projektkoordinaten.
pub(crate) fn fugenkoerper(l: &Lauf) -> Vec<Face> {
    koerper(&l.teile, l.ursprung, l.u, l.n, l.breite, FUGE)
}

/// Wand bis zur Außenecke. Bei einem T-Stoß endet sie auf der Achse.
fn wandring(d: &Doc, w: &Item) -> [Pt; 4] {
    let u = einheit(w.a, w.b);
    let n = Pt::new(-u.y, u.x) * (w.thick * 0.5);
    let ecke = |p: Pt| {
        let quer = d.items.iter().filter(|o| {
            o.kind == Kind::Wall && o.id != w.id && (o.a.dist(p) < 1e-3 || o.b.dist(p) < 1e-3) && {
                let v = o.b - o.a;
                (u.x * v.y - u.y * v.x).abs() > 0.5 * o.a.dist(o.b)
            }
        });
        quer.map(|o| o.thick * 0.5).fold(0., f64::max)
    };
    let (a, b) = (w.a - u * ecke(w.a), w.b + u * ecke(w.b));
    [a + n, b + n, b - n, a - n]
}
fn waende(d: &Doc) -> impl Iterator<Item = &Item> {
    d.items.iter().filter(|w| w.kind == Kind::Wall && w.a.dist(w.b) > 1e-3)
}
fn oeffnungen(d: &Doc, wand: u32) -> impl Iterator<Item = &Item> {
    d.items.iter().filter(move |o| o.kind.is_opening() && o.host == wand)
}

/// Dreiecke eines Hauses in seinen eigenen Koordinaten.
fn haus3d(doc: &Doc, book: &Book, gap: f64, cap: bool) -> Vec<Face> {
    let mut out = book.volumes.mesh_with_cabinets(book, gap, cap, |_, _| {});
    let h = book.house.as_ref();
    for i in 0..h.map_or(1, |h| h.levels.len()) {
        let d = h.map_or(doc, |h| h.doc(doc, i));
        let z = h.map_or(0., |h| h.z(i)) + gap * i as f64;
        for w in waende(d) {
            let ring = wandring(d, w);
            let (o, u, n) = (ring[3], einheit(ring[3], ring[2]), einheit(ring[3], ring[0]));
            let s = |p: Pt| (p.x - o.x) * u.x + (p.y - o.y) * u.y;
            let mut loecher = Vec::new();
            for f in oeffnungen(d, w.id) {
                let (a, b) = (s(f.a).min(s(f.b)), s(f.a).max(s(f.b)));
                let hoch = [z + f.sill, z + f.sill + f.height];
                loecher.push(quad([a, b], hoch));
                if f.kind == Kind::Window {
                    let scheibe = vec![vec![quad([a, b], hoch)]];
                    out.extend(koerper(&scheibe, o + n * (w.thick * 0.5 - 0.01), u, n, 0.02, GLAS));
                }
            }
            let flaeche = [quad([0., o.dist(ring[2])], [z, z + w.height])];
            let teile = verschneiden(&flaeche, &loecher, OverlayRule::Difference);
            out.extend(koerper(&teile, o, u, n, w.thick, WAND));
        }
        let Some(h) = h else { continue };
        let p = &h.levels[i].plate;
        plattenkoerper(&mut out, &p.outline, &h.loecher(i), [z - p.depth(), z]);
        if cap && i + 1 == h.levels.len() {
            let z = z + h.levels[i].clear + gap;
            plattenkoerper(&mut out, &h.roof.outline, &[], [z, z + h.roof.depth()]);
        }
    }
    out
}
fn plattenkoerper(out: &mut Vec<Face>, umriss: &[Pt], loecher: &[(Pt, Pt)], z: [f64; 2]) {
    for [a, b, c] in platte::mit_loechern(umriss, loecher) {
        out.push(Face { points: [(a, z[1]), (b, z[1]), (c, z[1])], color: PLATTE });
        out.push(Face { points: [(a, z[0]), (c, z[0]), (b, z[0])], color: PLATTE });
    }
    let loch = |&(lo, hi): &(Pt, Pt)| vec![lo, Pt::new(hi.x, lo.y), hi, Pt::new(lo.x, hi.y)];
    for r in std::iter::once(umriss.to_vec()).chain(loecher.iter().map(loch)) {
        for (a, b) in r.iter().zip(r.iter().cycle().skip(1)) {
            out.push(Face { points: [(*a, z[0]), (*b, z[0]), (*b, z[1])], color: PLATTE });
            out.push(Face { points: [(*a, z[0]), (*b, z[1]), (*a, z[1])], color: PLATTE });
        }
    }
}

/// Alle anderen Häuser und die Fugen in den Koordinaten des Hauses in der
/// Zeichnung. Auseinandergezogene Geschosse zeigen keine Fuge.
pub(crate) fn flaechen(doc: &Doc, book: &Book, gap: f64, cap: bool, mut push: impl FnMut([(Pt, f64); 3], [u8; 3])) {
    let g = &book.hausgruppe;
    let Some(ich) = g.aktiv() else { return };
    for h in &g.haeuser {
        let Some(r) = &h.inhalt else { continue };
        let dz = h.hoehe - ich.hoehe;
        for f in haus3d(r.doc(), r.book(), gap, cap) {
            push(f.points.map(|(p, z)| (ich.lokal(h.projekt(p)), z + dz)), f.color);
        }
    }
    if gap > 1e-6 {
        return;
    }
    for f in g.fugen.iter().filter(|f| f.art == Art::Zweischalig) {
        for t in fuge::messen(doc, book, f).laeufe.iter().flat_map(fugenkoerper) {
            push(t.points.map(|(p, z)| (ich.lokal(p), z - ich.hoehe)), t.color);
        }
    }
}

/// Geschnittene Teile der anderen Häuser und die Fugen: Umriss aus Abstand vom
/// Linienanfang und Höhe über dem Nullpunkt des Hauses in der Zeichnung.
pub(crate) fn schnitt(doc: &Doc, book: &Book, a: Pt, b: Pt) -> Vec<(Vec<[f64; 2]>, u32)> {
    let g = &book.hausgruppe;
    let Some(ich) = g.aktiv() else { return Vec::new() };
    let farbe = |[r, g, b]: [u8; 3]| u32::from_be_bytes([0, r, g, b]);
    let mut out: Vec<(Vec<[f64; 2]>, u32)> = Vec::new();
    for h in &g.haeuser {
        let Some(r) = &h.inhalt else { continue };
        let (d, buch) = (r.doc(), r.book());
        let (p, q) = (h.lokal(ich.projekt(a)), h.lokal(ich.projekt(b)));
        let dz = h.hoehe - ich.hoehe;
        let mut flaeche = |soll: Vec<Vec<Pt>>, ab: &[Vec<Pt>], c: [u8; 3]| {
            for t in verschneiden(&soll, ab, OverlayRule::Difference) {
                let Some(ring) = t.first() else { continue };
                out.push((ring.iter().map(|p| [p.x, p.y + dz]).collect(), farbe(c)));
            }
        };
        let strecken = |ring: &[Pt], z: [f64; 2]| -> Vec<Vec<Pt>> {
            platte::strecken(ring, p, q).into_iter().filter(|(x, y)| y - x > 1e-4).map(|(x, y)| quad([x, y], z)).collect()
        };
        let haus = buch.house.as_ref();
        for i in 0..haus.map_or(1, |h| h.levels.len()) {
            let plan = haus.map_or(d, |h| h.doc(d, i));
            let z = haus.map_or(0., |h| h.z(i));
            for w in waende(plan) {
                let n = {
                    let u = einheit(w.a, w.b);
                    Pt::new(-u.y, u.x) * (w.thick * 0.5 + 0.01)
                };
                let mut ab = Vec::new();
                for o in oeffnungen(plan, w.id) {
                    ab.extend(strecken(&[o.a + n, o.b + n, o.b - n, o.a - n], [z + o.sill, z + o.sill + o.height]));
                }
                flaeche(strecken(&wandring(plan, w), [z, z + w.height]), &ab, WAND);
            }
            let Some(h) = haus else { continue };
            let f = &h.levels[i];
            let mut ab = Vec::new();
            for (lo, hi) in h.loecher(i) {
                let ring = [lo, Pt::new(hi.x, lo.y), hi, Pt::new(lo.x, hi.y)];
                ab.extend(strecken(&ring, [z - f.plate.depth() - 1., z + 1.]));
            }
            let roh = z - f.plate.finish;
            flaeche(strecken(&f.plate.outline, [roh - f.plate.slab, roh]), &ab, PLATTE);
            if f.plate.finish > 0. {
                flaeche(strecken(&f.plate.outline, [roh, z]), &ab, WAND);
            }
            if i + 1 == h.levels.len() {
                let z = z + f.clear;
                flaeche(strecken(&h.roof.outline, [z, z + h.roof.depth()]), &[], PLATTE);
            }
        }
        for s in buch.volumes.sections(buch, p, q).into_iter().filter(|s| s.x1 - s.x0 > 1e-4) {
            let [u0, u1] = [s.z0, s.z1].map(|z| s.base.unwrap_or(z - s.depth) + dz);
            out.push((vec![[s.x0, u0], [s.x1, u1], [s.x1, s.z1 + dz], [s.x0, s.z0 + dz]], farbe(PLATTE)));
        }
    }
    for f in g.fugen.iter().filter(|f| f.art == Art::Zweischalig) {
        for l in fuge::messen(doc, book, f).laeufe {
            let ring = l.grundriss().map(|p| ich.lokal(p));
            for (x0, x1) in platte::strecken(&ring, a, b).into_iter().filter(|(x, y)| y - x > 1e-4) {
                let mitte = ich.projekt(a + einheit(a, b) * ((x0 + x1) * 0.5)) - l.ursprung;
                let s = mitte.x * l.u.x + mitte.y * l.u.y;
                let [unten, oben] = l.hoehen();
                let streifen = [quad([s - 1e-3, s + 1e-3], [unten - 1., oben + 1.])];
                for t in l.teile.iter().flat_map(|t| verschneiden(t, &streifen, OverlayRule::Intersect)) {
                    let z = t.iter().flatten().fold([f64::MAX, f64::MIN], |z, p| [z[0].min(p.y), z[1].max(p.y)]);
                    let [z0, z1] = z.map(|z| z - ich.hoehe);
                    out.push((vec![[x0, z0], [x1, z0], [x1, z1], [x0, z1]], farbe(FUGE)));
                }
            }
        }
    }
    out
}

struct Hausbild {
    name: String,
    mitte: Pt,
    waende: Vec<[Pt; 4]>,
    oeffnungen: Vec<[Pt; 4]>,
}
/// Alles, was der Grundriss von den anderen Häusern zeigt.
pub(crate) struct Grundbild {
    haeuser: Vec<Hausbild>,
    fugen: Vec<([Pt; 4], String)>,
}
fn grundbild(doc: &Doc, book: &Book, messungen: &[(Fuge, Messung)]) -> Grundbild {
    let mut out = Grundbild { haeuser: Vec::new(), fugen: Vec::new() };
    let g = &book.hausgruppe;
    let Some(ich) = g.aktiv() else { return out };
    // Gezeigt wird das entsprechende Geschoss, vom Erdgeschoss aus gezählt.
    let ueber = book.house.as_ref().map_or(0, |h| h.active as isize - h.datum.ground as isize);
    for h in &g.haeuser {
        let Some(r) = &h.inhalt else { continue };
        let plan = match &r.book().house {
            None if ueber == 0 => r.doc(),
            None => continue,
            Some(x) => match usize::try_from(x.datum.ground as isize + ueber) {
                Ok(i) if i < x.levels.len() => x.doc(r.doc(), i),
                _ => continue,
            },
        };
        let hier = |p: Pt| ich.lokal(h.projekt(p));
        let ringe: Vec<[Pt; 4]> = waende(plan).map(|w| wandring(plan, w).map(hier)).collect();
        let offen = waende(plan).flat_map(|w| {
            let u = einheit(w.a, w.b);
            let n = Pt::new(-u.y, u.x) * (w.thick * 0.5);
            oeffnungen(plan, w.id).map(move |o| [o.a + n, o.b + n, o.b - n, o.a - n].map(hier))
        });
        let oeffnungen = offen.collect();
        let ecken = || ringe.iter().flatten();
        let n = ecken().count().max(1) as f64;
        let mitte = ecken().fold(Pt::default(), |s, p| s + *p) * n.recip();
        out.haeuser.push(Hausbild { name: h.name.clone(), mitte, waende: ringe, oeffnungen });
    }
    for (f, m) in messungen.iter().filter(|(f, _)| f.art == Art::Zweischalig) {
        let _ = doc;
        for l in &m.laeufe {
            let mm = (l.breite * 1000.).round();
            let stoff = if f.stoff.is_empty() { "Füllung offen" } else { f.stoff.as_str() };
            out.fugen.push((l.grundriss().map(|p| ich.lokal(p)), format!("Fuge {mm} mm · {stoff}")));
        }
    }
    out
}

/// Gemessene Fugen und Grundriss zu einem Planstand.
pub(crate) struct Stand {
    revision: [u64; 2],
    ebene: usize,
    pub messungen: Vec<(Fuge, Messung)>,
    bild: Grundbild,
}

impl Plan {
    /// Rechnet nur nach einer Änderung oder in einem anderen Geschoss.
    pub(crate) fn hausgruppe_stand(&self) -> Rc<Stand> {
        let revision = [self.revision.epoch(), self.revision.current()];
        let ebene = self.book.index();
        let mut merker = self.hausgruppe.stand.borrow_mut();
        match &*merker {
            Some(s) if s.revision == revision && s.ebene == ebene => s.clone(),
            _ => {
                let messen = |f: &Fuge| (f.clone(), fuge::messen(&self.doc, &self.book, f));
                let messungen: Vec<_> = self.book.hausgruppe.fugen.iter().map(messen).collect();
                let bild = grundbild(&self.doc, &self.book, &messungen);
                let s = Rc::new(Stand { revision, ebene, messungen, bild });
                *merker = Some(s.clone());
                s
            }
        }
    }
    /// Nachbarhäuser und Fugen im Grundriss, vor dem Haus in der Zeichnung.
    pub(crate) fn hausgruppe_zeichnen(&self, p: &Painter, o: Pos2, scale: f32) {
        if self.book.hausgruppe.is_empty() {
            return;
        }
        let s = self.hausgruppe_stand();
        let map = |a: Pt| o + vec2(a.x as f32, a.y as f32) * scale;
        let grau = Color32::from_rgb(214, 220, 226);
        let ring = |r: &[Pt; 4], fill: Color32, linie: Stroke| {
            p.add(Shape::convex_polygon(r.map(map).to_vec(), fill, linie));
        };
        for h in &s.bild.haeuser {
            h.waende.iter().for_each(|r| ring(r, grau, Stroke::NONE));
            h.oeffnungen.iter().for_each(|r| ring(r, WHITE, Stroke::new(0.8f32, SUB)));
            p.text(map(h.mitte), Align2::CENTER_CENTER, &h.name, sem(13.), SUB);
        }
        let [r, g, b] = FUGE;
        for (k, text) in &s.bild.fugen {
            ring(k, Color32::from_rgb(r, g, b), Stroke::new(0.6f32, INK));
            // Beschriftung oberhalb der Fuge, sobald sie lesbar ist.
            if scale > 18. {
                let oben = if k[0].y < k[1].y { k[0] } else { k[1] };
                p.text(map(oben) - vec2(0., 6.), Align2::CENTER_BOTTOM, text, sem(11.), INK);
            }
        }
    }
}
