//! Striche, Maße und Schrift in fester Größe auf dem Papier.
use super::{Inhalt, Mass};
use crate::papier::{Bild, Mark};

pub(super) type P = [f32; 2];
/// Zeicheneinheiten je Millimeter auf dem Papier. So behalten die Striche und
/// Schraffuren aus `blatt.rs` ihre gewohnte Stärke.
pub(super) const E: f32 = 7.;
pub(super) const TEXT: f32 = 2.2 * E;

pub(super) const NONE: u32 = 0xffff_ffff;
pub(super) const INK: u32 = 0x192631;
pub(super) const SUB: u32 = 0x455b6b;
pub(super) const TEAL: u32 = 0x00788c;
const PAPER: u32 = 0xffffff;

pub(super) const FEIN: f32 = 0.13 * E;
pub(super) const MITTEL: f32 = 0.2 * E;
pub(super) const DICK: f32 = 0.3 * E;

/// Hinweis auf eine Stelle der Zeichnung.
pub(super) struct Marke {
    pub links: bool,
    pub name: String,
    pub zusatz: String,
    pub ziel: P,
    /// DET-06: Kennung zum Versetzen, in jeder Sprache dieselbe.
    pub schluessel: String,
}

/// Zwei Hinweise mit gleichem Namen, etwa zwei Putzlagen, bleiben an ihrer
/// Reihenfolge unterscheidbar.
pub(super) fn kennungen(marken: &mut [Marke]) {
    let gleiche = |i: usize| marken[..i].iter().filter(|m| m.schluessel == marken[i].schluessel).count();
    let vorher: Vec<usize> = (0..marken.len()).map(gleiche).collect();
    for (m, n) in marken.iter_mut().zip(vorher).filter(|(_, n)| *n > 0) {
        m.schluessel = format!("{}#{}", m.schluessel, n + 1);
    }
}

/// Text mit Kennung. `anker` ist die Stelle, auf die er sich bezieht.
#[allow(clippy::too_many_arguments)]
pub(super) fn schild(b: &mut Bild, [x, y]: P, text: &str, farbe: u32, seite: i8, schluessel: &str, anker: P) {
    let von = b.marks.len();
    b.text(x, y, text, TEXT, farbe, true, seite);
    b.gruppe(von, schluessel, anker);
}
/// Textspalte neben der Zeichnung mit ihrer Bezugslinie `faden`.
pub(super) fn spaltentext(b: &mut Bild, von: usize, schluessel: &str, ziel: P, faden: std::ops::Range<usize>) {
    b.gruppe(von, format!("detail:text:{schluessel}"), ziel);
    if let Some(g) = b.gruppen.last_mut() {
        g.faden = Some(faden);
    }
}

/// Links, oben, rechts, unten. Schrift zählt nicht mit.
pub(super) fn grenzen(b: &Bild) -> [f32; 4] {
    let mut g = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    let mut punkt = |p: P| {
        g = [g[0].min(p[0]), g[1].min(p[1]), g[2].max(p[0]), g[3].max(p[1])];
    };
    for m in &b.marks {
        match m {
            Mark::Line(a, c, ..) => {
                punkt(*a);
                punkt(*c);
            }
            Mark::Poly(v, ..) => v.iter().for_each(|p| punkt(*p)),
            Mark::Circle([x, y], r, ..) => {
                punkt([x - r, y - r]);
                punkt([x + r, y + r]);
            }
            Mark::Text(..) => {}
        }
    }
    g
}

fn strich(b: &mut Bild, [x, y]: P) {
    b.line([x - 0.7 * E, y + 0.7 * E], [x + 0.7 * E, y - 0.7 * E], 0.25 * E, INK);
}

/// Einzelne Maßlinie, waagrecht oder lotrecht. Die Zahl steht waagrecht.
pub(super) fn masslinie(b: &mut Bild, name: &str, von: P, bis: P, text: &str) {
    b.line(von, bis, FEIN, SUB);
    strich(b, von);
    strich(b, bis);
    let [x, y] = [(von[0] + bis[0]) * 0.5, (von[1] + bis[1]) * 0.5];
    if (von[0] - bis[0]).abs() > (von[1] - bis[1]).abs() {
        schild(b, [x, y - 1.9 * E], text, INK, 0, &format!("detail:mass:{name}"), [x, y]);
    } else {
        schild(b, [x + 1.6 * E, y], text, INK, -1, &format!("detail:mass:{name}"), [x, y]);
    }
}

/// Maßkette. Zahlen ohne Platz entfallen, sie stehen am Bauteil.
pub(super) fn kette(b: &mut Bild, name: &str, punkte: &[(P, f64)]) {
    let (Some(erster), Some(letzter)) = (punkte.first(), punkte.last()) else {
        return;
    };
    let liegend = (erster.0[0] - letzter.0[0]).abs() > (erster.0[1] - letzter.0[1]).abs();
    b.line(erster.0, letzter.0, FEIN, SUB);
    for (p, _) in punkte {
        strich(b, *p);
    }
    for (i, paar) in punkte.windows(2).enumerate() {
        let ((von, a), (bis, c)) = (paar[0], paar[1]);
        let text = crate::anschlusskante::zahl((c - a).abs());
        let breite = (0.62 * text.chars().count() as f32 + 0.6) * TEXT;
        let [x, y] = [(von[0] + bis[0]) * 0.5, (von[1] + bis[1]) * 0.5];
        let schluessel = format!("detail:kette:{name}:{i}");
        if liegend {
            if (bis[0] - von[0]).abs() >= breite {
                schild(b, [x, y - 1.9 * E], &text, INK, 0, &schluessel, [x, y]);
            }
        } else if (bis[1] - von[1]).abs() >= 1.6 * TEXT {
            let anfang = b.marks.len();
            b.rect(x - breite * 0.5, y - 0.65 * TEXT, breite, 1.3 * TEXT, PAPER, NONE, 0.);
            b.text(x, y, text, TEXT, INK, true, 0);
            b.gruppe(anfang, schluessel, [x, y]);
        }
    }
}

/// Außen und innen benennen. Bei der Laibung liegt außen oben.
pub(super) fn seiten(b: &mut Bild, laibung: bool) {
    let [x0, y0, x1, y1] = grenzen(b);
    let mitte = (x0 + x1) * 0.5;
    let orte = if laibung {
        [([mitte, y0 - 3. * E], 0), ([mitte, y1 + 3. * E], 0)]
    } else if x1 - x0 > 30. * E {
        [([x0, y0 - 4. * E], -1), ([x1, y0 - 4. * E], 1)]
    } else {
        [([mitte - 1.5 * E, y0 - 4. * E], 1), ([mitte + 1.5 * E, y0 - 4. * E], -1)]
    };
    seitennamen(b, orte, ["AUSSEN", "INNEN"]);
}
/// Außen und innen an ihren Orten, jeweils mit Ausrichtung.
pub(super) fn seitennamen(b: &mut Bild, orte: [(P, i8); 2], namen: [&str; 2]) {
    for (((ort, seite), name), schluessel) in orte.into_iter().zip(namen).zip(["aussen", "innen"]) {
        schild(b, ort, name, TEAL, seite, &format!("detail:seite:{schluessel}"), ort);
    }
}

/// Textspalten links und rechts. Die Reihenfolge folgt den Zielpunkten, damit
/// sich die Bezugslinien nicht kreuzen.
pub(super) fn beschriften(b: &mut Bild, mut marken: Vec<Marke>) {
    kennungen(&mut marken);
    let [x0, y0, x1, y1] = grenzen(b);
    let (links, rechts): (Vec<_>, Vec<_>) = marken.into_iter().partition(|m| m.links);
    for (ist_links, mut spalte) in [(true, links), (false, rechts)] {
        spalte.sort_by(|a, c| a.ziel[1].total_cmp(&c.ziel[1]));
        let schritt = ((y1 - y0) / spalte.len().max(1) as f32).max(7. * E);
        let start = (y0 + y1 - schritt * spalte.len() as f32) * 0.5;
        // Spalte 34 mm breit mit 3 mm Abstand zur Zeichnung.
        let (text, anfang) = if ist_links { (x0 - 38. * E, x0 - 3. * E) } else { (x1 + 4. * E, x1 + 3. * E) };
        for (i, m) in spalte.into_iter().enumerate() {
            let y = start + (i as f32 + 0.5) * schritt;
            let faden = b.marks.len();
            b.line([anfang, y], m.ziel, FEIN, SUB);
            b.circle(m.ziel, 0.4 * E, TEAL, NONE, 0.);
            let von = b.marks.len();
            b.text(text, y - 1.5 * E, m.name, TEXT, INK, true, -1);
            b.text(text, y + 1.5 * E, m.zusatz, TEXT, SUB, false, -1);
            spaltentext(b, von, &m.schluessel, m.ziel, faden..faden + 1);
        }
    }
}

/// Maßtafel unter der Zeichnung. Die Rohbaumaße stehen immer zuerst.
pub(super) fn tafel(b: &mut Bild, zeilen: &[Mass], hinweis: Option<String>) {
    let [x0, _, x1, y1] = grenzen(b);
    let spalten = if zeilen.len() > 4 { 2 } else { 1 };
    let je = zeilen.len().div_ceil(spalten);
    let (breite, abstand, hoch) = (60. * E, 6. * E, 3.9 * E);
    let links = (x0 + x1 - breite * spalten as f32 - abstand * (spalten - 1) as f32) * 0.5;
    let oben = y1 + 9. * E;
    let von = b.marks.len();
    for (i, m) in zeilen.iter().enumerate() {
        let x = links + (i / je) as f32 * (breite + abstand);
        let y = oben + (i % je) as f32 * hoch;
        let rohbau = m.inhalt == Inhalt::Rohbau;
        b.text(x, y, m.name.as_str(), TEXT, if rohbau { INK } else { SUB }, rohbau, -1);
        b.text(x + breite, y, m.wert.as_str(), TEXT, INK, true, 1);
        b.line([x, y + 0.5 * hoch], [x + breite, y + 0.5 * hoch], 0.08 * E, 0xbdced4);
    }
    let fuss = oben + je as f32 * hoch + 0.6 * E;
    b.text(links, fuss, "Höhen ab OK Fertigboden", TEXT, SUB, false, -1);
    if let Some(text) = hinweis {
        b.text(links, fuss + hoch, text, TEXT, 0xa35033, false, -1);
    }
    // Name und Wert einer Zeile gehören zusammen, die Tafel steht fest.
    b.gruppe_fest(von, [links, oben]);
}
