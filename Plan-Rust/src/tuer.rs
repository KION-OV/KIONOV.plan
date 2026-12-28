//! BIM-39 · Türen und Tore. Ergänzt die Ausstattung einer Tür (BIM-14) um
//! Angaben mit Quelle, etwa Beschlag, Schließung, Brand-, Rauch- und
//! Schallschutz oder Antrieb, und um den Raumbedarf von Toren und in der Wand
//! laufenden Schiebetüren.
//!
//! Der Raumbedarf wird bei jedem Lesen mit dem Modell verglichen
//! ([`pruefung::pruefe`]). Zu wenig Platz sperrt keinen Entwurf, sondern
//! erscheint als Hinweis mit vorhandenem Maß, gebrauchtem Maß und Abhilfe.
//! Die Tür- und Fensterliste ([`liste`]) folgt immer dem aktuellen Modell.
//!
//! Alle Maße in Metern. Vorgaben der Bauarten sind Beispielwerte ohne
//! Herstellerbezug und nennen das als Quelle.
use crate::kern::{Item, Kind};
use crate::oeffnung::{self, Ausstattung, Fluegelart, Richtung};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub(crate) mod ansicht;
pub(crate) mod bedienung;
mod fachauftrag;
pub(crate) mod liste;
pub(crate) mod pruefung;
#[cfg(test)]
pub(crate) mod tests;

pub(crate) use fachauftrag::FACHAUFTRAG;

type R<T> = Result<T, String>;

/// Quelle der Vorgaben. Vor einer Bestellung ersetzt sie der Beleg des Herstellers.
pub(crate) const BEISPIEL: &str = "Beispielwert ohne Herstellerbezug";
/// Längster Text einer Angabe oder Quelle.
const LAENGE: usize = 160;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Angabenart {
    Beschlag,
    Schliessung,
    Feuerschutz,
    Rauchschutz,
    Schallschutz,
    Antrieb,
    Verglasung,
}
impl Angabenart {
    pub const ALLE: [Self; 7] = [
        Self::Beschlag,
        Self::Schliessung,
        Self::Feuerschutz,
        Self::Rauchschutz,
        Self::Schallschutz,
        Self::Antrieb,
        Self::Verglasung,
    ];
    pub fn titel(self) -> &'static str {
        match self {
            Self::Beschlag => "Beschlag",
            Self::Schliessung => "Schließung",
            Self::Feuerschutz => "Feuerschutz",
            Self::Rauchschutz => "Rauchschutz",
            Self::Schallschutz => "Schallschutz",
            Self::Antrieb => "Antrieb",
            Self::Verglasung => "Verglasung",
        }
    }
    /// Name der Eigenschaft im IFC-Export.
    pub fn ifc(self) -> &'static str {
        match self {
            Self::Beschlag => "Hardware",
            Self::Schliessung => "Locking",
            Self::Feuerschutz => "FireRating",
            Self::Rauchschutz => "SmokeControl",
            Self::Schallschutz => "AcousticRating",
            Self::Antrieb => "Operator",
            Self::Verglasung => "Glazing",
        }
    }
    /// Beispiel für das leere Eingabefeld.
    pub fn beispiel(self) -> &'static str {
        match self {
            Self::Beschlag => "Drückergarnitur Edelstahl",
            Self::Schliessung => "Profilzylinder, Schließgruppe 2",
            Self::Feuerschutz => "EI2 30-C5",
            Self::Rauchschutz => "S200",
            Self::Schallschutz => "Rw 32 dB",
            Self::Antrieb => "Elektrisch, Handsender",
            Self::Verglasung => "VSG 10 mm",
        }
    }
}

/// Eine Angabe mit ihrer Quelle.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Angabe {
    pub wert: String,
    pub quelle: String,
}
impl Angabe {
    pub(crate) fn pruefe(&self, name: &str) -> R<()> {
        text(&self.wert).map_err(|e| format!("{name}: Der Wert {e}"))?;
        text(&self.quelle).map_err(|e| format!("{name}: Die Quelle {e}"))
    }
}
fn text(t: &str) -> R<()> {
    if t.trim().is_empty() {
        return Err("fehlt.".into());
    }
    if t.chars().count() > LAENGE || t.chars().any(char::is_control) {
        return Err(format!("hat höchstens {LAENGE} Zeichen ohne Zeilenumbruch."));
    }
    Ok(())
}

/// Platz, den ein Tor oder eine in der Wand laufende Tür braucht. Bei Toren
/// gilt `sturz` über der Rohbauöffnung, `seite` je Seite neben ihr und
/// `tiefe` als Zuschlag zur Torhöhe für den Einlauf unter der Decke, beim
/// Rolltor als Tiefe des Kastens. Bei der in der Wand laufenden Tür ist
/// `seite` der Zuschlag zur Flügelbreite und `tiefe` die kleinste Wanddicke.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Raumbedarf {
    pub sturz: f64,
    pub seite: f64,
    pub tiefe: f64,
    pub quelle: String,
}
impl Raumbedarf {
    fn pruefe(&self) -> R<()> {
        for (name, v, bis) in [("Sturz", self.sturz, 2.), ("Seite", self.seite, 2.), ("Tiefe", self.tiefe, 5.)] {
            if !v.is_finite() || !(0. ..=bis).contains(&v) {
                return Err(format!("Raumbedarf, {name}: Das Maß liegt zwischen 0 und {bis:.0} m."));
            }
        }
        text(&self.quelle).map_err(|e| format!("Raumbedarf: Die Quelle {e}"))
    }
}

/// Ergänzende Angaben einer Tür oder eines Fensters.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Tuerangaben {
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub angaben: BTreeMap<Angabenart, Angabe>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raumbedarf: Option<Raumbedarf>,
}
impl Tuerangaben {
    pub fn is_empty(&self) -> bool {
        self.angaben.is_empty() && self.raumbedarf.is_none()
    }
    pub(crate) fn wert(&self, art: Angabenart) -> Option<&str> {
        self.angaben.get(&art).map(|a| a.wert.as_str())
    }
    pub(crate) fn pruefe(&self, a: &Ausstattung) -> R<()> {
        for (art, x) in &self.angaben {
            x.pruefe(art.titel())?;
        }
        if let Some(r) = &self.raumbedarf {
            r.pruefe()?;
            if besonders(a).is_none_or(|f| raumbedarf(f).is_none()) {
                return Err("Ein Raumbedarf gehört zu einem Tor oder zu einer in der Wand laufenden Schiebetür.".into());
            }
        }
        Ok(())
    }
}

/// Vorgabe für den Raumbedarf einer Flügelart.
pub(crate) fn raumbedarf(art: Fluegelart) -> Option<Raumbedarf> {
    let [sturz, seite, tiefe] = match art {
        Fluegelart::Sektional => [0.2, 0.1, 0.5],
        Fluegelart::Roll => [0.35, 0.12, 0.35],
        Fluegelart::Schwing => [0.05, 0.05, 0.15],
        Fluegelart::Tasche => [0., 0.05, 0.1],
        _ => return None,
    };
    Some(Raumbedarf { sturz, seite, tiefe, quelle: BEISPIEL.into() })
}

/// Flügelart, die eine Bauart von einer gewöhnlichen Tür unterscheidet.
pub(crate) fn besonders(a: &Ausstattung) -> Option<Fluegelart> {
    a.fluegel.iter().map(|f| f.art).find(|a| a.nur_tuer())
}

/// Tor dieser Ausstattung.
pub(crate) fn tor(a: &Ausstattung) -> Option<Fluegelart> {
    besonders(a).filter(|f| f.tor())
}

/// Eine Tür mit gläsernem Blatt.
pub(crate) fn glasblatt(a: &Ausstattung) -> bool {
    a.vorlage == "tuer_glas"
}

/// Anschlag in Worten für Liste und Eigenschaften.
pub(crate) fn anschlagtext(item: &Item, wand: &Item, a: &Ausstattung) -> String {
    let (band, richtung) = oeffnung::anschlag(item, wand, a);
    let seite =
        a.fluegel.iter().find(|f| f.art.nur_tuer() || f.art.schiebt()).map_or("links", |f| f.band.titel());
    if item.kind == Kind::Door {
        let wo = if richtung == Richtung::Aussen { "außen" } else { "innen" };
        return match besonders(a) {
            Some(Fluegelart::Sektional) => format!("läuft {wo} unter die Decke"),
            Some(Fluegelart::Roll) => format!("rollt {wo} über dem Sturz auf"),
            Some(Fluegelart::Schwing) => format!("schwingt {wo} unter die Decke"),
            Some(Fluegelart::Pendel) => "schlägt nach beiden Seiten".into(),
            Some(Fluegelart::Falt) => format!("faltet {seite} · {}", richtung.titel()),
            Some(Fluegelart::Tasche) => format!("läuft {seite} in die Wand"),
            _ if a.schiebt() => format!("schiebt {seite} vor der Wand"),
            _ => format!("DIN {} · {}", band.titel(), richtung.titel()),
        };
    }
    if a.fluegel.iter().all(|f| f.art == Fluegelart::Fest) {
        "fest".into()
    } else if a.schiebt() {
        format!("schiebt {seite}")
    } else {
        format!("{} · {}", band.titel(), richtung.titel())
    }
}
