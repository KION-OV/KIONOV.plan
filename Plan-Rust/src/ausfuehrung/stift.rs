//! Strichstärken, Stricharten und Schriftgrößen in Papiermillimetern.
use crate::planblatt::{Drawing, Mark};
use eframe::egui::{vec2, Pos2, Vec2};

/// Farbe aller tragenden Aussagen. Jedes Blatt bleibt schwarzweiß lesbar.
pub(crate) const TINTE: u32 = 0x111a20;
/// Hilfslinien und Schraffuren.
pub(crate) const GRAU: u32 = 0x55626a;
pub(crate) const PAPIER: u32 = 0xffffff;

/// Maße und Angaben.
pub(crate) const ANGABE: f32 = 2.5;
pub(crate) const RAUMNAME: f32 = 3.5;
pub(crate) const TITEL: f32 = 5.;
/// Kleinste erlaubte Schrift, auch für hochgestellte Ziffern.
pub(crate) const KLEINST: f32 = 2.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stift {
    /// Geschnittene tragende Kante.
    Tragend,
    /// Übrige Schnittkante.
    Schnitt,
    /// Kante hinter der Schnittebene.
    Ansicht,
    /// Maßlinie und Bezugslinie.
    Mass,
    /// Schraffur und Hilfslinie.
    Fein,
}
impl Stift {
    /// Strichstärke in Papiermillimetern für 1:`massstab`.
    pub fn mm(self, massstab: u32) -> f32 {
        let reihe = match massstab {
            0..=25 => [0.7, 0.5, 0.35, 0.18, 0.13],
            26..=75 => [0.5, 0.35, 0.25, 0.18, 0.13],
            _ => [0.35, 0.25, 0.18, 0.13, 0.13],
        };
        reihe[self as usize]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Strichart {
    Voll,
    /// Verdeckte Kante, gestrichelt.
    Verdeckt,
    /// Kante über der Schnittebene, strichpunktiert.
    Darueber,
    /// Achse und Schnittlinie, lang strichpunktiert.
    Achse,
}
impl Strichart {
    /// Wechsel aus Strich und Lücke in Papiermillimetern.
    fn muster(self) -> &'static [f32] {
        match self {
            Self::Voll => &[],
            Self::Verdeckt => &[2.4, 1.2],
            Self::Darueber => &[4.5, 1., 0.6, 1.],
            Self::Achse => &[9., 1.4, 0.9, 1.4],
        }
    }
}

/// Linienzug mit durchlaufendem Strichmuster. `breite` in Papiermillimetern,
/// meist aus [`Stift::mm`].
pub(crate) fn zug(d: &mut Drawing, punkte: &[Pos2], art: Strichart, breite: f32, farbe: u32) {
    let muster = art.muster();
    if punkte.len() < 2 {
        return;
    }
    if muster.is_empty() {
        d.path(punkte, farbe, breite);
        return;
    }
    let (mut i, mut rest) = (0, muster[0]);
    let mut strich = vec![punkte[0]];
    for w in punkte.windows(2) {
        let len = w[0].distance(w[1]);
        if len < 1e-6 {
            continue;
        }
        let u = (w[1] - w[0]) / len;
        let mut x = 0.;
        while len - x > rest {
            x += rest;
            let p = w[0] + u * x;
            if i % 2 == 0 {
                strich.push(p);
                d.path(std::mem::take(&mut strich), farbe, breite);
            } else {
                strich = vec![p];
            }
            i = (i + 1) % muster.len();
            rest = muster[i];
        }
        rest -= len - x;
        if i % 2 == 0 {
            strich.push(w[1]);
        }
    }
    if i % 2 == 0 && strich.len() > 1 {
        d.path(strich, farbe, breite);
    }
}
pub(crate) fn strecke(d: &mut Drawing, a: Pos2, b: Pos2, art: Strichart, breite: f32, farbe: u32) {
    zug(d, &[a, b], art, breite, farbe);
}
/// Geschlossener Umriss.
pub(crate) fn umriss(d: &mut Drawing, ring: &[Pos2], art: Strichart, breite: f32, farbe: u32) {
    let mut p = ring.to_vec();
    p.extend(ring.first().copied());
    zug(d, &p, art, breite, farbe);
}

/// Dreht eine Richtung so, dass ein Text daran von unten oder rechts lesbar ist.
pub(crate) fn lesbar(u: Vec2) -> Vec2 {
    if u.x < -1e-4 || (u.x.abs() <= 1e-4 && u.y > 0.) {
        -u
    } else {
        u
    }
}
/// „Über der Zeile“ für einen Text in Richtung `u`.
pub(crate) fn oben(u: Vec2) -> Vec2 {
    vec2(u.y, -u.x)
}

/// Text mit seiner Mitte an `mitte`. `winkel` wie bei [`Vec2::angle`].
pub(crate) fn schrift(d: &mut Drawing, mitte: Pos2, text: impl Into<String>, groesse: f32, fett: bool, winkel: f32) {
    d.marks.push(Mark::Text(mitte, text.into(), groesse, TINTE, fett, winkel));
}
