//! LAND-06, LAND-07 · Eingaben der beiden synthetischen Prüffälle, für die
//! Bilder der Fensterprobe und die Tests. Sollwerte stehen in den Prüfblättern
//! unter `Test/LAND-06` und `Test/LAND-07`, nicht hier.
use super::{
    baugrube::{Art, Bauschritt, Seitenangabe, Vorgang},
    baugrund::{Eintrag, Klasse, Schicht},
};

type Profil<'a> = (&'a str, [(&'a str, f64); 3]);
fn bohrung([x, y]: [f64; 2], (quelle, profil): Profil, genau: Option<[f64; 2]>) -> Vorgang {
    Vorgang::Baugrund(Eintrag::BohrungSetzen {
        bohrung: None,
        x,
        y,
        quelle: quelle.into(),
        datum: "2026-11-03".into(),
        schichten: profil
            .map(|(name, bis)| Schicht {
                name: name.into(),
                bis,
            })
            .into(),
        lage_genau: genau.map(|g| g[0]),
        tiefe_genau: genau.map(|g| g[1]),
    })
}
fn wasser(bohrung: usize, datum: &str, tiefe: f64) -> Vorgang {
    Vorgang::Baugrund(Eintrag::WasserMessen {
        bohrung,
        datum: datum.into(),
        tiefe,
        ruhe: Some(true),
        genau: Some(0.02),
    })
}
/// Vier Bohrungen auf dem geneigten Grundstück 40 × 20 m.
pub(super) fn bohrungen() -> Vec<Vorgang> {
    let gutachten = "Synthetisches Gutachten G1";
    vec![
        bohrung(
            [10., 10.],
            (gutachten, [("Oberboden", 0.3), ("Kies", 2.3), ("Fels", 6.)]),
            Some([0.5, 0.1]),
        ),
        bohrung(
            [22., 10.],
            (
                gutachten,
                [("Oberboden", 0.4), ("Schluff", 1.9), ("Fels", 5.)],
            ),
            Some([0.5, 0.2]),
        ),
        bohrung(
            [34., 10.],
            (
                gutachten,
                [("Oberboden", 0.6), ("Schluff", 3.1), ("Fels", 7.)],
            ),
            Some([0.5, 0.15]),
        ),
        bohrung(
            [28., 16.],
            (
                gutachten,
                [("Oberboden", 0.8), ("Schluff", 2.8), ("Fels", 6.3)],
            ),
            None,
        ),
        wasser(1, "2026-11-03", 1.8),
        wasser(1, "2026-12-10", 1.2),
        wasser(2, "2026-12-10", 1.6),
    ]
}
fn mengen(phase: u8, klasse: Klasse, wiedereinbau: f64, abfuhr: f64) -> Vorgang {
    Vorgang::Baugrube(Bauschritt::MengenSetzen {
        phase,
        klasse,
        wiedereinbau,
        abfuhr,
    })
}
fn fuellung(grube: usize, phase: u8) -> Vorgang {
    Vorgang::Baugrube(Bauschritt::HinterfuellungSetzen {
        grube,
        phase,
        material: "Kies".into(),
        bis: None,
    })
}
/// Keller in Phase 1, Anbau in Phase 3. Beide Gruben überschneiden sich.
pub(super) fn keller_und_anbau() -> Vec<Vorgang> {
    let profil = [("Oberboden", 0.3), ("Kies", 2.), ("Fels", 6.)];
    let mut v = [[5., 5.], [55., 5.], [55., 35.], [5., 35.]]
        .map(|ort| {
            bohrung(
                ort,
                ("Synthetisches Gutachten G2", profil),
                Some([0.5, 0.1]),
            )
        })
        .to_vec();
    let rechteck = |a: f64, b: f64, c: f64, d: f64| vec![[a, b], [c, b], [c, d], [a, d]];
    v.extend([
        Vorgang::Baugrube(Bauschritt::GrubeAnlegen {
            name: "Keller".into(),
            bauwerk: rechteck(20., 14., 30., 22.),
            arbeitsraum: 0.6,
            sohle: 97.,
            ausladung: 0.5,
            phase: 1,
            seiten: vec![],
        }),
        fuellung(1, 2),
        Vorgang::Baugrube(Bauschritt::GrubeAnlegen {
            name: "Anbau".into(),
            bauwerk: rechteck(30., 15., 36., 20.),
            arbeitsraum: 0.6,
            sohle: 98.5,
            ausladung: 0.5,
            phase: 3,
            seiten: vec![Seitenangabe {
                kante: 4,
                art: Art::Bauwerk,
                text: "Außenwand Keller".into(),
                arbeitsraum: None,
            }],
        }),
        fuellung(2, 4),
        mengen(1, Klasse::Fels, 0., 113.5),
        mengen(1, Klasse::Boden, 0., 60.),
        mengen(2, Klasse::Boden, 169.92, 0.),
        mengen(4, Klasse::Boden, 20., 0.),
        Vorgang::Baugrube(Bauschritt::ZufuhrSetzen {
            phase: 4,
            menge: 5.,
        }),
    ]);
    v
}
