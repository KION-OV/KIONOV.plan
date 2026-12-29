//! Gemeinsame Fachoperation für den Innenausbau. Dialog und Agent senden
//! denselben Auftrag. Er wird mit den Wänden der Ebene vollständig geprüft,
//! bevor der Projektstand wechselt, und landet als ein Schritt im Verlauf.
use super::{geometrie, typ, verlegung, Art, Ausbau, Innenausbau, Ort, Revision, Verlegung, R};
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
    /// BIM-41: Aufbauhöhe, Unterkante der Decke, Höhe der Bekleidung oder der
    /// Sockelleiste, siehe [`Ausbau::hoehe`]. `null`: Dicke des Typs, volle Wandhöhe.
    Hoehe { ausbau: u32, hoehe: Option<f64> },
    /// BIM-41: Feldraster von Decke oder Doppelboden, `null` ohne Raster.
    Feld { ausbau: u32, feld: Option<[f64; 2]> },
    /// BIM-41: Alle Revisionsöffnungen des Bauteils.
    Revision { ausbau: u32, oeffnungen: Vec<Revision> },
    /// PLN-17: Verlegerichtung, Verband, Fugen, Gefälle und Abläufe des
    /// Fußbodens. `null` entfernt alle Angaben.
    Verlegen { ausbau: u32, verlegung: Option<Verlegung> },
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
                    hoehe: super::vorgabe(&t.id).0,
                    feld: super::vorgabe(&t.id).1,
                    revision: vec![],
                    verlegung: None,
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
                // PLN-17: Format und Verband gehören zum Belag, Fugen und Abläufe
                // zum Raum.
                let belag = |t: &super::Typ| t.schichten.last().map(|s| s.name.clone());
                if belag(&a.typ) != belag(t) {
                    if let Some(v) = &mut a.verlegung {
                        (v.muster, v.format) = (None, None);
                    }
                    a.verlegung = a.verlegung.filter(|v| !v.is_empty());
                }
                a.typ = t.clone();
                // BIM-41: Eingestellte Höhe und Felder bleiben, wenn der neue Typ sie kennt.
                let (hoehe, feld) = super::vorgabe(&t.id);
                let hohl = !a.art().an_wand() && t.einstellbar();
                a.hoehe = if hohl || a.art().an_wand() { a.hoehe.or(hoehe) } else { None };
                a.feld = feld.and_then(|f| a.feld.or(Some(f)));
                if !hohl {
                    a.revision.clear();
                }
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
            Self::Hoehe { ausbau, hoehe } => {
                let mut a = nehmen(&mut neu, *ausbau)?;
                a.hoehe = if a.art() == Art::Sockel { hoehe.or(super::vorgabe(&a.typ.id).0) } else { *hoehe };
                let was = match a.art() {
                    Art::Boden => "Aufbauhöhe",
                    Art::Decke => "Unterkante",
                    Art::Wand | Art::Sockel => "Höhe",
                };
                let text = match a.hoehe {
                    Some(h) => format!("{} · {was} {} m", a.name(), super::ansicht::komma(h, 3)),
                    None => format!("{} · {was} wie im Typ", a.name()),
                };
                (Some(a), text)
            }
            Self::Feld { ausbau, feld } => {
                let mut a = nehmen(&mut neu, *ausbau)?;
                a.feld = *feld;
                let text = match feld {
                    Some([b, l]) => format!("{} · Felder {:.0} × {:.0} mm", a.name(), b * 1000., l * 1000.),
                    None => format!("{} · ohne Felder", a.name()),
                };
                (Some(a), text)
            }
            Self::Revision { ausbau, oeffnungen } => {
                let mut a = nehmen(&mut neu, *ausbau)?;
                a.revision = oeffnungen.clone();
                let text = format!("{} · Revisionsöffnungen: {}", a.name(), a.revision.len());
                (Some(a), text)
            }
            Self::Verlegen { ausbau, verlegung } => {
                let mut a = nehmen(&mut neu, *ausbau)?;
                a.verlegung = verlegung.clone().filter(|v| !v.is_empty());
                let text = format!("{} · {}", a.name(), a.verlegung.clone().unwrap_or_default().text());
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
            // BIM-41: Beim Setzen muss jede Öffnung passen. Nach einem späteren
            // Umbau bleibt sie erhalten und wird nur gemeldet.
            if matches!(self, Self::Revision { .. } | Self::Feld { .. }) {
                geometrie::pruefe_revision(doc, &probe, ebene, id).map_err(|e| format!("{e} Keine Änderung."))?;
            }
            // PLN-17
            if matches!(self, Self::Verlegen { .. }) {
                verlegung::pruefe_lage(doc, &probe, ebene, id).map_err(|e| format!("{e} Keine Änderung."))?;
            }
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
