//! SAN-01 · Trinkwassernetz mit Quellen, Einheiten, Eingaberevision und
//! Zwischenwerten.
//!
//! Punkte, Strecken, Längen und Höhen kommen aus dem Leitungsnetz des Modells.
//! Druck, Dichte, Rohrkennlinien, Widerstände und Mindestfließdrücke sind
//! Eingaben mit Quelle. Gerechnet wird ein verzweigtes Netz mit fest
//! vorgegebenen Durchflüssen. Ringe werden erkannt und nicht gerechnet.
//!
//! Das Modul bemisst nichts und sagt nichts zur Hygiene aus.
// `Vorschau` und die JSON-Eingänge des Agenten rufen bisher nur Tests auf.
#![cfg_attr(not(test), allow(dead_code))]
use crate::{detail::Book, kern::Doc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

mod ansicht;
mod auswertung;
mod bericht;
mod editor;
mod ergebnis;
mod felder;
mod fenster;
pub(crate) mod inhalt;
mod fachauftrag; // KI-10
mod netz;
mod objekte;
mod schritte;
#[cfg(test)]
pub(crate) mod tests;
mod vorgang;
pub(crate) mod block; // SAN-02
pub(crate) mod maske; // SAN-02
pub(crate) mod nachweis; // SAN-02
mod kreis; // SAN-03
mod kreisansicht; // SAN-03
mod warmansicht; // SAN-02
pub(crate) mod warmwasser; // SAN-02
pub(crate) use auswertung::Auswertung;
pub(crate) use bericht::dateien;
pub(crate) use fenster::Fenster;
pub(crate) use fachauftrag::FACHAUFTRAG;
pub(crate) use bericht::zahl; // SAN-04
pub(crate) use netz::{Befundart, Netz, Ordnung, Punkt, Punktart, Strecke};
// Schnittstelle für den Agenten.
#[allow(unused_imports)]
pub(crate) use vorgang::{Vorgang, Vorschau};

type R<T> = Result<T, String>;

fn text_ok(t: &str, max: usize) -> bool {
    !t.trim().is_empty() && t.chars().count() <= max && !t.chars().any(char::is_control)
}
fn bereich(v: f64, min: f64, max: f64, was: &str) -> R<()> {
    if (min..=max).contains(&v) {
        Ok(())
    } else {
        Err(format!("{was} liegt außerhalb von {min} bis {max}."))
    }
}

/// Beleg eines Kennwerts, etwa Datenblatt, Messprotokoll oder Projektvorgabe.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Quelle {
    pub titel: String,
    /// Ausgabe, Version oder Datum der Quelle.
    pub stand: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub fundstelle: String,
}
impl Quelle {
    fn pruefe(&self, was: &str) -> R<()> {
        if !text_ok(&self.titel, 80) || !text_ok(&self.stand, 40) {
            return Err(format!("{was} · Quelle und deren Stand angeben."));
        }
        if !self.fundstelle.is_empty() && !text_ok(&self.fundstelle, 60) {
            return Err(format!("{was} · Fundstelle prüfen."));
        }
        Ok(())
    }
    pub fn kurz(&self) -> String {
        let mut t = format!("{} · {}", self.titel.trim(), self.stand.trim());
        if !self.fundstelle.is_empty() {
            t.push_str(" · ");
            t.push_str(self.fundstelle.trim());
        }
        t
    }
}

/// Einzelwert mit Quelle. Die Einheit legt das Feld fest.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Angabe {
    pub wert: f64,
    pub quelle: Quelle,
}
impl Angabe {
    fn pruefe(&self, min: f64, max: f64, was: &str) -> R<()> {
        bereich(self.wert, min, max, was)?;
        self.quelle.pruefe(was)
    }
}

/// Punkt einer Rohrkennlinie: Durchfluss in l/h, Reibungsdruckverlust in Pa/m.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Stuetzpunkt {
    pub menge: f64,
    pub gefaelle: f64,
}

/// Rohr mit belegter Kennlinie. Zwischen den Stützpunkten wird linear
/// interpoliert, außerhalb nie gerechnet.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Rohr {
    pub bezeichnung: String,
    /// Innendurchmesser in mm.
    pub innen: f64,
    pub kennlinie: Vec<Stuetzpunkt>,
    pub quelle: Quelle,
}
impl Rohr {
    fn pruefe(&self, kennung: &str) -> R<()> {
        let was = format!("Rohr {kennung}");
        if !text_ok(kennung, 48) || !text_ok(&self.bezeichnung, 80) {
            return Err(format!("{was} · Kennung und Bezeichnung angeben."));
        }
        bereich(
            self.innen,
            1.,
            1000.,
            &format!("{was} · Innendurchmesser in mm"),
        )?;
        if !(1..=64).contains(&self.kennlinie.len()) {
            return Err(format!("{was} · Kennlinie mit 1 bis 64 Punkten angeben."));
        }
        for p in &self.kennlinie {
            bereich(p.menge, 0., 1e6, &format!("{was} · Durchfluss in l/h"))?;
            bereich(
                p.gefaelle,
                0.,
                1e6,
                &format!("{was} · Druckverlust in Pa/m"),
            )?;
            if p.menge == 0. && p.gefaelle != 0. {
                return Err(format!("{was} · Ohne Durchfluss kein Druckverlust."));
            }
        }
        if self
            .kennlinie
            .windows(2)
            .any(|p| p[1].menge <= p[0].menge || p[1].gefaelle < p[0].gefaelle)
        {
            return Err(format!(
                "{was} · Kennlinie muss mit dem Durchfluss steigen."
            ));
        }
        self.quelle.pruefe(&was)
    }
}

/// Bogen, Abzweig oder Armatur mit Widerstandsbeiwert ζ.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Einzelwiderstand {
    pub bezeichnung: String,
    pub zeta: f64,
    pub anzahl: u32,
    pub quelle: Quelle,
}

/// Zähler, Filter oder ähnliches Gerät. Der Druckverlust `druck` in Pa ist für
/// den Durchfluss `menge` in l/h belegt und wird bis dahin voll angesetzt.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Geraet {
    pub bezeichnung: String,
    pub menge: f64,
    pub druck: f64,
    pub quelle: Quelle,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Streckenangabe {
    /// Kennung des Rohrs in [`Kennwerte::rohre`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rohr: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub widerstaende: Vec<Einzelwiderstand>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub geraete: Vec<Geraet>,
}
impl Streckenangabe {
    fn pruefe(&self, id: u32, rohre: &BTreeMap<String, Rohr>) -> R<()> {
        let was = format!("Strecke {id}");
        if let Some(r) = &self.rohr {
            if !rohre.contains_key(r) {
                return Err(format!("{was} · Rohr {r} ist nicht angelegt."));
            }
        }
        if self.widerstaende.len() > 64 || self.geraete.len() > 16 {
            return Err(format!("{was} · Zu viele Einzelangaben."));
        }
        for z in &self.widerstaende {
            if !text_ok(&z.bezeichnung, 80) || !(1..=999).contains(&z.anzahl) {
                return Err(format!("{was} · Einzelwiderstand und Anzahl prüfen."));
            }
            bereich(z.zeta, 0., 1000., &format!("{was} · Widerstandsbeiwert"))?;
            z.quelle.pruefe(&format!("{was} · {}", z.bezeichnung))?;
        }
        for g in &self.geraete {
            if !text_ok(&g.bezeichnung, 80) || g.menge <= 0. {
                return Err(format!("{was} · Gerät mit Bezugsdurchfluss angeben."));
            }
            bereich(
                g.menge,
                0.,
                1e6,
                &format!("{was} · Bezugsdurchfluss in l/h"),
            )?;
            bereich(g.druck, 0., 1e7, &format!("{was} · Druckverlust in Pa"))?;
            g.quelle.pruefe(&format!("{was} · {}", g.bezeichnung))?;
        }
        Ok(())
    }
}

/// Quelle für Durchfluss und Gleichzeitigkeit einer Entnahmestelle. Die Werte
/// führt das Leitungsnetz. Der Beleg hält fest, wofür die Quelle gilt, und
/// passt nach einer Änderung im Netz erkennbar nicht mehr.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Durchflussbeleg {
    pub menge: f64,
    pub gleichzeitigkeit: f64,
    pub quelle: Quelle,
}
impl Durchflussbeleg {
    pub(crate) fn passt(&self, p: &Punkt) -> bool {
        p.menge == Some(self.menge) && p.gleichzeitigkeit == self.gleichzeitigkeit
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Entnahmeangabe {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub durchfluss: Option<Durchflussbeleg>,
    /// Mindestfließdruck in Pa.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mindestdruck: Option<Angabe>,
    /// Zugeordnetes Sanitärobjekt der Möblierung.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub objekt: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Strangangabe {
    /// Fließdruck an der Übergabe in Pa, bezogen auf deren Höhe.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub druck: Option<Angabe>,
    /// Dichte des Wassers in kg/m³.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dichte: Option<Angabe>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub strecken: BTreeMap<u32, Streckenangabe>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub entnahmen: BTreeMap<u32, Entnahmeangabe>,
}

/// Alle Eingaben zum Trinkwasser im Projekt. `revision` steigt mit jedem
/// übernommenen Vorgang und steht in jedem Rechenlauf.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Kennwerte {
    pub revision: u32,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub rohre: BTreeMap<String, Rohr>,
    /// Schlüssel ist die Strangnummer des Leitungsnetzes.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub straenge: BTreeMap<u16, Strangangabe>,
    /// SAN-02: Stränge mit Warmwasser. Ihre Übergabe ist der Erwärmer.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub warm: BTreeMap<u16, warmwasser::Warm>,
}
impl Kennwerte {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
    pub fn pruefe(&self) -> R<()> {
        if self.rohre.len() > 1000 || self.straenge.len() > 999 || self.warm.len() > 999 {
            return Err("Trinkwasser · Zu viele Angaben.".into());
        }
        for (k, r) in &self.rohre {
            r.pruefe(k)?;
        }
        for (nr, w) in &self.warm {
            w.pruefe(*nr, &self.rohre)?;
        }
        for (nr, s) in &self.straenge {
            let was = format!("Trinkwasser {nr:02}");
            if s.strecken.len() > 100_000 || s.entnahmen.len() > 50_000 {
                return Err(format!("{was} · Zu viele Angaben."));
            }
            if let Some(a) = &s.druck {
                a.pruefe(1., 1e7, &format!("{was} · Versorgungsdruck in Pa"))?;
            }
            if let Some(a) = &s.dichte {
                a.pruefe(900., 1100., &format!("{was} · Dichte in kg/m³"))?;
            }
            for (id, a) in &s.strecken {
                a.pruefe(*id, &self.rohre)?;
            }
            for (id, a) in &s.entnahmen {
                let was = format!("Entnahmestelle {id}");
                if let Some(b) = &a.durchfluss {
                    bereich(b.menge, 0., 1e9, &format!("{was} · Durchfluss in l/h"))?;
                    bereich(
                        b.gleichzeitigkeit,
                        0.,
                        1.,
                        &format!("{was} · Gleichzeitigkeit"),
                    )?;
                    b.quelle.pruefe(&format!("{was} · Durchfluss"))?;
                }
                if let Some(d) = &a.mindestdruck {
                    d.pruefe(0., 1e7, &format!("{was} · Mindestfließdruck in Pa"))?;
                }
                if a.objekt.as_ref().is_some_and(|o| !text_ok(o, 128)) {
                    return Err(format!("{was} · Sanitärobjekt prüfen."));
                }
            }
        }
        Ok(())
    }
}

/// SAN-06: Rücklauf der Zirkulation, wie ihn SAN-03 führt.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Ruecklauf {
    /// Strecken, in denen das Wasser umläuft, mit der Kennung ihres Rohrs.
    pub strecken: BTreeMap<u32, Option<String>>,
    /// Strecken gewählt, aber ohne lückenlose Verbindung zum Erwärmer.
    pub luecke: bool,
}
pub(crate) fn ruecklauf(netz: &Netz, o: &Ordnung, w: &warmwasser::Warm) -> Ruecklauf {
    let strecken: BTreeMap<u32, Option<String>> = kreis::zirkuliert(netz, o, w)
        .into_iter()
        .map(|id| {
            let eigen = w.strecken.get(&id).and_then(|b| b.text("rohr"));
            let rohr = eigen.or_else(|| w.kreis.text("rohr"));
            (id, rohr.map(String::from))
        })
        .collect();
    Ruecklauf {
        luecke: strecken.is_empty() && !kreis::wahl(w).is_empty(),
        strecken,
    }
}

/// Alle Trinkwasserstränge des Projekts auswerten.
pub(crate) fn auswerten(d: &Doc, b: &Book) -> Vec<Auswertung> {
    crate::netze::trinkwasser::straenge(d, b)
        .into_values()
        .map(|n| Auswertung::neu(n, b))
        .collect()
}
