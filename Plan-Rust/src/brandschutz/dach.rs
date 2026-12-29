//! BIM-47 · Einbauten in der Grenze zum Dach.
//!
//! Lichtkuppel, Dachausstieg, Lüfter und Dachfenster schließen ihre Öffnung mit
//! einem eigenen Bauteil. Sie zählen deshalb wie Fenster in einer Wand: Ihre
//! Fläche geht von der Dachfläche ab, und sie erhalten einen eigenen Beleg.
//! Liegt eine Dachplatte über dem obersten Geschoss, zählt nur, was auch diese
//! Platte öffnet. Den Schornstein führt BIM-37 als Öffnung der Decke.
use super::formen::{self, Formen};
use super::teile::{Grenzen, Seite};
use crate::detail::Book;
use std::collections::{BTreeMap, BTreeSet};

/// Anteil eines Einbaus an einem Deckenfeld.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Dacheinbau {
    pub key: String,
    pub name: String,
    /// Lüfter und Kamin nehmen Leitungen auf, die Öffnung ist ihr Durchbruch.
    pub durchbruch: bool,
    pub formen: Formen,
}

/// Einbauten über dem obersten Geschoss mit ihrer Öffnung.
pub(super) fn einbauten(book: &Book) -> Vec<Dacheinbau> {
    let platte = book.house.as_ref().is_some_and(|h| h.roof.depth() > 0.);
    let oben = book.house.as_ref().map_or(0, |h| h.levels.len().saturating_sub(1));
    crate::dacheinbau::auswerten(book)
        .into_iter()
        .filter(|s| s.gueltig() && !s.gefuehrt && s.ebene == Some(oben) && (!platte || s.platte.is_some()))
        .map(|s| Dacheinbau {
            key: format!("dacheinbau/{}", s.einbau.id),
            durchbruch: s.einbau.art.lotrecht(),
            formen: formen::aus(&s.umriss),
            name: s.einbau.name,
        })
        .collect()
}

/// Einbauten ohne vollständigen Beleg und Einbauten über zwei Abschnitten.
pub(super) fn hinweise(book: &Book, g: &Grenzen) -> Vec<String> {
    let mut je_einbau: BTreeMap<&str, (&str, f64, BTreeSet<Seite>)> = BTreeMap::new();
    for d in &g.decken {
        for e in &d.einbauten {
            let x = je_einbau.entry(e.key.as_str()).or_insert_with(|| (e.name.as_str(), 0., BTreeSet::new()));
            x.1 += formen::flaeche(&e.formen);
            x.2.insert(d.paar[0]);
        }
    }
    let mut out = Vec::new();
    for (key, (name, flaeche, seiten)) in je_einbau {
        let namen: Vec<_> = seiten.iter().map(|s| s.titel()).collect();
        let ueber = namen.join(" und ");
        if !book.brandschutz.angaben.get(key).is_some_and(|a| a.belegt()) {
            out.push(format!(
                "{name} öffnet das Dach über {ueber} auf {} m². Anforderung und Feuerwiderstand sind nicht vollständig belegt.",
                super::ansicht::zahl(flaeche, 2)
            ));
        }
        if seiten.len() > 1 {
            out.push(format!("{name} liegt über {ueber}. Die Trennung der Abschnitte endet unter dieser Öffnung."));
        }
    }
    out
}
