//! STR-13 · Fachakten und Eingaben beim Wechsel des PLAN-Modells. Es wird
//! nichts gerechnet und nichts still gelöscht.
use super::*;
use crate::plan::Bauteil;
use std::collections::BTreeSet;

pub const MAX_VORFASSUNGEN: usize = 4096;

/// Eingaben zu einem Bauteil, die das neue Modell nicht mehr trägt. Das
/// Bauteil ist entfallen, oder seine eigenen Angaben passen nicht mehr.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Vorfassung {
    /// Modellstand, zu dem die Eingaben gehören.
    pub revision: String,
    /// Fehlt im aktuellen Modell. Kommt das Bauteil zurück, sind diese
    /// Eingaben wieder der Ausgangspunkt.
    pub entfallen: bool,
    pub ebene: String,
    pub teil: Bauteil,
    pub koerper: Körper,
}

fn halten(s: &mut Stand, a: Archiv) {
    if !s.facharchiv.contains(&a) {
        s.facharchiv.push(a)
    }
}

/// Bindet die Fachakten an den Modellstand von `p`. `gleich` nennt Bauteile,
/// deren Körper unverändert übernommen wurden. Lässt sich eine Akte nicht
/// binden, geht sie vollständig ins Facharchiv. Von dort führt der
/// vorhandene Abgleich weiter. Liefert dazu Hinweise.
pub(crate) fn akten(
    neu: &mut Stand,
    alt: &System,
    p: &Plan,
    gleich: &BTreeSet<String>,
) -> Vec<String> {
    let mut hinweise = Vec::new();
    if let Some(alte) = neu.bewehrung.take() {
        let mut x = (*alte).clone();
        x.quelle = p.bezug.clone();
        match x.plan(p).and_then(|b| x.daten.pruefen(&b)) {
            Ok(()) => neu.bewehrung = Some(Arc::new(x)),
            Err(e) => {
                halten(neu, Archiv::Bewehrung(alte));
                hinweise.push(format!(
                    "Bewehrung · Entwurf im Facharchiv. Dort den Abgleich vorbereiten. {e}"
                ));
            }
        }
    }
    if let Some(alte) = neu.holzwerk.take() {
        let mut x = (*alte).clone();
        x.quelle = p.bezug.clone();
        let projekt = &mut x.daten.werk.projekt;
        for t in projekt.gruppen.iter_mut().flat_map(|g| &mut g.teile) {
            if !werkbezug_ok(t, alt) {
                continue;
            }
            // Der Revisionsname geht in den Prüfwert ein. Bei unverändertem
            // Körper wechselt nur er.
            if let Some(q) = t.tragwerk.as_mut().filter(|q| gleich.contains(&q.id)) {
                if let Some(k) = neu.system.teile.iter().find(|k| k.id == q.id) {
                    q.stand = holzstand(k, &neu.system);
                }
            }
        }
        let pruefen = |x: &Holz| x.plan(p).and_then(|b| x.daten.pruefen(&b));
        let mut ok = pruefen(&x);
        if ok.is_err() && x.daten.markierung.take().is_some() {
            // Die Markierung ist nur eine Auswahl in der Ansicht.
            ok = pruefen(&x);
        }
        match ok {
            Ok(()) => neu.holzwerk = Some(Arc::new(x)),
            Err(e) => {
                halten(neu, Archiv::Holzwerk(alte));
                hinweise.push(format!(
                    "Holzwerkplanung · Entwurf im Facharchiv. Dort den Abgleich vorbereiten. {e}"
                ));
            }
        }
    }
    hinweise
}
