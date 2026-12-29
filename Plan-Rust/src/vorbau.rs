//! BIM-38 · Vordächer und Wintergärten an einer Wand.
//!
//! Beide beziehen sich auf die Außenseite einer Wand. Das Vordach ist ein
//! eigenes Bauteil mit Gefälle, Tragart und Entwässerung. Der Wintergarten
//! besteht aus drei gewöhnlichen Wänden mit Fenstern, einer Bodenplatte und
//! einem Glasdach. Breite, Tiefe und Traufe stehen nur in den Wänden. Wer
//! eine Wand verschiebt, ändert damit auch Glasdach, Platte und Raum.
//!
//! [`auswerten`] prüft jedes Bauteil gegen den aktuellen Plan und liefert
//! Körper und Mengen für alle Ansichten. Glasdächer und Lichtbänder im Dach
//! gehören zu [`crate::dacheinbau`]. Die Sprossenteilung in [`glas`] ist für
//! alle gleich.
//!
//! Das Tragwerk erhält Lage und belegte Eigenlast. Bemessen wird hier nichts.
//! Geändert wird nur über [`Vorgang`].
use crate::dacheinbau::{beleg, komma, mm, text, zahl, Produkt, Stueck};
use crate::detail::Book;
use crate::kern::{Doc, Item, Kind, Pt};
use crate::oeffnung::Wandseite;
use crate::solar::Wert;
use glas::{Glasmengen, Verglasung};
use serde::{Deserialize, Serialize};

mod ansicht;
mod dachlage; // BIM-47
mod fachauftrag;
mod fenster;
mod geometrie;
pub(crate) mod glas;
mod huelle;
pub(crate) mod mengen; // KOS-02
mod nachfuehren;
#[cfg(test)]
pub(crate) mod tests;
mod vorgang;

pub(crate) use ansicht::{ansicht, drucken, flaechen, schnitt};
pub(crate) use dachlage::{dachhinweis, ist_vorbauwand, ohne_vorbau};
pub(crate) use fachauftrag::FACHAUFTRAG;
pub(crate) use fenster::Editor;
pub(crate) use geometrie::{auswerten, regenflaechen, Art, Stand, Werte};
pub(crate) use huelle::{raumformen, Raumform};
pub(crate) use mengen::{lasten, tabelle};
pub(crate) use nachfuehren::nachfuehren;
pub(crate) use vorgang::{Vorgang, Wechsel, Wintergartenangabe};

type R<T> = Result<T, String>;

/// So viele Vorbauten nimmt ein Projekt auf.
const HOECHSTENS: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Eindeckung {
    Glas,
    Blech,
    Holz,
    Beton,
}
impl Eindeckung {
    pub const ALLE: [Self; 4] = [Self::Glas, Self::Blech, Self::Holz, Self::Beton];
    pub fn titel(self) -> &'static str {
        match self {
            Self::Glas => "Glas",
            Self::Blech => "Blech",
            Self::Holz => "Holz",
            Self::Beton => "Beton",
        }
    }
}

/// Wie ein Vordach gehalten wird. Bemessen wird das im Tragwerk.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "art", deny_unknown_fields)]
pub(crate) enum Tragart {
    Auskragend {},
    /// Zugstangen von der Wand zur Vorderkante.
    Abgehaengt {
        stangen: usize,
        /// Höhe der Befestigung an der Wand über dem Fußboden.
        hoehe: f64,
    },
    /// Stützen unter der Vorderkante. Sie stehen als Stützen im Tragwerk.
    Stuetzen {
        anzahl: usize,
        /// Kennung aus der Typliste der Stützen.
        typ: String,
        /// Vergibt das Programm.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        ids: Vec<u32>,
    },
}
impl Tragart {
    pub fn titel(&self) -> String {
        match self {
            Self::Auskragend {} => "Auskragend".into(),
            Self::Abgehaengt { stangen, hoehe } => {
                format!("Abgehängt an {stangen} Zugstangen, Befestigung auf {} m", zahl(*hoehe, 2))
            }
            Self::Stuetzen { anzahl, typ, .. } => {
                let typ = crate::stuetze::typ(typ).map_or_else(|| typ.clone(), |t| t.titel());
                format!("Auf {anzahl} Stützen · {typ}")
            }
        }
    }
    pub fn stuetzen(&self) -> &[u32] {
        match self {
            Self::Stuetzen { ids, .. } => ids,
            _ => &[],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Traufart {
    Rinne,
    Tropfkante,
}
impl Traufart {
    pub fn titel(self) -> &'static str {
        match self {
            Self::Rinne => "Rinne",
            Self::Tropfkante => "Tropfkante",
        }
    }
}
/// Ende der Traufe in Richtung der Bezugswand, von A nach B.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Ende {
    Anfang,
    Ende,
}
impl Ende {
    pub fn titel(self) -> &'static str {
        match self {
            Self::Anfang => "am Anfang",
            Self::Ende => "am Ende",
        }
    }
}
/// Wohin das Regenwasser an der tiefen Kante läuft.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Entwaesserung {
    pub art: Traufart,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fallrohr: Option<Ende>,
}
impl Entwaesserung {
    fn pruefe(&self) -> R<()> {
        if self.art == Traufart::Tropfkante && self.fallrohr.is_some() {
            return Err("Ein Fallrohr braucht eine Rinne.".into());
        }
        Ok(())
    }
    pub fn text(&self) -> String {
        match self.fallrohr {
            Some(e) => format!("{} mit Fallrohr {}", self.art.titel(), e.titel()),
            None => self.art.titel().into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Vordach {
    pub id: String,
    pub name: String,
    /// Bezugswand und Seite, an der das Vordach sitzt.
    pub wand: u32,
    pub seite: Wandseite,
    /// Mitte ab dem Anfang der Wandachse.
    pub mitte: f64,
    pub breite: f64,
    /// Waagerecht ab der Außenseite der Wand.
    pub ausladung: f64,
    /// Unterkante am Anschluss über dem Fußboden des Geschosses.
    pub anschluss: f64,
    /// Gefälle nach außen in Grad.
    pub neigung: f64,
    /// Dicke des Dachs senkrecht zur Fläche.
    pub dicke: f64,
    pub eindeckung: Eindeckung,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verglasung: Option<Verglasung>,
    pub tragart: Tragart,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entwaesserung: Option<Entwaesserung>,
    /// Eigenlast in kN je m² Dachfläche.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eigenlast: Option<Wert>,
}
impl Vordach {
    /// Länge in der Dachfläche.
    pub fn laenge(&self) -> f64 {
        self.ausladung / self.neigung.to_radians().cos()
    }
    pub fn pruefe(&self) -> R<()> {
        kopf(&self.id, &self.name)?;
        let was = self.name.trim();
        let mit = |e: String| format!("{was} · {e}");
        for (v, min, max, name) in [
            (self.breite, 0.3, 40., "Breite"),
            (self.ausladung, 0.2, 10., "Ausladung"),
            (self.anschluss, 1.8, 30., "Höhe des Anschlusses"),
            (self.dicke, 0.01, 0.6, "Dicke"),
        ] {
            meter(v, min, max, name).map_err(mit)?;
        }
        if !self.mitte.is_finite() {
            return Err(mit("Die Lage an der Wand ist ungültig.".into()));
        }
        if !(0. ..=45.).contains(&self.neigung) {
            return Err(mit("Gefälle von 0 bis 45° eingeben.".into()));
        }
        match (&self.verglasung, self.eindeckung) {
            (Some(v), Eindeckung::Glas) => v.pruefe(self.breite, self.laenge()).map_err(mit)?,
            (Some(_), _) => return Err(mit("Eine Sprossenteilung gibt es nur bei Glas.".into())),
            _ => {}
        }
        match &self.tragart {
            Tragart::Auskragend {} => {}
            Tragart::Abgehaengt { stangen, hoehe } => {
                if !(1..=20).contains(stangen) {
                    return Err(mit("1 bis 20 Zugstangen eingeben.".into()));
                }
                meter(*hoehe, 1.8, 32., "Höhe der Befestigung").map_err(mit)?;
                if *hoehe < self.anschluss + self.dicke {
                    return Err(mit("Die Zugstangen setzen unter dem Vordach an. Befestigung höher legen.".into()));
                }
            }
            Tragart::Stuetzen { anzahl, typ, .. } => {
                if !(1..=20).contains(anzahl) {
                    return Err(mit("1 bis 20 Stützen eingeben.".into()));
                }
                if crate::stuetze::typ(typ).is_none_or(|t| t.art != crate::stuetze::Art::Stuetze) {
                    return Err(mit("Diesen Stützentyp gibt es nicht.".into()));
                }
            }
        }
        if let Some(e) = &self.entwaesserung {
            e.pruefe().map_err(mit)?;
        }
        eigenlast(&self.eigenlast, was)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Wintergarten {
    pub id: String,
    pub name: String,
    /// Bezugswand am Haus und Seite, an der der Wintergarten steht.
    pub wand: u32,
    pub seite: Wandseite,
    /// Seitenwand am Anfang der Bezugswand, Vorderwand, Seitenwand am Ende.
    pub waende: [u32; 3],
    /// Kennung der Bodenplatte unter den Baukörpern.
    pub platte: String,
    /// Unterkante des Glasdachs am Haus über dem Fußboden.
    pub anschluss: f64,
    /// Höhe der Profile senkrecht zum Glas.
    pub dicke: f64,
    pub dach: Verglasung,
    /// Ansichtsbreite des Rahmens in den Giebeldreiecken.
    pub giebelrand: f64,
    /// Offen, solange nichts festgelegt ist.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beheizt: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entwaesserung: Option<Entwaesserung>,
    /// Hersteller und Kennwerte der Dachverglasung.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub produkt: Option<Produkt>,
    /// Eigenlast des Glasdachs in kN je m² Dachfläche.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eigenlast: Option<Wert>,
}
impl Wintergarten {
    pub fn pruefe(&self) -> R<()> {
        kopf(&self.id, &self.name)?;
        let was = self.name.trim();
        let mit = |e: String| format!("{was} · {e}");
        meter(self.anschluss, 1.8, 30., "Höhe des Anschlusses").map_err(mit)?;
        meter(self.dicke, 0.01, 0.6, "Höhe der Dachprofile").map_err(mit)?;
        meter(self.giebelrand, 0.01, 0.3, "Rahmenbreite der Giebel").map_err(mit)?;
        let [a, b, c] = self.waende;
        if a == b || b == c || a == c || self.waende.contains(&self.wand) {
            return Err(mit("Die Wände sind mehrfach zugeordnet.".into()));
        }
        if let Some(e) = &self.entwaesserung {
            e.pruefe().map_err(mit)?;
        }
        if let Some(p) = &self.produkt {
            p.pruefe(was)?;
        }
        eigenlast(&self.eigenlast, was)
    }
    pub fn waermetext(beheizt: Option<bool>) -> &'static str {
        match beheizt {
            Some(true) => "beheizt",
            Some(false) => "unbeheizt",
            None => "noch offen",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Vorbauten {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub vordaecher: Vec<Vordach>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wintergaerten: Vec<Wintergarten>,
}
impl Vorbauten {
    pub fn is_empty(&self) -> bool {
        self.vordaecher.is_empty() && self.wintergaerten.is_empty()
    }
    pub fn vordach(&self, id: &str) -> Option<&Vordach> {
        self.vordaecher.iter().find(|v| v.id == id)
    }
    pub fn wintergarten(&self, id: &str) -> Option<&Wintergarten> {
        self.wintergaerten.iter().find(|w| w.id == id)
    }
    /// Unabhängig vom Plan. Ob Wand und Maße noch passen, sagt [`auswerten`].
    pub fn pruefe(&self) -> R<()> {
        if self.vordaecher.len() + self.wintergaerten.len() > HOECHSTENS {
            return Err(format!("Bis zu {HOECHSTENS} Vordächer und Wintergärten je Projekt."));
        }
        let mut ids: Vec<&str> = Vec::new();
        let kennungen = self.vordaecher.iter().map(|v| &v.id).chain(self.wintergaerten.iter().map(|w| &w.id));
        for id in kennungen {
            if ids.contains(&id.as_str()) {
                return Err("Vordächer und Wintergärten brauchen eindeutige Kennungen.".into());
            }
            ids.push(id);
        }
        self.vordaecher.iter().try_for_each(Vordach::pruefe)?;
        self.wintergaerten.iter().try_for_each(Wintergarten::pruefe)
    }
}

fn kopf(id: &str, name: &str) -> R<()> {
    let gut = (3..=60).contains(&id.len()) && id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-');
    if !gut {
        return Err("Vorbau · Die Kennung ist ungültig.".into());
    }
    // Der Name steht auch im Raumbuch und an der Bodenplatte.
    text(name, 40, "Der Name")
}
fn meter(v: f64, min: f64, max: f64, name: &str) -> R<()> {
    if (min..=max).contains(&v) {
        Ok(())
    } else {
        Err(format!("{name} von {} bis {} m eingeben.", komma(min), komma(max)))
    }
}
fn eigenlast(w: &Option<Wert>, was: &str) -> R<()> {
    let Some(w) = w else { return Ok(()) };
    if !(0.01..=30.).contains(&w.wert) {
        return Err(format!("{was} · Eigenlast von 0,01 bis 30 kN/m² eingeben."));
    }
    beleg(&w.beleg, &format!("{was} · Eigenlast"))
}
