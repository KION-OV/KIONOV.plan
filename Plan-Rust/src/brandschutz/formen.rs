//! Flächen mit Löchern für die Grenzableitung. Ergebnisse unter 1 cm² sind
//! numerische Splitter an gemeinsamen Achsen und zählen nicht.
use crate::kern::Pt;
use i_overlay::{
    core::{fill_rule::FillRule, overlay_rule::OverlayRule},
    float::single::SingleFloatOverlay,
};

pub(crate) type Ring = Vec<[f64; 2]>;
/// Teilflächen, je zuerst der äußere Ring und danach die Löcher.
pub(crate) type Formen = Vec<Vec<Ring>>;

/// Kleinste zählende Teilfläche in m².
const SPLITTER: f64 = 1e-4;

pub(super) fn punkte(r: &Ring) -> Vec<Pt> {
    r.iter().map(|p| Pt::new(p[0], p[1])).collect()
}
fn teilflaeche(form: &[Ring]) -> f64 {
    form.iter()
        .enumerate()
        .map(|(i, r)| {
            let f = crate::platte::flaeche(&punkte(r));
            if i == 0 {
                f
            } else {
                -f
            }
        })
        .sum::<f64>()
        .max(0.)
}

/// Fläche eines einfachen Polygons.
pub(super) fn aus(kontur: &[Pt]) -> Formen {
    if kontur.len() < 3 || crate::platte::flaeche(kontur) <= SPLITTER {
        return Vec::new();
    }
    let k = crate::platte::decke::werkzeug::ausrichten(kontur.to_vec());
    vec![vec![k.iter().map(|p| [p.x, p.y]).collect()]]
}
pub(super) fn rechteck((lo, hi): (Pt, Pt)) -> Formen {
    aus(&[lo, Pt::new(hi.x, lo.y), hi, Pt::new(lo.x, hi.y)])
}
fn rechne(a: &Formen, b: &Formen, regel: OverlayRule) -> Formen {
    let roh: Formen = a.overlay_as::<i64>(b, regel, FillRule::NonZero);
    roh.into_iter()
        .filter(|f| teilflaeche(f) > SPLITTER)
        .collect()
}
pub(super) fn schnitt(a: &Formen, b: &Formen) -> Formen {
    if a.is_empty() || b.is_empty() {
        return Vec::new();
    }
    rechne(a, b, OverlayRule::Intersect)
}
pub(super) fn ohne(a: &Formen, b: &Formen) -> Formen {
    if a.is_empty() || b.is_empty() {
        return a.clone();
    }
    rechne(a, b, OverlayRule::Difference)
}
pub(super) fn vereint(a: &Formen, b: &Formen) -> Formen {
    if a.is_empty() {
        return b.clone();
    }
    if b.is_empty() {
        return a.clone();
    }
    rechne(a, b, OverlayRule::Union)
}
pub(crate) fn flaeche(f: &Formen) -> f64 {
    f.iter().map(|x| teilflaeche(x)).sum()
}

/// Gerade-ungerade Regel über alle Ringe, Löcher zählen als außen.
pub(super) fn enthaelt(f: &Formen, p: Pt) -> bool {
    f.iter()
        .flatten()
        .filter(|r| crate::teilgeschoss::innen(&punkte(r), p))
        .count()
        % 2
        == 1
}

/// Strecken der Linie a → b innerhalb der Flächen, gemessen ab a.
pub(super) fn strecken(f: &Formen, a: Pt, b: Pt) -> Vec<(f64, f64)> {
    let laenge = a.dist(b);
    if !laenge.is_finite() || laenge < 1e-9 {
        return Vec::new();
    }
    let u = (b - a) * (1. / laenge);
    let lokal = |p: [f64; 2]| {
        let d = Pt::new(p[0], p[1]) - a;
        (d.x * u.x + d.y * u.y, u.x * d.y - u.y * d.x)
    };
    let mut treffer: Vec<f64> = Vec::new();
    for r in f.iter().flatten() {
        for (i, p) in r.iter().enumerate() {
            let (p, q) = (lokal(*p), lokal(r[(i + 1) % r.len()]));
            if (p.1 > 0.) != (q.1 > 0.) {
                treffer.push(p.0 + (q.0 - p.0) * (p.1 / (p.1 - q.1)));
            }
        }
    }
    treffer.sort_by(f64::total_cmp);
    let mut out: Vec<(f64, f64)> = Vec::new();
    for t in treffer.chunks_exact(2) {
        let (von, bis) = (t[0].max(0.), t[1].min(laenge));
        if bis - von < 1e-6 {
            continue;
        }
        match out.last_mut() {
            Some(l) if von <= l.1 + 1e-6 => l.1 = l.1.max(bis),
            _ => out.push((von, bis)),
        }
    }
    out
}

/// Punkt in der Teilfläche, für Marken. Nimmt den Schwerpunkt des äußeren
/// Rings und weicht bei Winkeln oder Löchern auf die längste waagrechte
/// Strecke aus.
pub(super) fn innenpunkt(form: &[Ring]) -> Pt {
    let Some(aussen) = form.first().filter(|r| r.len() >= 3) else {
        return Pt::new(0., 0.);
    };
    let k = punkte(aussen);
    let o = k[0];
    let (mut doppelt, mut sx, mut sy) = (0_f64, 0_f64, 0_f64);
    for (i, p) in k.iter().enumerate() {
        let (p, q) = (*p - o, k[(i + 1) % k.len()] - o);
        let c = p.x * q.y - p.y * q.x;
        doppelt += c;
        sx += (p.x + q.x) * c;
        sy += (p.y + q.y) * c;
    }
    let eine: Formen = vec![form.to_vec()];
    if doppelt.abs() > 1e-12 {
        let m = o + Pt::new(sx, sy) * (1. / (3. * doppelt));
        if enthaelt(&eine, m) {
            return m;
        }
    }
    let (mut lo, mut hi) = (o, o);
    for p in &k {
        lo = Pt::new(lo.x.min(p.x), lo.y.min(p.y));
        hi = Pt::new(hi.x.max(p.x), hi.y.max(p.y));
    }
    let mut best = (0_f64, o);
    for i in 0..16 {
        let y = lo.y + (hi.y - lo.y) * (i as f64 + 0.5) / 16.;
        for (von, bis) in strecken(&eine, Pt::new(lo.x - 1., y), Pt::new(hi.x + 1., y)) {
            if bis - von > best.0 {
                best = (bis - von, Pt::new(lo.x - 1. + (von + bis) * 0.5, y));
            }
        }
    }
    best.1
}
