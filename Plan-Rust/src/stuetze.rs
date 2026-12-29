//! Stützen und Träger (CAD-13). Eine Stütze steht mit ihrem Fußpunkt auf
//! einem Geschoss, hat einen rechteckigen, runden oder Stahlprofil-Querschnitt,
//! eine Drehung und Unter- und Oberkante mit Bezug auf das Geschoss oder die
//! Decke darüber. Ein Träger (Unterzug) verbindet zwei Punkte, meist zwei
//! Stützen, und hängt mit seiner Oberkante unter der Decke darüber. Maße in
//! Metern, Drehung in Grad gegen den Uhrzeigersinn.
//!
//! Baustoffe stammen nur lesend aus der gemeinsamen Bauteilbibliothek
//! (`Bibliothek/Bauteile.json`). Baustahl fehlt dort noch und ist hier als
//! einzige lokale Ergänzung `ST` hinterlegt. Änderungen laufen ausschließlich
//! über [`auftrag::Auftrag`], damit Hand- und Agentenänderungen denselben
//! geprüften und mit Strg+Z zurücknehmbaren Weg nehmen.
use crate::kern::Pt;
use crate::library::{components::Catalogue, Material};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::OnceLock;

pub(crate) mod ansicht;
pub(crate) mod auftrag;
pub(crate) mod bedienung;
pub(crate) mod werkzeug;
#[cfg(test)]
mod tests;

pub(crate) use auftrag::{Auftrag, Teil};

type R<T> = Result<T, String>;

/// Zwei Fußpunkte gelten unterhalb dieses Abstands als derselbe Ort.
pub(crate) const GLEICH: f64 = 1e-3;
/// Lichte Höhe, wenn das Projekt noch kein Geschossmodell hat.
pub(crate) const LICHTE_OHNE_GESCHOSS: f64 = 2.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Profilreihe {
    Hea,
    Heb,
}
impl Profilreihe {
    pub fn label(self) -> &'static str {
        match self {
            Self::Hea => "HEA",
            Self::Heb => "HEB",
        }
    }
}

/// Maße eines Breitflanschträgers in Millimetern: Höhe, Breite, Steg, Flansch.
/// Euronorm 53-62, Ausrundungen vernachlässigt.
fn profilmasse(reihe: Profilreihe, nenn: u32) -> Option<[f64; 4]> {
    Some(match (reihe, nenn) {
        (Profilreihe::Hea, 160) => [152., 160., 6., 9.],
        (Profilreihe::Hea, 200) => [190., 200., 6.5, 10.],
        (Profilreihe::Hea, 240) => [230., 240., 7.5, 12.],
        (Profilreihe::Hea, 300) => [290., 300., 8.5, 14.],
        (Profilreihe::Heb, 160) => [160., 160., 8., 13.],
        (Profilreihe::Heb, 200) => [200., 200., 9., 15.],
        (Profilreihe::Heb, 240) => [240., 240., 10., 17.],
        (Profilreihe::Heb, 300) => [300., 300., 11., 19.],
        _ => return None,
    })
}
pub const PROFILGROESSEN: [u32; 4] = [160, 200, 240, 300];

/// Querschnitt eines Stabs. Bei der Stütze liegt `breite` in lokaler x- und
/// `tiefe` in lokaler y-Richtung. Beim Träger ist `breite` quer zur Achse im
/// Grundriss und `tiefe` die Trägerhöhe.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "form", deny_unknown_fields)]
pub enum Querschnitt {
    Rechteck { breite: f64, tiefe: f64 },
    Rund { durchmesser: f64 },
    Profil { reihe: Profilreihe, nenn: u32 },
}
impl Querschnitt {
    pub(crate) fn profil(&self) -> Option<[f64; 4]> {
        match self {
            Self::Profil { reihe, nenn } => profilmasse(*reihe, *nenn).map(|m| m.map(|v| v / 1000.)),
            _ => None,
        }
    }
    /// Breite quer zur Achse beziehungsweise in lokaler x-Richtung.
    pub fn breite(&self) -> f64 {
        match self {
            Self::Rechteck { breite, .. } => *breite,
            Self::Rund { durchmesser } => *durchmesser,
            Self::Profil { .. } => self.profil().map_or(0., |m| m[1]),
        }
    }
    /// Tiefe in lokaler y-Richtung, beim Träger die Höhe.
    pub fn tiefe(&self) -> f64 {
        match self {
            Self::Rechteck { tiefe, .. } => *tiefe,
            Self::Rund { durchmesser } => *durchmesser,
            Self::Profil { .. } => self.profil().map_or(0., |m| m[0]),
        }
    }
    /// Querschnittsfläche in m².
    pub fn flaeche(&self) -> f64 {
        match self {
            Self::Rechteck { breite, tiefe } => breite * tiefe,
            Self::Rund { durchmesser } => std::f64::consts::PI * durchmesser * durchmesser / 4.,
            Self::Profil { .. } => self.profil().map_or(0., |[h, b, s, t]| 2. * b * t + (h - 2. * t) * s),
        }
    }
    /// Lesbare Kurzform, etwa „30 × 30 cm“, „Ø 30 cm“ oder „HEB 200“.
    pub fn text(&self) -> String {
        let cm = |v: f64| {
            let c = v * 100.;
            if (c - c.round()).abs() < 1e-6 {
                format!("{c:.0}")
            } else {
                format!("{c:.1}").replace('.', ",")
            }
        };
        match self {
            Self::Rechteck { breite, tiefe } => format!("{} × {} cm", cm(*breite), cm(*tiefe)),
            Self::Rund { durchmesser } => format!("Ø {} cm", cm(*durchmesser)),
            Self::Profil { reihe, nenn } => format!("{} {nenn}", reihe.label()),
        }
    }
    pub fn pruefe(&self) -> R<()> {
        let ok = |v: f64| v.is_finite() && (0.05..=2.0).contains(&v);
        match self {
            Self::Rechteck { breite, tiefe } if !ok(*breite) || !ok(*tiefe) => {
                Err("Breite und Tiefe liegen zwischen 5 cm und 2 m.".into())
            }
            Self::Rund { durchmesser } if !ok(*durchmesser) => {
                Err("Der Durchmesser liegt zwischen 5 cm und 2 m.".into())
            }
            Self::Profil { reihe, nenn } if profilmasse(*reihe, *nenn).is_none() => Err(format!(
                "{} {nenn} ist nicht hinterlegt. Verfügbar: 160, 200, 240, 300.",
                reihe.label()
            )),
            _ => Ok(()),
        }
    }
    /// Kontur um den Ursprung in lokalen Koordinaten, gegen den Uhrzeigersinn.
    /// Kreise werden mit 24 Ecken angenähert.
    pub fn kontur_lokal(&self) -> Vec<Pt> {
        match self {
            Self::Rechteck { breite, tiefe } => {
                let (x, y) = (breite / 2., tiefe / 2.);
                vec![Pt::new(-x, -y), Pt::new(x, -y), Pt::new(x, y), Pt::new(-x, y)]
            }
            Self::Rund { durchmesser } => (0..24)
                .map(|i| {
                    let w = i as f64 / 24. * std::f64::consts::TAU;
                    Pt::new(durchmesser / 2. * w.cos(), durchmesser / 2. * w.sin())
                })
                .collect(),
            Self::Profil { .. } => {
                // Doppel-T mit den Flanschen oben und unten (lokale y-Achse).
                let Some([h, b, s, t]) = self.profil() else {
                    return vec![];
                };
                let (x, y, w, f) = (b / 2., h / 2., s / 2., h / 2. - t);
                vec![
                    Pt::new(-x, -y),
                    Pt::new(x, -y),
                    Pt::new(x, -f),
                    Pt::new(w, -f),
                    Pt::new(w, f),
                    Pt::new(x, f),
                    Pt::new(x, y),
                    Pt::new(-x, y),
                    Pt::new(-x, f),
                    Pt::new(-w, f),
                    Pt::new(-w, -f),
                    Pt::new(-x, -f),
                ]
            }
        }
    }
    /// Die Kontur ist konvex (alles außer Stahlprofilen).
    pub fn konvex(&self) -> bool {
        !matches!(self, Self::Profil { .. })
    }
}

/// Wovon aus eine Höhe gemessen wird.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Bezug {
    /// Fertigfußboden des Geschosses.
    #[default]
    Geschoss,
    /// Unterkante der Decke darüber (Geschosshöhe ohne Decke).
    DeckeDarueber,
}
impl Bezug {
    pub fn label(self) -> &'static str {
        match self {
            Self::Geschoss => "Geschoss",
            Self::DeckeDarueber => "Decke darüber",
        }
    }
}

/// Höhenlage einer Kante: Bezug plus Versatz.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Kante {
    pub bezug: Bezug,
    #[serde(default)]
    pub versatz: f64,
}
impl Kante {
    pub const GESCHOSS: Self = Self { bezug: Bezug::Geschoss, versatz: 0. };
    pub const DECKE: Self = Self { bezug: Bezug::DeckeDarueber, versatz: 0. };
    pub fn z(&self, h: &Hoehen, ebene: usize) -> f64 {
        let basis = match self.bezug {
            Bezug::Geschoss => h.z(ebene),
            Bezug::DeckeDarueber => h.decke_unten(ebene),
        };
        basis + self.versatz
    }
    pub fn text(&self) -> String {
        if self.versatz.abs() < 1e-9 {
            self.bezug.label().into()
        } else {
            format!("{} {:+.2} m", self.bezug.label(), self.versatz).replace('.', ",")
        }
    }
}

/// Geschosshöhen für die Auflösung der Bezüge.
#[derive(Clone, Debug, PartialEq)]
pub struct Hoehen {
    /// Fertigfußboden je Geschoss.
    pub z: Vec<f64>,
    /// Lichte Höhe bis zur Unterkante der Decke darüber.
    pub licht: Vec<f64>,
}
impl Hoehen {
    pub fn aus(book: &crate::detail::Book) -> Self {
        match &book.house {
            Some(h) if !h.levels.is_empty() => Self {
                z: (0..h.levels.len()).map(|i| h.z(i)).collect(),
                licht: h.levels.iter().map(|l| l.clear).collect(),
            },
            _ => Self::eben(),
        }
    }
    /// Ein Geschoss auf ±0 mit Standardhöhe.
    pub fn eben() -> Self {
        Self { z: vec![0.], licht: vec![LICHTE_OHNE_GESCHOSS] }
    }
    pub fn anzahl(&self) -> usize {
        self.z.len()
    }
    pub fn z(&self, ebene: usize) -> f64 {
        self.z.get(ebene).or(self.z.last()).copied().unwrap_or(0.)
    }
    pub fn decke_unten(&self, ebene: usize) -> f64 {
        self.z(ebene) + self.licht.get(ebene).or(self.licht.last()).copied().unwrap_or(LICHTE_OHNE_GESCHOSS)
    }
}

/// Lokaler Baustoff, der in der gemeinsamen Bibliothek noch fehlt.
pub const STAHL: &str = "ST";

/// Darstellung im geschnittenen Grundriss.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Schraffur {
    /// Stahlbeton: Diagonalen mit grauer Fläche.
    Beton,
    /// Holz: Kreuzschraffur.
    Holz,
    /// Stahl: voll geschwärzt.
    Stahl,
    /// Mauerwerk und Sonstiges: einfache Diagonalen.
    Diagonal,
}

fn stoffe() -> &'static BTreeMap<String, Material> {
    static DATEN: OnceLock<BTreeMap<String, Material>> = OnceLock::new();
    DATEN.get_or_init(|| {
        let mut m = BTreeMap::new();
        for s in Catalogue::examples() {
            for (k, v) in s.materials {
                m.entry(k).or_insert(v);
            }
        }
        m
    })
}

/// Deutscher Name und Rolle jedes Bibliotheksbaustoffs (IFC-10).
pub(crate) fn baustoffrollen() -> impl Iterator<Item = (&'static str, &'static str)> {
    stoffe().values().map(|m| (m.name.split_once(" / ").map_or(m.name.as_str(), |(de, _)| de), m.role.as_str()))
}

/// Baustoff aus der Bibliothek oder die lokale Ergänzung Stahl.
#[derive(Clone, Debug, PartialEq)]
pub struct Stoff {
    pub schluessel: String,
    pub name: String,
    /// Rohdichte in kg/m³.
    pub rho: f64,
    pub schraffur: Schraffur,
    /// Aus der gemeinsamen Bibliothek (`false` nur bei Stahl).
    pub bibliothek: bool,
}
pub fn stoff(schluessel: &str) -> Option<Stoff> {
    if schluessel == STAHL {
        return Some(Stoff {
            schluessel: STAHL.into(),
            name: "Baustahl S235".into(),
            rho: 7850.,
            schraffur: Schraffur::Stahl,
            bibliothek: false,
        });
    }
    let m = stoffe().get(schluessel)?;
    let schraffur = match m.role.as_str() {
        "REINFORCED_CONCRETE" => Schraffur::Beton,
        "WOOD" | "CLT" => Schraffur::Holz,
        _ => Schraffur::Diagonal,
    };
    Some(Stoff {
        schluessel: schluessel.into(),
        name: m.name.split_once(" / ").map_or(m.name.as_str(), |(de, _)| de).into(),
        rho: m.rho,
        schraffur,
        bibliothek: true,
    })
}
/// Für Stützen und Träger sinnvolle Baustoffe.
pub fn tragstoffe() -> Vec<Stoff> {
    let mut v: Vec<Stoff> = stoffe()
        .iter()
        .filter(|(_, m)| matches!(m.role.as_str(), "REINFORCED_CONCRETE" | "WOOD" | "CLT" | "MASONRY"))
        .filter_map(|(k, _)| stoff(k))
        .collect();
    v.extend(stoff(STAHL));
    v
}

/// Stütze oder Träger.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Art {
    Stuetze,
    Traeger,
}

/// Vorgabe aus der Typliste.
#[derive(Clone, Debug, PartialEq)]
pub struct Tragtyp {
    pub id: &'static str,
    pub name: &'static str,
    pub art: Art,
    pub querschnitt: Querschnitt,
    pub stoff: &'static str,
}
impl Tragtyp {
    pub fn titel(&self) -> String {
        format!("{} · {}", self.name, self.querschnitt.text())
    }
}

/// Typliste für Stützen und Träger.
pub fn typen() -> &'static [Tragtyp] {
    use Querschnitt::*;
    static T: OnceLock<Vec<Tragtyp>> = OnceLock::new();
    T.get_or_init(|| {
        let t = |id, name, art, querschnitt, stoff| Tragtyp { id, name, art, querschnitt, stoff };
        let r = |b: f64, t: f64| Rechteck { breite: b, tiefe: t };
        let p = |reihe, nenn| Profil { reihe, nenn };
        vec![
            t("S-STB25", "Stahlbeton", Art::Stuetze, r(0.25, 0.25), "B"),
            t("S-STB30", "Stahlbeton", Art::Stuetze, r(0.30, 0.30), "B"),
            t("S-STB-R30", "Stahlbeton rund", Art::Stuetze, Rund { durchmesser: 0.30 }, "B"),
            t("S-HEA160", "Stahl", Art::Stuetze, p(Profilreihe::Hea, 160), STAHL),
            t("S-HEB200", "Stahl", Art::Stuetze, p(Profilreihe::Heb, 200), STAHL),
            t("S-BSH16", "Holz BSH", Art::Stuetze, r(0.16, 0.16), "T"),
            t("S-BSH20", "Holz BSH", Art::Stuetze, r(0.20, 0.20), "T"),
            t("T-STB30-50", "Stahlbetonunterzug", Art::Traeger, r(0.30, 0.50), "B"),
            t("T-STB25-40", "Stahlbetonunterzug", Art::Traeger, r(0.25, 0.40), "B"),
            t("T-HEA240", "Stahlträger", Art::Traeger, p(Profilreihe::Hea, 240), STAHL),
            t("T-HEB300", "Stahlträger", Art::Traeger, p(Profilreihe::Heb, 300), STAHL),
            t("T-BSH16-32", "Holz BSH", Art::Traeger, r(0.16, 0.32), "T"),
        ]
    })
}
pub fn typ(id: &str) -> Option<&'static Tragtyp> {
    typen().iter().find(|t| t.id == id)
}
pub fn typen_fuer(art: Art) -> impl Iterator<Item = &'static Tragtyp> {
    typen().iter().filter(move |t| t.art == art)
}
pub const STANDARD_STUETZE: &str = "S-STB30";
pub const STANDARD_TRAEGER: &str = "T-STB30-50";

fn drehe(p: Pt, grad: f64) -> Pt {
    let (s, c) = grad.to_radians().sin_cos();
    Pt::new(p.x * c - p.y * s, p.x * s + p.y * c)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stuetze {
    pub id: u32,
    pub ebene: usize,
    pub fuss: Pt,
    pub querschnitt: Querschnitt,
    /// Drehung in Grad gegen den Uhrzeigersinn.
    #[serde(default)]
    pub drehung: f64,
    #[serde(default = "kante_geschoss")]
    pub unten: Kante,
    #[serde(default = "kante_decke")]
    pub oben: Kante,
    /// Schlüssel des Baustoffs.
    pub stoff: String,
    /// Kennung aus der Typliste.
    pub typ: String,
}
fn kante_geschoss() -> Kante {
    Kante::GESCHOSS
}
fn kante_decke() -> Kante {
    Kante::DECKE
}
impl Stuetze {
    pub fn kennung(&self) -> String {
        format!("S-{:02}", self.id)
    }
    /// Kontur im Grundriss.
    pub fn kontur(&self) -> Vec<Pt> {
        self.querschnitt
            .kontur_lokal()
            .into_iter()
            .map(|p| self.fuss + drehe(p, self.drehung))
            .collect()
    }
    pub fn z(&self, h: &Hoehen) -> (f64, f64) {
        (self.unten.z(h, self.ebene), self.oben.z(h, self.ebene))
    }
    pub fn laenge(&self, h: &Hoehen) -> f64 {
        let (u, o) = self.z(h);
        o - u
    }
    pub fn volumen(&self, h: &Hoehen) -> f64 {
        self.querschnitt.flaeche() * self.laenge(h)
    }
    /// Querschnitt weicht vom Typ ab.
    pub fn angepasst(&self) -> bool {
        typ(&self.typ).is_none_or(|t| t.querschnitt != self.querschnitt || t.stoff != self.stoff)
    }
    pub fn pruefe(&self, h: &Hoehen) -> R<()> {
        self.querschnitt.pruefe()?;
        if !gueltig(self.fuss) || !self.drehung.is_finite() {
            return Err("Fußpunkt oder Drehung ungültig.".into());
        }
        if stoff(&self.stoff).is_none() {
            return Err(format!("Baustoff „{}“ fehlt in der Bauteilbibliothek.", self.stoff));
        }
        if self.ebene >= h.anzahl() {
            return Err(format!("Geschoss {} gibt es nicht.", self.ebene + 1));
        }
        let l = self.laenge(h);
        if !(0.3..=30.).contains(&l) {
            return Err(format!(
                "Die Stütze wäre {:.2} m hoch. Unter- und Oberkante prüfen.",
                l
            )
            .replace('.', ","));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Traeger {
    pub id: u32,
    pub ebene: usize,
    pub a: Pt,
    pub b: Pt,
    pub querschnitt: Querschnitt,
    /// Abstand der Trägeroberkante unter der Unterkante der Decke darüber.
    #[serde(default)]
    pub unter_decke: f64,
    pub stoff: String,
    pub typ: String,
    /// Stütze am Anfang und am Ende, falls der Punkt auf einer Stütze liegt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub von: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bis: Option<u32>,
}
impl Traeger {
    pub fn kennung(&self) -> String {
        format!("T-{:02}", self.id)
    }
    pub fn laenge(&self) -> f64 {
        self.a.dist(self.b)
    }
    /// Oberkante und Unterkante.
    pub fn z(&self, h: &Hoehen) -> (f64, f64) {
        let ok = h.decke_unten(self.ebene) - self.unter_decke;
        (ok - self.querschnitt.tiefe(), ok)
    }
    pub fn volumen(&self) -> f64 {
        self.querschnitt.flaeche() * self.laenge()
    }
    /// Rechteck im Grundriss, Breite quer zur Achse.
    pub fn kontur(&self) -> Vec<Pt> {
        let l = self.laenge().max(1e-9);
        let d = Pt::new((self.b.x - self.a.x) / l, (self.b.y - self.a.y) / l);
        let n = Pt::new(-d.y, d.x);
        let w = self.querschnitt.breite() / 2.;
        let q = Pt::new(n.x * w, n.y * w);
        vec![
            Pt::new(self.a.x - q.x, self.a.y - q.y),
            Pt::new(self.b.x - q.x, self.b.y - q.y),
            self.b + q,
            self.a + q,
        ]
    }
    pub fn angepasst(&self) -> bool {
        typ(&self.typ).is_none_or(|t| t.querschnitt != self.querschnitt || t.stoff != self.stoff)
    }
    pub fn pruefe(&self, h: &Hoehen) -> R<()> {
        self.querschnitt.pruefe()?;
        if !gueltig(self.a) || !gueltig(self.b) {
            return Err("Trägerpunkte ungültig.".into());
        }
        if self.laenge() < 0.2 {
            return Err("Ein Träger ist mindestens 20 cm lang.".into());
        }
        if self.laenge() > 40. {
            return Err("Ein Träger ist höchstens 40 m lang.".into());
        }
        if stoff(&self.stoff).is_none() {
            return Err(format!("Baustoff „{}“ fehlt in der Bauteilbibliothek.", self.stoff));
        }
        if self.ebene >= h.anzahl() {
            return Err(format!("Geschoss {} gibt es nicht.", self.ebene + 1));
        }
        // BIM-42: Der Binder einer Halle liegt über der Geschossdecke.
        if !self.unter_decke.is_finite() || !(-20. ..=3.).contains(&self.unter_decke) {
            return Err("Der Abstand unter der Decke liegt zwischen 0 und 3 m.".into());
        }
        let (u, _) = self.z(h);
        if u < h.z(self.ebene) + 0.3 {
            return Err("Der Träger reicht bis unter 30 cm über den Boden.".into());
        }
        Ok(())
    }
}

/// Alle Stützen und Träger des Projekts.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Tragwerk {
    pub stuetzen: BTreeMap<u32, Stuetze>,
    pub traeger: BTreeMap<u32, Traeger>,
}
impl Tragwerk {
    pub fn is_empty(&self) -> bool {
        self.stuetzen.is_empty() && self.traeger.is_empty()
    }
    pub fn naechste_stuetze(&self) -> u32 {
        self.stuetzen.keys().next_back().map_or(1, |k| k + 1)
    }
    pub fn naechster_traeger(&self) -> u32 {
        self.traeger.keys().next_back().map_or(1, |k| k + 1)
    }
    /// Stütze der Ebene mit diesem Fußpunkt.
    pub fn stuetze_an(&self, ebene: usize, p: Pt, toleranz: f64) -> Option<&Stuetze> {
        self.stuetzen
            .values()
            .filter(|s| s.ebene == ebene && s.fuss.dist(p) <= toleranz)
            .min_by(|a, b| a.fuss.dist(p).total_cmp(&b.fuss.dist(p)))
    }
    /// Prüft alle Bauteile und Doppelbelegungen.
    pub fn pruefe(&self, h: &Hoehen) -> R<()> {
        let mut orte: Vec<&Stuetze> = Vec::new();
        for s in self.stuetzen.values() {
            s.pruefe(h).map_err(|e| format!("{}: {e}", s.kennung()))?;
            if let Some(o) = orte.iter().find(|o| o.ebene == s.ebene && o.fuss.dist(s.fuss) < GLEICH) {
                return Err(format!("{} steht bereits an der Stelle von {}.", s.kennung(), o.kennung()));
            }
            orte.push(s);
        }
        for t in self.traeger.values() {
            t.pruefe(h).map_err(|e| format!("{}: {e}", t.kennung()))?;
            for s in [t.von, t.bis].into_iter().flatten() {
                if !self.stuetzen.contains_key(&s) {
                    return Err(format!("{}: Stütze S-{s:02} fehlt.", t.kennung()));
                }
            }
        }
        Ok(())
    }
}

pub(crate) fn gueltig(p: Pt) -> bool {
    p.x.is_finite() && p.y.is_finite() && p.x.abs() < 1e7 && p.y.abs() < 1e7
}
