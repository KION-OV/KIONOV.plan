//! Gewählter Strang im Grundriss, solange das Fenster offen ist: Verlauf,
//! Strömungsrichtung, Luftmenge und Geschwindigkeit je Teilstrecke. Offene
//! Ergebnisse sind gestrichelt.
use super::fenster::Wahl;
use super::*;
use crate::app::{Plan, RED, TEAL, WARNUNG};
use crate::kern::Pt;
use crate::lueftung::ansicht::schild;
use eframe::egui::*;

/// Unter diesem Maßstab (Bildpunkte je Meter) entfällt die Beschriftung.
const TEXT_AB: f32 = 18.;

impl Plan {
    pub(crate) fn kanal_zeichnen(&self, p: &Painter, o: Pos2, scale: f32) {
        let f = &self.luft.kanaele;
        let Some(b) = f.bild.as_ref().filter(|_| f.offen) else {
            return;
        };
        let (Some(w), Some(netz)) = (&b.werte, b.lage.netz(&f.strang)) else {
            return;
        };
        let ix = self.book.index();
        let map = |a: Pt| o + vec2(a.x as f32, a.y as f32) * scale;
        let grund = if w.zuluft { TEAL } else { RED };
        for z in &w.strecken {
            let (Some(a), Some(e)) = (netz.punkte.get(&z.enden[0]), netz.punkte.get(&z.enden[1]))
            else {
                continue;
            };
            if a.geschoss != ix && e.geschoss != ix {
                continue;
            }
            let farbe = if z.offen.is_some() { WARNUNG } else { grund };
            let an = f.wahl == Some(Wahl::Strecke(z.id));
            let stift = Stroke::new(if an { 4_f32 } else { 2. }, farbe);
            let (von, nach) = (map(a.ort), map(e.ort));
            let d = nach - von;
            if d.length() < 1. {
                // Steigstrecke. Im Grundriss ein Punkt.
                p.circle_stroke(von, 7., stift);
            } else {
                if z.offen.is_some() {
                    p.extend(Shape::dashed_line(&[von, nach], stift, 6., 4.));
                } else {
                    p.line_segment([von, nach], stift);
                }
                // Pfeil in Strömungsrichtung auf der Mitte.
                let r = d.normalized() * d.length().min(12.);
                p.arrow(von + d * 0.5 - r * 0.5, r, stift);
            }
            if scale >= TEXT_AB {
                let q = z.menge.map_or_else(|| "offen".to_string(), zahl);
                let mut text = format!("{} · {q} m³/h", z.id);
                if let Some(v) = z.v {
                    text += &format!(" · {} m/s", fest(v, 2));
                }
                let ort = von + d * 0.5 + vec2(8., 6.);
                schild(p, ort, Align2::LEFT_TOP, &text, farbe);
            }
        }
    }
}
