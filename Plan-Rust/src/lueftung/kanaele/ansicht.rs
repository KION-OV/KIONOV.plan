//! Gewählter Strang im Grundriss, solange das Fenster offen ist: Verlauf,
//! Strömungsrichtung, Luftmenge und Geschwindigkeit je Teilstrecke. Offene
//! Ergebnisse sind gestrichelt.
use super::fenster::{Reiter, Wahl};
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
        let ziel = f.wegziel(w).and_then(|id| w.auslass(id));
        let weg: &[u32] = ziel.map(|a| a.weg.as_slice()).unwrap_or_default();
        for z in &w.strecken {
            let (Some(a), Some(e)) = (netz.punkte.get(&z.enden[0]), netz.punkte.get(&z.enden[1]))
            else {
                continue;
            };
            if a.geschoss != ix && e.geschoss != ix {
                continue;
            }
            let farbe = if z.offen.is_some() { WARNUNG } else { grund };
            let an = f.wahl == Some(Wahl::Strecke(z.id)) || weg.contains(&z.id);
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
                if let Some(dp) = z.gesamt.filter(|_| weg.contains(&z.id)) {
                    text += &format!(" · {} Pa", fest(dp, 1));
                }
                let ort = von + d * 0.5 + vec2(8., 6.);
                schild(p, ort, Align2::LEFT_TOP, &text, farbe);
            }
        }
        // Summe am Ende des hervorgehobenen Wegs.
        if let Some((a, punkt)) = ziel
            .and_then(|a| Some((a, netz.punkte.get(&a.id)?)))
            .filter(|(_, punkt)| punkt.geschoss == ix)
        {
            let ort = map(punkt.ort);
            let farbe = if a.verlust.is_some() { grund } else { WARNUNG };
            p.circle_stroke(ort, 9., Stroke::new(3_f32, farbe));
            let text = a.verlust.map_or_else(
                || format!("{} · Druckverlust offen", a.name),
                |v| format!("{} · {} Pa ab Gerät", a.name, fest(v, 1)),
            );
            if !matches!(f.reiter, Reiter::Abgleich | Reiter::Schall) {
                schild(p, ort + vec2(12., -8.), Align2::LEFT_BOTTOM, &text, farbe);
            }
        }
        // Beim Schall steht an jedem Auslass der Pegel seines Raums.
        if f.reiter == Reiter::Schall && scale >= TEXT_AB {
            for z in w.schall.iter().flat_map(|s| &s.auslaesse) {
                let Some(punkt) = netz.punkte.get(&z.id).filter(|p| p.geschoss == ix) else {
                    continue;
                };
                let raum = z.raum.as_ref().and_then(|(key, _)| b.schall.raum(key));
                let (text, farbe) = match raum.and_then(|r| r.bewertet) {
                    Some(v) => (format!("{} · Raum {} dB(A)", z.name, fest(v, 1)), grund),
                    None => (format!("{} · Schall offen", z.name), WARNUNG),
                };
                let ort = map(punkt.ort) + vec2(12., -8.);
                schild(p, ort, Align2::LEFT_BOTTOM, &text, farbe);
            }
        }
        // Beim Abgleich steht an jedem Auslass seine Drosselung.
        if f.reiter != Reiter::Abgleich || scale < TEXT_AB {
            return;
        }
        for z in &w.abgleich.zeilen {
            let Some(punkt) = netz.punkte.get(&z.id).filter(|p| p.geschoss == ix) else {
                continue;
            };
            let farbe = if z.offen.is_some() { WARNUNG } else { grund };
            // Ein langer Grund steht in der Tabelle, im Plan ist dafür kein Platz.
            let kurz = |t: &str| match t.chars().count() {
                0..=24 => t.to_string(),
                _ => "offen".into(),
            };
            let text = match (z.noetig, z.offen.as_deref()) {
                (Some(v), None) => format!("{} · drosseln {} Pa", z.name, fest(v, 1)),
                (Some(v), Some(t)) => {
                    format!("{} · drosseln {} Pa · {}", z.name, fest(v, 1), kurz(t))
                }
                (None, t) => format!("{} · {}", z.name, kurz(t.unwrap_or("offen"))),
            };
            let ort = map(punkt.ort) + vec2(12., -8.);
            schild(p, ort, Align2::LEFT_BOTTOM, &text, farbe);
        }
    }
}
