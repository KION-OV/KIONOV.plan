//! Sollwerte aus einer IDS und ihr Vergleich mit dem gelesenen Istwert.
//! Ein `Err` bedeutet immer: Die Bedingung ist hier nicht prüfbar. Er wird nie
//! zu „erfüllt“ oder „verletzt“.
use super::{kurz, muster::Muster};
use ifc_lite_core::project_units::measure_unit;

const MAX_MUSTERTEXT: usize = 16 * 1024;

/// Istwert in der Einheit, die IDS für den Datentyp vorsieht (SI).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Ist<'a> {
    Text(&'a str),
    Zahl(f64),
    Ganz(i64),
    Wahr(bool),
    Logisch(bool),
}

pub(super) fn ganzzahlig(typ: &str) -> bool {
    matches!(
        typ,
        "IFCINTEGER" | "IFCPOSITIVEINTEGER" | "IFCCOUNTMEASURE" | "IFCTIMESTAMP"
    )
}
pub(super) fn numerisch(typ: &str) -> bool {
    typ == "IFCREAL" || typ != "IFCDESCRIPTIVEMEASURE" && measure_unit(typ).is_some()
}
/// Beispielwert des Datentyps. Damit fällt schon beim Einlesen auf, ob eine
/// Bedingung zum Datentyp passt, auch wenn das Modell keinen Wert enthält.
pub(super) fn beispiel(typ: &str) -> Ist<'static> {
    match typ {
        "IFCBOOLEAN" => Ist::Wahr(true),
        "IFCLOGICAL" => Ist::Logisch(true),
        t if ganzzahlig(t) => Ist::Ganz(0),
        t if numerisch(t) => Ist::Zahl(0.),
        _ => Ist::Text(""),
    }
}

/// Zahlenformat nach `xs:double`. Komma und Tausendertrennung sind unzulässig.
pub(super) fn zahl(s: &str) -> Result<f64, String> {
    let form = !s.is_empty()
        && s.bytes()
            .all(|c| c.is_ascii_digit() || b"+-.eE".contains(&c));
    s.parse::<f64>()
        .ok()
        .filter(|v| form && v.is_finite())
        .ok_or_else(|| format!("Der Sollwert „{}“ ist keine gültige Zahl.", kurz(s)))
}
fn ganz(s: &str) -> Result<i64, String> {
    s.parse::<i64>()
        .map_err(|_| format!("Der Sollwert „{}“ ist keine ganze Zahl.", kurz(s)))
}
fn wahr(s: &str) -> Result<bool, String> {
    match s {
        "true" | "1" => Ok(true),
        "false" | "0" => Ok(false),
        _ => Err(format!(
            "Der Sollwert „{}“ ist kein Wahrheitswert. IDS kennt true, false, 1 und 0.",
            kurz(s)
        )),
    }
}
/// Rundungstoleranz der IDS 1.0 mit relativem und festem Anteil von 1e-6. Sie
/// gilt nur für Gleichheit und ist keine Bautoleranz.
pub(super) fn gleich(ist: f64, soll: f64) -> bool {
    const E: f64 = 1e-6;
    let d = soll.abs() * E + E;
    soll - d < ist && ist < soll + d
}
fn vergleich(soll: &str, ist: &Ist) -> Result<bool, String> {
    Ok(match ist {
        Ist::Text(t) => *t == soll,
        Ist::Zahl(x) => gleich(*x, zahl(soll)?),
        Ist::Ganz(n) => *n == ganz(soll)?,
        Ist::Wahr(b) => *b == wahr(soll)?,
        Ist::Logisch(b) => soll.eq_ignore_ascii_case(if *b { "true" } else { "false" }),
    })
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Grenze {
    pub wert: f64,
    pub text: String,
    pub einschliesslich: bool,
}
impl Grenze {
    pub fn neu(text: &str, einschliesslich: bool) -> Result<Self, String> {
        Ok(Self {
            wert: zahl(text)?,
            text: text.into(),
            einschliesslich,
        })
    }
}
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Einschraenkung {
    pub werte: Vec<String>,
    pub muster: Vec<Muster>,
    pub laenge: Option<usize>,
    pub min_laenge: Option<usize>,
    pub max_laenge: Option<usize>,
    pub min: Option<Grenze>,
    pub max: Option<Grenze>,
}
impl Einschraenkung {
    /// Aufzählungen und Muster gelten jeweils als Auswahl. Alles Übrige muss
    /// zusätzlich zutreffen.
    fn passt(&self, ist: &Ist) -> Result<bool, String> {
        let mut ok = true;
        if !self.werte.is_empty() {
            let mut einer = false;
            for w in &self.werte {
                einer |= vergleich(w, ist)?;
            }
            ok &= einer;
        }
        if !self.muster.is_empty() {
            let Ist::Text(t) = ist else {
                return Err("Textmuster gelten in IDS nur für Texte.".into());
            };
            if t.len() > MAX_MUSTERTEXT {
                return Err("Der Text ist für einen Mustervergleich zu lang.".into());
            }
            ok &= self.muster.iter().any(|m| m.passt(t));
        }
        if self.laenge.is_some() || self.min_laenge.is_some() || self.max_laenge.is_some() {
            let Ist::Text(t) = ist else {
                return Err("Textlängen gelten in IDS nur für Texte.".into());
            };
            let n = t.chars().count();
            ok &= self.laenge.is_none_or(|l| n == l)
                && self.min_laenge.is_none_or(|l| n >= l)
                && self.max_laenge.is_none_or(|l| n <= l);
        }
        if self.min.is_some() || self.max.is_some() {
            let x = match ist {
                Ist::Zahl(x) => *x,
                Ist::Ganz(n) => *n as f64,
                _ => return Err("Grenzwerte werden nur für Zahlen geprüft.".into()),
            };
            // Für Grenzen gilt ausdrücklich keine Rundungstoleranz.
            ok &= self
                .min
                .as_ref()
                .is_none_or(|g| x > g.wert || g.einschliesslich && x == g.wert)
                && self
                    .max
                    .as_ref()
                    .is_none_or(|g| x < g.wert || g.einschliesslich && x == g.wert);
        }
        Ok(ok)
    }
}
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Vorgabe {
    Einfach(String),
    Bereich(Einschraenkung),
}
impl Vorgabe {
    pub fn passt(&self, ist: &Ist) -> Result<bool, String> {
        match self {
            Self::Einfach(soll) => vergleich(soll, ist),
            Self::Bereich(b) => b.passt(ist),
        }
    }
    /// Für Klassen, Eigenschaftssätze und Namen. Ob die Vorgabe für Texte
    /// taugt, ist beim Einlesen geprüft.
    pub fn trifft(&self, name: &str) -> bool {
        self.passt(&Ist::Text(name)).unwrap_or(false)
    }
    pub fn grenzen(&self) -> Option<(Option<&Grenze>, Option<&Grenze>)> {
        match self {
            Self::Bereich(b) if b.min.is_some() || b.max.is_some() => {
                Some((b.min.as_ref(), b.max.as_ref()))
            }
            _ => None,
        }
    }
    /// Die einzelnen Sollwerte, falls die Vorgabe nur aus solchen besteht.
    pub fn einzelwerte(&self) -> Option<Vec<&str>> {
        match self {
            Self::Einfach(s) => Some(vec![s.as_str()]),
            Self::Bereich(b)
                if !b.werte.is_empty()
                    && *b
                        == (Einschraenkung {
                            werte: b.werte.clone(),
                            ..Default::default()
                        }) =>
            {
                Some(b.werte.iter().map(String::as_str).collect())
            }
            _ => None,
        }
    }
    pub fn anzeige(&self) -> String {
        let b = match self {
            Self::Einfach(s) => return kurz(s),
            Self::Bereich(b) => b,
        };
        let mut teile = Vec::new();
        if !b.werte.is_empty() {
            let mut liste = b
                .werte
                .iter()
                .take(4)
                .map(|w| kurz(w))
                .collect::<Vec<_>>()
                .join(", ");
            if b.werte.len() > 4 {
                liste.push_str(" …");
            }
            teile.push(format!("eines von {liste}"));
        }
        if !b.muster.is_empty() {
            let liste = b
                .muster
                .iter()
                .take(3)
                .map(|m| kurz(&m.quelle))
                .collect::<Vec<_>>()
                .join(" oder ");
            teile.push(format!("Muster {liste}"));
        }
        if let Some(n) = b.laenge {
            teile.push(format!("{n} Zeichen"));
        }
        if let Some(n) = b.min_laenge {
            teile.push(format!("mindestens {n} Zeichen"));
        }
        if let Some(n) = b.max_laenge {
            teile.push(format!("höchstens {n} Zeichen"));
        }
        if let Some(g) = &b.min {
            let z = if g.einschliesslich { "≥" } else { ">" };
            teile.push(format!("{z} {}", kurz(&g.text)));
        }
        if let Some(g) = &b.max {
            let z = if g.einschliesslich { "≤" } else { "<" };
            teile.push(format!("{z} {}", kurz(&g.text)));
        }
        teile.join(" und ")
    }
}
