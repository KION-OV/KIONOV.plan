//! Die eine Fachoperation für Schnee und Wind am Standort. Der Dialog und der
//! KI-Agent ändern die Wahl nur damit.
use super::{lage, Eigen, Ort, Standortlasten, R};
use crate::app::Plan;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "vorgang", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Auftrag {
    /// Ersetzt die ganze Wahl. Sie gilt für die heutige Lage des Projekts.
    Festlegen {
        land: String,
        #[serde(default)]
        schneezone: String,
        #[serde(default)]
        windzone: String,
        #[serde(default)]
        gelaende: String,
        #[serde(default)]
        schnee: Option<Eigen>,
        #[serde(default)]
        wind: Option<Eigen>,
    },
    /// Danach gelten wieder Provinz oder Startannahme.
    Loeschen,
}
impl Auftrag {
    /// Neue Wahl für das Projekt an seinem heutigen Ort.
    pub(super) fn wahl(&self, ort: Option<Ort>) -> R<Standortlasten> {
        let neu = match self.clone() {
            Self::Festlegen { land, schneezone, windzone, gelaende, schnee, wind } => {
                Standortlasten { land, schneezone, windzone, gelaende, schnee, wind, ort }
            }
            Self::Loeschen => Standortlasten::default(),
        };
        neu.pruefe()?;
        if matches!(self, Self::Festlegen { .. })
            && neu.schneezone.is_empty()
            && neu.windzone.is_empty()
            && neu.gelaende.is_empty()
            && neu.schnee.is_none()
            && neu.wind.is_none()
        {
            return Err("Mindestens eine Zone oder einen eigenen Wert angeben.".into());
        }
        Ok(neu)
    }
}

impl Plan {
    /// Führt den Auftrag als einen Schritt im Änderungsverlauf aus.
    pub(crate) fn standortlasten_aendern(&mut self, a: &Auftrag) -> R<String> {
        let neu = a.wahl(lage(&self.doc, &self.book).ort)?;
        if neu == self.book.standortlasten {
            return Err("An Schnee und Wind ändert sich nichts.".into());
        }
        let mut book = self.book.clone();
        book.standortlasten = neu;
        self.try_commit_all(self.doc.clone(), book, false)?;
        Ok(match a {
            Auftrag::Festlegen { .. } => "Schnee und Wind für den Standort festgelegt.",
            Auftrag::Loeschen => "Wahl für Schnee und Wind gelöscht.",
        }
        .into())
    }
}
