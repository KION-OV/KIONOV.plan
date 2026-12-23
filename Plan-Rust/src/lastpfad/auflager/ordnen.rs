//! Befunde am fertigen Lastbild: Kreise finden, Gleiches bündeln, nummerieren.
use super::super::bauteile::Art;
use super::{Befund, Befundart, Lastbild, Zustand};
use std::collections::BTreeSet;

/// Getragene Bauteile ohne Anschluss, unter denen keine andere Unterbrechung
/// liegt, stützen sich nur gegenseitig.
pub(super) fn kreise(bild: &mut Lastbild) {
    let mut gemeldet = BTreeSet::new();
    for i in 0..bild.staende.len() {
        if !bild.folge(i) || gemeldet.contains(&i) {
            continue;
        }
        let weg = bild.pfad(i);
        if weg
            .iter()
            .any(|j| bild.staende[*j].zustand != Zustand::Getragen)
        {
            continue;
        }
        // Nur der Kreis selbst, nicht was darauf liegt.
        if !weg[1..].iter().any(|j| bild.pfad(*j)[1..].contains(&i)) {
            continue;
        }
        let t = &bild.modell.teile[i];
        let befund = Befund {
            nr: 0,
            art: Befundart::Kreis,
            teil: i,
            ebene: t.ebene,
            ort: t.mitte(),
            z: t.fuss.0,
            laenge: None,
            versatz: None,
            andere: weg[1..].to_vec(),
            text: format!(
                "{} und weitere {} Bauteile stützen sich nur gegenseitig.",
                t.titel,
                weg.len() - 1
            ),
        };
        gemeldet.extend(weg);
        bild.befunde.push(befund);
    }
}

/// Gleiche Befunde an vielen Balken einer Decke werden ein Eintrag. Danach
/// von oben nach unten ordnen und nummerieren.
pub(super) fn zusammenfassen(bild: &mut Lastbild) {
    let mut out: Vec<Befund> = Vec::new();
    let mut gruppen: Vec<((usize, Art, Befundart), usize, BTreeSet<usize>)> = Vec::new();
    for b in std::mem::take(&mut bild.befunde) {
        let t = &bild.modell.teile[b.teil];
        let Some(platte) = t.platte.filter(|_| t.art.stab()) else {
            out.push(b);
            continue;
        };
        let g = (platte, t.art, b.art);
        if let Some((_, ziel, teile)) = gruppen.iter_mut().find(|(k, ..)| *k == g) {
            teile.insert(b.teil);
            for a in b.andere {
                if !out[*ziel].andere.contains(&a) {
                    out[*ziel].andere.push(a);
                }
            }
        } else {
            gruppen.push((g, out.len(), BTreeSet::from([b.teil])));
            out.push(b);
        }
    }
    for ((platte, art, _), ziel, teile) in gruppen {
        if teile.len() > 1 {
            let alle = bild
                .modell
                .teile
                .iter()
                .filter(|t| t.platte == Some(platte) && t.art == art)
                .count();
            let name = if art == Art::Wechsel {
                "Wechseln"
            } else {
                "Balken"
            };
            let erster = std::mem::take(&mut out[ziel].text);
            out[ziel].text = format!("{} von {alle} {name} betroffen. {erster}", teile.len());
        }
    }
    out.sort_by(|a, b| {
        b.z.total_cmp(&a.z)
            .then(a.art.cmp(&b.art))
            .then(a.teil.cmp(&b.teil))
            .then(a.ort.x.total_cmp(&b.ort.x))
            .then(a.ort.y.total_cmp(&b.ort.y))
    });
    let (mut u, mut o) = (0, 0);
    for b in &mut out {
        let n = if b.art.unterbrechung() {
            &mut u
        } else {
            &mut o
        };
        *n += 1;
        b.nr = *n;
    }
    bild.befunde = out;
}
