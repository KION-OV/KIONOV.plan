//! Heutiges Leistungsverzeichnis gegen einen festgehaltenen Stand.
//! Verglichen wird je Bauteil. Eine offene Menge macht die Differenz offen und
//! zählt nie als null.
use super::angaben::{Stand, Standteil};
use super::{Ansatz, Gewerk, Position, Verzeichnis};
use crate::{detail::Book, mitrechnung::mengenliste::Einheit};
use std::collections::{BTreeMap, BTreeSet};

/// Kleinere Unterschiede stammen vom Runden im Stand.
const GLEICH: f64 = 5e-6;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Art {
    Geaendert,
    Neu,
    Entfallen,
}
impl Art {
    pub fn titel(self) -> &'static str {
        match self {
            Self::Geaendert => "geändert",
            Self::Neu => "neu",
            Self::Entfallen => "entfallen",
        }
    }
}

/// Unterschied an einem Bauteil.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Teil {
    pub teil: String,
    pub name: String,
    pub geschoss: String,
    pub art: Art,
    /// Menge im Stand und heute. `None`, wenn sie offen ist oder das Bauteil
    /// auf dieser Seite fehlt, siehe `art`.
    pub alt: Option<f64>,
    pub neu: Option<f64>,
}
impl Teil {
    /// Mehrmenge. `None`, wenn eine Seite offen ist.
    pub fn mehr(&self) -> Option<f64> {
        match self.art {
            Art::Neu => self.neu,
            Art::Entfallen => self.alt.map(|m| -m),
            Art::Geaendert => self.neu.zip(self.alt).map(|(n, a)| n - a),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Unterschied {
    pub schluessel: String,
    pub gewerk: Gewerk,
    /// Nummer heute. Eine entfallene Position hat keine mehr.
    pub nummer: Option<String>,
    pub kurztext: String,
    pub einheit: Einheit,
    pub art: Art,
    /// Summen der bekannten Mengen.
    pub alt: Option<f64>,
    pub neu: Option<f64>,
    /// `None`, sobald ein geändertes Bauteil eine offene Menge hat.
    pub mehr: Option<f64>,
    /// Mehrmenge zum heutigen Einheitspreis.
    pub cent: Option<i64>,
    /// Text oder Gewerk im Stand, wenn sie heute anders sind.
    pub hinweise: Vec<String>,
    pub teile: Vec<Teil>,
}

pub(crate) fn vergleichen(s: &Stand, v: &Verzeichnis, book: &Book) -> Vec<Unterschied> {
    let alt: BTreeMap<&str, _> = s.positionen.iter().map(|p| (p.schluessel.as_str(), p)).collect();
    let mut out = Vec::new();
    for p in &v.positionen {
        let vorher = alt.get(p.schluessel.as_str());
        let leer = BTreeMap::new();
        let teile = teile(vorher.map_or(&leer, |a| &a.teile), &p.ansaetze, book);
        let mut hinweise = Vec::new();
        if let Some(a) = vorher {
            if a.kurztext != p.kurztext {
                hinweise.push(format!("Text im Stand: {}", a.kurztext));
            }
            if a.gewerk != p.gewerk {
                hinweise.push(format!("Gewerk im Stand: {}", a.gewerk.titel()));
            }
        }
        if vorher.is_some() && teile.is_empty() && hinweise.is_empty() {
            continue;
        }
        let mehr = summe_mehr(&teile);
        out.push(Unterschied {
            schluessel: p.schluessel.clone(),
            gewerk: p.gewerk,
            nummer: Some(p.nummer.clone()),
            kurztext: p.kurztext.clone(),
            einheit: p.einheit,
            art: if vorher.is_some() { Art::Geaendert } else { Art::Neu },
            alt: vorher.and_then(|a| bekannt(a.teile.values().map(|t| t.menge))),
            neu: p.menge,
            mehr,
            cent: betrag(mehr, p),
            hinweise,
            teile,
        });
    }
    let heute: BTreeSet<&str> = v.positionen.iter().map(|p| p.schluessel.as_str()).collect();
    for a in s.positionen.iter().filter(|a| !heute.contains(a.schluessel.as_str())) {
        let teile = teile(&a.teile, &[], book);
        out.push(Unterschied {
            schluessel: a.schluessel.clone(),
            gewerk: a.gewerk,
            nummer: None,
            kurztext: a.kurztext.clone(),
            einheit: a.einheit,
            art: Art::Entfallen,
            alt: bekannt(a.teile.values().map(|t| t.menge)),
            neu: None,
            mehr: summe_mehr(&teile),
            cent: None,
            hinweise: Vec::new(),
            teile,
        });
    }
    out.sort_by_cached_key(|u| (u.gewerk, u.nummer.is_none(), u.nummer.clone(), u.schluessel.clone()));
    out
}

fn bekannt(mengen: impl Iterator<Item = Option<f64>>) -> Option<f64> {
    mengen.flatten().fold(None, |s, m| Some(s.unwrap_or(0.) + m))
}
/// Summe aller Mehrmengen. Fehlt eine, bleibt die Summe offen.
fn summe_mehr(teile: &[Teil]) -> Option<f64> {
    teile.iter().map(Teil::mehr).try_fold(0., |s, m| m.map(|m| s + m))
}
fn betrag(mehr: Option<f64>, p: &Position) -> Option<i64> {
    mehr.zip(p.preis).map(|(m, preis)| (m * preis * 100.).round() as i64)
}

/// Nur Bauteile mit einem Unterschied.
fn teile(alt: &BTreeMap<String, Standteil>, neu: &[Ansatz], book: &Book) -> Vec<Teil> {
    let mut out = Vec::new();
    for a in neu {
        let vorher = alt.get(&a.teil);
        let heute = a.menge.wert;
        let gleich = vorher.is_some_and(|v| match (v.menge, heute) {
            (Some(x), Some(y)) => (x - y).abs() <= GLEICH,
            (x, y) => x == y,
        });
        if !gleich {
            out.push(Teil {
                teil: a.teil.clone(),
                name: a.bezeichnung.clone(),
                geschoss: book.level_name(a.geschoss),
                art: if vorher.is_some() { Art::Geaendert } else { Art::Neu },
                alt: vorher.and_then(|v| v.menge),
                neu: heute,
            });
        }
    }
    for (k, v) in alt.iter().filter(|(k, _)| !neu.iter().any(|a| a.teil == **k)) {
        out.push(Teil {
            teil: k.clone(),
            name: v.name.clone(),
            geschoss: v.geschoss.clone(),
            art: Art::Entfallen,
            alt: v.menge,
            neu: None,
        });
    }
    out
}
