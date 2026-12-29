//! Gliederung nach Gewerken. Eine Ordnung der App für die Übersicht, keine
//! Gliederung nach Norm. Jede Position lässt sich umhängen.
use crate::mitrechnung::mengenliste::Posten;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Gewerk {
    Abbruch,
    Erdarbeiten,
    Beton,
    Mauerwerk,
    Abdichtung,
    Holzbau,
    Dach,
    Fassade,
    Fenster,
    Metallbau,
    Trockenbau,
    Estrich,
    Boden,
    Tueren,
    Maler,
    Haustechnik,
    Aussenanlagen,
    Einrichtung,
    Weitere,
}
impl Gewerk {
    pub const ALLE: [Self; 19] = [
        Self::Abbruch,
        Self::Erdarbeiten,
        Self::Beton,
        Self::Mauerwerk,
        Self::Abdichtung,
        Self::Holzbau,
        Self::Dach,
        Self::Fassade,
        Self::Fenster,
        Self::Metallbau,
        Self::Trockenbau,
        Self::Estrich,
        Self::Boden,
        Self::Tueren,
        Self::Maler,
        Self::Haustechnik,
        Self::Aussenanlagen,
        Self::Einrichtung,
        Self::Weitere,
    ];
    /// Feste Nummer, auch wenn ein Gewerk im Projekt fehlt.
    pub fn nummer(self) -> usize {
        self as usize + 1
    }
    pub fn titel(self) -> &'static str {
        match self {
            Self::Abbruch => "Abbruch und Rückbau",
            Self::Erdarbeiten => "Erdarbeiten",
            Self::Beton => "Beton und Stahlbeton",
            Self::Mauerwerk => "Mauerwerk",
            Self::Abdichtung => "Abdichtung",
            Self::Holzbau => "Holzbau",
            Self::Dach => "Dachdeckung und Spengler",
            Self::Fassade => "Putz und Dämmung",
            Self::Fenster => "Fenster und Außentüren",
            Self::Metallbau => "Metall- und Glasbau",
            Self::Trockenbau => "Trockenbau",
            Self::Estrich => "Estrich",
            Self::Boden => "Bodenbeläge und Fliesen",
            Self::Tueren => "Innentüren und Schutztüren",
            Self::Maler => "Malerarbeiten",
            Self::Haustechnik => "Haustechnik",
            Self::Aussenanlagen => "Außenanlagen",
            Self::Einrichtung => "Einrichtung",
            Self::Weitere => "Weitere Leistungen",
        }
    }
}

/// Anfang des Kodex und sein Gewerk, nur für Kapitel, aus denen die Baukosten
/// etwas vorschlagen. Der längere Anfang steht zuerst.
const KODEX: [(&str, Gewerk); 25] = [
    ("02.04.", Gewerk::Beton),
    ("02.05.", Gewerk::Beton),
    ("02.07.", Gewerk::Mauerwerk),
    ("02.09.", Gewerk::Fassade),
    ("02.10.", Gewerk::Estrich),
    ("02.11.", Gewerk::Abdichtung),
    ("02.12.", Gewerk::Fassade),
    ("02.13.", Gewerk::Mauerwerk),
    ("02.17.", Gewerk::Aussenanlagen),
    ("03.03.04.", Gewerk::Aussenanlagen),
    ("03.05.", Gewerk::Fenster),
    ("03.06.", Gewerk::Tueren),
    ("03.", Gewerk::Metallbau),
    ("04.01.", Gewerk::Maler),
    ("04.05.", Gewerk::Trockenbau),
    ("05.10.", Gewerk::Boden),
    ("06.03.", Gewerk::Boden),
    ("07.01.", Gewerk::Holzbau),
    ("07.02.", Gewerk::Dach),
    ("08.", Gewerk::Dach),
    ("09.02.", Gewerk::Fenster),
    ("09.", Gewerk::Tueren),
    ("13.", Gewerk::Haustechnik),
    ("54.10.05.", Gewerk::Aussenanlagen),
    ("54.", Gewerk::Erdarbeiten),
];

/// Gewerk nach dem Kodex, sonst nach Bauteilart und Baustoff.
pub(super) fn vorschlag(kodex: Option<&str>, p: &Posten) -> Gewerk {
    if p.gruppe() == "rueckbau" {
        return Gewerk::Abbruch;
    }
    if let Some(g) = kodex.and_then(|k| KODEX.iter().find(|(anfang, _)| k.starts_with(anfang))) {
        return g.1;
    }
    let stoff = p.baustoff.as_deref().unwrap_or_default().to_lowercase();
    let hat = |t: &str| stoff.contains(t);
    // Tragende Bauteile gehören zum Gewerk ihres Baustoffs.
    let rohbau = if hat("beton") {
        Gewerk::Beton
    } else if hat("holz") || hat("fichte") {
        Gewerk::Holzbau
    } else if hat("stahl") {
        Gewerk::Metallbau
    } else {
        Gewerk::Mauerwerk
    };
    match p.art.as_str() {
        "wand/kern" | "wand/schliessung" | "wand/ungeschichtet" | "wand/fuss" | "wand/sturz" => rohbau,
        "wand/glastrennwand" | "wand/glasprofil" => Gewerk::Metallbau,
        "decke/balken" | "decke/randbohle" | "decke/fuellung" => Gewerk::Holzbau,
        "decke/beplankung" | "decke/untersicht" => Gewerk::Trockenbau,
        "boden/belag" | "treppe/belag" | "rampe/belag" | "balkon/belag" => Gewerk::Boden,
        "treppe/holz" => Gewerk::Holzbau,
        "treppe/stahl" | "treppe/gelaender" | "rampe/gelaender" | "rampe/handlauf" | "balkon/gelaender" => {
            Gewerk::Metallbau
        }
        "oeffnung/fenster" | "oeffnung/aussentuer" | "oeffnung/verschattung" => Gewerk::Fenster,
        "balkon/abdichtung" => Gewerk::Abdichtung,
        "dach/platte" => rohbau,
        "dach/tragschicht" | "dach/sparren" | "dach/sparrenholz" | "dach/fusspfette" | "dach/traufbrett" => {
            Gewerk::Holzbau
        }
        "schacht/aufzug" => Gewerk::Haustechnik,
        _ => match p.gruppe() {
            "wand" | "fassade" => Gewerk::Fassade,
            "decke" | "tragwerk" => rohbau,
            "boden" => Gewerk::Estrich,
            "gruendung" | "treppe" | "balkon" | "rampe" | "schacht" => Gewerk::Beton,
            "dach" => Gewerk::Dach,
            "keller" => Gewerk::Abdichtung,
            "oeffnung" => Gewerk::Tueren,
            "ausbau" => Gewerk::Trockenbau,
            "vorbau" | "halle" => Gewerk::Metallbau,
            "schornstein" => Gewerk::Mauerwerk,
            "technik" => Gewerk::Haustechnik,
            "erdbau" => Gewerk::Erdarbeiten,
            "aussen" | "aussenleitung" => Gewerk::Aussenanlagen,
            "moebel" => Gewerk::Einrichtung,
            _ => Gewerk::Weitere,
        },
    }
}
