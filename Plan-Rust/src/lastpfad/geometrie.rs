//! Ebene Geometrie für die Auflagersuche. Alle Maße in Metern. Strecken sind
//! Stationen auf einer Achse, gemessen ab deren Anfang.
use crate::kern::Pt;
use crate::platte::{flaeche, strecken};
use i_overlay::{
    core::{fill_rule::FillRule, overlay_rule::OverlayRule},
    float::single::SingleFloatOverlay,
};

pub(super) type Strecke = (f64, f64);

/// Zugabe an jeder Grundfläche, damit eine Achse genau auf dem Rand zählt.
pub(super) const RAND: f64 = 0.001;

pub(super) fn dot(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}
pub(super) fn cross(a: Pt, b: Pt) -> f64 {
    a.x * b.y - a.y * b.x
}
/// Einheitsvektor von a nach b.
pub(super) fn richtung(a: Pt, b: Pt) -> Pt {
    (b - a) * (1. / a.dist(b).max(1e-12))
}

/// Rechteck um eine Achse, ringsum um `zugabe` größer.
pub(super) fn streifen(a: Pt, b: Pt, breite: f64, zugabe: f64) -> Vec<Pt> {
    let u = richtung(a, b);
    let n = Pt::new(-u.y, u.x) * (breite * 0.5 + zugabe);
    let (a, b) = (a - u * zugabe, b + u * zugabe);
    vec![a - n, b - n, b + n, a + n]
}

/// Konvexe Hülle gegen den Uhrzeigersinn, ohne Punkte auf den Kanten.
pub(super) fn huelle(punkte: &[Pt]) -> Vec<Pt> {
    let mut p = punkte.to_vec();
    p.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    p.dedup_by(|a, b| a.dist(*b) < 1e-9);
    if p.len() < 3 {
        return p;
    }
    fn halb(punkte: impl Iterator<Item = Pt>) -> Vec<Pt> {
        let mut h: Vec<Pt> = Vec::new();
        for q in punkte {
            while h.len() >= 2 {
                let (u, v) = (h[h.len() - 2], h[h.len() - 1]);
                if cross(v - u, q - u) > 1e-12 {
                    break;
                }
                h.pop();
            }
            h.push(q);
        }
        h.pop();
        h
    }
    let mut h = halb(p.iter().copied());
    h.extend(halb(p.iter().rev().copied()));
    h
}

/// Konvexe Hülle, von der Mitte aus um `RAND` größer. Bei Stahlprofilen zählt
/// damit der Umriss über die Flansche, nicht nur der Steg.
pub(super) fn standflaeche(kontur: &[Pt]) -> Vec<Pt> {
    let h = huelle(kontur);
    if h.is_empty() {
        return h;
    }
    let m = h.iter().fold(Pt::default(), |s, p| s + *p) * (1. / h.len() as f64);
    h.iter().map(|p| *p + richtung(m, *p) * RAND).collect()
}

pub(super) fn abstand_strecke(p: Pt, a: Pt, b: Pt) -> f64 {
    let v = b - a;
    let l = dot(v, v);
    let t = if l < 1e-18 {
        0.
    } else {
        (dot(p - a, v) / l).clamp(0., 1.)
    };
    p.dist(a + v * t)
}

fn abstand_rand(ring: &[Pt], p: Pt) -> f64 {
    (0..ring.len())
        .map(|i| abstand_strecke(p, ring[i], ring[(i + 1) % ring.len()]))
        .fold(f64::INFINITY, f64::min)
}

/// Abstand eines Punkts zur Fläche. Innen 0.
pub(super) fn abstand(ring: &[Pt], p: Pt) -> f64 {
    if ring.len() >= 3 && crate::teilgeschoss::innen(ring, p) {
        0.
    } else {
        abstand_rand(ring, p)
    }
}

/// Lage eines Punkts zur konvexen Hülle: innen der kleinste Randabstand,
/// außen der negative Abstand.
pub(super) fn tiefe_in(huelle: &[Pt], p: Pt) -> f64 {
    let rand = abstand_rand(huelle, p);
    if huelle.len() >= 3 && crate::teilgeschoss::innen(huelle, p) {
        rand
    } else {
        -rand
    }
}

/// Gemeinsame Flächen zweier einfacher Umrisse, je Teil der Außenring.
pub(super) fn schnitt(a: &[Pt], b: &[Pt]) -> Vec<Vec<Pt>> {
    if a.len() < 3 || b.len() < 3 || !rahmen_treffen(rahmen(a), rahmen(b)) {
        return Vec::new();
    }
    let ring = |p: &[Pt]| p.iter().map(|p| [p.x, p.y]).collect::<Vec<[f64; 2]>>();
    let formen = vec![vec![ring(a)]].overlay_as::<i64>(
        &vec![ring(b)],
        OverlayRule::Intersect,
        FillRule::NonZero,
    );
    formen
        .iter()
        .filter_map(|form| {
            let r: Vec<Pt> = form.first()?.iter().map(|[x, y]| Pt::new(*x, *y)).collect();
            (r.len() >= 3 && flaeche(&r) > 1e-7).then_some(r)
        })
        .collect()
}

pub(super) type Rahmen = (f64, f64, f64, f64);
pub(super) fn rahmen(p: &[Pt]) -> Rahmen {
    p.iter()
        .fold((f64::MAX, f64::MAX, f64::MIN, f64::MIN), |r, q| {
            (r.0.min(q.x), r.1.min(q.y), r.2.max(q.x), r.3.max(q.y))
        })
}
pub(super) fn rahmen_treffen(a: Rahmen, b: Rahmen) -> bool {
    a.0 <= b.2 && b.0 <= a.2 && a.1 <= b.3 && b.1 <= a.3
}

/// Strecken einer Fläche mit Löchern auf der Linie a → b. Der erste Ring ist
/// der Außenrand.
pub(super) fn strecken_mit_loechern(teil: &[Vec<Pt>], a: Pt, b: Pt) -> Vec<Strecke> {
    let Some((aussen, loecher)) = teil.split_first() else {
        return Vec::new();
    };
    let mut s = strecken(aussen, a, b);
    for l in loecher {
        s = ohne(&s, &strecken(l, a, b));
    }
    s
}

/// Sortiert und verschmilzt Strecken, zwischen denen höchstens `luecke` liegt.
pub(super) fn vereint(mut s: Vec<Strecke>, luecke: f64) -> Vec<Strecke> {
    s.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let mut out: Vec<Strecke> = Vec::new();
    for (von, bis) in s {
        match out.last_mut() {
            Some(l) if von <= l.1 + luecke => l.1 = l.1.max(bis),
            _ => out.push((von, bis)),
        }
    }
    out
}

/// Teile von `s`, die in keiner Strecke von `ab` liegen.
pub(super) fn ohne(s: &[Strecke], ab: &[Strecke]) -> Vec<Strecke> {
    let mut rest = s.to_vec();
    for &(von, bis) in ab {
        rest = rest
            .into_iter()
            .flat_map(|(x, y)| [(x, y.min(von)), (x.max(bis), y)])
            .filter(|(x, y)| y - x > 1e-9)
            .collect();
    }
    rest
}

/// Abschnitte einer Achse der Länge `laenge` ohne Auflager. Stücke bis
/// `luecke` entfallen.
pub(super) fn offene(laenge: f64, auflager: &[Strecke], luecke: f64) -> Vec<Strecke> {
    ohne(&[(0., laenge)], &vereint(auflager.to_vec(), luecke))
        .into_iter()
        .filter(|(x, y)| y - x > luecke)
        .collect()
}

pub(super) fn summe(s: &[Strecke]) -> f64 {
    s.iter().map(|(x, y)| y - x).sum()
}

/// Reicht die Auflagerung eines Stabs? Verlangt zwei getrennte Auflager oder
/// eines über mindestens die halbe Länge, und die Stabmitte liegt dazwischen.
pub(super) fn stab_getragen(laenge: f64, auflager: &[Strecke], luecke: f64) -> bool {
    let v = vereint(auflager.to_vec(), luecke);
    let (Some(erstes), Some(letztes)) = (v.first(), v.last()) else {
        return false;
    };
    let mitte = laenge * 0.5;
    (v.len() >= 2 || erstes.1 - erstes.0 >= mitte - luecke)
        && erstes.0 <= mitte
        && letztes.1 >= mitte
}

/// Flächenschwerpunkt und Fläche aus Dreiecken.
pub(super) fn schwerpunkt(dreiecke: &[[Pt; 3]]) -> (Pt, f64) {
    let mut s = Pt::default();
    let mut f = 0.;
    for t in dreiecke {
        let a = flaeche(t);
        s = s + (t[0] + t[1] + t[2]) * (a / 3.);
        f += a;
    }
    if f > 0. {
        (s * (1. / f), f)
    } else {
        (s, 0.)
    }
}
