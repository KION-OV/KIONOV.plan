//! Umnummerierung für die Profilzerlegung der elastischen Eigenwertbasis.
//! Die Auswahl minimiert nur den Speicherbedarf. Alle Kopplungen und
//! Freiheitsgrade des assemblierten Systems bleiben erhalten.
use super::{AtomicBool, Ergebnis, Netz, Ordering, Teil};

fn bedarf(ids: &[usize], teile: &[Teil], n: usize) -> usize {
    let mut rang = vec![usize::MAX; 6 * n];
    for (i, &j) in ids.iter().enumerate() {
        rang[j] = i;
    }
    let mut links: Vec<_> = (0..ids.len()).collect();
    for t in teile {
        let min = t.nr.iter().map(|&j| rang[j]).min().unwrap_or(usize::MAX);
        for &j in &t.nr {
            let i = rang[j];
            if i != usize::MAX {
                links[i] = links[i].min(min);
            }
        }
    }
    links.iter().enumerate().map(|(i, j)| i + 1 - j).sum()
}

/// Reverse Cuthill-McKee auf dem Knotengraphen nach Gelenken und Starrarmen.
pub(super) fn ordnen(
    m: &Netz,
    teile: &[Teil],
    ids: Vec<usize>,
    stop: &AtomicBool,
) -> Ergebnis<Vec<usize>> {
    let n = m.punkte.len();
    let mut graph = vec![Vec::<usize>::new(); n];
    let mut frei = vec![false; 6 * n];
    for &j in &ids {
        frei[j] = true;
    }
    for t in teile {
        let mut v =
            t.nr.iter()
                .filter(|&&j| frei[j])
                .map(|&j| j / 6)
                .collect::<Vec<_>>();
        v.sort_unstable();
        v.dedup();
        for &i in &v {
            graph[i].extend(v.iter().copied().filter(|&j| j != i));
        }
    }
    for v in &mut graph {
        v.sort_unstable();
        v.dedup();
    }
    let grad = graph.iter().map(Vec::len).collect::<Vec<_>>();
    for v in &mut graph {
        v.sort_by_key(|&j| (grad[j], j));
    }
    let mut starts = Vec::new();
    for d in 0..3 {
        for sign in [1., -1.] {
            if let Some(i) = (0..n).filter(|&i| grad[i] > 0).min_by(|&i, &j| {
                (m.punkte[i][d] * sign)
                    .total_cmp(&(m.punkte[j][d] * sign))
                    .then(grad[i].cmp(&grad[j]))
            }) {
                starts.push(i);
            }
        }
    }
    starts.sort_unstable();
    starts.dedup();
    let mut min = bedarf(&ids, teile, n);
    let mut beste = ids;
    for start in starts {
        if stop.load(Ordering::Relaxed) {
            return Err("Rechnung abgebrochen.".into());
        }
        let mut da = vec![false; n];
        let mut weg = Vec::with_capacity(n);
        let mut pos = 0;
        for i in std::iter::once(start).chain(0..n) {
            if da[i] {
                continue;
            }
            da[i] = true;
            weg.push(i);
            while pos < weg.len() {
                for &j in &graph[weg[pos]] {
                    if !da[j] {
                        da[j] = true;
                        weg.push(j);
                    }
                }
                pos += 1;
            }
        }
        let neu = weg
            .into_iter()
            .rev()
            .flat_map(|i| 6 * i..6 * i + 6)
            .filter(|&j| frei[j])
            .collect::<Vec<_>>();
        let wert = bedarf(&neu, teile, n);
        if wert < min {
            min = wert;
            beste = neu;
        }
    }
    Ok(beste)
}
