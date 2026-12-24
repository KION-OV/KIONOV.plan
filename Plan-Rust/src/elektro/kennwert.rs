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
    // ELT-07
    SpannungsfaktorMax,
    SpannungsfaktorMin,
    NetzwiderstandMin,
    NetzreaktanzMin,
    SchleifenwiderstandMax,
    SchleifenreaktanzMax,
    /// Leitertemperatur für den kleinsten Kurzschlussstrom.
    Kurzschlusstemperatur,
    /// Querschnitt des Schutzleiters.
    Schutzleiter,
    /// Beiwert k der adiabaten Erwärmung.
    Materialbeiwert,
    Kurzschlussdauer,
    Durchlassenergie,
    // ELT-08
    Nennstrom,
    Pruefstrom,
    Pruefstromfaktor,
    Schaltvermoegen,
    Abschaltstrom,
    Abschaltzeit,
    AbschaltzeitGrenze,
    Fehlerstrom,
    FehlerstromGrenze,
}

/// Wo ein Kennwert eingetragen wird und für wen er gilt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ort {
    /// Am Verteiler, gilt auch für nachgeordnete Verteiler.
    Netz,
    /// Nur an diesem Verteiler, ohne Übernahme von einem vorgelagerten.
    Anlage,
    /// Am Stromkreis oder als Vorgabe am Verteiler.
    Vorgabe,
    /// Nur am Stromkreis.
    Kreis,
    /// Am Schutzorgan des Stromkreises oder der Zuleitung, ohne Übernahme.
    Organ,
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
/// Zusätzliche Kennwerte für die Kurzschlussströme.
pub(super) const KURZSCHLUSS: &[Kennwert] = &[
    Kennwert::SpannungsfaktorMax,
    Kennwert::SpannungsfaktorMin,
    Kennwert::NetzwiderstandMin,
    Kennwert::NetzreaktanzMin,
    Kennwert::SchleifenwiderstandMax,
    Kennwert::SchleifenreaktanzMax,
    Kennwert::Kurzschlusstemperatur,
    Kennwert::Schutzleiter,
    Kennwert::Materialbeiwert,
    Kennwert::Kurzschlussdauer,
    Kennwert::Durchlassenergie,
];
/// Gerätedaten und Grenzen des Schutzkonzepts.
pub(super) const SCHUTZ: &[Kennwert] = &[
    Kennwert::Nennstrom,
    Kennwert::Pruefstrom,
    Kennwert::Pruefstromfaktor,
    Kennwert::Schaltvermoegen,
    Kennwert::Abschaltstrom,
    Kennwert::Abschaltzeit,
    Kennwert::AbschaltzeitGrenze,
    Kennwert::Fehlerstrom,
    Kennwert::FehlerstromGrenze,
];
/// Alle Gruppen in der Reihenfolge der Eingabe.
pub(super) const GRUPPEN: &[(&str, &[Kennwert])] = &[
    ("Betriebsstrom und Spannungsfall", BEMESSUNG),
    ("Kurzschluss", KURZSCHLUSS),
    ("Schutz", SCHUTZ),
];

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
            Self::SpannungsfaktorMax => m(
                "spannungsfaktor_max",
                "Spannungsfaktor c max",
                "1",
                2.,
                Ort::Netz,
                "Für den größten Kurzschlussstrom",
            ),
            Self::SpannungsfaktorMin => m(
                "spannungsfaktor_min",
                "Spannungsfaktor c min",
                "1",
                2.,
                Ort::Netz,
                "Für den kleinsten Kurzschlussstrom",
            ),
            Self::NetzwiderstandMin => Merkmal {
                null: true,
                ..m(
                    "netzwiderstand_min",
                    "Netz R für I max",
                    "mΩ",
                    1e6,
                    Ort::Anlage,
                    "Kleinste Netzimpedanz je Außenleiter an diesem Verteiler, Wirkanteil",
                )
            },
            Self::NetzreaktanzMin => Merkmal {
                null: true,
                ..m(
                    "netzreaktanz_min",
                    "Netz X für I max",
                    "mΩ",
                    1e6,
                    Ort::Anlage,
                    "Kleinste Netzimpedanz je Außenleiter an diesem Verteiler, Blindanteil",
                )
            },
            Self::SchleifenwiderstandMax => Merkmal {
                null: true,
                ..m(
                    "schleifenwiderstand_max",
                    "Schleife R für I min",
                    "mΩ",
                    1e6,
                    Ort::Anlage,
                    "Größte Schleifenimpedanz zum Schutzleiter an diesem Verteiler, Wirkanteil",
                )
            },
            Self::SchleifenreaktanzMax => Merkmal {
                null: true,
                ..m(
                    "schleifenreaktanz_max",
                    "Schleife X für I min",
                    "mΩ",
                    1e6,
                    Ort::Anlage,
                    "Größte Schleifenimpedanz zum Schutzleiter an diesem Verteiler, Blindanteil",
                )
            },
            Self::Kurzschlusstemperatur => m(
                "kurzschlusstemperatur",
                "Temperatur für I min",
                "°C",
                500.,
                Ort::Vorgabe,
                "Leitertemperatur, mit der der kleinste Strom gerechnet wird",
            ),
            Self::Schutzleiter => m(
                "schutzleiter",
                "Schutzleiter",
                "mm²",
                QUERSCHNITT_MAX,
                Ort::Kreis,
                "Querschnitt des Schutzleiters",
            ),
            Self::Materialbeiwert => m(
                "materialbeiwert",
                "Materialbeiwert k",
                "A·√s/mm²",
                1000.,
                Ort::Vorgabe,
                "Für Leiterwerkstoff und Isolierung",
            ),
            Self::Kurzschlussdauer => m(
                "kurzschlussdauer",
                "Kurzschlussdauer",
                "s",
                5.,
                Ort::Kreis,
                "Ausschaltzeit beim größten Strom, höchstens 5 s",
            ),
            Self::Durchlassenergie => m(
                "durchlassenergie",
                "Durchlassenergie",
                "A²s",
                1e12,
                Ort::Kreis,
                "Herstellerangabe zum Schutzorgan, geht der Dauer vor",
            ),
            Self::Nennstrom => m(
                "nennstrom",
                "Nennstrom",
                "A",
                1e5,
                Ort::Organ,
                "Nennstrom oder eingestellter Strom des Schutzorgans",
            ),
            Self::Pruefstrom => m(
                "pruefstrom",
                "Großer Prüfstrom",
                "A",
                1e6,
                Ort::Kreis,
                "Strom, bei dem das Organ in der festgelegten Zeit auslöst",
            ),
            Self::Pruefstromfaktor => m(
                "pruefstromfaktor",
                "Faktor Prüfstrom",
                "1",
                10.,
                Ort::Vorgabe,
                "Zulässiges Verhältnis von Prüfstrom zu Belastbarkeit",
            ),
            Self::Schaltvermoegen => m(
                "schaltvermoegen",
                "Schaltvermögen",
                "A",
                1e6,
                Ort::Organ,
                "Bemessungsschaltvermögen, Eingabe in A",
            ),
            Self::Abschaltstrom => m(
                "abschaltstrom",
                "Abschaltstrom",
                "A",
                1e6,
                Ort::Kreis,
                "Strom, der die Abschaltung in der Abschaltzeit bewirkt",
            ),
            Self::Abschaltzeit => m(
                "abschaltzeit",
                "Abschaltzeit",
                "s",
                5.,
                Ort::Kreis,
                "Zeit des Organs beim Abschaltstrom",
            ),
            Self::AbschaltzeitGrenze => m(
                "abschaltzeit_grenze",
                "Grenze Abschaltzeit",
                "s",
                5.,
                Ort::Vorgabe,
                "Zulässig für Netzform und Art des Stromkreises",
            ),
            Self::Fehlerstrom => m(
                "fehlerstrom",
                "Bemessungsfehlerstrom",
                "mA",
                1e5,
                Ort::Kreis,
                "Fehlerstrom-Schutzeinrichtung dieses Stromkreises",
            ),
            Self::FehlerstromGrenze => m(
                "fehlerstrom_grenze",
                "Grenze Fehlerstrom",
                "mA",
                1e5,
                Ort::Vorgabe,
                "Größter zulässiger Bemessungsfehlerstrom",
            ),
        }
    }
    pub(super) fn am_kreis(self) -> bool {
        matches!(self.merkmal().ort, Ort::Vorgabe | Ort::Kreis | Ort::Organ)
    }
    pub(super) fn am_verteiler(self) -> bool {
        self.merkmal().ort != Ort::Kreis
    }
    /// Der Wert am Verteiler gilt für dessen Stromkreise.
    pub(super) fn als_vorgabe(self) -> bool {
        !matches!(self.merkmal().ort, Ort::Kreis | Ort::Organ)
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
    /// ELT-08: Schutzorgan dieses Stromkreises oder der Zuleitung.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub organ: Option<Angabe>,
    /// Begründung, warum kein Fehlerstromschutz nötig ist. Nur am Stromkreis.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ohne_fehlerstrom: Option<Angabe>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub selektivitaet: Option<Selektivitaet>,
}
impl Bemessung {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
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
        if am_verteiler && self.ohne_fehlerstrom.is_some() {
            return Err(format!(
                "{was} · Die Ausnahme vom Fehlerstromschutz gehört zum Stromkreis."
            ));
        }
        if let Some(a) = &self.organ {
            a.pruefe(&format!("{was} · Schutzorgan"))?;
        }
        if let Some(a) = &self.ohne_fehlerstrom {
            a.pruefe(&format!("{was} · Ausnahme vom Fehlerstromschutz"))?;
        }
        if let Some(s) = &self.selektivitaet {
            s.pruefe(was)?;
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
            None if kw.als_vorgabe() => self.kennwert_am_verteiler(k.verteiler, kw),
            None => None,
        }
    }
}
