//! Eingegebene Freiräume je Fenster und die Fachoperation dazu. Hand und
//! Agent verwenden denselben [`Befehl`].
use super::{ableiten, Fensteranschluss, R};
use crate::{
    app::Plan,
    detail::Book,
    kern::{Doc, Kind},
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

/// Freiräume zwischen Rohbau und Stock und Anschlag der äußeren Laibung in
/// Millimetern. Leere Felder folgen Fenstertyp, Detail oder Wandaufbau.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Freiraum {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fuge_seitlich: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fuge_oben: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fuge_unten: Option<f64>,
    /// Überdeckung des Stocks durch die äußere Laibung, ab Stockkante.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub anschlag_seitlich: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub anschlag_oben: Option<f64>,
    /// Woher die Maße stammen, etwa Aufmaß oder Einbauanleitung. Ohne Quelle
    /// bleiben sie als ungeklärt gekennzeichnet.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub quelle: String,
}
impl Freiraum {
    /// Felder mit Bezeichnung und Eingabegrenze. Die Fugen folgen den Grenzen
    /// des Rahmenprofils aus BIM-14, der Anschlag begrenzt nur Tippfehler.
    pub(crate) fn felder(&self) -> [(&'static str, Option<f64>, f64); 5] {
        [
            ("Fuge seitlich", self.fuge_seitlich, 50.),
            ("Fuge oben", self.fuge_oben, 50.),
            ("Fuge unten", self.fuge_unten, 100.),
            ("Anschlag seitlich", self.anschlag_seitlich, 200.),
            ("Anschlag oben", self.anschlag_oben, 200.),
        ]
    }
    pub(crate) fn leer(&self) -> bool {
        self.felder().iter().all(|f| f.1.is_none())
    }
    pub(crate) fn pruefe(&self) -> R<()> {
        for (name, wert, max) in self.felder() {
            if wert.is_some_and(|v| !v.is_finite() || !(0. ..=max).contains(&v)) {
                return Err(format!("{name} liegt außerhalb des Eingabebereichs 0 bis {max} mm."));
            }
        }
        if self.quelle.chars().count() > 200 {
            return Err("Die Quelle der Freiräume ist länger als 200 Zeichen.".into());
        }
        Ok(())
    }
}

/// Freiräume aller Fenster nach Bauteilnummer.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Freiraeume(BTreeMap<u32, Freiraum>);
impl Freiraeume {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub(crate) fn zu(&self, id: u32) -> Option<&Freiraum> {
        self.0.get(&id)
    }
    /// Die Kopie eines Fensters bekommt dieselben Freiräume wie das Original.
    pub(crate) fn kopieren(&mut self, von: u32, nach: u32) {
        if let Some(f) = self.0.get(&von).cloned() {
            self.0.insert(nach, f);
        }
    }
    /// BIM-35 · Übernimmt die Freiräume eines Raumtyps oder entfernt sie.
    pub(crate) fn eintragen(&mut self, id: u32, wert: Option<Freiraum>) {
        match wert {
            Some(f) => self.0.insert(id, f),
            None => self.0.remove(&id),
        };
    }
    /// Nur die Einträge der genannten Bauteile.
    pub(crate) fn auszug(&self, ids: impl Iterator<Item = u32>) -> Self {
        Self(ids.filter_map(|id| self.0.get(&id).map(|f| (id, f.clone()))).collect())
    }
    /// Entfernt Freiräume, deren Fenster es nicht mehr gibt.
    pub(crate) fn abgleichen(&mut self, arten: &HashMap<u32, Kind>) {
        self.0.retain(|id, _| arten.get(id) == Some(&Kind::Window));
    }
    pub(crate) fn pruefe(&self) -> R<()> {
        self.0.iter().try_for_each(|(id, f)| f.pruefe().map_err(|e| format!("F-{id:02}: {e}")))
    }
}

/// Fachoperation für Hand und Agent. JSON-Form zum Beispiel
/// `{"befehl":"setzen","teil":7,"freiraum":{"fuge_oben":15,"quelle":"Aufmaß"}}`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "befehl", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Befehl {
    /// Ersetzt die Freiräume des Fensters vollständig.
    Setzen { teil: u32, freiraum: Freiraum },
    /// Entfernt die Eingabe. Es gelten wieder Fenstertyp und Aufbau.
    Zuruecksetzen { teil: u32 },
}
impl Befehl {
    /// Einstieg für Agenten. Der Agentenkanal ist noch nicht angeschlossen.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text).map_err(|e| format!("Freiraum nicht lesbar: {e}"))
    }
    /// Vorschau ohne Seiteneffekt: neues Projektbuch, die daraus abgeleiteten
    /// Anschlüsse und die Meldung.
    pub(crate) fn anwenden(&self, doc: &Doc, book: &Book) -> R<(Book, Fensteranschluss, String)> {
        let mut neu = book.clone();
        let (teil, text) = match self {
            Self::Setzen { teil, freiraum } => {
                freiraum.pruefe()?;
                if freiraum.leer() {
                    return Err("Mindestens ein Freiraum braucht ein Maß.".into());
                }
                let quelle = freiraum.quelle.trim().to_owned();
                neu.freiraeume.0.insert(*teil, Freiraum { quelle, ..freiraum.clone() });
                (*teil, "Freiräume übernommen")
            }
            Self::Zuruecksetzen { teil } => {
                if neu.freiraeume.0.remove(teil).is_none() {
                    return Err("Für dieses Fenster sind keine Freiräume eingegeben.".into());
                }
                (*teil, "Freiräume zurückgesetzt")
            }
        };
        let daten = ableiten(doc, &neu, teil)?;
        Ok((neu, daten, format!("F-{teil:02} · {text}.")))
    }
}

impl Plan {
    /// Gemeinsamer Weg für Hand und Agent. Ein Schritt im Verlauf, das
    /// Register aus DET-01 meldet die betroffenen Anschlüsse.
    pub(crate) fn freiraum(&mut self, befehl: &Befehl) -> R<String> {
        if self.proposal.is_some() {
            return Err("Zuerst den offenen Vorschlag übernehmen oder verwerfen.".into());
        }
        let (book, _, text) = befehl.anwenden(&self.doc, &self.book)?;
        self.try_commit_all(self.doc.clone(), book, true)?;
        Ok(text)
    }
}
