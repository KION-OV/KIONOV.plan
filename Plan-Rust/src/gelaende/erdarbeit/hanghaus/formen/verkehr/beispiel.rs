//! LAND-08 · Erschließung des synthetischen Hanghauses H1: Zufahrt zur Garage
//! und Zugang zum Hauseingang. Maße und eigene Höchstwerte sind Beispiele.
use super::{vorgang::Wegvorgang, *};

/// `gekoppelt` sagt, ob die Anschlüsse aus LAND-05 vorhanden sind.
pub(in super::super) fn vorgaenge(gekoppelt: bool) -> Vec<Wegvorgang> {
    let schwelle = |name: &str| {
        Some(if gekoppelt {
            Schwelle::Anschluss { name: name.into() }
        } else {
            Schwelle::Eg { versatz: 0. }
        })
    };
    let strecke = |name: &str, nutzung, knoten, schwelle| Wegvorgang::StreckeSetzen {
        strecke: Strecke {
            name: name.into(),
            nutzung,
            knoten,
            borde: Borde::default(),
            schwelle,
            oeffnung: None,
            grenzen: Grenzen::default(),
            stufenlos: nutzung == Nutzung::Gang,
            gelaende: true,
        },
    };
    vec![
        strecke(
            "Zufahrt Garage",
            Nutzung::Fahrt,
            vec![Knoten::neu(-5., -10., 4.), Knoten::neu(-5., -2., 4.)],
            schwelle("Garagenhof"),
        ),
        strecke(
            "Zugang Haus",
            Nutzung::Gang,
            vec![
                Knoten::neu(9.325, -10., 1.55),
                Knoten::neu(9.325, 2., 1.55),
            ],
            schwelle("Hauseingang"),
        ),
    ]
}
