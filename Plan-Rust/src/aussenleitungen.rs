//! LAND-10 · Leitungen im Außenbereich: Bestand, Hausanschlüsse, Schächte,
//! Trassen und Schutzräume.
//!
//! Die Leitungen im Haus bleiben im Leitungsnetz. Hier beginnt eine Leitung an
//! dessen Übergabepunkt oder frei im Gelände. Lage und Höhe tragen je einen
//! [`Beleg`] und sind gemessen, aus einem Plan übernommen oder vermutet. Eine
//! unbekannte Tiefe bleibt leer. Wo sie gebraucht wird, verlangt die Prüfung
//! eine Ortung an genau dieser Stelle.
//!
//! Koordinaten in Metern wie im Plan, Höhen absolut wie das Gelände. Das Modul
//! enthält keine Normwerte, jede Vorgabe nennt ihre Quelle.
use crate::detail::Book;
use crate::kern::Pt;
use crate::trinkwasser::{Angabe, Quelle};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

mod ansicht;
mod auftrag;
pub(crate) mod beispiel;
mod fachauftrag;
mod fenster;
mod lauf;
mod mengen;
mod pruefung;
mod vorlage;
#[cfg(test)]
pub(crate) mod tests;

pub(crate) use ansicht::{drucken, flaechen, malen, rohrkoerper, schachtkoerper, schnitt, spanne, zeichnung};
pub(crate) use auftrag::Vorgang;
pub(crate) use fachauftrag::FACHAUFTRAG;
pub(crate) use fenster::{Editor, Einstieg};
pub(crate) use lauf::{hausumriss, laeufe, streckenabstand, Lauf};
pub(crate) use mengen::{mengen, tabelle, Art as Mengenart};
pub(crate) use pruefung::{pruefen, Urteil};

type R<T> = Result<T, String>;
/// Rechengenauigkeit für Längen.
const EPS: f64 = 1e-6;
const MAX_LEITUNGEN: usize = 200;
const MAX_PUNKTE: usize = 200;

/// Zahl mit Komma.
pub(crate) fn zahl(v: f64, stellen: usize) -> String {
    // Kein „−0,00“ durch Rundung.
    let v = if v.abs() < 0.5 * 10_f64.powi(-(stellen as i32)) { 0. } else { v };
    format!("{v:.stellen$}").replace('.', ",").replace('-', "−")
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Sparte {
    #[default]
    Schmutzwasser,
    Regenwasser,
    Mischwasser,
    Trinkwasser,
    Gas,
    Strom,
    Telekom,
    Fernwaerme,
    Sonstige,
}
impl Sparte {
    pub const ALLE: [Self; 9] = [
        Self::Schmutzwasser,
        Self::Regenwasser,
        Self::Mischwasser,
        Self::Trinkwasser,
        Self::Gas,
        Self::Strom,
        Self::Telekom,
        Self::Fernwaerme,
        Self::Sonstige,
    ];
    pub fn titel(self) -> &'static str {
        [
            "Schmutzwasser",
            "Regenwasser",
            "Mischwasser",
            "Trinkwasser",
            "Gas",
            "Strom",
            "Telekommunikation",
            "Fernwärme",
            "Sonstige",
        ][self as usize]
    }
    /// Kürzel an der Linie im Lageplan.
    pub fn kuerzel(self) -> &'static str {
        ["SW", "RW", "MW", "TW", "G", "ST", "TK", "FW", "L"][self as usize]
    }
    pub fn farbe(self) -> u32 {
        [0x7a4b22, 0x2a66b0, 0x6a3f8f, 0x00788c, 0xb08a00, 0xb42318, 0x2f8f4e, 0xb35a00, 0x526278][self as usize]
    }
    /// Abfluss durch Gefälle. Die Punkte stehen dann in Fließrichtung.
    pub fn freispiegel(self) -> bool {
        matches!(self, Self::Schmutzwasser | Self::Regenwasser | Self::Mischwasser)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Zustand {
    #[default]
    Bestand,
    Geplant,
    Stillgelegt,
}
impl Zustand {
    pub const ALLE: [Self; 3] = [Self::Bestand, Self::Geplant, Self::Stillgelegt];
    pub fn titel(self) -> &'static str {
        ["Bestand", "Geplant", "Stillgelegt"][self as usize]
    }
}

/// Lagegenauigkeit. Die Reihenfolge ist die Verlässlichkeit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Herkunft {
    Gemessen,
    #[default]
    Plan,
    Vermutet,
}
impl Herkunft {
    pub const ALLE: [Self; 3] = [Self::Gemessen, Self::Plan, Self::Vermutet];
    pub fn titel(self) -> &'static str {
        ["gemessen", "aus Plan", "vermutet"][self as usize]
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Beleg {
    pub herkunft: Herkunft,
    /// Mögliche Abweichung in m. Ohne Angabe ist sie unbekannt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub genauigkeit: Option<f64>,
    pub quelle: Quelle,
}
impl Beleg {
    pub fn kurz(&self) -> String {
        let genau = self.genauigkeit.map_or(String::new(), |g| format!(" ±{} m", zahl(g, 2)));
        format!("{}{genau} · {}", self.herkunft.titel(), self.quelle.kurz())
    }
}

/// Woran eine Höhe gemessen ist.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Bezug {
    /// Innen unten, bei Kanälen üblich.
    #[default]
    Sohle,
    Achse,
    /// Außen oben.
    Scheitel,
}
impl Bezug {
    pub const ALLE: [Self; 3] = [Self::Sohle, Self::Achse, Self::Scheitel];
    pub fn titel(self) -> &'static str {
        ["Sohle innen", "Rohrachse", "Scheitel außen"][self as usize]
    }
}

/// Absolute Höhe mit Beleg.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Kote {
    pub z: f64,
    #[serde(default)]
    pub bezug: Bezug,
    pub beleg: Beleg,
}

/// Woran ein Leitungspunkt hängt. Seine Lage folgt diesem Bauteil.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Anschluss {
    Schacht(u32),
    /// Kennung eines Übergabepunkts im Haus, siehe [`crate::netze::uebergabe`].
    Haus(String),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Punkt {
    pub ort: Pt,
    /// Leer heißt unbekannt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hoehe: Option<Kote>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub an: Option<Anschluss>,
    /// Eigener Beleg der Lage, etwa nach einer Ortung.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lage: Option<Beleg>,
}
impl Punkt {
    pub fn neu(x: f64, y: f64) -> Self {
        Self { ort: Pt::new(x, y), hoehe: None, an: None, lage: None }
    }
}

/// Rohrgraben mit senkrechten Wänden.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Graben {
    pub breite: f64,
    /// Bettung unter dem Rohr.
    pub bettung: f64,
}

/// Mindestmaße der Leitung. Fehlende bleiben offen.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Vorgaben {
    /// Überdeckung über dem Scheitel in m.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ueberdeckung: Option<Angabe>,
    /// Gefälle in Prozent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gefaelle: Option<Angabe>,
    /// Lichter Abstand zu anderen Leitungen in m.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub abstand: Option<Angabe>,
    /// Schutzraum je Seite ab der Achse in m.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub schutzraum: Option<Angabe>,
}
impl Vorgaben {
    pub fn liste(&self) -> [(&'static str, &'static str, Option<&Angabe>); 4] {
        [
            ("Mindestüberdeckung", "m", self.ueberdeckung.as_ref()),
            ("Mindestgefälle", "%", self.gefaelle.as_ref()),
            ("Mindestabstand", "m", self.abstand.as_ref()),
            ("Schutzraum je Seite", "m", self.schutzraum.as_ref()),
        ]
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Leitung {
    #[serde(default)]
    pub name: String,
    pub sparte: Sparte,
    pub zustand: Zustand,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub betreiber: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub baustoff: String,
    /// Durchmesser in m.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aussen: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub innen: Option<f64>,
    /// Beleg der Lage im Grundriss.
    pub lage: Beleg,
    pub punkte: Vec<Punkt>,
    #[serde(default)]
    pub vorgaben: Vorgaben,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub graben: Option<Graben>,
    /// Leitungen mit demselben Namen liegen in einem Graben.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub trasse: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Schacht {
    #[serde(default)]
    pub name: String,
    pub sparte: Sparte,
    pub zustand: Zustand,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub betreiber: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub baustoff: String,
    pub ort: Pt,
    pub lage: Beleg,
    /// Außendurchmesser in m.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub durchmesser: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deckel: Option<Kote>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sohle: Option<Kote>,
}

/// Angeforderte Ortung. Sie bleibt stehen, bis eine Messung eingetragen ist.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Ortung {
    pub leitung: u32,
    pub ort: Pt,
    pub grund: String,
    /// Datum der Anforderung als JJJJ-MM-TT.
    pub angefordert: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Aussenleitungen {
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub leitungen: BTreeMap<u32, Leitung>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub schaechte: BTreeMap<u32, Schacht>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub ortungen: BTreeMap<u32, Ortung>,
    /// Zuletzt vergebene Nummern für Leitungen, Schächte und Ortungen. Eine
    /// Kennung kommt nach dem Entfernen nicht wieder.
    vergeben: [u32; 3],
}

/// Leitung oder Schacht. In Aufträgen steht die Kennung, etwa „AL-01“.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub(crate) enum Teil {
    Leitung(u32),
    Schacht(u32),
}
impl Teil {
    pub fn kennung(self) -> String {
        match self {
            Self::Leitung(i) => format!("AL-{i:02}"),
            Self::Schacht(i) => format!("AS-{i:02}"),
        }
    }
}
impl From<Teil> for String {
    fn from(t: Teil) -> Self {
        t.kennung()
    }
}
impl TryFrom<String> for Teil {
    type Error = String;
    fn try_from(t: String) -> R<Self> {
        let nr = |rest: &str| rest.parse::<u32>().ok().filter(|n| *n > 0);
        match t.split_once('-') {
            Some(("AL", n)) => nr(n).map(Self::Leitung),
            Some(("AS", n)) => nr(n).map(Self::Schacht),
            _ => None,
        }
        .ok_or_else(|| format!("„{t}“ ist keine Kennung. Leitungen heißen AL-01, Schächte AS-01."))
    }
}

fn text_ok(t: &str, max: usize) -> bool {
    t.chars().count() <= max && !t.chars().any(char::is_control)
}
fn mass(v: Option<f64>, lo: f64, hi: f64, was: &str) -> R<()> {
    match v {
        Some(v) if !(lo..=hi).contains(&v) => {
            Err(format!("{was} zwischen {} und {} angeben.", zahl(lo, 2), zahl(hi, 2)))
        }
        _ => Ok(()),
    }
}
impl Beleg {
    fn pruefe(&self, was: &str) -> R<()> {
        quelle_ok(&self.quelle, was)?;
        mass(self.genauigkeit, 0., 20., &format!("{was} · Genauigkeit in m"))
    }
}
fn quelle_ok(q: &Quelle, was: &str) -> R<()> {
    let da = |t: &str, max: usize| !t.trim().is_empty() && text_ok(t, max);
    if !da(&q.titel, 80) || !da(&q.stand, 40) || !text_ok(&q.fundstelle, 60) {
        return Err(format!("{was} · Quelle und deren Stand angeben."));
    }
    Ok(())
}
impl Kote {
    fn pruefe(&self, was: &str) -> R<()> {
        mass(Some(self.z), -500., 9000., &format!("{was} · Absolute Höhe in m"))?;
        self.beleg.pruefe(was)
    }
}
fn ort_ok(p: Pt, was: &str) -> R<()> {
    if p.x.is_finite() && p.y.is_finite() && p.x.abs() <= 10_000. && p.y.abs() <= 10_000. {
        Ok(())
    } else {
        Err(format!("{was} · Lage in Metern prüfen."))
    }
}

impl Leitung {
    /// Angezeigter Name, ohne eigenen Namen die Sparte.
    pub fn name(&self) -> &str {
        let n = self.name.trim();
        if n.is_empty() { self.sparte.titel() } else { n }
    }
    /// Im Boden vorhanden, auch wenn nicht mehr in Betrieb.
    pub fn vorhanden(&self) -> bool {
        self.zustand != Zustand::Geplant
    }
    fn pruefe(&self, was: &str) -> R<()> {
        for t in [&self.name, &self.betreiber, &self.baustoff, &self.trasse] {
            if !text_ok(t, 80) {
                return Err(format!("{was} · Texte auf 80 Zeichen kürzen."));
            }
        }
        if !(2..=MAX_PUNKTE).contains(&self.punkte.len()) {
            return Err(format!("{was} · Mindestens zwei Punkte setzen, höchstens {MAX_PUNKTE}."));
        }
        mass(self.aussen, 0.005, 5., &format!("{was} · Außendurchmesser in m"))?;
        mass(self.innen, 0.003, 5., &format!("{was} · Innendurchmesser in m"))?;
        if let (Some(a), Some(i)) = (self.aussen, self.innen) {
            if i > a {
                return Err(format!("{was} · Der Innendurchmesser ist größer als der Außendurchmesser."));
            }
        }
        self.lage.pruefe(&format!("{was} · Lage"))?;
        for (i, p) in self.punkte.iter().enumerate() {
            let was = format!("{was} · Punkt {}", i + 1);
            ort_ok(p.ort, &was)?;
            if let Some(h) = &p.hoehe {
                h.pruefe(&was)?;
            }
            if let Some(b) = &p.lage {
                b.pruefe(&was)?;
            }
        }
        for (name, einheit, a) in self.vorgaben.liste() {
            let Some(a) = a else { continue };
            let was = format!("{was} · {name}");
            mass(Some(a.wert), 0., 20., &format!("{was} in {einheit}"))?;
            quelle_ok(&a.quelle, &was)?;
        }
        if let Some(g) = &self.graben {
            mass(Some(g.breite), 0.1, 10., &format!("{was} · Grabenbreite in m"))?;
            mass(Some(g.bettung), 0., 2., &format!("{was} · Bettung in m"))?;
        }
        Ok(())
    }
}
impl Schacht {
    pub fn name(&self) -> &str {
        let n = self.name.trim();
        if n.is_empty() { "Schacht" } else { n }
    }
    fn pruefe(&self, was: &str) -> R<()> {
        for t in [&self.name, &self.betreiber, &self.baustoff] {
            if !text_ok(t, 80) {
                return Err(format!("{was} · Texte auf 80 Zeichen kürzen."));
            }
        }
        ort_ok(self.ort, was)?;
        self.lage.pruefe(&format!("{was} · Lage"))?;
        mass(self.durchmesser, 0.1, 10., &format!("{was} · Durchmesser in m"))?;
        for (name, k) in [("Deckel", &self.deckel), ("Sohle", &self.sohle)] {
            if let Some(k) = k {
                k.pruefe(&format!("{was} · {name}"))?;
            }
        }
        if let (Some(d), Some(s)) = (&self.deckel, &self.sohle) {
            if d.z <= s.z {
                return Err(format!("{was} · Der Deckel liegt nicht über der Sohle."));
            }
        }
        Ok(())
    }
    pub fn tiefe(&self) -> Option<f64> {
        Some(self.deckel.as_ref()?.z - self.sohle.as_ref()?.z)
    }
}

impl Aussenleitungen {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
    /// Ohne Leitungen und Schächte gibt es nichts zu zeigen und zu prüfen.
    pub fn leer(&self) -> bool {
        self.leitungen.is_empty() && self.schaechte.is_empty()
    }
    pub(crate) fn pruefe(&self) -> R<()> {
        if self.leitungen.len() > MAX_LEITUNGEN || self.schaechte.len() > MAX_LEITUNGEN || self.ortungen.len() > 500 {
            return Err(format!("Höchstens {MAX_LEITUNGEN} Leitungen und Schächte im Außenbereich."));
        }
        let hoechste = [
            self.leitungen.keys().next_back(),
            self.schaechte.keys().next_back(),
            self.ortungen.keys().next_back(),
        ];
        if hoechste.iter().zip(self.vergeben).any(|(k, v)| k.is_some_and(|k| *k > v)) {
            return Err("Außenleitungen · Die Zählung der Kennungen passt nicht zum Bestand.".into());
        }
        for (id, s) in &self.schaechte {
            s.pruefe(&Teil::Schacht(*id).kennung())?;
        }
        let mut graeben: BTreeMap<&str, u32> = BTreeMap::new();
        for (id, l) in &self.leitungen {
            let was = Teil::Leitung(*id).kennung();
            l.pruefe(&was)?;
            for p in &l.punkte {
                if let Some(Anschluss::Schacht(s)) = &p.an {
                    if !self.schaechte.contains_key(s) {
                        return Err(format!("{was} · {} gibt es nicht.", Teil::Schacht(*s).kennung()));
                    }
                }
            }
            let trasse = l.trasse.trim();
            if l.graben.is_some() && !trasse.is_empty() {
                if let Some(a) = graeben.insert(trasse, *id) {
                    return Err(format!(
                        "Trasse „{trasse}“ · Der Graben steht schon bei {}. Er gehört zu genau einer Leitung, sonst zählt der Aushub doppelt.",
                        Teil::Leitung(a).kennung()
                    ));
                }
            }
        }
        for o in self.ortungen.values() {
            if !self.leitungen.contains_key(&o.leitung) {
                return Err("Ortung ohne Leitung.".into());
            }
            ort_ok(o.ort, "Ortung")?;
            if !text_ok(&o.grund, 200) || !datum_ok(&o.angefordert) {
                return Err("Ortung · Grund und Datum als JJJJ-MM-TT angeben.".into());
            }
        }
        Ok(())
    }
    pub fn titel(&self, t: Teil) -> String {
        let name = match t {
            Teil::Leitung(i) => self.leitungen.get(&i).map(Leitung::name),
            Teil::Schacht(i) => self.schaechte.get(&i).map(Schacht::name),
        };
        format!("{} · {}", t.kennung(), name.unwrap_or("fehlt"))
    }
    pub fn liste(&self) -> Vec<Teil> {
        let l = self.leitungen.keys().map(|i| Teil::Leitung(*i));
        l.chain(self.schaechte.keys().map(|i| Teil::Schacht(*i))).collect()
    }
}

/// Datum als JJJJ-MM-TT.
fn datum_ok(t: &str) -> bool {
    let b = t.as_bytes();
    let zahl = |r: std::ops::Range<usize>| t.get(r).and_then(|t| t.parse::<u32>().ok());
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && zahl(0..4).is_some_and(|j| j > 1800)
        && zahl(5..7).is_some_and(|m| (1..=12).contains(&m))
        && zahl(8..10).is_some_and(|d| (1..=31).contains(&d))
}
