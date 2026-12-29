//! BIM-34 · Wohnungen und Nutzungseinheiten mit laufenden Flächen.
//!
//! Eine Einheit fasst Räume aus beliebig vielen Geschossen zusammen, dazu
//! Balkone und andere Freiflächen. Räume bleiben im Raumbuch, Platten bei den
//! Baukörpern. Hier stehen nur die Zuordnung und die Einstufung.
//!
//! Gerechnet wird in [`rechnung`] nach einem [`profil::Profil`] mit Quelle und
//! Stand. Eine Regel ohne Beleg heißt offen. Fehlt ihr Wert, steht die
//! betroffene Fläche neben dem Ergebnis und nicht darin. Änderungen laufen
//! ausschließlich über [`Auftrag`].
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Auswahlliste mit Anzeigenamen. Steht vor den Modulen, die sie verwenden.
macro_rules! auswahl {
    ($(#[$doc:meta])* $name:ident { $($(#[$vdoc:meta])* $v:ident => $titel:literal,)* }) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub(crate) enum $name { $($(#[$vdoc])* $v,)* }
        impl $name {
            pub const ALLE: &'static [Self] = &[$(Self::$v,)*];
            pub fn titel(self) -> &'static str {
                match self { $(Self::$v => $titel,)* }
            }
        }
    };
}

pub(crate) mod ansicht; // Farben auch für ENE-01
mod auftrag;
mod dachraum;
mod druck;
mod fachauftrag;
mod fenster;
mod planwahl;
pub(crate) mod pruefhaus;
pub(crate) mod profil;
pub(crate) mod rechnung;
mod regelansicht;
mod tabelle;
#[cfg(test)]
mod bedientest;
#[cfg(test)]
mod drucktest;
#[cfg(test)]
pub(crate) mod tests;

pub(crate) use auftrag::{orte, Auftrag, Ort, Raumbezug}; // orte auch für ENE-01
pub(crate) use druck::{Blattplan, HINWEIS};
pub(crate) use fachauftrag::FACHAUFTRAG;
pub(crate) use fenster::Werkzeug;
pub(crate) use rechnung::rechnen;
pub(crate) use tabelle::tabellen;

type R<T> = Result<T, String>;

const MAX_EINHEITEN: usize = 5000;
const MAX_RAUMARTEN: usize = 20_000;

/// Zahl mit Dezimalkomma. Kein „-0,00“ nach einer Differenz.
pub(crate) fn zahl(v: f64, stellen: usize) -> String {
    let v = if v.abs() < 0.5 * 10_f64.powi(-(stellen as i32)) { 0. } else { v };
    format!("{v:.stellen$}").replace('.', ",")
}

auswahl! {
    /// Nutzung einer Einheit. Eine Wohnfläche gibt es nur beim Wohnen.
    Nutzung {
        Wohnen => "Wohnen",
        Arbeiten => "Arbeiten",
        Gewerbe => "Gewerbe",
        Gemeinschaft => "Gemeinschaft",
        Technik => "Technik",
        Sonstige => "Sonstige",
    }
}
auswahl! {
    /// Teil der Netto-Raumfläche.
    Flaechenart {
        Nutzung => "Nutzungsfläche",
        Technik => "Technikfläche",
        Verkehr => "Verkehrsfläche",
        /// Von Wänden umschlossen, gehört aber nicht zum Gebäude.
        Aussen => "Außenbereich, Innenhof",
    }
}
auswahl! {
    /// Behandlung eines Raums bei der Wohnfläche.
    Wohnart {
        Wohnraum => "Wohnraum",
        Wintergarten => "Wintergarten, unbeheizt",
        Schwimmbad => "Schwimmbad",
        Zubehoer => "Zubehörraum",
        Keller => "Keller",
        Dachboden => "Dachboden",
        Garage => "Garage",
    }
}
auswahl! {
    /// Fläche im Freien, die zu einer Einheit gehört.
    Freiart {
        Balkon => "Balkon",
        Loggia => "Loggia",
        Terrasse => "Terrasse",
        Dachgarten => "Dachgarten",
        Stellplatz => "Stellplatz im Freien",
        Arkade => "Arkade im Erdgeschoss",
    }
}

/// Balkon, Terrasse oder andere Fläche einer Einheit.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Freiflaeche {
    pub art: Freiart,
    /// Eigener Anteil statt des Profilwerts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anteil: Option<f64>,
}

/// Wohnung, Büro oder andere Nutzungseinheit.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Einheit {
    pub id: u32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub nummer: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    pub nutzung: Nutzung,
    /// Eigene Lagebezeichnung. Ohne sie nennt das Programm die Geschosse.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub lage: String,
    /// Raumschlüssel und letzte bekannte Bezeichnung. Fehlt der Raum später,
    /// bleibt der Eintrag stehen und wird als Hinweis genannt.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub raeume: BTreeMap<String, String>,
    /// Schlüssel der Freifläche, siehe [`rechnung::Freiwert`].
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub freiflaechen: BTreeMap<String, Freiflaeche>,
}
impl Einheit {
    /// Dauerhafte Kennung. Eine gelöschte Kennung kommt nicht wieder.
    pub fn kennung(&self) -> String {
        format!("NE-{:02}", self.id)
    }
    /// Nummer und Name, sonst die Kennung.
    pub fn titel(&self) -> String {
        match (self.nummer.is_empty(), self.name.is_empty()) {
            (false, false) => format!("{} · {}", self.nummer, self.name),
            (false, true) => self.nummer.clone(),
            (true, false) => self.name.clone(),
            (true, true) => self.kennung(),
        }
    }
}

/// Eigene Einstufung eines Raums. Was fehlt, schlägt das Programm vor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Raumart {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flaeche: Option<Flaechenart>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wohnen: Option<Wohnart>,
}

fn null(v: &u32) -> bool {
    *v == 0
}

/// Alle Nutzungseinheiten des Projekts mit den gewählten Rechenregeln.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Einheiten {
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) liste: BTreeMap<u32, Einheit>,
    /// Höchste je vergebene Kennung.
    #[serde(skip_serializing_if = "null")]
    pub(crate) vergeben: u32,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) raumarten: BTreeMap<String, Raumart>,
    /// Gewähltes Profil für die Wohnfläche. Leer heißt Vorgabe.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub(crate) wohnprofil: String,
    /// Gewähltes Profil für die Grundflächen. Leer heißt Vorgabe.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub(crate) grundprofil: String,
    /// Eigene Profile des Projekts.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) profile: BTreeMap<String, profil::Profil>,
    /// Farbiger Plan ausgeschaltet.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) verborgen: bool,
    /// Farbiger Plan auch auf Planblatt, im Planbuch und im PDF.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) auf_blatt: bool,
}
impl Einheiten {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
    pub(crate) fn einheit_von(&self, raum: &str) -> Option<u32> {
        self.liste.values().find(|e| e.raeume.contains_key(raum)).map(|e| e.id)
    }
    pub(crate) fn einheit_der_freiflaeche(&self, key: &str) -> Option<u32> {
        self.liste.values().find(|e| e.freiflaechen.contains_key(key)).map(|e| e.id)
    }
    pub(crate) fn finde_profil(&self, key: &str) -> Option<&profil::Profil> {
        self.profile.get(key).or_else(|| profil::eingebaut().iter().find(|p| p.schluessel == key))
    }
    /// Geltendes Profil. Ohne Wahl die Vorgabe.
    pub(crate) fn profil(&self, art: profil::Profilart) -> &profil::Profil {
        let key = match art {
            profil::Profilart::Wohnflaeche => &self.wohnprofil,
            profil::Profilart::Grundflaeche => &self.grundprofil,
        };
        self.finde_profil(key).filter(|p| p.art == art).unwrap_or_else(|| profil::vorgabe(art))
    }
    /// Prüfung beim Öffnen und nach jedem Auftrag.
    pub(crate) fn pruefe(&self) -> R<()> {
        if self.liste.len() > MAX_EINHEITEN || self.raumarten.len() > MAX_RAUMARTEN || self.profile.len() > 64 {
            return Err("Zu viele Nutzungseinheiten, Einstufungen oder Profile im Projekt.".into());
        }
        let (mut raeume, mut freie, mut nummern) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
        for (id, e) in &self.liste {
            if *id == 0 || e.id != *id || *id > self.vergeben {
                return Err("Kennung einer Nutzungseinheit passt nicht.".into());
            }
            let wo = e.titel();
            for (t, max, was) in [(&e.nummer, 16, "Die Nummer"), (&e.name, 40, "Der Name"), (&e.lage, 60, "Die Lage")] {
                if t.trim() != t || t.chars().count() > max || t.chars().any(char::is_control) {
                    return Err(format!("{wo}: {was} hat höchstens {max} Zeichen ohne äußere Leerzeichen."));
                }
            }
            if !e.nummer.is_empty() && !nummern.insert(e.nummer.to_lowercase()) {
                return Err(format!("Die Nummer {} gibt es schon.", e.nummer));
            }
            if e.raeume.keys().any(|r| r.is_empty() || !raeume.insert(r)) {
                return Err(format!("{wo}: Ein Raum gehört zu genau einer Einheit."));
            }
            for (k, f) in &e.freiflaechen {
                if k.is_empty() || !freie.insert(k) {
                    return Err(format!("{wo}: Eine Freifläche gehört zu genau einer Einheit."));
                }
                if f.anteil.is_some_and(|a| !(0. ..=1.).contains(&a)) {
                    return Err(format!("{wo}: Der Anteil liegt zwischen 0 und 100 %."));
                }
            }
        }
        if self.raumarten.iter().any(|(k, a)| k.is_empty() || *a == Raumart::default()) {
            return Err("Eine Einstufung ohne Raum oder ohne Angabe.".into());
        }
        for (k, p) in &self.profile {
            if p.schluessel != *k || profil::eingebaut().iter().any(|e| e.schluessel == *k) {
                return Err(format!("Der Schlüssel des Profils {} passt nicht.", p.name));
            }
            p.pruefe()?;
        }
        for (key, art) in [
            (&self.wohnprofil, profil::Profilart::Wohnflaeche),
            (&self.grundprofil, profil::Profilart::Grundflaeche),
        ] {
            if !key.is_empty() && self.finde_profil(key).is_none_or(|p| p.art != art) {
                return Err(format!("Das gewählte Flächenprofil „{key}“ fehlt."));
            }
        }
        Ok(())
    }
}
