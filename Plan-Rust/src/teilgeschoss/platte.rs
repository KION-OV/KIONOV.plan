//! BIM-11 · Geschossplatte unter Luftraum und Rücksprung. Die ältere
//! Geschossplatte kennt von sich aus nur das Rechteck der Treppe. Hier
//! entsteht ihre Fläche ohne alle Bereiche, die das Geschoss öffnen, für
//! 3D-Bild, Schnitt und Mengen.
use crate::detail::Book;
use crate::kern::Pt;
use crate::platte::{flaeche, EPS};
use i_overlay::{
    core::{fill_rule::FillRule, overlay_rule::OverlayRule},
    float::single::SingleFloatOverlay,
};

type Ring = Vec<[f64; 2]>;
/// Eine zusammenhängende Teilfläche: Außenring zuerst, danach ihre Löcher.
pub(crate) type Teil = Vec<Vec<Pt>>;

fn signed(t: &[Pt; 3]) -> f64 {
    (t[1].x - t[0].x) * (t[2].y - t[0].y) - (t[2].x - t[0].x) * (t[1].y - t[0].y)
}

fn ring(p: &[Pt]) -> Ring {
    p.iter().map(|p| [p.x, p.y]).collect()
}

/// Konturen der Lufträume und Rücksprünge, die die Platte von `ebene` öffnen,
/// dazu die Ausschnitte für Schachtgruben (BIM-16), Schornsteine (BIM-37) und
/// Durchbrüche (KOD-06).
/// Die Zahl der Geschosse steht für die Dachplatte.
pub(crate) fn loecher(book: &Book, ebene: usize) -> Vec<Vec<Pt>> {
    book.teilebenen
        .bereiche
        .values()
        .filter(|b| b.offen_auf(ebene))
        .map(|b| b.kontur.clone())
        .chain(crate::erschliessung::grube::loecher(book, ebene))
        .chain(crate::schornstein::oeffnungen(book, ebene)) // BIM-37
        .chain(crate::durchbruch::deckenloecher(book, ebene)) // KOD-06
        .collect()
}

/// Platte ohne Treppenlöcher und ohne die Konturen in `loecher`.
pub(crate) fn ringe(umriss: &[Pt], treppen: &[(Pt, Pt)], loecher: &[Vec<Pt>]) -> Vec<Teil> {
    let mut ab: Vec<Ring> = loecher.iter().map(|l| ring(l)).collect();
    for &(lo, hi) in treppen.iter().filter(|(lo, hi)| crate::platte::loch_ok(umriss, *lo, *hi).is_ok()) {
        ab.push(vec![[lo.x, lo.y], [hi.x, lo.y], [hi.x, hi.y], [lo.x, hi.y]]);
    }
    let basis: Vec<Vec<Ring>> = vec![vec![ring(umriss)]];
    let teile = if ab.is_empty() {
        basis
    } else {
        basis.overlay_as::<i64>(&ab, OverlayRule::Difference, FillRule::NonZero)
    };
    teile
        .into_iter()
        .map(|t| t.into_iter().map(|r| r.into_iter().map(|[x, y]| Pt::new(x, y)).collect()).collect())
        .collect()
}

/// Dreiecke der Teilflächen, alle gegen den Uhrzeigersinn.
pub(crate) fn dreiecke(teile: &[Teil]) -> Vec<[Pt; 3]> {
    let mut out = Vec::new();
    for teil in teile {
        let mut punkte: Vec<Pt> = Vec::new();
        let mut innen = Vec::new();
        for (i, r) in teil.iter().enumerate() {
            if i > 0 {
                innen.push(punkte.len());
            }
            punkte.extend(r.iter().copied());
        }
        let Some(&o) = punkte.first() else { continue };
        let xy: Vec<f64> = punkte.iter().flat_map(|p| [p.x - o.x, p.y - o.y]).collect();
        let Ok(ix) = earcutr::earcut(&xy, &innen, 2) else { continue };
        for t in ix.chunks_exact(3) {
            let mut tri = [punkte[t[0]], punkte[t[1]], punkte[t[2]]];
            if signed(&tri) < 0. {
                tri.swap(1, 2);
            }
            if flaeche(&tri) > EPS * EPS {
                out.push(tri);
            }
        }
    }
    out
}

/// Ein Dreieck ohne die Flächen in `loecher`.
pub(crate) fn schneiden(tri: [Pt; 3], loecher: &[Vec<Pt>]) -> Vec<[Pt; 3]> {
    let rahmen = |p: &[Pt]| {
        p.iter().fold((f64::MAX, f64::MAX, f64::MIN, f64::MIN), |r, q| {
            (r.0.min(q.x), r.1.min(q.y), r.2.max(q.x), r.3.max(q.y))
        })
    };
    let t = rahmen(&tri);
    let nah: Vec<Vec<Pt>> = loecher
        .iter()
        .filter(|l| {
            let r = rahmen(l);
            r.0 < t.2 && t.0 < r.2 && r.1 < t.3 && t.1 < r.3
        })
        .cloned()
        .collect();
    if nah.is_empty() {
        return vec![tri];
    }
    dreiecke(&ringe(&tri, &[], &nah))
}

/// Fläche, die Lufträume und Rücksprünge aus der Platte von `ebene` nehmen.
pub(crate) fn abzug(book: &Book, ebene: usize, umriss: &[Pt]) -> f64 {
    let l = loecher(book, ebene);
    if l.is_empty() {
        return 0.;
    }
    let rest: f64 = dreiecke(&ringe(umriss, &[], &l)).iter().map(|t| flaeche(t)).sum();
    (flaeche(umriss) - rest).max(0.)
}

/// Geschnittene Strecken der Platte ohne die Strecken über Lufträumen.
pub(crate) fn strecken(book: &Book, ebene: usize, spans: Vec<(f64, f64)>, a: Pt, b: Pt) -> Vec<(f64, f64)> {
    ohne(&loecher(book, ebene), spans, a, b)
}
/// Strecken entlang a → b ohne die Abschnitte in den Umrissen `loecher`.
pub(crate) fn ohne(loecher: &[Vec<Pt>], mut spans: Vec<(f64, f64)>, a: Pt, b: Pt) -> Vec<(f64, f64)> {
    for l in loecher {
        for (von, bis) in crate::platte::strecken(l, a, b) {
            let mut neu = Vec::with_capacity(spans.len() + 1);
            for (x0, x1) in spans {
                if x1.min(von) - x0 > EPS {
                    neu.push((x0, x1.min(von)));
                }
                if x1 - x0.max(bis) > EPS {
                    neu.push((x0.max(bis), x1));
                }
            }
            spans = neu;
        }
    }
    spans
}
