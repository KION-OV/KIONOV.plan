//! PLN-13 · Ausführungspläne. Gemeinsame Zeichenregeln für alle Blätter der
//! Baustelle nach `Ausfuehrungsplaene.md`. Ein Blatt zeichnet mit den
//! Funktionen dieser Module auf ein [`Drawing`](crate::planblatt::Drawing) in
//! Papiermillimetern. Schreibweise, Stifte und Kürzel kommen aus dem [`Stil`],
//! damit dasselbe Maß auf jedem Blatt gleich aussieht.
//!
//! | Modul | Aufgabe |
//! |---|---|
//! | [`stift`] | Strichstärke, Strichart, Schriftgröße |
//! | [`schraffur`] | Baustoffe, Schraffur eines Vielecks, Legende |
//! | [`mass`] | Zahl, Maßkette, Kontrolle der Summe |
//! | [`hoehe`] | Höhenkoten und Kürzel je Sprachraum |
//! | [`rohbau`] | Rohbaukanten der Wände im Grundriss |
//! | [`oeffnung`] | Rohbaumaß, Brüstung und Nummer jeder Öffnung |
//! | [`kennung`] | Aufbauten mit Kürzeln wie `AW 01` |
//! | [`auftrag`] | Projektwahl für Hand und KI-Agent |
//! | [`grundriss`] | Ausführungsgrundriss 1:50 je Geschoss |
//! | [`schnitt`] | Ausführungsschnitt aus [`schnittdaten`] (PLN-14) |
//! | [`ansicht`] | Ausführungsansicht (PLN-14) |
//! | [`werkblatt`] | Fenster, Türen, Treppen und Bäder 1:20 (PLN-16) |
//! | [`bodenplan`], [`deckenplan`], [`dachaufsicht`], [`aufbauten`] | Blätter aus PLN-17 |
use crate::detail::Book;
use crate::kern::Doc;
use crate::planbuch::blattarten::Angebot;
use serde::{Deserialize, Serialize};

pub(crate) mod ansicht; // PLN-14
pub(crate) mod aufbauten; // PLN-17
pub(crate) mod auftrag;
pub(crate) mod grundriss;
mod feder; // PLN-14
pub(crate) mod bodenplan; // PLN-17
pub(crate) mod dachaufsicht; // PLN-17
pub(crate) mod deckenplan; // PLN-17
pub(crate) mod geruest; // PLN-17
pub(crate) mod hoehe;
pub(crate) mod installation; // PLN-19
pub(crate) mod kennung;
pub(crate) mod mass;
pub(crate) mod oeffnung;
pub(crate) mod raumflaechen; // PLN-17
pub(crate) mod rohbau;
pub(crate) mod rohbauplan; // PLN-15
pub(crate) mod schnitt; // PLN-14
pub(crate) mod schnittdaten; // PLN-14
pub(crate) mod schnittlinien; // PLN-14
#[cfg(test)]
mod schnitttest; // PLN-14
pub(crate) mod schraffur;
pub(crate) mod stift;
pub(crate) mod werkblatt; // PLN-16
#[cfg(test)]
mod flaechentests; // PLN-17
pub(crate) mod tragwerk; // PLN-06
#[cfg(test)]
mod tests;

pub(crate) use auftrag::FACHAUFTRAG;
pub use hoehe::Sprachraum;
pub use mass::Schreibweise;

/// Projektwahl für Ausführungspläne. Ohne Angabe gelten Baumaße in Meter und
/// Zentimeter mit deutschen Kürzeln.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Vorgaben {
    #[serde(skip_serializing_if = "Schreibweise::vorgabe")]
    pub schreibweise: Schreibweise,
    #[serde(skip_serializing_if = "Sprachraum::vorgabe")]
    pub sprachraum: Sprachraum,
}
impl Vorgaben {
    pub fn is_empty(&self) -> bool {
        self == &Self::default()
    }
}

/// Darstellung eines Blatts. Jede Funktion mit Text oder Strichstärke braucht
/// ihn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Stil {
    pub massstab: u32,
    pub schreibweise: Schreibweise,
    pub sprachraum: Sprachraum,
    /// Zahlendarstellung des Blatts, 2 mit Dezimalpunkt, sonst mit Komma.
    pub zahlen: usize,
}
impl Stil {
    pub fn neu(book: &Book, massstab: u32, zahlen: usize) -> Self {
        let Vorgaben { schreibweise, sprachraum } = book.ausfuehrung;
        Self { massstab, schreibweise, sprachraum, zahlen }
    }
    /// Stil zur [`Vorlage`](crate::planbuch::blattarten::Vorlage) einer Blattart.
    pub fn aus(v: &crate::planbuch::blattarten::Vorlage<'_>) -> Self {
        Self::neu(v.book, v.massstab, v.zahlen)
    }
    /// Meter im Modell in Millimeter auf dem Papier.
    pub fn mm(&self, meter: f64) -> f32 {
        (meter * 1000. / f64::from(self.massstab)) as f32
    }
}

/// Ein Blatt je Geschoss mit Wänden. Der Gegenstand ist die dauerhafte Kennung
/// des Geschosses.
pub(crate) fn geschosse(doc: &Doc, b: &Book, massstab: u32) -> Vec<Angebot> {
    let ebenen = b.house.as_ref().map_or(1, |h| h.levels.len());
    let plan = |ix| b.house.as_ref().map_or(doc, |h| h.doc(doc, ix));
    (0..ebenen)
        .filter(|&ix| plan(ix).items.iter().any(|i| i.kind == crate::kern::Kind::Wall))
        .map(|ix| Angebot { objekt: b.identity.key(&format!("storey/{ix}")), massstab, im_satz: true })
        .collect()
}
/// Geschoss zu einem Gegenstand aus [`geschosse`].
pub(crate) fn ebene(b: &Book, objekt: &str) -> Result<usize, String> {
    let ebenen = b.house.as_ref().map_or(1, |h| h.levels.len());
    (0..ebenen).find(|ix| b.identity.key(&format!("storey/{ix}")) == objekt).ok_or_else(|| "Das Geschoss fehlt im Modell.".into())
}
