//! Gemeinsame Fachoperation für Bewegungsflächen. Hand und Agent senden
//! denselben Auftrag. Er wird vollständig geprüft, bevor der Projektstand
//! wechselt, und landet als ein Schritt im Verlauf.
use super::geometrie::{auswerten, in_der_naehe, Auswertung, Koerper};
use super::{lage, umgebung, Angaben, Bewegungsflaeche, Bewegungsflaechen, Bezug, R};
use crate::detail::Book;
use crate::kern::{Doc, Pt};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "auftrag", deny_unknown_fields)]
pub enum Auftrag {
    Anlegen {
        ebene: usize,
        angaben: Angaben,
    },
    /// Ersetzt alle Angaben: Name, Form, Maß, Bezug, Drehung und Quelle.
    Aendern {
        flaeche: u32,
        angaben: Angaben,
    },
    /// Neue Mitte in Projektkoordinaten. Der Bezug bleibt, nur die Abstände
    /// zu ihm ändern sich.
    Verschieben {
        flaeche: u32,
        mitte: Pt,
    },
    Entfernen {
        flaeche: u32,
    },
}

/// Texte ohne Rand, Drehung in (−180°, 180°].
fn bereinigt(a: &Angaben) -> Angaben {
    let mut a = a.clone();
    a.name = a.name.trim().into();
    a.quelle.beleg = a.quelle.beleg.trim().into();
    a.quelle.stand = a.quelle.stand.trim().into();
    let d = a.drehung.rem_euclid(360.);
    a.drehung = if d > 180. { d - 360. } else { d };
    if let Bezug::Objekt { objekt, .. } = &mut a.bezug {
        *objekt = objekt.trim().into();
    }
    a
}

/// Lage und Auswertung für Angaben, die noch nicht im Plan stehen.
pub(super) fn probe(doc: &Doc, book: &Book, ix: usize, a: &Angaben) -> R<(Koerper, Auswertung)> {
    a.pruefe()?;
    let koerper = lage::koerper(doc, book, ix, a)?;
    let alle = umgebung::hindernisse(doc, book, ix);
    let nah = in_der_naehe(&koerper, alle.iter().map(|(h, _)| h));
    Ok((koerper, auswerten(&koerper, &nah)))
}

impl Auftrag {
    /// Auftrag des Agenten als JSON. Unbekannte Felder werden abgelehnt.
    #[allow(dead_code)] // Eingang für den Agenten, in der Oberfläche noch nicht genutzt.
    pub fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text).map_err(|e| format!("Auftrag Bewegungsfläche unlesbar: {e}"))
    }

    /// Reine Fachoperation ohne Seiteneffekt. Liefert neuen Stand und Meldung.
    #[allow(dead_code)] // Für den Agenten, die Oberfläche geht über [`Self::ausfuehren`].
    pub fn anwenden(&self, doc: &Doc, book: &Book) -> R<(Bewegungsflaechen, String)> {
        let (neu, _, text) = self.schritt(doc, book)?;
        Ok((neu, text))
    }

    /// Wie [`Self::anwenden`], zusätzlich mit der Kennung der betroffenen Fläche.
    fn schritt(&self, doc: &Doc, book: &Book) -> R<(Bewegungsflaechen, u32, String)> {
        let mut neu = book.barrierefrei.clone();
        let suche = |id: u32| {
            book.barrierefrei
                .liste
                .get(&id)
                .cloned()
                .ok_or_else(|| format!("Bewegungsfläche {id} gibt es nicht."))
        };
        let (f, text) = match self {
            Self::Anlegen { ebene, angaben } => {
                if *ebene >= umgebung::ebenen(book) {
                    return Err(format!("Geschoss {ebene} gibt es nicht."));
                }
                let angaben = bereinigt(angaben);
                angaben.pruefe()?;
                let f = Bewegungsflaeche {
                    id: neu.naechste_id(),
                    geschoss: book.identity.part("storey", ebene),
                    revision: 1,
                    zuletzt: lage::koerper(doc, book, *ebene, &angaben)?.mitte,
                    angaben,
                };
                let text = format!("{} angelegt · {}", f.titel(), f.angaben.form.text());
                (f, text)
            }
            Self::Aendern { flaeche, angaben } => {
                let mut f = suche(*flaeche)?;
                let angaben = bereinigt(angaben);
                if angaben == f.angaben {
                    return Err(format!("{}: Keine Änderung.", f.kennung()));
                }
                angaben.pruefe()?;
                let ix = f.ix(book).ok_or("Das Geschoss gibt es nicht mehr.")?;
                f.zuletzt = lage::koerper(doc, book, ix, &angaben)?.mitte;
                f.angaben = angaben;
                f.revision += 1;
                let text = format!("{} geändert · {}", f.titel(), f.angaben.form.text());
                (f, text)
            }
            Self::Verschieben { flaeche, mitte } => {
                let mut f = suche(*flaeche)?;
                let ix = f.ix(book).ok_or("Das Geschoss gibt es nicht mehr.")?;
                let bezug = lage::bezug_bei(doc, book, ix, &f.angaben, *mitte)?;
                if bezug == f.angaben.bezug {
                    return Err(format!("{}: Keine Änderung.", f.kennung()));
                }
                f.angaben.bezug = bezug;
                f.angaben.pruefe()?;
                f.zuletzt = lage::koerper(doc, book, ix, &f.angaben)?.mitte;
                f.revision += 1;
                let text = format!("{} verschoben", f.titel());
                (f, text)
            }
            Self::Entfernen { flaeche } => {
                let f = suche(*flaeche)?;
                neu.liste.remove(flaeche);
                neu.pruefe()?;
                return Ok((neu, f.id, format!("{} entfernt", f.titel())));
            }
        };
        let id = f.id;
        neu.liste.insert(id, f);
        neu.pruefe()?;
        Ok((neu, id, text))
    }

    /// Ergebnis des Auftrags, ohne den Plan zu ändern. `None` beim Entfernen.
    #[allow(dead_code)] // Vorschau für den Agenten, die Oberfläche nutzt [`probe`].
    pub(crate) fn vorschau(&self, doc: &Doc, book: &Book) -> R<Option<Auswertung>> {
        let (neu, id, _) = self.schritt(doc, book)?;
        let Some(f) = neu.liste.get(&id) else {
            return Ok(None);
        };
        let ix = f.ix(book).ok_or("Das Geschoss gibt es nicht mehr.")?;
        Ok(Some(probe(doc, book, ix, &f.angaben)?.1))
    }

    /// Prüft und übernimmt als einen Schritt im Verlauf. Liefert die Kennung
    /// der Fläche.
    pub fn ausfuehren(&self, p: &mut crate::app::Plan) -> R<u32> {
        if p.proposal.is_some() {
            return Err("Zuerst den offenen Vorschlag annehmen oder verwerfen.".into());
        }
        let (neu, id, text) = self.schritt(&p.doc, &p.book)?;
        let mut book = p.book.clone();
        book.barrierefrei = neu;
        p.install_ready(p.doc.clone(), book, false);
        p.note(format!("{text}. Strg+Z nimmt es zurück."), false);
        Ok(id)
    }
}
