//! SAN-01 · Abnahme Trinkwassernetz. Alle Kennwerte sind frei gewählt und
//! synthetisch. Bericht: Plan-Rust/Test/SAN-01/Trinkwasser.md
//!
//! Prüfnetz: Übergabe 1, Abzweige 2 und 3, Entnahmestellen 4 (nah), 5 (fern)
//! und 6 (oben). Strecken 7 (1-2, 10 m), 8 (2-4, 2 m), 9 (2-3, 15 m),
//! 10 (3-5, 5 m) und 11 (3-6, 4 m).
use super::{
    netz::{Befundart, Ordnung},
    *,
};

mod agent; // KI-10
mod anzeige;
pub(crate) mod bedienung;
mod eingaben;
mod gegenrechnung;
mod kreis; // SAN-03
mod modell;
mod warmwasser; // SAN-02

const NAH: u32 = 4;
const FERN: u32 = 5;
const OBEN: u32 = 6;

fn quelle() -> Quelle {
    Quelle {
        titel: "Synthetischer Prüffall".into(),
        stand: "2026-12-23".into(),
        fundstelle: String::new(),
    }
}
fn angabe(wert: f64) -> Angabe {
    Angabe {
        wert,
        quelle: quelle(),
    }
}
fn rohr() -> Rohr {
    let punkt = |menge, gefaelle| Stuetzpunkt { menge, gefaelle };
    Rohr {
        bezeichnung: "Prüfrohr".into(),
        innen: 16.,
        kennlinie: vec![
            punkt(0., 0.),
            punkt(360., 200.),
            punkt(720., 700.),
            punkt(1080., 1500.),
            punkt(1440., 2500.),
        ],
        quelle: quelle(),
    }
}
fn punkt(art: Punktart, hoehe: f64, menge: Option<f64>) -> Punkt {
    Punkt {
        name: format!("{art:?}"),
        art,
        hoehe,
        menge,
        gleichzeitigkeit: 1.,
        ..Default::default()
    }
}
fn strecke(von: u32, nach: u32, laenge: f64) -> Strecke {
    Strecke {
        von,
        nach,
        laenge,
        nennmass: 25.,
    }
}
/// Prüfnetz mit freier Höhe der Entnahmestellen „nah“ und „oben“.
fn netz(nah: f64, oben: f64) -> Netz {
    use Punktart::*;
    Netz {
        strang: 1,
        name: "Trinkwasser 01".into(),
        punkte: BTreeMap::from([
            (1, punkt(Uebergabe, 0., None)),
            (2, punkt(Abzweig, 0., None)),
            (3, punkt(Abzweig, 0., None)),
            (NAH, punkt(Entnahme, nah, Some(360.))),
            (FERN, punkt(Entnahme, 0., Some(720.))),
            (OBEN, punkt(Entnahme, oben, Some(360.))),
        ]),
        strecken: BTreeMap::from([
            (7, strecke(1, 2, 10.)),
            (8, strecke(2, NAH, 2.)),
            (9, strecke(2, 3, 15.)),
            (10, strecke(3, FERN, 5.)),
            (11, strecke(3, OBEN, 4.)),
        ]),
    }
}
/// Vollständig belegte Kennwerte. Nur Strecke 7 hat Einzelwiderstände, ζ = 4.
fn kennwerte(netz: &Netz) -> Kennwerte {
    let mut s = Strangangabe {
        druck: Some(angabe(400_000.)),
        dichte: Some(angabe(1000.)),
        ..Default::default()
    };
    for id in netz.strecken.keys() {
        let mut a = Streckenangabe {
            rohr: Some("P16".into()),
            ..Default::default()
        };
        if *id == 7 {
            a.widerstaende.push(Einzelwiderstand {
                bezeichnung: "Bogen".into(),
                zeta: 2.,
                anzahl: 2,
                quelle: quelle(),
            });
        }
        s.strecken.insert(*id, a);
    }
    for (id, p) in netz.entnahmen() {
        s.entnahmen.insert(
            id,
            Entnahmeangabe {
                durchfluss: p.menge.map(|menge| Durchflussbeleg {
                    menge,
                    gleichzeitigkeit: p.gleichzeitigkeit,
                    quelle: quelle(),
                }),
                mindestdruck: Some(angabe(100_000.)),
                objekt: None,
            },
        );
    }
    Kennwerte {
        revision: 1,
        rohre: BTreeMap::from([("P16".to_string(), rohr())]),
        straenge: BTreeMap::from([(1, s)]),
        ..Default::default()
    }
}
fn rechne(netz: Netz, k: &Kennwerte) -> Auswertung {
    k.pruefe().unwrap();
    Auswertung::rechne(netz, k, "A")
}
fn gleich(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6 * b.abs().max(1.), "{a} statt {b}");
}
fn arten(o: &Ordnung) -> Vec<Befundart> {
    o.befunde.iter().map(|b| b.art).collect()
}

/// Von Hand: Strecke 7 führt 360 + 720 + 360 = 1440 l/h, also 2500 Pa/m und
/// 25 000 Pa auf 10 m. v = 0,0004 m³/s / (π · 0,008²) = 1,98944 m/s, der
/// Staudruck 1978,93 Pa und bei ζ = 4 kommen 7915,72 Pa dazu.
#[test]
fn verzweigte_versorgung_stimmt_mit_der_handrechnung() {
    let n = netz(0., 0.);
    let a = rechne(n.clone(), &kennwerte(&n));
    assert_eq!(a.offen, Vec::<String>::new());
    assert!(a.vollstaendig());
    for (s, q) in [(7, 1440.), (8, 360.), (9, 1080.), (10, 720.), (11, 360.)] {
        let l = a.lauf(&format!("durchfluss_{s}")).unwrap();
        gleich(l.wert("durchfluss").unwrap() * 1000., q);
    }
    for (s, dp) in [
        (7, 25_000.),
        (8, 400.),
        (9, 22_500.),
        (10, 3_500.),
        (11, 800.),
    ] {
        let l = a.lauf(&format!("strecke_{s}")).unwrap();
        gleich(l.wert("reibung").unwrap(), dp);
    }
    let l = a.lauf("strecke_7").unwrap();
    gleich(l.wert("einzel").unwrap(), 7_915.717_472_057_636);
    gleich(
        l.zwischenwerte["geschwindigkeit"].0,
        1.989_436_788_648_691_4,
    );
    for (name, einheit) in [("geschwindigkeit", "m/s"), ("druckgefaelle", "Pa/m")] {
        assert_eq!(l.zwischenwerte[name].1, einheit);
    }
    assert_eq!(
        a.lauf("durchfluss_7").unwrap().werte["durchfluss"].1,
        "m³/h"
    );
    gleich(l.zwischenwerte["staudruck"].0, 1_978.929_368_014_409);
    assert_eq!(l.zwischenwerte["summe_zeta"], (4., "1".to_string()));
    for (id, reserve) in [
        (NAH, 266_684.282_527_942_4),
        (FERN, 241_084.282_527_942_36),
        (OBEN, 243_784.282_527_942_36),
    ] {
        gleich(a.zeile(id).unwrap().reserve, reserve);
    }
    // Ohne Höhenunterschied entscheidet der größte Druckverlust.
    let z = a.unguenstigste().unwrap();
    assert_eq!((z.punkt, z.weg.as_slice()), (FERN, &[7, 9, 10][..]));
    assert_eq!(a.ordnung.wegpunkte(&a.netz, FERN), [1, 2, 3, FERN]);
    gleich(z.weglaenge, 30.);
    gleich(z.verlust, 58_915.717_472_057_64);
    assert_eq!(
        a.zeilen().iter().map(|z| z.punkt).collect::<Vec<_>>(),
        [FERN, OBEN, NAH]
    );
}

/// 4 m Höhe kosten 1000 · 9,80665 · 4 = 39 226,6 Pa. Damit ist die obere
/// Entnahmestelle ungünstiger als die entferntere mit dem größeren Verlust.
#[test]
fn hoehe_verschiebt_die_unguenstigste_entnahmestelle() {
    let n = netz(0., 4.);
    let a = rechne(n.clone(), &kennwerte(&n));
    let z = a.unguenstigste().unwrap();
    assert_eq!(z.punkt, OBEN);
    gleich(z.hoehendruck, 39_226.6);
    gleich(z.reserve, 204_557.682_527_942_35);
    assert!(z.verlust < a.zeile(FERN).unwrap().verlust);
    assert!(z.weglaenge < a.zeile(FERN).unwrap().weglaenge);
}

/// Grenzfall: Die nächste Entnahmestelle mit dem kleinsten Druckverlust
/// liegt 8 m hoch und ist trotzdem die ungünstigste.
#[test]
fn nahe_entnahmestelle_in_grosser_hoehe_ist_die_unguenstigste() {
    let mut n = netz(8., 4.);
    n.strecken.get_mut(&8).unwrap().laenge = 8.;
    let a = rechne(n.clone(), &kennwerte(&n));
    let z = a.unguenstigste().unwrap();
    assert_eq!(z.punkt, NAH);
    gleich(z.hoehendruck, 78_453.2);
    gleich(z.verlust, 34_515.717_472_057_64);
    gleich(z.reserve, 187_031.082_527_942_34);
    for id in [FERN, OBEN] {
        let w = a.zeile(id).unwrap();
        assert!(z.verlust < w.verlust && z.weglaenge < w.weglaenge && z.reserve < w.reserve);
    }
}

/// Gleichstand von „oben“ und „fern“ bei h = 2700 Pa / (ρ · g). Knapp darunter
/// und darüber wechselt die ungünstigste Entnahmestelle.
#[test]
fn gleichstand_wird_genannt() {
    let h = 2_700. / (1000. * 9.80665);
    for (hoehe, id) in [(h - 0.001, FERN), (h + 0.001, OBEN)] {
        let n = netz(0., hoehe);
        let a = rechne(n.clone(), &kennwerte(&n));
        assert_eq!(a.unguenstigste().unwrap().punkt, id);
        assert!(!a.hinweise.iter().any(|t| t.contains("gleich ungünstig")));
    }
    let n = netz(0., h);
    let a = rechne(n.clone(), &kennwerte(&n));
    assert!(a
        .hinweise
        .iter()
        .any(|t| t.contains("5, 6 sind gleich ungünstig")));
}

/// Eine tiefer liegende Entnahmestelle gewinnt Druck.
#[test]
fn tiefer_liegende_entnahmestelle_gewinnt_druck() {
    let n = netz(-3., 0.);
    let a = rechne(n.clone(), &kennwerte(&n));
    let z = a.zeile(NAH).unwrap();
    gleich(z.hoehendruck, -29_419.95);
    gleich(z.reserve, 266_684.282_527_942_4 + 29_419.95);
}

#[test]
fn kennlinie_wird_nur_zwischen_belegten_punkten_verwendet() {
    // 540 l/h liegen mittig zwischen 200 und 700 Pa/m.
    let mut n = netz(0., 0.);
    n.punkte.get_mut(&NAH).unwrap().menge = Some(540.);
    let mut k = kennwerte(&n);
    k.rohre.get_mut("P16").unwrap().kennlinie.push(Stuetzpunkt {
        menge: 2000.,
        gefaelle: 4500.,
    });
    let a = rechne(n.clone(), &k);
    let l = a.lauf("strecke_8").unwrap();
    gleich(l.zwischenwerte["druckgefaelle"].0, 450.);
    // Ohne den letzten Punkt sind 1620 l/h in Strecke 7 nicht belegt.
    let a = rechne(n.clone(), &kennwerte(&n));
    assert!(a
        .offen
        .iter()
        .any(|t| t.contains("Strecke 7") && t.contains("außerhalb")));
    assert!(a.unguenstigste().is_none());
    assert!(!a.vollstaendig());
    // Unterhalb des ersten Punkts gilt dasselbe.
    let mut k = kennwerte(&netz(0., 0.));
    k.rohre.get_mut("P16").unwrap().kennlinie.drain(..2);
    let a = rechne(netz(0., 0.), &k);
    assert!(a
        .offen
        .iter()
        .any(|t| t.contains("Strecke 8") && t.contains("außerhalb")));
}

#[test]
fn geraet_gilt_nur_bis_zum_belegten_durchfluss() {
    let n = netz(0., 0.);
    let mut k = kennwerte(&n);
    let geraet = |menge| Geraet {
        bezeichnung: "Zähler".into(),
        menge,
        druck: 25_000.,
        quelle: quelle(),
    };
    let s7 = |k: &mut Kennwerte, g| {
        k.straenge
            .get_mut(&1)
            .unwrap()
            .strecken
            .get_mut(&7)
            .unwrap()
            .geraete = vec![g];
    };
    s7(&mut k, geraet(1440.));
    let a = rechne(n.clone(), &k);
    gleich(a.unguenstigste().unwrap().reserve, 216_084.282_527_942_36);
    s7(&mut k, geraet(1400.));
    let a = rechne(n, &k);
    assert!(a
        .offen
        .iter()
        .any(|t| t.contains("Strecke 7") && t.contains("Geräts")));
    assert!(a.unguenstigste().is_none());
}

#[test]
fn gleichzeitigkeit_wirkt_auf_alle_strecken_davor() {
    let mut n = netz(0., 0.);
    n.punkte.get_mut(&FERN).unwrap().gleichzeitigkeit = 0.5;
    let a = rechne(n.clone(), &kennwerte(&n));
    for (s, q) in [(7, 1080.), (9, 720.), (10, 360.), (8, 360.)] {
        let l = a.lauf(&format!("durchfluss_{s}")).unwrap();
        gleich(l.wert("durchfluss").unwrap() * 1000., q);
    }
    let l = a.lauf("durchfluss_7").unwrap();
    gleich(l.wert("ohne_gleichzeitigkeit").unwrap() * 1000., 1440.);
}

#[test]
fn ring_wird_mit_seinen_strecken_gemeldet_und_nicht_gerechnet() {
    let mut n = netz(0., 0.);
    n.strecken.insert(12, strecke(NAH, FERN, 20.));
    let a = rechne(n, &kennwerte(&netz(0., 0.)));
    let ring: Vec<_> = a
        .ordnung
        .befunde
        .iter()
        .filter(|b| b.art == Befundart::Ring)
        .collect();
    assert_eq!(ring.len(), 1);
    assert_eq!(ring[0].strecken, [8, 9, 10, 12]);
    assert_eq!(ring[0].punkte, [2, 3, NAH, FERN]);
    assert!(a.stand.is_none() && a.unguenstigste().is_none() && a.zeilen().is_empty());
    assert!(a
        .offen
        .iter()
        .any(|t| t.contains("Ring über Strecken 8, 9, 10, 12")));
}

#[test]
fn offenes_ende_wird_gemeldet_und_fuehrt_kein_wasser() {
    let mut n = netz(0., 0.);
    n.punkte.insert(20, punkt(Punktart::Offen, 0., None));
    n.strecken.insert(21, strecke(3, 20, 3.));
    n.punkte.insert(22, punkt(Punktart::Abzweig, 0., None));
    n.strecken.insert(23, strecke(2, 22, 1.));
    let a = rechne(n, &kennwerte(&netz(0., 0.)));
    assert_eq!(arten(&a.ordnung), [Befundart::OffenesEnde; 2]);
    assert_eq!(a.ordnung.befunde[0].strecken, [21]);
    assert_eq!(a.ordnung.befunde[1].punkte, [22]);
    // Die übrigen Wege bleiben gleich, das Ergebnis gilt aber als offen.
    let z = a.unguenstigste().unwrap();
    assert_eq!(z.punkt, FERN);
    gleich(z.reserve, 241_084.282_527_942_36);
    assert!(a.lauf("strecke_21").is_none());
    assert!(!a.vollstaendig());
}

#[test]
fn fehlender_zulauf_und_mehrere_uebergaben_sperren_die_rechnung() {
    let k = kennwerte(&netz(0., 0.));
    let mut n = netz(0., 0.);
    n.strecken.remove(&9);
    let a = rechne(n, &k);
    let b = a
        .ordnung
        .befunde
        .iter()
        .find(|b| b.art == Befundart::OhneZulauf)
        .unwrap();
    assert_eq!(b.punkte, [3, FERN, OBEN]);
    assert!(a.stand.is_none());

    let mut n = netz(0., 0.);
    n.punkte.insert(30, punkt(Punktart::Uebergabe, 0., None));
    n.strecken.insert(31, strecke(30, 3, 2.));
    let a = rechne(n, &k);
    assert!(arten(&a.ordnung).contains(&Befundart::Uebergabe));
    assert!(a.stand.is_none());

    let mut n = netz(0., 0.);
    n.punkte.get_mut(&1).unwrap().art = Punktart::Abzweig;
    let a = rechne(n, &k);
    assert!(a.offen.iter().any(|t| t == "Übergabepunkt fehlt."));
    assert!(a.stand.is_none());

    let mut n = netz(0., 0.);
    n.strecken.get_mut(&10).unwrap().laenge = 0.;
    assert_eq!(arten(&n.ordne()), [Befundart::Laenge]);
}

/// Gegen die Fließrichtung gezeichnet ergibt dieselben Zahlen.
#[test]
fn zeichenrichtung_aendert_das_ergebnis_nicht() {
    let mut n = netz(0., 4.);
    n.strecken.insert(9, strecke(3, 2, 15.));
    let k = kennwerte(&n);
    let a = rechne(n, &k);
    let b = rechne(netz(0., 4.), &k);
    assert_eq!(a.zeilen(), b.zeilen());
    assert_eq!(arten(&a.ordnung), [Befundart::Richtung]);
    assert!(a.vollstaendig());
}
