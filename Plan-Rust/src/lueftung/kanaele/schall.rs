//! LUE-08 · Schall im Luftnetz je Oktavband.
//!
//! Zwei getrennte Wege: vom Gerät über Kanal, Formstück und Schalldämpfer bis
//! in den Raum, und von einem Raum über das Kanalnetz in einen anderen.
//! Schallleistung, Dämpfung und Strömungsgeräusch kommen vom Hersteller,
//! Absorptionsfläche und Grenzwerte aus dem Projekt. Alles sind Eingaben mit
//! Quelle. Das Modul enthält keine Tabellenwerte und schlägt keine vor.
//!
//! Fehlt ein Wert in einem Oktavband, bleibt dieses Band offen. Der
//! A-bewertete Pegel braucht alle acht Bänder. Verfahren und Quellen stehen in
//! `rechnen` und in `Test/LUE-08/Schall.md`.
use super::*;

mod aufbau;
mod auftrag;
mod auswertung;
mod bild;
mod probe; // Prüfbild
mod raum;
pub(super) mod rechnen;

pub(super) use aufbau::{eintragen, Schallaufbau};
pub(super) use auftrag::Schallauftrag;
pub(super) use auswertung::{lesen, Schallwerte};
#[cfg(test)]
pub(super) use bild::oktaven_lesen;
pub(super) use bild::{ansicht, Schallfelder};
pub(super) use raum::{raumschall, Raumschall};

/// Nennmitten der Oktavbänder in Hz.
pub(super) const BAENDER: [u32; 8] = [63, 125, 250, 500, 1000, 2000, 4000, 8000];
/// Ein Wert je Oktavband. `None` heißt offen, nicht null.
pub(crate) type Oktaven = [Option<f64>; 8];
type Vorhanden = [bool; 8];

/// Name eines Bands im Rechenstand, etwa `b500`.
fn band(i: usize) -> String {
    format!("b{}", BAENDER[i])
}
fn vorhanden(o: &Oktaven) -> Vorhanden {
    o.map(|v| v.is_some())
}
fn beide(a: Vorhanden, b: Vorhanden) -> Vorhanden {
    std::array::from_fn(|i| a[i] && b[i])
}
/// Bänder ohne Wert als Text.
fn luecken(o: &Oktaven) -> Option<String> {
    let fehlt: Vec<String> = (o.iter().zip(BAENDER))
        .filter(|(v, _)| v.is_none())
        .map(|(_, b)| b.to_string())
        .collect();
    (!fehlt.is_empty()).then(|| format!("{} Hz", fehlt.join(", ")))
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Spektrum {
    pub werte: Oktaven,
    pub beleg: Beleg,
}
/// Schallleistungspegel in dB. Er gilt nur für die genannte Luftmenge in m³/h.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Geraeusch {
    pub werte: Oktaven,
    pub menge: f64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Geraeteschall {
    pub geraeusch: Geraeusch,
    pub beleg: Beleg,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Teilart {
    /// Braucht neben der Dämpfung sein Strömungsgeräusch.
    #[default]
    Schalldaempfer,
    /// Formstück oder anderes Bauteil. Ohne Strömungsgeräusch folgt ein
    /// Hinweis.
    Formteil,
}
impl Teilart {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Schalldaempfer => "Schalldämpfer",
            Self::Formteil => "Formteil",
        }
    }
}
/// Schalldämpfer oder Formstück einer Teilstrecke. Die Nummer gibt die
/// Reihenfolge vom Gerät aus vor.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Schallteil {
    pub name: String,
    pub teilart: Teilart,
    /// Punkt im Leitungsnetz, an dem das Teil sitzt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub punkt: Option<u32>,
    /// Einfügungsdämpfung in dB.
    pub daempfung: Oktaven,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub geraeusch: Option<Geraeusch>,
    pub beleg: Beleg,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Schallkanal {
    /// Endpunkte bei der ersten Eingabe, kleinere Nummer zuerst.
    pub enden: [u32; 2],
    /// Dämpfung des geraden Kanals in dB/m.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kanal: Option<Spektrum>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub teile: BTreeMap<u32, Schallteil>,
}
impl Schallkanal {
    fn leer(&self) -> bool {
        self.kanal.is_none() && self.teile.is_empty()
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Schallauslass {
    pub name: String,
    /// Dämpfung in dB mit Anschlusskasten und Mündungsreflexion.
    pub daempfung: Oktaven,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub geraeusch: Option<Geraeusch>,
    /// Abstand zum Hörort in m.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub abstand: Option<f64>,
    /// Richtfaktor Q zum Hörort.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub richtfaktor: Option<f64>,
    /// Öffnungsfläche in m². Nötig, wenn Schall aus dem Raum eintritt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub oeffnung: Option<f64>,
    pub beleg: Beleg,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Schallraum {
    /// Bezeichnung bei der letzten Eingabe.
    pub name: String,
    /// Äquivalente Absorptionsfläche in m².
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub absorption: Option<Spektrum>,
    /// Zulässiger Pegel aus dem Luftnetz in dB(A).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grenze: Option<Angabe>,
}
/// Weg des Schalls aus einem Raum in einen anderen.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Schallpaar {
    pub von: String,
    pub nach: String,
    pub namen: [String; 2],
    /// Geforderte Pegeldifferenz in dB je Oktave.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mindest: Option<Spektrum>,
}
impl Schallpaar {
    pub(super) fn titel(&self) -> String {
        format!("{} nach {}", self.namen[0], self.namen[1])
    }
}

/// Schallangaben zu allen Strängen.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Schall {
    /// Schallleistung des Geräts am Kanalanschluss je Strang.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub geraete: BTreeMap<String, Geraeteschall>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub strecken: BTreeMap<u32, Schallkanal>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub auslaesse: BTreeMap<u32, Schallauslass>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub raeume: BTreeMap<String, Schallraum>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub paare: BTreeMap<u32, Schallpaar>,
}

fn oktaven_ok(o: &Oktaven, von: f64, bis: f64, was: &str) -> R<()> {
    if o.iter().all(Option::is_none) {
        return Err(format!("{was} in mindestens einem Oktavband eingeben."));
    }
    if o.iter().flatten().all(|v| (von..=bis).contains(v)) {
        Ok(())
    } else {
        Err(format!(
            "{was} von {} bis {} eingeben.",
            glatt(von),
            glatt(bis)
        ))
    }
}
impl Geraeusch {
    fn pruefe(&self, was: &str) -> R<()> {
        oktaven_ok(&self.werte, -50., 200., was)?;
        if self.menge > 0. && self.menge <= GRENZE {
            Ok(())
        } else {
            Err(format!("Luftmenge zu {was} über 0 m³/h eingeben."))
        }
    }
}
impl Schall {
    pub fn is_empty(&self) -> bool {
        self.geraete.is_empty()
            && self.strecken.is_empty()
            && self.auslaesse.is_empty()
            && self.raeume.is_empty()
            && self.paare.is_empty()
    }
    /// Gibt es zu diesem Strang Angaben? Ohne sie entsteht kein Rechenschritt.
    pub(super) fn betrifft(&self, netz: &Kanalnetz) -> bool {
        self.geraete.contains_key(&netz.kennung)
            || self.strecken.keys().any(|s| netz.strecken.contains_key(s))
            || self.auslaesse.keys().any(|p| netz.punkte.contains_key(p))
    }
    /// Unabhängig vom Leitungsnetz.
    pub(super) fn pruefe(&self, eingabe: u32) -> R<()> {
        if self.strecken.len() > 100_000 || self.auslaesse.len().max(self.raeume.len()) > 50_000 {
            return Err("Schall · Zu viele Einträge.".into());
        }
        if self.paare.len() > 1000 {
            return Err("Schall · Höchstens 1000 Raumpaare.".into());
        }
        for (k, g) in &self.geraete {
            let ort = |e: String| format!("Schall Gerät {k} · {e}");
            text_ok(k, 16, "Strang").map_err(ort)?;
            g.geraeusch.pruefe("Schallleistung").map_err(ort)?;
            g.beleg.pruefe(eingabe).map_err(ort)?;
        }
        for (id, s) in &self.strecken {
            let ort = |e: String| format!("Schall Strecke {id} · {e}");
            if s.enden[0] == 0 || s.enden[0] >= s.enden[1] || s.leer() {
                return Err(ort("Eintrag ist ungültig.".into()));
            }
            if s.teile.len() > 100 || s.teile.contains_key(&0) {
                return Err(ort("Höchstens 100 Teile je Strecke.".into()));
            }
            if let Some(d) = &s.kanal {
                oktaven_ok(&d.werte, 0., 50., "Dämpfung in dB/m").map_err(ort)?;
                d.beleg.pruefe(eingabe).map_err(ort)?;
            }
            for t in s.teile.values() {
                text_ok(&t.name, 64, "Bezeichnung").map_err(ort)?;
                oktaven_ok(&t.daempfung, 0., 200., "Einfügungsdämpfung").map_err(ort)?;
                if let Some(g) = &t.geraeusch {
                    g.pruefe("Strömungsgeräusch").map_err(ort)?;
                }
                t.beleg.pruefe(eingabe).map_err(ort)?;
            }
        }
        for (id, a) in &self.auslaesse {
            let ort = |e: String| format!("Schall Auslass {id} · {e}");
            text_ok(&a.name, 64, "Bezeichnung").map_err(ort)?;
            oktaven_ok(&a.daempfung, 0., 200., "Dämpfung").map_err(ort)?;
            if let Some(g) = &a.geraeusch {
                g.pruefe("Strömungsgeräusch").map_err(ort)?;
            }
            for (v, von, bis, was) in [
                (a.abstand, 0.1, 100., "Abstand in m"),
                (a.richtfaktor, 0.1, 100., "Richtfaktor"),
                (a.oeffnung, 0.000_1, 100., "Öffnungsfläche in m²"),
            ] {
                if v.is_some_and(|v| !(von..=bis).contains(&v)) {
                    let text = format!("{was} von {} bis {} eingeben.", glatt(von), glatt(bis));
                    return Err(ort(text));
                }
            }
            a.beleg.pruefe(eingabe).map_err(ort)?;
        }
        for (key, r) in &self.raeume {
            schluessel_ok(key)?;
            let ort = |e: String| format!("Schall {} · {e}", r.name);
            text_ok(&r.name, 160, "Raumname").map_err(ort)?;
            if r.absorption.is_none() && r.grenze.is_none() {
                return Err(ort("Eintrag ohne Angaben.".into()));
            }
            if let Some(a) = &r.absorption {
                oktaven_ok(&a.werte, 0.01, 100_000., "Absorptionsfläche in m²").map_err(ort)?;
                a.beleg.pruefe(eingabe).map_err(ort)?;
            }
            if let Some(g) = &r.grenze {
                if !(0.0..=150.).contains(&g.wert) {
                    return Err(ort("Grenzwert von 0 bis 150 dB(A) eingeben.".into()));
                }
                g.beleg.pruefe(eingabe).map_err(ort)?;
            }
        }
        for (nr, p) in &self.paare {
            let ort = |e: String| format!("Raumpaar {nr} · {e}");
            schluessel_ok(&p.von)?;
            schluessel_ok(&p.nach)?;
            if *nr == 0 || p.von == p.nach {
                return Err(ort("Zwei verschiedene Räume wählen.".into()));
            }
            for n in &p.namen {
                text_ok(n, 160, "Raumname").map_err(ort)?;
            }
            if let Some(m) = &p.mindest {
                oktaven_ok(&m.werte, 0., 150., "Pegeldifferenz").map_err(ort)?;
                m.beleg.pruefe(eingabe).map_err(ort)?;
            }
        }
        Ok(())
    }
}
