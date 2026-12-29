//! LIVE-03 · Startannahmen für den Überschlag mit ihrer Quelle.
//!
//! Alle Annahmen stehen hier und nirgends sonst. Eine Angabe im Projekt geht
//! immer vor. Was keinen Beleg hat, sagt das im Text. Keine Annahme wird ins
//! Projekt geschrieben.
use crate::{
    baukoerper::dach::Dachtyp,
    detail,
    library::{
        components::{Branch, Catalogue, Ply, Spec},
        Material,
    },
};
use std::{collections::BTreeMap, sync::OnceLock};

/// Eine Angabe mit Herkunft: (Wert, Quelle).
pub(super) type Belegt = (f64, &'static str);

const TEMPERATUR: &str = "Vortrag Oschatz 2021 zu DIN/TS 12831-1:2020";
/// Abminderung der Temperaturdifferenz gegenüber Außenluft.
const ABMINDERUNG: &str = "EnEV, Anhang 1, Tabelle 3";

pub(super) const LUFTWECHSEL: Belegt = (0.5, "Vortrag Oschatz 2021 zu DIN/TS 12831-1:2020, Mindestluftwechsel je Raum");
/// Alle Räume zusammen brauchen weniger Außenluft als die Summe der Räume.
pub(super) const LUFTWECHSEL_GEBAEUDE: Belegt =
    (0.25, "Vortrag Oschatz 2021 zu DIN/TS 12831-1:2020, Mindestluftwechsel für Gebäude");
pub(super) const LUFTWAERME: Belegt = (0.34, "Üblicher Rechenwert für ρ·c der Luft, SBZ Monteur");
/// Widerstand je Seite einer Innenwand.
pub(super) const UEBERGANG: Belegt = (0.13, "Bauteilbibliothek, Innenwände");
pub(super) const FX_DACHRAUM: Belegt = (0.8, ABMINDERUNG);
pub(super) const FX_UNBEHEIZT: Belegt = (0.5, ABMINDERUNG);
pub(super) const FX_ERDREICH: Belegt = (0.6, ABMINDERUNG);
/// BIM-40: Beheiztes Nachbarhaus. Heizlast und Analyse verlangen die Temperatur.
pub(super) const FX_NACHBARHAUS: Belegt = (0., "Das beheizte Nachbarhaus gilt nur für den Überschlag als gleich warm, ohne Beleg");
/// Bezug für die Abminderung, wenn das Bauteil keinen eigenen Raum nennt.
pub(crate) const INNEN: f64 = 20.; // auch ENE-01

const OHNE_BELEG: &str = "Wärmeleitfähigkeiten aus der Beispielbibliothek, ohne Beleg";

/// Raumart, abgeleitet aus Name und Nutzung.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Nutzung {
    Wohnen,
    Kueche,
    Bad,
    Wc,
    Hauswirtschaft,
    Buero,
    Neben,
    Treppenhaus,
    Unbeheizt,
    /// Weder Name noch Nutzung lassen eine Raumart erkennen.
    Unbekannt,
}
impl Nutzung {
    /// Der Name geht vor, weil die Nutzung oft nur „Aufenthaltsraum“ sagt.
    pub fn aus(name: &str, nutzung: &str) -> Self {
        match Self::wort(name) {
            Self::Unbekannt => Self::wort(nutzung),
            n => n,
        }
    }
    fn wort(text: &str) -> Self {
        let t = text.to_lowercase();
        let hat = |w: &[&str]| w.iter().any(|w| t.contains(w));
        let teile = || t.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty());
        let wort = |w: &[&str]| teile().any(|t| w.contains(&t));
        // Waschküche vor Küche, Treppenhaus vor Treppe, Büro vor Raum.
        if hat(&["garage", "carport", "keller", "technik", "heizraum", "lager", "aufzug", "dachboden", "spitzboden"]) {
            Self::Unbeheizt
        } else if hat(&["waschküche", "waschraum", "hauswirtschaft"]) || wort(&["hwr"]) {
            Self::Hauswirtschaft
        } else if hat(&["küche"]) || wort(&["kochen"]) {
            Self::Kueche
        } else if teile().any(|t| t == "bad" || t.starts_with("bade") || t.ends_with("bad") || t.starts_with("dusch"))
            || hat(&["umkleide"])
        {
            Self::Bad
        } else if wort(&["wc"]) || hat(&["toilette", "sanitär"]) {
            Self::Wc
        } else if hat(&["treppenhaus", "treppenraum", "hausflur"]) {
            Self::Treppenhaus
        } else if hat(&["büro", "besprechung", "verwaltung", "personal", "gastraum", "empfang", "seminar"]) {
            Self::Buero
        } else if hat(&["flur", "diele", "windfang", "foyer", "verkehr", "treppe", "abstell", "neben", "ankleide", "garderobe"])
            || wort(&["gang", "eingang"])
        {
            Self::Neben
        } else if hat(&["wohn", "schlaf", "kind", "zimmer", "aufenthalt", "gäste", "eltern", "studio", "stube", "galerie"])
            || wort(&["essen", "arbeiten", "gast"])
        {
            Self::Wohnen
        } else {
            Self::Unbekannt
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Wohnen => "Wohn- und Schlafräume",
            Self::Kueche => "Küchen",
            Self::Bad => "Bäder und Umkleiden",
            Self::Wc => "WC-Räume",
            Self::Hauswirtschaft => "Hauswirtschaftsräume",
            Self::Buero => "Büros und Gasträume",
            Self::Neben => "Flure und Nebenräume",
            Self::Treppenhaus => "Treppenhäuser",
            Self::Unbeheizt => "Keller, Garage, Technik und Lager",
            Self::Unbekannt => "Räume ohne erkennbare Nutzung",
        }
    }
    /// Raumtemperatur in °C. `None` heißt unbeheizt.
    pub fn temperatur(self) -> Option<Belegt> {
        Some(match self {
            Self::Unbeheizt => return None,
            Self::Bad => (24., TEMPERATUR),
            Self::Treppenhaus => (15., TEMPERATUR),
            Self::Wohnen | Self::Wc | Self::Buero => (20., TEMPERATUR),
            // Der Vortrag nennt Flure in Nutzungseinheiten, aber weder Küchen
            // noch Hauswirtschafts- und Abstellräume.
            Self::Neben => (20., "Vortrag Oschatz 2021 zu DIN/TS 12831-1:2020 für Flure in Wohnungen"),
            Self::Kueche | Self::Hauswirtschaft => (20., "wie Wohnräume, ohne eigenen Beleg"),
            Self::Unbekannt => (20., "wie Wohnräume, weil die Nutzung fehlt"),
        })
    }
    /// Abluft in m³/h. Öffentliche Quellen widersprechen sich: Verbreitet sind
    /// 45, 45 und 25 m³/h, einige nennen 40, 40 und 20 m³/h.
    pub fn abluft(self) -> Option<f64> {
        match self {
            Self::Kueche | Self::Bad => Some(45.),
            Self::Wc | Self::Hauswirtschaft => Some(25.),
            _ => None,
        }
    }
}
pub(super) const ABLUFT: &str =
    "Abluft 45 m³/h je Küche und Bad, 25 m³/h je WC und Hauswirtschaftsraum. Verbreitete Werte zu DIN 1946-6, nicht an der Norm geprüft, andere Quellen nennen 40 und 20 m³/h.";
pub(super) const ZULUFT: &str =
    "Zuluft gleich groß wie die Abluft, nach Fläche auf Wohn- und Schlafräume verteilt. Annahme ohne Beleg.";

struct Katalog {
    teile: BTreeMap<String, Spec>,
    stoffe: BTreeMap<String, Material>,
}
fn katalog() -> &'static Katalog {
    static KATALOG: OnceLock<Katalog> = OnceLock::new();
    KATALOG.get_or_init(|| {
        let teile = Catalogue::examples();
        Katalog {
            stoffe: teile.iter().flat_map(|s| s.materials.clone()).collect(),
            teile: teile.into_iter().map(|s| (s.part.id.clone(), s)).collect(),
        }
    })
}
/// Schicht mit dem Baustoffschlüssel der Bibliothek.
fn schicht(stoff: &str, mm: f64) -> Ply {
    Ply { material: stoff.into(), mm, parallel: None }
}

/// Aufbau für den Überschlag mit seiner Herkunft.
#[derive(Clone, Debug)]
pub(super) struct Annahme {
    pub spec: Spec,
    pub quelle: String,
}
/// Ersetzt die Schichten eines Bibliotheksbauteils.
fn mit_schichten(vorlage: &str, layers: Vec<Ply>, quelle: String) -> Option<Annahme> {
    let mut spec = katalog().teile.get(vorlage)?.clone();
    spec.part.id = "Startannahme".into();
    spec.part.layers = layers;
    spec.materials = katalog().stoffe.clone();
    Some(Annahme { spec, quelle })
}
pub(super) fn bibliothek(id: &str) -> Option<Annahme> {
    let spec = katalog().teile.get(id)?.clone();
    let name = spec.part.name.split(" / ").next().unwrap_or(id);
    Some(Annahme { quelle: format!("{name}, Aufbau der Beispielbibliothek, ohne Beleg"), spec })
}

/// Außenwand aus dem Wandtyp. Ohne Wandtyp passt ein gedämmtes Mauerwerk zur
/// gezeichneten Dicke, sofern es eines gibt.
pub(super) fn aussenwand(typ: Option<&detail::Spec>, dicke_mm: f64) -> Result<Annahme, String> {
    let passt = |s: &detail::Spec| (f64::from(s.total()) - dicke_mm).abs() < 0.1;
    let (s, quelle) = match typ {
        Some(s) if passt(s) => (s.clone(), format!("Schichten aus dem Wandtyp, {OHNE_BELEG}")),
        _ => {
            let s = detail::Spec::for_wall(dicke_mm as f32);
            if !passt(&s) {
                return Err(format!("Für {dicke_mm:.0} mm Wanddicke gibt es keinen Startaufbau"));
            }
            (s, format!("Gedämmtes Mauerwerk in der gezeichneten Dicke, {OHNE_BELEG}"))
        }
    };
    let mut schichten = vec![];
    for (rolle, name, mm) in s.layers() {
        let stoff = match rolle {
            "EXTERIOR_RENDER" => "A",
            "MINERAL_WOOL" => "M",
            "WOOD_FIBRE" => "H",
            "MASONRY" => "Z",
            "REINFORCED_CONCRETE" => "B",
            "CLT" => "C",
            "INTERIOR_PLASTER" => "I",
            _ => return Err(format!("Für {name} gibt es keine Wärmeleitfähigkeit")),
        };
        if mm > 0. {
            schichten.push(schicht(stoff, f64::from(mm)));
        }
    }
    mit_schichten("AW01", schichten, quelle).ok_or_else(|| "Startaufbau fehlt".into())
}
/// Massive Innenwand mit 10 mm Putz je Seite in der gezeichneten Dicke.
pub(super) fn innenwand(dicke_mm: f64) -> Result<Annahme, String> {
    let kern = dicke_mm - 20.;
    if kern < 30. {
        return Err(format!("Für {dicke_mm:.0} mm Wanddicke gibt es keinen Startaufbau"));
    }
    mit_schichten(
        "IW02",
        vec![schicht("K", 10.), schicht("Y", kern), schicht("K", 10.)],
        format!("Verputztes Mauerwerk in der gezeichneten Dicke, {OHNE_BELEG}"),
    )
    .ok_or_else(|| "Startaufbau fehlt".into())
}
/// Gedämmtes Dach aus dem Dachtyp des Projekts. Deckung, Lattung, Kies und
/// Hinterlüftung zählen nicht.
pub(super) fn dach(typ: &Dachtyp) -> Option<Annahme> {
    let schichten: Vec<Ply> = (typ.schichten.iter())
        .filter_map(|&(name, mm)| {
            let holz = |stoff| Ply {
                parallel: Some(Branch { material: "T".into(), fraction: 0.105 }),
                ..schicht(stoff, mm)
            };
            Some(match name {
                "Sparren mit Mineralwolle" => holz("M"),
                "Sparren mit Holzfaser" => holz("H"),
                "Holzfaserunterdeckplatte" | "Holzfaserdämmung" => schicht("H", mm),
                "Gefälledämmung" => schicht("X", mm),
                "Gipskarton" => schicht("P", mm),
                "Stahlbeton" => schicht("B", mm),
                "Brettsperrholz" => schicht("C", mm),
                n if n.starts_with("Abdichtung") => schicht("D", mm),
                n if n.starts_with("Dampfsperre") => schicht("V", mm),
                _ => return None,
            })
        })
        .collect();
    let a = mit_schichten("DA01", schichten, format!("Schichten aus dem Dachtyp „{}“, {OHNE_BELEG}", typ.name))?;
    daemmschicht(&a.spec).map(|_| ())?;
    Some(a)
}

/// Dickste Schicht aus Dämmstoff. Ab 0,06 W/(m·K) gilt ein Stoff hier nicht
/// mehr als Dämmung.
fn daemmschicht(s: &Spec) -> Option<usize> {
    (s.part.layers.iter().enumerate())
        .filter(|(_, l)| s.materials.get(&l.material).is_some_and(|m| m.lambda <= 0.06))
        .max_by(|a, b| a.1.mm.total_cmp(&b.1.mm))
        .map(|(i, _)| i)
}
/// Derselbe Aufbau mit dickerer Dämmung. `None` ohne Dämmschicht.
pub(super) fn mehr_daemmung(s: &Spec, mm: f64) -> Option<Spec> {
    let i = daemmschicht(s)?;
    let mut s = s.clone();
    s.part.layers[i].mm += mm;
    Some(s)
}
