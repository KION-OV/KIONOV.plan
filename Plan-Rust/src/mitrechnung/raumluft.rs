//! LIVE-03 · Luftmengen und Heizlast je Raum, sobald Räume bestehen.
//!
//! Die Zahlen liefert der gemeinsame Überschlag in `energie::entwurf`.
use super::{
    energie::{
        einheit,
        entwurf::{Entwurf, Speicher, SPEICHER},
        guete, kennwert,
    },
    Abbruch, Fach, Kennwert, Meldung, Modellstand, Rechner, Stand, Stufe,
};

/// So viele Räume stehen in den Einzelheiten, der größte Bedarf zuerst.
const RAEUME: usize = 12;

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
    let mut werte: Vec<Kennwert> =
        [menge("Zuluft", e.mengen.zu), menge("Abluft", e.mengen.ab)].into_iter().flatten().collect();
    let mut offen = e.offen_luft.clone();
    // Ohne Raum steht in beiden Listen derselbe Satz.
    offen.extend(e.offen_waerme.iter().filter(|t| !e.offen_luft.contains(t)).cloned());
    let mut raeume: Vec<_> = e.raeume.iter().collect();
    raeume.sort_by(|a, b| b.bedarf.total_cmp(&a.bedarf));
    if !raeume.is_empty() {
        // Ohne Außentemperatur gibt es keine Heizlast, nur den Verlust je Grad.
        let name = if e.aussen.is_some() { "Heizlast" } else { "Wärmeverlust" };
        werte.push(kennwert(e, &format!("{name} Gebäude"), e.summe()));
        werte.extend(raeume.iter().take(RAEUME).map(|r| Kennwert {
            name: format!("{name} {}", r.name),
            wert: r.bedarf,
            einheit: einheit(e).into(),
        }));
        if raeume.len() > RAEUME {
            offen.push(format!(
                "{} weitere Räume stehen hier nicht. Alle Räume zeigt das Fenster „Heizlast“, sobald ihre Angaben eingetragen sind.",
                raeume.len() - RAEUME
            ));
        }
    }
    let mut annahmen = e.annahmen_luft.clone();
    annahmen.extend(e.annahmen_waerme.iter().cloned());
    let mut meldungen: Vec<Meldung> = (e.mengen.warnungen.iter())
        .map(|t| Meldung {
            stufe: Stufe::Warnung,
            text: t.clone(),
            rat: Some("Zu- und Abluft im Fenster „Luftmengen“ ausgleichen.".into()),
            ort: None,
        })
        .collect();
    if let Some(r) = raeume.first().filter(|r| raeume.len() > 1 && r.bedarf > 0.) {
        meldungen.push(Meldung {
            stufe: Stufe::Info,
            text: format!("Der Raum „{}“ braucht am meisten Heizleistung.", r.name),
            rat: None,
            ort: None,
        });
    }
    Stand { guete: guete(e, &werte, &annahmen), werte, annahmen, offen, meldungen }
}
