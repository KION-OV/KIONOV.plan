//! EUR-03 · Versionierte Regelprofile.
//!
//! Ein [`RuleProfile`] verweist auf ein Regelwerk. Es nennt Quelle,
//! Lizenzstatus, Gebiet, Gültigkeit, Prüfmethode, Ausnahmen und die
//! verantwortliche Person. Normtexte und Tabellenwerte gehören nicht hinein.
//!
//! Das Projekt führt einen Katalog von Profilen und eine Auswahl. Beim
//! Einfrieren entsteht ein [`Regelstand`] mit vollständigen Kopien der
//! gewählten Profile. Ein späterer Profilwechsel ändert nur Katalog und
//! Auswahl, nie einen eingefrorenen Stand.
//!
//! Änderungen laufen ausschließlich über [`Vorgang`]. Der Anschluss an den
//! Rechenstand steht in [`schnittstelle`]. `rechnung` bleibt dabei unverändert.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

mod ansicht;
mod beispiele;
mod fachauftrag; // KI-10
mod formular;
pub(crate) mod grundlage; // EUR-08
mod profil;
mod schnittstelle;
mod stand;
#[cfg(test)]
mod tests;
mod vorgang;

pub(crate) use ansicht::Editor;
pub(crate) use fachauftrag::FACHAUFTRAG;
// Schnittstelle für die Fachpakete, die Regelprofile später nutzen.
#[allow(unused_imports)]
pub(crate) use profil::{
    Ausnahme, Gebiet, Grund, Lizenz, Lizenzstatus, Projektbezug, Pruefvermerk, Quelle, RuleProfile,
    Sperre, Verantwortlich,
};
#[allow(unused_imports)]
pub(crate) use schnittstelle::{ergebnis_freigeben, sperren_fuer_schritt};
#[allow(unused_imports)]
pub(crate) use stand::{Fachfreigabe, Regelstand, Widerruf};
#[allow(unused_imports)]
pub(crate) use vorgang::Vorgang;

type R<T> = Result<T, String>;

const MAX_PROFILE: usize = 200;
const MAX_STAENDE: usize = 200;

/// Einzeiliger Text bis `max` Zeichen. Leer ist erlaubt, denn Lücken
/// blockieren die Freigabe und nicht das Speichern.
fn kurz(t: &str, max: usize) -> bool {
    t.chars().count() <= max && !t.chars().any(char::is_control)
}
fn leer(t: &str) -> bool {
    t.trim().is_empty()
}

/// Projektteil mit Katalog, Auswahl und eingefrorenen Ständen.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Regelwerk {
    pub bezug: Projektbezug,
    pub profile: Vec<RuleProfile>,
    /// Gewählte Fassung je Profilkennung.
    pub auswahl: BTreeMap<String, String>,
    /// Eingefrorene Stände in zeitlicher Folge. Es wird nur angehängt.
    pub staende: Vec<Regelstand>,
}

impl Regelwerk {
    pub fn is_empty(&self) -> bool {
        self == &Self::default()
    }
    pub fn profil(&self, kennung: &str, fassung: &str) -> Option<&RuleProfile> {
        self.profile
            .iter()
            .find(|p| p.kennung == kennung && p.fassung == fassung)
    }
    pub fn gewaehlt(&self, p: &RuleProfile) -> bool {
        self.auswahl.get(&p.kennung) == Some(&p.fassung)
    }
    /// Gewählte Profile in der Reihenfolge ihrer Kennung.
    pub fn auswahl_profile(&self) -> Vec<RuleProfile> {
        self.auswahl
            .iter()
            .filter_map(|(k, f)| self.profil(k, f).cloned())
            .collect()
    }
    /// Zuletzt eingefrorener Stand, unabhängig von seiner Freigabe.
    pub fn aktuell(&self) -> Option<&Regelstand> {
        self.staende.last()
    }
    pub fn stand(&self, nummer: u32) -> Option<&Regelstand> {
        self.staende.iter().find(|s| s.nummer == nummer)
    }
    /// Jüngster Stand mit gültiger fachlicher Freigabe.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn freigegeben(&self) -> Option<&Regelstand> {
        self.staende.iter().rev().find(|s| s.freigegeben())
    }
    /// Weicht die Auswahl vom zuletzt eingefrorenen Stand ab?
    pub fn abweichend(&self) -> bool {
        self.aktuell()
            .is_some_and(|s| s.profile != self.auswahl_profile() || s.bezug != self.bezug)
    }
    /// Stände, in denen genau diese Profilfassung eingefroren ist.
    pub fn verwendet_in(&self, kennung: &str, fassung: &str) -> Vec<u32> {
        self.staende
            .iter()
            .filter(|s| {
                s.profile
                    .iter()
                    .any(|p| p.kennung == kennung && p.fassung == fassung)
            })
            .map(|s| s.nummer)
            .collect()
    }
    /// Gespeicherten Projektteil prüfen, etwa nach dem Laden. Fachliche
    /// Lücken sind hier kein Fehler, sie sperren nur die Freigabe.
    pub fn pruefe(&self) -> R<()> {
        if self.profile.len() > MAX_PROFILE || self.staende.len() > MAX_STAENDE {
            return Err("Zu viele Regelprofile oder Regelstände im Projekt.".into());
        }
        self.bezug.pruefe()?;
        let mut namen = BTreeSet::new();
        for p in &self.profile {
            p.pruefe()?;
            if !namen.insert((p.kennung.as_str(), p.fassung.as_str())) {
                return Err(format!("Regelprofil {} ist doppelt.", p.schluessel()));
            }
        }
        for (k, f) in &self.auswahl {
            if self.profil(k, f).is_none() {
                return Err(format!("Gewähltes Regelprofil {k} · {f} fehlt."));
            }
        }
        let mut vorher = "";
        for (i, s) in self.staende.iter().enumerate() {
            if s.nummer as usize != i + 1 || s.vorgaenger.as_str() != vorher {
                return Err(format!(
                    "Regelstand {} passt nicht zur Folge der Stände.",
                    s.nummer
                ));
            }
            s.pruefe()?;
            vorher = s.kennung.as_str();
        }
        Ok(())
    }
}
