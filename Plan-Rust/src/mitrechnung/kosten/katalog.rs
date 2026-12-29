//! Anschluss an das Richtpreisverzeichnis aus [`crate::richtpreise`]. Das
//! Verzeichnis selbst, seine Ausgaben und die Suche liegen dort.
use super::Preis;
use crate::{
    detail::Book,
    mitrechnung::mengenliste::Einheit,
    richtpreise::{Bezug, Frage, Mass, Position, Sprache},
};
use std::sync::Arc;

pub(crate) use crate::richtpreise::Katalog;

/// Verzeichnis, mit dem dieses Projekt rechnet. Ohne Verzeichnis bleiben
/// Preise offen, eigene Preise gelten trotzdem.
pub(crate) fn fuer(b: &Book) -> Option<Arc<Katalog>> {
    b.richtpreise.stand().katalog().cloned()
}
/// Kurze Quelle am Preis.
pub(super) fn quelle(k: &Katalog) -> String {
    format!("{}, Richtpreisverzeichnis {}", k.kopf.herausgeber, k.kopf.ausgabe.text())
}
/// Aus dem Kodex eines Vorschlags oder Auftrags wird der Bezug, der im
/// Projekt steht und eine neue Ausgabe übersteht.
pub(super) fn bezug(k: Option<&Katalog>, kodex: &str) -> Result<Bezug, String> {
    let k = k.ok_or(
        "Das Richtpreisverzeichnis fehlt. Unter „Richtpreise“ laden oder einen eigenen Preis eintragen.",
    )?;
    match k.position(kodex) {
        Some(p) => Ok(k.bezug(p)),
        None => Err(unbekannt(k, kodex)),
    }
}
fn unbekannt(k: &Katalog, kodex: &str) -> String {
    format!("Die Position {kodex} steht nicht im Richtpreisverzeichnis {}.", k.kopf.ausgabe.text())
}
fn satz((was, hilft): (&str, &str)) -> String {
    format!("{was} {hilft}")
}

/// Euro je `einheit` und ein Hinweis, falls die Position zu prüfen ist.
/// `Err` nennt den Grund für einen fehlenden Preis.
pub(super) fn preis(
    k: &Katalog,
    p: &Preis,
    einheit: Einheit,
    dicke: Option<f64>,
) -> Result<(f64, Option<String>), String> {
    let (position, hinweis) = match p {
        Preis::Kodex(s) => (k.position(s).ok_or_else(|| unbekannt(k, s))?, None),
        Preis::Position(b) => {
            let a = k.aufloesen(b);
            let hinweis = a.hinweis().map(satz);
            match a.position() {
                Some(p) => (p, hinweis),
                None => return Err(hinweis.unwrap_or_else(|| unbekannt(k, &b.stamm))),
            }
        }
        Preis::Eigen(_) => return Err("Ein eigener Preis steht nicht im Verzeichnis.".into()),
    };
    let e = k.preis(position, einheit, dicke).map_err(|e| satz(e.text()))?;
    Ok((e.euro, hinweis))
}

/// Einheit, in der eine Position abgerechnet wird. `None` bei Einheiten, die
/// sich aus dem Modell nicht ergeben, etwa Stunden.
fn einheit(m: Mass) -> Option<Einheit> {
    Some(match m {
        Mass::Stueck => Einheit::Stueck,
        Mass::Meter | Mass::Kilometer => Einheit::Meter,
        Mass::Quadratmeter | Mass::QuadratmeterJeZentimeter => Einheit::Quadratmeter,
        Mass::Kubikmeter | Mass::Kubikdezimeter => Einheit::Kubikmeter,
        Mass::Kilogramm | Mass::Tonne => Einheit::Kilogramm,
        Mass::Stunde | Mass::Pauschale | Mass::Prozent | Mass::Andere => return None,
    })
}

/// Treffer der Suche für ein Bauteil.
pub(super) struct Treffer {
    /// Kodex ohne Jahrespräfix.
    pub kodex: String,
    pub text: String,
    pub einheit: Option<Einheit>,
    pub preis: Result<f64, String>,
}
/// Positionen in der Einheit des Bauteils zuerst, danach die übrigen.
pub(super) fn suche(k: &Katalog, text: &str, fuer: (Einheit, Option<f64>), hoechstens: usize) -> Vec<Treffer> {
    let frage = Frage { text: text.into(), fuer: Some(fuer), ..Default::default() };
    let mut liste: Vec<&Position> = k.suche(&frage).into_iter().take(hoechstens).collect();
    if liste.len() < hoechstens {
        for p in k.suche(&Frage { fuer: None, ..frage }) {
            if liste.len() == hoechstens {
                break;
            }
            if !liste.iter().any(|x| x.kodex == p.kodex) {
                liste.push(p);
            }
        }
    }
    let treffer = |p: &Position| {
        let einheit = einheit(k.mass(p));
        Treffer {
            kodex: p.stamm().to_owned(),
            text: k.kurztext(p, Sprache::Deutsch),
            einheit,
            preis: match einheit {
                Some(e) => k.preis(p, e, fuer.1).map(|e| e.euro).map_err(|e| satz(e.text())),
                None => Err("Diese Einheit lässt sich nicht aus dem Modell ermitteln.".into()),
            },
        }
    };
    liste.into_iter().map(treffer).collect()
}
