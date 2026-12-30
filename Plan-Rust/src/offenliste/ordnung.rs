//! Reihenfolge nach Abhängigkeit. Zuerst kommt, worauf andere warten, bei
//! gleicher Lage entscheiden Rolle, Geschoss und Schlüssel. Ein Ring wird an
//! genau einer Stelle geöffnet.
use super::Eintrag;
use std::collections::{BTreeSet, HashMap};

pub(super) fn ordnen(alle: Vec<Eintrag>) -> Vec<Eintrag> {
    let nr: HashMap<&str, usize> = alle.iter().enumerate().map(|(i, e)| (e.schluessel.as_str(), i)).collect();
    let mut wartet: Vec<BTreeSet<usize>> =
        alle.iter().map(|e| e.abhaengig_von.iter().filter_map(|k| nr.get(k.as_str()).copied()).collect()).collect();
    let mut nach: Vec<Vec<usize>> = vec![Vec::new(); alle.len()];
    for (i, w) in wartet.iter().enumerate() {
        for &j in w {
            nach[j].push(i);
        }
    }
    // Die Einträge stehen schon nach Schlüssel, die Nummer genügt deshalb.
    let platz = |i: usize| (alle[i].rolle.rang(), alle[i].ziel.ebene(), i);
    let mut bereit: BTreeSet<_> = (0..alle.len()).filter(|&i| wartet[i].is_empty()).map(platz).collect();
    let mut offen: BTreeSet<_> = (0..alle.len()).map(platz).collect();
    let mut folge = Vec::with_capacity(alle.len());
    let mut geloest: Vec<(usize, usize)> = Vec::new();
    while let Some(&erster) = offen.first() {
        let Some(p) = bereit.pop_first() else {
            // Nur ein Ring hält alle übrigen auf. Er beginnt dort, wo sich der
            // Weg über die Abhängigkeiten wiederholt.
            let mut weg = vec![erster.2];
            let ring = loop {
                let Some(&n) = weg.last().and_then(|i| wartet[*i].first()) else { break Vec::new() };
                if let Some(ab) = weg.iter().position(|w| *w == n) {
                    break weg.split_off(ab);
                }
                weg.push(n);
            };
            let Some(i) = ring.iter().copied().min_by_key(|i| platz(*i)) else { break };
            let Some(j) = wartet[i].iter().copied().find(|j| ring.contains(j)) else { break };
            wartet[i].remove(&j);
            geloest.push((i, j));
            if wartet[i].is_empty() {
                bereit.insert(platz(i));
            }
            continue;
        };
        offen.remove(&p);
        folge.push(p.2);
        for &i in &nach[p.2] {
            if wartet[i].remove(&p.2) && wartet[i].is_empty() {
                bereit.insert(platz(i));
            }
        }
    }
    let mut weg: HashMap<usize, Vec<String>> = HashMap::new();
    for (i, j) in geloest {
        weg.entry(i).or_default().push(alle[j].schluessel.clone());
    }
    let mut alle: Vec<Option<Eintrag>> = alle.into_iter().map(Some).collect();
    folge
        .into_iter()
        .filter_map(|i| {
            let mut e = alle[i].take()?;
            if let Some(w) = weg.get(&i) {
                e.abhaengig_von.retain(|k| !w.contains(k));
            }
            Some(e)
        })
        .collect()
}
