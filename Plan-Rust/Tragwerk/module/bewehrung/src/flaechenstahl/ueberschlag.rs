//! LIVE-02 · Zugang für den Überschlag beim Zeichnen.
//!
//! Gerechnet wird mit [`vorbemessen`] und den deutschen Regeln. Beton, Stahl,
//! Deckung und Stäbe sind feste Startannahmen. Es entsteht nie ein Nachweis
//! und kein bestätigter Stand.
use super::*;

/// Startannahmen als Text für die Oberfläche.
pub const ANNAHME: &str = "Beton C25/30 und Betonstahl B500, Deckung 2 cm, je Lage ein Stab Ø 10 mm alle 10 cm · übliche Werte für Innenräume, im Projekt festzulegen";
pub const NORM: &str = "DIN EN 1992-1-1:2011-01 mit NA:2013-04";
/// Abstand der äußeren Stabachse vom Rand in mm.
pub const RAND_MM: f64 = DECKUNG + STAB / 2.;
const FCK: f64 = 25.;
const DECKUNG: f64 = 20.;
const STAB: f64 = 10.;
const TEILUNG: f64 = 100.;
const REGION: &str = "Überschlag";

/// Schnittgrößen wie in [`Last::werte`], Biegung positiv mit Zug unten.
pub type Satz = [f64; 8];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bedarf {
    /// Nötiger Stahl je Satz in mm²/m, unten x, unten y, oben x, oben y.
    /// `None`, wenn der Querschnitt die Kräfte nicht aufnimmt.
    pub stahl: Vec<Option<[f64; 4]>>,
    /// Größter Anteil des nötigen am angenommenen Stahl.
    pub biegung: f64,
    /// VEd / VRd,c ohne Schubbewehrung.
    pub querkraft: f64,
}

fn vorlage(aussen_y: bool) -> Eingabe {
    let mut v = Eingabe {
        rand_mm: DECKUNG,
        stab_mm: [STAB; 4],
        teilung_mm: [TEILUNG; 4],
        deckung_mm: [DECKUNG; 2],
        aussen_y: [aussen_y; 2],
        fck: FCK,
        fctm: 2.6,
        fct_eff: 2.6,
        ecm: 31000.,
        eps_ud: 25.,
        korndurchmesser: 16.,
        c_soll: DECKUNG,
        exposition: "XC1".into(),
        w_max: 0.4,
        phi_eff: 2.,
        ..Eingabe::default()
    };
    v.zuordnen("DE", REGION);
    // Texte erst nach dem Zuordnen, ein Ortswechsel leert sie.
    v.norm = NORM.into();
    v.quelle = ANNAHME.into();
    v.nachweis = "Überschlag beim Zeichnen. Kein Nachweis.".into();
    v.zwang = "Zwang ist im Überschlag nicht berücksichtigt.".into();
    v.verankerung = "Annahme: Stäbe laufen über den Schnitt hinaus.".into();
    v
}

/// Prüft eine Stahlbetondecke der Dicke `h_mm` für die übergebenen Schnitte.
/// `aussen_y` legt die y-Stäbe nach außen.
pub fn decke(h_mm: f64, aussen_y: bool, saetze: &[Satz]) -> Result<Bedarf, String> {
    let lasten: Vec<_> = saetze
        .iter()
        .enumerate()
        .map(|(element, &werte)| Last {
            fall: "Überschlag".into(),
            art: GZT.into(),
            element,
            werte,
            feld: None,
        })
        .collect();
    let e = vorbemessen(
        &vorlage(aussen_y),
        h_mm,
        "DE",
        REGION,
        &lasten,
        [Some(TEILUNG); 4],
    )?;
    let mut b = Bedarf {
        stahl: (0..saetze.len())
            .map(|i| e.je_element.get(&i).copied())
            .collect(),
        ..Default::default()
    };
    for (name, wert, _) in e.massgebend() {
        if name.ends_with("Stahlfläche") {
            b.biegung = b.biegung.max(wert);
        } else if name.contains("Querkraft") {
            b.querkraft = b.querkraft.max(wert);
        }
    }
    Ok(b)
}

/// Zulässiges l/d nach 7.4.2 mit dem nationalen Höchstwert 35 · K.
/// `stahl` in mm²/m, `d` in mm. Ohne Stahlbedarf gilt der Höchstwert.
pub fn grenzschlankheit(k: f64, stahl: f64, d: f64) -> f64 {
    let hoechst = 35. * k;
    if stahl <= 0. || d <= 0. {
        return hoechst;
    }
    hoechst.min(crate::plattenverformung::grundwert(
        k,
        FCK,
        stahl / (1000. * d),
        0.,
    ))
}
