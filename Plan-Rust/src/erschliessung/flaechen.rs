//! Vielecke vereinigen, schneiden und abziehen. Ergebnisse sind auf 1 µm
//! gerundet, damit gleiche Eingaben dieselbe Kontur ergeben.
use super::EPS_FLAECHE;
use crate::kern::Pt;
use crate::platte::flaeche;
use i_overlay::{
    core::{fill_rule::FillRule, overlay_rule::OverlayRule},
    float::single::SingleFloatOverlay,
};

type Ring = Vec<[f64; 2]>;
/// Zusammenhängende Teilfläche: Außenring zuerst, danach Löcher.
pub(super) type Teil = Vec<Vec<Pt>>;

/// Alle Ringe laufen gleich herum, sonst heben sich überdeckte Flächen auf.
fn ring(p: &[Pt]) -> Ring {
    crate::platte::decke::werkzeug::ausrichten(p.to_vec()).iter().map(|p| [p.x, p.y]).collect()
}
fn rechnen(a: Vec<Vec<Ring>>, b: &Vec<Ring>, regel: OverlayRule) -> Vec<Teil> {
    a.overlay_as::<i64>(b, regel, FillRule::NonZero)
        .into_iter()
        .map(|t| {
            t.into_iter()
                .map(|r| {
                    let rund = |v: f64| (v * 1e6).round() / 1e6;
                    let mut p: Vec<Pt> = r.into_iter().map(|[x, y]| Pt::new(rund(x), rund(y))).collect();
                    gerade(&mut p);
                    p
                })
                .filter(|r: &Vec<Pt>| r.len() >= 3 && flaeche(r) > 1e-9)
                .collect::<Teil>()
        })
        .filter(|t| !t.is_empty())
        .collect()
}
/// Entfernt doppelte Punkte und Punkte auf gerader Kante.
fn gerade(p: &mut Vec<Pt>) {
    let mut i = 0;
    while p.len() > 3 && i < p.len() {
        let n = p.len();
        let (a, b, c) = (p[(i + n - 1) % n], p[i], p[(i + 1) % n]);
        let (l, quer) = (a.dist(c), (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x));
        if a.dist(b) < 2e-6 || quer.abs() <= 2e-6 * l {
            p.remove(i);
            i = i.saturating_sub(1);
        } else {
            i += 1;
        }
    }
}

/// Fläche einer Teilfläche ohne ihre Löcher.
pub(super) fn inhalt(t: &Teil) -> f64 {
    let innen: f64 = t.iter().skip(1).map(|r| flaeche(r)).sum();
    t.first().map_or(0., |r| flaeche(r)) - innen
}

pub(super) fn vereinigen(p: &[Vec<Pt>]) -> Vec<Teil> {
    let Some((erste, rest)) = p.split_first() else { return Vec::new() };
    let rest: Vec<Ring> = rest.iter().map(|r| ring(r)).collect();
    rechnen(vec![vec![ring(erste)]], &rest, OverlayRule::Union)
}

/// Teil von `a` innerhalb von `in_` und außerhalb der Löcher. Schmale Reste
/// zählen nicht.
pub(super) fn abziehen(a: &[Pt], in_: Option<&[Pt]>, loecher: &[Vec<Pt>]) -> Vec<Teil> {
    let mut teile = vec![vec![a.to_vec()]];
    let als_ringe = |t: Vec<Teil>| -> Vec<Vec<Ring>> {
        t.iter().map(|t| t.iter().map(|r| r.iter().map(|p| [p.x, p.y]).collect()).collect()).collect()
    };
    if let Some(k) = in_ {
        teile = rechnen(als_ringe(teile), &vec![ring(k)], OverlayRule::Intersect);
    }
    if !loecher.is_empty() && !teile.is_empty() {
        let l: Vec<Ring> = loecher.iter().map(|l| ring(l)).collect();
        teile = rechnen(als_ringe(teile), &l, OverlayRule::Difference);
    }
    teile.retain(|t| inhalt(t) > EPS_FLAECHE);
    teile
}

/// Fläche von `a`, die außerhalb von `b` liegt.
pub(super) fn ausserhalb(a: &[Pt], b: &[Pt]) -> f64 {
    abziehen(a, None, &[b.to_vec()]).iter().map(inhalt).sum()
}

/// Dieselbe Fläche, gleich mit welchem Anfang und welcher Richtung.
pub(super) fn gleich(a: &[Pt], b: &[Pt]) -> bool {
    ausserhalb(a, b) <= EPS_FLAECHE && ausserhalb(b, a) <= EPS_FLAECHE
}
