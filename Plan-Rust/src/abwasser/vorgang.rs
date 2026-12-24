//! Fachoperation für das Schmutzwasser. Mehrere Vorgänge werden vollständig
//! geprüft und landen als ein Schritt in der Projektgeschichte.
use super::*;
use crate::app::Plan;
use crate::trinkwasser::block::Stufe;
use crate::trinkwasser::{Netz, Punktart};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "vorgang", deny_unknown_fields)]
pub(crate) enum Vorgang {
    /// Vorgaben eines Strangs ersetzen.
    Vorgaben { strang: u16, angabe: Block },
    /// SAN-05: Höhen und Mindestwerte eines Strangs ersetzen.
    Hoehen { strang: u16, angabe: Block },
    /// Angaben einer Strecke ersetzen. Ohne Inhalt gilt wieder der Strang.
    Strecke {
        strang: u16,
        strecke: u32,
        angabe: Block,
    },
    /// Anschlusswert und Dauerabfluss eines Gegenstands ersetzen.
    Gegenstand {
        strang: u16,
        gegenstand: u32,
        angabe: Block,
    },
    /// Angaben zu entfernten Strecken und Gegenständen löschen.
    Aufraeumen { strang: u16 },
}

/// Leeren Block entfernen, sonst eintragen.
fn setze(ziel: &mut BTreeMap<u32, Block>, id: u32, b: &Block) {
    if b.is_empty() {
        ziel.remove(&id);
    } else {
        ziel.insert(id, b.clone());
    }
}
fn gegenstand(n: &Netz, id: u32) -> bool {
    n.punkte
        .get(&id)
        .is_some_and(|p| p.art == Punktart::Entnahme)
}

impl Vorgang {
    fn strang(&self) -> u16 {
        match self {
            Self::Vorgaben { strang, .. }
            | Self::Hoehen { strang, .. }
            | Self::Strecke { strang, .. }
            | Self::Gegenstand { strang, .. }
            | Self::Aufraeumen { strang } => *strang,
        }
    }
    /// Auf eine Kopie anwenden. Bei einem Fehler bleibt alles beim Alten.
    pub(crate) fn anwenden(&self, doc: &Doc, alt: &Book) -> R<(Book, String)> {
        let nr = self.strang();
        let netze = crate::netze::trinkwasser::abwasser(doc, alt);
        let n = netze
            .get(&nr)
            .ok_or_else(|| format!("Abwasser {nr:02} fehlt im Leitungsnetz."))?;
        let mut book = alt.clone();
        let s = book.abwasser.straenge.entry(nr).or_default();
        let text = match self {
            Self::Vorgaben { angabe, .. } => {
                s.vorgaben = angabe.clone();
                format!("Vorgaben für Abwasser {nr:02} eingetragen")
            }
            Self::Hoehen { angabe, .. } => {
                s.hoehen = angabe.clone();
                format!("Höhen für Abwasser {nr:02} eingetragen")
            }
            Self::Strecke {
                strecke, angabe, ..
            } => {
                if !n.strecken.contains_key(strecke) {
                    return Err(format!("Strecke {strecke} fehlt in Abwasser {nr:02}."));
                }
                setze(&mut s.strecken, *strecke, angabe);
                format!("Strecke {strecke} eingetragen")
            }
            Self::Gegenstand {
                gegenstand: id,
                angabe,
                ..
            } => {
                if !gegenstand(n, *id) {
                    return Err(format!("Gegenstand {id} fehlt in Abwasser {nr:02}."));
                }
                setze(&mut s.gegenstaende, *id, angabe);
                format!("Gegenstand {id} eingetragen")
            }
            Self::Aufraeumen { .. } => {
                let vorher = s.strecken.len() + s.gegenstaende.len();
                s.strecken.retain(|id, _| n.strecken.contains_key(id));
                s.gegenstaende.retain(|id, _| gegenstand(n, *id));
                let weg = vorher - s.strecken.len() - s.gegenstaende.len();
                if weg == 0 {
                    return Err("Keine überzähligen Angaben.".into());
                }
                format!("{weg} überzählige Angaben entfernt")
            }
        };
        let k = &mut book.abwasser;
        k.straenge.retain(|_, s| !s.is_empty());
        k.revision = k.revision.saturating_add(1);
        k.pruefe()?;
        Ok((book, text))
    }

    /// Mehrere Vorgänge nacheinander anwenden. Der erste Fehler verwirft alle.
    pub(crate) fn alle(liste: &[Self], doc: &Doc, alt: &Book) -> R<(Book, Vec<String>)> {
        if liste.is_empty() {
            return Err("Kein Vorgang zum Schmutzwasser.".into());
        }
        let mut book = alt.clone();
        let mut texte = Vec::new();
        for v in liste {
            let (neu, text) = v.anwenden(doc, &book)?;
            book = neu;
            texte.push(text);
        }
        Ok((book, texte))
    }
}

/// Offenes und Befunde je Strang vorher und nachher.
pub(super) fn gegenueber(vorher: &[Auswertung], nachher: &[Auswertung]) -> Vec<String> {
    let kurz = |a: &Auswertung| {
        format!(
            "{} offen, {} zu prüfen",
            a.anzahl(Stufe::Offen),
            a.anzahl(Stufe::Warnung)
        )
    };
    nachher
        .iter()
        .map(|n| {
            let bisher = vorher
                .iter()
                .find(|v| v.netz.strang == n.netz.strang)
                .map_or_else(|| "nicht vorhanden".to_string(), kurz);
            format!("{} · bisher: {bisher} · neu: {}", n.netz.name, kurz(n))
        })
        .collect()
}

impl Plan {
    /// Vorgänge als einen zurücknehmbaren Schritt übernehmen.
    pub(crate) fn abwasser_ausfuehren(&mut self, liste: &[Vorgang]) -> R<String> {
        if self.proposal.is_some() {
            return Err("Zuerst die Planvorschau abschließen.".into());
        }
        let (book, texte) = Vorgang::alle(liste, &self.doc, &self.book)?;
        let text = texte.join(" · ");
        self.try_commit_all(self.doc.clone(), book, false)?;
        self.note(format!("{text}. Strg+Z nimmt es zurück."), false);
        Ok(text)
    }
}
