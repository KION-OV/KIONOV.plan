//! Orientierung für den Entwurf auf einem Geschoss. Eine Tür mit nur
//! einer erkannten Raumseite ist ein möglicher Zugang. Treppen, offene
//! Bereiche und Nutzungsanforderungen bleiben separat zu beurteilen.
use crate::{
    kern::{Doc, Kind},
    raeume::Raum,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::entwurf) enum Verbindung {
    #[default]
    KeineTuer,
    NurInnen,
    Zugang,
}

pub(in crate::entwurf) fn verbindungen(d: &Doc, raeume: &[Raum]) -> Vec<Verbindung> {
    let mut ergebnis = vec![Verbindung::KeineTuer; raeume.len()];
    let mut nachbarn = vec![Vec::<usize>::new(); raeume.len()];
    let mut offen = Vec::new();
    let mut an_wand = std::collections::BTreeMap::<u32, Vec<usize>>::new();
    for (i, r) in raeume.iter().enumerate() {
        for &nr in &r.waende {
            let liste = an_wand.entry(nr).or_default();
            if liste.last() != Some(&i) {
                liste.push(i)
            }
        }
    }
    for t in d.items.iter().filter(|w| w.kind == Kind::Door) {
        let Some(kandidaten) = an_wand.get(&t.host) else {
            continue;
        };
        let m = (t.a + t.b) * 0.5;
        let seiten = kandidaten
            .iter()
            .copied()
            .filter(|&i| {
                // Die gleiche lange Wand kann an mehreren Zimmern vorbeilaufen.
                super::super::varianten::near_edge(m, &raeume[i].achsen)
            })
            .collect::<Vec<_>>();
        for &i in &seiten {
            if ergebnis[i] == Verbindung::KeineTuer {
                ergebnis[i] = Verbindung::NurInnen
            }
        }
        match seiten.as_slice() {
            &[a, b] => {
                nachbarn[a].push(b);
                nachbarn[b].push(a);
            }
            &[a] => offen.push(a),
            _ => {}
        }
    }
    while let Some(i) = offen.pop() {
        if ergebnis[i] == Verbindung::Zugang {
            continue;
        }
        ergebnis[i] = Verbindung::Zugang;
        offen.extend(nachbarn[i].iter().copied());
    }
    ergebnis
}
