//! Höhenkoten und Kürzel. Fertighöhen tragen ein leeres, Rohhöhen ein gefülltes
//! Dreieck. Bezug ist ±0,00 des Projekts, die absolute Höhe steht nur dort, wo
//! sie belegt ist.
use super::mass::benannt;
use super::stift::{lesbar, schrift, Stift, ANGABE, TINTE};
use super::Stil;
use crate::planblatt::{width, Drawing};
use crate::planbuch::blattarten;
use crate::text::anordnung::Spielraum;
use eframe::egui::{vec2, Pos2};
use serde::{Deserialize, Serialize};

/// Bürosprache der Baustelle. Sie bestimmt die Kürzel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sprachraum {
    #[default]
    Deutschland,
    Oesterreich,
    /// Deutsche Kürzel, die Legende erklärt sie auf Deutsch und Italienisch.
    /// Italienische Kürzel folgen nach fachlicher Prüfung.
    Suedtirol,
}
impl Sprachraum {
    pub const ALLE: [Self; 3] = [Self::Deutschland, Self::Oesterreich, Self::Suedtirol];
    pub(super) fn vorgabe(&self) -> bool {
        *self == Self::default()
    }
    pub fn titel(self) -> &'static str {
        match self {
            Self::Deutschland => "Deutschland",
            Self::Oesterreich => "Österreich",
            Self::Suedtirol => "Südtirol",
        }
    }
}

/// Höhenangabe mit einem Kürzel auf dem Blatt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Angabe {
    Bruestung,
    Fertigboden,
    Rohdecke,
    RohdeckeUnten,
    FertigdeckeUnten,
    SturzUnten,
    UnterzugUnten,
    LichteHoehe,
    FundamentOben,
    FundamentUnten,
    Gelaende,
    Dachrand,
}
impl Angabe {
    pub fn kuerzel(self, s: Sprachraum) -> &'static str {
        let [de, at] = match self {
            Self::Bruestung => ["BRH", "PH"],
            Self::Fertigboden => ["OKFF", "FBOK"],
            Self::Rohdecke => ["OKRD", "RDOK"],
            Self::RohdeckeUnten => ["UKD", "DUK"],
            Self::FertigdeckeUnten => ["UKFD", "FDUK"],
            Self::SturzUnten => ["UKST", "STUK"],
            Self::UnterzugUnten => ["UKUZ", "UZUK"],
            Self::LichteHoehe => ["LH", "LH"],
            Self::FundamentOben => ["OKF", "FOK"],
            Self::FundamentUnten => ["UKF", "FUK"],
            Self::Gelaende => ["OKG", "GOK"],
            Self::Dachrand => ["OKDR", "DROK"],
        };
        if s == Sprachraum::Oesterreich { at } else { de }
    }
    /// Erklärung in der Legende, auf Deutsch und Italienisch.
    pub fn lang(self) -> [&'static str; 2] {
        match self {
            Self::Bruestung => ["Brüstungshöhe", "altezza del parapetto"],
            Self::Fertigboden => ["Oberkante Fertigfußboden", "quota pavimento finito"],
            Self::Rohdecke => ["Oberkante Rohdecke", "quota solaio al grezzo"],
            Self::RohdeckeUnten => ["Unterkante Rohdecke", "intradosso solaio al grezzo"],
            Self::FertigdeckeUnten => ["Unterkante fertige Decke", "intradosso soffitto finito"],
            Self::SturzUnten => ["Unterkante Sturz", "intradosso architrave"],
            Self::UnterzugUnten => ["Unterkante Unterzug", "intradosso trave"],
            Self::LichteHoehe => ["Lichte Höhe", "altezza netta"],
            Self::FundamentOben => ["Oberkante Fundament", "estradosso fondazione"],
            Self::FundamentUnten => ["Unterkante Fundament", "piano di posa fondazione"],
            Self::Gelaende => ["Oberkante Gelände", "quota terreno"],
            Self::Dachrand => ["Oberkante Dachrand", "quota bordo tetto"],
        }
    }
    /// Zeile der Legende, in Südtirol zweisprachig.
    pub fn erklaerung(self, s: Sprachraum) -> String {
        let [de, it] = self.lang();
        if s == Sprachraum::Suedtirol { format!("{} / {}", de, it) } else { de.to_owned() }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stand {
    /// Leeres Dreieck.
    Fertig,
    /// Gefülltes Dreieck.
    Roh,
}

/// Höhe über ±0,00, wie auf allen Blättern: `±0,000`, `+3,060`, `-0,330`.
pub(crate) fn text(z: f64, stil: &Stil) -> String {
    blattarten::kote(z, stil.zahlen)
}

/// Höhe des Dreiecks auf dem Papier.
const DREIECK: f32 = 2.6;

/// Dreieck mit der Spitze am Punkt. `von_oben` steht es über der Höhe, sonst
/// hängt es darunter, etwa an einer Deckenunterkante.
pub(crate) fn dreieck(d: &mut Drawing, stil: &Stil, spitze: Pos2, stand: Stand, von_oben: bool) {
    let y = if von_oben { -DREIECK } else { DREIECK };
    let (a, b) = (spitze + vec2(-DREIECK * 0.58, y), spitze + vec2(DREIECK * 0.58, y));
    if stand == Stand::Roh {
        d.path([spitze, a, b], TINTE, 0.);
    }
    d.path([spitze, a, b, spitze], TINTE, Stift::Mass.mm(stil.massstab));
}

/// Höhenkote in Schnitt und Ansicht. Die Spitze liegt auf der Höhe, der Text
/// rechts davon (`rechts`) oder links. Liefert die Breite des Texts.
#[allow(clippy::too_many_arguments)]
pub(crate) fn kote(
    d: &mut Drawing,
    stil: &Stil,
    spitze: Pos2,
    z: f64,
    stand: Stand,
    angabe: Option<Angabe>,
    von_oben: bool,
    rechts: bool,
    schluessel: &str,
) -> f32 {
    dreieck(d, stil, spitze, stand, von_oben);
    let mut t = text(z, stil);
    if let Some(a) = angabe {
        t = format!("{} {t}", a.kuerzel(stil.sprachraum));
    }
    let b = width(&t, ANGABE, false);
    let seite = if rechts { 1. } else { -1. };
    let y = if von_oben { -DREIECK * 0.6 } else { DREIECK * 0.6 };
    let von = d.marks.len();
    let weg = seite * (DREIECK * 0.58 + 0.9 + b * 0.5);
    schrift(d, spitze + vec2(weg, y), t, ANGABE, false, 0.);
    benannt(d, von, schluessel, spitze);
    d.spielraum(Spielraum::Seiten(vec2(-2. * weg, 0.)));
    b
}

/// Rohe und fertige Höhe eines Bodens im Grundriss: fertig oben mit leerem,
/// roh darunter mit gefülltem Dreieck. Eine fehlende Höhe entfällt. Liefert
/// die Breite des Schilds.
pub(crate) fn bodenkote(d: &mut Drawing, stil: &Stil, mitte: Pos2, fertig: Option<f64>, roh: Option<f64>, schluessel: &str) -> f32 {
    let zeilen: Vec<(Stand, String)> = [(Stand::Fertig, fertig), (Stand::Roh, roh)]
        .into_iter()
        .filter_map(|(s, z)| Some((s, text(z?, stil))))
        .collect();
    let b = zeilen.iter().map(|z| width(&z.1, ANGABE, false)).fold(0., f32::max);
    if zeilen.is_empty() {
        return 0.;
    }
    let links = mitte.x - (b + DREIECK * 1.16 + 0.9) * 0.5;
    let von = d.marks.len();
    for (i, (stand, t)) in zeilen.iter().enumerate() {
        let y = mitte.y + (i as f32 - (zeilen.len() as f32 - 1.) * 0.5) * 3.4;
        dreieck(d, stil, Pos2::new(links + DREIECK * 0.58, y + DREIECK * 0.5), *stand, true);
        schrift(d, Pos2::new(links + DREIECK * 1.16 + 0.9 + width(t, ANGABE, false) * 0.5, y), t.clone(), ANGABE, false, 0.);
    }
    benannt(d, von, schluessel, mitte);
    b + DREIECK * 1.16 + 0.9
}

/// Text entlang einer Linie von `a` nach `b`, knapp darüber.
pub(crate) fn an_linie(d: &mut Drawing, a: Pos2, b: Pos2, t: impl Into<String>, abstand: f32) {
    let u = lesbar((b - a).normalized());
    schrift(d, a + (b - a) * 0.5 + super::stift::oben(u) * abstand, t, ANGABE, false, u.angle());
}
