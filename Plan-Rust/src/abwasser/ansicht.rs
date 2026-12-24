//! Schmutzwasser im Grundriss, solange das Fenster offen ist: Netz mit
//! Fließrichtung, gewählte Strecke oder Fließweg des gewählten Gegenstands und
//! Stellen mit Befund.
use super::Auswertung;
use crate::app::{sem, Plan, INK, RED, SUB, TEAL, WHITE};
use crate::kern::Pt;
use crate::trinkwasser::block::Stufe;
use crate::trinkwasser::{zahl, Punktart};
use eframe::egui::*;
use std::collections::BTreeSet;

/// Unter diesem Maßstab (Bildpunkte je Meter) bleiben nur die wichtigsten Texte.
const TEXT_AB: f32 = 18.;
/// Kürzer gezeichnete Strecken gelten im Grundriss als lotrecht.
const LOTRECHT: f32 = 3.;

impl Plan {
    pub(crate) fn abwasser_zeichnen(&self, p: &Painter, o: Pos2, scale: f32) {
        let f = &self.abwasser;
        let Some(a) = f
            .bild
            .as_ref()
            .filter(|_| f.offen)
            .and_then(|b| b.strang(f.strang))
        else {
            return;
        };
        let map = |q: Pt| o + vec2(q.x as f32, q.y as f32) * scale;
        let weg: BTreeSet<u32> = match (f.strecke, f.gegenstand) {
            (Some(s), _) => [s].into(),
            (None, Some(g)) if !a.ordnung.gesperrt() => a.fliessweg(g).into_iter().collect(),
            _ => BTreeSet::new(),
        };
        netzbild(p, a, &weg, f.gegenstand, (self.book.index(), scale), &map);
    }
}

fn netzbild(
    p: &Painter,
    a: &Auswertung,
    weg: &BTreeSet<u32>,
    gegenstand: Option<u32>,
    (ix, scale): (usize, f32),
    map: &impl Fn(Pt) -> Pos2,
) {
    let n = &a.netz;
    let befund: BTreeSet<u32> = a
        .meldungen
        .iter()
        .filter(|m| m.stufe == Stufe::Warnung)
        .filter_map(|m| m.ort)
        .collect();
    for (id, s) in &n.strecken {
        // Mit eindeutigem Fließweg zeigt die Linie die Fließrichtung.
        let (von, nach) = match a.leitungen.get(id) {
            Some(l) => (l.von, l.nach),
            None => (s.von, s.nach),
        };
        let (Some(x), Some(y)) = (n.punkte.get(&von), n.punkte.get(&nach)) else {
            continue;
        };
        if x.geschoss != ix && y.geschoss != ix {
            continue;
        }
        let (u, v) = (map(x.ort), map(y.ort));
        let farbe = match (weg.contains(id), befund.contains(id)) {
            (_, true) => RED,
            (true, false) => TEAL,
            _ => SUB,
        };
        let staerke = if weg.contains(id) { 5_f32 } else { 2_f32 };
        let laenge = u.distance(v);
        if laenge <= LOTRECHT {
            p.circle_stroke(v, 9., Stroke::new(staerke.min(3.), farbe));
            continue;
        }
        p.line_segment([u, v], Stroke::new(staerke, farbe));
        if laenge > 30. && a.leitungen.contains_key(id) {
            let d = (v - u) / laenge;
            let start = u + (v - u) * 0.5 - d * 7.;
            let hell = if weg.contains(id) { WHITE } else { farbe };
            p.arrow(start, d * 14., Stroke::new(1.6_f32, hell));
        }
        if weg.contains(id) && weg.len() == 1 {
            let mut text = format!("Strecke {id}");
            if let Some(q) = a.wert(&format!("abfluss_{id}.abfluss")) {
                text.push_str(&format!(" · {} l/s", zahl(q, 2)));
            }
            schild(p, u + (v - u) * 0.5 + vec2(0., 8.), &text, INK);
        }
    }
    for (id, q) in n.punkte.iter().filter(|(_, q)| q.geschoss == ix) {
        let m = map(q.ort);
        match q.art {
            Punktart::Uebergabe => {
                p.rect_filled(Rect::from_center_size(m, vec2(11., 11.)), 2, TEAL);
                if scale >= TEXT_AB {
                    schild(p, m - vec2(0., 22.), "Kanalanschluss", TEAL);
                }
            }
            Punktart::Entnahme if gegenstand == Some(*id) => {
                p.circle(m, 6., TEAL, Stroke::new(2_f32, WHITE));
                schild(p, m - vec2(0., 26.), &format!("{id} · {}", q.name), TEAL);
            }
            Punktart::Entnahme => {
                let rand = if befund.contains(id) { RED } else { SUB };
                p.circle(m, 4., WHITE, Stroke::new(1.6_f32, rand));
            }
            _ => {}
        }
    }
}

/// Text auf hellem Grund, waagrecht mittig unter `m`.
pub(super) fn schild(p: &Painter, m: Pos2, text: &str, farbe: Color32) {
    let g = p.layout_no_wrap(text.to_owned(), sem(11.), farbe);
    let r = Align2::CENTER_TOP.anchor_size(m, g.size());
    p.rect_filled(r.expand2(vec2(3., 0.)), 2, WHITE.gamma_multiply(0.9));
    p.galley(r.min, g, farbe);
}
