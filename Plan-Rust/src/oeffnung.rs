//! Öffnung und Verschattung (BIM-14). Türen und Fenster bleiben Bauteile der
//! Zeichnung (`kern::Item` mit Bezugswand). Ihre Spanne auf der Wandachse,
//! Höhe und Brüstung sind die Rohbauöffnung und damit die Wandaussparung.
//! Dieses Modul ergänzt je Öffnung eine [`Ausstattung`]: Flügelteilung,
//! Anschlag, Rahmenprofil und Verschattung. Stockmaß, lichtes Maß, Kasten,
//! Behang und die Zeile der Bestellliste werden bei jedem Lesen aus der
//! Rohbauöffnung und der Ausstattung berechnet ([`masse`]). Es gibt dafür
//! keinen zweiten gespeicherten Wert, der nach einer Breitenänderung
//! abweichen könnte.
//!
//! Öffnungen ohne Ausstattung verhalten sich wie bisher. Alte Projekte laden
//! unverändert. Änderungen laufen ausschließlich über [`auftrag::Auftrag`],
//! damit Hand- und Agentenänderungen denselben geprüften und mit Strg+Z
//! zurücknehmbaren Weg nehmen. Alle Maße in Metern.
//!
//! Die hinterlegten Bauarten sind synthetische Beispiele ohne Herstellerbezug.
use crate::detail::Book;
use crate::kern::{Doc, Item, Kind, Pt};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub(crate) mod ansicht;
pub(crate) mod auftrag;
pub(crate) mod bedienung;
pub(crate) mod reihe;
pub(crate) mod wandform;
pub(crate) mod werkzeug;
#[cfg(test)]
mod bedientest;
#[cfg(test)]
mod reihentest;
#[cfg(test)]
mod tests;

pub(crate) use auftrag::Auftrag;
pub(crate) use reihe::REIHENAUFTRAG;

type R<T> = Result<T, String>;

/// Kleinste lichte Breite und Höhe sowie kleinste Flügelbreite.
pub(crate) const MINDESTLICHT: f64 = 0.2;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Seite {
    #[default]
    Links,
    Rechts,
}
impl Seite {
    pub fn andere(self) -> Self {
        match self {
            Self::Links => Self::Rechts,
            Self::Rechts => Self::Links,
        }
    }
    pub fn titel(self) -> &'static str {
        match self {
            Self::Links => "links",
            Self::Rechts => "rechts",
        }
    }
}

/// Wohin die Flügel aufgehen, bezogen auf die Außenseite der Öffnung.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Richtung {
    #[default]
    Innen,
    Aussen,
}
impl Richtung {
    pub fn andere(self) -> Self {
        match self {
            Self::Innen => Self::Aussen,
            Self::Aussen => Self::Innen,
        }
    }
    pub fn titel(self) -> &'static str {
        match self {
            Self::Innen => "nach innen",
            Self::Aussen => "nach außen",
        }
    }
}

/// Seite der Bezugswand. Plus liegt in Richtung der Normalen (−uy, ux) der
/// Wandachse von A nach B.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Wandseite {
    #[default]
    Plus,
    Minus,
}
impl Wandseite {
    pub fn vorzeichen(self) -> f64 {
        match self {
            Self::Plus => 1.,
            Self::Minus => -1.,
        }
    }
    pub fn andere(self) -> Self {
        match self {
            Self::Plus => Self::Minus,
            Self::Minus => Self::Plus,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fluegelart {
    Fest,
    Dreh,
    Kipp,
    #[default]
    DrehKipp,
    Schiebe,
    Hebeschiebe,
    // BIM-39: nur für Türen und Tore.
    /// Schlägt nach beiden Seiten.
    Pendel,
    /// Zweiteiliges Blatt, faltet sich zur Bandseite.
    Falt,
    /// Schiebeflügel, der in der Wand verschwindet.
    Tasche,
    /// Tor aus Sektionen, läuft unter die Decke.
    Sektional,
    /// Tor, das sich über dem Sturz aufrollt.
    Roll,
    /// Einteiliges Tor, schwingt unter die Decke.
    Schwing,
}
impl Fluegelart {
    /// BIM-39: Arten für Türen, danach die Tore.
    pub const TUER: [Self; 6] = [Self::Dreh, Self::Schiebe, Self::Tasche, Self::Pendel, Self::Falt, Self::Fest];
    pub const TOR: [Self; 3] = [Self::Sektional, Self::Roll, Self::Schwing];
    pub const ALLE: [Self; 6] = [Self::Fest, Self::Dreh, Self::Kipp, Self::DrehKipp, Self::Schiebe, Self::Hebeschiebe];
    pub fn titel(self) -> &'static str {
        match self {
            Self::Fest => "fest",
            Self::Dreh => "Dreh",
            Self::Kipp => "Kipp",
            Self::DrehKipp => "Dreh-Kipp",
            Self::Schiebe => "Schiebe",
            Self::Hebeschiebe => "Hebeschiebe",
            Self::Pendel => "Pendel",
            Self::Falt => "Falt",
            Self::Tasche => "Schiebe in der Wand",
            Self::Sektional => "Sektionaltor",
            Self::Roll => "Rolltor",
            Self::Schwing => "Schwingtor",
        }
    }
    pub fn kurz(self) -> &'static str {
        match self {
            Self::Fest => "F",
            Self::Dreh => "D",
            Self::Kipp => "K",
            Self::DrehKipp => "DK",
            Self::Schiebe => "S",
            Self::Hebeschiebe => "HS",
            Self::Pendel => "PD",
            Self::Falt => "FA",
            Self::Tasche => "SW",
            Self::Sektional => "ST",
            Self::Roll => "RT",
            Self::Schwing => "SG",
        }
    }
    pub fn schiebt(self) -> bool {
        matches!(self, Self::Schiebe | Self::Hebeschiebe | Self::Tasche)
    }
    pub fn dreht(self) -> bool {
        matches!(self, Self::Dreh | Self::DrehKipp)
    }
    /// BIM-39: Garagentor. Es füllt die Öffnung allein.
    pub fn tor(self) -> bool {
        matches!(self, Self::Sektional | Self::Roll | Self::Schwing)
    }
    /// BIM-39: Arten mit eigenem Grundrisssymbol, nur für Türen und Tore.
    pub fn nur_tuer(self) -> bool {
        self.tor() || matches!(self, Self::Pendel | Self::Falt | Self::Tasche)
    }
}

fn eins() -> f64 {
    1.
}
fn ist_eins(v: &f64) -> bool {
    (*v - 1.).abs() < 1e-12
}

/// Ein Flügel oder festes Feld. Die Reihenfolge und das Band gelten in der
/// Ansicht von innen, von links nach rechts. Bei Schiebeflügeln nennt `band`
/// die Seite, zu der der Flügel aufgeschoben wird.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fluegel {
    pub art: Fluegelart,
    #[serde(default)]
    pub band: Seite,
    /// Anteil an der Breite, bezogen auf die Summe aller Anteile.
    #[serde(default = "eins", skip_serializing_if = "ist_eins")]
    pub anteil: f64,
}
impl Fluegel {
    pub const fn neu(art: Fluegelart, band: Seite) -> Self {
        Self { art, band, anteil: 1. }
    }
}

/// Rahmenprofil (Stock, Blendrahmen oder Zarge).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rahmen {
    /// Ansichtsbreite des Rahmens.
    pub ansicht: f64,
    /// Bautiefe quer zur Wand.
    pub tiefe: f64,
    /// Einbaufuge seitlich und oben zwischen Rohbau und Stock.
    pub fuge: f64,
    /// Fuge unten, etwa für Fensterbankanschluss. Null bei Türen.
    pub fuge_unten: f64,
    /// Ansichtsbreite eines Pfostens zwischen zwei Flügeln.
    pub pfosten: f64,
}
impl Rahmen {
    pub fn pruefe(&self) -> R<()> {
        let ok = |v: f64, lo: f64, hi: f64| v.is_finite() && (lo..=hi).contains(&v);
        if !ok(self.ansicht, 0.02, 0.3) {
            return Err("Die Ansichtsbreite des Rahmens liegt zwischen 2 und 30 cm.".into());
        }
        if !ok(self.tiefe, 0.03, 0.5) {
            return Err("Die Bautiefe des Rahmens liegt zwischen 3 und 50 cm.".into());
        }
        if !ok(self.fuge, 0., 0.05) || !ok(self.fuge_unten, 0., 0.1) {
            return Err("Die Einbaufuge liegt zwischen 0 und 5 cm, unten bis 10 cm.".into());
        }
        if !ok(self.pfosten, 0., 0.3) {
            return Err("Die Pfostenbreite liegt zwischen 0 und 30 cm.".into());
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verschattungsart {
    Rollladen,
    Raffstore,
    Fensterladen,
}
impl Verschattungsart {
    pub const ALLE: [Self; 3] = [Self::Rollladen, Self::Raffstore, Self::Fensterladen];
    pub fn titel(self) -> &'static str {
        match self {
            Self::Rollladen => "Rollladen",
            Self::Raffstore => "Raffstore",
            Self::Fensterladen => "Fensterladen",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kastenlage {
    /// Auf dem Stock in der Rohbauöffnung. Der Stock wird um die Kastenhöhe niedriger.
    Aufsatz,
    /// Vor dem Stock in der äußeren Laibung. Das Stockmaß bleibt.
    Vorbau,
    /// Im Sturz über der Öffnung.
    Sturz,
}
impl Kastenlage {
    pub const ALLE: [Self; 3] = [Self::Aufsatz, Self::Vorbau, Self::Sturz];
    pub fn titel(self) -> &'static str {
        match self {
            Self::Aufsatz => "Aufsatzkasten",
            Self::Vorbau => "Vorbaukasten",
            Self::Sturz => "Sturzkasten",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Kasten {
    pub lage: Kastenlage,
    pub hoehe: f64,
    pub tiefe: f64,
}

/// Verschattung mit Bezug zur Öffnung. Länge des Kastens, Behang und
/// Ladenmaße folgen der Öffnung und werden nicht gespeichert.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Verschattung {
    pub art: Verschattungsart,
    /// Rollladen und Raffstore haben einen Kasten, Fensterläden nicht.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kasten: Option<Kasten>,
    /// Ansichtsbreite einer Führungsschiene.
    #[serde(default)]
    pub fuehrung: f64,
}
impl Verschattung {
    /// Übliche Vorgabe je Art.
    pub fn vorgabe(art: Verschattungsart) -> Self {
        match art {
            Verschattungsart::Rollladen => Self {
                art,
                kasten: Some(Kasten { lage: Kastenlage::Aufsatz, hoehe: 0.22, tiefe: 0.24 }),
                fuehrung: 0.05,
            },
            Verschattungsart::Raffstore => Self {
                art,
                kasten: Some(Kasten { lage: Kastenlage::Vorbau, hoehe: 0.24, tiefe: 0.13 }),
                fuehrung: 0.025,
            },
            Verschattungsart::Fensterladen => Self { art, kasten: None, fuehrung: 0. },
        }
    }
    pub fn text(&self) -> String {
        match self.kasten {
            Some(k) => format!("{} · {}", self.art.titel(), k.lage.titel()),
            None => self.art.titel().into(),
        }
    }
}

/// Ausstattung einer Tür oder eines Fensters.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ausstattung {
    /// Kennung der Bauart, aus der die Ausstattung stammt.
    pub vorlage: String,
    pub fluegel: Vec<Fluegel>,
    /// Öffnungsrichtung der Fensterflügel. Bei Türen gilt die Öffnungsseite
    /// des Bauteils in der Zeichnung.
    #[serde(default)]
    pub richtung: Richtung,
    /// Welche Wandseite an dieser Öffnung außen ist.
    #[serde(default)]
    pub aussen: Wandseite,
    pub rahmen: Rahmen,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verschattung: Option<Verschattung>,
    /// BIM-39: Beschlag, Schließung, Schutz, Antrieb und Raumbedarf.
    #[serde(default, skip_serializing_if = "crate::tuer::Tuerangaben::is_empty")]
    pub tuer: crate::tuer::Tuerangaben,
}

/// Eine hinterlegte Bauart.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Vorlage {
    pub id: &'static str,
    pub titel: &'static str,
    pub kind: Kind,
    /// Übliche Rohbaumaße: Breite, Höhe, Brüstung.
    pub masse: [f64; 3],
    pub fluegel: Vec<Fluegel>,
    pub rahmen: Rahmen,
}
impl Vorlage {
    pub fn ausstattung(&self) -> Ausstattung {
        Ausstattung {
            vorlage: self.id.into(),
            fluegel: self.fluegel.clone(),
            richtung: Richtung::Innen,
            aussen: Wandseite::Plus,
            rahmen: self.rahmen,
            verschattung: None,
            tuer: crate::tuer::Tuerangaben {
                raumbedarf: self.fluegel.iter().find_map(|f| crate::tuer::raumbedarf(f.art)),
                ..Default::default()
            },
        }
    }
}

pub(crate) const STANDARD_FENSTER: &str = "fenster_dk";
pub(crate) const STANDARD_TUER: &str = "tuer_innen";
pub(crate) const BAUARTEN: [&str; 18] = [
    "fenster_dk",
    "fenster_2",
    "fenster_3",
    "fenster_fest",
    "fenstertuer",
    "hebeschiebe",
    "schiebefenster",
    "tuer_innen",
    "tuer_haus",
    "tuer_2",
    "tuer_schiebe",
    // BIM-39
    "tuer_tasche",
    "tuer_pendel",
    "tuer_falt",
    "tuer_glas",
    "tor_sektional",
    "tor_roll",
    "tor_schwing",
];

pub(crate) fn standard(kind: Kind) -> &'static str {
    if kind == Kind::Door {
        STANDARD_TUER
    } else {
        STANDARD_FENSTER
    }
}

/// Bauart nach Kennung.
pub(crate) fn vorlage(id: &str) -> Option<Vorlage> {
    use Fluegelart::*;
    use Seite::*;
    let fenster = Rahmen { ansicht: 0.08, tiefe: 0.08, fuge: 0.015, fuge_unten: 0.03, pfosten: 0.1 };
    let bodentief = Rahmen { fuge_unten: 0., ..fenster };
    let zarge = Rahmen { ansicht: 0.03, tiefe: 0.1, fuge: 0.01, fuge_unten: 0., pfosten: 0. };
    let tor = Rahmen { ansicht: 0.05, tiefe: 0.06, ..zarge };
    let f = Fluegel::neu;
    Some(match id {
        "fenster_dk" => Vorlage {
            id: "fenster_dk",
            titel: "Fenster einflügelig Dreh-Kipp",
            kind: Kind::Window,
            masse: [1.01, 1.385, 0.9],
            fluegel: vec![f(DrehKipp, Links)],
            rahmen: fenster,
        },
        "fenster_2" => Vorlage {
            id: "fenster_2",
            titel: "Fenster zweiflügelig",
            kind: Kind::Window,
            masse: [1.51, 1.385, 0.9],
            fluegel: vec![f(Dreh, Links), f(DrehKipp, Rechts)],
            rahmen: fenster,
        },
        "fenster_3" => Vorlage {
            id: "fenster_3",
            titel: "Fenster dreiteilig mit festem Mittelfeld",
            kind: Kind::Window,
            masse: [2.51, 1.385, 0.9],
            fluegel: vec![f(DrehKipp, Links), f(Fest, Links), f(DrehKipp, Rechts)],
            rahmen: fenster,
        },
        "fenster_fest" => Vorlage {
            id: "fenster_fest",
            titel: "Festverglasung",
            kind: Kind::Window,
            masse: [1.26, 1.385, 0.9],
            fluegel: vec![f(Fest, Links)],
            rahmen: fenster,
        },
        "fenstertuer" => Vorlage {
            id: "fenstertuer",
            titel: "Fenstertür Dreh-Kipp",
            kind: Kind::Window,
            masse: [1.01, 2.26, 0.],
            fluegel: vec![f(DrehKipp, Links)],
            rahmen: bodentief,
        },
        "hebeschiebe" => Vorlage {
            id: "hebeschiebe",
            titel: "Hebeschiebeanlage zweiteilig",
            kind: Kind::Window,
            masse: [2.51, 2.26, 0.],
            fluegel: vec![f(Hebeschiebe, Rechts), f(Fest, Links)],
            rahmen: Rahmen { ansicht: 0.09, tiefe: 0.18, pfosten: 0., ..bodentief },
        },
        "schiebefenster" => Vorlage {
            id: "schiebefenster",
            titel: "Schiebefenster zweiteilig",
            kind: Kind::Window,
            masse: [1.76, 1.26, 0.9],
            fluegel: vec![f(Schiebe, Rechts), f(Schiebe, Links)],
            rahmen: Rahmen { pfosten: 0., ..fenster },
        },
        "tuer_innen" => Vorlage {
            id: "tuer_innen",
            titel: "Innentür Drehflügel",
            kind: Kind::Door,
            masse: [0.885, 2.01, 0.],
            fluegel: vec![f(Dreh, Links)],
            rahmen: zarge,
        },
        "tuer_haus" => Vorlage {
            id: "tuer_haus",
            titel: "Haustür",
            kind: Kind::Door,
            masse: [1.135, 2.26, 0.],
            fluegel: vec![f(Dreh, Links)],
            rahmen: Rahmen { ansicht: 0.08, tiefe: 0.08, fuge: 0.015, ..zarge },
        },
        "tuer_2" => Vorlage {
            id: "tuer_2",
            titel: "Tür zweiflügelig",
            kind: Kind::Door,
            masse: [1.76, 2.135, 0.],
            fluegel: vec![f(Dreh, Links), f(Dreh, Rechts)],
            rahmen: zarge,
        },
        "tuer_schiebe" => Vorlage {
            id: "tuer_schiebe",
            titel: "Schiebetür vor der Wand",
            kind: Kind::Door,
            masse: [0.885, 2.01, 0.],
            fluegel: vec![f(Schiebe, Links)],
            rahmen: zarge,
        },
        // BIM-39: weitere Innentüren, Glastür für Trennwände und Garagentore.
        "tuer_tasche" => Vorlage {
            id: "tuer_tasche",
            titel: "Schiebetür in der Wand",
            kind: Kind::Door,
            masse: [0.885, 2.01, 0.],
            fluegel: vec![f(Tasche, Links)],
            rahmen: zarge,
        },
        "tuer_pendel" => Vorlage {
            id: "tuer_pendel",
            titel: "Pendeltür",
            kind: Kind::Door,
            masse: [1.01, 2.135, 0.],
            fluegel: vec![f(Pendel, Links)],
            rahmen: zarge,
        },
        "tuer_falt" => Vorlage {
            id: "tuer_falt",
            titel: "Falttür",
            kind: Kind::Door,
            masse: [0.885, 2.01, 0.],
            fluegel: vec![f(Falt, Links)],
            rahmen: zarge,
        },
        "tuer_glas" => Vorlage {
            id: "tuer_glas",
            titel: "Glastür Drehflügel",
            kind: Kind::Door,
            masse: [1., 2.1, 0.],
            fluegel: vec![f(Dreh, Links)],
            rahmen: Rahmen { tiefe: 0.08, ..zarge },
        },
        "tor_sektional" => Vorlage {
            id: "tor_sektional",
            titel: "Sektionaltor",
            kind: Kind::Door,
            masse: [2.5, 2.125, 0.],
            fluegel: vec![f(Sektional, Links)],
            rahmen: tor,
        },
        "tor_roll" => Vorlage {
            id: "tor_roll",
            titel: "Rolltor",
            kind: Kind::Door,
            masse: [2.5, 2.125, 0.],
            fluegel: vec![f(Roll, Links)],
            rahmen: tor,
        },
        "tor_schwing" => Vorlage {
            id: "tor_schwing",
            titel: "Schwingtor",
            kind: Kind::Door,
            masse: [2.5, 2.125, 0.],
            fluegel: vec![f(Schwing, Links)],
            rahmen: tor,
        },
        _ => return None,
    })
}

/// Alle Bauarten für Türen oder Fenster.
pub(crate) fn bauarten(kind: Kind) -> Vec<Vorlage> {
    BAUARTEN.iter().filter_map(|id| vorlage(id)).filter(|v| v.kind == kind).collect()
}

/// Bezug eines eingegebenen Maßes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Bezug {
    /// Wandaussparung.
    #[default]
    Rohbau,
    /// Rahmenaußenmaß und damit Bestellmaß.
    Stock,
    /// Lichtes Maß im Rahmen.
    Licht,
}
impl Bezug {
    pub const ALLE: [Self; 3] = [Self::Rohbau, Self::Stock, Self::Licht];
    pub fn titel(self) -> &'static str {
        match self {
            Self::Rohbau => "Rohbau",
            Self::Stock => "Stock",
            Self::Licht => "Licht",
        }
    }
}

/// Alle abgeleiteten Maße einer Öffnung. Höhenlagen über dem Rohboden des
/// Geschosses, auf dem die Bezugswand steht.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Masse {
    /// Wandaussparung, Breite × Höhe.
    pub rohbau: [f64; 2],
    /// Rahmenaußenmaß, zugleich Bestellmaß.
    pub stock: [f64; 2],
    /// Lichtes Maß im Rahmen. Bei Türen die lichte Durchgangsbreite und -höhe.
    pub licht: [f64; 2],
    pub bruestung: f64,
    /// Unterkante Sturz.
    pub sturz: f64,
    /// Unter- und Oberkante des Stocks.
    pub stock_z: [f64; 2],
    /// Je Flügel: Abstand der linken Kante von der linken Stockaußenkante
    /// (Ansicht von innen) und Breite.
    pub fluegel: Vec<(f64, f64)>,
    /// Kasten: Länge, Höhe, Tiefe.
    pub kasten: Option<[f64; 3]>,
    /// Unter- und Oberkante des Kastens.
    pub kasten_z: [f64; 2],
    /// Behang: Breite × Höhe.
    pub behang: Option<[f64; 2]>,
    /// Fensterläden: Anzahl und Maß eines Ladens, Breite × Höhe.
    pub laden: Option<(u32, [f64; 2])>,
    /// Aufweitung einer schrägen Laibung außen, links und rechts in der
    /// Ansicht von innen (BIM-10). Null ohne Wandform.
    pub laibung: [f64; 2],
}

impl Ausstattung {
    fn aufsatz(&self) -> f64 {
        match self.verschattung.and_then(|v| v.kasten) {
            Some(k) if k.lage == Kastenlage::Aufsatz => k.hoehe,
            _ => 0.,
        }
    }
    /// Zuschlag vom lichten Maß zum Stock in der Höhe: Türen haben unten
    /// keinen Rahmen.
    fn rahmen_hoch(&self, kind: Kind) -> f64 {
        if kind == Kind::Door {
            self.rahmen.ansicht
        } else {
            2. * self.rahmen.ansicht
        }
    }
    /// Rohbaumaß zu einem Maß mit anderem Bezug. Umkehrung von [`masse`].
    pub(crate) fn rohbau_breite(&self, bezug: Bezug, b: f64) -> f64 {
        let r = &self.rahmen;
        match bezug {
            Bezug::Rohbau => b,
            Bezug::Stock => b + 2. * r.fuge,
            Bezug::Licht => b + 2. * r.fuge + 2. * r.ansicht,
        }
    }
    pub(crate) fn rohbau_hoehe(&self, bezug: Bezug, kind: Kind, h: f64) -> f64 {
        let r = &self.rahmen;
        let zuschlag = r.fuge + r.fuge_unten + self.aufsatz();
        match bezug {
            Bezug::Rohbau => h,
            Bezug::Stock => h + zuschlag,
            Bezug::Licht => h + zuschlag + self.rahmen_hoch(kind),
        }
    }
    /// Text der Teilung, etwa „DK links | fest | DK rechts“.
    pub(crate) fn teilung(&self) -> String {
        self.fluegel
            .iter()
            .map(|f| match f.art {
                Fluegelart::Fest => "fest".to_owned(),
                Fluegelart::Kipp => "Kipp".to_owned(),
                a => format!("{} {}", a.titel(), f.band.titel()),
            })
            .collect::<Vec<_>>()
            .join(" | ")
    }
    /// Die Öffnung hat keinen Drehflügel. Der Grundriss zeigt dann keinen
    /// Türbogen.
    pub(crate) fn schiebt(&self) -> bool {
        self.fluegel.iter().any(|f| f.art.schiebt())
    }
    /// Spiegelt die Teilung: Reihenfolge und Bänder wechseln die Seite.
    pub(crate) fn spiegeln(&mut self) {
        self.fluegel.reverse();
        for f in &mut self.fluegel {
            f.band = f.band.andere();
        }
    }
}

/// Stockmaß, lichtes Maß, Flügel, Kasten und Behang aus Rohbauöffnung und
/// Ausstattung. Reine Funktion ohne Prüfung.
pub(crate) fn masse(item: &Item, a: &Ausstattung) -> Masse {
    masse_mit(item, a, [a.rahmen.fuge, a.rahmen.fuge, a.rahmen.fuge_unten])
}

/// Wie [`masse`] mit eigenen Fugen `[seitlich, oben, unten]` (DET-05).
pub(crate) fn masse_mit(item: &Item, a: &Ausstattung, [seitlich, oben, unten]: [f64; 3]) -> Masse {
    let r = &a.rahmen;
    let rohbau = [item.a.dist(item.b), item.height];
    let aufsatz = a.aufsatz();
    let stock = [rohbau[0] - 2. * seitlich, rohbau[1] - oben - unten - aufsatz];
    let licht = [stock[0] - 2. * r.ansicht, stock[1] - a.rahmen_hoch(item.kind)];
    let stock_unten = item.sill + unten;
    let sturz = item.sill + item.height;
    // Zwischen zwei Flügeln steht ein Pfosten, außer einer von beiden schiebt.
    let n = a.fluegel.len();
    let pfosten: Vec<f64> = (0..n.saturating_sub(1))
        .map(|i| {
            if a.fluegel[i].art.schiebt() || a.fluegel[i + 1].art.schiebt() {
                0.
            } else {
                r.pfosten
            }
        })
        .collect();
    let frei = licht[0] - pfosten.iter().sum::<f64>();
    let summe: f64 = a.fluegel.iter().map(|f| f.anteil).sum();
    let mut x = r.ansicht;
    let mut fluegel = Vec::with_capacity(n);
    for (i, f) in a.fluegel.iter().enumerate() {
        let b = if summe > 0. { frei * f.anteil / summe } else { 0. };
        fluegel.push((x, b));
        x += b + pfosten.get(i).copied().unwrap_or(0.);
    }
    let mut m = Masse {
        rohbau,
        stock,
        licht,
        bruestung: item.sill,
        sturz,
        stock_z: [stock_unten, stock_unten + stock[1]],
        fluegel,
        kasten: None,
        kasten_z: [0., 0.],
        behang: None,
        laden: None,
        laibung: [0., 0.],
    };
    if let Some(v) = a.verschattung {
        match v.kasten {
            Some(k) => {
                let (laenge, z, behang_h) = match k.lage {
                    Kastenlage::Aufsatz => (stock[0], m.stock_z[1], stock[1]),
                    Kastenlage::Vorbau => (stock[0], sturz - oben - k.hoehe, stock[1] - k.hoehe),
                    Kastenlage::Sturz => (rohbau[0], sturz, stock[1]),
                };
                m.kasten = Some([laenge, k.hoehe, k.tiefe]);
                m.kasten_z = [z, z + k.hoehe];
                // Der Behang läuft je Seite zur Hälfte in der Führungsschiene.
                m.behang = Some([stock[0] - v.fuehrung, behang_h]);
            }
            None => {
                let anzahl = if rohbau[0] > 0.9 { 2 } else { 1 };
                m.laden = Some((anzahl, [rohbau[0] / anzahl as f64, rohbau[1]]));
            }
        }
    }
    m
}

pub(crate) fn kennung(item: &Item) -> String {
    format!("{}-{:02}", if item.kind == Kind::Window { "F" } else { "T" }, item.id)
}

/// Prüft eine Ausstattung an ihrer Öffnung und Bezugswand.
pub(crate) fn pruefe(item: &Item, wand: &Item, a: &Ausstattung) -> R<()> {
    let wer = kennung(item);
    a.rahmen.pruefe().map_err(|e| format!("{wer}: {e}"))?;
    if a.fluegel.is_empty() || a.fluegel.len() > 6 {
        return Err(format!("{wer}: Eine Öffnung hat zwischen einem und sechs Flügeln."));
    }
    if a.fluegel.iter().any(|f| !f.anteil.is_finite() || !(0.1..=10.).contains(&f.anteil)) {
        return Err(format!("{wer}: Der Breitenanteil eines Flügels liegt zwischen 0,1 und 10."));
    }
    if item.kind == Kind::Door {
        if a.fluegel.iter().any(|f| !Fluegelart::TUER.contains(&f.art) && !f.art.tor()) {
            return Err(format!(
                "{wer}: Türflügel sind Dreh-, Pendel-, Falt- oder Schiebeflügel, ein Tor oder ein festes Seitenteil."
            ));
        }
        if a.fluegel.len() > 1 && a.fluegel.iter().any(|f| f.art.tor()) {
            return Err(format!("{wer}: Ein Tor füllt die Öffnung allein. Weitere Felder entfernen."));
        }
        if a.fluegel.iter().all(|f| f.art == Fluegelart::Fest) {
            return Err(format!("{wer}: Eine Tür braucht mindestens einen beweglichen Flügel."));
        }
    } else if a.fluegel.iter().any(|f| f.art.nur_tuer()) {
        return Err(format!("{wer}: Diese Flügelart gibt es nur für Türen und Tore."));
    } else if a.schiebt() && a.fluegel.len() < 2 {
        return Err(format!("{wer}: Eine Schiebeanlage braucht mindestens zwei Felder."));
    }
    a.tuer.pruefe(a).map_err(|e| format!("{wer}: {e}"))?; // BIM-39
    let m = masse(item, a);
    if m.licht[0] < MINDESTLICHT || m.licht[1] < MINDESTLICHT {
        return Err(format!(
            "{wer}: Mit Rahmen, Fuge und Kasten bleibt ein lichtes Maß von {} × {} m. Mindestens 20 cm.",
            komma(m.licht[0], 3),
            komma(m.licht[1], 3)
        ));
    }
    if m.fluegel.iter().any(|f| f.1 < MINDESTLICHT) {
        return Err(format!("{wer}: Ein Flügel wird schmaler als 20 cm. Breite oder Teilung ändern."));
    }
    if let Some(v) = a.verschattung {
        let ok = |x: f64, lo: f64, hi: f64| x.is_finite() && (lo..=hi).contains(&x);
        match (v.art, v.kasten) {
            (Verschattungsart::Fensterladen, Some(_)) => {
                return Err(format!("{wer}: Fensterläden haben keinen Kasten."));
            }
            (Verschattungsart::Fensterladen, None) => {}
            (_, None) => return Err(format!("{wer}: {} braucht einen Kasten.", v.art.titel())),
            (_, Some(k)) => {
                if !ok(k.hoehe, 0.1, 0.5) || !ok(k.tiefe, 0.08, 0.5) {
                    return Err(format!("{wer}: Der Kasten ist 10 bis 50 cm hoch und 8 bis 50 cm tief."));
                }
                if !ok(v.fuehrung, 0.015, 0.15) {
                    return Err(format!("{wer}: Die Führungsschiene ist 1,5 bis 15 cm breit."));
                }
                if k.lage == Kastenlage::Sturz && m.kasten_z[1] > wand.height + 1e-9 {
                    return Err(format!(
                        "{wer}: Der Sturzkasten reicht über die Wand {} hinaus.",
                        wand.id
                    ));
                }
                if m.behang.is_some_and(|b| b[0] < 0.1 || b[1] < 0.1) {
                    return Err(format!("{wer}: Für den Behang bleibt kein Platz."));
                }
            }
        }
    }
    Ok(())
}

pub(crate) fn komma(v: f64, stellen: usize) -> String {
    format!("{v:.stellen$}").replace('.', ",")
}
/// Maß in Millimetern ohne Nachkommastellen, etwa „1 010“ als „1010“.
pub(crate) fn mm(v: f64) -> String {
    format!("{:.0}", v * 1000.)
}

/// Ausstattungen aller Öffnungen nach Bauteilkennung. Kennungen sind über
/// alle Geschosse eindeutig.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Oeffnungen(pub(crate) BTreeMap<u32, Ausstattung>);

impl Oeffnungen {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub(crate) fn zu(&self, id: u32) -> Option<&Ausstattung> {
        self.0.get(&id)
    }
    /// Die Kopie einer Öffnung bekommt dieselbe Ausstattung wie das Original.
    pub(crate) fn kopieren(&mut self, von: u32, nach: u32) {
        if let Some(a) = self.0.get(&von).cloned() {
            self.0.insert(nach, a);
        }
    }
    /// Entfernt Ausstattungen, deren Öffnung es nicht mehr gibt.
    pub(crate) fn abgleichen(&mut self, arten: &std::collections::HashMap<u32, Kind>) {
        self.0.retain(|id, _| arten.get(id).is_some_and(|k| k.is_opening()));
    }
    /// Schiebetüren, Tore und mehrflügelige Türen haben ein eigenes Grundrisssymbol
    /// anstelle des einfachen Drehbogens der Zeichnung.
    pub(crate) fn eigenes_symbol(&self, item: &Item) -> bool {
        item.kind == Kind::Door
            && self.zu(item.id).is_some_and(|a| {
                a.schiebt() || a.fluegel.len() > 1 || crate::tuer::besonders(a).is_some() // BIM-39
            })
    }
    /// Prüft alle Ausstattungen gegen die Öffnungen aller Geschosse.
    pub(crate) fn pruefe(&self, doc: &Doc, book: &Book) -> R<()> {
        for (id, a) in &self.0 {
            let plan = book.plan(doc, *id);
            let item = plan
                .items
                .iter()
                .find(|i| i.id == *id && i.kind.is_opening())
                .ok_or_else(|| format!("Die Ausstattung {id} gehört zu keiner Tür und keinem Fenster."))?;
            let wand = plan
                .items
                .iter()
                .find(|w| w.id == item.host && w.kind == Kind::Wall)
                .ok_or_else(|| format!("{}: Die Bezugswand fehlt.", kennung(item)))?;
            pruefe(item, wand, a)?;
            wandform::pruefe(doc, book, item, wand, a)?;
        }
        Ok(())
    }
}

/// Lage einer Öffnung im Grundriss mit den Richtungen für Ansicht und Symbol.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Lage {
    /// Mitte der Öffnung auf der Wandachse.
    pub mitte: Pt,
    /// Einheitsvektor nach außen.
    pub aussen: Pt,
    /// Einheitsvektor nach rechts in der Ansicht von innen.
    pub rechts: Pt,
    pub dicke: f64,
    /// Waagrechter Versatz je Meter Höhe bei einer Wand mit Anlauf.
    pub schub: Pt,
    /// Höhe, ab der `schub` zählt (Fuß der Wand).
    pub fuss: f64,
}
impl Lage {
    pub(crate) fn neu(item: &Item, wand: &Item, seite: Wandseite) -> Self {
        let l = wand.a.dist(wand.b).max(1e-12);
        let u = Pt::new((wand.b.x - wand.a.x) / l, (wand.b.y - wand.a.y) / l);
        let aussen = Pt::new(-u.y, u.x) * seite.vorzeichen();
        Self {
            mitte: (item.a + item.b) * 0.5,
            aussen,
            // Blick von innen nach außen. Auf dem Bildschirm zeigt y nach unten.
            rechts: Pt::new(-aussen.y, aussen.x),
            dicke: wand.thick,
            schub: Pt::new(0., 0.),
            fuss: 0.,
        }
    }
    /// Punkt aus Ansichtskoordinate `x` (ab Mitte nach rechts) und Abstand
    /// `t` von der Wandachse nach außen.
    pub(crate) fn punkt(&self, x: f64, t: f64) -> Pt {
        self.mitte + self.rechts * x + self.aussen * t
    }
}

fn skalar(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}

/// Anschlag einer Öffnung: Bandseite und Öffnungsrichtung. Bei Türen aus dem
/// Bauteil der Zeichnung nach DIN-Richtung (Blick von der Seite, zu der die
/// Tür aufgeht), bei Fenstern aus der Ausstattung in der Ansicht von innen.
pub(crate) fn anschlag(item: &Item, wand: &Item, a: &Ausstattung) -> (Seite, Richtung) {
    if item.kind != Kind::Door {
        // Maßgebend ist der Gehflügel: zuerst Dreh-Kipp, dann Dreh, dann der
        // erste bewegliche Flügel.
        let band = [Fluegelart::DrehKipp, Fluegelart::Dreh]
            .iter()
            .find_map(|art| a.fluegel.iter().find(|f| f.art == *art))
            .or_else(|| a.fluegel.iter().find(|f| f.art != Fluegelart::Fest))
            .map_or(Seite::Links, |f| f.band);
        return (band, a.richtung);
    }
    let lage = Lage::neu(item, wand, a.aussen);
    let s = item.leaf() - item.a;
    let richtung = if skalar(s, lage.aussen) > 0. { Richtung::Aussen } else { Richtung::Innen };
    // Der Betrachter steht auf der Öffnungsseite und blickt zur Tür.
    let rechts = Pt::new(s.y, -s.x);
    let band = if skalar(item.a - lage.mitte, rechts) > 0. { Seite::Rechts } else { Seite::Links };
    (band, richtung)
}

/// Stellt den Anschlag ein. Bei Türen ändert sich das Bauteil der Zeichnung
/// (Bandpunkt und Öffnungsseite), bei Fenstern die Ausstattung.
pub(crate) fn anschlag_setzen(
    item: &mut Item,
    wand: &Item,
    a: &mut Ausstattung,
    band: Option<Seite>,
    richtung: Option<Richtung>,
) {
    let ist = anschlag(item, wand, a);
    let ziel = (band.unwrap_or(ist.0), richtung.unwrap_or(ist.1));
    if item.kind != Kind::Door {
        a.richtung = ziel.1;
        if ziel.0 != ist.0 {
            a.spiegeln();
        }
        return;
    }
    // BIM-39: Falttür und Schiebetür in der Wand laufen zur Bandseite der Teilung.
    if let (Some(b), [f]) = (band, a.fluegel.as_mut_slice()) {
        if matches!(f.art, Fluegelart::Falt | Fluegelart::Tasche) {
            f.band = b;
        }
    }
    for (wechsel, seite) in [(false, false), (true, false), (false, true), (true, true)] {
        let mut t = item.clone();
        if wechsel {
            t.reverse_hinge();
        }
        if seite {
            t.back_swing = !t.back_swing;
        }
        if anschlag(&t, wand, a) == ziel {
            *item = t;
            return;
        }
    }
}

/// Außenseite einer Wand aus den erkannten Räumen: die Seite ohne Raum.
/// Bei Innenwänden und frei stehenden Wänden gilt die Plusseite.
pub(crate) fn aussenseite(doc: &Doc, wand: &Item, ort: Pt) -> Wandseite {
    aussenseite_aus(&crate::raeume::mit_oeffnung(doc, None, 0), wand, ort)
}
/// Wie [`aussenseite`], mit bereits erkannten Räumen.
pub(crate) fn aussenseite_aus(raeume: &[crate::raeume::Raum], wand: &Item, ort: Pt) -> Wandseite {
    let l = wand.a.dist(wand.b).max(1e-12);
    let n = Pt::new(-(wand.b.y - wand.a.y) / l, (wand.b.x - wand.a.x) / l);
    let drin = |p: Pt| raeume.iter().any(|r| werkzeug::innen(&r.punkte, p));
    let d = wand.thick * 0.5 + 0.25;
    match (drin(ort + n * d), drin(ort + n * -d)) {
        (true, false) => Wandseite::Minus,
        _ => Wandseite::Plus,
    }
}
