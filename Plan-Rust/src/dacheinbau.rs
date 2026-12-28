//! BIM-24 · Dachfenster, Lichtkuppeln, Dachausstiege und Durchdringungen.
//! BIM-38 · Glasdächer und Lichtbänder mit Sprossenteilung.
//!
//! Ein Einbau sitzt mit seiner Mitte fest im Grundriss und gehört zu einer
//! Fläche des Dachmodells (BIM-13). Seine Öffnung steht als Aussparung im
//! Dachkörper. 3D, Schnitt, Mengen und IFC lesen sie dort. Ändert sich das
//! Dach, bleibt der Einbau an seiner Stelle. [`auswerten`] prüft ihn jedes Mal
//! neu gegen das aktuelle Dach. Passt er nicht mehr, ist er ungültig, zeigt
//! den Grund und schneidet keine Öffnung.
//!
//! Mindestabstand, Hersteller und Kennwerte sind Angaben mit Quelle. Fehlendes
//! bleibt offen. Nachweise zu Wärme, Schall, Brand und Tragwerk gehören nicht
//! hierher. Geändert wird nur über [`Vorgang`].
use crate::detail::Book;
use crate::kern::Pt;
use crate::vorbau::glas::Verglasung; // BIM-38
use serde::{Deserialize, Serialize};

mod ansicht;
mod fachauftrag;
mod fenster;
mod koerper;
pub(crate) mod platte;
mod pruefung;
#[cfg(test)]
pub(crate) mod tests;
mod vorgang;

pub(crate) use crate::solar::Beleg;
pub(crate) use ansicht::{berichtszeilen, flaechen, schnitt, tabelle};
pub(crate) use fachauftrag::FACHAUFTRAG;
pub(crate) use fenster::Editor;
pub(crate) use koerper::{koerper, oeffnungskoerper, Farbe, Stueck}; // Stueck: BIM-37, BIM-38
pub(crate) use pruefung::{abzug, auswerten, oeffnen, pruefhinweis, umrisse, Stand, Umriss};
pub(crate) use pruefung::leer; // BIM-37
pub(crate) use vorgang::{Vorgang, Wechsel};

type R<T> = Result<T, String>;

/// Bis zu dieser Neigung sitzt ein Einbau auf einem Aufsatzkranz, darüber als
/// Dachfenster in der Fläche. Dieselbe Grenze trennt im Dachmodell flache von
/// geneigten Dächern.
pub(crate) const FLACH_BIS: f64 = 5.;
/// So viele Einbauten nimmt ein Dach auf.
pub(crate) const JE_DACH: usize = 64;
/// Ecken eines runden Einbaus.
const ECKEN: usize = 24;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Art {
    #[default]
    Dachfenster,
    Lichtkuppel,
    Dachausstieg,
    Luefter,
    Kamin,
    /// BIM-38: Verglastes Band auf einem Aufsatzkranz im Flachdach.
    Lichtband,
    /// BIM-38: Verglaste Fläche im geneigten Dach.
    Glasdach,
}
impl Art {
    pub const ALLE: [Self; 7] = [
        Self::Dachfenster,
        Self::Glasdach,
        Self::Lichtkuppel,
        Self::Lichtband,
        Self::Dachausstieg,
        Self::Luefter,
        Self::Kamin,
    ];
    pub fn titel(self) -> &'static str {
        match self {
            Self::Dachfenster => "Dachfenster",
            Self::Lichtkuppel => "Lichtkuppel",
            Self::Dachausstieg => "Dachausstieg",
            Self::Luefter => "Lüfter",
            Self::Kamin => "Kamin",
            Self::Lichtband => "Lichtband",
            Self::Glasdach => "Glasdach",
        }
    }
    /// BIM-38: Verglasung mit Randprofil und Sprossen.
    pub fn verglast(self) -> bool {
        matches!(self, Self::Lichtband | Self::Glasdach)
    }
    /// Durchdringungen stehen lotrecht. Ihre Maße gelten waagerecht.
    pub fn lotrecht(self) -> bool {
        matches!(self, Self::Luefter | Self::Kamin)
    }
    /// Passt die Art zu dieser Dachneigung?
    pub fn passt(self, neigung: f64) -> bool {
        match self {
            Self::Dachfenster | Self::Glasdach => neigung > FLACH_BIS,
            Self::Lichtkuppel | Self::Dachausstieg | Self::Lichtband => neigung <= FLACH_BIS,
            Self::Luefter | Self::Kamin => true,
        }
    }
    /// Runde Dachfenster in der geneigten Fläche sind nicht vorgesehen.
    pub fn rund(self) -> bool {
        matches!(self, Self::Lichtkuppel | Self::Luefter | Self::Kamin)
    }
    pub fn hoehenname(self) -> &'static str {
        match self {
            Self::Dachfenster => "Höhe des Aufkeilrahmens",
            Self::Glasdach => "Höhe des Randprofils",
            Self::Lichtkuppel | Self::Dachausstieg | Self::Lichtband => "Höhe des Aufsatzkranzes",
            Self::Luefter | Self::Kamin => "Höhe über der Dachfläche",
        }
    }
    pub fn oeffnungen(self) -> &'static [Oeffnung] {
        match self {
            Self::Dachfenster => &[Oeffnung::Fest, Oeffnung::Schwing, Oeffnung::Klapp, Oeffnung::KlappSchwing],
            Self::Lichtkuppel => &[Oeffnung::Fest, Oeffnung::Aufstellbar],
            Self::Dachausstieg => &[Oeffnung::Klapp, Oeffnung::Aufstellbar],
            // Lüftungsflügel von Lichtband und Glasdach stehen bei der Verglasung.
            Self::Luefter | Self::Kamin | Self::Lichtband | Self::Glasdach => &[],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Oeffnung {
    Fest,
    Schwing,
    Klapp,
    KlappSchwing,
    Aufstellbar,
}
impl Oeffnung {
    pub fn titel(self) -> &'static str {
        match self {
            Self::Fest => "Fest verglast",
            Self::Schwing => "Schwingflügel",
            Self::Klapp => "Klappflügel",
            Self::KlappSchwing => "Klapp-Schwingflügel",
            Self::Aufstellbar => "Aufstellbar",
        }
    }
}

/// Dachfläche nach Dachteil und Traufkante, wie im Dachmodell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Bezug {
    pub teil: usize,
    pub kante: usize,
}

/// Verlangter Abstand zu Dachlinien, Gauben, Abläufen und anderen Einbauten.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Mindestabstand {
    /// In Metern, in der Dachfläche gemessen.
    pub meter: f64,
    pub beleg: Beleg,
}

/// Hersteller und Kennwerte. Eine Quelle gilt für alle Werte.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Produkt {
    pub hersteller: String,
    pub bezeichnung: String,
    /// Wärmedurchgangskoeffizient in W/(m²K).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub u_wert: Option<f64>,
    /// Gesamtenergiedurchlassgrad, 0 bis 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub g_wert: Option<f64>,
    /// Bewertetes Schalldämmmaß in dB.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schall: Option<f64>,
    pub beleg: Beleg,
}
impl Produkt {
    pub fn pruefe(&self, was: &str) -> R<()> {
        text(&self.hersteller, 60, &format!("{was} · Hersteller"))?;
        text(&self.bezeichnung, 80, &format!("{was} · Produktbezeichnung"))?;
        for (v, min, max, name) in [
            (self.u_wert, 0.1, 10., "U-Wert"),
            (self.g_wert, 0., 1., "g-Wert"),
            (self.schall, 1., 90., "Schalldämmmaß"),
        ] {
            if v.is_some_and(|v| !(min..=max).contains(&v)) {
                return Err(format!("{was} · {name} von {} bis {} eingeben.", komma(min), komma(max)));
            }
        }
        beleg(&self.beleg, &format!("{was} · Produktdaten"))
    }
    /// Kennwerte in Textform, ohne Quelle.
    pub fn text(&self) -> String {
        let mut t = format!("{} {}", self.hersteller.trim(), self.bezeichnung.trim());
        for (name, wert, einheit) in [
            ("U-Wert", self.u_wert, " W/(m²K)"),
            ("g-Wert", self.g_wert, ""),
            ("Schalldämmmaß", self.schall, " dB"),
        ] {
            if let Some(v) = wert {
                t += &format!(" · {name} {}{einheit}", komma(v));
            }
        }
        t
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Einbau {
    pub id: String,
    pub name: String,
    pub art: Art,
    /// Kennung des Dachs.
    pub dach: String,
    /// Fläche, in der die Mitte zuletzt lag. Bestimmt das Programm.
    #[serde(default)]
    pub flaeche: Bezug,
    /// Mitte im Grundriss.
    pub ort: Pt,
    /// Maß entlang der Traufe, bei runden Einbauten der Durchmesser.
    pub breite: f64,
    /// Maß bergauf in der Dachfläche, bei Durchdringungen waagerecht.
    pub laenge: f64,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub rund: bool,
    /// Aufkeilrahmen oder Aufsatzkranz über der Dachfläche, bei
    /// Durchdringungen die Oberkante lotrecht über der Mitte.
    pub hoehe: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub oeffnung: Option<Oeffnung>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub abstand: Option<Mindestabstand>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub produkt: Option<Produkt>,
    /// BIM-38: Sprossenteilung von Lichtband und Glasdach.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verglasung: Option<Verglasung>,
}
impl Einbau {
    pub fn pruefe(&self) -> R<()> {
        // Mit „-o“ wird daraus die Kennung der Öffnung.
        let gut = (3..=60).contains(&self.id.len())
            && self.id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-');
        if !gut {
            return Err("Einbau · Die Kennung ist ungültig.".into());
        }
        text(&self.name, 60, "Name des Einbaus")?;
        let was = self.name.trim();
        if !(self.ort.x.abs() < 1e5 && self.ort.y.abs() < 1e5) {
            return Err(format!("{was} · Die Lage im Grundriss ist ungültig."));
        }
        let meter = |v: f64, min: f64, max: f64, name: &str| {
            if (min..=max).contains(&v) {
                Ok(())
            } else {
                Err(format!("{was} · {name} von {} bis {} mm eingeben.", komma(min * 1000.), komma(max * 1000.)))
            }
        };
        let (klein, hoch) = if self.art.lotrecht() { (0.05, 15.) } else { (0.2, 1.5) };
        // Glasdach und Lichtband laufen über mehrere Felder.
        let gross = if self.art.verglast() { 40. } else { 6. };
        meter(self.breite, klein, gross, if self.rund { "Durchmesser" } else { "Breite" })?;
        meter(self.laenge, klein, gross, "Länge")?;
        meter(self.hoehe, 0., hoch, self.art.hoehenname())?;
        if self.rund && !self.art.rund() {
            return Err(format!("{was} · {} gibt es hier nur rechteckig.", self.art.titel()));
        }
        if self.rund && self.breite != self.laenge {
            return Err(format!("{was} · Ein runder Einbau hat nur einen Durchmesser."));
        }
        if let Some(o) = self.oeffnung.filter(|o| !self.art.oeffnungen().contains(o)) {
            return Err(format!("{was} · „{}“ passt nicht zu {}.", o.titel(), self.art.titel()));
        }
        if let Some(v) = &self.verglasung {
            if !self.art.verglast() {
                return Err(format!("{was} · Eine Sprossenteilung gibt es nur bei Lichtband und Glasdach."));
            }
            v.pruefe(self.breite, self.laenge).map_err(|e| format!("{was} · {e}"))?;
        }
        if let Some(a) = &self.abstand {
            meter(a.meter, 0., 10., "Mindestabstand")?;
            beleg(&a.beleg, &format!("{was} · Mindestabstand"))?;
        }
        if let Some(p) = &self.produkt {
            p.pruefe(was)?;
            for (v, name) in [(p.u_wert, "U-Wert"), (p.g_wert, "g-Wert"), (p.schall, "Schalldämmmaß")] {
                if v.is_some() && self.art.lotrecht() {
                    return Err(format!("{was} · {name} gibt es nur bei Fenster, Kuppel und Ausstieg."));
                }
            }
        }
        Ok(())
    }
    /// Kennung der Öffnung im Dachkörper.
    pub fn oeffnung_id(&self) -> String {
        format!("{}-o", self.id)
    }
    pub fn masstext(&self) -> String {
        if self.rund {
            format!("Ø {} mm", komma(mm(self.breite)))
        } else {
            format!("{} × {} mm", komma(mm(self.breite)), komma(mm(self.laenge)))
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Dacheinbauten {
    #[serde(default)]
    pub liste: Vec<Einbau>,
}
impl Dacheinbauten {
    pub fn is_empty(&self) -> bool {
        self.liste.is_empty()
    }
    pub fn einbau(&self, id: &str) -> Option<&Einbau> {
        self.liste.iter().find(|e| e.id == id)
    }
    pub fn pruefe(&self) -> R<()> {
        for (i, e) in self.liste.iter().enumerate() {
            e.pruefe()?;
            if self.liste[..i].iter().any(|x| x.id == e.id) {
                return Err("Dacheinbauten brauchen eindeutige Kennungen.".into());
            }
            if self.liste[..i].iter().filter(|x| x.dach == e.dach).count() >= JE_DACH {
                return Err(format!("Bis zu {JE_DACH} Einbauten je Dach."));
            }
        }
        Ok(())
    }
}

pub(crate) fn text(t: &str, max: usize, was: &str) -> R<()> {
    if t.trim().is_empty() {
        return Err(format!("{was} fehlt."));
    }
    if t.chars().count() > max || t.chars().any(char::is_control) {
        return Err(format!("{was} ist zu lang oder enthält Steuerzeichen."));
    }
    Ok(())
}
pub(crate) fn beleg(b: &Beleg, was: &str) -> R<()> {
    text(&b.quelle, 120, &format!("{was} · Quelle"))?;
    text(&b.stand, 60, &format!("{was} · Stand der Quelle"))
}
/// Zahl in deutscher Schreibweise mit fester Stellenzahl.
pub(crate) fn zahl(v: f64, stellen: usize) -> String {
    format!("{v:.stellen$}").replace('.', ",")
}
/// Zahl ohne überflüssige Nachkommastellen.
pub(crate) fn komma(v: f64) -> String {
    v.to_string().replace('.', ",")
}
/// Meter in Millimetern, ohne Rechenrest hinter dem Zehntel.
pub(crate) fn mm(v: f64) -> f64 {
    (v * 10_000.).round() / 10.
}
