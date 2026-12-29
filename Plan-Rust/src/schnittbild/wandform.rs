//! BIM-46 · Gebogene und geneigte Wände im Schnitt.
//!
//! Der Schnitt verschneidet die Schichtkörper aus `schichtung` mit der lotrechten
//! Schnittebene. 3D, Schnitt und IFC zeigen damit denselben Körper. Gerade Wände
//! und Wände, die nur unter einem Dach enden, laufen weiter über `parts`.
use super::zellen::Zelle;
use super::*;
use crate::baukoerper::wandform::{
    schichtung::{fuellung, schneiden, trapeze, Fuellung, Schichtung, Strecke, Trapez},
    Point, Wall, TOL,
};
use crate::schichten::Lage;
use crate::schnitt::Teil;
use std::collections::BTreeMap;

/// Wandkörper eines Geschosses, die nicht der geraden Schichtgeometrie folgen.
#[derive(Default)]
pub(super) struct Formen(BTreeMap<u32, Wall>);

impl Formen {
    pub fn neu(book: &Book, items: &Elements) -> Self {
        let mut r = Self::default();
        for (id, p) in &book.volumes.forms.0 {
            let Some(w) = items.get(id).filter(|w| w.kind == Kind::Wall) else { continue };
            if !(p.verformt(w.thick) || p.end_height.is_some()) || book.glaswaende.zu(*id).is_some() {
                continue;
            }
            let holes: Vec<_> = items.children(*id).collect();
            if let Ok(f) = p.am_dach(book, w, &holes) {
                r.0.insert(*id, f);
            }
        }
        r
    }
    pub fn get(&self, id: u32) -> Option<&Wall> {
        self.0.get(&id)
    }
    pub fn alle(&self) -> impl Iterator<Item = &Wall> {
        self.0.values()
    }
    /// Schnittprofil mit den wirklichen Wegen durch diese Wände. Angrenzende
    /// Räume enden an derselben Kante. `None`, wenn alles gerade ist.
    pub fn profil(&self, p: &Profil) -> Option<Profil> {
        if self.0.is_empty() || p.len <= 0.0001 {
            return None;
        }
        let spanne = |teile: &[Teil], id: u32| {
            teile.iter().filter(|t| t.wall == id).fold(None, |s: Option<[f64; 2]>, t| {
                Some(s.map_or([t.x0, t.x1], |[a, b]| [a.min(t.x0), b.max(t.x1)]))
            })
        };
        let mut neu = p.clone();
        for (&id, form) in &self.0 {
            let alt = spanne(&neu.parts, id);
            neu.parts.retain(|t| t.wall != id);
            neu.parts.extend(form.fussteile(p.a, p.b).into_iter().map(|t| Teil {
                wall: id,
                opening: t.opening,
                x0: t.x[0],
                x1: t.x[1],
                outside_left: t.aussen_links,
            }));
            let (Some(alt), Some(jetzt)) = (alt, spanne(&neu.parts, id)) else { continue };
            for r in &mut neu.rooms {
                if (r.x0 - alt[1]).abs() < 0.002 {
                    r.x0 = jetzt[1];
                }
                if (r.x1 - alt[0]).abs() < 0.002 {
                    r.x1 = jetzt[0];
                }
            }
        }
        neu.rooms.retain(|r| r.x1 - r.x0 > 1e-6);
        neu.parts.sort_by(|u, v| {
            u.x0.total_cmp(&v.x0).then_with(|| u.x1.total_cmp(&v.x1)).then_with(|| u.wall.cmp(&v.wall))
        });
        Some(neu)
    }
    /// Oberkante der Wand in der Mitte eines geschnittenen Abschnitts.
    pub fn oberkante(&self, p: &Profil, t: &Teil) -> Option<f64> {
        let form = self.get(t.wall)?;
        let m = p.a + (p.b - p.a) * (0.5 * (t.x0 + t.x1) / p.len);
        Some(form.top(form.station_bei(m), 0.5))
    }
}

/// Trapeze zwischen Anfang und Ende der Schnittlinie.
fn im_schnitt(strecken: &[Strecke], len: f64) -> Vec<Trapez> {
    trapeze(strecken, 0)
        .into_iter()
        .filter_map(|q| {
            let [a, b] = q.t;
            let t = [a.max(0.), b.min(len)];
            let an = |y: [f64; 2]| t.map(|x| y[0] + (y[1] - y[0]) * (x - a) / (b - a));
            (t[1] - t[0] > 1e-7).then(|| Trapez { t, von: an(q.von), bis: an(q.bis) })
        })
        .collect()
}
/// Strecke zwischen Anfang und Ende der Schnittlinie.
fn gekappt([p, q]: Strecke, len: f64) -> Option<Strecke> {
    let d = q[0] - p[0];
    if d.abs() < 1e-12 {
        return (p[0] >= 0. && p[0] <= len).then_some([p, q]);
    }
    let (a, b) = (-p[0] / d, (len - p[0]) / d);
    let (t0, t1) = (a.min(b).max(0.), a.max(b).min(1.));
    let an = |t: f64| [p[0] + d * t, p[1] + (q[1] - p[1]) * t];
    (t1 > t0).then(|| [an(t0), an(t1)])
}
fn blatt(v: &Page, [x, z]: [f64; 2]) -> [f32; 2] {
    [v.x(x), v.y(z)]
}
fn viereck(v: &Page, q: &Trapez) -> [[f32; 2]; 4] {
    [
        blatt(v, [q.t[0], q.bis[0]]),
        blatt(v, [q.t[1], q.bis[1]]),
        blatt(v, [q.t[1], q.von[1]]),
        blatt(v, [q.t[0], q.von[0]]),
    ]
}

/// Dämmsignatur einer geneigten Schicht: Zickzack zwischen ihren beiden Seiten.
/// Die Knoten liegen wie bei der lotrechten Wand auf festen Blatthöhen.
fn daemmsignatur(b: &mut Bild, v: &Page, strecken: &[Strecke], len: f64) {
    let rand = [v.x(0.), v.x(len)];
    for q in trapeze(strecken, 1) {
        let (y0, y1) = (v.y(q.t[1]), v.y(q.t[0]));
        let seite = |x: [f64; 2], y: f32| {
            let f = if y1 - y0 < 1e-6 { 0. } else { (y1 - y) / (y1 - y0) };
            v.x(x[0]) + (v.x(x[1]) - v.x(x[0])) * f
        };
        let d = 0.5 * (seite(q.bis, y0) - seite(q.von, y0) + seite(q.bis, y1) - seite(q.von, y1));
        if d < 0.3 || y1 - y0 < 0.05 {
            continue;
        }
        let s = (d * 0.5).clamp(0.3, 9.);
        let inset = (d * 0.06).min(0.7);
        let mut j = (y0 / s).floor() as i64;
        while (j as f32) * s < y1 {
            let knoten = |j: i64| {
                let y = j as f32 * s;
                [if j.rem_euclid(2) == 0 { seite(q.von, y) + inset } else { seite(q.bis, y) - inset }, y]
            };
            let (a, e) = (knoten(j), knoten(j + 1));
            let an = |y: f32| [a[0] + (e[0] - a[0]) * (y - a[1]) / s, y];
            let (von, bis) = (a[1].max(y0), e[1].min(y1));
            j += 1;
            if bis <= von {
                continue;
            }
            let (p, q) = (an(von), an(bis));
            if p[0].min(q[0]) >= rand[0] && p[0].max(q[0]) <= rand[1] {
                b.line(p, q, 0.55, 0xa37c36);
            }
        }
    }
}

/// Zeichnet alle Wände mit eigener Gestalt, die die Schnittebene trifft.
#[allow(clippy::too_many_arguments)]
pub(super) fn zeichnen(
    b: &mut Bild,
    z: &mut Zellen,
    doc: &Doc,
    v: &Page,
    p: &Profil,
    items: &Elements,
    book: &Book,
    formen: &Formen,
    selected: Option<u32>,
) {
    let schnitt = |t: &[[Point; 3]]| schneiden(t, p.a, p.b);
    for (id, form) in &formen.0 {
        let Some(w) = items.get(id) else { continue };
        let holes: Vec<_> = items.children(*id).collect();
        let Some(wand) = crate::schichten::einzelwand(doc, book, w, &holes) else { continue };
        let spec = book.walls.get(id).cloned().unwrap_or_else(|| Spec::for_wall(w.thick as f32 * 1000.));
        let aktiv = z.gewaehlt == Some(*id);
        let geneigt = form.profile.lean != 0.;
        let mut stuerze = Vec::new();
        for k in Schichtung::neu(form, w, &wand.teile).alle(&wand.teile, TOL) {
            let art = match k.lage {
                Lage::Aussen | Lage::Innen => Art::Putz,
                Lage::Daemmung => Art::daemmung(&spec),
                Lage::Kern | Lage::Massiv | Lage::Sturz => Art::kern(&spec),
                _ => continue,
            };
            let strecken = schnitt(&k.dreiecke());
            let flaechen = im_schnitt(&strecken, p.len);
            for q in &flaechen {
                let [lo, ro, ru, lu] = viereck(v, q);
                if geneigt && art == Art::Daemmung {
                    if ro[0] - lo[0] < 0.01 {
                        continue;
                    }
                    b.poly(&[lo, ro, ru, lu], if aktiv { 0xc6f1f3 } else { WOOL }, NONE, 0.);
                    z.liste.push(Zelle {
                        l: lo[0],
                        r: ro[0],
                        t: lo[1],
                        u: lu[1],
                        art,
                        wand: Some(*id),
                        st: ro[1] - lo[1],
                        su: ru[1] - lu[1],
                    });
                } else {
                    z.schraeg(b, lo[0], ro[0], [lo[1], ro[1]], [lu[1], ru[1]], art, Some(*id));
                }
            }
            if geneigt && art == Art::Daemmung {
                daemmsignatur(b, v, &strecken, p.len);
            }
            if k.lage == Lage::Sturz {
                stuerze.extend(flaechen);
            }
        }
        for q in stuerze {
            b.poly(&viereck(v, &q), 0xc68945, if selected == Some(*id) { BLUE } else { INK }, 0.8);
        }
        for o in holes {
            einbau(b, v, p, form, w, o, wand.rahmen.get(&o.id), selected == Some(o.id));
        }
    }
}

fn einbau(
    b: &mut Bild,
    v: &Page,
    p: &Profil,
    form: &Wall,
    w: &Item,
    o: &Item,
    rahmen: Option<&crate::schichten::Rahmen>,
    gewaehlt: bool,
) {
    for (art, q) in fuellung(form, w, o, rahmen) {
        let strecken = schneiden(&q.dreiecke(), p.a, p.b);
        let (farbe, linie) = match art {
            Fuellung::Rahmen if gewaehlt => (0x71d9e3, BLUE),
            Fuellung::Rahmen => (0xdfe5e8, INK),
            Fuellung::Glas => (0xc0eaf0, BLUE),
            Fuellung::Blatt => (0xe3c8a9, if gewaehlt { BLUE } else { INK }),
        };
        for t in im_schnitt(&strecken, p.len) {
            b.poly(&viereck(v, &t), farbe, NONE, 0.);
        }
        for [a, e] in strecken.into_iter().filter_map(|s| gekappt(s, p.len)) {
            b.line(blatt(v, a), blatt(v, e), 0.7, linie);
        }
    }
    if gewaehlt {
        if let Ok(leer) = form.void_mesh(o.id, TOL) {
            let d: Vec<_> = leer.faces.iter().map(|t| t.points).collect();
            for [a, e] in schneiden(&d, p.a, p.b).into_iter().filter_map(|s| gekappt(s, p.len)) {
                b.line(blatt(v, a), blatt(v, e), 1.55, BLUE);
            }
        }
    }
}

/// Trefferflächen im Schnitt: Nummer, Weg und Höhe. Eine geneigte Wand liegt in
/// Stufen von höchstens 25 cm vor.
pub(super) fn ziele(form: &Wall, p: &Profil) -> Vec<(u32, [f64; 2], [f64; 2])> {
    let mut out = Vec::new();
    let mut add = |id: u32, netz: Result<crate::baukoerper::wandform::Geometry, String>| {
        let Ok(netz) = netz else { return };
        let d: Vec<_> = netz.faces.iter().map(|t| t.points).collect();
        for q in trapeze(&schneiden(&d, p.a, p.b), 1) {
            let hoehe = q.t[1] - q.t[0];
            let schief = (q.von[1] - q.von[0]).abs().max((q.bis[1] - q.bis[0]).abs()) > 1e-6;
            let n = if schief { (hoehe / 0.25).ceil().clamp(1., 400.) as usize } else { 1 };
            for i in 0..n {
                let m = (i as f64 + 0.5) / n as f64;
                let x = [q.von, q.bis].map(|s| (s[0] + (s[1] - s[0]) * m).clamp(0., p.len));
                let h = |j: usize| q.t[0] + hoehe * j as f64 / n as f64;
                if x[1] > x[0] {
                    out.push((id, x, [h(i), h(i + 1)]));
                }
            }
        }
    };
    add(form.id, form.mesh(0.001));
    for h in &form.holes {
        add(h.id, form.void_mesh(h.id, 0.001));
    }
    out
}

/// Lotrechte Flächen der Wand am Wandfuß mit ihrer Oberkante an beiden Enden,
/// für die Ansicht hinter der Schnittebene.
pub(super) fn flaechen(form: &Wall) -> Vec<(Pt, Pt, [f64; 2])> {
    let l = form.length();
    let n = form.count(l, 0.001);
    let s = |i: usize| l * i as f64 / n as f64;
    let ecke = |s: f64, q: f64| form.at(s, q, 0.).0;
    let mut out = Vec::with_capacity(2 * n + 2);
    for i in 0..n {
        for q in [0., 1.] {
            out.push((ecke(s(i), q), ecke(s(i + 1), q), [form.top(s(i), q), form.top(s(i + 1), q)]));
        }
    }
    for s in [0., l] {
        out.push((ecke(s, 0.), ecke(s, 1.), [form.top(s, 0.), form.top(s, 1.)]));
    }
    out
}

/// Sichtbarer Abschnitt einer solchen Wand hinter der Schnittebene. `oben` ist
/// die Oberkante je Blattspalte ab `l`. Rückgabe: belegte Strecken der Öffnungen.
pub(super) fn hinten(
    b: &mut Bild,
    v: &Page,
    form: &Wall,
    items: &Elements,
    weg: impl Fn(Pt) -> f64,
    tiefe: impl Fn(Pt) -> f64,
    l: f32,
    oben: &[f64],
    fill: u32,
) -> Vec<(f32, f32)> {
    let r = l + oben.len() as f32;
    let hoehe = |i: usize| v.y(oben[i]).max(v.top.min(v.y(form.heights[0].max(form.heights[1]))));
    let ende = oben.len() - 1;
    let eben = oben.iter().all(|h| (h - oben[0]).abs() < 1e-6);
    let schritte: Vec<usize> = if eben { vec![0, ende] } else { (0..ende).step_by(6).chain([ende]).collect() };
    let x = |i: usize| if i == ende { r } else { l + i as f32 };
    for w in schritte.windows(2) {
        let (a, c) = (w[0], w[1]);
        b.poly(&[[x(a), hoehe(a)], [x(c), hoehe(c)], [x(c), v.ff], [x(a), v.ff]], fill, NONE, 0.);
        b.line([x(a), hoehe(a)], [x(c), hoehe(c)], 0.65, 0xb7c6cb);
    }
    b.line([l, hoehe(0)], [l, v.ff], 0.65, 0xb7c6cb);
    b.line([r, hoehe(ende)], [r, v.ff], 0.65, 0xb7c6cb);
    b.line([l, v.ff], [r, v.ff], 0.65, 0xb7c6cb);
    let mut mask = Vec::new();
    for h in &form.holes {
        let Some(o) = items.get(&h.id) else { continue };
        // Nur die dem Betrachter zugewandte Seite zeigt die Öffnung.
        let mitte = 0.5 * (h.left[1] + h.right[1]);
        let t = |q: f64| tiefe(form.at(mitte, q, 0.).0);
        let q = if t(0.) < t(1.) { 0. } else { 1. };
        let [a, c] = h.interval(q).map(|s| v.x(weg(form.at(s, q, 0.).0)));
        let (x0, x1) = (a.min(c).max(l), a.max(c).min(r));
        let (y0, y1) = (v.y(h.top), v.y(h.sill));
        if x1 - x0 < 1. || y1 - y0 < 2. {
            continue;
        }
        mask.push((x0, x1));
        let door = o.kind == Kind::Door;
        b.rect(x0, y0, x1 - x0, y1 - y0, if door { 0xe8e5de } else { 0xddeff4 }, 0x788f98, 1.);
        if x1 - x0 > 7. && y1 - y0 > 8. {
            let t = (v.k * 0.065).clamp(0.8, 3.);
            b.rect(x0 + t, y0 + t, x1 - x0 - 2. * t, y1 - y0 - 2. * t, if door { 0xf5f4f0 } else { 0xedf8fc }, 0x98aab1, 0.85);
        }
    }
    mask
}

#[cfg(test)]
mod tests;
