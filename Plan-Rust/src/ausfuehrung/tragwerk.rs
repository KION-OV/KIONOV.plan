//! PLN-06 · Bewehrungs- und Montagepläne.
//!
//! Stäbe, Holzteile und Anschlüsse kommen aus dem Tragwerksstand, Stützen,
//! Träger, Balken und Sparren aus dem Modell. Hier wird gezeichnet und gezählt,
//! nichts bemessen. Ohne Bewehrung zeigt das Blatt den Beton und sagt, dass es
//! kein Bewehrungsplan ist.
//!
//! | Modul | Aufgabe |
//! |---|---|
//! | [`fachstand`] | Fachangaben zum gezeigten Modell mit Zwischenspeicher |
//! | [`tabelle`] | Tabellen und Vermerke auf dem Blatt |
//! | [`stahl`] | Stäbe eines Bauteils nach Positionen, Mengen je Durchmesser |
//! | [`bewehrung`] | Bewehrungsplan |
//! | [`biegeliste`] | Biegeformen und Stahlmenge |
//! | [`stueck`] | Bauteile aus Holz und Stahl für die Montage |
//! | [`montage`] | Montageplan und Stückliste |
//! | [`muster`] | Synthetische Prüfstände für Tests und Prüfbilder |
//! | [`werkplan`] | Teile und Verbinder der Holzwerkplanung |
pub(crate) mod bewehrung;
pub(crate) mod biegeliste;
pub(crate) mod fachstand;
pub(crate) mod montage;
pub(crate) mod muster;
mod schnitt;
pub(crate) mod stahl;
pub(crate) mod stueck;
mod tabelle;
#[cfg(test)]
pub(crate) mod tests;
mod werkplan;

use super::{mass, stift, Stil};
use crate::{
    kern::Pt,
    planblatt::Drawing,
    planbuch::blattangaben::{Befund, Befundart, Blattangaben, Gruppe, Kette, Legende, Mass, Station},
};
use eframe::egui::{pos2, Pos2};

/// Zeilen einer Liste, die neben einer Zeichnung oder auf einem Listenblatt
/// Platz haben.
const ZEILEN: usize = 24;

/// Zeichnet eine Maßkette und meldet dem Blatt, was darin steht. `ab` ist die
/// Lage der ersten Station entlang `richtung` in Metern.
fn kette(d: &mut Drawing, a: &mut Blattangaben, stil: &Stil, k: mass::Kette, name: &str, richtung: Pt, ab: f64) {
    let Some(g) = k.zeichnen(d, stil) else { return };
    let orte = k.stationen();
    let null = orte[0];
    let ort = |i: usize| k.ort(stil, (orte[i] + orte[i + 1]) * 0.5);
    let wert = |z| mass::lesen(z, stil.schreibweise).map(|n| n as f64 / 1000.);
    a.ketten.push(Kette {
        name: name.into(),
        richtung,
        stationen: orte.iter().map(|s| Station { bei: ab + s - null, teile: Vec::new() }).collect(),
        masse: g.zahlen.iter().enumerate().map(|(i, z)| wert(z).map(|wert| Mass { wert, ort: ort(i) })).collect(),
        gesamt: None,
    });
}
/// Zeile der Legende für einen Strich.
fn strichlegende(schluessel: &str, text: &str, breite: f32, farbe: u32, art: stift::Strichart) -> Legende {
    let mut d = Drawing::default();
    stift::strecke(&mut d, pos2(0., 2.5), pos2(10., 2.5), art, breite, farbe);
    Legende::muster(Gruppe::Linie, schluessel, text, d)
}
/// Ein Vermerk hält das Blatt als Vorabzug, bis sein Grund entfällt.
fn befunde(a: &mut Blattangaben, saetze: &[String], ort: Pos2) {
    a.befunde.extend(saetze.iter().map(|s| Befund::neu(Befundart::Angabe, s.clone(), Some(ort), None)));
}
