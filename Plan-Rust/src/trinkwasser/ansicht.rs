//! Trinkwasser im Grundriss, solange das Fenster offen ist: Netz, Weg zur
//! gewählten oder ungünstigsten Entnahmestelle, Ringe und offene Enden. Mit
//! Entwurf zeigt der Grundriss dieselbe Vorschau wie die Tabellen.
use super::bericht::zahl;
use super::fenster::Reiter;
use super::netz::Befundart;
use super::*;
use crate::app::{sem, Plan, INK, SUB, TEAL, WARNUNG, WHITE};
use crate::kern::Pt;
use eframe::egui::*;
use std::collections::BTreeSet;

/// Unter diesem Maßstab (Bildpunkte je Meter) bleiben nur die wichtigsten Texte.
const TEXT_AB: f32 = 18.;
/// Kürzer gezeichnete Strecken gelten im Grundriss als lotrecht.
const LOTRECHT: f32 = 3.;

/// Was der Grundriss neben dem Netz hervorhebt.
struct Auswahl {
    ziel: Option<u32>,
    strecke: Option<u32>,
    /// SAN-03: Strecken mit Rücklauf.
    kreis: BTreeSet<u32>,
}

impl Plan {
    pub(crate) fn trinkwasser_zeichnen(&self, p: &Painter, o: Pos2, scale: f32) {
        let f = &self.trinkwasser;
        let Some(a) = f
            .bild
            .as_ref()
            .filter(|_| f.offen)
            .and_then(|b| b.strang(f.strang))
        else {
            return;
        };
        let map = |q: Pt| o + vec2(q.x as f32, q.y as f32) * scale;
        let wahl = Auswahl {
            ziel: f.ziel(a),
            strecke: f
                .strecke
                .filter(|_| f.reiter == Reiter::Strecken || f.reiter.warm()),
            kreis: f
                .bild
                .as_ref()
                .filter(|_| f.reiter.warm())
                .and_then(|b| b.kreise.get(&a.netz.strang))
                .map(|e| e.baum.strecken.clone())
                .unwrap_or_default(),
        };
        netzbild(p, a, &wahl, self.book.index(), scale, &map);
    }
}

fn netzbild(
    p: &Painter,
    a: &Auswertung,
    wahl: &Auswahl,
    ix: usize,
    scale: f32,
    map: &impl Fn(Pt) -> Pos2,
) {
    let n = &a.netz;
    let von_art = |art: Befundart| a.ordnung.befunde.iter().filter(move |b| b.art == art);
    let ring: BTreeSet<u32> = von_art(Befundart::Ring)
        .flat_map(|b| b.strecken.iter().copied())
        .collect();
    let mut ringtext = None;
    for (id, s) in &n.strecken {
        let (Some(x), Some(y)) = (n.punkte.get(&s.von), n.punkte.get(&s.nach)) else {
            continue;
        };
        if x.geschoss != ix && y.geschoss != ix {
            continue;
        }
        let (u, v) = (map(x.ort), map(y.ort));
        if wahl.strecke == Some(*id) {
            p.line_segment([u, v], Stroke::new(9_f32, INK.gamma_multiply(0.35)));
            schild(p, u + (v - u) * 0.5, &format!("Strecke {id}"), INK);
        }
        if ring.contains(id) {
            p.extend(Shape::dashed_line(
                &[u, v],
                Stroke::new(4_f32, WARNUNG),
                9.,
                5.,
            ));
            if u.distance(v) > LOTRECHT {
                ringtext.get_or_insert(u + (v - u) * 0.5);
            }
        } else {
            p.line_segment([u, v], Stroke::new(1.6_f32, SUB));
        }
        // Der Rücklauf liegt gestrichelt neben seiner Strecke.
        let laenge = u.distance(v);
        if wahl.kreis.contains(id) && laenge > LOTRECHT {
            let quer = (v - u).rot90() / laenge * 6.;
            let linie = [u + quer, v + quer];
            p.extend(Shape::dashed_line(
                &linie,
                Stroke::new(2_f32, WARNUNG),
                6.,
                4.,
            ));
        }
    }
    if let Some(id) = wahl.ziel {
        weg(p, a, id, ix, scale, map);
    }
    for (id, q) in n.punkte.iter().filter(|(_, q)| q.geschoss == ix) {
        let m = map(q.ort);
        match q.art {
            Punktart::Uebergabe => {
                p.rect_filled(Rect::from_center_size(m, vec2(11., 11.)), 2, TEAL);
                if scale >= TEXT_AB {
                    schild(p, m - vec2(0., 22.), "Übergabe", TEAL);
                }
            }
            Punktart::Entnahme if wahl.ziel != Some(*id) => {
                p.circle(m, 4., WHITE, Stroke::new(1.6_f32, SUB));
            }
            _ => {}
        }
    }
    for b in von_art(Befundart::OffenesEnde) {
        for q in b.punkte.iter().filter_map(|id| n.punkte.get(id)) {
            if q.geschoss == ix {
                let m = map(q.ort);
                p.circle_stroke(m, 7., Stroke::new(2_f32, WARNUNG));
                schild(p, m + vec2(0., 9.), "offenes Ende", WARNUNG);
            }
        }
    }
    if let Some(id) = wahl.ziel {
        zielpunkt(p, a, id, ix, map);
    }
    // Zuletzt, damit nichts den Hinweis verdeckt.
    if let Some(m) = ringtext {
        schild(p, m, "Ring · ungeklärt", WARNUNG);
    }
}

/// Weg ab der Übergabe mit Fließrichtung. Lotrechte Strecken sind Kreise.
fn weg(p: &Painter, a: &Auswertung, id: u32, ix: usize, scale: f32, map: &impl Fn(Pt) -> Pos2) {
    let n = &a.netz;
    for w in a.ordnung.wegpunkte(n, id).windows(2) {
        let (x, y) = (&n.punkte[&w[0]], &n.punkte[&w[1]]);
        if x.geschoss != ix && y.geschoss != ix {
            continue;
        }
        let (u, v) = (map(x.ort), map(y.ort));
        let laenge = u.distance(v);
        if laenge > LOTRECHT {
            p.line_segment([u, v], Stroke::new(5_f32, TEAL));
        }
        if laenge > 30. {
            let d = (v - u) / laenge;
            p.arrow(
                u + (v - u) * 0.5 - d * 7.,
                d * 14.,
                Stroke::new(1.6_f32, WHITE),
            );
        }
        let anderes = match (x.geschoss == ix, y.geschoss == ix) {
            (true, false) => Some((u, format!("nach {}", y.ebene))),
            (false, true) => Some((v, format!("aus {}", x.ebene))),
            _ => None,
        };
        if laenge <= LOTRECHT || anderes.is_some() {
            let m = anderes.as_ref().map_or(v, |(m, _)| *m);
            p.circle_stroke(m, 9., Stroke::new(3_f32, TEAL));
        }
        if let Some((m, text)) = anderes.filter(|_| scale >= TEXT_AB) {
            schild(p, m + vec2(0., 11.), &text, TEAL);
        }
    }
}

fn zielpunkt(p: &Painter, a: &Auswertung, id: u32, ix: usize, map: &impl Fn(Pt) -> Pos2) {
    let q = &a.netz.punkte[&id];
    if q.geschoss != ix {
        return;
    }
    let m = map(q.ort);
    p.circle(m, 6., TEAL, Stroke::new(2_f32, WHITE));
    let wort = if a.unguenstigste().is_some_and(|z| z.punkt == id) {
        "Ungünstigste Entnahmestelle"
    } else {
        "Entnahmestelle"
    };
    let oben = m - vec2(0., 44.);
    schild(p, oben, &format!("{wort} {id}"), TEAL);
    let (text, farbe) = match a.zeile(id) {
        Some(z) if a.vollstaendig() => {
            (format!("Reserve {} kPa", zahl(z.reserve / 1000., 1)), TEAL)
        }
        Some(z) => (
            format!("Reserve {} kPa · ungeklärt", zahl(z.reserve / 1000., 1)),
            WARNUNG,
        ),
        None => ("ungeklärt".to_string(), WARNUNG),
    };
    schild(p, oben + vec2(0., 16.), &text, farbe);
}

/// Text auf hellem Grund, waagrecht mittig unter `m`.
fn schild(p: &Painter, m: Pos2, text: &str, farbe: Color32) {
    let g = p.layout_no_wrap(text.to_owned(), sem(11.), farbe);
    let r = Align2::CENTER_TOP.anchor_size(m, g.size());
    p.rect_filled(r.expand2(vec2(3., 0.)), 2, WHITE.gamma_multiply(0.9));
    p.galley(r.min, g, farbe);
}
