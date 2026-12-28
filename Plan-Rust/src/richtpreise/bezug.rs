//! Zuordnung eines Bauteils zu einer Position, die den Wechsel der Ausgabe
//! übersteht. Gespeichert wird der Stamm des Kodex, dazu ein Merkmal des
//! Textes. So fällt auf, wenn derselbe Kodex später etwas anderes meint.
use super::{
    katalog::{Katalog, Position, Sprache},
    kodex::{stamm_ok, Ausgabe},
    R,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Bezug {
    /// Kodex ohne Präfix, etwa `02.04.68.01.A`.
    pub stamm: String,
    /// Ausgabe, in der die Position gewählt wurde.
    pub ausgabe: Ausgabe,
    /// Amtliche deutsche Einheit bei der Auswahl.
    pub einheit: String,
    /// Kurze Prüfsumme über Gruppe, Hauptposition und Position.
    pub merkmal: String,
}
impl Bezug {
    /// Amtlicher Kodex in der Ausgabe, aus der die Auswahl stammt.
    pub fn kodex(&self) -> String {
        format!("{}{}", self.ausgabe.praefix(), self.stamm)
    }
    pub fn pruefe(&self) -> R<()> {
        self.ausgabe.pruefe()?;
        if !stamm_ok(&self.stamm)
            || self.einheit.chars().count() > 20
            || self.merkmal.len() != 16
            || !self.merkmal.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Err("Eine Zuordnung zum Richtpreisverzeichnis ist ungültig.".into());
        }
        Ok(())
    }
}

/// Was aus einer Zuordnung in einer Ausgabe geworden ist.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Aufloesung<'a> {
    /// Gleicher Text und gleiche Einheit, der Preis darf sich geändert haben.
    Gleich(&'a Position),
    /// Der Text ist anders. Rechnen ist möglich, die Zuordnung ist zu prüfen.
    TextGeaendert(&'a Position),
    /// Die Einheit ist anders. Die Position ist neu zu wählen.
    EinheitGeaendert(&'a Position),
    /// Den Kodex gibt es in dieser Ausgabe nicht.
    Entfallen,
}
impl<'a> Aufloesung<'a> {
    /// Position, mit der weitergerechnet werden darf.
    pub fn position(self) -> Option<&'a Position> {
        match self {
            Self::Gleich(p) | Self::TextGeaendert(p) => Some(p),
            Self::EinheitGeaendert(_) | Self::Entfallen => None,
        }
    }
    /// Was los ist und was hilft, wenn etwas zu prüfen ist.
    pub fn hinweis(self) -> Option<(&'static str, &'static str)> {
        match self {
            Self::Gleich(_) => None,
            Self::TextGeaendert(_) => Some((
                "Der amtliche Text dieser Position hat sich geändert.",
                "Prüfen, ob die Position noch zum Bauteil passt.",
            )),
            Self::EinheitGeaendert(_) => Some((
                "Die Einheit dieser Position hat sich geändert.",
                "Die Position für das Bauteil neu wählen.",
            )),
            Self::Entfallen => Some((
                "Diese Position gibt es in der gewählten Ausgabe nicht mehr.",
                "Eine andere Position für das Bauteil wählen.",
            )),
        }
    }
}

impl Katalog {
    /// Zuordnung zum Speichern im Projekt.
    pub fn bezug(&self, p: &Position) -> Bezug {
        Bezug {
            stamm: p.stamm().to_owned(),
            ausgabe: self.kopf.ausgabe.clone(),
            einheit: self.einheit(p, Sprache::Deutsch).to_owned(),
            merkmal: self.merkmal(p),
        }
    }
    /// Sucht die Position eines Bezugs in dieser Ausgabe, auch wenn er aus
    /// einem anderen Jahr stammt.
    pub fn aufloesen(&self, b: &Bezug) -> Aufloesung<'_> {
        if b.ausgabe.land != self.kopf.ausgabe.land {
            return Aufloesung::Entfallen;
        }
        match self.nach_stamm(&b.stamm) {
            None => Aufloesung::Entfallen,
            Some(p) if self.einheit(p, Sprache::Deutsch) != b.einheit => {
                Aufloesung::EinheitGeaendert(p)
            }
            Some(p) if self.merkmal(p) != b.merkmal => Aufloesung::TextGeaendert(p),
            Some(p) => Aufloesung::Gleich(p),
        }
    }
    /// Kapitel und Unterkapitel bleiben außen vor, denn ihre Vorbemerkungen
    /// ändern sich mit jeder neuen Gruppe.
    fn merkmal(&self, p: &Position) -> String {
        let mut h = Sha256::new();
        for s in Sprache::ALLE {
            for e in &self.ebenen(p, s)[2..] {
                for wort in e.lang.split_whitespace() {
                    h.update(wort.as_bytes());
                    h.update(b" ");
                }
                h.update(b"\n");
            }
        }
        h.finalize().iter().take(8).map(|b| format!("{b:02x}")).collect()
    }
}
