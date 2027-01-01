//! STR-13 · Tragwerksstand und Freigaben im PLAN-Projekt.
//!
//! PLAN bewahrt den Stand der Bibliothek `tragwerk` als unveränderten Text
//! auf und liest daraus nur die Auskunft je Fach. Gerechnet wird hier nichts.
//!
//! * Der Stand ist ein gewöhnlicher Schritt im Verlauf von PLAN und lässt
//!   sich zurücknehmen. Feine Schritte innerhalb des Arbeitsplatzes gehören
//!   dem Verlauf der Bibliothek.
//! * Freigaben sind ein Protokoll. Sie entstehen und verschwinden nie durch
//!   Rücknahme oder Wiederholung.
//! * Ob eine Freigabe gilt, steht nirgends geschrieben. Es ergibt sich jedes
//!   Mal aus dem Vergleich der Prüfwerte.
//!
//! Die Fläche dazu öffnet [`crate::tragwerksbereich`].
#![allow(dead_code)]
use crate::{
    agent::tragwerk::{annahmen, Tragwerksvorschlaege},
    app::Plan,
    detail::Book,
    kern::Doc,
};
use ::tragwerk::sicherung::{self, Abgleich, Fachstand, Import, Umfang};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::sync::{atomic::AtomicBool, Arc};

pub(crate) mod ansicht;
mod freigabe;
#[cfg(test)]
mod tests;
pub(crate) use freigabe::{Bestaetigung, Freigabe, Geltung, Pruefvermerk, Widerruf};

type R<T> = Result<T, String>;

/// Der Projektkopf fasst höchstens 128 MiB. Als Text im JSON wächst der
/// Stand noch um die Maskierung der Anführungszeichen.
const MAX_STAND: usize = 64 * 1024 * 1024;
const MAX_FREIGABEN: usize = 4096;

/// Unveränderter Text der Bibliothek. Kopien des Projektbuchs teilen ihn.
#[derive(Clone)]
struct Daten {
    text: Arc<str>,
    pruefwert: Arc<str>,
}
impl Daten {
    fn neu(text: String) -> Self {
        Self {
            pruefwert: crate::referenzen::sha256(text.as_bytes()).into(),
            text: text.into(),
        }
    }
}
impl PartialEq for Daten {
    fn eq(&self, b: &Self) -> bool {
        self.pruefwert == b.pruefwert && self.text.len() == b.text.len()
    }
}
impl std::fmt::Debug for Daten {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Daten({} Bytes, {})", self.text.len(), self.pruefwert)
    }
}
impl Serialize for Daten {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.text)
    }
}
impl<'de> Deserialize<'de> for Daten {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        String::deserialize(d).map(Self::neu)
    }
}

/// Eine gesicherte Fassung des Tragwerks.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Fassung {
    pub nummer: u32,
    /// Modellstand, auf den sich die Eingaben beziehen.
    pub revision: String,
    pub modell: String,
    #[serde(default)]
    umfang: Umfang,
    pub faecher: Vec<Fachstand>,
    daten: Daten,
}
impl Fassung {
    fn neu(vorher: Option<&Self>, projekt: &str, daten: Vec<u8>) -> R<Self> {
        if daten.len() > MAX_STAND {
            return Err(format!(
                "Der Tragwerksstand umfasst {} MiB. Im Projekt sind höchstens 64 MiB möglich.",
                daten.len().div_ceil(1024 * 1024)
            ));
        }
        let a = sicherung::auskunft(&daten)?;
        if a.projekt != projekt {
            return Err(
                "Der Tragwerksstand gehört zu einem anderen Projekt. Es wurde nichts übernommen."
                    .into(),
            );
        }
        Ok(Self {
            nummer: vorher.map_or(1, |v| v.nummer.saturating_add(1)),
            revision: a.revision,
            modell: a.modell,
            umfang: a.umfang,
            faecher: a.faecher,
            daten: Daten::neu(String::from_utf8(daten).map_err(|e| e.to_string())?),
        })
    }
    pub fn daten(&self) -> &[u8] {
        self.daten.text.as_bytes()
    }
    /// Prüfwert des Inhalts. Ändert er sich ohne Zutun des Arbeitsplatzes,
    /// etwa durch Rücknahme in PLAN, muss dieser den Stand neu laden.
    pub fn pruefwert(&self) -> &str {
        &self.daten.pruefwert
    }
    pub fn fach(&self, kennung: &str) -> Option<&Fachstand> {
        self.faecher.iter().find(|f| f.kennung == kennung)
    }
}

/// Feld im Projektbuch. Ohne Tragwerk bleibt es leer und wird nicht
/// geschrieben.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Tragwerksstand {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) stand: Option<Fassung>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    freigaben: Vec<Freigabe>,
    /// STR-17: Von einer Person übernommene Eingaben des KI-Agenten. Sie
    /// liegen neben dem Stand und bleiben als Annahmen erkennbar. Ein
    /// Rechenwert entsteht daraus erst, wenn sie jemand im Fach einträgt.
    #[serde(skip_serializing_if = "Tragwerksvorschlaege::is_empty")]
    pub(crate) annahmen: Tragwerksvorschlaege,
}
impl Tragwerksstand {
    pub fn is_empty(&self) -> bool {
        self.stand.is_none() && self.freigaben.is_empty() && self.annahmen.is_empty()
    }
    /// Freigaben samt Verlauf, die älteste zuerst.
    pub fn freigaben(&self) -> &[Freigabe] {
        &self.freigaben
    }
    pub fn pruefe(&self) -> R<()> {
        if let Some(s) = &self.stand {
            let mut kennungen: Vec<_> = s.faecher.iter().map(|f| &f.kennung).collect();
            kennungen.sort();
            kennungen.dedup();
            if s.nummer == 0
                || s.modell.is_empty()
                || s.daten.text.is_empty()
                || s.daten.text.len() > MAX_STAND
                || s.faecher.len() > 64
                || kennungen.len() != s.faecher.len()
            {
                return Err("Der Tragwerksstand im Projekt ist unvollständig oder zu groß.".into());
            }
        }
        if self.freigaben.len() > MAX_FREIGABEN {
            return Err(format!(
                "Höchstens {MAX_FREIGABEN} Freigaben des Tragwerks je Projekt."
            ));
        }
        self.annahmen.pruefe()?;
        self.freigaben.iter().try_for_each(Freigabe::pruefe)
    }
    /// Gilt eine Freigabe für das Modell mit dem Prüfwert `modell`?
    pub fn geltung(&self, f: &Freigabe, modell: R<&str>) -> Geltung {
        f.geltung(self.stand.as_ref(), modell)
    }
    /// Die gültige Freigabe eines Fachs. `None`, wenn es keine gibt.
    pub fn gueltige(&self, fach: &str, modell: R<&str>) -> Option<&Freigabe> {
        self.freigaben
            .iter()
            .rev()
            .filter(|f| f.fach == fach)
            .find(|f| self.geltung(f, modell.clone()) == Geltung::Gueltig)
    }
}

/// Prüfwert des offenen Modells, soweit es den gesicherten Stand betrifft.
/// Der Stand selbst, Freigaben, Gespräche und Maßketten gehen nicht ein.
pub(crate) fn modellwert(doc: &Doc, book: &Book, s: &Fassung) -> R<String> {
    let m = arbeitsmodell(doc, book, 0, &AtomicBool::new(false))?;
    if let Some(grund) = m.abweichung {
        return Err(grund);
    }
    Ok(m.modell.modellwert(&s.umfang))
}

/// Genau ein Modell für Arbeitsbereich, Freigabe und Bewehrung im Werkplan.
/// Der übliche STRUCT-Import behält seine eigenen Teilkennungen.
pub(crate) struct Arbeitsmodell {
    pub modell: ::tragwerk::Gelesen,
    pub digest: String,
    pub abweichung: Option<String>,
}

pub(crate) fn arbeitsmodell(
    doc: &Doc,
    book: &Book,
    nummer: u64,
    stop: &AtomicBool,
) -> R<Arbeitsmodell> {
    if let Some(q) = book
        .tragwerksstand
        .stand
        .as_ref()
        .and_then(|s| s.umfang.aus_plan_lauf.as_ref())
    {
        let (modell, digest, abweichung) =
            crate::tragwerkslauf::uebergabe::arbeitsmodell(doc, book, q, nummer, stop)?;
        return Ok(Arbeitsmodell {
            modell,
            digest,
            abweichung,
        });
    }
    let mut bild = crate::modellkern::tragwerksabbild(doc, book)?;
    bild.nummer = nummer;
    Ok(Arbeitsmodell {
        modell: ::tragwerk::Arbeitsplatz::lesen(&bild, stop)?,
        digest: bild.digest,
        abweichung: None,
    })
}
/// Der Vergleich braucht eine Modellkopie erst beim Öffnen. Auch Projekte
/// mit einem großen Fachstand vergrößern so den Fensterzustand nicht.
#[derive(Default)]
pub(crate) struct Modellpruefung(Option<Box<(Doc, Book, R<String>)>>);
impl Modellpruefung {
    pub fn wert(&mut self, doc: &Doc, book: &Book) -> R<&str> {
        if !self.0.as_ref().is_some_and(|v| v.0 == *doc && v.1 == *book) {
            let w = match &book.tragwerksstand.stand {
                Some(s) => modellwert(doc, book, s),
                None => Err("Im Projekt liegt noch kein Tragwerksstand.".into()),
            };
            self.0 = Some(Box::new((doc.clone(), book.clone(), w)));
        }
        let (_, _, w) = self.0.as_deref().expect("gerade gesetzt");
        w.as_deref().map_err(Clone::clone)
    }
}

/// Vorschau eines Entwurfs aus STRUCT, REBAR oder TIMBER.
#[derive(Debug)]
pub(crate) struct Einlesen {
    pub import: Import,
    aus_lauf: bool,
    grundlage: (String, Option<Arc<str>>),
}
fn grundlage(book: &Book, digest: &str) -> (String, Option<Arc<str>>) {
    let s = book.tragwerksstand.stand.as_ref();
    (digest.into(), s.map(|s| s.daten.pruefwert.clone()))
}

const VORSCHLAG: &str = "Zuerst den offenen Vorschlag übernehmen oder verwerfen.";
impl Plan {
    /// Legt den Stand des Arbeitsplatzes als einen Schritt im Projekt ab.
    /// `false`, wenn sich nichts geändert hat. Eine abgelehnte Übergabe
    /// lässt das Projekt unverändert.
    pub(crate) fn tragwerksstand_sichern(&mut self, daten: Vec<u8>) -> R<bool> {
        if self.proposal.is_some() {
            return Err(VORSCHLAG.into());
        }
        let vorher = self.book.tragwerksstand.stand.as_ref();
        if vorher.is_some_and(|s| s.daten() == daten.as_slice()) {
            return Ok(false);
        }
        let neu = Fassung::neu(vorher, &self.book.meta.uid, daten)?;
        let mut book = self.book.clone();
        book.tragwerksstand.stand = Some(neu);
        book.tragwerksstand.pruefe()?;
        self.try_commit_all(self.doc.clone(), book, false)?;
        Ok(true)
    }
    /// Was eine Änderung am Modell für den gesicherten Stand bedeutet.
    pub(crate) fn tragwerksstand_vergleichen(&self, stop: &AtomicBool) -> R<Abgleich> {
        let s = self
            .book
            .tragwerksstand
            .stand
            .as_ref()
            .ok_or("Im Projekt liegt noch kein Tragwerksstand.")?;
        let m = arbeitsmodell(&self.doc, &self.book, 0, stop)?;
        let mut a = m.modell.vergleichen(s.daten())?;
        if let Some(grund) = m.abweichung {
            a.modell_gleich = false;
            a.hinweise.insert(0, grund);
        }
        Ok(a)
    }
    pub(crate) fn tragwerk_lauf_vorschau(&self) -> R<Einlesen> {
        if self.proposal.is_some() || self.job.is_some() {
            return Err(VORSCHLAG.into());
        }
        if self.tragwerk.eingaben() {
            return Err(
                "Zuerst die offenen Eingaben im Tragwerk ins Projekt übernehmen oder zurücknehmen."
                    .into(),
            );
        }
        let import = crate::tragwerkslauf::uebergabe::entwurf(&self.doc, &self.book)?;
        let stand = format!("{}/{}", self.revision.epoch(), self.revision.current());
        Ok(Einlesen {
            import,
            aus_lauf: true,
            grundlage: grundlage(&self.book, &stand),
        })
    }
    /// Liest einen vorhandenen Entwurf und zeigt, was übernommen würde.
    pub(crate) fn tragwerk_entwurf_lesen(&self, datei: &[u8], stop: &AtomicBool) -> R<Einlesen> {
        let bild = crate::modellkern::tragwerksabbild(&self.doc, &self.book)?;
        let vorhanden = self.book.tragwerksstand.stand.as_ref();
        let import = sicherung::importieren_mit_modell(
            datei,
            &bild,
            vorhanden.map(Fassung::daten),
            stop,
            || {
                if !vorhanden.is_some_and(|s| s.umfang.aus_plan_lauf.is_some()) {
                    return Ok(None);
                }
                let m = arbeitsmodell(&self.doc, &self.book, 0, stop)?;
                if let Some(grund) = m.abweichung {
                    return Err(grund);
                }
                Ok(Some(m.modell))
            },
        )?;
        Ok(Einlesen {
            import,
            aus_lauf: false,
            grundlage: grundlage(&self.book, &bild.digest),
        })
    }
    /// Übernimmt genau die gezeigte Vorschau als einen Schritt.
    pub(crate) fn tragwerk_uebernehmen(&mut self, v: Einlesen) -> R<bool> {
        if v.aus_lauf {
            // Auch Projektarchiv und fachliche Quellen können sich unabhängig
            // vom Zeichnungsverlauf ändern. Die alte Vorschau nie umdeuten.
            let neu = self.tragwerk_lauf_vorschau()?;
            let daten = v.import.uebernehmen();
            if neu.grundlage != v.grundlage || neu.import.uebernehmen() != daten {
                return Err("Die Grundlage der Vorschau hat sich geändert. Bitte den Gebäudelauf erneut prüfen.".into());
            }
            return self.tragwerksstand_sichern(daten);
        }
        let bild = crate::modellkern::tragwerksabbild(&self.doc, &self.book)?;
        if grundlage(&self.book, &bild.digest) != v.grundlage {
            return Err(
                "Das Projekt hat sich seit der Vorschau geändert. Bitte neu einlesen.".into(),
            );
        }
        self.tragwerksstand_sichern(v.import.uebernehmen())
    }
    /// Freigabe eines Fachs durch eine Person. Kein Schritt im Verlauf.
    pub(crate) fn tragwerk_freigeben(
        &mut self,
        fach: &str,
        vermerk: Pruefvermerk,
        klick: Bestaetigung,
    ) -> R<()> {
        if self.proposal.is_some() {
            return Err(VORSCHLAG.into());
        }
        let s = self
            .book
            .tragwerksstand
            .stand
            .as_ref()
            .ok_or("Im Projekt liegt noch kein Tragwerksstand.")?;
        let modell = modellwert(&self.doc, &self.book, s)?;
        let f = Freigabe::neu(s, fach, &modell, vermerk, klick)?;
        self.protokoll(|t| {
            t.freigaben.push(f);
            Ok(())
        })
    }
    /// Zieht eine Freigabe zurück. Sie bleibt im Verlauf stehen.
    pub(crate) fn tragwerk_widerrufen(
        &mut self,
        index: usize,
        w: Widerruf,
        klick: Bestaetigung,
    ) -> R<()> {
        if self.proposal.is_some() {
            return Err(VORSCHLAG.into());
        }
        self.protokoll(|t| {
            t.freigaben
                .get_mut(index)
                .ok_or("Diese Freigabe gibt es nicht mehr.")?
                .widerrufen(w, klick)
        })
    }
    fn protokoll(&mut self, f: impl FnOnce(&mut Tragwerksstand) -> R<()>) -> R<()> {
        let mut neu = self.book.tragwerksstand.clone();
        f(&mut neu)?;
        neu.pruefe()?;
        self.book.tragwerksstand = neu;
        self.status_dirty.set(None);
        Ok(())
    }
}
