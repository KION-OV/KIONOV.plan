//! Listen für CSV und XLSX. Gerechnet wird in den vorhandenen Listen, hier
//! kommt nur der Modellstand in den Hinweis.
use super::angaben::Angaben;
use super::{abgebrochen, xlsx, R};
use crate::{
    detail::Book,
    kern::Doc,
    listen::{self, Art, Sicht},
    mengen::{self, Table},
};
use std::sync::atomic::AtomicBool;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Liste {
    #[default]
    Raumbuch,
    Tueren,
    Fenster,
    Bauteile,
    Mengen,
    Schichten,
}
impl Liste {
    pub(crate) const ALLE: [Self; 6] =
        [Self::Raumbuch, Self::Tueren, Self::Fenster, Self::Bauteile, Self::Mengen, Self::Schichten];
    pub(crate) fn titel(self) -> &'static str {
        match self {
            Self::Raumbuch => "Raumbuch",
            Self::Tueren => "Türliste",
            Self::Fenster => "Fensterliste",
            Self::Bauteile => "Bauteilliste",
            Self::Mengen => "Mengen",
            Self::Schichten => "Schichten",
        }
    }
    /// Teil des Dateinamens ohne Umlaute.
    pub(crate) fn datei(self) -> &'static str {
        match self {
            Self::Tueren => "Tuerliste",
            l => l.titel(),
        }
    }
    fn art(self) -> Option<Art> {
        match self {
            Self::Raumbuch => Some(Art::Raum),
            Self::Tueren => Some(Art::Tuer),
            Self::Fenster => Some(Art::Fenster),
            Self::Bauteile => Some(Art::Bauteil),
            Self::Mengen | Self::Schichten => None,
        }
    }
}

/// Alle Zeilen des Endstands über alle Geschosse.
pub(super) fn tabelle(doc: &Doc, book: &Book, liste: Liste, a: &Angaben) -> Table {
    let m = &book.meta;
    let mut t = match liste.art() {
        Some(art) => {
            let zeilen = listen::zeilen(doc, book, art);
            listen::tabelle(&listen::auswahl(&zeilen, Sicht::Endstand, None), book, m, art, Sicht::Endstand)
        }
        None => {
            let alle = Default::default();
            match liste {
                Liste::Mengen => crate::hausgruppe::mengen::tabellen(doc, book, m, &alle).into_iter().nth(1).unwrap_or_default(),
                _ => crate::hausgruppe::mengen::materialien(doc, book, m, &alle).0,
            }
        }
    };
    t.info = if t.info.is_empty() { a.kurz() } else { format!("{} · {}", t.info, a.kurz()) };
    t
}
pub(super) fn csv(doc: &Doc, book: &Book, liste: Liste, a: &Angaben) -> String {
    mengen::csv(&tabelle(doc, book, liste, a), &book.meta)
}
/// Eine Arbeitsmappe mit den Angaben und allen Listen.
pub(super) fn xlsx(doc: &Doc, book: &Book, a: &Angaben, stop: &AtomicBool) -> R<Vec<u8>> {
    let mut tabellen = vec![a.tabelle()];
    for l in Liste::ALLE {
        abgebrochen(stop)?;
        tabellen.push(tabelle(doc, book, l, a));
    }
    xlsx::schreiben(&tabellen.iter().collect::<Vec<_>>(), &book.meta)
}
