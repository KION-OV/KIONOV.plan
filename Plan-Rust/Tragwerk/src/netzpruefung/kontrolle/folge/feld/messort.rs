//! Vollständige Feldprüfung bleibt separat. Zur Ursachenklärung in der
//! ersten Paarung die stärkste absolute Änderung im Zellenschwerpunkt
//! je Kraftgruppe und Lage suchen. Danach denselben Messort beibehalten.
use super::*;
use crate::{lauf::Feldpunkt, polygon::dot, system::kreuz};
#[derive(Clone, Copy, Default)]
struct Stelle {
    zelle: usize,
    fall: usize,
    teil: usize,
    punkt: Punkt,
    delta: f64,
}
#[derive(Default)]
pub(super) struct Auswahl([[Option<Stelle>; 4]; 3]);
impl Auswahl {
    pub(super) fn beachten(
        &mut self,
        fall: usize,
        c: &flaechen::Schnittzelle,
        zone: usize,
        a: &[Poly; K],
        b: &[Poly; K],
        schub: bool,
    ) {
        let n = [1. / 3.; 3];
        for (gruppe, spalten) in [0..3, 3..6, 6..8, 11..13]
            .into_iter()
            .take(if schub { 4 } else { 3 })
            .enumerate()
        {
            let alt = &mut self.0[zone][gruppe];
            for teil in spalten {
                let delta = (wert(a[teil], n) - wert(b[teil], n)).abs();
                if alt.is_none_or(|q| q.delta < delta) {
                    *alt = Some(Stelle {
                        zelle: c.i,
                        fall,
                        teil,
                        punkt: in_welt(n, c.ps),
                        delta,
                    });
                }
            }
        }
    }
    pub(super) fn auswerten(
        self,
        orte: Option<&[Feldpunkt]>,
        fest: &[crate::lauf::Messpunkt],
        netze: [Sichtlauf<'_>; 2],
        g: &schnitte::Grenzen,
        stop: &AtomicBool,
    ) -> R<Vec<Feldpunkt>> {
        let m = netze[0].m;
        let mut aus = orte.unwrap_or_default().to_vec();
        if orte.is_none() {
            for x in fest {
                let h = NAMEN
                    .iter()
                    .position(|v| *v == x.groesse)
                    .ok_or("Messgröße fehlt.")?;
                aus.push(Feldpunkt {
                    teil: x.teil.clone(),
                    fall: x.fall.clone(),
                    groesse: x.groesse.clone(),
                    ort_m: x.ort_m,
                    achsen: x.achsen,
                    zone: 3,
                    einheit: einheit(h).into(),
                    werte: None,
                    grenze: 0.,
                    sprung: [None; 2],
                });
            }
            for (zone, reihe) in self.0.into_iter().enumerate() {
                for q in reihe.into_iter().flatten() {
                    let id = &m.schalen[q.zelle].2;
                    aus.push(Feldpunkt {
                        teil: id.clone(),
                        fall: m.faelle[q.fall].clone(),
                        groesse: NAMEN[q.teil].into(),
                        einheit: einheit(q.teil).into(),
                        zone,
                        ort_m: q.punkt,
                        achsen: *m.basis(q.zelle, id).ok_or("Schalenachsen fehlen.")?,
                        werte: None,
                        grenze: 0.,
                        sprung: [None; 2],
                    });
                }
            }
        }
        for p in &mut aus {
            abbrechen(stop)?;
            let h = NAMEN
                .iter()
                .position(|v| *v == p.groesse)
                .ok_or("Feldgröße fehlt.")?;
            let Some(k) = m.faelle.iter().position(|v| *v == p.fall) else {
                p.werte = None;
                p.sprung = [None; 2];
                p.grenze = 0.;
                continue;
            };
            let [a, b] = netze.map(|v| messen(v, p, h, k));
            let (x, y) = (a?, b?);
            p.sprung = [x.1, y.1];
            p.werte = x.0.zip(y.0).map(|(u, v)| [u, v]);
            p.grenze = p.werte.map_or(0., |[u, v]| g.limit(u, v, &p.einheit));
        }
        Ok(aus)
    }
}
type Probe = (Option<f64>, Option<f64>);
fn messen(v: Sichtlauf<'_>, p: &Feldpunkt, h: usize, k: usize) -> R<Probe> {
    let m = v.m;
    if h >= 11 && qfelder(v, k).is_none() {
        return Ok((None, None));
    }
    let passt = |i: usize| {
        m.schalen[i].2 == p.teil
            && m.basis(i, &p.teil).is_some_and(|x| {
                x.iter()
                    .zip(p.achsen)
                    .all(|(&x, y)| norm(minus(x, y)) <= 1e-8)
            })
    };
    let mut treffer = None;
    let normal = p.achsen[2];
    for i in (0..m.schalen.len()).filter(|&i| passt(i)) {
        let q = &m.schalen[i].0;
        let [a, b, c] = [0, 1, 2].map(|j| m.punkte[q[j]]);
        let d = minus(p.ort_m, a);
        if dot(d, normal).abs() > 1e-8 {
            continue;
        }
        let (u, w) = (minus(b, a), minus(c, a));
        let det = dot(kreuz(u, w), normal);
        let x = dot(kreuz(d, w), normal) / det;
        let y = dot(kreuz(u, d), normal) / det;
        if x.min(y).min(1. - x - y) > 1e-9 && treffer.replace(i).is_some() {
            return Ok((None, None));
        }
    }
    // Bei einer später exakt auf dem Ort liegenden Elementkante gibt
    // es keinen eindeutigen Feldwert. Nie ein beliebiges Ufer wählen.
    let Some(i) = treffer else {
        return Ok((None, None));
    };
    if h >= 11 && qfelder(v, k).is_none_or(|f| f[i].is_none()) {
        return Ok((None, None));
    }
    let wert = |i: usize, ort: Punkt| -> R<f64> {
        if h < 8 {
            return Ok(fem::Verlauf::neu(m, &v.l.faelle[k], i)?.bei(ort)[h]);
        }
        let f = qfelder(v, k)
            .and_then(|x| x[i].as_ref())
            .ok_or("Querkraftausgleich am Messort fehlt.")?;
        Ok(f.ort(m, i, ort)[h - 11])
    };
    let q = &m.schalen[i].0;
    let mut sprung = None::<f64>;
    for j in (0..m.schalen.len()).filter(|&j| j != i && m.schalen[j].2 == p.teil) {
        let r = &m.schalen[j].0;
        let mut gemeinsam = q.iter().filter(|x| r.contains(x));
        let (Some(&a), Some(&b)) = (gemeinsam.next(), gemeinsam.next()) else {
            continue;
        };
        if !passt(j) || m.schalen[i].1 != m.schalen[j].1 {
            continue;
        }
        let ort = mitte(m.punkte[a], m.punkte[b]);
        let d = (wert(i, ort)? - wert(j, ort)?).abs();
        sprung = Some(sprung.unwrap_or(0.).max(d));
    }
    Ok((Some(wert(i, p.ort_m)?), sprung))
}
