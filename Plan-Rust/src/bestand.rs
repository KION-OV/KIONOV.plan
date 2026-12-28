//! BIM-18 · Bestand und Schäden.
//!
//! Der Befund hält fest, wie ein Bauteil vor Ort tatsächlich steht: Lage und
//! Schiefstellung der Wandflächen aus Messpunkten, Nischen und Schäden. Er
//! verweist auf eine Kopie der Wand zum Zeitpunkt der Aufnahme. Spätere
//! Planungsänderungen, auch eine begradigte Neubauvariante, ändern ihn nicht.
//! Änderungen laufen ausschließlich über [`Vorgang`].
use crate::kern::{Item, Kind, Pt};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub(crate) mod ansicht;
mod befund;
mod vorgang;
#[cfg(test)]
mod tests;

pub(crate) use befund::Bestandsschnitt;
pub(crate) use vorgang::Vorgang;

type R<T> = Result<T, String>;

/// Prüfgrenze für die Restabweichung der Messpunkte gegen die ebene
/// Wandfläche. Entspricht der Gebäudegrenze aus AUF-16.
pub(crate) const GRENZE: f64 = 0.020;

/// Wandseite in Richtung A → B.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Seite {
    #[default]
    Links,
    Rechts,
}
impl Seite {
    pub const ALLE: [Self; 2] = [Self::Links, Self::Rechts];
    pub fn titel(self) -> &'static str {
        match self {
            Self::Links => "links",
            Self::Rechts => "rechts",
        }
    }
    /// Tiefenkoordinate der Wandform: 1 ist links, 0 ist rechts.
    pub fn q(self) -> f64 {
        match self {
            Self::Links => 1.,
            Self::Rechts => 0.,
        }
    }
}

/// Wo eine Aussage herkommt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Herkunft {
    #[default]
    Aufmass,
    Laserscan,
    Foto,
    Begehung,
    Gutachten,
    /// Vorschlag des Agenten, fachlich noch nicht bestätigt.
    Vorschlag,
}
impl Herkunft {
    pub const ALLE: [Self; 6] = [
        Self::Aufmass,
        Self::Laserscan,
        Self::Foto,
        Self::Begehung,
        Self::Gutachten,
        Self::Vorschlag,
    ];
    pub fn titel(self) -> &'static str {
        match self {
            Self::Aufmass => "Aufmaß",
            Self::Laserscan => "Laserscan",
            Self::Foto => "Foto",
            Self::Begehung => "Begehung",
            Self::Gutachten => "Gutachten",
            Self::Vorschlag => "Agentenvorschlag",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Quelle {
    pub art: Herkunft,
    /// Belegnummer, Blatt oder Dateiname. Darf leer bleiben.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub beleg: String,
    /// ISO-Datum der Aufnahme, zum Beispiel 2026-12-14.
    pub datum: String,
}
impl Quelle {
    pub fn text(&self) -> String {
        if self.beleg.is_empty() {
            format!("{} · {}", self.art.titel(), self.datum)
        } else {
            format!("{} {} · {}", self.art.titel(), self.beleg, self.datum)
        }
    }
    fn pruefe(&self) -> R<()> {
        datum(&self.datum)?;
        text(&self.beleg, 80, "Beleg")
    }
}

/// Gemessene Lage einer Wandfläche quer zur Achse. `lage` ist positiv nach
/// links in Richtung A → B, bezogen auf die Achse der Wand bei der Aufnahme.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Messpunkt {
    pub station: f64,
    pub hoehe: f64,
    pub seite: Seite,
    pub lage: f64,
}

/// Nische als rechteckige Vertiefung von einer Wandseite aus. Die Rückwand
/// läuft parallel zur geneigten Wandfläche.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Nische {
    /// Station der Nischenmitte.
    pub mitte: f64,
    pub breite: f64,
    pub bruestung: f64,
    pub hoehe: f64,
    pub tiefe: f64,
    pub seite: Seite,
}
impl Nische {
    pub fn von_bis(&self) -> [f64; 2] {
        [self.mitte - self.breite * 0.5, self.mitte + self.breite * 0.5]
    }
    pub fn oben(&self) -> f64 {
        self.bruestung + self.hoehe
    }
}

/// Befund einer Bestandswand.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Wandbefund {
    /// Wand und Öffnungen zum Zeitpunkt der Aufnahme.
    pub wand: Item,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub oeffnungen: Vec<Item>,
    pub ebene: usize,
    /// Neigung der Wandmitte nach links pro Meter Höhe, aus den Messpunkten.
    pub neigung: f64,
    /// Versatz der Wandmitte am Wandfuß gegenüber der Achse, aus den Messpunkten.
    pub versatz: f64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub messpunkte: Vec<Messpunkt>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub nischen: Vec<Nische>,
    pub quelle: Quelle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Kategorie {
    #[default]
    Riss,
    Feuchte,
    Schimmel,
    Abplatzung,
    Holzschaden,
    Korrosion,
    Verformung,
    Sonstiges,
}
impl Kategorie {
    pub const ALLE: [Self; 8] = [
        Self::Riss,
        Self::Feuchte,
        Self::Schimmel,
        Self::Abplatzung,
        Self::Holzschaden,
        Self::Korrosion,
        Self::Verformung,
        Self::Sonstiges,
    ];
    pub fn titel(self) -> &'static str {
        match self {
            Self::Riss => "Riss",
            Self::Feuchte => "Feuchte",
            Self::Schimmel => "Schimmel",
            Self::Abplatzung => "Abplatzung",
            Self::Holzschaden => "Holzschaden",
            Self::Korrosion => "Korrosion",
            Self::Verformung => "Verformung",
            Self::Sonstiges => "Sonstiges",
        }
    }
    pub fn kurz(self) -> &'static str {
        match self {
            Self::Riss => "R",
            Self::Feuchte => "F",
            Self::Schimmel => "S",
            Self::Abplatzung => "A",
            Self::Holzschaden => "H",
            Self::Korrosion => "K",
            Self::Verformung => "V",
            Self::Sonstiges => "?",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Stand {
    #[default]
    Erfasst,
    Bewertet,
    Beauftragt,
    Behoben,
    Verworfen,
}
impl Stand {
    pub const ALLE: [Self; 5] = [
        Self::Erfasst,
        Self::Bewertet,
        Self::Beauftragt,
        Self::Behoben,
        Self::Verworfen,
    ];
    pub fn titel(self) -> &'static str {
        match self {
            Self::Erfasst => "Erfasst",
            Self::Bewertet => "Bewertet",
            Self::Beauftragt => "Beauftragt",
            Self::Behoben => "Behoben",
            Self::Verworfen => "Verworfen",
        }
    }
    pub fn offen(self) -> bool {
        matches!(self, Self::Erfasst | Self::Bewertet | Self::Beauftragt)
    }
}

/// Ort eines Schadens am Bauteil. Der Grundrisspunkt wird bei der Erfassung
/// aus der Wand berechnet und bleibt danach fest.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Ort {
    pub bauteil: u32,
    pub ebene: usize,
    pub station: f64,
    pub hoehe: f64,
    pub seite: Seite,
    pub punkt: Pt,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Schaden {
    pub id: u32,
    pub ort: Ort,
    pub kategorie: Kategorie,
    pub quelle: Quelle,
    pub stand: Stand,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub notiz: String,
    /// Datum der letzten Standänderung.
    pub geaendert: String,
}
impl Schaden {
    pub fn ort_text(&self) -> String {
        format!(
            "Wand #{} · {} · {} m / {} m",
            self.ort.bauteil,
            self.ort.seite.titel(),
            ansicht::komma(self.ort.station, 2),
            ansicht::komma(self.ort.hoehe, 2)
        )
    }
}

#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Bestand {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub waende: BTreeMap<u32, Wandbefund>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub schaeden: BTreeMap<u32, Schaden>,
}
impl Bestand {
    pub fn is_empty(&self) -> bool {
        self.waende.is_empty() && self.schaeden.is_empty()
    }
    pub fn naechste_id(&self) -> u32 {
        self.schaeden.keys().next_back().map_or(1, |k| k + 1)
    }
    pub fn befund(&self, wand: u32) -> Option<&Wandbefund> {
        self.waende.get(&wand)
    }
    pub fn schaeden_an(&self, wand: u32) -> impl Iterator<Item = &Schaden> {
        self.schaeden.values().filter(move |s| s.ort.bauteil == wand)
    }
    /// Unabhängig vom aktuellen Entwurf: der Befund steht für sich.
    pub fn pruefe(&self, ebenen: usize) -> R<()> {
        if self.waende.len() > 4096 || self.schaeden.len() > 20000 {
            return Err("Zu viele Befunde im Bestand.".into());
        }
        for (&id, b) in &self.waende {
            let name = format!("Befund Wand #{id}");
            if b.wand.id != id || b.wand.kind != Kind::Wall || b.ebene >= ebenen.max(1) {
                return Err(format!("{name} · Wandbezug oder Ebene ungültig."));
            }
            b.quelle.pruefe().map_err(|e| format!("{name} · {e}"))?;
            if b.oeffnungen.len() > 512 || b.messpunkte.len() > 2000 || b.nischen.len() > 64 {
                return Err(format!("{name} · Zu viele Einträge."));
            }
            b.schnitt().map_err(|e| format!("{name} · {e}"))?;
        }
        for (&id, s) in &self.schaeden {
            if s.id != id || id == 0 || s.ort.ebene >= ebenen.max(1) {
                return Err(format!("Schaden {id} · Nummer oder Ebene ungültig."));
            }
            if ![s.ort.station, s.ort.hoehe, s.ort.punkt.x, s.ort.punkt.y]
                .iter()
                .all(|v| v.is_finite() && v.abs() < 1e5)
                || s.ort.station < 0.
                || s.ort.hoehe < 0.
            {
                return Err(format!("Schaden {id} · Ort ungültig."));
            }
            s.quelle.pruefe().map_err(|e| format!("Schaden {id} · {e}"))?;
            datum(&s.geaendert).map_err(|e| format!("Schaden {id} · {e}"))?;
            text(&s.notiz, 400, "Notiz").map_err(|e| format!("Schaden {id} · {e}"))?;
        }
        Ok(())
    }
}

fn text(t: &str, max: usize, was: &str) -> R<()> {
    if t.chars().count() > max || t.chars().any(char::is_control) {
        return Err(format!("{was} zu lang oder mit Steuerzeichen."));
    }
    Ok(())
}

/// Nur ISO-Datum JJJJ-MM-TT mit plausiblem Monat und Tag.
pub(crate) fn datum(t: &str) -> R<()> {
    let b = t.as_bytes();
    let ziffern = |r: std::ops::Range<usize>| b[r].iter().all(u8::is_ascii_digit);
    let ok = b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && ziffern(0..4)
        && ziffern(5..7)
        && ziffern(8..10)
        && {
            let m: u32 = t[5..7].parse().unwrap_or(0);
            let d: u32 = t[8..10].parse().unwrap_or(0);
            let y: u32 = t[0..4].parse().unwrap_or(0);
            (1900..=2200).contains(&y) && (1..=12).contains(&m) && (1..=31).contains(&d)
        };
    if ok {
        Ok(())
    } else {
        Err(format!("Datum „{t}“ als JJJJ-MM-TT angeben."))
    }
}
