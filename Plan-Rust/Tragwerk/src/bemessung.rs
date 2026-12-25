//! STR-18: Bemessungslauf über alle tragenden Bauteile. Jedes Fach sucht für
//! ein Bauteil Maße, Bewehrung oder Profil und prüft jeden Kandidaten mit dem
//! vorhandenen Nachweis. Hier entstehen keine eigenen Rechenverfahren.
//!
//! Regeln für alle Fächer:
//! - Schnittgrößen stammen aus dem bestätigten Gebäudelauf im [`Auftrag`].
//! - Fehlt eine Angabe oder ihre Quelle, endet die Suche mit einem Eintrag in
//!   `offen`. Es wird nichts angenommen und nichts still ergänzt.
//! - Ein Vorschlag ändert weder Modell noch Fachstand. Erst die Annahme durch
//!   den Menschen tut das. Danach gilt der Lauf als veraltet und wird neu
//!   gerechnet, weil neue Querschnitte die Schnittgrößen ändern.
//! - Ein Vorschlag ist keine Freigabe.
use crate::{
    entwurf::Stand,
    fem::{Lauf, Netz},
    system::{Körper, R},
};
use serde::{Deserialize, Serialize};

pub(crate) mod annahme;
pub(crate) mod beton;
pub(crate) mod fachbuch;
pub(crate) mod gruendung;
pub(crate) mod holz;
pub(crate) mod lauf;
pub(crate) mod mauerwerk;
pub mod modellauftrag;
#[cfg(test)]
pub(crate) mod probe;
pub(crate) mod stahl;
pub(crate) mod verlauf;

/// Ein bestätigter Lauf mit seinem Fachstand. Alles nur lesend.
// Bis die Suchen der Fächer zusammengeführt sind, liest sie nur der Test.
#[allow(dead_code)]
#[derive(Clone, Copy)]
pub(crate) struct Auftrag<'a> {
    pub stand: &'a Stand,
    pub run: &'a str,
    pub netz: &'a Netz,
    pub lauf: &'a Lauf,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub(crate) enum Fach {
    Beton,
    Holz,
    Stahl,
    Mauerwerk,
    Gruendung,
}

/// Ein Wert vor und nach der Bemessung, etwa Wanddicke oder Profilname.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Angabe {
    pub name: String,
    pub vorher: String,
    pub nachher: String,
    pub einheit: String,
    /// Ändert das PLAN-Modell. Sonst betrifft die Angabe nur den Fachstand.
    pub im_modell: bool,
}

/// Ergebnis der Suche für ein Bauteil.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Vorschlag {
    /// Kennung des Bauteils wie in `Körper::id`.
    pub bauteil: String,
    /// Nummer des verwendeten Nachweises wie in `nachweisplan::BERICHTE`.
    pub nachweis: usize,
    pub angaben: Vec<Angabe>,
    /// Höchste Ausnutzung des gewählten Kandidaten aus dem Nachweis selbst.
    pub ausnutzung: Option<f64>,
    /// Maßgebender Lastfall und maßgebender Einzelnachweis im Wortlaut.
    pub massgebend: Option<(String, String)>,
    /// Zahl der geprüften Kandidaten, damit die Suche nachvollziehbar bleibt.
    pub geprueft: usize,
    /// Herkunft von Lieferreihe, Mindestmaß und Regelwerten.
    pub quellen: Vec<String>,
    /// Fehlende Angaben. Solange hier etwas steht, ist nichts annehmbar.
    pub offen: Vec<String>,
    /// Vollständige Eingabe des Nachweises zum Übernehmen in den Fachstand.
    pub eingabe: serde_json::Value,
}
impl Vorschlag {
    pub fn offen(teil: &Körper, nachweis: usize, grund: impl Into<String>) -> Self {
        Self {
            bauteil: teil.id.clone(),
            nachweis,
            offen: vec![grund.into()],
            ..Default::default()
        }
    }
    /// Alle Angaben vorhanden und höchstens voll ausgenutzt.
    pub fn annehmbar(&self) -> bool {
        self.offen.is_empty()
            && !self.angaben.is_empty()
            && self.ausnutzung.is_some_and(|x| x.is_finite() && (0. ..=1.).contains(&x))
    }
}

/// `None`, wenn das Fach für dieses Bauteil nicht zuständig ist.
pub(crate) type Suche = fn(&Auftrag, &Körper) -> R<Option<Vorschlag>>;
pub(crate) const FAECHER: [(Fach, Suche); 5] = [
    (Fach::Beton, beton::suchen),
    (Fach::Holz, holz::suchen),
    (Fach::Stahl, stahl::suchen),
    (Fach::Mauerwerk, mauerwerk::suchen),
    (Fach::Gruendung, gruendung::suchen),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unvollstaendig_oder_ueberschritten_ist_nicht_annehmbar() {
        let gut = Vorschlag {
            bauteil: "S-1".into(),
            ausnutzung: Some(1.),
            angaben: vec![Angabe {
                name: "Breite".into(),
                vorher: "200".into(),
                nachher: "240".into(),
                einheit: "mm".into(),
                im_modell: true,
            }],
            ..Default::default()
        };
        assert!(gut.annehmbar());
        for schlecht in [
            Vorschlag { ausnutzung: Some(1.0001), ..gut.clone() },
            Vorschlag { ausnutzung: Some(f64::NAN), ..gut.clone() },
            Vorschlag { ausnutzung: None, ..gut.clone() },
            Vorschlag { offen: vec!["Betongüte fehlt.".into()], ..gut.clone() },
            Vorschlag { angaben: vec![], ..gut.clone() },
        ] {
            assert!(!schlecht.annehmbar());
        }
    }
}
