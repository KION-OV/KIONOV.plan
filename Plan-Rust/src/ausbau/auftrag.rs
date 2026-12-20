//! Gemeinsame Fachoperation für den Innenausbau. Dialog und Agent senden
//! denselben Auftrag. Er wird mit den Wänden der Ebene vollständig geprüft,
//! bevor der Projektstand wechselt, und landet als ein Schritt im Verlauf.
use super::{geometrie, typ, Ausbau, Innenausbau, Ort, R};
use crate::detail::Book;
use crate::kern::Doc;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "auftrag", deny_unknown_fields)]
pub enum Auftrag {
    /// Neues Bauteil mit einem Typ aus [`super::typen`].
    Anlegen {
        ebene: usize,
        typ: String,
        ort: Ort,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        waende: Vec<u32>,
    },
    /// Typwechsel innerhalb derselben Bauteilart.
    Typ { ausbau: u32, typ: String },
    /// Neuer Raum oder Bereich.
    Ort { ausbau: u32, ort: Ort },
    /// Wandbekleidung nur an diesen Wänden. Leer: alle Raumwände.
    Waende { ausbau: u32, waende: Vec<u32> },
    Entfernen { ausbau: u32 },
}

impl Auftrag {
    pub fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text).map_err(|e| format!("Ausbauauftrag unlesbar: {e}"))
    }

    /// Reine Fachoperation ohne Seiteneffekt. Liefert neuen Stand und Meldung.
    pub fn anwenden(&self, doc: &Doc, book: &Book) -> R<(Innenausbau, String)> {
        let alt = &book.ausbau;
        let mut neu = alt.clone();
        let nehmen = |n: &mut Innenausbau, id: u32| -> R<Ausbau> {
            n.liste.remove(&id).ok_or_else(|| format!("Innenausbau {id} gibt es nicht."))
        };
        let (a, text) = match self {
            Self::Anlegen { ebene, typ: t, ort, waende } => {
                let t = typ(t).ok_or_else(|| format!("Ausbautyp {t} unbekannt."))?;
                let ebenen = book.house.as_ref().map_or(1, |h| h.levels.len());
                if *ebene >= ebenen {
                    return Err(format!("Ebene {ebene} gibt es nicht."));
                }
                let a = Ausbau {
                    id: neu.naechste_id(),
                    ebene: *ebene,
                    typ: t.clone(),
                    ort: ort.clone(),
                    waende: waende.clone(),
                };
                let text = format!("{} angelegt · {}", a.name(), t.titel());
                (Some(a), text)
            }
            Self::Typ { ausbau, typ: t } => {
                let t = typ(t).ok_or_else(|| format!("Ausbautyp {t} unbekannt."))?;
                let mut a = nehmen(&mut neu, *ausbau)?;
                if t.art != a.art() {
                    return Err(format!("{} ist kein {}.", t.id, a.art().label()));
                }
                a.typ = t.clone();
                let text = format!("{} · Typ {}", a.name(), t.titel());
                (Some(a), text)
            }
            Self::Ort { ausbau, ort } => {
                let mut a = nehmen(&mut neu, *ausbau)?;
                a.ort = ort.clone();
                let text = format!(
                    "{} · {}",
                    a.name(),
                    match ort {
                        Ort::Raum { .. } => "neuer Raum",
                        Ort::Bereich { .. } => "neuer Bereich",
                    }
                );
                (Some(a), text)
            }
            Self::Waende { ausbau, waende } => {
                let mut a = nehmen(&mut neu, *ausbau)?;
                let mut w = waende.clone();
                w.sort_unstable();
                w.dedup();
                a.waende = w;
                let text = if a.waende.is_empty() {
                    format!("{} · an allen Raumwänden", a.name())
                } else {
                    format!("{} · an {} Wand/Wänden", a.name(), a.waende.len())
                };
                (Some(a), text)
            }
            Self::Entfernen { ausbau } => {
                let a = nehmen(&mut neu, *ausbau)?;
                (None, format!("{} entfernt", a.name()))
            }
        };
        if let Some(a) = a {
            a.pruefe().map_err(|e| format!("{}: {e} Keine Änderung.", a.name()))?;
            let (id, ebene) = (a.id, a.ebene);
            neu.liste.insert(id, a);
            let mut probe = book.clone();
            probe.ausbau = neu.clone();
            geometrie::pruefe_ebene(doc, &probe, ebene, &[id]).map_err(|e| format!("{e} Keine Änderung."))?;
        }
        Ok((neu, text))
    }

    /// Übernimmt den Auftrag in das Projekt als ein zurücknehmbarer Schritt.
    pub fn ausfuehren(&self, p: &mut crate::app::Plan) -> R<String> {
        Self::ausfuehren_alle(std::slice::from_ref(self), p)
    }

    /// Mehrere Aufträge als ein Schritt. Scheitert einer, bleibt alles.
    pub fn ausfuehren_alle(liste: &[Self], p: &mut crate::app::Plan) -> R<String> {
        let mut book = p.book.clone();
        let mut texte = Vec::new();
        for a in liste {
            let (neu, text) = a.anwenden(&p.doc, &book)?;
            book.ausbau = neu;
            texte.push(text);
        }
        let text = texte.join(" · ");
        p.install_ready(p.doc.clone(), book, false);
        p.note(format!("{text}. Strg+Z nimmt es zurück."), false);
        Ok(text)
    }
}
