//! HEI-01 · Raumweise Heizlast als Entwurfsrechnung.
//!
//! Bilanziert für jeden Raum die Wärmeströme durch die Hülle und durch den
//! Luftwechsel im stationären Zustand. Flächen und Aufbauten kommen aus der
//! Analyse ([`crate::analyse::raumhuelle`]), Luftmengen wahlweise aus LUE-03.
//! Temperaturen, Luftwechsel, fehlende U-Werte und die Stoffwerte der Luft
//! sind Eingaben mit Quelle. Das Modul kennt keine Norm- oder Richtwerte.
//! Fehlt eine Angabe, bleibt der Raum ungeklärt und nennt den Grund.
//! Gerechnet wird im gemeinsamen Rechenstand (RECH-01), siehe `rechnen`.
//! HEI-02 vergleicht die Heizflächen eines Raums mit seiner Heizlast, siehe
//! `heizflaeche`.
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
mod heizflaeche; // HEI-02
mod probe; // HEI-02, Prüfbild
mod protokoll;
mod rechnen;
#[cfg(test)]
mod tests;

pub(crate) use bilanz::Bilanz; // LIVE-03
pub(crate) use fenster::Fenster;
pub(crate) use bilanz::Deckung; // HEI-03
pub(crate) use heizflaeche::{uebertemperatur, Flaechenart, AUS_VERLEGUNG, BASIS}; // HEI-03
pub(crate) use heizflaeche::{Heizflaeche, Heizkreis}; // HEI-02

type R<T> = Result<T, String>;

/// Steht unter jeder Darstellung der Heizlast.
const HINWEIS: &str = "Vorbemessung aus belegten Eingaben, stationär und ohne Wärmebrücken, Aufheizen und innere Gewinne. Wände zählen im Achsmaß mit lichter Höhe, Decken und Böden mit lichter Raumfläche. Heizflächen rechnen mit den Angaben des Herstellers. Kein Nachweis nach einer Norm, keine fachliche Freigabe.";

/// Physikalische Größe einer Eingabe mit Einheit und Eingabefenster. Das
/// Fenster fängt nur Tippfehler ab und ist keine fachliche Vorgabe.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Groesse {
    Aussentemperatur,
    Erdreichtemperatur,
    /// ρ·c der Luft, bezogen auf das Volumen.
    Luftwaerme,
    /// Übergangswiderstand je Seite einer Innenwand aus Schichten.
    Uebergang,
    Raumtemperatur,
    Zulufttemperatur,
    Luftwechsel,
    UWert,
    Randtemperatur,
    // HEI-02: Heizkreis, Datenblatt des Heizkörpers, Fußbodenheizung
    Vorlauftemperatur,
    Ruecklauftemperatur,
    Normleistung,
    Exponent,
    Pruefvorlauf,
    Pruefruecklauf,
    Pruefraum,
    /// Belegte Bodenfläche.
    Heizflaeche,
    /// K_H des Herstellers für Verlegeabstand und Bodenbelag.
    Waermekennwert,
    /// Höchste Wärmestromdichte laut Hersteller.
    Grenzwaermestrom,
    /// Zulässige mittlere Bodentemperatur im Projekt.
    Bodentemperatur,
}
impl Groesse {
    /// Werte, die für das ganze Projekt gelten.
    pub const PROJEKT: [Self; 4] = [
        Self::Aussentemperatur,
        Self::Erdreichtemperatur,
        Self::Luftwaerme,
        Self::Uebergang,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Aussentemperatur => "Außentemperatur",
            Self::Erdreichtemperatur => "Temperatur unter dem Boden",
            Self::Luftwaerme => "Wärmekapazität der Luft je m³",
            Self::Uebergang => "Übergangswiderstand innen je Seite",
            Self::Raumtemperatur => "Raumtemperatur",
            Self::Zulufttemperatur => "Zulufttemperatur",
            Self::Luftwechsel => "Luftwechsel mit Außenluft",
            Self::UWert => "U-Wert",
            Self::Randtemperatur => "Temperatur der Gegenseite",
            Self::Vorlauftemperatur => "Vorlauftemperatur",
            Self::Ruecklauftemperatur => "Rücklauftemperatur",
            Self::Normleistung => "Normleistung",
            Self::Exponent => "Heizkörperexponent",
            Self::Pruefvorlauf => "Vorlauf bei der Prüfung",
            Self::Pruefruecklauf => "Rücklauf bei der Prüfung",
            Self::Pruefraum => "Raumluft bei der Prüfung",
            Self::Heizflaeche => "Belegte Fläche",
            Self::Waermekennwert => "Kennwert K_H",
            Self::Grenzwaermestrom => "Grenzwärmestromdichte",
            Self::Bodentemperatur => "Zulässige mittlere Bodentemperatur",
        }
    }
    pub fn einheit(self) -> &'static str {
        match self {
            Self::Aussentemperatur
            | Self::Erdreichtemperatur
            | Self::Raumtemperatur
            | Self::Zulufttemperatur
            | Self::Randtemperatur
            | Self::Vorlauftemperatur
            | Self::Ruecklauftemperatur
            | Self::Pruefvorlauf
            | Self::Pruefruecklauf
            | Self::Pruefraum
            | Self::Bodentemperatur => "°C",
            Self::Normleistung => "W",
            Self::Exponent => "1",
            Self::Heizflaeche => "m²",
            Self::Grenzwaermestrom => "W/m²",
            Self::Luftwaerme => "Wh/(m³·K)",
            Self::Uebergang => "m²K/W",
            Self::Luftwechsel => "1/h",
            Self::UWert | Self::Waermekennwert => "W/(m²K)",
        }
    }
    fn bereich(self) -> (f64, f64) {
        match self {
            Self::Aussentemperatur
            | Self::Erdreichtemperatur
            | Self::Raumtemperatur
            | Self::Zulufttemperatur
            | Self::Randtemperatur => (-70., 100.),
            Self::Luftwaerme => (0.01, 10.),
            Self::Uebergang => (0., 2.),
            Self::Luftwechsel => (0., 100.),
            Self::UWert => (0.01, 20.),
            Self::Vorlauftemperatur
            | Self::Ruecklauftemperatur
            | Self::Pruefvorlauf
            | Self::Pruefruecklauf => (0., 120.),
            Self::Pruefraum => (0., 40.),
            Self::Normleistung => (1., 100_000.),
            Self::Exponent => (0.5, 2.),
            Self::Heizflaeche => (0.01, 10_000.),
            Self::Waermekennwert => (0.01, 50.),
            Self::Grenzwaermestrom => (1., 1000.),
            Self::Bodentemperatur => (0., 60.),
        }
    }
    pub fn pruefe(self, wert: f64) -> R<()> {
        let (von, bis) = self.bereich();
        if (von..=bis).contains(&wert) {
            Ok(())
        } else {
            Err(format!(
                "{} von {} bis {} {} eingeben.",
                self.name(),
                knapp(von),
                knapp(bis),
                self.einheit()
            ))
        }
    }
}

/// Beleg eines Werts, etwa ein Datenblatt mit Datum oder Index.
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
    pub fn pruefe(&self) -> R<()> {
        text_ok(&self.titel, 96, "Quelle")?;
        text_ok(&self.stand, 48, "Stand der Quelle")
    }
}

/// Belegter Wert. Die Einheit legt die [`Groesse`] am Verwendungsort fest.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Kennwert {
    pub wert: f64,
    pub quelle: Quelle,
    /// Eingaberevision, mit der dieser Wert entstanden ist.
    pub eingabe: u32,
}
impl Kennwert {
    fn pruefe(&self, g: Groesse, eingabe: u32) -> R<()> {
        g.pruefe(self.wert)?;
        if self.eingabe == 0 || self.eingabe > eingabe {
            return Err(format!("{} · Eingaberevision ist ungültig.", g.name()));
        }
        self.quelle
            .pruefe()
            .map_err(|e| format!("{} · {e}", g.name()))
    }
    /// Quelle, Stand und Eingaberevision für die Herkunft im Rechenstand.
    pub fn stand(&self) -> String {
        format!("{} · Eingabe {}", self.quelle.text(), self.eingabe)
    }
}

/// Womit der Luftwechsel eines Raums gerechnet wird.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "art", deny_unknown_fields)]
pub(crate) enum Luft {
    /// Außenluft als Vielfaches des Raumvolumens je Stunde.
    Luftwechsel { wert: Kennwert },
    /// Zuluft und Überströmung aus LUE-03. Undichtheiten kommen nur dazu,
    /// wenn `aussenluft` belegt ist.
    Luftmengen {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        zulufttemperatur: Option<Kennwert>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        aussenluft: Option<Kennwert>,
    },
}

/// Eingaben eines Raums. `None` heißt offen, nicht null.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Raumwerte {
    /// Bezeichnung bei der letzten Eingabe. Sie hilft bei der Zuordnung, wenn
    /// der Raum im Modell nicht mehr vorkommt.
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temperatur: Option<Kennwert>,
    /// Ein unbeheizter Raum hat keine Heizlast. Seine Temperatur gilt als
    /// Gegenseite für die Nachbarn.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unbeheizt: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub luft: Option<Luft>,
    /// Heizkörper und Fußbodenheizung (HEI-02).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub heizflaechen: BTreeMap<u32, Heizflaeche>,
}
impl Raumwerte {
    fn leer(&self) -> bool {
        self.temperatur.is_none()
            && self.luft.is_none()
            && !self.unbeheizt
            && self.heizflaechen.is_empty()
    }
}

/// Eingaben zu einem Bauteil. Schlüssel wie in der Bauteilbibliothek.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Bauteilwerte {
    pub name: String,
    /// Gilt nur, wenn das Modell keinen passenden Aufbau kennt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub u: Option<Kennwert>,
    /// Eigene Temperatur der Gegenseite, etwa für eine Kellerwand oder ein
    /// Nachbargebäude. Nur für Flächen ohne Nachbarraum im Modell.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rand: Option<Kennwert>,
}

/// Eingaben zur Heizlast des Projekts.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Heizung {
    /// Fortlaufende Eingaberevision. Jeder übernommene Schritt erhöht sie.
    pub eingabe: u32,
    /// Projektwerte, siehe [`Groesse::PROJEKT`].
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub projekt: BTreeMap<Groesse, Kennwert>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub raeume: BTreeMap<String, Raumwerte>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub bauteile: BTreeMap<String, Bauteilwerte>,
    /// Heizkreise mit Vor- und Rücklauf (HEI-02).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub kreise: BTreeMap<u32, Heizkreis>,
}
impl Heizung {
    // BIM-38: Ein Wintergarten trägt dieselbe Angabe wie sein Raum.
    pub fn unbeheizt(&self, raum: &str) -> bool {
        self.raeume.get(raum).is_some_and(|r| r.unbeheizt)
    }
    pub fn unbeheizt_setzen(&mut self, raum: &str, name: &str, kalt: bool) {
        if self.unbeheizt(raum) == kalt {
            return;
        }
        self.eingabe = self.eingabe.saturating_add(1);
        let r = self.raeume.entry(raum.into()).or_default();
        if r.name.trim().is_empty() {
            r.name = name.into();
        }
        r.unbeheizt = kalt;
        if r.leer() {
            self.raeume.remove(raum);
        }
    }
    /// ENE-01, KUE-01: Sollwert einer thermischen Zone für ihre Räume. Er steht
    /// nur hier und nicht noch einmal an der Zone.
    pub fn temperatur_setzen<'a>(
        &mut self,
        raeume: impl Iterator<Item = (&'a String, &'a String)>,
        wert: f64,
        quelle: &Quelle,
    ) -> R<()> {
        Groesse::Raumtemperatur.pruefe(wert)?;
        quelle.pruefe()?;
        self.eingabe = self.eingabe.checked_add(1).ok_or("Keine freie Eingaberevision mehr.")?;
        for (key, name) in raeume {
            let r = self.raeume.entry(key.clone()).or_default();
            if r.name.trim().is_empty() {
                r.name.clone_from(name);
            }
            r.temperatur = Some(Kennwert { wert, quelle: quelle.clone(), eingabe: self.eingabe });
        }
        Ok(())
    }
    /// Der Raum ist derselbe, hat aber einen neuen Schlüssel.
    pub fn umschluesseln(&mut self, alt: &str, neu: &str) {
        if self.raeume.contains_key(neu) {
            return;
        }
        if let Some(r) = self.raeume.remove(alt) {
            self.eingabe = self.eingabe.saturating_add(1);
            self.raeume.insert(neu.into(), r);
        }
    }
    pub fn raum_vergessen(&mut self, raum: &str) {
        if self.raeume.remove(raum).is_some() {
            self.eingabe = self.eingabe.saturating_add(1);
        }
    }
    pub fn is_empty(&self) -> bool {
        self.eingabe == 0 && self.leer()
    }
    /// Keine Eingaben. Die Eingaberevision kann trotzdem weiterzählen.
    pub fn leer(&self) -> bool {
        self.projekt.is_empty()
            && self.raeume.is_empty()
            && self.bauteile.is_empty()
            && self.kreise.is_empty()
    }
    /// Unabhängig vom Grundriss. Ob Räume und Bauteile noch passen, meldet die
    /// Bilanz. Eine Wandänderung löscht keine Eingaben.
    pub fn pruefe(&self) -> R<()> {
        if self.raeume.len() > 20_000 || self.bauteile.len() > 50_000 {
            return Err("Heizlast · Zu viele Räume oder Bauteile.".into());
        }
        for (g, k) in &self.projekt {
            if !Groesse::PROJEKT.contains(g) {
                return Err(format!("Heizlast · {} gilt nicht projektweit.", g.name()));
            }
            k.pruefe(*g, self.eingabe)
                .map_err(|e| format!("Heizlast · {e}"))?;
        }
        if self.kreise.len() > 1000 {
            return Err("Heizlast · Zu viele Heizkreise.".into());
        }
        for (nr, k) in &self.kreise {
            let ort = |e: String| format!("Heizkreis {nr} · {e}");
            if *nr == 0 {
                return Err(ort("Die Nummer ist ungültig.".into()));
            }
            k.pruefe(self.eingabe).map_err(ort)?;
        }
        for (key, r) in &self.raeume {
            schluessel_ok(key)?;
            let name = |e: String| format!("Heizlast · {} · {e}", r.name);
            text_ok(&r.name, 200, "Raumname").map_err(name)?;
            if r.leer() {
                return Err(name("Eintrag ohne Angaben.".into()));
            }
            if r.heizflaechen.len() > 200 || r.heizflaechen.contains_key(&0) {
                return Err(name("Heizflächen sind ungültig nummeriert.".into()));
            }
            for f in r.heizflaechen.values() {
                f.pruefe(self.eingabe, &self.kreise).map_err(name)?;
            }
            let mut werte = vec![(Groesse::Raumtemperatur, r.temperatur.as_ref())];
            match &r.luft {
                None => {}
                Some(Luft::Luftwechsel { wert }) => {
                    werte.push((Groesse::Luftwechsel, Some(wert)));
                }
                Some(Luft::Luftmengen {
                    zulufttemperatur,
                    aussenluft,
                }) => {
                    werte.push((Groesse::Zulufttemperatur, zulufttemperatur.as_ref()));
                    werte.push((Groesse::Luftwechsel, aussenluft.as_ref()));
                }
            }
            for (g, k) in werte {
                if let Some(k) = k {
                    k.pruefe(g, self.eingabe).map_err(name)?;
                }
            }
        }
        for (key, b) in &self.bauteile {
            schluessel_ok(key)?;
            let name = |e: String| format!("Heizlast · {} · {e}", b.name);
            text_ok(&b.name, 200, "Bauteil").map_err(name)?;
            if b.u.is_none() && b.rand.is_none() {
                return Err(name("Eintrag ohne Angaben.".into()));
            }
            for (g, k) in [(Groesse::UWert, &b.u), (Groesse::Randtemperatur, &b.rand)] {
                if let Some(k) = k {
                    k.pruefe(g, self.eingabe).map_err(name)?;
                }
            }
        }
        Ok(())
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
/// Deckenschlüssel nennen beide Räume und werden doppelt so lang wie ein
/// Raumschlüssel.
fn schluessel_ok(k: &str) -> R<()> {
    if k.is_empty() || k.len() > 70_000 || k.chars().any(char::is_control) {
        return Err("Raum- oder Bauteilbezug der Heizlast ist ungültig.".into());
    }
    Ok(())
}

/// Zahl mit Dezimalkomma und fester Stellenzahl.
fn zahl(v: f64, stellen: usize) -> String {
    let k = 10_f64.powi(stellen as i32);
    // Die Addition macht aus −0 eine 0.
    let v = (v * k).round() / k + 0.0;
    format!("{v:.stellen$}").replace('.', ",").replace('-', "−")
}
/// Zahl ungerundet und ohne überflüssige Nullen.
fn knapp(v: f64) -> String {
    (v + 0.0).to_string().replace('.', ",").replace('-', "−")
}
/// Wärmestrom in Watt. Ein Verlust ist positiv.
fn watt(v: f64) -> String {
    zahl(v, 1)
}

/// AUF-15 · Die Messung belegt eine Front. Leistung und Systemtemperaturen
/// bleiben bis zur Eingabe aus dem Datenblatt offen.
pub(crate) fn scan_heizkoerper(
    b: &mut crate::detail::Book,
    d: &crate::kern::Doc,
    kante: [crate::kern::Pt; 2],
    unten: f64,
    hoehe: f64,
    beleg: String,
    name: String,
) -> R<(String, u32, String)> {
    let m = crate::analyse::raumhuelle::Raumhuelle::lesen(d, b);
    let mitte = (kante[0]+kante[1])*0.5;
    let mut passend = m.zonen.iter().filter(|z| {
        z.ix == b.index() && crate::platte::decke::werkzeug::innen(&z.kontur, mitte)
    });
    let z = passend.next().ok_or("Die Front liegt in keinem Raum. Geschoss und Lage prüfen.")?;
    if passend.next().is_some() || b.heizung.unbeheizt(&z.key) {
        return Err("Raumzuordnung oder Nutzung als beheizter Raum klären.".into());
    }
    let auftrag = auftrag::Auftrag::Heizflaeche {
        raum: z.key.clone(),
        nr: None,
        heizflaeche: heizflaeche::Flaechenangabe {
            lage: Some(heizflaeche::Lage::Setzen(heizflaeche::Front {
                kante, unten, hoehe,
                quelle: Quelle { titel: "Bestätigte Front aus dem Aufmaß".into(), stand: beleg },
            })),
            art: Flaechenart::Heizkoerper,
            name,
            kreis: None,
            werte: BTreeMap::new(),
            quelle: None,
        },
    };
    let (neu, texte) = auftrag::anwenden(&[auftrag], &m, &b.heizung)?;
    let nr = *neu.raeume[&z.key].heizflaechen.keys().next_back().ok_or("Heizfläche fehlt.")?;
    if nr >= AUS_VERLEGUNG {
        return Err("Heizflächennummer überschneidet sich mit der Verlegung.".into());
    }
    b.heizung = neu;
    Ok((z.key.clone(), nr, format!("{} · Heizkreis und Leistungsdaten offen", texte.join(" · "))))
}
