//! Fachdaten der Fensteranschlüsse. Millimeter, siehe [`super`].
use crate::{detailauftrag::Anschluss, oeffnung::Seite};
use serde::Serialize;

/// Woher ein Einbaumaß stammt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Herkunft {
    /// Eingegebener Freiraum an diesem Fenster.
    Eingabe,
    /// Rahmenprofil der Ausstattung (BIM-14).
    Fenstertyp,
    /// Übernommenes Detail dieses Fensters.
    Fensterdetail,
    /// Gespeicherter Aufbau der Bezugswand.
    Wandaufbau,
    /// Vorgabe nach Wanddicke, nichts gespeichert.
    Vorlage,
}
impl Herkunft {
    pub(crate) fn titel(self) -> &'static str {
        match self {
            Self::Eingabe => "Eingabe",
            Self::Fenstertyp => "Fenstertyp",
            Self::Fensterdetail => "Fensterdetail",
            Self::Wandaufbau => "Wandaufbau",
            Self::Vorlage => "Vorlage",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub(crate) struct Wert {
    pub mm: f64,
    pub herkunft: Herkunft,
}

/// Wirksame Einbaumaße. Eine Eingabe geht vor den Fenstertyp, dieser vor die
/// Maße aus Fensterdetail oder Wandaufbau.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub(crate) struct Einbau {
    pub fuge_seitlich: Wert,
    pub fuge_oben: Wert,
    pub fuge_unten: Wert,
    /// Überdeckung des Stocks durch die äußere Laibung, ab Stockkante.
    pub anschlag_seitlich: Wert,
    pub anschlag_oben: Wert,
    pub rahmentiefe: Wert,
    /// Fertige Außenfläche der Wand bis Außenkante Rahmen.
    pub einbautiefe: Wert,
}

/// Wandschicht von außen nach innen.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Schicht {
    pub schluessel: &'static str,
    pub name: &'static str,
    pub von: f64,
    pub bis: f64,
    /// Anteil der Rahmentiefe, der in dieser Schicht liegt.
    pub rahmen: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Bezug {
    /// `quer` ist die Höhe über Oberkante Fertigfußboden des Geschosses.
    Fertigfussboden,
    /// `quer` zählt ab der inneren Rohbaukante, positiv in die Öffnung.
    Rohbaukante,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Kantenart {
    /// Rohbauöffnung über die ganze Wanddicke.
    Rohbau,
    /// Außenkante des Stocks über die Rahmentiefe.
    Stock,
    /// Anschlussfuge an der Außenseite des Rahmens, ab Rohbau.
    FugeAussen,
    /// Anschlussfuge an der Innenseite des Rahmens, ab Rohbau.
    FugeInnen,
    /// Fertige äußere Laibung samt Anschlag, Außenfläche bis Rahmen.
    LaibungAussen,
    /// Fertige innere Laibung, Rahmen bis Innenfläche.
    LaibungInnen,
    /// Oberkante der Außenfensterbank, Tropfkante bis Rahmen.
    BankAussen,
    /// Oberkante der Innenfensterbank, Rahmen bis Vorderkante.
    BankInnen,
    /// Oberkante des Sturzbauteils in der Tragschicht.
    SturzOben,
}
impl Kantenart {
    pub(crate) fn titel(self) -> &'static str {
        match self {
            Self::Rohbau => "Rohbaukante",
            Self::Stock => "Stockkante",
            Self::FugeAussen => "Fuge außen",
            Self::FugeInnen => "Fuge innen",
            Self::LaibungAussen => "Äußere Laibung fertig",
            Self::LaibungInnen => "Innere Laibung fertig",
            Self::BankAussen => "Außenfensterbank",
            Self::BankInnen => "Innenfensterbank",
            Self::SturzOben => "OK Sturz",
        }
    }
}

/// Gerade Kante im Schnitt. Punkte sind `[tiefe, quer]`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub(crate) struct Kante {
    pub art: Kantenart,
    /// Nur bei der Laibung, in der Ansicht von innen.
    pub seite: Option<Seite>,
    pub von: [f64; 2],
    pub bis: [f64; 2],
    /// Beruht auf einer Annahme der Detailzeichnung statt auf einer Angabe.
    pub annahme: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Hoehenart {
    BruestungRoh,
    StockUnten,
    BankAussenAnschluss,
    BankAussenTropfkante,
    BankInnen,
    SturzRoh,
    StockOben,
    LaibungAussenOben,
    LaibungInnenOben,
    SturzOben,
    KastenUnten,
    KastenOben,
}
impl Hoehenart {
    pub(crate) fn titel(self) -> &'static str {
        match self {
            Self::BruestungRoh => "Brüstung roh",
            Self::StockUnten => "UK Stock",
            Self::BankAussenAnschluss => "OK Außenbank am Rahmen",
            Self::BankAussenTropfkante => "OK Außenbank vorn",
            Self::BankInnen => "OK Innenbank",
            Self::SturzRoh => "UK Sturz roh",
            Self::StockOben => "OK Stock",
            Self::LaibungAussenOben => "UK Sturz außen fertig",
            Self::LaibungInnenOben => "UK Sturz innen fertig",
            Self::SturzOben => "OK Sturz",
            Self::KastenUnten => "UK Kasten",
            Self::KastenOben => "OK Kasten",
        }
    }
}

/// Referenzhöhe über Oberkante Fertigfußboden des Geschosses.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub(crate) struct Hoehe {
    pub art: Hoehenart,
    pub mm: f64,
    pub annahme: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Befundart {
    /// Die Angaben passen geometrisch nicht zusammen.
    Konflikt,
    /// Eine Angabe oder ihre Quelle fehlt.
    Ungeklaert,
    /// Zu beachten, ohne dass etwas fehlt.
    Hinweis,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Befund {
    pub art: Befundart,
    pub text: String,
}

/// Einer der drei Anschlüsse mit allem, was seinen Schnitt bestimmt.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Schnitt {
    pub anschluss: Anschluss,
    /// Stand aus DET-01, zu dem diese Kanten gehören.
    pub stand: String,
    pub bezug: Bezug,
    /// Länge, über die der Schnitt läuft: Rohbaubreite oder Rohbauhöhe.
    pub laenge: f64,
    pub kanten: Vec<Kante>,
    pub hoehen: Vec<Hoehe>,
    pub befunde: Vec<Befund>,
}
impl Schnitt {
    /// Kante nach Art. Ohne Seite die erste passende.
    pub(crate) fn kante(&self, art: Kantenart, seite: Option<Seite>) -> Option<&Kante> {
        self.kanten.iter().find(|k| k.art == art && (seite.is_none() || k.seite == seite))
    }
    pub(crate) fn hoehe(&self, art: Hoehenart) -> Option<f64> {
        self.hoehen.iter().find(|h| h.art == art).map(|h| h.mm)
    }
}

/// Fachdaten der drei Anschlüsse eines Fensters.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Fensteranschluss {
    pub fenster: u32,
    pub wand: u32,
    pub wanddicke: f64,
    /// Rohbauöffnung und Stock, Breite × Höhe.
    pub rohbau: [f64; 2],
    pub stock: [f64; 2],
    pub einbau: Einbau,
    pub schichten: Vec<Schicht>,
    /// Sturzbauteil: Höhe und seitliche Überdeckung, falls festgelegt.
    pub sturz: Option<[f64; 2]>,
    pub schnitte: Vec<Schnitt>,
}
impl Fensteranschluss {
    pub(crate) fn schnitt(&self, a: Anschluss) -> Option<&Schnitt> {
        self.schnitte.iter().find(|s| s.anschluss == a)
    }
}
