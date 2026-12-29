//! LIVE-03 · Luftmengen, sobald Räume bestehen.
//!
//! Die Zahlen liefert der gemeinsame Überschlag in `energie::entwurf`.
//! Wärmeverluste und Heizlast stehen im Fach Energie (BIM-47).
use super::{
    energie::entwurf::{Entwurf, Speicher, SPEICHER},
    Abbruch, Fach, Guete, Kennwert, Meldung, Modellstand, Rechner, Stand, Stufe,
};

pub(crate) struct Raumluft;

impl Rechner for Raumluft {
    fn fach(&self) -> Fach {
        Fach::Raumluft
    }
    fn rechne(&self, m: &Modellstand, abbruch: &Abbruch) -> Result<Option<Stand>, String> {
        rechne(&SPEICHER, m, abbruch)
    }
}
pub(super) fn rechne(s: &Speicher, m: &Modellstand, abbruch: &Abbruch) -> Result<Option<Stand>, String> {
    Ok(s.hole(m, abbruch)?.map(|e| stand(&e)))
}

fn stand(e: &Entwurf) -> Stand {
    let menge = |name: &str, wert: Option<f64>| {
        Some(Kennwert { name: name.into(), wert: wert?, einheit: "m³/h".into() })
    };
    let werte: Vec<Kennwert> =
        [menge("Zuluft", e.mengen.zu), menge("Abluft", e.mengen.ab)].into_iter().flatten().collect();
    let guete = match (werte.is_empty(), e.annahmen_luft.is_empty()) {
        (true, _) => Guete::Offen,
        (_, true) => Guete::Gerechnet,
        _ => Guete::Ueberschlag,
    };
    let meldungen: Vec<Meldung> = (e.mengen.warnungen.iter())
        .map(|t| Meldung {
            stufe: Stufe::Warnung,
            text: t.clone(),
            rat: Some("Zu- und Abluft im Fenster „Luftmengen“ ausgleichen.".into()),
            ort: None,
        })
        .collect();
    Stand { guete, werte, annahmen: e.annahmen_luft.clone(), offen: e.offen_luft.clone(), meldungen, ..Default::default() }
}
