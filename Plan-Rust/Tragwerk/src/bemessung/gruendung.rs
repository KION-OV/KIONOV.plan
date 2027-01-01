//! STR-08: Streifen- und Einzelfundamente, Bodenplatte, Pfähle und Stützwand.
//!
//! Die Suche stellt Kandidaten auf und liest das Urteil der vorhandenen
//! Nachweise. Bodenkennwerte, Sohlenhöhe, Wasserstand und Beiwerte stammen
//! ausschließlich aus der Gründung im Fachstand. Suchraster und Suchgrenzen
//! begrenzen nur die Rechnung. Sie sind keine Normwerte und keine Mindestmaße.
use super::{Angabe, Auftrag, Vorschlag};
use crate::{
    bilanz::Rolle,
    system::{Körper, R},
};

mod flach;
/// Prüfungen über alle Vorschläge. Aufruf nach der Suche im Bemessungslauf.
pub(crate) mod lage;
mod stelle;
#[cfg(test)]
mod tests;
mod weitere;

/// Nummern wie in `nachweisplan::BERICHTE`.
const FLACHGRUENDUNG: usize = 9;
const PFAHLGRUPPE: usize = 28;
const STUETZWAND: usize = 32;
const BETTUNG: usize = 40;

pub(crate) fn suchen(a: &Auftrag, teil: &Körper) -> R<Option<Vorschlag>> {
    if teil.rolle != Rolle::Tragend {
        return Ok(None);
    }
    if let Some(v) = &a.stand.system.stuetzwand {
        let (wand, sohle) = v.kennungen();
        if teil.id == wand || teil.id == sohle {
            return Ok(Some(weitere::stuetzwand(a, teil, v)));
        }
    }
    if teil.bettung.is_some() {
        return weitere::bodenplatte(a, teil).map(Some);
    }
    let Some(stelle) = stelle::Stelle::finden(a, teil) else {
        return Ok(None);
    };
    if stelle.knoten.is_empty() {
        let mut v=Vorschlag::offen(teil,FLACHGRUENDUNG,"Alle Lagerreaktionen sind bereits benachbarten Streifen zugeordnet. Gemeinsamen Gründungskörper prüfen.");
        v.offen.extend(stelle.offen);
        return Ok(Some(v));
    }
    if let Some(e) = &a.stand.pfahlgruppe {
        if let Some(g) = e.gruppen.iter().find(|g| stelle.trifft(&g.knoten)) {
            return Ok(Some(weitere::pfaehle(a, teil, e, g)));
        }
    }
    Ok(Some(flach::suchen(a, teil, &stelle)))
}

fn angabe(
    name: &str,
    vorher: Option<String>,
    nachher: String,
    einheit: &str,
    im_modell: bool,
) -> Angabe {
    Angabe {
        name: name.into(),
        vorher: vorher.unwrap_or_default(),
        nachher,
        einheit: einheit.into(),
        im_modell,
    }
}
fn mm(m: f64) -> String {
    format!("{:.0}", m * 1000.)
}
/// Jeder Text nur einmal, die Reihenfolge bleibt.
fn anfuegen(ziel: &mut Vec<String>, neu: impl IntoIterator<Item = String>) {
    for t in neu {
        if !ziel.contains(&t) {
            ziel.push(t);
        }
    }
}
