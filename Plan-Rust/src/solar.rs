//! BIM-22 · Solaranlage auf dem Dach.
//!
//! Modulfelder liegen auf einer Dachfläche des Dachmodells (BIM-13), auf
//! geneigten Dächern parallel zur Fläche, auf Flachdächern aufgeständert.
//! Gespeichert werden Angaben und Belegung. Ob ein Modul am aktuellen Dach
//! noch passt, prüft [`auswerten`] jedes Mal neu.
//!
//! Moduldaten, Massen, Randabstände und Brandschutzabstände brauchen eine
//! Quelle. Fehlendes bleibt als offen erkennbar. [`schatten`] prüft die
//! Besonnung geometrisch, [`strang`] die Stränge am Wechselrichter. Erträge
//! rechnet BUILDINGPHYSICS, Nachweise führt das Tragwerk. Geändert werden die
//! Angaben nur über [`Vorgang`].
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

mod ansicht;
mod belegung;
mod fachauftrag;
mod fenster;
mod flaeche;
mod last;
mod schatten;
mod strang;
#[cfg(test)]
pub(crate) mod tests;
mod uebergabe;
mod vorgang;

pub(crate) use ansicht::{eigenlasten, flaechen, modulkoerper, tabelle};
pub(crate) use belegung::{auswerten, pruefhinweis, Auswertung, Feldstand};
pub(crate) use fachauftrag::FACHAUFTRAG;
pub(crate) use fenster::Editor;
pub(crate) use last::tragwerkslasten;
pub(crate) use strang::{tabelle as strangtabelle, Strang, Strom, Temperatur, Wechselrichter};
pub(crate) use uebergabe::uebergabe;
pub(crate) use vorgang::{Vorgang, Wechsel};

type R<T> = Result<T, String>;

/// Bis zu dieser Neigung werden Module aufgeständert, darüber liegen sie
/// parallel. Dieselbe Grenze trennt im Dachmodell flache von geneigten Dächern.
pub(crate) const FLACH_BIS: f64 = 5.;
/// Mehr Module nimmt ein Feld nicht auf.
pub(crate) const MODULE_MAX: usize = 5000;
/// Fallbeschleunigung in m/s² für die Eigenlast aus der Masse.
const G: f64 = 9.81;

/// Herkunft einer Angabe. Beide Teile sind Pflicht.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Beleg {
    /// Datenblatt, Regelwerk oder Festlegung.
    pub quelle: String,
    /// Ausgabe, Datum oder Version der Quelle.
    pub stand: String,
}
impl Beleg {
    fn pruefe(&self, was: &str) -> R<()> {
        text(&self.quelle, 120, &format!("{was} · Quelle"))?;
        text(&self.stand, 60, &format!("{was} · Stand der Quelle"))
    }
    pub fn text(&self) -> String {
        format!("{} · {}", self.quelle.trim(), self.stand.trim())
    }
}

/// Belegter Einzelwert.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Wert {
    pub wert: f64,
    pub beleg: Beleg,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Art {
    #[default]
    Photovoltaik,
    Solarthermie,
}
impl Art {
    pub const ALLE: [Self; 2] = [Self::Photovoltaik, Self::Solarthermie];
    pub fn titel(self) -> &'static str {
        match self {
            Self::Photovoltaik => "Photovoltaik",
            Self::Solarthermie => "Solarthermie",
        }
    }
    pub fn kurz(self) -> &'static str {
        match self {
            Self::Photovoltaik => "PV",
            Self::Solarthermie => "ST",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Format {
    /// Die lange Seite läuft die Dachneigung hinauf.
    #[default]
    Hoch,
    /// Die lange Seite liegt waagerecht.
    Quer,
}
impl Format {
    pub const ALLE: [Self; 2] = [Self::Hoch, Self::Quer];
    pub fn titel(self) -> &'static str {
        match self {
            Self::Hoch => "Hochformat",
            Self::Quer => "Querformat",
        }
    }
}

/// Modul oder Kollektor nach Datenblatt. Eine Quelle gilt für alle Werte.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Modul {
    pub id: String,
    pub name: String,
    pub art: Art,
    /// Kurze Seite in Millimetern.
    pub breite: f64,
    /// Lange Seite in Millimetern.
    pub laenge: f64,
    /// Rahmendicke in Millimetern. Ohne Angabe bleibt sie offen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dicke: Option<f64>,
    /// Nennleistung in Watt, nur bei Photovoltaik.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leistung: Option<f64>,
    /// Masse in Kilogramm. Beim Kollektor mit Füllung.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub masse: Option<f64>,
    /// Aperturfläche in m², nur beim Kollektor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub apertur: Option<f64>,
    /// Elektrische Kennwerte für die Strangauslegung, nur bei Photovoltaik.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strom: Option<Strom>,
    pub beleg: Beleg,
}
impl Modul {
    fn pruefe(&self) -> R<()> {
        kennung(&self.id, "Modul")?;
        text(&self.name, 60, "Name des Moduls")?;
        let was = self.name.trim();
        bereich(self.breite, 200., 3000., was, "Breite", "mm")?;
        bereich(self.laenge, 200., 6000., was, "Länge", "mm")?;
        if self.breite > self.laenge {
            return Err(format!("{was} · Die Breite ist die kurze Seite. Breite und Länge tauschen."));
        }
        if let Some(d) = self.dicke {
            bereich(d, 1., 300., was, "Dicke", "mm")?;
        }
        if let Some(l) = self.leistung {
            if self.art == Art::Solarthermie {
                return Err(format!(
                    "{was} · Eine Nennleistung in Watt gibt es nur bei Photovoltaik. Kollektoren rechnet BUILDINGPHYSICS."
                ));
            }
            bereich(l, 1., 2000., was, "Nennleistung", "W")?;
        }
        if let Some(m) = self.masse {
            bereich(m, 0.1, 500., was, "Masse", "kg")?;
        }
        if let Some(a) = self.apertur {
            if self.art == Art::Photovoltaik {
                return Err(format!("{was} · Eine Aperturfläche gibt es nur beim Kollektor."));
            }
            bereich(a, 0.01, self.flaeche(), was, "Aperturfläche", "m²")?;
        }
        if let Some(s) = &self.strom {
            if self.art == Art::Solarthermie {
                return Err(format!("{was} · Elektrische Kennwerte gibt es nur bei Photovoltaik."));
            }
            s.pruefe(was)?;
        }
        self.beleg.pruefe(was)
    }
    /// Kantenlängen in Metern: entlang der Reihe und quer dazu.
    pub fn mass(&self, f: Format) -> (f64, f64) {
        let (b, l) = (self.breite / 1000., self.laenge / 1000.);
        match f {
            Format::Hoch => (b, l),
            Format::Quer => (l, b),
        }
    }
    pub fn flaeche(&self) -> f64 {
        self.breite * self.laenge / 1e6
    }
}

/// Lage der Module zur Dachfläche.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "art", deny_unknown_fields)]
pub(crate) enum Aufstellung {
    Dachparallel {},
    Aufgestaendert {
        /// Modulneigung gegen die Waagerechte in Grad.
        neigung: f64,
        /// Blickrichtung im Planblatt in Grad, ab oben im Uhrzeigersinn.
        ausrichtung: f64,
        /// Sonnenhöhe in Grad, bei der die nächste Reihe noch ganz besonnt ist.
        sonnenhoehe: f64,
    },
    /// Doppelreihen Rücken an Rücken. Die erste Reihe blickt in Richtung
    /// `ausrichtung`, die zweite genau entgegengesetzt.
    OstWest {
        neigung: f64,
        ausrichtung: f64,
        /// Abstand der beiden Oberkanten in Millimetern.
        spalt: f64,
        /// Freie Gasse zwischen zwei Doppelreihen in Metern.
        gasse: f64,
    },
}

/// Freizuhaltende Abstände in Metern, in der Dachfläche gemessen.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Abstand {
    /// Zu Traufe, Ortgang, First, Grat, Kehle, Dachrand und Attika.
    pub rand: f64,
    /// Zu Gauben und Abläufen.
    pub hindernis: f64,
    pub beleg: Beleg,
}

/// Umrisskante eines Dachteils, gezählt ab 0 wie im Dachmodell.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Dachkante {
    pub teil: usize,
    pub kante: usize,
}
impl Dachkante {
    pub fn name(self) -> String {
        format!("Teil {} · Kante {}", self.teil + 1, self.kante + 1)
    }
}

/// Brandschutzabstand zu gewählten Dachkanten, etwa zur Brandwand. Null
/// bedeutet, dass laut Quelle keiner nötig ist.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Brandschutz {
    /// Waagerecht ab der Außenwandflucht in Metern.
    pub abstand: f64,
    pub kanten: Vec<Dachkante>,
    pub beleg: Beleg,
}

/// Alles, was die Belegung eines Felds bestimmt.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Angabe {
    pub dach: String,
    /// Dachfläche nach Dachteil und Traufkante.
    pub teil: usize,
    pub kante: usize,
    pub modul: String,
    pub format: Format,
    /// Fuge zwischen zwei Modulen in Millimetern.
    pub fuge: f64,
    pub aufstellung: Aufstellung,
    pub abstand: Abstand,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brandschutz: Option<Brandschutz>,
    /// Masse der Unterkonstruktion je Modul in Kilogramm, samt Ballast.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unterbau: Option<Wert>,
}
impl Angabe {
    fn pruefe(&self, was: &str) -> R<()> {
        kennung(&self.dach, was)?;
        kennung(&self.modul, was)?;
        if self.teil > 63 || self.kante > 63 {
            return Err(format!("{was} · Die Dachfläche ist ungültig."));
        }
        bereich(self.fuge, 0., 500., was, "Fuge", "mm")?;
        if let Aufstellung::Aufgestaendert { neigung, ausrichtung, sonnenhoehe } = self.aufstellung {
            bereich(neigung, 1., 80., was, "Modulneigung", "°")?;
            bereich(ausrichtung, 0., 360., was, "Ausrichtung im Plan", "°")?;
            bereich(sonnenhoehe, 1., 89., was, "Sonnenhöhe", "°")?;
        }
        if let Aufstellung::OstWest { neigung, ausrichtung, spalt, gasse } = self.aufstellung {
            bereich(neigung, 1., 80., was, "Modulneigung", "°")?;
            bereich(ausrichtung, 0., 360., was, "Ausrichtung im Plan", "°")?;
            bereich(spalt, 0., 2000., was, "Abstand der Oberkanten", "mm")?;
            bereich(gasse, 0., 50., was, "Gasse", "m")?;
        }
        bereich(self.abstand.rand, 0., 20., was, "Randabstand", "m")?;
        bereich(self.abstand.hindernis, 0., 20., was, "Abstand zu Hindernissen", "m")?;
        self.abstand.beleg.pruefe(&format!("{was} · Abstände"))?;
        if let Some(b) = &self.brandschutz {
            bereich(b.abstand, 0., 50., was, "Brandschutzabstand", "m")?;
            if b.abstand > 0. && b.kanten.is_empty() {
                return Err(format!("{was} · Für den Brandschutzabstand mindestens eine Dachkante wählen."));
            }
            if b.kanten.len() > 64 || b.kanten.iter().collect::<BTreeSet<_>>().len() != b.kanten.len() {
                return Err(format!("{was} · Dachkanten sind doppelt oder zu zahlreich."));
            }
            b.beleg.pruefe(&format!("{was} · Brandschutz"))?;
        }
        if let Some(u) = &self.unterbau {
            bereich(u.wert, 0., 2000., was, "Masse der Unterkonstruktion", "kg")?;
            u.beleg.pruefe(&format!("{was} · Unterkonstruktion"))?;
        }
        Ok(())
    }
}

/// Modulfeld auf einer Dachfläche. Jeder Platz ist Spalte und Reihe im Raster
/// ab `ursprung`, gemessen im Achsenkreuz der Dachfläche.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Feld {
    pub id: String,
    pub name: String,
    pub angabe: Angabe,
    pub ursprung: [f64; 2],
    pub plaetze: Vec<[u32; 2]>,
}

/// Gespeicherte Angaben zur Solaranlage.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Solaranlage {
    /// Zählt jede übernommene Änderung der Angaben.
    pub revision: u32,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub module: Vec<Modul>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub felder: Vec<Feld>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub wechselrichter: Vec<Wechselrichter>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub straenge: Vec<Strang>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperatur: Option<Temperatur>,
}
impl Solaranlage {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
    pub fn modul(&self, id: &str) -> Option<&Modul> {
        self.module.iter().find(|m| m.id == id)
    }
    pub fn feld(&self, id: &str) -> Option<&Feld> {
        self.felder.iter().find(|f| f.id == id)
    }
    /// Prüft die Angaben für sich. Ein fehlendes Dach blockiert das Projekt
    /// nicht, es erscheint als Befund der Auswertung.
    pub fn pruefe(&self) -> R<()> {
        if self.module.len() > 100 || self.felder.len() > 200 {
            return Err("Höchstens 100 Module und 200 Modulfelder je Projekt.".into());
        }
        let mut ids = BTreeSet::new();
        for m in &self.module {
            m.pruefe()?;
            if !ids.insert(&m.id) {
                return Err(format!("{} · Die Kennung ist doppelt.", m.name));
            }
        }
        for f in &self.felder {
            kennung(&f.id, "Modulfeld")?;
            text(&f.name, 60, "Name des Modulfelds")?;
            f.angabe.pruefe(f.name.trim())?;
            if !ids.insert(&f.id) {
                return Err(format!("{} · Die Kennung ist doppelt.", f.name));
            }
            if self.modul(&f.angabe.modul).is_none() {
                return Err(format!("{} · Das Modul fehlt.", f.name));
            }
            if f.plaetze.is_empty() || f.plaetze.len() > MODULE_MAX {
                return Err(format!("{} · 1 bis {MODULE_MAX} Module je Feld.", f.name));
            }
            if !f.ursprung.iter().all(|v| v.is_finite() && v.abs() < 1e5)
                || f.plaetze.iter().flatten().any(|v| *v > 20_000)
                || f.plaetze.iter().collect::<BTreeSet<_>>().len() != f.plaetze.len()
            {
                return Err(format!("{} · Die Belegung ist ungültig.", f.name));
            }
        }
        strang::pruefe(self, ids)
    }
}

fn text(t: &str, max: usize, was: &str) -> R<()> {
    if t.trim().is_empty() {
        return Err(format!("{was} fehlt."));
    }
    if t.chars().count() > max || t.chars().any(char::is_control) {
        return Err(format!("{was} ist zu lang oder enthält Steuerzeichen."));
    }
    Ok(())
}
fn kennung(id: &str, was: &str) -> R<()> {
    let gut = (1..=72).contains(&id.len()) && id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-');
    if gut {
        Ok(())
    } else {
        Err(format!("{was} · Die Kennung ist ungültig."))
    }
}
fn bereich(v: f64, min: f64, max: f64, was: &str, name: &str, einheit: &str) -> R<()> {
    if (min..=max).contains(&v) {
        Ok(())
    } else {
        Err(format!("{was} · {name} von {} bis {} {einheit} eingeben.", komma(min), komma(max)))
    }
}
/// Zahl in deutscher Schreibweise mit fester Stellenzahl.
fn zahl(v: f64, stellen: usize) -> String {
    let t = format!("{v:.stellen$}").replace('.', ",");
    // Gerundet null bleibt ohne Vorzeichen.
    match t.strip_prefix('-') {
        Some(r) if r.chars().all(|c| c == '0' || c == ',') => r.to_owned(),
        _ => t,
    }
}
/// Zahl ohne überflüssige Nachkommastellen.
fn komma(v: f64) -> String {
    v.to_string().replace('.', ",")
}
