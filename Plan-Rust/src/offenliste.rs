//! KI-16 · Offenliste: was je Bauteil und Blatt bis zum Werkplan fehlt.
//!
//! Die Liste entsteht ohne Sprachmodell aus den vorhandenen Fachprüfungen. Sie
//! speichert nichts im Projekt und ändert nie das Modell. Jede [`Angabe`] ist
//! erledigt, offen oder nicht prüfbar. Was nicht prüfbar ist, zählt nie als
//! erledigt.
//!
//! Ein Fachmodul meldet seine Angaben über einen Eintrag in
//! [`quellen::QUELLEN`]. Was auf den Ausführungsplänen steht, kommt aus
//! [`crate::planbuch::offenliste`].
use crate::{
    detail::Book,
    kern::{Doc, Pt},
    mitrechnung::{Abbruch, Modellstand},
};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

mod dienst;
mod fenster;
mod ordnung;
pub(crate) mod quellen;
pub(crate) mod rechnen;
#[cfg(test)]
mod tests;

pub(crate) use dienst::Offenliste;

/// Zuständige Rolle nach `Agenten.md`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Rolle {
    Konstruktion,
    Ausbau,
    Tragwerk,
    Technik,
    Koordination,
    Plaene,
    Kosten,
}
impl Rolle {
    pub const ALLE: [Self; 7] =
        [Self::Konstruktion, Self::Ausbau, Self::Tragwerk, Self::Technik, Self::Koordination, Self::Plaene, Self::Kosten];
    pub fn titel(self) -> &'static str {
        match self {
            Self::Konstruktion => "Konstruktion",
            Self::Ausbau => "Ausbau",
            Self::Tragwerk => "Tragwerk",
            Self::Technik => "Technik",
            Self::Koordination => "Koordination",
            Self::Plaene => "Pläne",
            Self::Kosten => "Kosten",
        }
    }
    /// Üblicher Ablauf, wenn keine Abhängigkeit etwas anderes verlangt.
    fn rang(self) -> u8 {
        match self {
            Self::Konstruktion => 0,
            Self::Tragwerk => 1,
            Self::Ausbau => 2,
            Self::Technik => 3,
            Self::Koordination => 4,
            Self::Kosten => 5,
            Self::Plaene => 6,
        }
    }
}

/// Stelle im Projekt, zu der ein Eintrag führt.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Ziel {
    Bauteil { ebene: usize, id: u32 },
    /// `schluessel` aus dem Raumbuch.
    Raum { ebene: usize, schluessel: String },
    Stelle { ebene: usize, ort: Pt },
    /// Blattnummer, bei einem fehlenden Blatt sein Name.
    Blatt(String),
    Projekt,
}
impl Ziel {
    fn ebene(&self) -> usize {
        match self {
            Self::Bauteil { ebene, .. } | Self::Raum { ebene, .. } | Self::Stelle { ebene, .. } => *ebene,
            Self::Blatt(_) | Self::Projekt => usize::MAX,
        }
    }
}

/// Entscheidung, die nur ein Mensch treffen darf.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Entscheidung {
    Standsicherheit,
    Brandschutz,
    Abdichtung,
    Planfreigabe,
}
impl Entscheidung {
    pub fn titel(self) -> &'static str {
        match self {
            Self::Standsicherheit => "Standsicherheit",
            Self::Brandschutz => "Brandschutz",
            Self::Abdichtung => "Abdichtung",
            Self::Planfreigabe => "Planfreigabe",
        }
    }
}

/// Der schlechtere Stand steht vorn und gewinnt beim Zusammenfassen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Lage {
    Offen,
    /// Das Modell sagt nichts darüber. Zählt als nötig, nie als erledigt.
    NichtPruefbar,
    Erledigt,
}

/// Eine nötige Angabe, wie eine Quelle sie meldet, auch wenn sie erledigt ist.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Angabe {
    /// Bleibt gleich, solange dieselbe Angabe am selben Bauteil fehlt. Gleiche
    /// Schlüssel aus mehreren Quellen werden ein Eintrag.
    pub schluessel: String,
    pub rolle: Rolle,
    pub ziel: Ziel,
    pub was: String,
    pub lage: Lage,
    pub braucht: Vec<String>,
    /// Blätter, auf denen die Angabe stehen muss.
    pub blaetter: Vec<String>,
    pub entscheidung: Option<Entscheidung>,
}
impl Angabe {
    pub fn neu(schluessel: impl Into<String>, rolle: Rolle, ziel: Ziel, was: impl Into<String>, lage: Lage) -> Self {
        let (schluessel, was) = (schluessel.into(), was.into());
        Self { schluessel, rolle, ziel, was, lage, braucht: Vec::new(), blaetter: Vec::new(), entscheidung: None }
    }
    /// Offen, solange `fehlt` gilt, sonst erledigt.
    pub fn wenn(schluessel: impl Into<String>, rolle: Rolle, ziel: Ziel, was: impl Into<String>, fehlt: bool) -> Self {
        Self::neu(schluessel, rolle, ziel, was, if fehlt { Lage::Offen } else { Lage::Erledigt })
    }
    pub fn braucht(mut self, schluessel: impl IntoIterator<Item = String>) -> Self {
        self.braucht.extend(schluessel);
        self
    }
    pub fn auf(mut self, blatt: &str) -> Self {
        self.blaetter.push(blatt.to_owned());
        self
    }
    pub fn entscheidet(mut self, e: Entscheidung) -> Self {
        self.entscheidung = Some(e);
        self
    }
}

/// Was noch fehlt.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Eintrag {
    pub schluessel: String,
    pub rolle: Rolle,
    pub ziel: Ziel,
    pub was: String,
    /// Offene Einträge, die zuerst an der Reihe sind. Ohne Ringe.
    pub abhaengig_von: Vec<String>,
    /// Blätter, deren Prüfung vor der Ausgabe daran scheitert.
    pub sperrt_blatt: Vec<String>,
    /// Gesetzt, wenn nur ein Mensch entscheiden darf.
    pub entscheidung: Option<Entscheidung>,
    /// `false`: Das Modell kann nicht sagen, ob die Angabe nötig ist.
    pub pruefbar: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Anteil {
    pub erledigt: usize,
    pub noetig: usize,
}
impl Anteil {
    fn dazu(&mut self, l: Lage) {
        self.noetig += 1;
        self.erledigt += usize::from(l == Lage::Erledigt);
    }
    /// Abgerundet, damit 100 % wirklich alles heißt. Ohne nötige Angabe leer.
    pub fn prozent(self) -> Option<u8> {
        (self.noetig > 0).then(|| (self.erledigt * 100 / self.noetig) as u8)
    }
}
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Stand {
    pub gesamt: Anteil,
    pub je_rolle: BTreeMap<Rolle, Anteil>,
    /// Nach Blattnummer. Die Freigabe zählt nicht mit.
    pub je_blatt: BTreeMap<String, Anteil>,
}

/// Ausführungsplan, für den die Liste gilt.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Blatt {
    /// Nummer im Planbuch, bei einem fehlenden Blatt sein Name.
    pub nr: String,
    pub name: String,
    /// Liegt das Blatt schon im Planbuch?
    pub angelegt: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Liste {
    /// In der Reihenfolge der Bearbeitung.
    pub eintraege: Vec<Eintrag>,
    pub stand: Stand,
    pub blaetter: Vec<Blatt>,
    /// Die Blätter zeigen noch das vorige Ergebnis und werden gerade geprüft.
    pub vorlaeufig: bool,
}
impl Liste {
    /// Fasst gleiche Angaben zusammen, zählt und ordnet.
    pub fn aus(angaben: impl IntoIterator<Item = Angabe>, blaetter: Vec<Blatt>) -> Self {
        let mut alle: BTreeMap<String, Angabe> = BTreeMap::new();
        for a in angaben {
            let Some(da) = alle.get_mut(&a.schluessel) else {
                alle.insert(a.schluessel.clone(), a);
                continue;
            };
            da.braucht.extend(a.braucht);
            da.blaetter.extend(a.blaetter);
            da.entscheidung = da.entscheidung.or(a.entscheidung);
            if a.lage < da.lage {
                (da.lage, da.was, da.ziel, da.rolle) = (a.lage, a.was, a.ziel, a.rolle);
            }
        }
        let mut stand = Stand::default();
        for a in alle.values_mut() {
            a.blaetter.sort();
            a.blaetter.dedup();
            stand.gesamt.dazu(a.lage);
            stand.je_rolle.entry(a.rolle).or_default().dazu(a.lage);
            for b in &a.blaetter {
                stand.je_blatt.entry(b.clone()).or_default().dazu(a.lage);
            }
        }
        alle.retain(|_, a| a.lage != Lage::Erledigt);
        let offen: BTreeSet<String> = alle.keys().cloned().collect();
        let eintraege = alle.into_values().map(|a| {
            let braucht: BTreeSet<String> = a.braucht.into_iter().filter(|k| *k != a.schluessel && offen.contains(k)).collect();
            Eintrag {
                schluessel: a.schluessel,
                rolle: a.rolle,
                ziel: a.ziel,
                was: a.was,
                abhaengig_von: braucht.into_iter().collect(),
                sperrt_blatt: a.blaetter,
                entscheidung: a.entscheidung,
                pruefbar: a.lage != Lage::NichtPruefbar,
            }
        });
        Self { eintraege: ordnung::ordnen(eintraege.collect()), stand, blaetter, vorlaeufig: false }
    }
    pub fn finden(&self, schluessel: &str) -> Option<&Eintrag> {
        self.eintraege.iter().find(|e| e.schluessel == schluessel)
    }
}

/// Die ganze Liste in einem Zug, ohne Zwischenspeicher.
pub(crate) fn ableiten(doc: &Doc, book: &Book) -> Liste {
    let m = Arc::new(Modellstand { doc: doc.clone(), book: book.clone(), revision: [0; 2] });
    rechnen::Speicher::default().liste(&m, &Abbruch::default()).unwrap_or_default()
}

/// Schlüssel, die mehrere Quellen verwenden.
pub(crate) mod schluessel {
    use crate::detail::Book;
    pub(crate) fn bauteil(b: &Book, id: u32) -> String {
        b.identity.part("item", id)
    }
    pub(crate) fn wandaufbau(b: &Book, id: u32) -> String {
        format!("wand/{}/aufbau", bauteil(b, id))
    }
    pub(crate) fn oeffnungsmasse(b: &Book, id: u32) -> String {
        format!("oeffnung/{}/masse", bauteil(b, id))
    }
    /// `was` ist etwa `boden` oder `name`.
    pub(crate) fn raum(raum: &str, was: &str) -> String {
        format!("raum/{raum}/{was}")
    }
    /// Kennung eines Satzes ohne seine Zahlen und Aufzählungen. „Wandaufbau
    /// fehlt bei 3 Wänden“ bleibt derselbe Eintrag, wenn es nur noch zwei sind.
    pub(crate) fn satz(t: &str) -> String {
        let mut worte: Vec<&str> = Vec::new();
        for w in t.split_whitespace().map(|w| w.trim_matches(|c: char| !c.is_alphanumeric())) {
            let zaehlt = mit_zahl(w) || ["und", "weitere", "Wand", "Wände", "Wänden", "Tür", "Türen"].contains(&w);
            if !zaehlt && !worte.contains(&w) {
                worte.push(w);
            }
        }
        text(&worte.join(" "))
    }
    pub(crate) fn mit_zahl(t: &str) -> bool {
        t.contains(|c: char| c.is_ascii_digit())
    }
    /// Kurze, dauerhafte Kennung eines Texts.
    pub(crate) fn text(t: &str) -> String {
        crate::aufnahme::depot::digest(t.as_bytes())[..16].to_owned()
    }
}
