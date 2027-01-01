//! PLN-06 · Bewehrung und Werkplanung eines gesicherten Tragwerksstands für
//! die Ausführungspläne, ohne Fenster und ohne neue Rechnung.
//!
//! Gelesen wird nur, was zum gezeigten Modell gehört. Hat sich das Modell für
//! das Tragwerk geändert, bleibt der Auszug leer und nennt den Grund.
use super::{lesen, zugehoerig, Umfang};
use crate::{
    entwurf::Stand,
    module::werkbezug_ok,
    plan::Plan,
    system::R,
    Abbild,
};
use bewehrung::{schnittstelle::Hinweis, Angaben, Bereich, Bewehrung};
use holzwerk::werkbild::Werkbild;
use std::sync::atomic::AtomicBool;

/// Bearbeiteter Anschluss am Ende eines Stabs.
#[derive(Clone, Debug, PartialEq)]
pub struct Anschluss {
    /// PLAN-Kennung des Bauteils.
    pub bauteil: String,
    /// 0 am Anfang der Stabachse, 1 am Ende.
    pub ende: usize,
    pub text: String,
}

/// Fachangaben eines Tragwerksstands für genau ein Modell.
#[derive(Clone, Debug, Default)]
pub struct Fachauszug {
    /// Grund, warum der Stand nicht zum gezeigten Modell gehört.
    pub veraltet: Option<String>,
    /// Das Gesamtsystem ist für diesen Stand bestätigt.
    pub bestaetigt: bool,
    /// `None` ohne Bewehrungsentwurf.
    pub bewehrung: Option<Bewehrung>,
    pub angaben: Vec<Angaben>,
    /// `None` ohne Werkplanung.
    pub werkbild: Option<Werkbild>,
    pub anschluesse: Vec<Anschluss>,
    /// Fächer, die sich nicht lesen ließen, mit Grund.
    pub offen: Vec<String>,
}

/// Bewehrung zum Stand `s`. Ist das Gesamtsystem nicht bestätigt oder gehört
/// ein Bereich zu einem anderen Rechenstand, fehlen dessen Stäbe und ein
/// Hinweis nennt den Grund.
pub(in crate::app) fn bewehrung(p: &Plan, s: &Stand) -> R<Option<Bewehrung>> {
    let Some(akte) = &s.bewehrung else {
        return Ok(None);
    };
    let lauf = s.system.stand(p);
    let mut b = akte.daten.bewehrung(&akte.plan(p)?, &lauf);
    let hinweis = |text: String| Hinweis {
        bauteil: None,
        text,
    };
    if s.system.bestaetigt != lauf {
        b.staebe.clear();
        b.hinweise.push(hinweis(
            "Das Gesamtsystem ist für diesen Stand nicht bestätigt.".into(),
        ));
        return Ok(Some(b));
    }
    for bereich in Bereich::ALLE {
        if !akte.passt_zu(s, p, bereich) {
            b.staebe.retain(|t| t.bereich != bereich);
            b.hinweise.push(hinweis(format!(
                "{} gehört zu einem anderen Rechenstand.",
                bereich.titel()
            )));
        }
    }
    Ok(Some(b))
}

/// Liest die Fachangaben von `daten` für das Modell `bild`.
pub fn fachauszug(daten: &[u8], bild: &Abbild, stop: &AtomicBool) -> Result<Fachauszug, String> {
    am_modell(daten, &Plan::lesen(bild, stop)?)
}

pub(super) fn am_modell(daten: &[u8], neu: &Plan) -> R<Fachauszug> {
    let (mut p, s) = lesen(daten)?;
    zugehoerig(&p, neu)?;
    let umfang = Umfang::aus(&s, &p);
    if umfang.wert(&p) != umfang.wert(neu) {
        return Ok(Fachauszug {
            veraltet: Some(
                "Das Modell hat sich seit dem Tragwerksstand geändert. Tragwerk abgleichen und Bewehrung neu zuordnen."
                    .into(),
            ),
            ..Default::default()
        });
    }
    // Wie beim Öffnen: Die Fachmodule lesen das heutige Modell, fachlich gilt
    // der Bezug des Tragwerksstands.
    let gelesen = neu.gelesen.as_ref().unwrap_or(&neu.bezug);
    p.gelesen = (*gelesen != p.bezug).then(|| gelesen.clone());
    p.bild = neu.bild.clone();

    let mut a = Fachauszug {
        bestaetigt: !s.system.bestaetigt.is_empty() && s.system.bestaetigt == s.system.stand(&p),
        ..Default::default()
    };
    match bewehrung(&p, &s) {
        Ok(b) => a.bewehrung = b,
        Err(e) => a.offen.push(format!("Bewehrung · {e}")),
    }
    if let (Some(_), Some(akte)) = (&a.bewehrung, &s.bewehrung) {
        a.angaben = akte.daten.angaben();
    }
    if let Some(h) = &s.holzwerk {
        match h.plan(&p) {
            Ok(q) => a.werkbild = Some(h.daten.werkbild(&q, |t| werkbezug_ok(t, &s.system))),
            Err(e) => a.offen.push(format!("Holzwerkplanung · {e}")),
        }
    }
    a.anschluesse = s
        .holzanschluss
        .values()
        .map(|e| e.fuer_plan())
        .chain(s.stahlanschluss.values().map(|e| e.fuer_plan()))
        .collect();
    Ok(a)
}

#[cfg(test)]
mod tests {
    use super::super::tests::{lauf, mit_fachakten, Haus, WAND};
    use super::*;

    #[test]
    fn auszug_gilt_nur_fuer_das_eigene_modell() {
        let h = Haus::neu();
        let daten = mit_fachakten(&h).stand().unwrap();
        let a = fachauszug(&daten, &h.bild(), &lauf()).unwrap();
        assert!(a.veraltet.is_none() && a.bestaetigt && a.offen.is_empty());
        assert!(a.bewehrung.unwrap().staebe.is_empty());
        assert!(a.werkbild.unwrap().gruppen.is_empty());
        // Eine Maßkette ändert das Tragwerk nicht.
        let mass = Haus::neu().mass().bild();
        let a = fachauszug(&daten, &mass, &lauf()).unwrap();
        assert!(a.veraltet.is_none() && a.bestaetigt && a.bewehrung.is_some());
        // Eine dickere Wand schon.
        let dick = Haus::neu().dicke(WAND, 0.5).bild();
        let a = fachauszug(&daten, &dick, &lauf()).unwrap();
        assert!(a.veraltet.is_some() && !a.bestaetigt);
        assert!(a.bewehrung.is_none() && a.werkbild.is_none());
    }
}
