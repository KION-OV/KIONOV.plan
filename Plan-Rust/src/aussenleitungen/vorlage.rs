//! Leitungspläne aus dem Grundstück. DXF und GeoJSON liest „Grundstück“ schon
//! ein, mit Bezugssystem und Prüfsumme. Hier kommt nur der Verlauf einer Linie
//! herüber. Höhen, Sparte und Stand des Plans trägt der Mensch nach.
use super::*;
use crate::grundstueck::umgebung::{Ebenenart, Form};

/// Eine eingelesene Linie in Koordinaten des Plans.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Vorlage {
    pub name: String,
    pub punkte: Vec<Pt>,
    /// Der Stand bleibt leer, wenn die Datei keinen nennt.
    pub quelle: Quelle,
}

/// Offene Linien, sobald das Grundstück eine Lage im Projekt hat.
pub(super) fn vorlagen(b: &Book) -> impl Iterator<Item = Vorlage> + '_ {
    let g = b.site.grundstueck.as_deref();
    let kontext = g.into_iter().flat_map(|g| &g.kontext).flat_map(|k| {
        k.linien.iter().enumerate().filter(|(_, l)| !l.geschlossen).map(move |(i, l)| {
            let name = format!("{} {}", l.art, i + 1);
            (name, &l.punkte, k.quelle.datei.as_str(), "")
        })
    });
    let ebenen = g
        .into_iter()
        .flat_map(|g| &g.ebenen)
        .filter(|e| e.art == Ebenenart::Vermessung)
        .flat_map(|e| {
            let linien = e.objekte.iter().filter(|o| o.form == Form::Linie);
            linien.map(move |o| (o.name.clone(), &o.punkte, e.quelle.as_str(), e.stand.as_str()))
        });
    let lage = g.and_then(|g| g.lage);
    kontext.chain(ebenen).filter(|x| (2..=MAX_PUNKTE).contains(&x.1.len())).filter_map(move |(name, p, titel, stand)| {
        let lage = lage?;
        Some(Vorlage {
            punkte: p.iter().map(|&p| lage.lokal(p)).collect(),
            quelle: Quelle {
                titel: titel.chars().take(80).collect(),
                stand: stand.into(),
                fundstelle: name.chars().take(80).collect(),
            },
            name,
        })
    })
}
