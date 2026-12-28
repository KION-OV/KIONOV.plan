//! LAND-09 · Synthetischer Garten auf dem Hanggrundstück aus LAND-05. Lage,
//! Maße und Angaben stehen in `Test/LAND-09/Handrechnung.md`. Die Werte zu
//! Versiegelung, Wurzelbereich und Schutzabstand sind Prüfwerte ohne
//! fachliche Aussage.
use super::{vorgang::Gartenvorgang, *};
use verkehr::{vorgang::Wegvorgang, Borde, Grenzen, Knoten, Nutzung, Strecke};

const QUELLE: &str = "Prüfwert, synthetisch";

fn wert(wert: f64) -> Option<Angabe> {
    Some(Angabe {
        wert,
        quelle: QUELLE.into(),
    })
}
fn schichten(v: &[(&str, f64)]) -> Vec<Schicht> {
    let v = v.iter().map(|&(b, dicke)| Schicht {
        id: 0,
        baustoff: b.into(),
        dicke,
    });
    v.collect()
}
fn rechteck(x: [f64; 2], y: [f64; 2]) -> Vec<Pt> {
    vec![
        Pt::new(x[0], y[0]),
        Pt::new(x[1], y[0]),
        Pt::new(x[1], y[1]),
        Pt::new(x[0], y[1]),
    ]
}
/// Zugang aus LAND-08, X 11 bis 13 und Y 0 bis 8.
pub(in super::super) fn wege() -> Vec<Wegvorgang> {
    vec![Wegvorgang::StreckeSetzen {
        strecke: Strecke {
            name: "Zugang".into(),
            nutzung: Nutzung::Gang,
            knoten: vec![Knoten::neu(12., 0., 2.), Knoten::neu(12., 8., 2.)],
            borde: Borde::default(),
            schwelle: None,
            oeffnung: None,
            grenzen: Grenzen::default(),
            stufenlos: false,
            gelaende: true,
        },
    }]
}
pub(in super::super) fn vorgaenge() -> Vec<Gartenvorgang> {
    let flaeche = |name: &str, art, ring, aufbau: &[(&str, f64)], grad| Flaeche {
        id: 0,
        name: name.into(),
        art,
        zustand: Zustand::Planung,
        ring,
        schichten: schichten(aufbau),
        versiegelung: wert(grad),
        pflege: String::new(),
        pflanzen: vec![],
    };
    let setzen = |flaeche| Gartenvorgang::FlaecheSetzen { flaeche };
    vec![
        setzen(flaeche(
            "Terrasse Süd",
            Flaechenart::Terrasse,
            rechteck([8., 13.], [16., 20.]),
            &[
                ("Betonplatten", 0.04),
                ("Splitt", 0.04),
                ("Schottertragschicht", 0.30),
            ],
            80.,
        )),
        setzen(Flaeche {
            pflege: "Beet, zweimal im Jahr".into(),
            pflanzen: vec![Pflanze {
                id: 0,
                art: "Stauden".into(),
                groesse: "Topf 9 cm".into(),
                stueck: None,
                dichte: wert(4.),
            }],
            ..flaeche(
                "Staudenbeet",
                Flaechenart::Pflanzflaeche,
                rechteck([13., 17.], [16., 19.]),
                &[("Oberboden", 0.30)],
                0.,
            )
        }),
        setzen(Flaeche {
            pflege: "Mahd".into(),
            ..flaeche(
                "Rasen Süd",
                Flaechenart::Rasen,
                rechteck([4., 20.], [16., 24.]),
                &[("Oberboden", 0.15)],
                0.,
            )
        }),
        Gartenvorgang::BelagSetzen {
            belag: Wegbelag {
                id: 0,
                weg: "Zugang".into(),
                zustand: Zustand::Planung,
                schichten: vec![],
                versiegelung: wert(100.),
            },
        },
        Gartenvorgang::LinieSetzen {
            linie: Linie {
                id: 0,
                name: "Gartenmauer".into(),
                art: Linienart::Mauer,
                zustand: Zustand::Planung,
                punkte: vec![Pt::new(2., 10.), Pt::new(6., 10.)],
                hoehe: 1.,
                dicke: 0.25,
                baustoff: "Naturstein".into(),
                versiegelung: wert(100.),
                tore: vec![],
            },
        },
        Gartenvorgang::LinieSetzen {
            linie: Linie {
                id: 0,
                name: "Zaun West".into(),
                art: Linienart::Zaun,
                zustand: Zustand::Planung,
                punkte: vec![Pt::new(1., 2.), Pt::new(1., 12.)],
                hoehe: 1.2,
                dicke: 0.05,
                baustoff: "Lärche".into(),
                versiegelung: None,
                tore: vec![Tor {
                    id: 0,
                    ab: 4.,
                    breite: 1.2,
                    hoehe: 1.2,
                    baustoff: "Stahl verzinkt".into(),
                }],
            },
        },
        Gartenvorgang::BaumSetzen {
            baum: Baum {
                id: 0,
                name: "Linde".into(),
                art: "Tilia cordata".into(),
                groesse: String::new(),
                zustand: Zustand::Bestand,
                ort: Pt::new(16., 20.),
                hoehe: Some(8.),
                krone: wert(5.),
                wurzel: wert(2.),
                schutz: wert(2.5),
                umgebung: None,
            },
        },
        Gartenvorgang::DingSetzen {
            ding: Ding {
                id: 0,
                name: "Wegleuchte".into(),
                art: Dingart::Leuchte,
                zustand: Zustand::Planung,
                ort: Pt::new(10.5, 7.),
                winkel: 0.,
                breite: 0.15,
                tiefe: 0.15,
                hoehe: 0.9,
                baustoff: "Aluminium".into(),
            },
        },
        Gartenvorgang::DingSetzen {
            ding: Ding {
                id: 0,
                name: "Bank".into(),
                art: Dingart::Ausstattung,
                zustand: Zustand::Planung,
                ort: Pt::new(9., 17.),
                winkel: 90.,
                breite: 1.6,
                tiefe: 0.5,
                hoehe: 0.45,
                baustoff: "Lärche".into(),
            },
        },
    ]
}
/// Abnahmefall: Die Terrasse rückt 2 m nach Osten an den Baum heran.
pub(in super::super) fn verschieben() -> Gartenvorgang {
    Gartenvorgang::Verschieben {
        name: "Terrasse Süd".into(),
        dx: 2.,
        dy: 0.,
    }
}
