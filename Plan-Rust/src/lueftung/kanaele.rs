//! LUE-04 · Kanäle und Formteile eines Luftstrangs.
//!
//! Verlauf und Länge kommen aus dem Leitungsnetz, die Luftmengen aus den
//! Raumwerten der Luftmengen (LUE-03). Innenmaße, freier Querschnitt,
//! Reibungsangabe, Einzelwiderstände und Luftdichte sind Eingaben mit Quelle.
//! Das Modul enthält keine Tabellen- oder Richtwerte und schlägt keine
//! Abmessung vor. Eine Angabe ohne Quelle lässt sich vormerken, das Ergebnis
//! bleibt damit aber ungeklärt. Auch „kein Einzelwiderstand“ muss belegt sein.
//!
//! LUE-05 ergänzt die Reibungszahl aus der Rauheit und den ungünstigsten Weg,
//! siehe `verlust`. LUE-06 vergleicht ihn mit der Gerätekennlinie, siehe
//! `geraet`. LUE-07 gleicht die Auslässe darauf ab, siehe `abgleich`.
//! LUE-08 rechnet den Schall im Luftnetz, siehe `schall`.
//!
//! Gerechnet wird im gemeinsamen Rechenstand (RECH-01), siehe `rechnen`.
//! Änderungen laufen nur über `auftrag::Kanalauftrag`.
use super::*;

mod abgleich; // LUE-07
mod abgleichbild; // LUE-07
mod ansicht;
mod aufbau;
mod auftrag;
mod auswertung;
mod eingabe;
mod fenster;
mod geraet; // LUE-06
mod geraetbild; // LUE-06
mod netz;
mod rechnen;
mod schall; // LUE-08
#[cfg(test)]
mod tests;
mod verlust; // LUE-05
mod verlustbild; // LUE-05

use abgleich::{Auslassteil, Auslassverlust, Drossel};
pub(crate) use fenster::Kanalfenster;
use geraet::{Anlage, Kennlinie, Kennpunkt, Zusatzverlust};
pub(crate) use netz::{Kanalnetz, Punkt, Punktart, Strecke};

/// Quelle und Eingaberevision einer Angabe. Ohne Quelle bleibt jedes
/// Ergebnis offen, das diese Angabe braucht.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Beleg {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quelle: Option<Quelle>,
    pub eingabe: u32,
}
impl Beleg {
    fn stand(&self) -> String {
        match &self.quelle {
            Some(q) => format!("{} · Eingabe {}", q.text(), self.eingabe),
            None => format!("ohne Quelle · Eingabe {}", self.eingabe),
        }
    }
    fn pruefe(&self, eingabe: u32) -> R<()> {
        if self.eingabe == 0 || self.eingabe > eingabe {
            return Err("Eingaberevision ist ungültig.".into());
        }
        match &self.quelle {
            Some(q) => q.pruefe(),
            None => Ok(()),
        }
    }
}

/// Einzelner Wert mit Beleg. Die Einheit ergibt sich aus der Verwendung.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Angabe {
    pub wert: f64,
    pub beleg: Beleg,
}

/// Lichte Innenmaße in mm.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Querschnitt {
    Rund { d: f64 },
    Rechteck { b: f64, h: f64 },
}
impl Querschnitt {
    /// Geometrische Fläche in m² für die Eingabeprüfung. Gerechnet wird im
    /// Rechenstand.
    fn flaeche(self) -> f64 {
        match self {
            Self::Rund { d } => std::f64::consts::PI * d * d / 4.0e6,
            Self::Rechteck { b, h } => b * h / 1.0e6,
        }
    }
    fn titel(self) -> String {
        match self {
            Self::Rund { d } => format!("Ø {} mm", glatt(d)),
            Self::Rechteck { b, h } => format!("{} × {} mm", glatt(b), glatt(h)),
        }
    }
    fn pruefe(self) -> R<()> {
        let ok = |v: f64| (1.0..=10_000.).contains(&v);
        let gut = match self {
            Self::Rund { d } => ok(d),
            Self::Rechteck { b, h } => ok(b) && ok(h),
        };
        if gut {
            Ok(())
        } else {
            Err("Innenmaße zwischen 1 und 10 000 mm eingeben.".into())
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Innenmass {
    pub form: Querschnitt,
    /// Belegter freier Querschnitt in m², falls er kleiner als die Fläche aus
    /// den Innenmaßen ist, etwa durch Einbauten.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frei: Option<f64>,
    pub beleg: Beleg,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Reibwert {
    /// Druckgefälle in Pa/m. Es gilt nur für die genannte Luftmenge in m³/h.
    Druckgefaelle { wert: f64, menge: f64 },
    /// Rohrreibungszahl ohne Einheit.
    Reibungszahl { wert: f64 },
    /// Rauheit der Innenwand in mm. Die Reibungszahl folgt nach Colebrook.
    Rauheit { wert: f64 },
}
impl Reibwert {
    fn pruefe(self) -> R<()> {
        let gut = match self {
            Self::Druckgefaelle { wert, menge } => {
                (0.0..=1.0e5).contains(&wert) && (0.0..=GRENZE).contains(&menge)
            }
            Self::Reibungszahl { wert } => wert > 0. && wert <= 10.,
            Self::Rauheit { wert } => (0.0..=50.).contains(&wert),
        };
        if gut {
            Ok(())
        } else {
            Err("Druckgefälle ab 0 Pa/m mit Luftmenge, Reibungszahl über 0 oder Rauheit von 0 bis 50 mm eingeben.".into())
        }
    }
    fn titel(self) -> String {
        match self {
            Self::Druckgefaelle { wert, menge } => {
                format!("{} Pa/m bei {} m³/h", glatt(wert), glatt(menge))
            }
            Self::Reibungszahl { wert } => format!("Reibungszahl {}", glatt(wert)),
            Self::Rauheit { wert } => format!("Rauheit {} mm", glatt(wert)),
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Reibung {
    pub angabe: Reibwert,
    pub beleg: Beleg,
}

/// Formteil oder anderer Einzelwiderstand einer Teilstrecke.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Formteil {
    pub name: String,
    pub anzahl: u16,
    /// Widerstandsbeiwert. Bei Vereinigungen kann er negativ sein.
    pub beiwert: f64,
    /// Querschnitt in m², auf den sich der Beiwert bezieht. Ohne Angabe gilt
    /// der freie Querschnitt der Teilstrecke.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bezug: Option<f64>,
    /// Punkt im Leitungsnetz, an dem das Formteil sitzt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub punkt: Option<u32>,
    pub beleg: Beleg,
}

/// Angaben zu einer Teilstrecke des Leitungsnetzes.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Kanal {
    /// Endpunkte bei der ersten Eingabe, kleinere Nummer zuerst. Daran ist
    /// eine ersetzte Strecke erkennbar.
    pub enden: [u32; 2],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub innen: Option<Innenmass>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reibung: Option<Reibung>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub formteile: BTreeMap<u32, Formteil>,
}

/// Kanäle und Formteile des Projekts.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Kanaele {
    /// Luftdichte in kg/m³ je Strang.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub dichten: BTreeMap<String, Angabe>,
    /// Kinematische Zähigkeit der Luft in mm²/s je Strang. Nötig, wenn die
    /// Reibungszahl aus der Rauheit folgt.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub zaehigkeiten: BTreeMap<String, Angabe>,
    /// Gerätekennlinie und Verluste außerhalb des Leitungsnetzes je Strang.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub anlagen: BTreeMap<String, Anlage>,
    /// Teilstrecken nach ihrer Nummer im Leitungsnetz.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub strecken: BTreeMap<u32, Kanal>,
    /// Belegte Luftmengen einzelner Auslässe in m³/h. Nötig, wenn ein Raum
    /// mehrere Auslässe derselben Luftart hat.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub auslaesse: BTreeMap<u32, Angabe>,
    /// Druckverlust und Drosselorgan einzelner Auslässe.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub auslassteile: BTreeMap<u32, Auslassteil>,
    /// Schallangaben zu Gerät, Strecken, Auslässen und Räumen.
    #[serde(default, skip_serializing_if = "schall::Schall::is_empty")]
    pub schall: schall::Schall,
}
impl Kanaele {
    pub fn is_empty(&self) -> bool {
        self.dichten.is_empty()
            && self.zaehigkeiten.is_empty()
            && self.anlagen.is_empty()
            && self.strecken.is_empty()
            && self.auslaesse.is_empty()
            && self.auslassteile.is_empty()
            && self.schall.is_empty()
    }
    /// Gehört ein Formteil einer Strecke zu diesem Punkt?
    fn einzelwiderstand_an(&self, punkt: u32) -> bool {
        self.strecken
            .values()
            .flat_map(|s| s.formteile.values())
            .any(|f| f.punkt == Some(punkt))
    }
    /// Unabhängig vom Leitungsnetz. Ob Strecken und Punkte noch passen, meldet
    /// die Auswertung.
    pub(super) fn pruefe(&self, eingabe: u32) -> R<()> {
        let auslaesse = self.auslaesse.len().max(self.auslassteile.len());
        if self.strecken.len() > 100_000 || auslaesse > 50_000 {
            return Err("Kanäle · Zu viele Einträge.".into());
        }
        for (k, a) in &self.dichten {
            let ort = |e: String| format!("Luftdichte {k} · {e}");
            text_ok(k, 16, "Strang").map_err(ort)?;
            if !(a.wert > 0. && a.wert <= 10.) {
                return Err(ort("Wert über 0 und bis 10 kg/m³ eingeben.".into()));
            }
            a.beleg.pruefe(eingabe).map_err(ort)?;
        }
        for (k, a) in &self.zaehigkeiten {
            let ort = |e: String| format!("Zähigkeit {k} · {e}");
            text_ok(k, 16, "Strang").map_err(ort)?;
            if !(a.wert > 0. && a.wert <= 1000.) {
                return Err(ort("Wert über 0 und bis 1000 mm²/s eingeben.".into()));
            }
            a.beleg.pruefe(eingabe).map_err(ort)?;
        }
        for (k, a) in &self.anlagen {
            let ort = |e: String| format!("Gerät {k} · {e}");
            text_ok(k, 16, "Strang").map_err(ort)?;
            a.pruefe(eingabe).map_err(ort)?;
        }
        for (id, a) in &self.auslaesse {
            let ort = |e: String| format!("Auslass {id} · {e}");
            if *id == 0 || !(0.0..=GRENZE).contains(&a.wert) {
                return Err(ort("Luftmenge ab 0 m³/h eingeben.".into()));
            }
            a.beleg.pruefe(eingabe).map_err(ort)?;
        }
        for (id, t) in &self.auslassteile {
            let ort = |e: String| format!("Auslass {id} · {e}");
            if *id == 0 {
                return Err(ort("Bezug zum Leitungsnetz ist ungültig.".into()));
            }
            t.pruefe(eingabe).map_err(ort)?;
        }
        for (id, k) in &self.strecken {
            k.pruefe(eingabe)
                .map_err(|e| format!("Strecke {id} · {e}"))?;
        }
        self.schall.pruefe(eingabe)
    }
}
impl Kanal {
    fn leer(&self) -> bool {
        self.innen.is_none() && self.reibung.is_none() && self.formteile.is_empty()
    }
    fn pruefe(&self, eingabe: u32) -> R<()> {
        if self.enden[0] == 0 || self.enden[0] >= self.enden[1] {
            return Err("Bezug zum Leitungsnetz ist ungültig.".into());
        }
        if self.leer() {
            return Err("Eintrag ohne Angaben.".into());
        }
        if let Some(i) = &self.innen {
            i.form.pruefe()?;
            // Rundungsspielraum für ausgeschriebene Flächen.
            let voll = i.form.flaeche() * 1.000_001;
            if i.frei.is_some_and(|f| f.is_nan() || f <= 0. || f > voll) {
                return Err(format!(
                    "Der freie Querschnitt muss über 0 und höchstens bei {} m² liegen, der Fläche aus den Innenmaßen.",
                    fest(i.form.flaeche(), 4)
                ));
            }
            i.beleg.pruefe(eingabe)?;
        }
        if let Some(r) = &self.reibung {
            r.angabe.pruefe()?;
            r.beleg.pruefe(eingabe)?;
        }
        if self.formteile.len() > 200 {
            return Err("Höchstens 200 Formteile je Strecke.".into());
        }
        for (nr, f) in &self.formteile {
            let ort = |e: String| format!("Formteil {nr} · {e}");
            text_ok(&f.name, 64, "Bezeichnung").map_err(ort)?;
            if *nr == 0 || !(1..=1000).contains(&f.anzahl) {
                return Err(ort("Anzahl zwischen 1 und 1000 eingeben.".into()));
            }
            if !(-1.0e3..=1.0e5).contains(&f.beiwert) {
                return Err(ort("Widerstandsbeiwert als Zahl eingeben.".into()));
            }
            if f.bezug.is_some_and(|a| a.is_nan() || a <= 0. || a > 100.) {
                return Err(ort("Bezugsquerschnitt über 0 m² eingeben.".into()));
            }
            f.beleg.pruefe(eingabe).map_err(ort)?;
        }
        Ok(())
    }
}

/// Eingegebene Zahl ungerundet mit Komma.
fn glatt(v: f64) -> String {
    v.to_string().replace('.', ",").replace('-', "−")
}
/// Feste Zahl von Nachkommastellen.
fn fest(v: f64, stellen: usize) -> String {
    let k = 10_f64.powi(stellen as i32);
    // Die Addition macht aus −0 eine 0.
    let v = (v * k).round() / k + 0.0;
    format!("{v:.stellen$}").replace('.', ",").replace('-', "−")
}
