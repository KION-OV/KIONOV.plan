//! Türorte an echten Wandabschnitten zwischen zwei Räumen ermitteln.
//! Am T-Anschluss bleibt die Tür einschließlich seitlicher Luft frei.
use super::*;
use crate::entwurf::{skizze::zugang, varianten::near_edge};

struct Abschnitt {
    wand: usize,
    mitte: f64,
    pixel: f64,
    laenge: f64,
    raeume: [usize; 2],
}

pub(super) fn verbinden(
    s: &mut Sketch,
    v: &Vorlage,
    d: &Doc,
    r: &[crate::raeume::Raum],
    kosten: &[f64],
    breite: f64,
) -> R<f64> {
    let n = s.lines.ring.len();
    let mut optionen = Vec::new();
    let room = |p: Pt| {
        r.iter()
            .enumerate()
            .filter(|(_, r)| near_edge(p, &r.achsen))
            .map(|(i, _)| i)
            .collect::<Vec<_>>()
    };
    let mut eingang = Vec::new();
    for t in d.items.iter().filter(|w| w.kind == Kind::Door) {
        let seiten = room((t.a + t.b) * 0.5);
        if let [nr] = seiten.as_slice() {
            eingang.push(*nr);
        }
    }
    for (j, &paar) in s.lines.inside.iter().enumerate() {
        let [a, b] = paar.map(|p| v.world(p));
        let laenge = a.dist(b);
        if laenge < breite {
            continue;
        }
        let mut trennung = vec![0., 1.];
        for &p in s.lines.inside.iter().flatten() {
            let q = v.world(p);
            if quelle::distance(q, a, b) < 1e-5 {
                trennung.push(a.dist(q) / laenge);
            }
        }
        trennung.sort_by(f64::total_cmp);
        trennung.dedup_by(|a, b| (*a - *b).abs() < 1e-5);
        for grenzen in trennung.windows(2) {
            let platz = (grenzen[1] - grenzen[0]) * laenge;
            if platz < breite + s.widths[1] + 0.12 {
                continue;
            }
            let mitte = 0.5 * (grenzen[1] + grenzen[0]);
            let p = a + (b - a) * mitte;
            let x = (b - a) * (breite * 0.5 / laenge);
            let host = n + j;
            let randfrei = [p - x, p + x].iter().all(|&q| {
                s.lines
                    .edges()
                    .enumerate()
                    .filter(|(i, _)| *i != host)
                    .all(|(i, e)| {
                        let [a, b] = e.map(|p| v.world(p));
                        quelle::distance(q, a, b)
                            >= s.widths[usize::from(i >= n)] * 0.5 + 0.06 - 1e-7
                    })
            });
            if !randfrei {
                continue;
            }
            let seiten = room(p);
            let &[l, r] = seiten.as_slice() else { continue };
            optionen.push(Abschnitt {
                wand: host,
                mitte,
                pixel: breite / s.wandmass(paar)?,
                laenge: platz,
                raeume: [l, r],
            });
        }
    }
    // Einen Weg vom Zugang aufbauen. Wohnräume sind als Verteiler günstiger
    // als Schlafräume oder Bäder. Ohne Außentür bleibt die Zugangsfrage offen.
    let wurzel = eingang
        .iter()
        .copied()
        .min_by(|&a, &b| kosten[a].total_cmp(&kosten[b]))
        .or_else(|| (0..r.len()).min_by(|&a, &b| kosten[a].total_cmp(&kosten[b])))
        .ok_or("Kein erreichbarer Raum.")?;
    let mut offen = vec![false; r.len()];
    offen[wurzel] = true;
    let mut wert = if eingang.is_empty() {
        0.
    } else {
        kosten[wurzel]
    };
    for _ in 1..r.len() {
        let (kostenpunkt, zugang, neuer) = optionen
            .iter()
            .filter_map(|z| {
                let [a, b] = z.raeume;
                if offen[a] == offen[b] {
                    return None;
                }
                let (alt, neu) = if offen[a] { (a, b) } else { (b, a) };
                Some((kosten[alt] + 0.001 / z.laenge, z, neu))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .ok_or("Keine freie Tür zwischen den Räumen.")?;
        s.lines
            .cuts
            .push((zugang.wand, zugang.mitte, zugang.pixel, false));
        offen[neuer] = true;
        wert += kostenpunkt;
    }
    let (mit_tueren, raeume) = s.grundriss(v)?;
    let wege = zugang::verbindungen(&mit_tueren, &raeume);
    if raeume.len() != r.len()
        || wege.contains(&zugang::Verbindung::KeineTuer)
        || !eingang.is_empty() && wege.iter().any(|w| *w != zugang::Verbindung::Zugang)
    {
        return Err("Raumverbindung nicht eindeutig.".into());
    }
    Ok(wert)
}
