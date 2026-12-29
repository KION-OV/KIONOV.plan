//! Vorschlag für Zonen aus Räumen, Nutzung, Sollwert und Konditionierung.
//!
//! Die Regeln sind die des Überschlags (LIVE-03): Eine Angabe im Projekt geht
//! vor. Fehlt sie, entscheidet die Raumart aus Name und Nutzung. Der Vorschlag
//! fasst über Geschosse hinweg zusammen, unbeheizte Räume aber je Geschoss,
//! weil Keller und Spitzboden nicht dieselbe Luft haben.
use super::Konditionierung;
use crate::analyse::raumhuelle::Zonenbasis;
use crate::detail::Book;
use crate::mitrechnung::energie::annahmen::{Nutzung, INNEN};
use std::collections::BTreeMap;

/// Heizsollwert eines Raums mit Herkunft.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Sollwert {
    pub wert: f64,
    pub herkunft: String,
    /// Aus der Raumart abgeleitet und nicht im Projekt eingegeben.
    pub annahme: bool,
}

/// Was der Vorschlag über einen Raum weiß.
#[derive(Clone, Debug)]
pub(crate) struct Raumangabe {
    pub key: String,
    /// Bezeichnung ohne Geschoss.
    pub name: String,
    pub ix: usize,
    pub nutzung: Nutzung,
    pub unbeheizt: bool,
    pub soll: Sollwert,
}
pub(super) fn raumangaben(basis: &Zonenbasis, book: &Book) -> Vec<Raumangabe> {
    (basis.huelle.zonen.iter())
        .map(|z| {
            let (name, nutzung) = basis.raeume.get(&z.key).cloned().unwrap_or_default();
            let art = Nutzung::aus(&name, &nutzung);
            let eingaben = book.heizung.raeume.get(&z.key);
            let vermutet = eingaben.is_none() && art == Nutzung::Unbeheizt;
            let soll = match eingaben.and_then(|r| r.temperatur.as_ref()) {
                Some(k) => Sollwert { wert: k.wert, herkunft: k.stand(), annahme: false },
                None => {
                    let (wert, quelle) = art.temperatur().unwrap_or((INNEN, "wie Wohnräume, ohne eigenen Beleg"));
                    Sollwert { wert, herkunft: format!("Annahme · {quelle}"), annahme: true }
                }
            };
            Raumangabe {
                key: z.key.clone(),
                name,
                ix: z.ix,
                nutzung: art,
                unbeheizt: book.heizung.unbeheizt(&z.key) || basis.unbeheizt.contains(&z.key) || vermutet,
                soll,
            }
        })
        .collect()
}

/// Vorgeschlagene Zone mit den Positionen ihrer Räume.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Vorgabe {
    pub name: String,
    pub konditionierung: Konditionierung,
    pub raeume: Vec<usize>,
}

fn gruppe(n: Nutzung) -> (u8, &'static str) {
    match n {
        Nutzung::Bad => (1, "Bäder"),
        Nutzung::Buero => (2, "Büros und Gasträume"),
        Nutzung::Treppenhaus => (3, "Treppenhaus"),
        _ => (0, "Wohnen und Nebenräume"),
    }
}

/// Fasst die Räume zusammen, für die `frei` gilt.
pub(super) fn vorschlagen(book: &Book, raeume: &[Raumangabe], frei: impl Fn(&str) -> bool) -> Vec<Vorgabe> {
    // Gruppe, Sollwert in Zehntelgrad, Geschoss.
    let mut je: BTreeMap<(u8, i64, usize), Vec<usize>> = BTreeMap::new();
    let mut titel: BTreeMap<u8, (&str, usize)> = BTreeMap::new();
    for (i, r) in raeume.iter().enumerate().filter(|(_, r)| frei(&r.key)) {
        let schluessel = if r.unbeheizt {
            (9, 0, r.ix)
        } else {
            let (g, name) = gruppe(r.nutzung);
            titel.entry(g).or_insert((name, 0));
            (g, (r.soll.wert * 10.).round() as i64, 0)
        };
        je.entry(schluessel).or_default().push(i);
    }
    for (g, ..) in je.keys() {
        if let Some(t) = titel.get_mut(g) {
            t.1 += 1;
        }
    }
    (je.into_iter())
        .map(|((g, soll, ix), raeume)| match titel.get(&g) {
            Some((name, anzahl)) => Vorgabe {
                name: if *anzahl > 1 {
                    format!("{name} · {} °C", grad(soll as f64 / 10.))
                } else {
                    (*name).to_owned()
                },
                konditionierung: Konditionierung::Beheizt,
                raeume,
            },
            None => Vorgabe {
                name: format!("Unbeheizt · {}", book.level_name(ix)).chars().take(60).collect::<String>().trim().to_owned(),
                konditionierung: Konditionierung::Unbeheizt,
                raeume,
            },
        })
        .collect()
}

/// Temperatur ohne überflüssige Nachkommastelle.
pub(crate) fn grad(v: f64) -> String {
    let t = super::zahl(v, 1);
    t.strip_suffix(",0").map(str::to_owned).unwrap_or(t)
}
