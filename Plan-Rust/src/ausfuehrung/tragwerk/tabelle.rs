//! Tabellen und Vermerke in Papiermillimetern. Ihr Text bleibt stehen, andere
//! Beschriftungen weichen aus. Zu lange Texte laufen in weitere Zeilen und
//! werden nie abgeschnitten.
use crate::ausfuehrung::stift::{ANGABE, GRAU, RAUMNAME, TINTE};
use crate::planblatt::{width, Drawing};
use eframe::egui::{pos2, vec2, Pos2, Rect};

const RAND: f32 = 1.;
const ZEILE: f32 = 3.6;

pub(super) struct Spalte {
    pub titel: &'static str,
    pub breite: f32,
    pub zahl: bool,
}
pub(super) const fn text(titel: &'static str, breite: f32) -> Spalte {
    Spalte { titel, breite, zahl: false }
}
pub(super) const fn zahl(titel: &'static str, breite: f32) -> Spalte {
    Spalte { titel, breite, zahl: true }
}

/// Bricht an Wortgrenzen um, ein zu langes Wort an der Breite.
pub(super) fn umbruch(t: &str, breite: f32, fett: bool) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let passt = |t: &str| width(t, ANGABE, fett) <= breite;
    for wort in t.split_whitespace() {
        if let Some(z) = out.last_mut() {
            let neu = format!("{z} {wort}");
            if passt(&neu) {
                *z = neu;
                continue;
            }
        }
        let mut teil = String::new();
        for c in wort.chars() {
            teil.push(c);
            if !passt(&teil) && teil.chars().count() > 1 {
                teil.pop();
                out.push(std::mem::replace(&mut teil, c.to_string()));
            }
        }
        out.push(teil);
    }
    if out.is_empty() {
        out.push(String::new());
    }
    out
}

fn zeile(d: &mut Drawing, ort: Pos2, spalten: &[Spalte], zellen: &[String], fett: bool) -> f32 {
    let inhalt: Vec<Vec<String>> =
        spalten.iter().zip(zellen).map(|(s, z)| umbruch(z, s.breite - 2. * RAND, fett)).collect();
    let hoehe = inhalt.iter().map(Vec::len).max().unwrap_or(1) as f32 * ZEILE + 1.4;
    let mut x = ort.x;
    for (s, texte) in spalten.iter().zip(inhalt) {
        for (i, t) in texte.into_iter().enumerate() {
            let y = ort.y + 0.7 + ZEILE * (i as f32 + 0.5);
            if s.zahl {
                d.text(x + s.breite - RAND, y, t, ANGABE, TINTE, fett, 1);
            } else {
                d.text(x + RAND, y, t, ANGABE, TINTE, fett, -1);
            }
        }
        x += s.breite;
    }
    hoehe
}

/// Tabelle mit Überschrift ab `ort`. Zeilen mit `true` stehen fett.
pub(super) fn tabelle(
    d: &mut Drawing,
    ort: Pos2,
    titel: &str,
    spalten: &[Spalte],
    zeilen: &[(Vec<String>, bool)],
) -> Rect {
    let von = d.marks.len();
    let breite: f32 = spalten.iter().map(|s| s.breite).sum();
    let mut y = ort.y;
    if !titel.is_empty() {
        d.text(ort.x, y + 2., titel, RAUMNAME, TINTE, true, -1);
        y += 5.;
    }
    let oben = y;
    let linie = |d: &mut Drawing, y: f32, w: f32, c: u32| d.line(pos2(ort.x, y), pos2(ort.x + breite, y), w, c);
    linie(d, y, 0.35, TINTE);
    if spalten.iter().any(|s| !s.titel.is_empty()) {
        let kopf: Vec<String> = spalten.iter().map(|s| s.titel.to_owned()).collect();
        y += zeile(d, pos2(ort.x, y), spalten, &kopf, true);
        linie(d, y, 0.25, TINTE);
    }
    for (i, (zellen, fett)) in zeilen.iter().enumerate() {
        if i > 0 {
            linie(d, y, 0.13, GRAU);
        }
        y += zeile(d, pos2(ort.x, y), spalten, zellen, *fett);
    }
    linie(d, y, 0.35, TINTE);
    let mut x = ort.x;
    for s in &spalten[..spalten.len().saturating_sub(1)] {
        x += s.breite;
        d.line(pos2(x, oben), pos2(x, y), 0.13, GRAU);
    }
    d.feststellen(von);
    Rect::from_min_max(ort, pos2(ort.x + breite, y))
}

/// Gerahmter Vermerk. Er steht auf dem Blatt, solange sein Grund besteht.
pub(super) fn vermerk(d: &mut Drawing, ort: Pos2, breite: f32, titel: &str, saetze: &[String]) -> Rect {
    let von = d.marks.len();
    let mut y = ort.y + 5.;
    d.text(ort.x + 3., y, titel, RAUMNAME, TINTE, true, -1);
    y += 3.;
    for satz in saetze {
        for t in umbruch(satz, breite - 6., false) {
            y += ZEILE;
            d.text(ort.x + 3., y - ZEILE * 0.5 + 0.6, t, ANGABE, TINTE, false, -1);
        }
        y += 0.6;
    }
    let r = Rect::from_min_size(ort, vec2(breite, y + 2. - ort.y));
    d.border(r, TINTE, 0.7);
    d.feststellen(von);
    r
}
