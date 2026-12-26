//! SAN-04, SAN-05 · Schmutzwasser vom Entwässerungsgegenstand bis zum Kanalanschluss,
//! mit Quellen, Einheiten, Eingaberevision und Zwischenwerten.
//!
//! Punkte, Strecken und Höhen kommen aus dem Gewerk Abwasser im Leitungsnetz.
//! Anschlusswerte, Abflusskennzahl, Innendurchmesser, Rauheit und zulässige
//! Werte sind Eingaben mit Quelle. Das Modul legt keine Nennweite fest.
use crate::trinkwasser::block::{feld, Block, Form, Kennfeld};
use crate::{detail::Book, kern::Doc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

mod ansicht;
mod auswertung;
mod bericht;
mod fachauftrag; // KI-10
mod fenster;
mod hoehen; // SAN-05
mod schnitt; // SAN-05
#[cfg(test)]
mod tests;
mod verfahren;
mod vorgang;
pub(crate) use auswertung::{kanaltext, Auswertung, LOTRECHT}; // SAN-06
pub(crate) use bericht::dateien;
pub(crate) use fachauftrag::FACHAUFTRAG;
pub(crate) use fenster::Fenster;
pub(crate) use vorgang::Vorgang;

type R<T> = Result<T, String>;

const INNEN: Kennfeld = feld("innen", "Innendurchmesser", "mm", 10., 3000.);
const FALLEITUNG: Kennfeld = feld(
    "falleitung",
    "Zulässiger Abfluss der Falleitung",
    "l/s",
    0.01,
    1000.,
);
const FUELLUNG: Kennfeld = feld("fuellung", "Zulässiger Füllungsgrad h/d", "1", 0.05, 1.);
const AUSSEN: Kennfeld = feld("aussen", "Außendurchmesser", "mm", 10., 3500.);
const MINDESTGEFAELLE: Kennfeld = feld("mindestgefaelle", "Mindestgefälle", "%", 0., 100.);
const GELAENDE: Kennfeld = feld("gelaende", "Geländehöhe", "m", -1000., 10_000.);
const UEBERDECKUNG: Kennfeld = feld("ueberdeckung", "Mindestüberdeckung", "m", 0., 50.);

/// SAN-05: Verlegung einer liegenden Leitung.
pub(crate) const LAGE: [(&str, &str); 2] = [("gebaeude", "Im Gebäude"), ("erde", "Im Erdreich")];

/// Lüftungsarten der Falleitung.
pub(crate) const LUEFTUNG: [(&str, &str); 4] = [
    ("haupt", "Hauptlüftung über Dach"),
    ("neben", "Nebenlüftung"),
    ("umlauf", "Umlüftung"),
    ("ventil", "Belüftungsventil"),
];
/// Zusätzlich an einer liegenden Strecke wählbar.
pub(crate) const BELUEFTET: (&str, &str) = ("leitung", "Belüftete Anschlussleitung");

/// Vorgaben für den ganzen Strang.
pub(crate) const VORGABEN: Form = Form {
    titel: "Vorgaben für den ganzen Strang",
    felder: &[
        feld("k", "Abflusskennzahl K", "1", 0.01, 10.),
        feld("rauheit", "Betriebliche Rauheit", "mm", 0.0001, 20.),
        feld("zaeh", "Kinematische Viskosität", "mm²/s", 0.1, 20.),
        FUELLUNG,
        feld("tempo", "Mindestgeschwindigkeit", "m/s", 0., 10.),
        INNEN,
        FALLEITUNG,
        feld("winkel", "Zulässiger Anschlusswinkel", "°", 1., 90.),
        feld(
            "unbelueftet",
            "Größte Länge unbelüfteter Anschlussleitungen",
            "m",
            0.1,
            100.,
        ),
    ],
    liste: "",
    spalten: &[],
    wahl: &[("lueftung", "Lüftung der Falleitungen")],
    bezug: "",
};
/// Angaben einer Strecke. Was offen bleibt, gilt aus dem ganzen Strang.
pub(crate) const STRECKE: Form = Form {
    titel: "Angaben zu dieser Strecke",
    felder: &[
        INNEN,
        FALLEITUNG,
        FUELLUNG,
        AUSSEN,
        MINDESTGEFAELLE,
        GELAENDE,
        UEBERDECKUNG,
    ],
    liste: "",
    spalten: &[],
    wahl: &[("lueftung", "Lüftung"), ("lage", "Verlegung")],
    bezug: "",
};
/// SAN-05: Höhen und Mindestwerte für den ganzen Strang.
pub(crate) const HOEHEN: Form = Form {
    titel: "Höhen im ganzen Strang",
    felder: &[
        MINDESTGEFAELLE,
        AUSSEN,
        feld(
            "kanal",
            "Sohlhöhe des Kanals am Anschluss",
            "m",
            -1000.,
            10_000.,
        ),
        feld("rueckstau", "Rückstauebene", "m", -1000., 10_000.),
        GELAENDE,
        UEBERDECKUNG,
    ],
    liste: "",
    spalten: &[],
    wahl: &[],
    bezug: "",
};
pub(crate) const GEGENSTAND: Form = Form {
    titel: "Entwässerungsgegenstand",
    felder: &[
        feld("du", "Anschlusswert DU", "l/s", 0., 100.),
        feld("dauer", "Dauer- oder Pumpenabfluss", "l/s", 0., 1000.),
    ],
    liste: "",
    spalten: &[],
    wahl: &[],
    bezug: "",
};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Strang {
    #[serde(skip_serializing_if = "Block::is_empty")]
    pub vorgaben: Block,
    /// SAN-05: Höhen und Mindestwerte.
    #[serde(skip_serializing_if = "Block::is_empty")]
    pub hoehen: Block,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub strecken: BTreeMap<u32, Block>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub gegenstaende: BTreeMap<u32, Block>,
}
impl Strang {
    fn is_empty(&self) -> bool {
        *self == Self::default()
    }
    fn pruefe(&self, was: &str) -> R<()> {
        if self.strecken.len() > 100_000 || self.gegenstaende.len() > 50_000 {
            return Err(format!("{was} · Zu viele Angaben."));
        }
        let lueftung = |b: &Block, was: &str, leitung: bool| match b.text("lueftung") {
            Some(t) if !LUEFTUNG.iter().any(|l| l.0 == t) && !(leitung && t == BELUEFTET.0) => {
                Err(format!("{was} · Lüftungsart {t} ist unbekannt."))
            }
            _ => Ok(()),
        };
        self.vorgaben.pruefe(&VORGABEN, was)?;
        lueftung(&self.vorgaben, was, false)?;
        self.hoehen.pruefe(&HOEHEN, was)?;
        for (id, b) in &self.strecken {
            let was = format!("{was} · Strecke {id}");
            b.pruefe(&STRECKE, &was)?;
            lueftung(b, &was, true)?;
            let lage = b.text("lage");
            if lage.is_some_and(|t| !LAGE.iter().any(|l| l.0 == t)) {
                return Err(format!("{was} · Verlegung prüfen."));
            }
        }
        for (id, b) in &self.gegenstaende {
            b.pruefe(&GEGENSTAND, &format!("{was} · Gegenstand {id}"))?;
        }
        Ok(())
    }
    /// Block und Form, aus denen ein Kennwert der Strecke stammt. Ihre eigene
    /// Angabe geht vor, danach gelten Vorgaben und Höhen des Strangs.
    fn quelle(&self, strecke: u32, key: &str) -> (&Block, &'static Form) {
        match self.strecken.get(&strecke) {
            Some(b) if b.angaben.contains_key(key) => (b, &STRECKE),
            _ if VORGABEN.felder.iter().any(|f| f.key == key) => (&self.vorgaben, &VORGABEN),
            _ => (&self.hoehen, &HOEHEN),
        }
    }
    fn lage(&self, strecke: u32) -> Option<&str> {
        self.strecken.get(&strecke)?.text("lage")
    }
    /// SAN-06: Innendurchmesser einer Strecke mit seiner Quelle.
    pub(crate) fn innen(&self, strecke: u32) -> Option<&crate::trinkwasser::Angabe> {
        self.quelle(strecke, INNEN.key).0.angaben.get(INNEN.key)
    }
    fn wert(&self, strecke: u32, key: &str) -> Option<f64> {
        self.quelle(strecke, key).0.wert(key)
    }
    fn lueftung(&self, strecke: u32) -> Option<&str> {
        self.strecken
            .get(&strecke)
            .and_then(|b| b.text("lueftung"))
            .or_else(|| self.vorgaben.text("lueftung"))
    }
}

/// Alle Eingaben zum Schmutzwasser im Projekt. `revision` steigt mit jedem
/// übernommenen Vorgang und steht in jedem Rechenlauf.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Abwasser {
    pub revision: u32,
    /// Schlüssel ist die Strangnummer des Leitungsnetzes.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub straenge: BTreeMap<u16, Strang>,
}
impl Abwasser {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
    pub fn pruefe(&self) -> R<()> {
        if self.straenge.len() > 999 {
            return Err("Abwasser · Zu viele Angaben.".into());
        }
        for (nr, s) in &self.straenge {
            s.pruefe(&format!("Abwasser {nr:02}"))?;
        }
        Ok(())
    }
}

/// Alle Abwasserstränge des Projekts auswerten.
pub(crate) fn auswerten(d: &Doc, b: &Book) -> Vec<Auswertung> {
    crate::netze::trinkwasser::abwasser(d, b)
        .into_values()
        .map(|n| Auswertung::neu(n, b))
        .collect()
}
