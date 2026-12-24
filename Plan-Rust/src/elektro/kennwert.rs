//! ELT-06 · Kennwerte der Bemessung mit Quelle und Stand. Das Programm bringt
//! keine Zahlenwerte mit. Fehlt ein Wert, bleibt die Prüfung offen.
//!
//! Werte für viele Stromkreise lassen sich einmal am Verteiler vorgeben. Ein
//! eigener Wert am Stromkreis geht vor.
use super::leitung::QUERSCHNITT_MAX;
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Kennwert {
    /// Spannung zwischen zwei Außenleitern.
    Leiterspannung,
    Leistungsfaktor,
    /// Leiterwerkstoff bei 20 °C.
    SpezifischerWiderstand,
    Temperaturbeiwert,
    Betriebstemperatur,
    Reaktanzbelag,
    Spannungsfallgrenze,
}

/// Wo ein Kennwert eingetragen wird und für wen er gilt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ort {
    /// Am Verteiler, gilt auch für nachgeordnete Verteiler.
    Netz,
    /// Am Stromkreis oder als Vorgabe am Verteiler.
    Vorgabe,
}

pub(super) struct Merkmal {
    /// Schlüssel im Rechenlauf, gleich dem Namen in der Datei.
    pub name: &'static str,
    pub titel: &'static str,
    pub einheit: &'static str,
    pub hinweis: &'static str,
    /// Größter Zahlenwert der Eingabe. Kein fachlicher Grenzwert.
    pub max: f64,
    pub null: bool,
    pub ort: Ort,
}

/// Kennwerte für Betriebsstrom und Spannungsfall.
pub(super) const BEMESSUNG: &[Kennwert] = &[
    Kennwert::Leiterspannung,
    Kennwert::Leistungsfaktor,
    Kennwert::SpezifischerWiderstand,
    Kennwert::Temperaturbeiwert,
    Kennwert::Betriebstemperatur,
    Kennwert::Reaktanzbelag,
    Kennwert::Spannungsfallgrenze,
];
/// Alle Gruppen in der Reihenfolge der Eingabe.
pub(super) const GRUPPEN: &[(&str, &[Kennwert])] =
    &[("Betriebsstrom und Spannungsfall", BEMESSUNG)];

impl Kennwert {
    pub(super) fn merkmal(self) -> Merkmal {
        let m = |name, titel, einheit, max, ort, hinweis| Merkmal {
            name,
            titel,
            einheit,
            hinweis,
            max,
            null: false,
            ort,
        };
        match self {
            Self::Leiterspannung => m(
                "leiterspannung",
                "Leiterspannung",
                "V",
                1000.,
                Ort::Netz,
                "Nennspannung zwischen zwei Außenleitern",
            ),
            Self::Leistungsfaktor => m(
                "leistungsfaktor",
                "Leistungsfaktor",
                "1",
                1.,
                Ort::Vorgabe,
                "cos φ der Last, induktiv angesetzt",
            ),
            Self::SpezifischerWiderstand => m(
                "spezifischer_widerstand",
                "Spez. Widerstand 20 °C",
                "Ω·mm²/m",
                1.,
                Ort::Vorgabe,
                "Leiterwerkstoff bei 20 °C, aus Datenblatt oder Regelwerk",
            ),
            Self::Temperaturbeiwert => m(
                "temperaturbeiwert",
                "Temperaturbeiwert",
                "1/K",
                0.1,
                Ort::Vorgabe,
                "Änderung des Widerstands je Kelvin, bezogen auf 20 °C",
            ),
            Self::Betriebstemperatur => m(
                "betriebstemperatur",
                "Leitertemperatur",
                "°C",
                500.,
                Ort::Vorgabe,
                "Temperatur des Leiters im Betrieb",
            ),
            Self::Reaktanzbelag => Merkmal {
                null: true,
                ..m(
                    "reaktanzbelag",
                    "Reaktanzbelag",
                    "mΩ/m",
                    10.,
                    Ort::Vorgabe,
                    "Induktiver Belag je Leiter, null nur mit Quelle",
                )
            },
            Self::Spannungsfallgrenze => m(
                "spannungsfallgrenze",
                "Grenze Spannungsfall",
                "%",
                100.,
                Ort::Vorgabe,
                "Zulässig ab dem Verteiler des Stromkreises",
            ),
        }
    }
    pub(super) fn am_kreis(self) -> bool {
        self.merkmal().ort != Ort::Netz
    }
    pub(super) fn am_verteiler(self) -> bool {
        matches!(self.merkmal().ort, Ort::Netz | Ort::Vorgabe)
    }
    /// Wert eines vorgelagerten Verteilers gilt mit.
    fn vererbt(self) -> bool {
        matches!(self.merkmal().ort, Ort::Netz | Ort::Vorgabe)
    }
    pub(super) fn wert_ok(self, wert: f64) -> bool {
        let m = self.merkmal();
        wert.is_finite() && wert <= m.max && (wert > 0. || (m.null && wert == 0.))
    }
    fn pruefe(self, b: &Beleg, was: &str) -> R<()> {
        let m = self.merkmal();
        let was = format!("{was} · {}", m.titel);
        b.pruefe(m.max, &was)?;
        if !self.wert_ok(b.wert) {
            return Err(format!("{was} · Der Wert muss größer als null sein."));
        }
        Ok(())
    }
}

/// Strombelastbarkeit eines Querschnitts für die Verlegung dieses Stromkreises.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Stufe {
    /// Leiterquerschnitt in mm².
    pub querschnitt: f64,
    /// Zulässiger Dauerstrom in A, einschließlich aller Minderungen.
    pub strom: Beleg,
}

/// Belegte Angaben zur Bemessung, am Stromkreis oder am Verteiler.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Bemessung {
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub kennwerte: BTreeMap<Kennwert, Beleg>,
    /// Nur am Stromkreis, aufsteigend nach Querschnitt.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub belastbarkeit: Vec<Stufe>,
}
impl Bemessung {
    pub fn is_empty(&self) -> bool {
        self.kennwerte.is_empty() && self.belastbarkeit.is_empty()
    }
    pub(super) fn pruefe(&self, was: &str, am_verteiler: bool) -> R<()> {
        for (kw, b) in &self.kennwerte {
            let passt = if am_verteiler {
                kw.am_verteiler()
            } else {
                kw.am_kreis()
            };
            if !passt {
                return Err(format!(
                    "{was} · {} gehört nicht hierher.",
                    kw.merkmal().titel
                ));
            }
            kw.pruefe(b, was)?;
        }
        if am_verteiler && !self.belastbarkeit.is_empty() {
            return Err(format!("{was} · Die Belastbarkeit gehört zum Stromkreis."));
        }
        if self.belastbarkeit.len() > 40 {
            return Err(format!("{was} · Höchstens 40 Querschnitte eintragen."));
        }
        let mut vorher = 0.;
        for s in &self.belastbarkeit {
            let was = format!("{was} · Belastbarkeit");
            if !(s.querschnitt > vorher && s.querschnitt <= QUERSCHNITT_MAX) {
                return Err(format!(
                    "{was} · Querschnitte größer als null und aufsteigend angeben."
                ));
            }
            vorher = s.querschnitt;
            s.strom.pruefe(100_000., &was)?;
            if s.strom.wert <= 0. {
                return Err(format!("{was} · Der Strom muss größer als null sein."));
            }
        }
        Ok(())
    }
    /// Stufe anlegen, ersetzen oder mit `None` entfernen.
    pub(super) fn stufe_setzen(&mut self, querschnitt: f64, strom: Option<Beleg>) {
        self.belastbarkeit.retain(|s| s.querschnitt != querschnitt);
        if let Some(strom) = strom {
            self.belastbarkeit.push(Stufe { querschnitt, strom });
            self.belastbarkeit
                .sort_by(|a, b| a.querschnitt.total_cmp(&b.querschnitt));
        }
    }
}

impl Elektro {
    /// Wert am Verteiler oder an einem vorgelagerten Verteiler.
    pub(super) fn kennwert_am_verteiler(&self, id: u32, kw: Kennwert) -> Option<(&Beleg, String)> {
        let mut at = Some(id);
        // `pruefe` schließt Ringe aus. Die Zahl der Verteiler begrenzt den Weg.
        for _ in 0..self.verteiler.len() {
            let v = self.verteiler.get(&at?)?;
            if let Some(b) = v.bemessung.kennwerte.get(&kw) {
                return Some((b, v.name.clone()));
            }
            if !kw.vererbt() {
                return None;
            }
            at = v.einspeisung;
        }
        None
    }
    /// Wirksamer Wert für den Stromkreis und der Ort seiner Eingabe.
    pub(super) fn kennwert_am_kreis(&self, nr: u16, kw: Kennwert) -> Option<(&Beleg, String)> {
        let k = self.kreise.get(&nr)?;
        match k.bemessung.kennwerte.get(&kw) {
            Some(b) => Some((b, kreisname(nr))),
            None if kw.am_verteiler() => self.kennwert_am_verteiler(k.verteiler, kw),
            None => None,
        }
    }
}
