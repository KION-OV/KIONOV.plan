//! Fachangaben des Tragwerksstands zum gezeigten Modell.
//!
//! Das Lesen prüft das ganze Modell gegen den Stand. Fenster und Planbuch
//! fragen oft, deshalb bleiben die letzten Ergebnisse im Speicher.
use crate::{detail::Book, kern::Doc};
use ::tragwerk::sicherung::Fachauszug;
use std::{cell::RefCell, rc::Rc, sync::atomic::AtomicBool};

#[derive(Default)]
pub(crate) struct Lesung {
    /// `None` ohne Tragwerksstand oder wenn er sich nicht lesen ließ.
    pub auszug: Option<Fachauszug>,
    pub fehler: Option<String>,
}
impl Lesung {
    /// Warum es zu `bauteil` keine Bewehrung gibt. Leer, wenn es Stäbe gibt.
    pub fn ohne_bewehrung(&self, bauteil: &str) -> Vec<String> {
        if let Some(e) = &self.fehler {
            return vec![format!("Der Tragwerksstand ließ sich nicht lesen. {e}")];
        }
        let keine = || "Für dieses Bauteil liegt keine Bewehrung vor.".to_owned();
        let Some(a) = &self.auszug else { return vec![keine()] };
        if let Some(grund) = &a.veraltet {
            return vec![grund.clone()];
        }
        let Some(b) = &a.bewehrung else { return vec![keine()] };
        if b.staebe.iter().any(|s| s.bauteil == bauteil) {
            return Vec::new();
        }
        let mut out = vec![keine()];
        out.extend(b.hinweise_zu(bauteil).map(str::to_owned));
        out
    }
}

type Merker = (Doc, Book, Rc<Lesung>);
/// Heutiges Modell und die Stände, die Blätter gerade zeigen.
const PLAETZE: usize = 3;
thread_local! {
    static ZULETZT: RefCell<Vec<Merker>> = const { RefCell::new(Vec::new()) };
}

pub(crate) fn lesen(doc: &Doc, book: &Book) -> Rc<Lesung> {
    let Some(stand) = &book.tragwerksstand.stand else { return Rc::default() };
    let da = ZULETZT.with_borrow(|m| m.iter().find(|(d, b, _)| d == doc && b == book).map(|m| m.2.clone()));
    if let Some(l) = da {
        return l;
    }
    let gelesen = crate::tragwerksstand::arbeitsmodell(doc, book, 0, &AtomicBool::new(false))
        .and_then(|m| match m.abweichung {
            Some(grund) => Ok(Fachauszug { veraltet: Some(grund), ..Default::default() }),
            None => m.modell.fachauszug(stand.daten()),
        });
    let l = Rc::new(match gelesen {
        Ok(a) => Lesung { auszug: Some(a), fehler: None },
        Err(e) => Lesung { auszug: None, fehler: Some(e) },
    });
    ZULETZT.with_borrow_mut(|m| {
        m.insert(0, (doc.clone(), book.clone(), l.clone()));
        m.truncate(PLAETZE);
    });
    l
}
