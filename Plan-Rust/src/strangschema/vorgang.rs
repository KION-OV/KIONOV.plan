//! Fachoperation für das Strangschema. Person und Agent nutzen dieselben
//! Vorgänge. Mehrere werden vollständig geprüft und landen als ein Schritt in
//! der Projektgeschichte.
use super::ableitung::netz_da;
use super::*;
use crate::app::Plan;
use crate::detail::Book;
use crate::kern::Doc;
use crate::trinkwasser::block::Stufe;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "vorgang", deny_unknown_fields)]
pub(crate) enum Vorgang {
    /// Medium eines Trinkwassernetzes ersetzen.
    Medium { netz: u16, angabe: Block },
    /// Kennzeichen des Strangteils mit dieser lotrechten Strecke ersetzen.
    /// Hinter einem Verzug beginnt damit ein eigener Strang.
    Kennzeichen { strecke: u32, angabe: Block },
    /// Nennweiten einer Strecke ersetzen.
    Nennweite { strecke: u32, angabe: Block },
    /// Das Schema mit dem heutigen Inhalt festhalten.
    Festhalten,
    /// Angaben zu entfernten Netzteilen löschen.
    Aufraeumen,
}

fn setze<K: Ord>(ziel: &mut BTreeMap<K, Block>, key: K, b: &Block) {
    if b.is_empty() {
        ziel.remove(&key);
    } else {
        ziel.insert(key, b.clone());
    }
}

impl Vorgang {
    /// Auf eine Kopie anwenden. Bei einem Fehler bleibt alles beim Alten.
    pub(crate) fn anwenden(&self, doc: &Doc, alt: &Book) -> R<(Book, String)> {
        let schema = Schema::neu(doc, alt);
        let mut book = alt.clone();
        let k = &mut book.strangschema;
        let text = match self {
            Self::Medium { netz, angabe } => {
                if !netz_da(&schema, *netz) {
                    return Err(format!("Trinkwasser {netz:02} fehlt im Leitungsnetz."));
                }
                setze(&mut k.netze, *netz, angabe);
                format!("Medium für Trinkwasser {netz:02} eingetragen")
            }
            Self::Kennzeichen { strecke, angabe } => {
                let Some((s, t)) = schema.teil(*strecke) else {
                    return Err(format!("Strecke {strecke} gehört zu keinem Strang."));
                };
                // Je Teil gilt ein Kennzeichen, eingetragen an der kleinsten Strecke.
                let teil = &schema.straenge[s].teile[t].strecken;
                k.straenge.retain(|id, _| !teil.contains(id));
                let anker = teil.first().copied().unwrap_or(*strecke);
                setze(&mut k.straenge, anker, angabe);
                match angabe.text("kennzeichen") {
                    Some(n) => format!("Kennzeichen {n} eingetragen"),
                    None => "Kennzeichen entfernt, es gilt wieder ein vorläufiges".into(),
                }
            }
            Self::Nennweite { strecke, angabe } => {
                if !schema.leitungen.contains_key(strecke) {
                    return Err(format!("Strecke {strecke} fehlt im Leitungsnetz."));
                }
                setze(&mut k.strecken, *strecke, angabe);
                format!("Nennweite an Strecke {strecke} eingetragen")
            }
            Self::Festhalten => {
                if schema.netze.is_empty() {
                    return Err(
                        "Im Leitungsnetz gibt es noch kein Trink- oder Schmutzwasser.".into(),
                    );
                }
                let zeilen = schema.zeilen();
                let gleich = Vergleich::neu(k.stand.as_ref(), &zeilen) == Vergleich::Aktuell;
                if gleich
                    && k.stand
                        .as_ref()
                        .is_some_and(|s| s.planindex == alt.meta.revision)
                {
                    return Err("Der festgehaltene Stand ist schon aktuell.".into());
                }
                k.stand = Some(Stand {
                    planindex: alt.meta.revision.clone(),
                    revision: k.revision.saturating_add(1),
                    zeilen,
                });
                match schema.anzahl(Stufe::Offen) {
                    0 => "Stand des Strangschemas festgehalten".into(),
                    n => format!("Stand des Strangschemas mit {n} offenen Punkten festgehalten"),
                }
            }
            Self::Aufraeumen => {
                let vorher = k.netze.len() + k.straenge.len() + k.strecken.len();
                k.netze.retain(|nr, _| netz_da(&schema, *nr));
                k.straenge.retain(|id, _| schema.teil(*id).is_some());
                k.strecken.retain(|id, _| schema.leitungen.contains_key(id));
                let weg = vorher - k.netze.len() - k.straenge.len() - k.strecken.len();
                if weg == 0 {
                    return Err("Keine überzähligen Angaben.".into());
                }
                format!("{weg} überzählige Angaben entfernt")
            }
        };
        k.revision = k.revision.saturating_add(1);
        k.pruefe()?;
        Ok((book, text))
    }

    /// Mehrere Vorgänge nacheinander anwenden. Der erste Fehler verwirft alle.
    pub(crate) fn alle(liste: &[Self], doc: &Doc, alt: &Book) -> R<(Book, Vec<String>)> {
        if liste.is_empty() {
            return Err("Kein Vorgang zum Strangschema.".into());
        }
        let mut book = alt.clone();
        let mut texte = Vec::new();
        for v in liste {
            let (neu, text) = v.anwenden(doc, &book)?;
            book = neu;
            texte.push(text);
        }
        texte.dedup();
        Ok((book, texte))
    }
}

/// Mehrere gleichartige Texte kurz zusammenfassen.
pub(super) fn zusammen(texte: &[String]) -> String {
    match texte {
        [] => String::new(),
        [a] => a.clone(),
        [a, b] => format!("{a} · {b}"),
        [a, .., z] => format!("{a} · {} weitere · {z}", texte.len() - 2),
    }
}

impl Plan {
    /// Vorgänge als einen zurücknehmbaren Schritt übernehmen.
    pub(crate) fn strangschema_ausfuehren(&mut self, liste: &[Vorgang]) -> R<String> {
        if self.proposal.is_some() {
            return Err("Zuerst die Planvorschau abschließen.".into());
        }
        let (book, texte) = Vorgang::alle(liste, &self.doc, &self.book)?;
        let text = zusammen(&texte);
        self.try_commit_all(self.doc.clone(), book, false)?;
        self.note(format!("{text}. Strg+Z nimmt es zurück."), false);
        Ok(text)
    }
}
