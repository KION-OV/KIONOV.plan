//! BIM-15 · Fassade als eigenes Bauteil vor einer oder mehreren bündigen
//! Außenwänden: Bekleidungsraster mit Fugen und Unterkonstruktion oder
//! Pfosten-Riegel-Fassade.
//!
//! Gespeichert werden nur Bezug und Regeln: Bezugswand, Zahl der Geschosse,
//! Typ, Rastermaß, Ausrichtung und Ränder. Feld, Raster, Platten und Profile
//! werden immer aus Wänden, Öffnungen und Geschosshöhen berechnet. Eine
//! versetzte Öffnung oder eine neue Geschosshöhe führt das Raster deshalb
//! ohne eigenen Schritt nach.
//!
//! Fehlt die Bezugswand, bleibt die Fassade erhalten und wird als „Zuordnung
//! prüfen“ gemeldet. Änderungen laufen nur über [`Auftrag`], damit Dialog und
//! Agent denselben geprüften und zurücknehmbaren Weg nehmen.
use crate::oeffnung::Wandseite;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::OnceLock;

pub(crate) mod ansicht;
pub(crate) mod auftrag;
pub(crate) mod dialog;
pub(crate) mod geometrie;
pub(crate) mod mengen;
pub(crate) mod raster;
pub(crate) mod staebe;
#[cfg(test)]
mod tests;

pub(crate) use auftrag::Auftrag;

type R<T> = Result<T, String>;

/// Werkstoffgruppe der Bekleidung oder Füllung. Sie bestimmt nur die Farbe.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stoff {
    Platte,
    Metall,
    Holz,
    Stein,
    Glas,
}
impl Stoff {
    pub fn label(self) -> &'static str {
        match self {
            Self::Platte => "Faserzementplatte",
            Self::Metall => "Metallkassette",
            Self::Holz => "Holztafel",
            Self::Stein => "Natursteinplatte",
            Self::Glas => "Verglasung",
        }
    }
    /// Farbe in Grundriss, Schnitt, Ansicht und 3D.
    pub fn rgb(self) -> [u8; 3] {
        match self {
            Self::Platte => [186, 192, 194],
            Self::Metall => [150, 164, 172],
            Self::Holz => [190, 146, 98],
            Self::Stein => [206, 196, 178],
            Self::Glas => [196, 222, 230],
        }
    }
}

/// Farbe der Unterkonstruktion sowie der Pfosten und Riegel.
pub(crate) const PROFILFARBE: [u8; 3] = [112, 124, 132];

/// Rechteckprofil in Metern. Die Breite liegt in der Fassadenebene, die Tiefe
/// quer dazu.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profil {
    pub breite: f64,
    pub tiefe: f64,
}

/// Senkrechte Tragprofile hinter der Bekleidung.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Unterkonstruktion {
    pub name: String,
    pub profil: Profil,
    /// Größter Achsabstand. Er ist eine Eingabe und kein Bemessungsergebnis.
    pub abstand: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "art", deny_unknown_fields)]
pub enum Aufbau {
    Bekleidung {
        /// Breite der senkrechten und der waagerechten Fuge.
        fuge: [f64; 2],
        #[serde(default, skip_serializing_if = "Option::is_none")]
        uk: Option<Unterkonstruktion>,
    },
    PfostenRiegel {
        pfosten: Profil,
        riegel: Profil,
    },
}
impl Aufbau {
    /// Abstand benachbarter Felder waagerecht und senkrecht.
    pub fn fuge(&self) -> [f64; 2] {
        match self {
            Self::Bekleidung { fuge, .. } => *fuge,
            Self::PfostenRiegel { pfosten, riegel } => [pfosten.breite, riegel.breite],
        }
    }
    pub fn pfosten_riegel(&self) -> bool {
        matches!(self, Self::PfostenRiegel { .. })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Typ {
    pub id: String,
    pub name: String,
    pub stoff: Stoff,
    /// Dicke der Platte oder Füllung.
    pub dicke: f64,
    /// Abstand von der Wandoberfläche bis zur Rückseite der Bekleidung oder
    /// bis zur Rückseite der Pfosten.
    pub wandabstand: f64,
    pub aufbau: Aufbau,
    /// Vorgabe für das Rastermaß Breite × Höhe, jeweils mit einer Fuge.
    pub raster: [f64; 2],
}

fn im_bereich(wert: f64, von: f64, bis: f64, name: &str) -> R<()> {
    if wert.is_finite() && wert >= von - 1e-9 && wert <= bis + 1e-9 {
        return Ok(());
    }
    Err(format!("{name}: {:.0} bis {:.0} mm eingeben.", von * 1000., bis * 1000.))
}

impl Typ {
    pub fn titel(&self) -> String {
        format!("{} · {}", self.id, self.name)
    }
    /// Lage der Platte oder Füllung als Abstand von der Wandoberfläche.
    pub fn plattentiefe(&self) -> [f64; 2] {
        match &self.aufbau {
            Aufbau::Bekleidung { .. } => [self.wandabstand, self.wandabstand + self.dicke],
            Aufbau::PfostenRiegel { pfosten, .. } => {
                let vorn = self.wandabstand + pfosten.tiefe;
                [vorn - self.dicke, vorn]
            }
        }
    }
    /// Lesbare Beschreibung für Dialog und Mengen.
    pub fn text(&self) -> String {
        let mm = |v: f64| ansicht::komma(v * 1000., 0);
        match &self.aufbau {
            Aufbau::Bekleidung { fuge, uk } => {
                let mut t = format!(
                    "{} {} mm, Fugen {} × {} mm, Wandabstand {} mm",
                    self.stoff.label(),
                    mm(self.dicke),
                    mm(fuge[0]),
                    mm(fuge[1]),
                    mm(self.wandabstand)
                );
                match uk {
                    Some(k) => t.push_str(&format!(
                        ", {} {} × {} mm, Achsabstand höchstens {} mm",
                        k.name,
                        mm(k.profil.breite),
                        mm(k.profil.tiefe),
                        mm(k.abstand)
                    )),
                    None => t.push_str(", ohne Unterkonstruktion"),
                }
                t
            }
            Aufbau::PfostenRiegel { pfosten, riegel } => format!(
                "{} {} mm, Pfosten {} × {} mm, Riegel {} × {} mm, Wandabstand {} mm",
                self.stoff.label(),
                mm(self.dicke),
                mm(pfosten.breite),
                mm(pfosten.tiefe),
                mm(riegel.breite),
                mm(riegel.tiefe),
                mm(self.wandabstand)
            ),
        }
    }
    pub fn pruefe(&self) -> R<()> {
        if self.id.trim().is_empty() || self.name.trim().is_empty() || self.name.chars().count() > 80 {
            return Err("Fassadentyp mit Kennung und Namen bis 80 Zeichen angeben.".into());
        }
        im_bereich(self.dicke, 0.001, 0.2, "Dicke der Bekleidung")?;
        im_bereich(self.wandabstand, 0., 1., "Wandabstand")?;
        pruefe_raster(self.raster)?;
        match &self.aufbau {
            Aufbau::Bekleidung { fuge, uk } => {
                im_bereich(fuge[0], 0., 0.1, "Senkrechte Fuge")?;
                im_bereich(fuge[1], 0., 0.1, "Waagerechte Fuge")?;
                if let Some(k) = uk {
                    if k.name.trim().is_empty() || k.name.chars().count() > 80 {
                        return Err("Unterkonstruktion mit 1 bis 80 Zeichen benennen.".into());
                    }
                    im_bereich(k.profil.breite, 0.01, 0.3, "Profilbreite")?;
                    im_bereich(k.profil.tiefe, 0.002, 0.5, "Profiltiefe")?;
                    im_bereich(k.abstand, 0.1, 5., "Achsabstand")?;
                    if k.profil.tiefe > self.wandabstand + 1e-9 {
                        return Err("Die Unterkonstruktion ist tiefer als der Wandabstand.".into());
                    }
                    if k.abstand < k.profil.breite {
                        return Err("Der Achsabstand ist kleiner als die Profilbreite.".into());
                    }
                }
            }
            Aufbau::PfostenRiegel { pfosten, riegel } => {
                for (p, name) in [(pfosten, "Pfosten"), (riegel, "Riegel")] {
                    im_bereich(p.breite, 0.02, 0.3, &format!("{name}breite"))?;
                    im_bereich(p.tiefe, 0.02, 0.6, &format!("{name}tiefe"))?;
                }
                if riegel.tiefe > pfosten.tiefe + 1e-9 || self.dicke > riegel.tiefe + 1e-9 {
                    return Err("Füllung, Riegel und Pfosten müssen in dieser Folge tiefer werden.".into());
                }
            }
        }
        Ok(())
    }
}

pub(crate) fn pruefe_raster(r: [f64; 2]) -> R<()> {
    im_bereich(r[0], 0.1, 10., "Rasterbreite")?;
    im_bereich(r[1], 0.1, 10., "Rasterhöhe")
}

/// Beispieltypen ohne Hersteller- und Nachweisbezug. Alle Maße sind Vorgaben
/// für die Zeichnung und im Projekt zu ändern.
pub fn typen() -> &'static [Typ] {
    static T: OnceLock<Vec<Typ>> = OnceLock::new();
    T.get_or_init(|| {
        let uk = |name: &str, breite: f64, tiefe: f64| {
            Some(Unterkonstruktion { name: name.into(), profil: Profil { breite, tiefe }, abstand: 0.6 })
        };
        let t = |id: &str, name: &str, stoff, dicke, wandabstand, aufbau, raster| Typ {
            id: id.into(),
            name: name.into(),
            stoff,
            dicke,
            wandabstand,
            aufbau,
            raster,
        };
        vec![
            t(
                "FA-01",
                "Beispiel Plattenbekleidung",
                Stoff::Platte,
                0.008,
                0.06,
                Aufbau::Bekleidung { fuge: [0.01, 0.01], uk: uk("Senkrechtes Tragprofil", 0.04, 0.04) },
                [1.25, 0.8],
            ),
            t(
                "FA-02",
                "Beispiel Metallkassetten",
                Stoff::Metall,
                0.03,
                0.08,
                Aufbau::Bekleidung { fuge: [0.02, 0.02], uk: uk("Senkrechtes Tragprofil", 0.06, 0.06) },
                [1.5, 0.6],
            ),
            t(
                "FA-03",
                "Beispiel Holztafeln",
                Stoff::Holz,
                0.022,
                0.05,
                Aufbau::Bekleidung { fuge: [0.01, 0.01], uk: uk("Senkrechte Traglattung", 0.06, 0.04) },
                [0.625, 2.5],
            ),
            t(
                "FA-04",
                "Beispiel Pfosten-Riegel-Fassade",
                Stoff::Glas,
                0.04,
                0.02,
                Aufbau::PfostenRiegel {
                    pfosten: Profil { breite: 0.05, tiefe: 0.15 },
                    riegel: Profil { breite: 0.05, tiefe: 0.1 },
                },
                [1.25, 1.5],
            ),
        ]
    })
}

pub fn typ(id: &str) -> Option<&'static Typ> {
    typen().iter().find(|t| t.id == id)
}

/// Lage der Spalten auf der Fassadenlänge, gezählt vom Wandanfang A.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ausrichtung {
    Anfang,
    Mitte,
    Ende,
    /// Gleich breite Spalten, höchstens so breit wie das Rastermaß.
    #[default]
    Gleich,
}
impl Ausrichtung {
    pub const ALLE: [Self; 4] = [Self::Gleich, Self::Anfang, Self::Mitte, Self::Ende];
    pub fn label(self) -> &'static str {
        match self {
            Self::Anfang => "ab Wandanfang",
            Self::Mitte => "aus der Mitte",
            Self::Ende => "ab Wandende",
            Self::Gleich => "gleichmäßig geteilt",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Hoehenbezug {
    /// Je Geschoss gleich hohe Reihen mit einer Fuge auf OK FFB.
    #[default]
    Geschoss,
    /// Rastermaß von unten nach oben über alle Geschosse.
    Durchlaufend,
}
impl Hoehenbezug {
    pub const ALLE: [Self; 2] = [Self::Geschoss, Self::Durchlaufend];
    pub fn label(self) -> &'static str {
        match self {
            Self::Geschoss => "Fuge an jedem Geschoss",
            Self::Durchlaufend => "über alle Geschosse",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fassade {
    pub id: u32,
    /// Kopie des Typs beim Anlegen. Spätere Katalogänderungen ändern das
    /// Bauteil nicht still.
    pub typ: Typ,
    /// Bezugswand im untersten Geschoss der Fassade.
    pub wand: u32,
    pub seite: Wandseite,
    /// Zahl der Geschosse ab der Bezugswand.
    pub geschosse: usize,
    /// Rastermaß Breite × Höhe, jeweils mit einer Fuge.
    pub raster: [f64; 2],
    #[serde(default)]
    pub ausrichtung: Ausrichtung,
    #[serde(default)]
    pub hoehenbezug: Hoehenbezug,
    /// Unterkante über OK FFB des untersten Geschosses.
    #[serde(default)]
    pub sockel: f64,
    /// Zugabe über der Oberkante des obersten Geschosses.
    #[serde(default)]
    pub oben: f64,
    /// Zugabe am Wandanfang und Wandende. Negativ kürzt die Fassade.
    #[serde(default)]
    pub ueberstand: [f64; 2],
    /// Fuge zwischen Rohöffnung und Bekleidung oder Rahmen.
    #[serde(default)]
    pub anschluss: f64,
}
impl Fassade {
    pub fn neu(id: u32, typ: &Typ, wand: u32, seite: Wandseite) -> Self {
        Self {
            id,
            typ: typ.clone(),
            wand,
            seite,
            geschosse: 1,
            raster: typ.raster,
            ausrichtung: Default::default(),
            hoehenbezug: Default::default(),
            sockel: 0.,
            oben: 0.,
            ueberstand: [0.; 2],
            anschluss: 0.01,
        }
    }
    pub fn name(&self) -> String {
        format!("F-{:02}", self.id)
    }
    /// Prüft nur die eigenen Werte. Ob Wand und Geschosse passen, meldet die
    /// Auswertung, damit das Löschen einer Wand nicht blockiert.
    pub fn pruefe(&self) -> R<()> {
        self.typ.pruefe()?;
        pruefe_raster(self.raster)?;
        let fuge = self.typ.aufbau.fuge();
        if self.raster[0] - fuge[0] < 0.05 || self.raster[1] - fuge[1] < 0.05 {
            return Err("Nach Abzug der Fugen bleiben weniger als 50 mm Plattenmaß.".into());
        }
        if self.geschosse == 0 || self.geschosse > crate::gebaeude::MAX_LEVELS {
            return Err("Mindestens ein Geschoss wählen.".into());
        }
        im_bereich(self.sockel, -5., 20., "Unterkante")?;
        im_bereich(self.oben, -5., 5., "Zugabe oben")?;
        im_bereich(self.ueberstand[0], -500., 5., "Zugabe am Wandanfang")?;
        im_bereich(self.ueberstand[1], -500., 5., "Zugabe am Wandende")?;
        im_bereich(self.anschluss, 0., 0.5, "Anschlussfuge an Öffnungen")
    }
}

/// Alle Fassaden des Projekts.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Fassaden {
    pub liste: BTreeMap<u32, Fassade>,
}
impl Fassaden {
    pub fn is_empty(&self) -> bool {
        self.liste.is_empty()
    }
    pub fn get(&self, id: u32) -> Option<&Fassade> {
        self.liste.get(&id)
    }
    pub fn naechste_id(&self) -> u32 {
        self.liste.keys().next_back().map_or(1, |k| k + 1)
    }
    /// Dateiprüfung beim Laden.
    pub fn pruefe(&self) -> R<()> {
        if self.liste.len() > 4096 {
            return Err("Zu viele Fassaden im Projekt.".into());
        }
        for (id, f) in &self.liste {
            if *id == 0 || *id != f.id {
                return Err(format!("Fassade {id} hat eine widersprüchliche Kennung."));
            }
            f.pruefe().map_err(|e| format!("{}: {e}", f.name()))?;
        }
        Ok(())
    }
}
