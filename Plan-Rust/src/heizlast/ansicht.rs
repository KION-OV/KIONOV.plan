//! Heizlast im Grundriss, solange das Fenster offen ist. Der gewählte Raum ist
//! hervorgehoben und zeigt Hülle, Luft und Summe getrennt. Mit Entwurf zeigt
//! der Grundriss dieselbe Vorschau wie die Tabelle.
use super::bilanz::Raumzeile;
use super::fenster::Bild;
use super::*;
use crate::app::{sem, Plan, INK, SUB, TEAL, WARNUNG, WHITE};
use crate::kern::Pt;
use eframe::egui::*;

/// Unter diesem Maßstab (Bildpunkte je Meter) entfällt die Beschriftung.
const TEXT_AB: f32 = 18.;

impl Plan {
    pub(crate) fn heizlast_zeichnen(&self, p: &Painter, o: Pos2, scale: f32) {
        let Some(b) = self.heizlast.bild.as_ref().filter(|_| self.heizlast.offen) else {
            return;
        };
        let map = |a: Pt| o + vec2(a.x as f32, a.y as f32) * scale;
        let gewaehlt = self.heizlast.raum.as_deref();
        grundriss(p, b, self.book.index(), gewaehlt, scale, &map);
    }
}

fn grundriss(
    p: &Painter,
    b: &Bild,
    ix: usize,
    gewaehlt: Option<&str>,
    scale: f32,
    map: &impl Fn(Pt) -> Pos2,
) {
    for z in b.modell.zonen.iter().filter(|z| z.ix == ix) {
        let Some(zeile) = b.bilanz.raum(&z.key) else {
            continue;
        };
        let an = gewaehlt == Some(z.key.as_str());
        if an {
            let mut netz = Mesh::default();
            for dreieck in crate::platte::dreiecke(&z.kontur) {
                let i = netz.vertices.len() as u32;
                for q in dreieck {
                    netz.colored_vertex(map(q), TEAL.gamma_multiply(0.14));
                }
                netz.add_triangle(i, i + 1, i + 2);
            }
            p.add(Shape::mesh(netz));
        }
        let offen = zeile.erfasst && !zeile.unbeheizt && zeile.summe.is_none();
        let stift = match (an, offen) {
            (true, _) => Some(Stroke::new(3_f32, TEAL)),
            (false, true) => Some(Stroke::new(1.5_f32, WARNUNG)),
            (false, false) => None,
        };
        if let Some(stift) = stift {
            let punkte: Vec<Pos2> = z.kontur.iter().map(|q| map(*q)).collect();
            p.add(Shape::closed_line(punkte, stift));
        }
        if let Some(raum) = b.heizung.raeume.get(&z.key) {
            for (nr, f) in &raum.heizflaechen {
                let Some(front) = &f.front else { continue };
                let [a, b] = front.kante.map(map);
                let farbe = if front.passt(z) { INK } else { WARNUNG };
                p.line_segment([a, b], Stroke::new(4_f32, farbe));
                if an && scale >= TEXT_AB {
                    p.text(
                        a.lerp(b, 0.5),
                        Align2::CENTER_BOTTOM,
                        format!("HK {nr}"),
                        FontId::proportional(11.),
                        farbe,
                    );
                }
            }
        }
        if scale >= TEXT_AB && zeile.erfasst {
            beschriften(p, map(z.mitte), zeile, an);
        }
    }
}

/// Über dem Raumstempel, der auf der Raummitte sitzt. Darunter stehen die
/// Luftmengen, falls auch deren Fenster offen ist.
fn beschriften(p: &Painter, mitte: Pos2, z: &Raumzeile, an: bool) {
    let mut zeilen: Vec<(String, Color32)> = Vec::new();
    if z.unbeheizt {
        let t = z
            .temperatur
            .map_or_else(|| "offen".to_string(), |t| format!("{} °C", zahl(t, 1)));
        zeilen.push((format!("unbeheizt · {t}"), SUB));
    } else {
        match z.summe {
            Some(v) => zeilen.push((format!("{} W", watt(v)), INK)),
            None => zeilen.push(("Heizlast ungeklärt".into(), WARNUNG)),
        }
        // HEI-02: Reicht die Heizfläche?
        if let Some(d) = &z.deckung {
            let text = match (d.deckt(), d.rest) {
                (Some(true), _) => "Heizfläche reicht".into(),
                (Some(false), Some(r)) => format!("Heizfläche fehlt {} W", watt(-r)),
                _ => "Heizfläche offen".to_string(),
            };
            zeilen.push((text, super::eingabe::deckungsfarbe(d)));
        }
        if an {
            let teil = |name: &str, v: Option<f64>| match v {
                Some(v) => (format!("{name} {} W", watt(v)), TEAL),
                None => (format!("{name} offen"), WARNUNG),
            };
            zeilen.push(teil("Luft", z.luft));
            zeilen.push(teil("Hülle", z.huelle));
        }
    }
    // Von unten nach oben, damit die Summe am Stempel steht.
    let mut unten = mitte - vec2(0., 24.);
    for (text, farbe) in zeilen {
        let g = p.layout_no_wrap(text, sem(11.), farbe);
        let r = Align2::CENTER_BOTTOM.anchor_size(unten, g.size());
        p.rect_filled(r.expand2(vec2(3., 0.)), 2, WHITE.gamma_multiply(0.88));
        unten.y -= r.height();
        p.galley(r.min, g, farbe);
    }
}
