//! Wege und Engstellen im Grundriss. Farbe steht nie allein: Der Weg trägt
//! seine Länge, die Engstelle ihre Breite.
use super::{Engstelle, Netz, Weg};
use crate::app::{RED, WHITE};
use crate::kern::Pt;
use eframe::egui::{vec2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke};

pub(crate) fn zahl(v: f64, stellen: usize) -> String {
    format!("{v:.stellen$}").replace('.', ",")
}

/// Linienzüge eines Wegs auf einem Geschoss. Treppen gehören zu beiden
/// Geschossen, die sie verbinden.
pub(crate) fn linien(netz: &Netz, weg: &Weg, ebene: usize) -> Vec<Vec<Pt>> {
    let mut out: Vec<Vec<Pt>> = Vec::new();
    let mut letzte = None;
    for (i, a, b) in weg.abschnitte() {
        if let Some(v) = b.verbindung.map(|v| &netz.verbindungen[v]) {
            if a.ebene == ebene || b.ebene == ebene {
                out.push(v.linie.clone());
            }
            letzte = None;
        } else if a.ebene == ebene {
            match out.last_mut().filter(|_| letzte == Some(i)) {
                Some(l) => l.push(b.ort),
                None => out.push(vec![a.ort, b.ort]),
            }
            letzte = Some(i + 1);
        }
    }
    out
}

pub(crate) fn marke(p: &Painter, at: Pos2, text: &str, farbe: Color32) {
    let g = p.layout_no_wrap(text.into(), FontId::proportional(10.5), WHITE);
    let r = Rect::from_center_size(at, g.size() + vec2(8., 4.));
    p.rect_filled(r, 4_f32, farbe);
    p.galley(r.min + vec2(4., 2.), g, WHITE);
}

/// Weg mit Startpunkt und Beschriftung. Gestrichelt für den zweiten Weg.
#[allow(clippy::too_many_arguments)]
pub(crate) fn weg_zeichnen(
    p: &Painter,
    netz: &Netz,
    weg: &Weg,
    ebene: usize,
    titel: &str,
    farbe: Color32,
    gestrichelt: bool,
    map: &dyn Fn(Pt) -> Pos2,
) {
    for l in linien(netz, weg, ebene) {
        let punkte: Vec<Pos2> = l.into_iter().map(map).collect();
        let strich = Stroke::new(2.6_f32, farbe);
        if gestrichelt {
            p.extend(Shape::dashed_line(&punkte, strich, 7., 5.));
        } else {
            p.add(Shape::line(punkte, strich));
        }
    }
    if let Some(start) = weg.punkte.first().filter(|w| w.ebene == ebene) {
        let at = map(start.ort);
        p.circle_filled(at, 4.5_f32, farbe);
        let y = if gestrichelt { 16. } else { -16. };
        let text = format!("{titel} {} m", zahl(weg.laenge, 2));
        marke(p, at + vec2(0., y), &text, farbe);
    }
}

pub(crate) fn engstelle_zeichnen(
    p: &Painter,
    e: &Engstelle,
    farbe: Color32,
    map: &dyn Fn(Pt) -> Pos2,
) {
    let (a, b) = (map(e.von), map(e.bis));
    p.line_segment([a, b], Stroke::new(3_f32, farbe));
    for q in [a, b] {
        p.circle_filled(q, 3_f32, farbe);
    }
    let mass = if e.roh { "Rohbau " } else { "" };
    let text = format!("{mass}{} m", zahl(e.breite, 2));
    marke(p, map(e.mitte()) + vec2(0., 16.), &text, farbe);
}

/// Stelle, an der ein Weg endet.
pub(crate) fn unterbrechung_zeichnen(p: &Painter, at: Pos2, text: &str) {
    let s = Stroke::new(3_f32, RED);
    p.line_segment([at + vec2(-7., -7.), at + vec2(7., 7.)], s);
    p.line_segment([at + vec2(-7., 7.), at + vec2(7., -7.)], s);
    marke(p, at + vec2(0., -20.), text, RED);
}
