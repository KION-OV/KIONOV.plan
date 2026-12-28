//! Ausgabe und Preisstand des Projekts. Der Katalog selbst bleibt außerhalb,
//! das Projekt nennt nur, womit gerechnet wurde.
use super::{bestand, Ausgabe, Katalog, R};
use crate::app::Plan;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Projektpreise {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ausgabe: Option<Ausgabe>,
    /// Datum der Veröffentlichung als JJJJ-MM-TT. Leer, wenn nicht belegt.
    pub preisstand: String,
    /// Prüfsumme des Kataloginhalts bei der Festlegung.
    pub inhalt: String,
}

/// Womit das Projekt gerade rechnen kann.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Projektstand {
    /// Festgelegte Ausgabe, Inhalt unverändert.
    Bereit(Arc<Katalog>),
    /// Festgelegte Ausgabe, aber der Katalog hier hat einen anderen Inhalt.
    Abweichend(Arc<Katalog>),
    /// Noch nichts festgelegt. Die neueste geladene Ausgabe ist ein Vorschlag.
    Vorschlag(Arc<Katalog>),
    /// Die festgelegte Ausgabe ist auf diesem Rechner nicht geladen.
    FehltHier(Ausgabe),
    /// Auf diesem Rechner ist kein Katalog geladen.
    OhneKatalog,
}
impl Projektstand {
    pub fn katalog(&self) -> Option<&Arc<Katalog>> {
        match self {
            Self::Bereit(k) | Self::Abweichend(k) | Self::Vorschlag(k) => Some(k),
            Self::FehltHier(_) | Self::OhneKatalog => None,
        }
    }
    /// Was los ist und was hilft, wenn etwas zu tun ist.
    pub fn hinweis(&self) -> Option<(String, &'static str)> {
        Some(match self {
            Self::Bereit(_) => return None,
            Self::Abweichend(k) => (
                format!(
                    "Der Preiskatalog {} auf diesem Rechner hat andere Texte oder Preise als bei der Festlegung.",
                    k.kopf.ausgabe.text()
                ),
                "Die Ausgabe für das Projekt neu festlegen und die Preise prüfen.",
            ),
            Self::Vorschlag(k) => (
                format!(
                    "Für das Projekt ist noch keine Ausgabe der Richtpreise festgelegt. Gerechnet wird mit {}.",
                    k.kopf.ausgabe.text()
                ),
                "Unter „Richtpreise“ die Ausgabe für das Projekt festlegen.",
            ),
            Self::FehltHier(a) => (
                format!(
                    "Das Projekt verwendet die Richtpreise {}. Sie fehlen auf diesem Rechner.",
                    a.text()
                ),
                "Unter „Richtpreise“ die amtlichen Dateien dieser Ausgabe laden.",
            ),
            Self::OhneKatalog => (
                "Auf diesem Rechner ist noch kein Richtpreisverzeichnis geladen.".into(),
                "Unter „Richtpreise“ die amtlichen Dateien des Landes laden.",
            ),
        })
    }
}

impl Projektpreise {
    pub fn is_empty(&self) -> bool {
        self == &Self::default()
    }
    pub fn pruefe(&self) -> R<()> {
        let tag = self.preisstand.as_str();
        let datum = tag.is_empty()
            || (tag.len() == 10 && tag.bytes().all(|b| b.is_ascii_digit() || b == b'-'));
        let summe = self.inhalt.len() == 64 && self.inhalt.bytes().all(|b| b.is_ascii_hexdigit());
        match &self.ausgabe {
            None if self.is_empty() => Ok(()),
            Some(a) if datum && summe => a.pruefe(),
            _ => Err("Die Angabe zu den Richtpreisen im Projekt ist ungültig.".into()),
        }
    }
    /// Stand mit den geladenen Katalogen.
    pub fn stand(&self) -> Projektstand {
        self.stand_mit(&bestand::alle())
    }
    /// Stand mit einer eigenen Liste, die neueste Ausgabe zuletzt.
    pub fn stand_mit(&self, geladen: &[Arc<Katalog>]) -> Projektstand {
        let Some(a) = &self.ausgabe else {
            return match geladen.last() {
                Some(k) => Projektstand::Vorschlag(k.clone()),
                None => Projektstand::OhneKatalog,
            };
        };
        match geladen.iter().find(|k| k.kopf.ausgabe == *a) {
            Some(k) if k.kopf.inhalt == self.inhalt => Projektstand::Bereit(k.clone()),
            Some(k) => Projektstand::Abweichend(k.clone()),
            None => Projektstand::FehltHier(a.clone()),
        }
    }
    /// Lesbar für Vorschau und Rückmeldung.
    pub fn text(&self) -> String {
        match &self.ausgabe {
            None => "nicht festgelegt".into(),
            Some(a) if self.preisstand.is_empty() => format!("Ausgabe {}", a.text()),
            Some(a) => format!("Ausgabe {} · Preisstand {}", a.text(), datum(&self.preisstand)),
        }
    }
}
/// 2026-06-30 als 30.06.2026.
pub(super) fn datum(iso: &str) -> String {
    match iso.split('-').collect::<Vec<_>>()[..] {
        [j, m, t] => format!("{t}.{m}.{j}"),
        _ => iso.to_owned(),
    }
}

/// Gemeinsame Fachoperation für Oberfläche und KI-Agent.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "vorgang", deny_unknown_fields)]
pub(crate) enum Auftrag {
    /// Das Projekt rechnet mit dieser geladenen Ausgabe.
    Festlegen { ausgabe: Ausgabe },
    Aufheben {},
}
impl Auftrag {
    pub fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text)
            .map_err(|e| format!("Der Auftrag zu den Richtpreisen ist unlesbar: {e}"))
    }
    /// Neuer Projektteil und eine Zeile für Vorschau und Rückmeldung.
    pub fn anwenden(
        &self,
        alt: &Projektpreise,
        geladen: &[Arc<Katalog>],
    ) -> R<(Projektpreise, String)> {
        let neu = match self {
            Self::Aufheben {} => Projektpreise::default(),
            Self::Festlegen { ausgabe } => {
                let k = geladen
                    .iter()
                    .find(|k| k.kopf.ausgabe == *ausgabe)
                    .ok_or_else(|| {
                        format!(
                            "Die Richtpreise {} sind auf diesem Rechner nicht geladen.",
                            ausgabe.text()
                        )
                    })?;
                Projektpreise {
                    ausgabe: Some(ausgabe.clone()),
                    preisstand: k.kopf.gueltigkeit().ab.unwrap_or_default(),
                    inhalt: k.kopf.inhalt.clone(),
                }
            }
        };
        if neu == *alt {
            return Err("Das ist für das Projekt schon so festgelegt.".into());
        }
        neu.pruefe()?;
        let text = format!("Richtpreise im Projekt: {}.", neu.text());
        Ok((neu, text))
    }
}
impl Plan {
    /// Führt den Auftrag als einen Rücknahmeschritt aus.
    pub(crate) fn richtpreise_ausfuehren(&mut self, a: &Auftrag) -> R<String> {
        let (neu, text) = a.anwenden(&self.book.richtpreise, &bestand::alle())?;
        let mut b = self.book.clone();
        b.richtpreise = neu;
        self.try_commit_all(self.doc.clone(), b, false)?;
        self.note(text.as_str(), false);
        Ok(text)
    }
}
