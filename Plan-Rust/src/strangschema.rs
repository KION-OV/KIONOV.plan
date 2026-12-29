//! SAN-06 · Strangschema für Trinkwasser kalt, warm, Zirkulation und
//! Schmutzwasser.
//!
//! Das Schema entsteht vollständig aus dem Leitungsnetz des Modells. Ein
//! zweites Modell gibt es nicht. Gespeichert werden nur Angaben, die im Netz
//! fehlen: Medium eines Trinkwassernetzes, Kennzeichen eines Strangs, Nennweite
//! einer Strecke mit Quelle und der zuletzt festgehaltene Stand. Weicht das
//! Modell davon ab, ist der Stand veraltet und das Schema nennt die Änderungen.
//!
//! **Strang** heißt hier eine lotrechte Leitung über mindestens eine
//! Geschossgrenze, samt Verzug. Das Leitungsnetz nennt dagegen jedes Teilnetz
//! mit eigener Nummer einen Strang. Dieses Teilnetz heißt hier **Netz**.
//!
//! Das Modul bemisst nichts und schätzt keine Nennweite.
use crate::trinkwasser::block::{feld, Block, Form};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

mod ableitung;
mod beispiel;
mod bericht;
mod blatt;
mod fachauftrag;
mod fenster;
#[cfg(test)]
mod tests;
mod vorgang;
pub(crate) use ableitung::Schema;
pub(crate) use bericht::dateien;
pub(crate) use fachauftrag::FACHAUFTRAG;
pub(crate) use fenster::Editor;
pub(crate) use vorgang::Vorgang;

type R<T> = Result<T, String>;

/// Wählbare Medien eines Trinkwassernetzes.
pub(crate) const MEDIEN: [(&str, &str); 2] =
    [("kalt", "Trinkwasser kalt"), ("warm", "Trinkwasser warm")];

/// Angaben zu einem Trinkwassernetz.
pub(crate) const NETZ: Form = Form {
    titel: "Netz",
    felder: &[],
    liste: "",
    spalten: &[],
    wahl: &[("medium", "Medium")],
    bezug: "",
};
/// Angaben zu einem Strang. Schlüssel ist eine seiner lotrechten Strecken.
pub(crate) const STRANG: Form = Form {
    titel: "Strang",
    felder: &[],
    liste: "",
    spalten: &[],
    wahl: &[("kennzeichen", "Kennzeichen")],
    bezug: "",
};
/// Nennweiten einer Strecke. Die Grenzen fangen nur Tippfehler ab.
pub(crate) const STRECKE: Form = Form {
    titel: "Nennweite",
    felder: &[
        feld("dn", "Nennweite DN", "1", 4., 3000.),
        feld("dn_rueck", "Nennweite DN der Zirkulation", "1", 4., 3000.),
        // PLN-19: für die Installationspläne. Null heißt ohne Dämmung.
        feld("daemmung", "Dämmdicke", "mm", 0., 500.),
    ],
    liste: "",
    spalten: &[],
    wahl: &[],
    bezug: "",
};
const KENNZEICHEN_ZEICHEN: usize = 16;

/// Festgehaltener Stand des Schemas. `zeilen` enthält alles, was das Schema
/// damals gezeigt hat. Damit lässt sich jede Abweichung benennen.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Stand {
    pub planindex: String,
    /// Eingaberevision, zu der der Stand gehört.
    pub revision: u32,
    pub zeilen: BTreeMap<String, String>,
}

/// Unterschied zwischen festgehaltenem Stand und Modell.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Vergleich {
    Ohne,
    Aktuell,
    /// Je Abweichung eine Zeile.
    Veraltet(Vec<String>),
}
impl Vergleich {
    pub fn neu(alt: Option<&Stand>, zeilen: &BTreeMap<String, String>) -> Self {
        let Some(alt) = alt else {
            return Self::Ohne;
        };
        let keys: BTreeSet<&String> = alt.zeilen.keys().chain(zeilen.keys()).collect();
        let liste: Vec<String> = keys
            .into_iter()
            .filter_map(|k| match (alt.zeilen.get(k), zeilen.get(k)) {
                (Some(a), Some(b)) if a == b => None,
                (Some(a), Some(b)) => Some(format!("{k} · bisher: {a} · jetzt: {b}")),
                (None, Some(b)) => Some(format!("{k} · neu: {b}")),
                (Some(a), None) => Some(format!("{k} · entfallen: {a}")),
                (None, None) => None,
            })
            .collect();
        if liste.is_empty() {
            Self::Aktuell
        } else {
            Self::Veraltet(liste)
        }
    }
    pub fn text(&self) -> String {
        match self {
            Self::Ohne => "Kein Stand festgehalten".into(),
            Self::Aktuell => "Festgehaltener Stand ist aktuell".into(),
            Self::Veraltet(l) if l.len() == 1 => "Veraltet · 1 Abweichung zum Modell".into(),
            Self::Veraltet(l) => format!("Veraltet · {} Abweichungen zum Modell", l.len()),
        }
    }
}

/// Alle Eingaben zum Strangschema. `revision` steigt mit jedem Vorgang.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Strangschema {
    pub revision: u32,
    /// Schlüssel ist die Nummer des Trinkwassernetzes.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub netze: BTreeMap<u16, Block>,
    /// Schlüssel ist eine lotrechte Strecke des Strangs.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub straenge: BTreeMap<u32, Block>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub strecken: BTreeMap<u32, Block>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stand: Option<Stand>,
}
impl Strangschema {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
    pub fn pruefe(&self) -> R<()> {
        if self.netze.len() > 999 || self.straenge.len() > 50_000 || self.strecken.len() > 100_000 {
            return Err("Strangschema · Zu viele Angaben.".into());
        }
        for (nr, b) in &self.netze {
            let was = format!("Strangschema · Trinkwasser {nr:02}");
            b.pruefe(&NETZ, &was)?;
            if b.text("medium")
                .is_some_and(|m| !MEDIEN.iter().any(|x| x.0 == m))
            {
                return Err(format!("{was} · Medium kalt oder warm wählen."));
            }
        }
        let mut namen = BTreeSet::new();
        for (id, b) in &self.straenge {
            let was = format!("Strangschema · Strecke {id}");
            b.pruefe(&STRANG, &was)?;
            if let Some(k) = b.text("kennzeichen") {
                if k.trim() != k || k.chars().count() > KENNZEICHEN_ZEICHEN {
                    return Err(format!(
                        "{was} · Kennzeichen mit höchstens {KENNZEICHEN_ZEICHEN} Zeichen angeben."
                    ));
                }
                if !namen.insert(k.to_lowercase()) {
                    return Err(format!(
                        "Strangschema · Kennzeichen {k} ist schon vergeben."
                    ));
                }
            }
        }
        for (id, b) in &self.strecken {
            b.pruefe(&STRECKE, &format!("Strangschema · Strecke {id}"))?;
        }
        if let Some(s) = &self.stand {
            let lang = |t: &String| t.chars().count() > 2000;
            if s.zeilen.len() > 200_000
                || lang(&s.planindex)
                || s.zeilen.iter().any(|(k, v)| lang(k) || lang(v))
            {
                return Err("Strangschema · Festgehaltenen Stand prüfen.".into());
            }
        }
        Ok(())
    }
}
