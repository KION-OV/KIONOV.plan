//! Gemeinsame Fachoperation für Lastpfade. Fenster und Agent übergeben
//! denselben Auftrag, auch als JSON mit `"auftrag"`. Die Vorschau rechnet den
//! neuen Stand, ohne das Projekt zu ändern. Übernommen wird als ein Schritt.
use super::{auswerten, wandschluessel, zahl, Angabe, Auswertung, Lastpfade, R};
use crate::app::Plan;
use crate::detail::Book;
use crate::kern::{Doc, Kind};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "auftrag", deny_unknown_fields)]
pub(crate) enum Auftrag {
    /// Tragfunktion von Wänden mit Quelle und Stand eintragen oder ersetzen.
    /// Wände über ihre Nummer, auch aus verschiedenen Geschossen.
    Angeben {
        waende: Vec<u32>,
        tragend: bool,
        quelle: String,
        stand: String,
    },
    /// Angabe zurücknehmen. Die Wände sind danach ungeklärt.
    Loesen { waende: Vec<u32> },
    /// Angaben zu Wänden entfernen, die es nicht mehr gibt.
    Bereinigen,
    /// Suchweite für versetzte Auflager. Ohne Wert gilt die Vorgabe.
    Suchweite {
        #[serde(default)]
        meter: Option<f64>,
    },
    /// Pfade im Grundriss auch ohne Fenster zeigen.
    Anzeigen { sichtbar: bool },
}

/// Nummern aller Wände im Gebäude.
fn wandnummern(doc: &Doc, book: &Book) -> BTreeSet<u32> {
    let ebenen = book.house.as_ref().map_or(1, |h| h.levels.len());
    (0..ebenen)
        .flat_map(|i| {
            book.house
                .as_ref()
                .map_or(doc, |h| h.doc(doc, i))
                .items
                .iter()
        })
        .filter(|w| w.kind == Kind::Wall)
        .map(|w| w.id)
        .collect()
}
/// Angaben ohne zugehörige Wand.
pub(crate) fn verwaist(doc: &Doc, book: &Book) -> Vec<String> {
    let da: BTreeSet<String> = wandnummern(doc, book)
        .into_iter()
        .map(|id| wandschluessel(book, id))
        .collect();
    book.lastpfade
        .angaben
        .keys()
        .filter(|k| !da.contains(*k))
        .cloned()
        .collect()
}
fn gewaehlte(doc: &Doc, book: &Book, waende: &[u32]) -> R<BTreeSet<u32>> {
    let da = wandnummern(doc, book);
    let gewaehlt: BTreeSet<u32> = waende.iter().copied().collect();
    if gewaehlt.is_empty() {
        return Err("Mindestens eine Wand wählen.".into());
    }
    if let Some(id) = gewaehlt.iter().find(|id| !da.contains(*id)) {
        return Err(format!("Wand {id} gibt es nicht."));
    }
    Ok(gewaehlt)
}
fn anzahl_waende(n: usize) -> String {
    if n == 1 {
        "1 Wand".into()
    } else {
        format!("{n} Wände")
    }
}

impl Auftrag {
    pub fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text).map_err(|e| format!("Auftrag nicht lesbar: {e}"))
    }

    /// Reine Fachoperation ohne Seiteneffekt. Liefert neuen Stand und Meldung.
    pub fn anwenden(&self, doc: &Doc, book: &Book) -> R<(Lastpfade, String)> {
        let mut neu = book.lastpfade.clone();
        let text = match self {
            Self::Angeben {
                waende,
                tragend,
                quelle,
                stand,
            } => {
                let ids = gewaehlte(doc, book, waende)?;
                let mut angabe = Angabe {
                    tragend: *tragend,
                    quelle: quelle.trim().into(),
                    stand: stand.trim().into(),
                    nummer: 0,
                };
                angabe.pruefe()?;
                let text = format!(
                    "{} {} · {}",
                    anzahl_waende(ids.len()),
                    angabe.titel(),
                    angabe.herkunft()
                );
                for id in ids {
                    angabe.nummer = id;
                    neu.angaben.insert(wandschluessel(book, id), angabe.clone());
                }
                text
            }
            Self::Loesen { waende } => {
                let ids = gewaehlte(doc, book, waende)?;
                let vorher = neu.angaben.len();
                for id in ids {
                    neu.angaben.remove(&wandschluessel(book, id));
                }
                let n = vorher - neu.angaben.len();
                if n == 0 {
                    return Err("Zu diesen Wänden gibt es keine Angabe.".into());
                }
                format!(
                    "Angabe zu {} entfernt, Tragfunktion ungeklärt",
                    anzahl_waende(n)
                )
            }
            Self::Bereinigen => {
                let weg = verwaist(doc, book);
                if weg.is_empty() {
                    return Err("Alle Angaben gehören zu vorhandenen Wänden.".into());
                }
                for k in &weg {
                    neu.angaben.remove(k);
                }
                format!("{} Angaben zu gelöschten Wänden entfernt", weg.len())
            }
            Self::Suchweite { meter } => {
                neu.suchweite = *meter;
                format!(
                    "Suchweite für versetzte Auflager {} m",
                    zahl(neu.weite(), 2)
                )
            }
            Self::Anzeigen { sichtbar } => {
                neu.sichtbar = *sichtbar;
                if *sichtbar {
                    "Lastpfade eingeblendet".into()
                } else {
                    "Lastpfade ausgeblendet".into()
                }
            }
        };
        neu.pruefe()?;
        if neu == book.lastpfade {
            return Err("Der Auftrag ändert nichts.".into());
        }
        Ok((neu, text))
    }

    /// Vorher und nachher, ohne das Projekt zu ändern.
    pub fn vorschau(&self, doc: &Doc, book: &Book) -> R<Vorschau> {
        let (lastpfade, text) = self.anwenden(doc, book)?;
        let vorher = auswerten(doc, book, None)?;
        let mut neu = book.clone();
        neu.lastpfade = lastpfade;
        let nachher = auswerten(doc, &neu, None)?;
        Ok(Vorschau {
            text,
            vorher: kennzahlen(&vorher),
            nachher: kennzahlen(&nachher),
        })
    }

    pub fn ausfuehren(&self, p: &mut Plan) -> R<String> {
        let (neu, text) = self.anwenden(&p.doc, &p.book)?;
        let mut book = p.book.clone();
        book.lastpfade = neu;
        p.try_commit_all(p.doc.clone(), book, false)?;
        p.note(format!("{text}. Strg+Z nimmt es zurück."), false);
        Ok(text)
    }
}

/// Kennzahl für Kopfzeile und Gegenüberstellung in der Vorschau.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Kennzahl {
    pub titel: &'static str,
    pub wert: f64,
}
pub(crate) fn kennzahlen(a: &Auswertung) -> Vec<Kennzahl> {
    [
        ("Tragende Bauteile", "gesamt.bauteile"),
        ("Bis zur Gründung verfolgt", "gesamt.angeschlossen"),
        ("Bauteile mit Unterbrechung", "gesamt.unterbrochen"),
        ("Auf ungeklärten Wänden", "gesamt.ungeklaert"),
        ("Wände ohne Angabe", "gesamt.waende_ohne_angabe"),
    ]
    .into_iter()
    .filter_map(|(titel, bezug)| {
        Some(Kennzahl {
            titel,
            wert: a.rechenstand.wert(bezug)?,
        })
    })
    .collect()
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Vorschau {
    pub text: String,
    pub vorher: Vec<Kennzahl>,
    pub nachher: Vec<Kennzahl>,
}

impl Plan {
    /// Eingang für den Agenten: derselbe Auftrag als JSON.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn lastpfad_json(&mut self, text: &str) -> R<String> {
        Auftrag::aus_json(text)?.ausfuehren(self)
    }
}
