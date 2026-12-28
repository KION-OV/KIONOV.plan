//! „Was hilft?“ Zu den Hinweisen der Fächer werden kleine Änderungen am
//! betroffenen Bauteil auf einer Kopie wirklich gerechnet. Gezeigt wird nur,
//! was hilft. Eine Gesamtnote über alle Fächer gibt es nicht.
use super::{
    schritt::zeichnung,
    vergleich::{Gesamtstand, Urteil, Vergleich},
    vorgang::{daemmdicke, Vorgang},
};
use crate::{
    detail::Book,
    kern::{Doc, Kind},
    mitrechnung::{Fach, Meldung, Stufe},
};
use std::cmp::Ordering;

/// Mehr Proben kosten Rechenzeit, ohne die Wahl leichter zu machen.
const HOECHSTENS: usize = 12;
const BREITEN: [f64; 3] = [-0.25, -0.5, 0.25];
const SCHMALSTES: f64 = 0.4;
/// Zulässige Dämmdicke in Millimetern wie im Wandaufbau.
const DAEMMUNG: (f64, f64) = (40., 260.);

/// Änderungen, die zu den Hinweisen passen, dringende Hinweise zuerst.
pub(crate) fn proben(doc: &Doc, book: &Book, g: &Gesamtstand) -> Vec<Vorgang> {
    let mut meldungen: Vec<(Fach, &Meldung)> = g.meldungen().collect();
    meldungen.sort_by(|a, b| b.1.stufe.cmp(&a.1.stufe));
    let mut v: Vec<Vorgang> = Vec::new();
    for (fach, m) in meldungen {
        let Some((geschoss, id)) = m.ort else { continue };
        let Some(teil) = zeichnung(doc, book, geschoss).and_then(|d| d.items.iter().find(|i| i.id == id)) else {
            continue;
        };
        let neu: Vec<Vorgang> = match teil.kind {
            Kind::Window => {
                let breite = teil.a.dist(teil.b);
                BREITEN
                    .iter()
                    .map(|d| ((breite + d) * 100.).round() / 100.)
                    .filter(|b| *b >= SCHMALSTES)
                    .map(|breite| Vorgang::Fensterbreite { geschoss, fenster: id, breite })
                    .collect()
            }
            Kind::Wall => {
                let Ok(dicke) = daemmdicke(doc, book, geschoss, id) else { continue };
                let schritte: &[f64] = match fach {
                    Fach::Energie | Fach::Raumluft => &[40., 80.],
                    Fach::Kosten => &[-40.],
                    Fach::Tragwerk => &[],
                };
                schritte
                    .iter()
                    .map(|d| dicke + d)
                    .filter(|d| (DAEMMUNG.0..=DAEMMUNG.1).contains(d))
                    .map(|dicke| Vorgang::Daemmung { geschoss, wand: id, dicke })
                    .collect()
            }
            _ => continue,
        };
        for n in neu {
            if v.len() < HOECHSTENS && !v.contains(&n) {
                v.push(n);
            }
        }
    }
    v
}

/// Erprobter Vorschlag mit seiner Wirkung in allen Fächern.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Rat {
    pub vorgang: Vorgang,
    pub vergleich: Vergleich,
    /// Hinweise, die mit dem Vorschlag wegfallen.
    pub erledigt: Vec<Meldung>,
    /// Größte Verbesserung in einem betroffenen Fach, bezogen auf den Wert davor.
    anteil: f64,
}
impl Rat {
    fn rang(&self) -> (Option<Stufe>, usize) {
        (self.erledigt.iter().map(|m| m.stufe).max(), self.erledigt.len())
    }
}

/// `None`, wenn die Änderung in keinem Fach mit Hinweis etwas verbessert.
pub(crate) fn bewerten(vorgang: Vorgang, heute: &Gesamtstand, probe: &Gesamtstand) -> Option<Rat> {
    let vergleich = Vergleich::neu(heute, probe);
    let betroffen: Vec<Fach> = heute.meldungen().map(|(f, _)| f).collect();
    let mut erledigt = Vec::new();
    let mut anteil = 0f64;
    for f in vergleich.faecher.iter().filter(|f| betroffen.contains(&f.fach) && f.grund.is_none()) {
        erledigt.extend(f.erledigt().into_iter().cloned());
        for w in f.werte.iter().filter(|w| w.urteil(f.fach) == Urteil::Besser) {
            if let (Some(a), Some(d)) = (w.vorher.filter(|a| *a != 0.), w.delta) {
                anteil = anteil.max((d / a).abs());
            }
        }
    }
    (anteil > 0. || !erledigt.is_empty()).then_some(Rat { vorgang, vergleich, erledigt, anteil })
}

/// Zuerst, was das schwerste Problem löst, dann nach Zahl der gelösten
/// Hinweise und Größe der Verbesserung.
pub(crate) fn ordnen(raete: &mut [Rat]) {
    raete.sort_by(|a, b| {
        b.rang().cmp(&a.rang()).then(b.anteil.partial_cmp(&a.anteil).unwrap_or(Ordering::Equal))
    });
}
