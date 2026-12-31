//! Tiefe vor einem Fenster im Grundriss. Senkrecht durch die
//! Fenstermitte schneiden wir die tatsächliche Innenkontur. Bei
//! einer L-Form zählt nur das zum Fenster gehörende Intervall.
use super::*;

fn lichte_tiefe(r: &crate::raeume::Raum, w: &crate::kern::Item) -> Option<f64> {
    if !r.innen || r.punkte.len() < 3 || w.a.dist(w.b) < 1e-6 {
        return None;
    }
    let m = (w.a + w.b) * 0.5;
    let u = (w.b - w.a) * (1. / w.a.dist(w.b));
    let lokal = |p: Pt| {
        let z = p - m;
        (u.x * z.x + u.y * z.y, u.x * z.y - u.y * z.x)
    };
    let mut schnitt = Vec::new();
    for (&a, &b) in r.punkte.iter().zip(r.punkte.iter().cycle().skip(1)) {
        let ((x, y), (s, t)) = (lokal(a), lokal(b));
        // Exakt längs der Innenkante gibt es zwei mögliche Tiefen.
        if x.abs().max(s.abs()) < 1e-7 {
            return None;
        }
        if (x > 0.) != (s > 0.) {
            schnitt.push(y + (t - y) * x / (x - s));
        }
    }
    schnitt.sort_by(f64::total_cmp);
    if schnitt.len() % 2 != 0 {
        return None;
    }
    let mut treffend = schnitt.chunks_exact(2).filter_map(|paar| {
        let (a, b) = (paar[0], paar[1]);
        let nah = a.abs().min(b.abs());
        (a * b > 0. && (nah - 0.5 * w.thick).abs() < 0.003 && b - a > 0.001).then_some(b - a)
    });
    let tiefe = treffend.next()?;
    treffend.next().is_none().then_some(tiefe)
}

impl Sketch {
    // Richtwert für die Reihung der Entwürfe. Kein Freigabekriterium.
    pub(in crate::entwurf) const NISCHE: f64 = 0.60;
    pub(in crate::entwurf) fn fenstertiefen(
        d: &Doc,
        r: &crate::raeume::Raum,
    ) -> Vec<(u32, Option<f64>)> {
        d.items
            .iter()
            .filter(|w| {
                w.kind == Kind::Window
                    && crate::entwurf::varianten::near_edge((w.a + w.b) * 0.5, &r.achsen)
            })
            .map(|w| (w.id, lichte_tiefe(r, w)))
            .collect()
    }
}
