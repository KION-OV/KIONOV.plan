//! BIM-32 · Balkone, Loggien und Terrassen als eigenes Bauteil.
//!
//! Ein Balkon ist eine Betonplatte mit Umriss und Gefälle, darauf Abdichtung
//! und Belag, dazu Geländer, Entwässerung und Angaben zur Lagerung. Der
//! Anschluss an Wand und Decke folgt aus der Lage: Wo der Umriss an einer
//! Wandaußenseite liegt, bleibt das Geländer frei, und eine auskragende Platte
//! führt durch Randdämmung und Randputz bis an die Rohdecke.
//!
//! Grundriss, Schnitt, Ansicht, 3D, Mengen und IFC lesen dieselben Körper.
//! Fehlende Angaben bleiben offen und stehen in den [`befund`]en. Lasten sind
//! Eingaben mit Quelle für das Tragwerk, hier wird nichts bemessen. Maße in
//! Metern. Das Modul enthält keine Normwerte.
use crate::detail::Book;
use crate::kern::Pt;
use crate::platte::decke::werkzeug::ausrichten;
use crate::stuetze::Hoehen;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

mod anschluss;
mod ansicht;
mod auftrag;
mod befund;
mod fachauftrag;
mod fenster;
mod koerper;
mod mengen;
#[cfg(test)]
pub(crate) mod tests;

pub(crate) use anschluss::{rand_oeffnen, strecken};
pub(crate) use ansicht::{ansicht, drucken, flaechen, rechtecke, schnitt, spanne};
pub(crate) use auftrag::Auftrag;
pub(crate) use befund::befunde;
pub(crate) use fachauftrag::FACHAUFTRAG;
pub(crate) use fenster::{Editor, Einstieg};
pub(crate) use koerper::{alle, bauteil, Koerper, Teil};
pub(crate) use mengen::{lastzeilen, tabelle};

type R<T> = Result<T, String>;

/// Rechengenauigkeit für Längen.
const EPS: f64 = 1e-9;
/// Kleinste Fläche in m², die als Überschneidung zählt.
const EPS_FLAECHE: f64 = 1e-4;
/// Dünnste Stelle der Platte. Fängt Tippfehler ab und ist keine Anforderung.
const MIN_PLATTE: f64 = 0.05;

use crate::erschliessung::zahl;

/// Kennung in Aufträgen, etwa „BK-01“.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Kennung(pub u32);
impl Kennung {
    pub fn text(self) -> String {
        format!("BK-{:02}", self.0)
    }
}
impl From<Kennung> for String {
    fn from(k: Kennung) -> Self {
        k.text()
    }
}
impl TryFrom<String> for Kennung {
    type Error = String;
    fn try_from(t: String) -> R<Self> {
        t.strip_prefix("BK-")
            .and_then(|x| x.parse::<u32>().ok())
            .filter(|n| *n > 0)
            .map(Self)
            .ok_or_else(|| format!("„{t}“ ist keine Kennung eines Balkons (BK-01)."))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Art {
    #[default]
    Balkon,
    Loggia,
    Terrasse,
}
impl Art {
    pub const ALLE: [Self; 3] = [Self::Balkon, Self::Loggia, Self::Terrasse];
    pub fn titel(self) -> &'static str {
        match self {
            Self::Balkon => "Balkon",
            Self::Loggia => "Loggia",
            Self::Terrasse => "Terrasse",
        }
    }
}

/// Wie die Platte getragen wird. Eine Angabe für das Tragwerk, kein Nachweis.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Lagerung {
    /// An die Geschossdecke angeschlossen.
    Auskragend,
    Stuetzen,
    Erdreich,
}
impl Lagerung {
    pub const ALLE: [Self; 3] = [Self::Auskragend, Self::Stuetzen, Self::Erdreich];
    pub fn titel(self) -> &'static str {
        match self {
            Self::Auskragend => "auskragend von der Decke",
            Self::Stuetzen => "auf Stützen",
            Self::Erdreich => "auf dem Erdreich",
        }
    }
}

/// Gefälle der Oberseite. Die höchste Stelle liegt der Kante gegenüber.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gefaelle {
    pub prozent: f64,
    /// Kante des Umrisses, zu der das Wasser läuft, ab 0 gezählt.
    pub nach: usize,
}

/// Abdichtung oder Belag. Ohne Angabe am Balkon ist die Lage offen.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "art", deny_unknown_fields)]
pub enum Lage {
    /// Ausdrücklich nicht vorgesehen.
    Keine,
    Schicht {
        stoff: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        dicke: Option<f64>,
    },
}
impl Lage {
    pub fn dicke(&self) -> Option<f64> {
        match self {
            Self::Keine => None,
            Self::Schicht { dicke, .. } => *dicke,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "art", deny_unknown_fields)]
pub enum Gelaender {
    Keins,
    /// An allen Kanten, die an keiner Wand liegen. `ohne` nennt Kanten, die
    /// offen bleiben, etwa vor einer Treppe.
    Gelaender {
        /// Über der Oberkante des Belags.
        hoehe: f64,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        ohne: Vec<usize>,
    },
}
impl Gelaender {
    pub fn hoehe(&self) -> Option<f64> {
        match self {
            Self::Keins => None,
            Self::Gelaender { hoehe, .. } => Some(*hoehe),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Wasserweg {
    Rinne,
    Ablauf,
    /// Frei über die Kante.
    Kante,
}
impl Wasserweg {
    pub const ALLE: [Self; 3] = [Self::Rinne, Self::Ablauf, Self::Kante];
    pub fn titel(self) -> &'static str {
        match self {
            Self::Rinne => "Rinne",
            Self::Ablauf => "Ablauf",
            Self::Kante => "frei über die Kante",
        }
    }
}
/// Entwässerung als Angabe, ohne Rechnung.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entwaesserung {
    pub weg: Wasserweg,
    /// Wohin das Wasser läuft, etwa „Fallrohr Süd“.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub ziel: String,
}

/// Lastangaben für das Tragwerk mit Quelle.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lasten {
    /// In kN/m².
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nutzlast: Option<f64>,
    /// Abdichtung, Belag und Unterkonstruktion in kN/m².
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ausbaulast: Option<f64>,
    /// Waagrecht am Geländer in kN/m.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub holmlast: Option<f64>,
    pub quelle: String,
    pub stand: String,
}

/// Alles, was Hand oder Agent zu einem Balkon eingibt.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Angabe {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    pub art: Art,
    /// Geschoss, von dem man hinaustritt.
    pub ebene: usize,
    pub umriss: Vec<Pt>,
    /// Höchste Stelle der Nutzfläche über dem Fertigfußboden, darunter negativ.
    pub oberkante: f64,
    /// Betonplatte an ihrer höchsten Stelle. Die Unterseite ist waagrecht.
    pub dicke: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gefaelle: Option<Gefaelle>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub abdichtung: Option<Lage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub belag: Option<Lage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gelaender: Option<Gelaender>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lagerung: Option<Lagerung>,
    /// Dicke der thermischen Trennung in der Dämmebene.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trennung: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entwaesserung: Option<Entwaesserung>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lasten: Option<Lasten>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Balkon {
    pub id: u32,
    pub angabe: Angabe,
}
impl Balkon {
    pub fn kennung(&self) -> Kennung {
        Kennung(self.id)
    }
    /// „BK-01 · Balkon Süd“.
    pub fn titel(&self) -> String {
        match self.angabe.name.trim() {
            "" => self.kennung().text(),
            n => format!("{} · {n}", self.kennung().text()),
        }
    }
}

/// Eingabe im zulässigen Zahlenbereich. Die Schranken fangen Tippfehler ab
/// und sind keine Anforderung.
fn mass(v: f64, von: f64, bis: f64, was: &str, einheit: &str) -> R<()> {
    if v.is_finite() && (von..=bis).contains(&v) {
        return Ok(());
    }
    let kurz = |v: f64| format!("{v}").replace('.', ",").replace('-', "−");
    Err(format!("{was} liegt zwischen {} und {} {einheit}.", kurz(von), kurz(bis)))
}
fn text(t: &str, max: usize, was: &str) -> R<()> {
    if t.chars().count() > max || t.chars().any(char::is_control) {
        return Err(format!("{was} hat höchstens {max} Zeichen."));
    }
    Ok(())
}

impl Angabe {
    /// Name ohne Leerraum, Umriss linksherum. Die Kantennummern wandern mit.
    pub(crate) fn geordnet(&self) -> Self {
        let mut a = self.clone();
        a.name = a.name.trim().into();
        let n = a.umriss.len();
        let neu = ausrichten(a.umriss.clone());
        if neu != a.umriss {
            // Umgekehrte Reihenfolge: Kante i liegt danach an n − 2 − i.
            let um = |i: usize| if i < n { (2 * n - 2 - i) % n } else { i };
            if let Some(g) = &mut a.gefaelle {
                g.nach = um(g.nach);
            }
            if let Some(Gelaender::Gelaender { ohne, .. }) = &mut a.gelaender {
                ohne.iter_mut().for_each(|i| *i = um(*i));
            }
            a.umriss = neu;
        }
        if let Some(Gelaender::Gelaender { ohne, .. }) = &mut a.gelaender {
            ohne.sort_unstable();
            ohne.dedup();
        }
        a
    }
    pub fn flaeche(&self) -> f64 {
        crate::platte::flaeche(&self.umriss)
    }
    /// REG-04: Wo Rinne oder Ablauf das Wasser abgeben. Eine genaue Lage gibt
    /// es am Balkon nicht. Es gilt die Mitte der tiefen Kante, sonst die Mitte
    /// der Eckpunkte. Über die Kante läuft das Wasser frei ab.
    pub(crate) fn ablaufort(&self) -> Option<Pt> {
        let weg = self.entwaesserung.as_ref()?.weg;
        match (weg, &self.gefaelle) {
            (Wasserweg::Kante, _) => None,
            (Wasserweg::Rinne, Some(g)) => {
                let (a, b) = self.kante(g.nach);
                Some((a + b) * 0.5)
            }
            _ => {
                let n = self.umriss.len().max(1) as f64;
                Some(self.umriss.iter().fold(Pt::default(), |s, &p| s + p) * (1. / n))
            }
        }
    }
    pub(crate) fn kante(&self, i: usize) -> (Pt, Pt) {
        let n = self.umriss.len();
        (self.umriss[i % n], self.umriss[(i + 1) % n])
    }
    /// Lage der Kante im Plan, y zeigt nach unten.
    pub(crate) fn kantenname(&self, i: usize) -> String {
        let n = |i: usize| koerper::aussen(self.kante(i));
        let a = n(i);
        let lage = match (a.x, a.y) {
            (_, y) if y < -0.99 => "oben",
            (_, y) if y > 0.99 => "unten",
            (x, _) if x < -0.99 => "links",
            (x, _) if x > 0.99 => "rechts",
            _ => return format!("Kante {}", i + 1),
        };
        if (0..self.umriss.len()).filter(|k| n(*k).dist(a) < 0.02).count() > 1 {
            format!("{lage} (Kante {})", i + 1)
        } else {
            lage.into()
        }
    }

    /// Prüfung ohne Bezug auf Wände und Decken. Ob die Lage zum Modell passt,
    /// sagen die Befunde.
    pub(crate) fn pruefe(&self, geschosse: usize) -> R<()> {
        text(&self.name, 60, "Der Name")?;
        if self.ebene >= geschosse {
            return Err(format!("Geschoss {} gibt es nicht.", self.ebene + 1));
        }
        crate::platte::pruefe(&self.umriss)?;
        if self.flaeche() < 0.05 {
            return Err("Der Umriss ist kleiner als 0,05 m².".into());
        }
        let n = self.umriss.len();
        mass(self.oberkante, -3., 3., "Die Oberkante", "m")?;
        mass(self.dicke, MIN_PLATTE, 2., "Die Plattendicke", "m")?;
        if let Some(g) = &self.gefaelle {
            mass(g.prozent, 0., 20., "Das Gefälle", "%")?;
            if g.nach >= n {
                return Err("Diese Gefällekante gibt es am Umriss nicht.".into());
            }
        }
        for (lage, was) in [(&self.abdichtung, "Abdichtung"), (&self.belag, "Belag")] {
            if let Some(Lage::Schicht { stoff, dicke }) = lage {
                if stoff.trim().is_empty() {
                    return Err(format!("{was}: Baustoff eingeben."));
                }
                text(stoff, 80, &format!("{was}: Der Baustoff"))?;
                if let Some(d) = dicke {
                    mass(*d, 0.0005, 0.5, &format!("{was}: Die Dicke"), "m")?;
                }
            }
        }
        if let Some(Gelaender::Gelaender { hoehe, ohne }) = &self.gelaender {
            mass(*hoehe, 0.3, 3., "Die Geländerhöhe", "m")?;
            if ohne.iter().any(|i| *i >= n) {
                return Err("Eine Kante ohne Geländer gibt es am Umriss nicht.".into());
            }
        }
        if let Some(t) = self.trennung {
            mass(t, 0.01, 0.5, "Die thermische Trennung", "m")?;
            if self.lagerung != Some(Lagerung::Auskragend) {
                return Err("Eine thermische Trennung gehört zu einer Platte, die von der Decke auskragt.".into());
            }
        }
        if let Some(e) = &self.entwaesserung {
            text(&e.ziel, 80, "Das Ziel der Entwässerung")?;
        }
        if let Some(l) = &self.lasten {
            let werte = [
                (l.nutzlast, 50., "Die Nutzlast", "kN/m²"),
                (l.ausbaulast, 50., "Die Ausbaulast", "kN/m²"),
                (l.holmlast, 20., "Die Holmlast", "kN/m"),
            ];
            if werte.iter().all(|w| w.0.is_none()) {
                return Err("Mindestens eine Last eingeben oder die Lastangaben weglassen.".into());
            }
            for (v, bis, was, einheit) in werte {
                if let Some(v) = v {
                    mass(v, 0., bis, was, einheit)?;
                }
            }
            for (t, was) in [(&l.quelle, "Quelle der Lasten"), (&l.stand, "Stand der Quelle")] {
                if t.trim().is_empty() {
                    return Err(format!("{was} eingeben."));
                }
                text(t, 192, was)?;
            }
        }
        let duennste = self.dicke - self.absenkung();
        if duennste < MIN_PLATTE - EPS {
            return Err(format!(
                "Mit diesem Gefälle bleiben an der dünnsten Stelle {} m Beton. Die Platte dicker oder das Gefälle kleiner wählen.",
                zahl(duennste, 3).replace('-', "−")
            ));
        }
        Ok(())
    }
}

/// Alle Balkone, Loggien und Terrassen des Projekts.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Balkone {
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub liste: BTreeMap<u32, Balkon>,
}
impl Balkone {
    pub fn is_empty(&self) -> bool {
        self.liste.is_empty()
    }
    pub fn auf(&self, ebene: usize) -> impl Iterator<Item = &Balkon> {
        self.liste.values().filter(move |b| b.angabe.ebene == ebene)
    }
    /// Prüfung beim Öffnen und nach jeder Projektänderung.
    pub fn pruefe(&self, geschosse: usize) -> R<()> {
        if self.liste.len() > 1024 {
            return Err("Mehr als 1024 Balkone im Projekt.".into());
        }
        for (id, b) in &self.liste {
            if *id != b.id || *id == 0 {
                return Err("Kennung eines Balkons passt nicht.".into());
            }
            b.angabe.pruefe(geschosse).map_err(|e| format!("{}: {e}", b.titel()))?;
        }
        Ok(())
    }
    /// Folgt einer neuen Geschossordnung. `positionen` nennt je bisherigem
    /// Geschoss das neue, `None` für ein gelöschtes.
    pub(crate) fn umordnen(book: &mut Book, positionen: &[Option<usize>]) -> Vec<String> {
        let mut hinweise = Vec::new();
        book.balkone.liste.retain(|_, b| match positionen.get(b.angabe.ebene).copied().flatten() {
            Some(neu) => {
                b.angabe.ebene = neu;
                true
            }
            None => {
                hinweise.push(format!("{} entfällt mit dem Geschoss", b.titel()));
                false
            }
        });
        hinweise
    }
}
