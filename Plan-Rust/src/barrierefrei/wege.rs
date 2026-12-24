//! Angaben zu barrierefreien Wegen im Projekt und ihr gemeinsamer Auftrag.
//! Hand und Agent ändern sie nur über [`Wegauftrag`]. Das Modul enthält keine
//! Normwerte: Jeder Grenzwert ist eine Eingabe mit Fundstelle und gilt für
//! ein gewähltes Regelprofil.
use super::R;
use crate::app::Plan;
use crate::detail::Book;
use crate::kern::Doc;
use crate::wegsuche::grenzwert::{Angabe, Grenzwert};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Größen mit einem Grenzwert aus dem Regelprofil.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Groesse {
    #[default]
    Tuerbreite,
    Tuerhoehe,
    /// Flure, Durchgangsräume und Engstellen darin.
    Durchgangsbreite,
    Raumhoehe,
}
impl Groesse {
    pub const ALLE: [Self; 4] = [
        Self::Tuerbreite,
        Self::Tuerhoehe,
        Self::Durchgangsbreite,
        Self::Raumhoehe,
    ];
    pub fn titel(self) -> &'static str {
        match self {
            Self::Tuerbreite => "Lichte Türbreite mindestens",
            Self::Tuerhoehe => "Lichte Türhöhe mindestens",
            Self::Durchgangsbreite => "Lichte Durchgangsbreite mindestens",
            Self::Raumhoehe => "Lichte Raumhöhe mindestens",
        }
    }
    /// Kurze Bezeichnung für die Auswahl.
    pub fn kurz(self) -> &'static str {
        match self {
            Self::Tuerbreite => "Türbreite",
            Self::Tuerhoehe => "Türhöhe",
            Self::Durchgangsbreite => "Durchgangsbreite",
            Self::Raumhoehe => "Raumhöhe",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Wege {
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) grenzwerte: BTreeMap<Groesse, Grenzwert>,
}
impl Wege {
    pub fn is_empty(&self) -> bool {
        self.grenzwerte.is_empty()
    }
    pub(crate) fn pruefe(&self) -> R<()> {
        for (g, w) in &self.grenzwerte {
            w.pruefe().map_err(|e| format!("{}: {e}", g.titel()))?;
        }
        Ok(())
    }
    /// Gültiger Grenzwert oder der Grund, warum der Vergleich offen bleibt.
    pub(crate) fn grenze(&self, book: &Book, g: Groesse) -> R<&Grenzwert> {
        crate::wegsuche::grenzwert::gueltig(self.grenzwerte.get(&g), &book.regelwerk, g.titel())
    }
}

/// Änderung an den Angaben zu barrierefreien Wegen.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "auftrag", deny_unknown_fields)]
pub(crate) enum Wegauftrag {
    GrenzwertSetzen { groesse: Groesse, angabe: Angabe },
    GrenzwertEntfernen { groesse: Groesse },
}
impl Wegauftrag {
    #[cfg_attr(not(test), allow(dead_code))] // Eingang für den Agenten.
    pub fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text).map_err(|e| format!("Auftrag zu Wegen unlesbar: {e}"))
    }

    /// Reine Fachoperation ohne Seiteneffekt. Liefert neuen Stand und Meldung.
    pub fn anwenden(&self, _doc: &Doc, book: &Book) -> R<(Wege, String)> {
        let mut neu = book.barrierefrei.wege.clone();
        let text = match self {
            Self::GrenzwertSetzen { groesse, angabe } => {
                let g = angabe.binden(&book.regelwerk)?;
                let text = format!("{} {}", groesse.titel(), g.anzeige());
                neu.grenzwerte.insert(*groesse, g);
                text
            }
            Self::GrenzwertEntfernen { groesse } => {
                neu.grenzwerte
                    .remove(groesse)
                    .ok_or("Dieser Grenzwert ist bereits offen.")?;
                format!("{} entfernt, der Vergleich ist offen", groesse.titel())
            }
        };
        neu.pruefe()?;
        if neu == book.barrierefrei.wege {
            return Err("Der Auftrag ändert nichts.".into());
        }
        Ok((neu, text))
    }

    /// Prüft und übernimmt als einen Schritt im Verlauf.
    pub fn ausfuehren(&self, p: &mut Plan) -> R<String> {
        let (neu, text) = self.anwenden(&p.doc, &p.book)?;
        let mut book = p.book.clone();
        book.barrierefrei.wege = neu;
        p.try_commit_all(p.doc.clone(), book, false)?;
        p.note(format!("{text}. Strg+Z nimmt es zurück."), false);
        Ok(text)
    }
}
