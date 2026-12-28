//! LAND-05 · Anschlüsse des synthetischen Hanghauses H1. Die Punkte stammen
//! aus dem Raster der Außenanlagen, siehe `Test/LAND-05/Handrechnung.md`.
use super::{
    vorgang::{Ecke, Vorgang},
    *,
};

pub(in super::super) const A: &str = "Gelände folgt";
pub(in super::super) const B: &str = "Gelände bleibt";

fn setze(name: &str, art: Art, punkte: &[&str], bauteil: Option<f64>) -> Vorgang {
    Vorgang::AnschlussSetzen {
        name: name.into(),
        anschluss: art,
        punkte: punkte.iter().map(|c| Ecke::Punkt((*c).into())).collect(),
        bauteil,
        kopplung: None,
        gefaelle: None,
    }
}
fn verbinde(von: &str, nach: &str) -> Vorgang {
    Vorgang::UebergangSetzen {
        von: von.into(),
        nach: nach.into(),
        hoechstens: None,
    }
}
/// Vorhandene Höhen koppeln, ohne das Gelände zu ändern. `keller` ist der
/// Kellerboden über dem EG aus den Geschosshöhen des Hauses.
pub(in super::super) fn anschluesse(keller: Option<f64>) -> Vec<Vorgang> {
    vec![
        setze("Straße Zufahrt", Art::Strasse, &["Z01", "Z02"], None),
        setze("Straße Zugang", Art::Strasse, &["Z05", "Z06"], None),
        setze(
            "Garagenhof",
            Art::Hof,
            &["Z11", "Z12", "Z42", "Z41"],
            Some(0.),
        ),
        setze("Hauseingang", Art::Eingang, &["Z35", "Z36"], Some(0.)),
        setze(
            "Lichtschacht Nord",
            Art::Lichtschacht,
            &["Z34", "Z33", "Z23", "Z24"],
            Some(-0.10),
        ),
        setze(
            "Terrasse",
            Art::Terrasse,
            &["Z57", "Z58", "Z68", "Z67"],
            Some(0.),
        ),
        setze("Keller Gartenseite", Art::Keller, &["Z53", "Z54"], keller),
        verbinde("Straße Zufahrt", "Garagenhof"),
        verbinde("Straße Zugang", "Hauseingang"),
    ]
}
/// Eingang 30 cm höher in zwei Varianten.
pub(in super::super) fn varianten() -> Vec<Vorgang> {
    let neu = |name: &str| Vorgang::VarianteAnlegen {
        name: name.into(),
        vorlage: Some("Ausgang".into()),
    };
    let heben = |folgen| Vorgang::EgHeben {
        variante: None,
        dz: 0.3,
        folgen,
    };
    vec![
        neu(A),
        heben(None),
        neu(B),
        heben(Some(vec!["Garagenhof".into()])),
    ]
}
