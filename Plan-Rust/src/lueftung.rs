//! LUE-03 · Luftmengen je Raum und Geschoss.
//!
//! Zu- und Abluft sind Eingaben mit Quelle, Stand und Eingaberevision. Das
//! Modul kennt keine Norm- oder Richtwerte. Ein fehlender Wert bleibt offen,
//! auch eine Null muss belegt sein. Überströmwege verbinden zwei Räume über
//! eine Tür oder eine offene Verbindung. Ihre Menge ist entweder belegt oder
//! folgt eindeutig aus den Raumbilanzen. Gerechnet wird im gemeinsamen
//! Rechenstand (RECH-01), siehe `rechnen`. Kanäle und Formteile stehen in
//! `kanaele`. Bemessen wird nichts.
//!
//! Änderungen laufen nur über `auftrag::Auftrag`. Fenster und Agent nutzen
//! denselben Weg mit Vorschau, Übernahme als ein Schritt und Rücknahme.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

mod ansicht;
mod aufbau;
mod auftrag;
mod bilanz;
mod eingabe;
mod fenster;
mod grundlage;
pub(crate) mod kanaele; // LUE-04
mod protokoll;
mod rechnen;
#[cfg(test)]
mod tests;

pub(crate) use bilanz::{Befundart, Bilanz, Ort}; // LIVE-03
pub(crate) use fenster::Fenster;
pub(crate) use grundlage::Modell; // LIVE-03

type R<T> = Result<T, String>;

/// Halbe letzte angezeigte Stelle in m³/h. Sie gleicht nur Zahlenrauschen aus
/// und ist keine fachliche Toleranz.
const GENAU: f64 = 0.005;
/// Steht unter jeder Darstellung der Luftmengen.
const HINWEIS: &str =
    "Entwurf aus belegten Eingaben. Keine Norm- oder Auslegungsprüfung, keine fachliche Freigabe.";
/// Obergrenze einer einzelnen Eingabe in m³/h gegen Tippfehler.
const GRENZE: f64 = 1.0e6;

/// Beleg eines Sollwerts, etwa ein Lüftungskonzept mit Datum oder Index.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Quelle {
    pub titel: String,
    pub stand: String,
}
impl Quelle {
    pub fn text(&self) -> String {
        format!("{} · {}", self.titel, self.stand)
    }
    fn pruefe(&self) -> R<()> {
        text_ok(&self.titel, 96, "Quelle")?;
        text_ok(&self.stand, 48, "Stand der Quelle")
    }
}

/// Belegte Luftmenge in m³/h.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Sollwert {
    pub wert: f64,
    pub quelle: Quelle,
    /// Eingaberevision, mit der dieser Wert entstanden ist.
    pub eingabe: u32,
    /// Raumfläche bei der Eingabe. Ändert sich der Raum, folgt ein Hinweis.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flaeche: Option<f64>,
}
impl Sollwert {
    fn pruefe(&self, eingabe: u32) -> R<()> {
        if !(0.0..=GRENZE).contains(&self.wert) {
            return Err("Luftmenge ab 0 m³/h als Zahl eingeben.".into());
        }
        if self.eingabe == 0 || self.eingabe > eingabe {
            return Err("Eingaberevision der Luftmenge ist ungültig.".into());
        }
        if self.flaeche.is_some_and(|f| !(0.0..=1.0e10).contains(&f)) {
            return Err("Raumfläche zur Luftmenge ist ungültig.".into());
        }
        self.quelle.pruefe()
    }
    /// Quelle, Stand und Eingaberevision für die Herkunft im Rechenstand.
    fn stand(&self) -> String {
        format!("{} · Eingabe {}", self.quelle.text(), self.eingabe)
    }
}

/// Sollwerte eines Raums. `None` heißt offen, nicht null.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Raumluft {
    /// Bezeichnung bei der letzten Eingabe. Sie hilft bei der Zuordnung, wenn
    /// der Raum im Modell nicht mehr vorkommt.
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zuluft: Option<Sollwert>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub abluft: Option<Sollwert>,
}

/// Tür eines Überströmwegs mit ihrer dauerhaften Kennung.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Tuerbezug {
    pub id: u32,
    pub kennung: String,
}

/// Gerichteter Überströmweg zwischen zwei Räumen. Die Raumschlüssel stammen
/// aus dem Raumbuch.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Weg {
    pub id: u32,
    pub von: String,
    pub nach: String,
    /// Ohne Tür eine offene Verbindung, etwa ein Treppenauge.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tuer: Option<Tuerbezug>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Belegte Menge. `None` heißt: aus den Raumbilanzen ermitteln.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub menge: Option<Sollwert>,
}
impl Weg {
    pub fn titel(&self) -> String {
        match &self.tuer {
            Some(t) => format!("Ü{} · Tür {}", self.id, t.id),
            None => format!("Ü{} · {}", self.id, self.name),
        }
    }
}

/// Luftmengen des Projekts.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Lueftung {
    /// Fortlaufende Eingaberevision. Jeder übernommene Schritt erhöht sie.
    pub eingabe: u32,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub raeume: BTreeMap<String, Raumluft>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub wege: BTreeMap<u32, Weg>,
    /// LUE-04: Kanäle und Formteile zu den Strängen des Leitungsnetzes.
    #[serde(default, skip_serializing_if = "kanaele::Kanaele::is_empty")]
    pub kanaele: kanaele::Kanaele,
}
impl Lueftung {
    pub fn is_empty(&self) -> bool {
        self.eingabe == 0 && self.leer() && self.kanaele.is_empty()
    }
    /// Keine Räume und Wege. Die Eingaberevision kann trotzdem weiterzählen.
    pub fn leer(&self) -> bool {
        self.raeume.is_empty() && self.wege.is_empty()
    }
    fn naechste_id(&self) -> u32 {
        self.wege
            .keys()
            .next_back()
            .map_or(1, |k| k.saturating_add(1))
    }
    /// Unabhängig vom Grundriss. Ob Räume und Türen noch passen, prüft die
    /// Bilanz und meldet es dort. Eine Wandänderung löscht keine Eingaben.
    pub fn pruefe(&self) -> R<()> {
        if self.raeume.len() > 20_000 || self.wege.len() > 20_000 {
            return Err("Luftmengen · Zu viele Räume oder Überströmwege.".into());
        }
        for (key, r) in &self.raeume {
            schluessel_ok(key)?;
            let name = |e: String| format!("Luftmengen · {} · {e}", r.name);
            text_ok(&r.name, 160, "Raumname").map_err(name)?;
            if r.zuluft.is_none() && r.abluft.is_none() {
                return Err(name("Eintrag ohne Luftmenge.".into()));
            }
            for s in r.zuluft.iter().chain(&r.abluft) {
                s.pruefe(self.eingabe).map_err(name)?;
            }
        }
        let mut tueren = std::collections::BTreeSet::new();
        for (id, w) in &self.wege {
            let name = |e: String| format!("Überströmweg Ü{id} · {e}");
            if *id == 0 || *id != w.id {
                return Err(name("Nummer ist ungültig.".into()));
            }
            schluessel_ok(&w.von).map_err(name)?;
            schluessel_ok(&w.nach).map_err(name)?;
            if w.von == w.nach {
                return Err(name("Zwei verschiedene Räume verbinden.".into()));
            }
            match &w.tuer {
                Some(t) => {
                    if t.id == 0 || t.kennung.is_empty() || t.kennung.len() > 128 {
                        return Err(name("Türbezug ist ungültig.".into()));
                    }
                    if !tueren.insert(t.kennung.as_str()) {
                        return Err(name(format!("Tür {} ist bereits belegt.", t.id)));
                    }
                }
                None => text_ok(&w.name, 64, "Bezeichnung").map_err(name)?,
            }
            if let Some(s) = &w.menge {
                s.pruefe(self.eingabe).map_err(name)?;
            }
        }
        self.kanaele.pruefe(self.eingabe)
    }
}

fn text_ok(t: &str, max: usize, was: &str) -> R<()> {
    if t.trim().is_empty() {
        return Err(format!("{was} fehlt."));
    }
    if t.trim() != t || t.chars().count() > max || t.chars().any(char::is_control) {
        return Err(format!(
            "{was} prüfen. Bis zu {max} Zeichen ohne äußere Leerzeichen sind möglich."
        ));
    }
    Ok(())
}
fn schluessel_ok(k: &str) -> R<()> {
    if k.is_empty() || k.len() > 32_768 || k.chars().any(char::is_control) {
        return Err("Raumbezug der Luftmenge ist ungültig.".into());
    }
    Ok(())
}

/// Luftmenge mit einer Nachkommastelle, bei feineren Werten mit zwei.
fn zahl(v: f64) -> String {
    let fein = ((v * 10.).round() / 10. - v).abs() >= GENAU;
    let k = if fein { 100. } else { 10. };
    // Die Addition macht aus −0 eine 0.
    let v = (v * k).round() / k + 0.0;
    let text = if fein {
        format!("{v:.2}")
    } else {
        format!("{v:.1}")
    };
    text.replace('.', ",").replace('-', "−")
}
/// Mit Vorzeichen für Salden.
fn saldo(v: f64) -> String {
    if v >= GENAU {
        format!("+{}", zahl(v))
    } else {
        zahl(v)
    }
}
