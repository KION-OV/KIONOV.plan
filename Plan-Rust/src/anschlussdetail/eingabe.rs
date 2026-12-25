//! Eingaben zum Anschluss. Jede Angabe trägt ihre Quelle. Leere Felder
//! bleiben offen und erscheinen als offener Punkt, nie als Vorgabewert.
use super::{Anschluss, R};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Längster Text eines Feldes.
const TEXT: usize = 300;

pub(super) fn text_ok(name: &str, t: &str) -> R<()> {
    if t.chars().count() > TEXT {
        return Err(format!("{name}: Der Text ist länger als {TEXT} Zeichen."));
    }
    Ok(())
}
/// Grenze gegen Tippfehler, keine fachliche Empfehlung.
pub(super) fn mass_ok(name: &str, v: Option<f64>, max: f64) -> R<()> {
    if v.is_some_and(|v| !v.is_finite() || !(0. ..=max).contains(&v)) {
        return Err(format!("{name}: Das Maß liegt außerhalb des Eingabebereichs 0 bis {max} mm."));
    }
    Ok(())
}
pub(super) fn voll(t: &str) -> bool {
    !t.trim().is_empty()
}

/// Festlegung mit Beleg.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Angabe {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub text: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub quelle: String,
}
impl Angabe {
    pub(crate) fn leer(&self) -> bool {
        *self == Self::default()
    }
    /// Erst mit Text und Quelle ist ein offener Punkt geklärt.
    pub(crate) fn belegt(&self) -> bool {
        voll(&self.text) && voll(&self.quelle)
    }
    pub(super) fn pruefe(&self, name: &str) -> R<()> {
        text_ok(name, &self.text)?;
        text_ok("Quelle", &self.quelle)
    }
    pub(super) fn kuerzen(&mut self) {
        kuerzen(&mut self.text);
        kuerzen(&mut self.quelle);
    }
}
pub(super) fn kuerzen(t: &mut String) {
    *t = t.trim().to_owned();
}

/// Abdichtungsband oder gleichwertige Abdichtung zwischen Rahmen und Bauteil.
/// Die nötigen Klebeflächen stammen aus der Einbauanleitung.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Band {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub bezeichnung: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub breite: Option<f64>,
    /// Nötige Überdeckung auf dem Rahmen.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub auf_rahmen: Option<f64>,
    /// Nötige Überdeckung auf dem Bauteil neben der Fuge.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub auf_bauteil: Option<f64>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub quelle: String,
}
impl Band {
    pub(crate) fn leer(&self) -> bool {
        *self == Self::default()
    }
    /// Was für eine vollständige Festlegung fehlt.
    pub(crate) fn fehlt(&self) -> Vec<&'static str> {
        [
            (voll(&self.bezeichnung), "Bezeichnung"),
            (self.breite.is_some(), "Breite"),
            (self.auf_rahmen.is_some(), "Überdeckung auf dem Rahmen"),
            (self.auf_bauteil.is_some(), "Überdeckung auf dem Bauteil"),
            (voll(&self.quelle), "Quelle"),
        ]
        .into_iter()
        .filter(|(da, _)| !da)
        .map(|(_, name)| name)
        .collect()
    }
    fn pruefe(&self) -> R<()> {
        text_ok("Bezeichnung", &self.bezeichnung)?;
        text_ok("Quelle", &self.quelle)?;
        mass_ok("Breite", self.breite, 1000.)?;
        mass_ok("Überdeckung auf dem Rahmen", self.auf_rahmen, 500.)?;
        mass_ok("Überdeckung auf dem Bauteil", self.auf_bauteil, 500.)
    }
}

/// Tragendes Element vor der Tragschicht, etwa eine Montagezarge. Damit bekommt
/// ein Fenster in der Dämmebene einen festen Grund neben dem Rahmen.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Vorwand {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub bezeichnung: String,
    /// Tiefe vor der Außenfläche der Tragschicht.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tiefe: Option<f64>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub quelle: String,
}
impl Vorwand {
    pub(crate) fn leer(&self) -> bool {
        *self == Self::default()
    }
    /// Wirksame Tiefe. Unvollständige Angaben zählen nicht.
    pub(crate) fn wirksam(&self) -> Option<f64> {
        self.tiefe.filter(|t| *t > 0. && voll(&self.bezeichnung) && voll(&self.quelle))
    }
    fn pruefe(&self) -> R<()> {
        text_ok("Bezeichnung", &self.bezeichnung)?;
        text_ok("Quelle", &self.quelle)?;
        mass_ok("Tiefe der Vorwandmontage", self.tiefe, 400.)
    }
}

/// Anforderungen, die dieses Modul führt und nicht berechnet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Anforderungsart {
    Feuchte,
    Luftdichtheit,
    Schlagregen,
}
impl Anforderungsart {
    pub(crate) const ALLE: [Self; 3] = [Self::Feuchte, Self::Luftdichtheit, Self::Schlagregen];
    pub(crate) fn titel(self) -> &'static str {
        match self {
            Self::Feuchte => "Feuchte",
            Self::Luftdichtheit => "Luftdichtheit",
            Self::Schlagregen => "Schlagregen",
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Anforderung {
    /// Was gilt, mit eigenen Worten.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub vorgabe: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub quelle: String,
    /// Beleg des Nachweises, etwa ein Berechnungsstand aus buildingphysics.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub nachweis: String,
}
impl Anforderung {
    pub(crate) fn leer(&self) -> bool {
        *self == Self::default()
    }
    /// Offener Punkt zu dieser Anforderung, falls noch etwas fehlt.
    pub(crate) fn offen(&self) -> Option<&'static str> {
        if !voll(&self.vorgabe) || !voll(&self.quelle) {
            Some("Anforderung mit Quelle fehlt.")
        } else if !voll(&self.nachweis) {
            Some("Nachweis fehlt. Er entsteht in KIONOV.buildingphysics.")
        } else {
            None
        }
    }
}

/// Eingaben aus DET-03 für eine Öffnung.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Abdichtung {
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub innen: BTreeMap<Anschluss, Band>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub aussen: BTreeMap<Anschluss, Band>,
    /// Dämmung in der Fuge zwischen Rohbau und Stock.
    #[serde(skip_serializing_if = "Angabe::leer")]
    pub fugendaemmung: Angabe,
    /// Schicht der Wand, an die die innere Abdichtung anschließt.
    #[serde(skip_serializing_if = "Angabe::leer")]
    pub luftdichte_ebene: Angabe,
    /// Unterer Anschluss bei Türen und bodentiefen Fenstern.
    #[serde(skip_serializing_if = "Angabe::leer")]
    pub schwelle: Angabe,
    /// Dämmung und Abdichtung rund um einen Verschattungskasten.
    #[serde(skip_serializing_if = "Angabe::leer")]
    pub kasten: Angabe,
    /// Ständer oder Laibungsprofil neben der Öffnung einer Ständerwand.
    #[serde(skip_serializing_if = "Angabe::leer")]
    pub laibungsprofil: Angabe,
    #[serde(skip_serializing_if = "Vorwand::leer")]
    pub vorwand: Vorwand,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub anforderungen: BTreeMap<Anforderungsart, Anforderung>,
}
impl Abdichtung {
    pub(crate) fn leer(&self) -> bool {
        *self == Self::default()
    }
    /// Ohne leere Einträge und Leerzeichen am Rand der Texte.
    pub(crate) fn bereinigt(&self) -> Self {
        let mut a = self.clone();
        for g in [&mut a.fugendaemmung, &mut a.luftdichte_ebene, &mut a.schwelle, &mut a.kasten, &mut a.laibungsprofil]
        {
            g.kuerzen();
        }
        kuerzen(&mut a.vorwand.bezeichnung);
        kuerzen(&mut a.vorwand.quelle);
        for b in a.innen.values_mut().chain(a.aussen.values_mut()) {
            kuerzen(&mut b.bezeichnung);
            kuerzen(&mut b.quelle);
        }
        for f in a.anforderungen.values_mut() {
            kuerzen(&mut f.vorgabe);
            kuerzen(&mut f.quelle);
            kuerzen(&mut f.nachweis);
        }
        a.innen.retain(|_, b| !b.leer());
        a.aussen.retain(|_, b| !b.leer());
        a.anforderungen.retain(|_, f| !f.leer());
        a
    }
    pub(crate) fn pruefe(&self) -> R<()> {
        for (a, b) in self.innen.iter().chain(&self.aussen) {
            if !a.cut().opening() {
                return Err(format!("{} ist kein Anschluss einer Öffnung.", a.name()));
            }
            b.pruefe()?;
        }
        for (name, g) in [
            ("Fugendämmung", &self.fugendaemmung),
            ("Luftdichte Ebene", &self.luftdichte_ebene),
            ("Schwelle", &self.schwelle),
            ("Kasten", &self.kasten),
            ("Laibungsprofil", &self.laibungsprofil),
        ] {
            g.pruefe(name)?;
        }
        self.vorwand.pruefe()?;
        for f in self.anforderungen.values() {
            text_ok("Anforderung", &f.vorgabe)?;
            text_ok("Quelle", &f.quelle)?;
            text_ok("Nachweis", &f.nachweis)?;
        }
        Ok(())
    }
    /// Offene Anforderungen der Öffnung. Sie gelten für alle drei Anschlüsse.
    pub(crate) fn offene_anforderungen(&self) -> Vec<(Anforderungsart, &'static str)> {
        let leer = Anforderung::default();
        Anforderungsart::ALLE
            .into_iter()
            .filter_map(|a| self.anforderungen.get(&a).unwrap_or(&leer).offen().map(|t| (a, t)))
            .collect()
    }
}

/// Freigabe durch eine Fachperson, gebunden an Modell und Eingaben.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Freigabe {
    pub stand: String,
    pub name: String,
}
impl Freigabe {
    pub(super) fn pruefe(&self) -> R<()> {
        if !voll(&self.name) || !voll(&self.stand) {
            return Err("Eine Freigabe braucht den Namen der Fachperson.".into());
        }
        text_ok("Name", &self.name)
    }
}
