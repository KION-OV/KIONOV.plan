//! Gemeinsame Fachoperation für Dacheinbauten. Bedienung und KI-Agent
//! übergeben denselben Vorgang, auch als JSON mit `"vorgang"`. Die Prüfung
//! liefert eine Vorschau. Übernommen wird sie als ein Schritt der
//! Projektgeschichte, Strg+Z nimmt ihn zurück.
use super::*;
use crate::app::Plan;
use crate::baukoerper::dach::{daecher, neu_erzeugen};
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "vorgang", deny_unknown_fields)]
pub(crate) enum Vorgang {
    /// Neuer Einbau oder neue Angaben für den Einbau mit derselben Kennung.
    Setzen { einbau: Einbau },
    /// Neue Mitte im Grundriss, alle anderen Angaben bleiben.
    Versetzen { id: String, ort: Pt },
    Entfernen { id: String },
}

impl Vorgang {
    pub fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text).map_err(|e| format!("Dacheinbau unlesbar: {e}"))
    }

    /// Reine Fachoperation ohne Seiteneffekt. Ein Einbau, der nicht passt,
    /// wird mit Grund abgelehnt.
    pub fn anwenden(&self, alt: &Book) -> R<(Book, String)> {
        // BIM-37: Eine übernommene Durchdringung wird am Schornstein geändert.
        let (Self::Setzen { einbau: Einbau { id, .. } } | Self::Versetzen { id, .. } | Self::Entfernen { id }) = self;
        if let Some(zug) = crate::schornstein::fuehrt(alt, id) {
            return Err(format!("Diese Dachöffnung folgt {zug}. Bitte am Schornstein ändern."));
        }
        let mut book = alt.clone();
        let liste = &mut book.dacheinbauten.liste;
        let platz = |id: &str| -> R<usize> {
            let i = alt.dacheinbauten.liste.iter().position(|e| e.id == *id);
            i.ok_or_else(|| "Der Dacheinbau fehlt.".into())
        };
        let (id, text) = match self {
            Self::Setzen { einbau } => {
                einbau.pruefe()?;
                if !daecher(alt).iter().any(|d| d.id == einbau.dach) {
                    return Err(format!("{} · Das Dach fehlt.", einbau.name));
                }
                let mut neu = einbau.clone();
                neu.name = neu.name.trim().into();
                let text = match liste.iter_mut().find(|e| e.id == einbau.id) {
                    Some(e) => {
                        // Den Flächenbezug bestimmt das Programm aus der Lage.
                        neu.flaeche = e.flaeche;
                        *e = neu;
                        "geändert"
                    }
                    None => {
                        liste.push(neu);
                        "eingesetzt"
                    }
                };
                (Some(&einbau.id), format!("{} {text}", einbau.name.trim()))
            }
            Self::Versetzen { id, ort } => {
                let e = &mut liste[platz(id)?];
                e.ort = *ort;
                (Some(id), format!("{} versetzt", e.name))
            }
            Self::Entfernen { id } => (None, format!("{} entfernt", liste.remove(platz(id)?).name)),
        };
        if book.dacheinbauten == alt.dacheinbauten {
            return Err("Die Angaben zum Dacheinbau sind unverändert.".into());
        }
        book.dacheinbauten.pruefe()?;
        // Betroffen sind das alte und das neue Dach, falls es wechselt.
        let kennung = match self {
            Self::Setzen { einbau } => &einbau.id,
            Self::Versetzen { id, .. } | Self::Entfernen { id } => id,
        };
        let vorher = alt.dacheinbauten.einbau(kennung);
        let nachher = book.dacheinbauten.einbau(kennung);
        let betroffen: BTreeSet<String> = vorher.iter().chain(&nachher).map(|e| e.dach.clone()).collect();
        let bisher = auswerten(alt);
        let jetzt = auswerten(&book);
        if let Some(m) = id.and_then(|id| jetzt.iter().find(|s| s.einbau.id == *id)).and_then(Stand::meldung) {
            return Err(format!("{m}."));
        }
        // Ein Nachbar mit eigenem Mindestabstand darf nicht ungültig werden.
        for s in &jetzt {
            let passte = bisher.iter().any(|v| v.einbau.id == s.einbau.id && v.gueltig());
            if let Some(m) = s.meldung().filter(|_| passte) {
                return Err(format!("Danach passt ein anderer Einbau nicht mehr: {m}."));
            }
        }
        for dach in betroffen.iter().filter(|d| daecher(alt).iter().any(|x| x.id == **d)) {
            neu_erzeugen(&mut book, dach)?;
        }
        Ok((book, text))
    }
}

/// Geprüfte, noch nicht übernommene Änderung.
pub(crate) struct Wechsel {
    pub book: Book,
    pub text: String,
    /// Alle Einbauten nach der Änderung.
    pub ergebnis: Vec<Stand>,
    epoch: u64,
}

impl Plan {
    /// Prüft mehrere Vorgänge zusammen. Scheitert einer, bleibt alles.
    pub(crate) fn dacheinbau_pruefen(&self, liste: &[Vorgang]) -> R<Wechsel> {
        if liste.is_empty() {
            return Err("Kein Vorgang zu Dacheinbauten.".into());
        }
        let mut book = self.book.clone();
        let mut texte = Vec::new();
        for v in liste {
            let (neu, text) = v.anwenden(&book)?;
            book = neu;
            texte.push(text);
        }
        // Innenwände mit Dachanschluss dürfen nicht unter einer Öffnung enden.
        book.volumes.forms.verify(&self.doc, &book)?;
        let text = texte.join(" · ") + &crate::solar::pruefhinweis(&self.book, &book);
        Ok(Wechsel { ergebnis: auswerten(&book), book, text, epoch: self.revision.epoch() })
    }
    pub(crate) fn dacheinbau_uebernehmen(&mut self, w: Wechsel) -> R<String> {
        if w.epoch != self.revision.epoch() {
            return Err("Das Modell wurde inzwischen geändert. Dacheinbau erneut prüfen.".into());
        }
        self.try_commit_all(self.doc.clone(), w.book, false)?;
        self.note(format!("{}. Strg+Z nimmt es zurück.", w.text), false);
        Ok(w.text)
    }
    /// Prüfen und Übernehmen in einem Schritt, für Bedienung und KI-Agent.
    pub(crate) fn dacheinbau_setzen(&mut self, liste: &[Vorgang]) -> R<String> {
        let w = self.dacheinbau_pruefen(liste)?;
        self.dacheinbau_uebernehmen(w)
    }
}
