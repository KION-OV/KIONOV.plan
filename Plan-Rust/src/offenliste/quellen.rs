//! Verzeichnis der Quellen. Eine Quelle übersetzt das Ergebnis einer
//! vorhandenen Fachprüfung in [`Angabe`]n. Sie enthält selbst keine Fachregel.
//!
//! So kommt ein Fachmodul dazu:
//!
//! 1. Eine `static … : Quelle` mit Name, zusätzlich gelesenen Feldern und einer
//!    Funktion anlegen und in [`QUELLEN`] eintragen.
//! 2. Je nötiger Angabe eine [`Angabe`] melden, auch wenn sie erledigt ist. Nur
//!    so stimmt der Anteil.
//! 3. Der Schlüssel nennt das Bauteil über seine dauerhafte Kennung und die
//!    Angabe, nie einen Messwert oder eine laufende Nummer.
use super::{Angabe, Lage, Ziel};
use crate::{
    ausfuehrung::kennung::Verzeichnis,
    detail::Book,
    kern::{Doc, Item, Kind},
    mitrechnung::Abbruch,
};
use std::cell::OnceCell;

mod ausbau;
mod bauwerk;
mod fachbauteile;
mod kosten;
mod tragwerk;

pub(super) use kosten::rechnen as kosten;

/// Alles, was eine Quelle lesen darf.
pub(crate) struct Kontext<'a> {
    pub doc: &'a Doc,
    pub book: &'a Book,
    pub abbruch: &'a Abbruch,
    verzeichnis: OnceCell<Verzeichnis>,
}
impl<'a> Kontext<'a> {
    pub fn neu(doc: &'a Doc, book: &'a Book, abbruch: &'a Abbruch) -> Self {
        Self { doc, book, abbruch, verzeichnis: OnceCell::new() }
    }
    pub fn ebenen(&self) -> usize {
        self.book.house.as_ref().map_or(1, |h| h.levels.len())
    }
    pub fn plan(&self, ix: usize) -> &'a Doc {
        self.book.house.as_ref().map_or(self.doc, |h| h.doc(self.doc, ix))
    }
    /// Alle Aufbauten des Projekts, je Lauf einmal gelesen.
    pub fn verzeichnis(&self) -> &Verzeichnis {
        self.verzeichnis.get_or_init(|| Verzeichnis::lesen(self.doc, self.book))
    }
    fn teile(&self, ix: usize, art: impl Fn(Kind) -> bool + 'a) -> impl Iterator<Item = &'a Item> + 'a {
        self.plan(ix).items.iter().filter(move |i| art(i.kind))
    }
    fn waende(&self, ix: usize) -> impl Iterator<Item = &'a Item> + 'a {
        self.teile(ix, |k| k == Kind::Wall)
    }
    fn oeffnungen(&self, ix: usize) -> impl Iterator<Item = &'a Item> + 'a {
        self.teile(ix, Kind::is_opening)
    }
    /// Geschoss eines Bauteils, das es im Modell noch gibt.
    fn ebene_von(&self, id: u32) -> Option<usize> {
        (0..self.ebenen()).find(|ix| self.plan(*ix).items.iter().any(|i| i.id == id))
    }
}

pub(crate) enum Art {
    /// Liest nur den Grundriss des genannten Geschosses und Projektangaben.
    /// Ändert sich ein anderes Geschoss, bleibt das Ergebnis stehen.
    Geschoss(fn(&Kontext<'_>, usize, &mut Vec<Angabe>)),
    Projekt(fn(&Kontext<'_>, &mut Vec<Angabe>)),
    /// Rechnet mit dem Mengenspeicher von KOS-02.
    Kosten,
}
pub(crate) struct Quelle {
    pub name: &'static str,
    /// Felder aus [`super::rechnen::NEBEN`], die diese Quelle trotzdem liest.
    pub liest_auch: &'static [&'static str],
    pub art: Art,
}

pub(crate) static QUELLEN: &[&Quelle] = &[
    &bauwerk::WANDAUFBAU,
    &bauwerk::OEFFNUNGSMASSE,
    &bauwerk::FENSTERANSCHLUESSE,
    &bauwerk::DETAILAUFTRAEGE,
    &bauwerk::TREPPEN,
    &bauwerk::TEILGESCHOSSE,
    &bauwerk::GEWERKE,
    &tragwerk::TRAGANGABEN,
    &tragwerk::DURCHBRUECHE,
    &tragwerk::KOLLISIONEN,
    &tragwerk::BRANDSCHUTZ,
    &ausbau::RAUMBUCH,
    &ausbau::TUEREN,
    &fachbauteile::BALKONE,
    &fachbauteile::ERSCHLIESSUNG,
    &fachbauteile::HALLEN,
    &fachbauteile::DACHEINBAUTEN,
    &fachbauteile::DACHSICHERHEIT,
    &fachbauteile::AUSSENLEITUNGEN,
    &kosten::KOSTEN,
];

fn bauteil(ebene: usize, id: u32) -> Ziel {
    Ziel::Bauteil { ebene, id }
}
/// Erster offener Punkt und wie viele noch folgen.
fn erster(offen: &[String]) -> String {
    match offen {
        [] => String::new(),
        [t] => t.clone(),
        [t, rest @ ..] => format!("{t} (+{})", rest.len()),
    }
}
