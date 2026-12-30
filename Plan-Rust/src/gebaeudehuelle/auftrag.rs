//! Fachaufträge zu Wärmebrücken. Fenster und KI-Agent verwenden denselben
//! [`Auftrag`]. Er wird vollständig geprüft, bevor der Projektstand wechselt,
//! und ist ein Schritt im Verlauf (Strg+Z).
use super::stand::heutige_typen;
use super::{Bezug, Pauschale, Psi, R};
use crate::app::Plan;
use crate::detail::Book;
use crate::heizlast::Quelle;
use crate::kern::Doc;
use crate::zonen::zahl;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "auftrag", deny_unknown_fields)]
pub(crate) enum Auftrag {
    /// Kennwert ψ in W/(m·K) für alle Anschlüsse eines Typs.
    Kennwert { typ: String, wert: f64, bezug: Bezug, quelle: Quelle },
    /// Der Anschlusstyp ist danach wieder offen.
    KennwertEntfernen { typ: String },
    /// Eigener Zuschlag in W/(m²K), solange Kennwerte fehlen.
    Pauschale { wert: f64, quelle: Quelle },
    /// Zurück zur Startannahme.
    PauschaleZuruecksetzen,
}

impl Auftrag {
    pub fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text).map_err(|e| format!("Auftrag zu Wärmebrücken unlesbar: {e}"))
    }

    /// Reine Fachoperation ohne Seiteneffekt: der neue Projektstand und die
    /// Meldung.
    pub fn anwenden(&self, d: &Doc, book: &Book) -> R<(Book, String)> {
        let mut b = book.clone();
        let w = &mut b.waermebruecken;
        let text = match self {
            Self::Kennwert { typ, wert, bezug, quelle } => {
                let t = (heutige_typen(d, book)?.into_iter().find(|t| t.kennung == *typ))
                    .ok_or("Diesen Anschluss gibt es im Modell nicht oder nicht mehr.")?;
                let gleich = |k: &Psi| k.wert == *wert && k.bezug == *bezug && k.quelle == *quelle;
                if w.kennwerte.get(typ).is_some_and(gleich) {
                    return Err("Der Auftrag ändert nichts.".into());
                }
                let titel: String = t.titel().chars().take(300).collect();
                let eingabe = w.naechste()?;
                w.kennwerte.insert(typ.clone(), Psi { titel, wert: *wert, bezug: *bezug, quelle: quelle.clone(), eingabe });
                format!("Kennwert ψ {} W/(m·K) für {}", zahl(*wert, 3), t.art.titel())
            }
            Self::KennwertEntfernen { typ } => {
                let k = w.kennwerte.remove(typ).ok_or("Für diesen Anschluss ist kein Kennwert eingetragen.")?;
                format!("Kennwert für {} entfernt", k.titel.split(" · ").next().unwrap_or("den Anschluss"))
            }
            Self::Pauschale { wert, quelle } => {
                if w.pauschale.as_ref().is_some_and(|p| p.wert == *wert && p.quelle == *quelle) {
                    return Err("Der Auftrag ändert nichts.".into());
                }
                let eingabe = w.naechste()?;
                w.pauschale = Some(Pauschale { wert: *wert, quelle: quelle.clone(), eingabe });
                format!("Pauschaler Zuschlag {} W/(m²K)", zahl(*wert, 3))
            }
            Self::PauschaleZuruecksetzen => {
                w.pauschale.take().ok_or("Es gilt schon die Startannahme.")?;
                "Pauschaler Zuschlag zurück auf der Startannahme".into()
            }
        };
        w.pruefe()?;
        Ok((b, text))
    }

    pub fn ausfuehren(&self, p: &mut Plan) -> R<String> {
        if p.proposal.is_some() {
            return Err("Bitte zuerst den offenen Vorschlag abschließen.".into());
        }
        let (book, text) = self.anwenden(&p.doc, &p.book)?;
        p.try_commit_all(p.doc.clone(), book, false)?;
        p.note(format!("{text}. Strg+Z nimmt es zurück."), false);
        Ok(text)
    }
}
