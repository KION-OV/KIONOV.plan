//! KI-09 · Bestand im Modell prüfen.
//!
//! Vergleicht Bestandskandidaten aus Laserscan, Wandbefund und Aufmaß mit den
//! belegten Messungen und nennt zuerst die Lücken, an denen weitere
//! Entscheidungen hängen. Der Abgleich ist reine Rechenlogik ohne
//! Modellaufruf. Er ändert keinen Planwert und erteilt keine Freigabe.
//!
//! - Ein Maß gilt nur mit einer passenden Messung als belegt. Eine
//!   Bestätigung von Hand oder ein Agentenvorschlag ersetzt sie nicht.
//! - Die Reihenfolge der Lücken folgt aus den aufgezählten Entscheidungen,
//!   siehe [`rangfolge`]. Es gibt keine Punktzahl.
//! - Übernommene Stützen, Unterzüge und Leitungen aus dem Scan prüft
//!   [`bauteilscan`]. Erkannt wird hier nichts.
//! - Hand und Agent verwenden dieselbe Fachoperation, siehe [`befehl`].
use crate::{
    app::{find, name, Plan},
    aufmass::belege::auskunft::Mass,
    detail::Book,
    kern::{Doc, Item, Kind},
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

mod abgleich;
mod ansicht;
mod bauteilscan;
mod befehl;
mod entscheidung;
mod fachauftrag; // KI-10
mod kandidat;
mod rangfolge;
#[cfg(test)]
mod tests;
mod uebersicht;

pub(crate) use befehl::{Kontrollmessung, Vorschau};
pub(crate) use uebersicht::Uebersicht;
pub(crate) use fachauftrag::FACHAUFTRAG;

type R<T> = Result<T, String>;

/// Was an einem Bauteil geprüft wird.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Merkmal {
    Wandstaerke,
    Laenge,
    Breite,
    Hoehe,
    Bruestung,
    /// Folgt der Wandstärke der Trägerwand und wird nicht getrennt gemessen.
    Laibungstiefe,
    /// Lücke in der Messfläche, die noch keinem Bauteil zugeordnet ist, oder
    /// ein Scankandidat ohne bestätigte Klasse.
    Einordnung,
    /// Zweites Querschnittsmaß einer Stütze.
    Tiefe,
    Durchmesser,
    /// Achse eines Scankandidaten. Verdeckte Abschnitte bleiben Annahme.
    Verlauf,
}
impl Merkmal {
    pub fn name(self) -> &'static str {
        match self {
            Self::Wandstaerke => "Wandstärke",
            Self::Laenge => "Länge",
            Self::Breite => "Breite",
            Self::Hoehe => "Höhe",
            Self::Bruestung => "Brüstung",
            Self::Laibungstiefe => "Laibungstiefe",
            Self::Einordnung => "Lücke in der Wand",
            Self::Tiefe => "Tiefe",
            Self::Durchmesser => "Durchmesser",
            Self::Verlauf => "Verlauf",
        }
    }
    /// Messbare Merkmale einer Bauteilart.
    pub fn an(kind: Kind) -> &'static [Self] {
        match kind {
            Kind::Wall => &[Self::Wandstaerke, Self::Laenge, Self::Hoehe],
            Kind::Window => &[Self::Breite, Self::Hoehe, Self::Bruestung],
            Kind::Door => &[Self::Breite, Self::Hoehe],
            _ => &[],
        }
    }
    fn mass(self) -> Option<Mass> {
        match self {
            Self::Wandstaerke => Some(Mass::Dicke),
            Self::Laenge | Self::Breite => Some(Mass::Laenge),
            Self::Hoehe => Some(Mass::Hoehe),
            Self::Bruestung => Some(Mass::Unterkante),
            Self::Laibungstiefe
            | Self::Einordnung
            | Self::Tiefe
            | Self::Durchmesser
            | Self::Verlauf => None,
        }
    }
    fn aus_mass(mass: Mass, kind: Kind) -> Option<Self> {
        Self::an(kind)
            .iter()
            .copied()
            .find(|m| m.mass() == Some(mass))
    }
}

/// Ergebnis des Abgleichs für ein Merkmal. Die Reihenfolge der ungeklärten
/// Stände ist zugleich ihre Rangfolge bei gleichen Entscheidungen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Stand {
    /// Messung und Plan oder zwei Messungen passen nicht zusammen.
    Widerspruch,
    /// Gemessen, aber das Bauteil liegt inzwischen woanders.
    Veraltet,
    /// Eine Beobachtung ohne eindeutige Zuordnung.
    Unklar,
    /// Planwert ohne Messung.
    Angenommen,
    /// Aus einer Messung übernommen, noch ohne unabhängige Kontrolle.
    Gestuetzt,
    /// Unabhängige Messung innerhalb der angegebenen Unsicherheit.
    Belegt,
}
impl Stand {
    pub fn titel(self) -> &'static str {
        match self {
            Self::Widerspruch => "Widerspruch",
            Self::Veraltet => "Messung veraltet",
            Self::Unklar => "Nicht eingeordnet",
            Self::Angenommen => "Angenommen",
            Self::Gestuetzt => "Aus Messung, ohne Kontrolle",
            Self::Belegt => "Belegt",
        }
    }
    /// Offene Lücke im Bestand.
    pub fn ungeklaert(self) -> bool {
        !matches!(self, Self::Gestuetzt | Self::Belegt)
    }
}

/// Eindeutige Stelle im Bericht. `nummer` unterscheidet mehrere nicht
/// eingeordnete Lücken derselben Wand. Ein Scankandidat steht mit seiner
/// eigenen Nummer in `kandidat`, `bauteil` ist dann 0.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub(crate) struct Stelle {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kandidat: Option<u32>,
    pub bauteil: u32,
    pub merkmal: Merkmal,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nummer: Option<String>,
}
impl Stelle {
    pub fn neu(bauteil: u32, merkmal: Merkmal) -> Self {
        Self {
            kandidat: None,
            bauteil,
            merkmal,
            nummer: None,
        }
    }
    pub fn am_kandidaten(kandidat: u32, merkmal: Merkmal) -> Self {
        Self {
            kandidat: Some(kandidat),
            ..Self::neu(0, merkmal)
        }
    }
    fn name(&self) -> &'static str {
        match self.merkmal {
            Merkmal::Einordnung if self.kandidat.is_some() => "Einordnung",
            m => m.name(),
        }
    }
}

/// Vorschlag zu einem Merkmal. Er beschreibt den nächsten Schritt und ändert
/// das Modell nicht.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Vorschlag {
    pub stelle: Stelle,
    /// Dauerhafte Kennung des Bauteils.
    pub kennung: String,
    /// Zum Beispiel „Wand #101“.
    pub bauteil: String,
    pub geschoss: String,
    pub stand: Stand,
    pub plan_mm: Option<f64>,
    /// Wert, den die Belege nahelegen. Leer, solange keiner feststeht.
    pub ziel_mm: Option<f64>,
    pub grund: String,
    pub schritt: String,
    pub belege: Vec<String>,
    /// Merkmal, aus dem sich dieser Vorschlag ergibt.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub folgt_aus: Option<Stelle>,
    /// Prüfsumme über alle Angaben oben. Gleiche Marke heißt gleicher Vorschlag.
    pub marke: String,
}
impl Vorschlag {
    pub fn titel(&self) -> String {
        format!("{} · {}", self.bauteil, self.stelle.name())
    }
}

/// Wie früh eine Entscheidung unumkehrbar wird.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Stufe {
    /// Bestellung, Fertigung, Abbruch und beauftragte Instandsetzung.
    Ausfuehrung,
    /// Aufbau, Anschluss und Ausstattung.
    Detail,
    /// Planblätter, Mengen und Kosten. Lassen sich neu ausgeben.
    Unterlagen,
}
impl Stufe {
    pub const ALLE: [Self; 3] = [Self::Ausfuehrung, Self::Detail, Self::Unterlagen];
    pub fn titel(self) -> &'static str {
        match self {
            Self::Ausfuehrung => "Fertigung und Umbau",
            Self::Detail => "Detailplanung",
            Self::Unterlagen => "Pläne, Mengen und Kosten",
        }
    }
}

/// Eine konkrete Entscheidung im Projekt, die auf dem Merkmal aufbaut.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Entscheidung {
    pub stufe: Stufe,
    pub text: String,
}

/// Ungeklärtes Merkmal mit seinen Folgen, in der Reihenfolge der Klärung.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Luecke {
    pub rang: usize,
    pub stelle: Stelle,
    pub titel: String,
    pub stand: Stand,
    /// Mindestens eine Entscheidung zu Ausführung oder Detail hängt daran.
    pub kritisch: bool,
    pub entscheidungen: Vec<Entscheidung>,
    /// Vorschläge, die mit derselben Messung geklärt werden.
    pub klaert_mit: Vec<String>,
    pub schritt: String,
    /// Warum diese Lücke vor der nächsten steht.
    pub warum: String,
}
impl Luecke {
    fn anzahl(&self, s: Stufe) -> usize {
        self.entscheidungen.iter().filter(|e| e.stufe == s).count()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Bericht {
    /// Prüfsumme über alle Vorschläge dieses Projektstands.
    pub stand: String,
    pub luecken: Vec<Luecke>,
    pub vorschlaege: Vec<Vorschlag>,
    /// Was sich nicht auswerten ließ, zum Beispiel unbekannte Klassen.
    pub hinweise: Vec<String>,
}
impl Bericht {
    pub fn anzahl(&self, s: Stand) -> usize {
        self.vorschlaege.iter().filter(|v| v.stand == s).count()
    }
    pub fn kritisch(&self) -> usize {
        self.luecken.iter().filter(|l| l.kritisch).count()
    }
    pub fn text(&self) -> String {
        format!(
            "{} von {} Merkmalen offen, davon {} mit Folgen für Ausführung oder Detail. {} belegt, {} ohne unabhängige Kontrolle.",
            self.vorschlaege.iter().filter(|v| v.stand.ungeklaert()).count(),
            self.vorschlaege.len(),
            self.kritisch(),
            self.anzahl(Stand::Belegt),
            self.anzahl(Stand::Gestuetzt)
        )
    }
}

/// Unterschied zweier Berichte an einer Stelle.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Aenderung {
    pub stelle: Stelle,
    pub vorher: Option<Vorschlag>,
    pub nachher: Option<Vorschlag>,
}
impl Aenderung {
    pub fn text(&self) -> String {
        let stand =
            |v: &Option<Vorschlag>| v.as_ref().map_or("nicht geprüft", |v| v.stand.titel());
        let titel = self
            .nachher
            .as_ref()
            .or(self.vorher.as_ref())
            .map_or_else(String::new, Vorschlag::titel);
        format!(
            "{titel}: {} → {}",
            stand(&self.vorher),
            stand(&self.nachher)
        )
    }
}

/// Alle Vorschläge, die sich zwischen zwei Projektständen unterscheiden.
pub(crate) fn vergleichen(vorher: &Bericht, nachher: &Bericht) -> Vec<Aenderung> {
    let nach = |b: &Bericht| -> BTreeMap<Stelle, Vorschlag> {
        b.vorschlaege
            .iter()
            .map(|v| (v.stelle.clone(), v.clone()))
            .collect()
    };
    let (alt, neu) = (nach(vorher), nach(nachher));
    let stellen: BTreeSet<&Stelle> = alt.keys().chain(neu.keys()).collect();
    stellen
        .into_iter()
        .filter(|s| alt.get(*s).map(|v| &v.marke) != neu.get(*s).map(|v| &v.marke))
        .map(|s| Aenderung {
            stelle: s.clone(),
            vorher: alt.get(s).cloned(),
            nachher: neu.get(s).cloned(),
        })
        .collect()
}

/// Prüft den Bestand eines Projektstands. `bauteile` nimmt zusätzliche
/// Bauteile auf, die weder Scan noch Befund noch Messung haben.
pub(crate) fn pruefen(d: &Doc, b: &Book, bauteile: &[u32]) -> R<Bericht> {
    let scans = kandidat::aus_projekt(d, b);
    abgleich::bericht(d, b, &scans, bauteile)
}

fn bauteil(i: &Item) -> String {
    format!("{} #{}", name(i.kind), i.id)
}

/// Millimeter ohne überflüssige Nullen, höchstens drei Nachkommastellen.
fn zahl(v: f64) -> String {
    let s = format!("{v:.3}");
    s.trim_end_matches('0')
        .trim_end_matches('.')
        .replace('.', ",")
}
