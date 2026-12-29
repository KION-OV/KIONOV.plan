//! BIM-37 · Keller: Bauwerksabdichtung, Drainage und Lichtschächte.
//!
//! Gespeichert werden nur Angaben. Flächen, Höhen und Lage folgen in
//! [`stand`] aus Außenwänden, Bodenplatte, Fenstern und Gelände. Wird der
//! Keller tiefer, wachsen Abdichtung und Lichtschächte ohne weiteren Schritt
//! mit. Fehlende Angaben bleiben offen. Die Wassereinwirkung kommt mit Quelle
//! aus dem Baugrund, ohne sie gibt es keine Aussage zur Eignung.
use crate::dacheinbau::{Beleg, Mindestabstand};
use crate::detail::Book;
use crate::kern::{Doc, Pt};
use crate::werkbereich::maske::{belegtes, beleg as beleg_pruefen, mass, satz, wahlsatz};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

mod ansicht;
mod bereich;
mod fachauftrag;
pub(crate) mod stand;
#[cfg(test)]
pub(crate) mod tests;

pub(crate) use ansicht::{drucken, flaechen, schnitt, tabelle, umfang};
pub(crate) use bereich::Bereich;
pub(crate) use fachauftrag::FACHAUFTRAG;
pub(crate) use stand::{auswerten, Stand};

type R<T> = Result<T, String>;

macro_rules! auswahl {
    ($(#[$m:meta])* $name:ident { $($(#[$v:meta])* $art:ident = $kurz:literal, $titel:literal;)+ }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
        pub(crate) enum $name { $($(#[$v])* #[serde(rename = $kurz)] $art,)+ }
        impl $name {
            pub const ALLE: &'static [Self] = &[$(Self::$art,)+];
            pub fn kurz(self) -> &'static str { match self { $(Self::$art => $kurz,)+ } }
            pub fn titel(self) -> &'static str { match self { $(Self::$art => $titel,)+ } }
            pub fn aus(t: &str) -> Option<Self> { Self::ALLE.iter().copied().find(|a| a.kurz() == t) }
        }
    };
}
pub(crate) use auswahl;

auswahl!(
    /// Art der Abdichtung.
    Art {
        Bitumenbahn = "bitumenbahn", "Bitumenbahn";
        Kunststoffbahn = "kunststoffbahn", "Kunststoffbahn";
        Dickbeschichtung = "dickbeschichtung", "Bitumendickbeschichtung";
        Fluessig = "fluessig", "Flüssigkunststoff";
        WuBeton = "wu_beton", "Wasserundurchlässiger Beton";
    }
);
auswahl!(
    /// Anschluss der Boden- an die Wandabdichtung.
    Anschluss {
        Hohlkehle = "hohlkehle", "Hohlkehle";
        Ueberlappung = "ueberlappung", "Bahnen überlappt";
        Fugenblech = "fugenblech", "Fugenblech";
        Fugenband = "fugenband", "Fugenband";
    }
);
auswahl!(
    /// Lage der Bodenabdichtung.
    Lage {
        Unter = "unter", "Unter der Bodenplatte";
        Auf = "auf", "Auf der Bodenplatte";
    }
);
auswahl!(
    /// Wassereinwirkung nach Angabe aus dem Baugrund.
    Einwirkung {
        W11 = "w1_1_e", "W1.1-E · Bodenfeuchte, durchlässiger Boden";
        W12 = "w1_2_e", "W1.2-E · Bodenfeuchte mit Drainage";
        W21 = "w2_1_e", "W2.1-E · Drückendes Wasser bis 3 m";
        W22 = "w2_2_e", "W2.2-E · Drückendes Wasser über 3 m";
        W3 = "w3_e", "W3-E · Wasser auf erdüberschütteten Decken";
        W4 = "w4_e", "W4-E · Spritzwasser und Kapillarwasser am Sockel";
    }
);

/// Abdichtung mit Schichtdicke in Metern.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Schicht {
    pub art: Art,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dicke: Option<f64>,
}
/// Schutz der Abdichtung gegen das Erdreich.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Schutz {
    pub baustoff: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dicke: Option<f64>,
}
/// Einwirkungen, für die ein Hersteller oder Planer das System freigibt.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Eignung {
    pub einwirkungen: Vec<Einwirkung>,
    pub beleg: Beleg,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Abdichtung {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub boden: Option<Schicht>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wand: Option<Schicht>,
    pub lage: Lage,
    /// Fehlt er, ist die Fläche an der Kante unterbrochen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anschluss: Option<Anschluss>,
    /// Höhe der Abdichtung über dem Gelände.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sockel: Option<Mindestabstand>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schutz: Option<Schutz>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eignung: Option<Eignung>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Wasser {
    pub einwirkung: Einwirkung,
    pub beleg: Beleg,
}
/// Rohr oder Leitung durch die Abdichtung.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Durchdringung {
    pub name: String,
    /// Lage im Grundriss. In der Wand zählt die nächste Stelle der Außenseite.
    pub ort: Pt,
    /// Achse über Projekt-Null. Ohne Höhe geht das Rohr durch die Bodenplatte.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hoehe: Option<f64>,
    pub durchmesser: f64,
    /// Zum Beispiel „Dichtflansch“. Fehlt sie, ist die Fläche unterbrochen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub abdichtung: Option<String>,
}
/// Ringdrainage vor den Außenwänden.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Drainage {
    /// Rohrachse vor der Außenseite.
    pub abstand: f64,
    pub durchmesser: f64,
    /// Rohrsohle am Hochpunkt unter der Oberkante der Rohplatte.
    pub tiefe: f64,
    /// Höhenverlust je Meter Rohr.
    pub gefaelle: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub baustoff: Option<String>,
    /// Wohin das Wasser am Tiefpunkt fließt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ableitung: Option<String>,
}
/// Lichtschacht vor einem Kellerfenster, mittig zum Fenster.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Lichtschacht {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Kennung des Fensters.
    pub fenster: u32,
    /// Lichte Breite entlang der Wand.
    pub breite: f64,
    /// Lichte Tiefe vor der Wand.
    pub ausladung: f64,
    /// Sohle unter der Fensterbrüstung.
    pub unter: f64,
    /// Oberkante über Projekt-Null.
    pub oberkante: f64,
    /// Dicke von Wänden und Boden.
    pub wand: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub baustoff: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rost: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entwaesserung: Option<String>,
    /// Anschluss an Kellerfenster und Wandabdichtung.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anschluss: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Keller {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub abdichtung: Option<Abdichtung>,
    /// Geländehöhe über Projekt-Null. Gilt nur ohne Geländeaufnahme.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gelaende: Option<Mindestabstand>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wasser: Option<Wasser>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub durchdringungen: BTreeMap<u32, Durchdringung>,
    /// Anschluss der Abdichtung an Fenster und Türen, je Kennung der Öffnung.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub laibungen: BTreeMap<u32, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub drainage: Option<Drainage>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub lichtschaechte: BTreeMap<u32, Lichtschacht>,
    /// Zuletzt vergebene Nummer. Kennungen werden nicht wiederverwendet.
    pub zaehler: u32,
}

pub(crate) const ABDICHTUNG: &str = "AB";
pub(crate) const GELAENDE: &str = "GH";
pub(crate) const WASSER: &str = "WE";
pub(crate) const DRAINAGE: &str = "DR";
pub(crate) fn schachtkennung(id: u32) -> String {
    format!("LS-{id:02}")
}
pub(crate) fn rohrkennung(id: u32) -> String {
    format!("DD-{id:02}")
}
pub(crate) fn laibungskennung(oeffnung: u32) -> String {
    format!("AO-{oeffnung}")
}

impl Lichtschacht {
    pub fn titel(&self, id: u32) -> String {
        match self.name.trim() {
            "" => format!("{} · Lichtschacht", schachtkennung(id)),
            n => format!("{} · {n}", schachtkennung(id)),
        }
    }
    fn pruefe(&self, geschosse_da: bool) -> R<()> {
        if !geschosse_da {
            return Err("Für einen Lichtschacht fehlt das Gebäude.".into());
        }
        if !self.name.is_empty() {
            satz(&self.name, 60, "Der Name")?;
        }
        if self.fenster == 0 {
            return Err("Das Kellerfenster wählen.".into());
        }
        mass(self.breite, 0.2, 10., "Die lichte Breite")?;
        mass(self.ausladung, 0.2, 5., "Die Ausladung")?;
        mass(self.unter, 0., 2., "Die Sohle unter der Brüstung")?;
        mass(self.oberkante, -50., 50., "Die Oberkante")?;
        mass(self.wand, 0., 0.5, "Die Wanddicke")?;
        wahlsatz(self.baustoff.as_ref(), 80, "Der Baustoff")?;
        wahlsatz(self.rost.as_ref(), 80, "Der Rost")?;
        wahlsatz(self.entwaesserung.as_ref(), 80, "Die Entwässerung")?;
        wahlsatz(self.anschluss.as_ref(), 80, "Der Anschluss ans Fenster")
    }
}
impl Durchdringung {
    fn pruefe(&self) -> R<()> {
        satz(&self.name, 60, "Der Name der Durchdringung")?;
        if !(self.ort.x.abs() < 1e5 && self.ort.y.abs() < 1e5) {
            return Err("Die Lage der Durchdringung prüfen.".into());
        }
        if let Some(h) = self.hoehe {
            mass(h, -50., 50., "Die Höhe der Durchdringung")?;
        }
        mass(self.durchmesser, 0.01, 2., "Der Durchmesser")?;
        wahlsatz(self.abdichtung.as_ref(), 80, "Die Abdichtung der Durchdringung")
    }
}
impl Drainage {
    fn pruefe(&self) -> R<()> {
        mass(self.abstand, 0.05, 5., "Der Abstand der Drainage")?;
        mass(self.durchmesser, 0.05, 1., "Der Rohrdurchmesser")?;
        mass(self.tiefe, 0., 5., "Die Rohrsohle unter der Bodenplatte")?;
        if !(0. ..=0.2).contains(&self.gefaelle) {
            return Err("Das Gefälle von 0 bis 20 % eingeben.".into());
        }
        wahlsatz(self.baustoff.as_ref(), 80, "Der Baustoff der Drainage")?;
        wahlsatz(self.ableitung.as_ref(), 80, "Die Ableitung")
    }
}
impl Abdichtung {
    fn pruefe(&self) -> R<()> {
        if self.boden.is_none() && self.wand.is_none() {
            return Err("Eine Abdichtung für Boden oder Wand wählen.".into());
        }
        for s in self.boden.iter().chain(&self.wand) {
            if let Some(d) = s.dicke {
                mass(d, 0.0005, 0.6, "Die Dicke der Abdichtung")?;
            }
        }
        belegtes(self.sockel.as_ref(), 0., 2., "Die Sockelhöhe")?;
        if let Some(s) = &self.schutz {
            satz(&s.baustoff, 80, "Die Schutzschicht")?;
            if let Some(d) = s.dicke {
                mass(d, 0.0005, 0.5, "Die Dicke der Schutzschicht")?;
            }
        }
        if let Some(e) = &self.eignung {
            if e.einwirkungen.is_empty() || e.einwirkungen.len() > Einwirkung::ALLE.len() {
                return Err("Mindestens eine Einwirkung nennen, für die das System geeignet ist.".into());
            }
            beleg_pruefen(&e.beleg, "Eignung")?;
        }
        Ok(())
    }
}

impl Keller {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
    /// Prüfung beim Öffnen und nach jeder Änderung. Ob Fenster und Gelände
    /// noch passen, sagen die Befunde.
    pub fn pruefe(&self, haus: bool) -> R<()> {
        if self.durchdringungen.len() + self.lichtschaechte.len() + self.laibungen.len() > 512 {
            return Err("Mehr als 512 Lichtschächte und Durchdringungen im Projekt.".into());
        }
        if let Some(a) = &self.abdichtung {
            a.pruefe()?;
        }
        belegtes(self.gelaende.as_ref(), -50., 50., "Die Geländehöhe")?;
        if let Some(w) = &self.wasser {
            beleg_pruefen(&w.beleg, "Wassereinwirkung")?;
        }
        if let Some(d) = &self.drainage {
            d.pruefe()?;
        }
        let ids = self.durchdringungen.keys().chain(self.lichtschaechte.keys());
        if ids.clone().any(|id| *id == 0 || *id > self.zaehler) {
            return Err("Kennung eines Kellerbauteils passt nicht.".into());
        }
        for (id, d) in &self.durchdringungen {
            d.pruefe().map_err(|e| format!("{}: {e}", rohrkennung(*id)))?;
        }
        for (id, l) in &self.lichtschaechte {
            l.pruefe(haus).map_err(|e| format!("{}: {e}", l.titel(*id)))?;
        }
        self.laibungen.values().try_for_each(|t| satz(t, 80, "Der Anschluss an die Öffnung"))
    }
    fn neu(&mut self) -> u32 {
        self.zaehler += 1;
        self.zaehler
    }
}

/// Eine Änderung am Keller, von Hand und durch den KI-Agenten.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "vorgang", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Vorgang {
    Abdichtung { angabe: Abdichtung },
    Gelaende { angabe: Mindestabstand },
    Wasser { angabe: Wasser },
    Drainage { angabe: Drainage },
    Durchdringung {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bauteil: Option<String>,
        angabe: Durchdringung,
    },
    Lichtschacht {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bauteil: Option<String>,
        angabe: Lichtschacht,
    },
    /// Anschluss der Abdichtung an ein Fenster oder eine Tür.
    Oeffnung { oeffnung: u32, anschluss: String },
    Entfernen { bauteil: String },
}

/// Nummer eines vorhandenen Bauteils aus seiner Kennung.
fn finde<T>(liste: &BTreeMap<u32, T>, bauteil: &str, kennung: fn(u32) -> String) -> R<u32> {
    let id = liste.keys().copied().find(|id| kennung(*id) == bauteil.trim());
    id.ok_or_else(|| format!("{} gibt es nicht.", bauteil.trim()))
}

impl Vorgang {
    /// Neuer Projektstand und Text der Änderung. Am Projekt ändert sich nichts.
    pub fn anwenden(&self, doc: &Doc, book: &Book) -> R<(Book, String)> {
        let mut b = book.clone();
        let k = &mut b.keller;
        let text = match self {
            Self::Abdichtung { angabe } => {
                let neu = k.abdichtung.replace(angabe.clone()).is_none();
                format!("Bauwerksabdichtung {}", if neu { "eingetragen" } else { "geändert" })
            }
            Self::Gelaende { angabe } => {
                if book.site.gelaende_geplant().is_some() {
                    return Err("Das Projekt hat ein Gelände. Dessen Höhen gelten auch für den Keller.".into());
                }
                k.gelaende = Some(angabe.clone());
                "Geländehöhe eingetragen".into()
            }
            Self::Wasser { angabe } => {
                k.wasser = Some(angabe.clone());
                "Wassereinwirkung eingetragen".into()
            }
            Self::Drainage { angabe } => {
                let neu = k.drainage.replace(angabe.clone()).is_none();
                format!("Drainage {}", if neu { "eingesetzt" } else { "geändert" })
            }
            Self::Durchdringung { bauteil, angabe } => {
                let id = match bauteil {
                    Some(t) => finde(&k.durchdringungen, t, rohrkennung)?,
                    None => k.neu(),
                };
                k.durchdringungen.insert(id, angabe.clone());
                format!("{} · {} eingetragen", rohrkennung(id), angabe.name.trim())
            }
            Self::Lichtschacht { bauteil, angabe } => {
                let id = match bauteil {
                    Some(t) => finde(&k.lichtschaechte, t, schachtkennung)?,
                    None => k.neu(),
                };
                if let Some((x, _)) = k.lichtschaechte.iter().find(|(i, l)| **i != id && l.fenster == angabe.fenster) {
                    return Err(format!("Vor diesem Fenster steht schon {}.", schachtkennung(*x)));
                }
                k.lichtschaechte.insert(id, angabe.clone());
                format!("{} {}", angabe.titel(id), if bauteil.is_none() { "eingesetzt" } else { "geändert" })
            }
            Self::Oeffnung { oeffnung, anschluss } => {
                k.laibungen.insert(*oeffnung, anschluss.trim().to_owned());
                "Anschluss der Abdichtung an die Öffnung eingetragen".into()
            }
            Self::Entfernen { bauteil } => {
                let t = bauteil.trim();
                let da = match t {
                    ABDICHTUNG => k.abdichtung.take().is_some(),
                    GELAENDE => k.gelaende.take().is_some(),
                    WASSER => k.wasser.take().is_some(),
                    DRAINAGE => k.drainage.take().is_some(),
                    _ => {
                        let vorher = (k.durchdringungen.len(), k.lichtschaechte.len(), k.laibungen.len());
                        k.durchdringungen.retain(|id, _| rohrkennung(*id) != t);
                        k.lichtschaechte.retain(|id, _| schachtkennung(*id) != t);
                        k.laibungen.retain(|id, _| laibungskennung(*id) != t);
                        vorher != (k.durchdringungen.len(), k.lichtschaechte.len(), k.laibungen.len())
                    }
                };
                if !da {
                    return Err(format!("{t} gibt es nicht."));
                }
                format!("{t} entfernt")
            }
        };
        b.keller.pruefe(b.house.is_some())?;
        self.bezug_pruefen(doc, &b)?;
        Ok((b, text))
    }

    /// Neue Bauteile brauchen eine passende Stelle am Gebäude.
    fn bezug_pruefen(&self, doc: &Doc, b: &Book) -> R<()> {
        if matches!(self, Self::Entfernen { .. }) {
            return Ok(());
        }
        let s = auswerten(doc, b)?;
        let id = match self {
            Self::Lichtschacht { angabe, .. } => angabe.fenster,
            Self::Oeffnung { oeffnung, .. } => *oeffnung,
            _ => return Ok(()),
        };
        let da = s.oeffnungen.iter().find(|o| o.id == id);
        match (self, da) {
            (Self::Lichtschacht { .. }, Some(o)) if !o.fenster => {
                Err("Ein Lichtschacht steht vor einem Fenster, nicht vor einer Tür.".into())
            }
            (_, Some(_)) => Ok(()),
            _ => Err(format!("In den Außenwänden gibt es keine Öffnung mit der Kennung {id}.")),
        }
    }
}
