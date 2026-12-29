//! Projektwahl für Ausführungspläne als eine Fachoperation. Oberfläche und
//! KI-Agent senden denselben [`Auftrag`], jeder ist ein Schritt im Verlauf.
use super::{Schreibweise, Sprachraum, Vorgaben};
use crate::agent::fachauftraege::{variante, zeile, Fachauftrag, Ruecknahme, Vorschau};
use crate::app::Plan;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

type R<T> = Result<T, String>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "auftrag", deny_unknown_fields)]
pub(crate) enum Auftrag {
    /// Schreibweise der Maße, Kürzel oder beides.
    Vorgaben {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        schreibweise: Option<Schreibweise>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sprachraum: Option<Sprachraum>,
    },
}
impl Auftrag {
    pub fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text).map_err(|e| format!("Auftrag für Ausführungspläne unlesbar: {e}"))
    }
    /// Neuer Stand ohne Seiteneffekt.
    pub fn anwenden(&self, alt: Vorgaben) -> R<Vorgaben> {
        let Self::Vorgaben { schreibweise, sprachraum } = self;
        let neu = Vorgaben {
            schreibweise: schreibweise.unwrap_or(alt.schreibweise),
            sprachraum: sprachraum.unwrap_or(alt.sprachraum),
        };
        if neu == alt {
            return Err("Die Ausführungspläne sind schon so eingestellt.".into());
        }
        Ok(neu)
    }
    pub fn ausfuehren(&self, p: &mut Plan) -> R<String> {
        let neu = self.anwenden(p.book.ausfuehrung)?;
        let mut book = p.book.clone();
        book.ausfuehrung = neu;
        p.try_commit_all(p.doc.clone(), book, false)?;
        Ok(format!("Ausführungspläne: Maße in {}, Kürzel für {}.", neu.schreibweise.titel(), neu.sprachraum.titel()))
    }
}

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "ausfuehrungsplaene",
    titel: "Ausführungspläne",
    beschreibung: "Schreibweise der Rohbaumaße und Kürzel für Höhen auf allen Ausführungsplänen festlegen.",
    anleitung: "Fachauftrag Ausführungspläne. „vorgaben“ stellt „schreibweise“ und „sprachraum“ für das ganze Projekt ein. „baumass“ schreibt Maße ab 1 m in Metern, darunter in Zentimetern, mit hochgestellten Millimetern. „millimeter“ schreibt alle Maße in Millimetern. „sprachraum“ bestimmt die Kürzel für Höhen. Nur die gewünschte Angabe nennen, die andere bleibt. Die Geometrie ändert sich nicht. Genau ein Auftrag je Antwort.",
    schema,
    auszug,
    vorschau,
    ausfuehren: |p, text| Auftrag::aus_json(text)?.ausfuehren(p),
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};
fn schema() -> Value {
    let wahl = |werte: Value| json!({ "type": "string", "enum": werte });
    let felder = json!({
        "schreibweise": wahl(json!(Schreibweise::ALLE)),
        "sprachraum": wahl(json!(Sprachraum::ALLE)),
    });
    json!({ "anyOf": [variante("auftrag", "vorgaben", &[], felder)] })
}
fn auszug(p: &Plan) -> R<Value> {
    let v = p.book.ausfuehrung;
    Ok(json!({ "schreibweise": v.schreibweise, "sprachraum": v.sprachraum }))
}
fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let alt = p.book.ausfuehrung;
    let neu = Auftrag::aus_json(text)?.anwenden(alt)?;
    let mut v = Vorschau { betroffen: vec!["Alle Ausführungspläne".into()], ..Default::default() };
    if neu.schreibweise != alt.schreibweise {
        v.aenderungen.push(zeile("Maße", Some(alt.schreibweise.titel().into()), Some(neu.schreibweise.titel().into())));
    }
    if neu.sprachraum != alt.sprachraum {
        v.aenderungen.push(zeile("Kürzel", Some(alt.sprachraum.titel().into()), Some(neu.sprachraum.titel().into())));
    }
    Ok(v)
}
