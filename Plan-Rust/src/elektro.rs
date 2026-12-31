//! ELT-04 · Elektrische Verbraucher und Verteilung.
//!
//! Ordnet die Leuchten und Verbraucher des Modells Stromkreisen, Phasen und
//! Verteilern zu und bildet daraus Leistungssummen. Leistung, Raum und Lage
//! stehen weiterhin in `technik` und `netze`. Hier liegen nur die Zuordnung,
//! die Belege zu den Werten und die belegten Gleichzeitigkeiten.
//!
//! Gerechnet wird über den gemeinsamen Rechenstand (RECH-01). Fehlt eine
//! Leistung, eine Phase oder eine Quelle, bleibt das Ergebnis ungeklärt.
//!
//!
//! ELT-05 leitet dazu die Verlegewege aus dem Leitungsnetz ab. Längen kommen
//! aus dem Modell, Leitungstyp, Querschnitt und Verlegeart sind Eingaben.
//!
//! ELT-06 prüft Belastbarkeit und Spannungsfall je Stromkreis. Kennwerte sind
//! Eingaben mit Quelle. ELT-07 ergänzt die Kurzschlussströme, ELT-08 das
//! Schutzkonzept. Alle Ergebnisse sind eine Vorbemessung.
//!
//! ELT-09 leitet daraus den Stromlaufplan mit Betriebsmittelkennzeichen und
//! Klemmenliste ab. Gespeichert werden nur Zuordnungen, nie der Plan selbst.
//!
//! Änderungen laufen ausschließlich über [`Vorgang`].
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

mod ansicht;
#[cfg(test)]
mod bemessungstests;
mod bestand;
mod eingaben;
mod fachauftrag;
mod felder;
mod kennwert;
mod klemmen;
mod kurzschluss;
#[cfg(test)]
mod kurzschlusstests;
mod laengen;
mod leitung;
mod leitungsansicht;
mod nachweis;
mod nachweisansicht;
mod netz;
mod netzansicht;
#[cfg(test)]
mod netztests;
mod organ;
mod rechnung;
mod schmal;
mod schutz;
#[cfg(test)]
mod schutztests;
mod spannungsfall;
mod stromlauf;
mod stromlaufansicht;
mod stromlaufblatt;
#[cfg(test)]
mod stromlauftests;
mod tabellen;
#[cfg(test)]
mod tests;
mod verzeichnis;
mod vorgang;
mod wege;
#[cfg(test)]
mod wegtests;

pub(crate) use ansicht::Editor;
pub(crate) use bestand::{Modellstand, Ziel};
pub(crate) use fachauftrag::{EINSPEISUNGSAUFTRAG, FACHAUFTRAG};
pub(crate) use kennwert::{Bemessung, Kennwert};
pub(crate) use klemmen::{Klemmen, Leiter};
pub(crate) use leitung::{Angabe, Leitung};
pub(crate) use netz::{
    Anschluss, Ende, Netz, Netzangabe, Netzform, Schaltung, Ueberspannungsschutz,
};
pub(crate) use organ::{Selektivitaet, Stelle};
pub(crate) use stromlauf::Planstand;
pub(crate) use stromlaufblatt::{stromlauf_dateien, stromlauf_hinweis};
pub(crate) use verzeichnis::verzeichnis;
pub(crate) use vorgang::Vorgang;
pub(crate) use wege::{Leitungsnetz, Netzpunkt, Strecke};

type R<T> = Result<T, String>;

/// Kennzeichnet Eingaben ohne Beleg. Der Text steht als Stand der Herkunft
/// im Rechenlauf und ist deshalb als eigene Quelle nicht zulässig.
const OHNE_QUELLE: &str = "ohne Quelle";

fn text_ok(t: &str, max: usize) -> bool {
    !t.trim().is_empty() && t.chars().count() <= max && !t.chars().any(char::is_control)
}

/// Anschluss eines Stromkreises oder Verbrauchers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Phase {
    L1,
    L2,
    L3,
    /// Dreiphasig, als symmetrische Last zu je einem Drittel angesetzt.
    Drehstrom,
}
impl Phase {
    pub const ALLE: [Self; 4] = [Self::L1, Self::L2, Self::L3, Self::Drehstrom];
    pub fn titel(self) -> &'static str {
        match self {
            Self::L1 => "L1",
            Self::L2 => "L2",
            Self::L3 => "L3",
            Self::Drehstrom => "Drehstrom",
        }
    }
}

/// Wert mit Quelle und Stand, etwa Datenblatt und Ausgabe.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Beleg {
    pub wert: f64,
    pub quelle: String,
    pub stand: String,
}
impl Beleg {
    fn pruefe(&self, max: f64, was: &str) -> R<()> {
        if !(0.0..=max).contains(&self.wert) {
            return Err(format!("{was} · Wert außerhalb von 0 bis {max}."));
        }
        quelle_pruefen(&self.quelle, &self.stand, was)
    }
    fn text(&self) -> String {
        format!("{} · {}", self.quelle.trim(), self.stand.trim())
    }
}
fn quelle_pruefen(quelle: &str, stand: &str, was: &str) -> R<()> {
    if !text_ok(quelle, 120) || !text_ok(stand, 40) {
        return Err(format!("{was} · Quelle und Stand angeben."));
    }
    if quelle
        .trim()
        .to_lowercase()
        .starts_with(&OHNE_QUELLE.to_lowercase())
    {
        return Err(format!("{was} · Eine nachvollziehbare Quelle angeben."));
    }
    Ok(())
}
fn anteil_ok(b: &Option<Beleg>, was: &str) -> R<()> {
    b.as_ref().map_or(Ok(()), |b| b.pruefe(1., was))
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Verteiler {
    pub name: String,
    /// Zentrale im Leitungsnetz. Gibt Ort und Sprungziel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub netzpunkt: Option<u32>,
    /// Vorgelagerter Verteiler.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub einspeisung: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gleichzeitigkeit: Option<Beleg>,
    /// ELT-06: Vorgaben für alle nachgeordneten Stromkreise.
    #[serde(default, skip_serializing_if = "Bemessung::is_empty")]
    pub bemessung: Bemessung,
    /// ELT-09: Fehlerstrom-Schutzgeräte für mehrere Stromkreise, nach Nummer.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fehlerstromschutz: BTreeMap<u16, Angabe>,
    /// ELT-09: Netzform, Zähler, Überspannungsschutz und Zuleitung.
    #[serde(default, skip_serializing_if = "Netz::is_empty")]
    pub netz: Netz,
}
impl Verteiler {
    fn neu(name: String, netzpunkt: Option<u32>) -> Self {
        Self {
            name,
            netzpunkt,
            einspeisung: None,
            gleichzeitigkeit: None,
            bemessung: Bemessung::default(),
            fehlerstromschutz: BTreeMap::new(),
            netz: Netz::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Stromkreis {
    pub name: String,
    pub verteiler: u32,
    /// `None`, solange die Phase nicht festgelegt ist.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase: Option<Phase>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gleichzeitigkeit: Option<Beleg>,
    /// ELT-05: Leitungstyp, Querschnitt und Verlegeart.
    #[serde(default, skip_serializing_if = "Leitung::is_empty")]
    pub leitung: Leitung,
    /// ELT-06: Kennwerte und Belastbarkeit je Querschnitt.
    #[serde(default, skip_serializing_if = "Bemessung::is_empty")]
    pub bemessung: Bemessung,
    /// ELT-09: Fehlerstrom-Schutzgerät dieses Verteilers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fehlerstromgeraet: Option<u16>,
    #[serde(default, skip_serializing_if = "Klemmen::is_empty")]
    pub klemmen: Klemmen,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Zuordnung {
    pub kreis: u16,
    /// Nur in Drehstromkreisen. Sonst gilt die Phase des Stromkreises.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase: Option<Phase>,
    /// Beleg zur Leistung im Modell. Weicht das Modell später ab, gilt er nicht mehr.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leistung: Option<Beleg>,
    /// Beleg zum Faktor des Verbrauchers im Leitungsnetz.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub faktor: Option<Beleg>,
}

/// Zuordnung und Belege im Projekt. Ergebnisse werden nie gespeichert.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Elektro {
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub verteiler: BTreeMap<u32, Verteiler>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub kreise: BTreeMap<u16, Stromkreis>,
    /// Schlüssel ist die dauerhafte Objektkennung aus [`Modellstand`].
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub verbraucher: BTreeMap<String, Zuordnung>,
    /// ELT-09: Prüfsummen des zuletzt festgehaltenen Stromlaufplans.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub planstand: Option<Planstand>,
}

impl Elektro {
    pub fn is_empty(&self) -> bool {
        self.verteiler.is_empty()
            && self.kreise.is_empty()
            && self.verbraucher.is_empty()
            && self.planstand.is_none()
    }

    /// Wirksame Phase. `None` heißt offen.
    pub fn phase(&self, z: &Zuordnung) -> Option<Phase> {
        match self.kreise.get(&z.kreis)?.phase? {
            Phase::Drehstrom => z.phase,
            p => Some(p),
        }
    }

    /// Bezüge und Wertebereiche. Kein Abgleich mit dem Modell.
    pub fn pruefe(&self) -> R<()> {
        if self.verteiler.len() > 500 || self.kreise.len() > 999 || self.verbraucher.len() > 50_000
        {
            return Err("Elektroverteilung · Zu viele Einträge.".into());
        }
        for (&id, v) in &self.verteiler {
            if id == 0 || !text_ok(&v.name, 64) {
                return Err(format!("Verteiler {id} · Bezeichnung prüfen."));
            }
            anteil_ok(&v.gleichzeitigkeit, &v.name)?;
            v.bemessung.pruefe(&v.name, true)?;
            klemmen::geraete_pruefen(v)?;
            v.netz.pruefe(&v.name, v.einspeisung.is_none())?;
            let mut weg = BTreeSet::from([id]);
            let mut at = v.einspeisung;
            while let Some(vor) = at {
                if !weg.insert(vor) {
                    return Err(format!("{} · Die Einspeisung bildet einen Ring.", v.name));
                }
                at = self
                    .verteiler
                    .get(&vor)
                    .ok_or_else(|| format!("{} · Vorgelagerter Verteiler {vor} fehlt.", v.name))?
                    .einspeisung;
            }
        }
        for (&nr, k) in &self.kreise {
            if !(1..=999).contains(&nr) || !text_ok(&k.name, 64) {
                return Err(format!("Stromkreis {nr} · Nummer und Bezeichnung prüfen."));
            }
            let Some(v) = self.verteiler.get(&k.verteiler) else {
                return Err(format!("Stromkreis {nr} · Verteiler fehlt."));
            };
            if let Some(g) = k
                .fehlerstromgeraet
                .filter(|g| !v.fehlerstromschutz.contains_key(g))
            {
                return Err(format!(
                    "Stromkreis {nr} · Fehlerstrom-Schutzgerät FB{g} fehlt im Verteiler."
                ));
            }
            k.klemmen.pruefe(&format!("Stromkreis {nr}"))?;
            if k.klemmen.nummern.contains_key(&Leiter::Pen) {
                return Err(format!(
                    "Stromkreis {nr} · Einen PEN gibt es nur in Zuleitungen. N und PE getrennt klemmen."
                ));
            }
            anteil_ok(&k.gleichzeitigkeit, &format!("Stromkreis {nr}"))?;
            k.leitung.pruefe(&format!("Stromkreis {nr}"))?;
            k.bemessung.pruefe(&format!("Stromkreis {nr}"), false)?;
        }
        if let Some(s) = &self.planstand {
            s.pruefe()?;
        }
        for (key, z) in &self.verbraucher {
            if !text_ok(key, 128) {
                return Err("Verbraucher ohne gültige Objektkennung.".into());
            }
            let k = self
                .kreise
                .get(&z.kreis)
                .ok_or_else(|| format!("{key} · Stromkreis {} fehlt.", z.kreis))?;
            if z.phase.is_some() && k.phase != Some(Phase::Drehstrom) {
                return Err(format!(
                    "{key} · Eine eigene Phase gibt es nur im Drehstromkreis."
                ));
            }
            if let Some(b) = &z.leistung {
                b.pruefe(1e9, "Leistung")?;
            }
            anteil_ok(&z.faktor, "Faktor")?;
        }
        Ok(())
    }
}

/// Bezeichnung wie in der Technikplanung.
fn kreisname(nr: u16) -> String {
    format!("E-{nr:02}")
}
/// Zahl mit allen eingegebenen Stellen.
fn unveraendert(v: f64) -> String {
    v.to_string().replace('.', ",")
}
fn mit_einheit(wert: f64, einheit: &str) -> String {
    match einheit {
        "1" => unveraendert(wert),
        _ => format!("{} {einheit}", unveraendert(wert)),
    }
}
fn komma(v: f64, stellen: usize) -> String {
    format!("{v:.stellen$}").replace('.', ",")
}
