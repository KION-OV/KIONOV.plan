//! Eingefrorener Regelstand. Er enthält Kopien der Profile und des
//! Projektbezugs und hängt damit nicht mehr am Katalog.
use super::profil::datum_oder_leer;
use super::*;
use crate::rechnung::{pruefsumme, Akteur, Regelversion};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Widerruf {
    pub person: String,
    pub datum: String,
    pub grund: String,
}

/// Fachliche Freigabe eines Regelstands durch eine Person. Der Name ist eine
/// Angabe im Projekt und keine elektronische Signatur.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Fachfreigabe {
    pub person: String,
    pub rolle: String,
    pub datum: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub vermerk: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub widerruf: Option<Widerruf>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Regelstand {
    pub nummer: u32,
    /// Prüfsumme über alle eingefrorenen Angaben, ohne die spätere Freigabe.
    pub kennung: String,
    /// Kennung des vorherigen Stands. Leer beim ersten.
    pub vorgaenger: String,
    pub bezeichnung: String,
    pub datum: String,
    pub durch: Akteur,
    pub bezug: Projektbezug,
    pub profile: Vec<RuleProfile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub freigabe: Option<Fachfreigabe>,
}

pub(super) fn akteur_name(a: &Akteur) -> &str {
    match a {
        Akteur::Person { name } | Akteur::Agent { name } => name.as_str(),
    }
}

impl Regelstand {
    pub(super) fn neu(
        vorher: Option<&Regelstand>,
        bezeichnung: &str,
        datum: &str,
        durch: &Akteur,
        bezug: &Projektbezug,
        profile: Vec<RuleProfile>,
    ) -> Self {
        let mut s = Self {
            nummer: vorher.map_or(1, |v| v.nummer + 1),
            kennung: String::new(),
            vorgaenger: vorher.map_or_else(String::new, |v| v.kennung.clone()),
            bezeichnung: bezeichnung.trim().into(),
            datum: datum.into(),
            durch: durch.clone(),
            bezug: bezug.clone(),
            profile,
            freigabe: None,
        };
        s.kennung = s.summe();
        s
    }
    pub(super) fn summe(&self) -> String {
        pruefsumme(&(
            self.nummer,
            &self.vorgaenger,
            &self.bezeichnung,
            &self.datum,
            &self.durch,
            &self.bezug,
            &self.profile,
        ))
    }
    pub fn pruefe(&self) -> R<()> {
        let wo = |t: &str| format!("Regelstand {} · {t}", self.nummer);
        if self.kennung != self.summe() {
            return Err(wo("Inhalt und Prüfsumme stimmen nicht überein."));
        }
        if self.profile.is_empty() || self.profile.len() > MAX_PROFILE {
            return Err(wo("Anzahl der Profile ist ungültig."));
        }
        let name = akteur_name(&self.durch);
        if leer(name) || !kurz(name, 96) || !kurz(&self.bezeichnung, 120) {
            return Err(wo(
                "Name angeben und Bezeichnung auf 120 Zeichen begrenzen.",
            ));
        }
        pflichtdatum(&self.datum, "Datum").map_err(|e| wo(&e))?;
        self.bezug.pruefe().map_err(|e| wo(&e))?;
        let mut namen = BTreeSet::new();
        for p in &self.profile {
            p.pruefe().map_err(|e| wo(&e))?;
            if !namen.insert(p.kennung.as_str()) {
                return Err(wo("Ein Profil ist in zwei Fassungen enthalten."));
            }
        }
        if let Some(f) = &self.freigabe {
            f.pruefe().map_err(|e| wo(&e))?;
        }
        Ok(())
    }
    /// Sperrgründe aus den eingefrorenen Angaben. Spätere Änderungen am
    /// Katalog oder am Projektbezug zählen hier nicht.
    pub fn sperren(&self) -> Vec<Sperre> {
        sperren(&self.profile, &self.bezug)
    }
    /// Freigegeben, nicht widerrufen und ohne offenen Sperrgrund.
    pub fn freigegeben(&self) -> bool {
        self.freigabe.as_ref().is_some_and(|f| f.widerruf.is_none()) && self.sperren().is_empty()
    }
    pub fn profil(&self, kennung: &str) -> Option<&RuleProfile> {
        self.profile.iter().find(|p| p.kennung == kennung)
    }
    /// Regelversion für einen Rechenschritt aus diesem Stand.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn regel(&self, kennung: &str) -> R<Regelversion> {
        self.profil(kennung)
            .map(RuleProfile::regelversion)
            .ok_or_else(|| format!("Regelstand {} enthält kein Profil {kennung}.", self.nummer))
    }
}

impl Fachfreigabe {
    fn pruefe(&self) -> R<()> {
        if leer(&self.person)
            || leer(&self.rolle)
            || !kurz(&self.person, 96)
            || !kurz(&self.rolle, 96)
            || !kurz(&self.vermerk, 240)
        {
            return Err("Freigabe mit Name und Rolle angeben und Vermerk kürzen.".into());
        }
        pflichtdatum(&self.datum, "Freigabedatum")?;
        if let Some(w) = &self.widerruf {
            if leer(&w.person) || leer(&w.grund) || !kurz(&w.person, 96) || !kurz(&w.grund, 240) {
                return Err("Widerruf mit Name und Grund angeben.".into());
            }
            pflichtdatum(&w.datum, "Widerrufsdatum")?;
        }
        Ok(())
    }
}

pub(super) fn pflichtdatum(t: &str, was: &str) -> R<()> {
    if t.is_empty() {
        return Err(format!("{was} als JJJJ-MM-TT eingeben."));
    }
    datum_oder_leer(t, was)
}

pub(super) fn sperren(profile: &[RuleProfile], bezug: &Projektbezug) -> Vec<Sperre> {
    if profile.is_empty() {
        return vec![Sperre {
            profil: String::new(),
            grund: Grund::KeinProfil,
            text: "Kein Regelprofil gewählt.".into(),
            abhilfe: "Mindestens ein Profil für das Projekt wählen.",
        }];
    }
    profile.iter().flat_map(|p| p.sperren(bezug)).collect()
}

/// Lesbarer Vergleich zweier Zusammenstellungen, je Profil eine Zeile.
pub(super) fn unterschiede(alt: &[RuleProfile], neu: &[RuleProfile]) -> Vec<String> {
    let mut out = Vec::new();
    for n in neu {
        match alt.iter().find(|a| a.kennung == n.kennung) {
            None => out.push(format!("Neu: {}", n.schluessel())),
            Some(a) if a == n => {}
            Some(a) if a.fassung != n.fassung => out.push(format!(
                "Fassung: {} · {} → {}",
                n.kennung, a.fassung, n.fassung
            )),
            Some(a) if a.inhalt() == n.inhalt() => {
                out.push(format!("Prüfvermerk geändert: {}", n.schluessel()))
            }
            Some(_) => out.push(format!("Inhalt geändert: {}", n.schluessel())),
        }
    }
    for a in alt {
        if !neu.iter().any(|n| n.kennung == a.kennung) {
            out.push(format!("Entfällt: {}", a.schluessel()));
        }
    }
    out
}
