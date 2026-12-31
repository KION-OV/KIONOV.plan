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
    wege(d, raeume).into_iter().map(|w| w.art).collect()
}

#[derive(Clone, Copy, Debug, Default)]
pub(in crate::entwurf) struct Weg {
    pub(in crate::entwurf) art: Verbindung,
    pub(in crate::entwurf) von: Option<usize>,
    pub(in crate::entwurf) tuer: Option<u32>,
}

/// Breitensuche ab allen Türen mit genau einer erkannten Raumseite.
/// Ein Schritt bedeutet eine Tür. Die Anzahl ist keine Weglänge in Metern.
/// Pro Raum bleibt eine nachvollziehbare Verbindung erhalten.
pub(in crate::entwurf) fn wege(d: &Doc, raeume: &[Raum]) -> Vec<Weg> {
    let mut ergebnis = vec![Weg::default(); raeume.len()];
    let mut nachbarn = vec![Vec::<(usize, u32)>::new(); raeume.len()];
    let mut offen = std::collections::VecDeque::new();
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
            if ergebnis[i].art == Verbindung::KeineTuer {
                ergebnis[i].art = Verbindung::NurInnen
            }
        }
        match seiten.as_slice() {
            &[a, b] => {
                nachbarn[a].push((b, t.id));
                nachbarn[b].push((a, t.id));
            }
            &[a] if ergebnis[a].art != Verbindung::Zugang => {
                ergebnis[a] = Weg {
                    art: Verbindung::Zugang,
                    von: None,
                    tuer: Some(t.id),
                };
                offen.push_back(a);
            }
            _ => {}
        }
    }
    while let Some(i) = offen.pop_front() {
        for &(j, t) in &nachbarn[i] {
            if ergebnis[j].art == Verbindung::Zugang {
                continue;
            }
            ergebnis[j] = Weg {
                art: Verbindung::Zugang,
                von: Some(i),
                tuer: Some(t),
            };
            offen.push_back(j);
        }
    }
    ergebnis
}

/// Eine zusätzliche Innentür als Entwurfsidee. Der ursprüngliche
/// Erkennungsbefund bleibt bis zur ausdrücklichen Auswahl unverändert.
#[derive(Clone, Debug)]
pub(in crate::entwurf) struct Tuerort {
    pub(in crate::entwurf) schnitt: (usize, f64, f64, bool),
    pub(in crate::entwurf) von: usize,
    pub(in crate::entwurf) nach: usize,
    pub(in crate::entwurf) zusaetzlich: usize,
    pub(in crate::entwurf) laengster: usize,
    pub(in crate::entwurf) summe: usize,
    /// Band, freies Türende in geschlossener und geöffneter Lage.
    pub(in crate::entwurf) fluegel: [crate::kern::Pt; 3],
}
