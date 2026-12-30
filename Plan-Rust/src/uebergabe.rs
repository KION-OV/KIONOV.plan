//! PLN-12, KOD-07 · Übergabepakete für Genehmigung, Ausführung und Bestand.
//!
//! Ein Paket fasst zusammen, was zum selben Stand gehört: Pläne, Mengen,
//! Kosten und Freigaben. Im Projekt steht nur die Zusammenstellung je Zweck und
//! das Register der ausgegebenen Pakete. Blätter, Indizes und Prüfer kommen aus
//! der letzten Ausgabe des Planbuchs, Freigaben aus den Fächern.
//!
//! [`entfall`] hält fest, dass ein Fach mit Begründung einer Person entfällt.
//! [`pruefung`] sagt, was einer Ausgabe entgegensteht. [`paket`] schreibt den
//! Ordner, [`empfang`] prüft ihn ohne das Ursprungsprojekt.
use crate::{app::Plan, detail::Book, planbuch::uebergabe::Blattwahl};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) mod empfang;
pub(crate) mod entfall;
mod fachauftrag;
mod fenster;
pub(crate) mod paket;
pub(crate) mod pruefung;
#[cfg(test)]
mod tests;

pub(crate) use fachauftrag::FACHAUFTRAG;
pub(crate) use fenster::Editor;

type R<T> = Result<T, String>;

/// Höchstzahl der Einträge im Register.
const PAKETE: usize = 1024;

/// Wofür ein Paket übergeben wird.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Zweck {
    #[default]
    Genehmigung,
    Ausfuehrung,
    Bestand,
}
impl Zweck {
    pub const ALLE: [Self; 3] = [Self::Genehmigung, Self::Ausfuehrung, Self::Bestand];
    pub fn titel(self) -> &'static str {
        match self {
            Self::Genehmigung => "Genehmigung",
            Self::Ausfuehrung => "Ausführung",
            Self::Bestand => "Bestand",
        }
    }
    /// Teil des Ordnernamens, ohne Umlaute.
    fn kurz(self) -> &'static str {
        match self {
            Self::Genehmigung => "Genehmigung",
            Self::Ausfuehrung => "Ausfuehrung",
            Self::Bestand => "Bestand",
        }
    }
    fn kennung(self) -> &'static str {
        match self {
            Self::Genehmigung => "genehmigung",
            Self::Ausfuehrung => "ausfuehrung",
            Self::Bestand => "bestand",
        }
    }
}

/// Was zu einem Paket gehört. Alles Weitere folgt aus der letzten Ausgabe.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Zusammenstellung {
    /// Blattnummern in der Reihenfolge des Planbuchs.
    pub blaetter: Vec<String>,
    /// Name des festgehaltenen Kostenstands.
    pub kostenstand: String,
    /// Fächer, die im Projekt nicht vorkommen und deshalb entfallen.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub entfallen: BTreeMap<entfall::Fach, entfall::Entfall>,
}

/// Ein ausgegebenes Paket.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Eintrag {
    pub nummer: u32,
    pub zweck: Zweck,
    /// Nummer der Ausgabe im Planbuch.
    pub ausgabe: usize,
    pub datum: String,
    pub person: String,
    /// Index je Blattnummer.
    pub blaetter: BTreeMap<String, String>,
    /// Prüfsumme von Manifest.json. Sie steht für das ganze Paket.
    pub manifest: String,
}

/// Feld im Projektbuch. Ohne Pakete wird es nicht geschrieben.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Uebergaben {
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) pakete: BTreeMap<Zweck, Zusammenstellung>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) register: Vec<Eintrag>,
}

pub(crate) fn text_ok(t: &str, max: usize) -> bool {
    !t.trim().is_empty() && t.chars().count() <= max && !t.chars().any(char::is_control)
}
pub(crate) fn summe_ok(t: &str) -> bool {
    t.len() == 64 && t.bytes().all(|c| c.is_ascii_hexdigit())
}

impl Uebergaben {
    pub fn is_empty(&self) -> bool {
        self.pakete.is_empty() && self.register.is_empty()
    }
    pub(crate) fn pruefe(&self) -> R<()> {
        let blaetter = crate::planbuch::BLAETTER;
        for (z, x) in &self.pakete {
            let mut da = BTreeSet::new();
            let gut = (1..=blaetter).contains(&x.blaetter.len())
                && x.blaetter.iter().all(|nr| text_ok(nr, 16) && da.insert(nr))
                && text_ok(&x.kostenstand, 200)
                && x.entfallen.iter().all(|(f, e)| f.gehoert_zu(*z) && e.gueltig());
            if !gut {
                return Err(format!("Das Übergabepaket „{}“ ist ungültig zusammengestellt.", z.titel()));
            }
        }
        let gut = self.register.len() <= PAKETE
            && self.register.iter().enumerate().all(|(i, e)| {
                e.nummer as usize == i + 1
                    && e.ausgabe > 0
                    && crate::ausgabe::date_ok(&e.datum)
                    && text_ok(&e.person, 80)
                    && summe_ok(&e.manifest)
                    && (1..=blaetter).contains(&e.blaetter.len())
                    && e.blaetter.iter().all(|(nr, ix)| text_ok(nr, 16) && ix.chars().count() <= 12)
            });
        if gut {
            Ok(())
        } else {
            Err("Das Register der Übergabepakete ist ungültig.".into())
        }
    }
}

/// Blätter, die zu einem Zweck üblicherweise gehören.
pub(crate) fn vorschlag(zweck: Zweck, blaetter: &[Blattwahl]) -> Vec<String> {
    let passt = |b: &&Blattwahl| match zweck {
        Zweck::Genehmigung => !b.ausfuehrung,
        Zweck::Ausfuehrung => b.ausfuehrung,
        Zweck::Bestand => true,
    };
    blaetter.iter().filter(passt).map(|b| b.nr.clone()).collect()
}

/// Fachoperation. Oberfläche und KI-Agent senden dieselbe. Eine Änderung ist
/// ein Schritt im Verlauf. Ausgeben kann ein Paket nur eine Person, siehe
/// [`paket::ausgeben`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "vorgang", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Vorgang {
    /// Legt Blätter und Kostenstand fest. Ohne Blätter gelten die üblichen.
    Zusammenstellen {
        zweck: Zweck,
        #[serde(default)]
        blaetter: Vec<String>,
        kostenstand: String,
    },
    Entfernen {
        zweck: Zweck,
    },
    /// Auskunft, was der Ausgabe entgegensteht. Ändert nichts.
    Pruefen {
        zweck: Zweck,
    },
}

/// Festgehaltene Kostenstände des Entwurfs, der jüngste zuerst. Stände einer
/// Variante gehören nicht zum gezeichneten Haus.
pub(crate) fn kostenstaende(book: &Book) -> Vec<&crate::leistungsverzeichnis::angaben::Stand> {
    let alle = book.costs.leistungen.staende.iter().rev();
    alle.filter(|s| s.kosten.as_ref().is_some_and(|k| k.variante.is_none())).collect()
}

impl Vorgang {
    /// Neuer Inhalt des Projektfelds und eine kurze Beschreibung.
    pub fn anwenden(&self, book: &Book) -> R<(Uebergaben, String)> {
        let mut neu = book.uebergaben.clone();
        let text = match self {
            Self::Zusammenstellen { zweck, blaetter, kostenstand } => {
                let titel = zweck.titel();
                let alle = book.sheets.blattwahl();
                let gewaehlt = if blaetter.is_empty() { vorschlag(*zweck, &alle) } else { blaetter.clone() };
                if gewaehlt.is_empty() {
                    return Err(match zweck {
                        Zweck::Ausfuehrung => "Im Planbuch gibt es noch keine Ausführungspläne.".into(),
                        _ => format!("Im Planbuch gibt es noch keine Blätter für „{titel}“."),
                    });
                }
                let mut nummern = BTreeSet::new();
                for nr in &gewaehlt {
                    let i = alle.iter().position(|b| b.nr.trim().eq_ignore_ascii_case(nr.trim()));
                    nummern.insert(i.ok_or_else(|| format!("Das Blatt {} fehlt im Planbuch.", nr.trim()))?);
                }
                let name = kostenstand.trim();
                if name.is_empty() {
                    return Err("Bitte einen Kostenstand wählen. Ein neuer entsteht in der Kostenfortschreibung unter „Stände“.".into());
                }
                if !kostenstaende(book).iter().any(|s| s.name == name) {
                    return Err(format!("Einen Kostenstand „{name}“ des Entwurfs gibt es nicht."));
                }
                let z = Zusammenstellung {
                    blaetter: nummern.into_iter().map(|i| alle[i].nr.clone()).collect(),
                    kostenstand: name.into(),
                    // Andere Blätter ändern nichts daran, dass ein Fach entfällt.
                    entfallen: neu.pakete.get(zweck).map(|z| z.entfallen.clone()).unwrap_or_default(),
                };
                let anzahl = z.blaetter.len();
                neu.pakete.insert(*zweck, z);
                let blatt = if anzahl == 1 { "Blatt" } else { "Blättern" };
                format!("Paket „{titel}“ mit {anzahl} {blatt} zusammengestellt")
            }
            Self::Entfernen { zweck } => {
                neu.pakete.remove(zweck);
                format!("Zusammenstellung „{}“ entfernt", zweck.titel())
            }
            Self::Pruefen { .. } => return Err("Die Prüfung ist eine Auskunft und ändert nichts.".into()),
        };
        if neu == book.uebergaben {
            return Err("Die Angaben sind unverändert.".into());
        }
        neu.pruefe()?;
        Ok((neu, text))
    }
    pub fn ausfuehren(&self, p: &mut Plan) -> R<String> {
        let (neu, text) = self.anwenden(&p.book)?;
        let mut book = p.book.clone();
        book.uebergaben = neu;
        p.try_commit_all(p.doc.clone(), book, false)?;
        p.note(format!("{text}. Strg+Z nimmt es zurück."), false);
        Ok(text)
    }
}
