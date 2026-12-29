//! Zeichen der Installationspläne. Alle sind eigene, einfache Formen in fester
//! Papiergröße. Sie unterscheiden sich ohne Farbe, die Legende erklärt sie.
use super::super::stift::{self, Strichart, PAPIER, TINTE};
use super::daten::{Element, Leitung};
use crate::netze::installation::{Medium, Rolle};
use crate::planblatt::Drawing;
use eframe::egui::{vec2, Pos2, Vec2};

/// Halbe Breite eines Zeichens entlang der Wand in Papiermillimetern.
pub(super) fn halb(rolle: Rolle) -> f32 {
    match rolle {
        Rolle::Zentrale => 3.2,
        Rolle::Bogen => 0.6,
        Rolle::Abzweig => 0.9,
        _ => 1.6,
    }
}
const KANTE: f32 = 0.35;

/// Farbe eines Mediums, dunkel genug für den Druck in Schwarzweiß.
pub(super) fn farbe(m: Medium, warm: bool) -> u32 {
    match m {
        Medium::Strom => 0x8a3b12,
        Medium::Wasser if warm => 0xa3261e,
        Medium::Wasser => 0x0b4f8a,
        Medium::Abwasser => 0x4d3b2d,
        Medium::HeizungVor => 0xa3261e,
        Medium::HeizungRueck => 0x1d4f91,
        Medium::KaelteVor | Medium::KaelteRueck => 0x0b5d6b,
        Medium::Zuluft => 0x0a6b5e,
        Medium::Abluft => 0x7a4a00,
        Medium::Ueberstroemung => 0x5f3c91,
    }
}
/// Kurzzeichen vor der Beschriftung einer Leitung.
pub(super) fn kurz(m: Medium, warm: bool) -> &'static str {
    match m {
        Medium::Strom => "",
        Medium::Wasser if warm => "TWW",
        Medium::Wasser => "TW",
        Medium::Abwasser => "SW",
        Medium::HeizungVor => "VL",
        Medium::HeizungRueck => "RL",
        Medium::KaelteVor => "KVL",
        Medium::KaelteRueck => "KRL",
        Medium::Zuluft => "ZU",
        Medium::Abluft => "AB",
        Medium::Ueberstroemung => "ÜS",
    }
}
/// Strichart und Strichstärke der Leitungsachse.
fn strich(m: Medium, warm: bool) -> (Strichart, f32) {
    match m {
        Medium::Strom => (Strichart::Voll, 0.25),
        Medium::Wasser if warm => (Strichart::Verdeckt, 0.5),
        Medium::Wasser => (Strichart::Voll, 0.35),
        Medium::Abwasser => (Strichart::Voll, 0.7),
        Medium::HeizungVor => (Strichart::Voll, 0.5),
        Medium::HeizungRueck => (Strichart::Verdeckt, 0.5),
        Medium::KaelteVor => (Strichart::Darueber, 0.5),
        Medium::KaelteRueck => (Strichart::Achse, 0.35),
        Medium::Zuluft | Medium::Abluft | Medium::Ueberstroemung => (Strichart::Achse, 0.18),
    }
}
/// Leitung mit Fließpfeil. Ein Kanal zeigt zusätzlich seine wahre Breite.
pub(super) fn leitung(d: &mut Drawing, a: Pos2, b: Pos2, m: Medium, warm: bool, breite: Option<f32>) {
    let lang = a.distance(b);
    if lang < 0.05 {
        return;
    }
    let c = farbe(m, warm);
    let u = (b - a) / lang;
    let q = vec2(-u.y, u.x);
    if let Some(k) = breite {
        let q = q * (k * 0.5);
        for s in [-1., 1.] {
            d.line(a + q * s, b + q * s, KANTE, c);
        }
        for p in [a, b] {
            d.line(p - q, p + q, 0.18, c);
        }
    }
    let (art, w) = strich(m, warm);
    stift::strecke(d, a, b, art, w, c);
    // Strom fließt nicht zum Einbauort, dort hilft kein Pfeil.
    if m != Medium::Strom && lang > 6. {
        let spitze = a + (b - a) * 0.5 + u * 1.3;
        d.path([spitze, spitze - u * 2.6 + q * 0.95, spitze - u * 2.6 - q * 0.95], c, 0.);
    }
}
/// Schaltverbindung vom Schalter zur Leuchte, als flacher gestrichelter Bogen.
pub(super) fn schaltung(d: &mut Drawing, a: Pos2, b: Pos2) {
    let v = b - a;
    let stich = vec2(-v.y, v.x) * 0.12;
    let punkte: Vec<Pos2> = (0..=24)
        .map(|i| {
            let t = i as f32 / 24.;
            a + v * t + stich * (4. * t * (1. - t))
        })
        .collect();
    stift::zug(d, &punkte, Strichart::Verdeckt, 0.25, TINTE);
}

fn rechteck(d: &mut Drawing, m: Pos2, u: Vec2, n: Vec2, halb: [f32; 2], c: u32) -> [Pos2; 4] {
    let (u, n) = (u * halb[0], n * halb[1]);
    let r = [m - u - n, m + u - n, m + u + n, m - u + n];
    d.path(r, PAPIER, 0.);
    d.path([r[0], r[1], r[2], r[3], r[0]], c, KANTE);
    r
}
fn scheibe(d: &mut Drawing, m: Pos2, r: f32, fuell: u32, c: u32) {
    d.circle(m, r, fuell, 0.);
    d.circle(m, r, c, KANTE);
}

/// Zeichen eines Punkts mit der Mitte `m`. `n` zeigt von der Wand in den Raum.
pub(super) fn punkt(d: &mut Drawing, e: &Element, m: Pos2, n: Vec2) {
    zeichen(d, e.medium, e.rolle, (e.nach_unten, e.nach_oben), m, n);
}
pub(super) fn zeichen(d: &mut Drawing, medium: Medium, rolle: Rolle, (unten, oben): (bool, bool), m: Pos2, n: Vec2) {
    let c = farbe(medium, false);
    let u = vec2(-n.y, n.x);
    match rolle {
        Rolle::Zentrale => {
            // Halb gefülltes Feld entlang der Wand.
            let r = rechteck(d, m, u, n, [3.2, 1.6], c);
            d.path([r[0], r[1], r[3]], c, 0.);
        }
        Rolle::Leuchte => {
            scheibe(d, m, 1.6, PAPIER, c);
            for w in [0.785_f32, 2.356] {
                let v = Vec2::angled(w) * 1.6;
                d.line(m - v, m + v, KANTE, c);
            }
        }
        Rolle::Schalter => {
            scheibe(d, m, 0.8, c, c);
            let ende = m + (n + u * 0.6).normalized() * 3.;
            d.line(m, ende, KANTE, c);
            d.line(ende, ende + (u - n * 0.6).normalized() * 1.1, KANTE, c);
        }
        Rolle::Steckdose => {
            // Halbkreis, offen zum Raum, mit Querstrich am Scheitel.
            let bogen: Vec<Pos2> = (0..=16)
                .map(|i| {
                    let w = std::f32::consts::PI * i as f32 / 16.;
                    m + n * 0.9 + (u * w.cos() - n * w.sin()) * 1.6
                })
                .collect();
            d.path(bogen, c, KANTE);
            let s = m - n * 0.7;
            d.line(s - u * 1.6, s + u * 1.6, KANTE, c);
        }
        Rolle::Verbraucher => {
            let r = rechteck(d, m, u, n, [1.6, 1.6], c);
            d.line(r[0], r[2], KANTE, c);
        }
        Rolle::Auslass => {
            let r = rechteck(d, m, u, n, [1.6, 1.6], c);
            d.line(r[0], r[2], 0.25, c);
            if medium != Medium::Abluft {
                d.line(r[1], r[3], 0.25, c);
            }
            if medium == Medium::Ueberstroemung {
                d.circle(m, 0.8, c, 0.);
            }
        }
        Rolle::Entnahme if medium == Medium::Abwasser => {
            scheibe(d, m, 1.6, PAPIER, c);
            d.circle(m, 0.7, c, 0.);
        }
        Rolle::Entnahme => {
            let p = [m - n * 1.4 - u * 1.6, m - n * 1.4 + u * 1.6, m + n * 1.6];
            d.path(p, c, 0.);
        }
        Rolle::Anschluss => {
            let voll = matches!(medium, Medium::HeizungVor | Medium::KaelteVor);
            let r = rechteck(d, m, u, n, [1.2, 1.2], c);
            if voll {
                d.path(r, c, 0.);
            }
        }
        Rolle::Steigzone => {
            scheibe(d, m, 1.6, PAPIER, c);
            // Gefüllter Pfeil je Richtung, in der die Leitung das Geschoss verlässt.
            for (gilt, v) in [(oben, vec2(0., -1.)), (unten, vec2(0., 1.))] {
                if gilt {
                    d.path([m + v * 1.4, m + v * 0.2 + vec2(0.9, 0.), m + v * 0.2 - vec2(0.9, 0.)], c, 0.);
                }
            }
        }
        Rolle::Abzweig => scheibe(d, m, 0.9, c, c),
        Rolle::Bogen => scheibe(d, m, 0.45, PAPIER, c),
        Rolle::Offen => {
            for v in [vec2(1.2, 1.2), vec2(1.2, -1.2)] {
                d.line(m - v, m + v, 0.5, c);
            }
        }
    }
}

/// Beispiel einer Leitung für die Legende.
pub(super) fn muster(d: &mut Drawing, l: &Leitung, a: Pos2, b: Pos2) {
    leitung(d, a, b, l.medium, l.warm, l.breite.map(|_| 3.));
}
