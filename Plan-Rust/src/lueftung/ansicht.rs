//! Luftmengen im Grundriss, solange das Fenster offen ist: Raumwerte,
//! Pfeile in Strömungsrichtung und Räume mit Unwucht. Mit Entwurf zeigt der
//! Grundriss dieselbe Vorschau wie die Tabelle.
use super::bilanz::Wegzeile;
use super::fenster::Bild;
use super::*;
use crate::app::{sem, Plan, RED, SUB, TEAL, WARNUNG, WHITE};
use crate::kern::Pt;
use eframe::egui::*;

const UEBER: Color32 = Color32::from_rgb(113, 81, 161);
/// Unter diesem Maßstab (Bildpunkte je Meter) entfällt die Beschriftung.
const TEXT_AB: f32 = 18.;

impl Plan {
    pub(crate) fn luft_zeichnen(&self, p: &Painter, o: Pos2, scale: f32) {
        self.kanal_zeichnen(p, o, scale);
        let Some(b) = self.luft.bild.as_ref().filter(|_| self.luft.offen) else {
            return;
        };
        let map = |a: Pt| o + vec2(a.x as f32, a.y as f32) * scale;
        grundriss(
            p,
            b,
            self.book.index(),
            self.luft.raum.as_deref(),
            scale,
            &map,
        );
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
    let unwucht = b.bilanz.unwuchtraeume();
    for r in b.modell.raeume.iter().filter(|r| r.ix == ix) {
        let schief = unwucht.contains(r.key.as_str());
        let stift = match (schief, gewaehlt == Some(r.key.as_str())) {
            (true, an) => Stroke::new(if an { 3_f32 } else { 2. }, RED),
            (false, true) => Stroke::new(2_f32, TEAL),
            (false, false) => continue,
        };
        let punkte: Vec<Pos2> = r.kontur.iter().map(|q| map(*q)).collect();
        p.add(Shape::closed_line(punkte, stift));
    }
    for w in b
        .bilanz
        .wege
        .iter()
        .filter(|w| w.ebenen.contains(&Some(ix)))
    {
        weg(p, b, w, ix, scale, map);
    }
    if scale < TEXT_AB {
        return;
    }
    for r in b.modell.raeume.iter().filter(|r| r.ix == ix) {
        let Some(z) = b.bilanz.raum(&r.key).filter(|z| z.schritt.is_some()) else {
            continue;
        };
        let wert = |v: Option<f64>| v.map_or_else(|| "offen".to_string(), zahl);
        let status = match z.mengen.saldo {
            Some(s) if s.abs() > GENAU => (format!("Saldo {}", saldo(s)), RED),
            Some(_) => ("ausgeglichen".to_string(), SUB),
            None => ("Bilanz offen".to_string(), WARNUNG),
        };
        let zeilen = [
            (format!("Zu {} m³/h", wert(z.mengen.zu)), TEAL),
            (format!("Ab {} m³/h", wert(z.mengen.ab)), RED),
            status,
        ];
        // Unter dem Raumstempel, der auf der Raummitte sitzt.
        let mut oben = map(r.mitte) + vec2(0., 26.);
        for (text, farbe) in zeilen {
            oben.y += schild(p, oben, Align2::CENTER_TOP, &text, farbe);
        }
    }
}

/// Text auf hellem Grund. Liefert die Höhe.
pub(super) fn schild(p: &Painter, pos: Pos2, anker: Align2, text: &str, farbe: Color32) -> f32 {
    let g = p.layout_no_wrap(text.to_owned(), sem(11.), farbe);
    let r = anker.anchor_size(pos, g.size());
    p.rect_filled(r.expand2(vec2(3., 0.)), 2, WHITE.gamma_multiply(0.88));
    let hoehe = r.height();
    p.galley(r.min, g, farbe);
    hoehe
}

fn weg(p: &Painter, b: &Bild, w: &Wegzeile, ix: usize, scale: f32, map: &impl Fn(Pt) -> Pos2) {
    // Tatsächliche Richtung. Ohne Menge gilt die eingetragene.
    let gegen = w.menge.is_some_and(|v| v < 0.);
    let (von, nach) = if gegen { (1, 0) } else { (0, 1) };
    let mitte = |i: usize| {
        (w.ebenen[i] == Some(ix))
            .then(|| b.modell.raum(&w.enden[i]))
            .flatten()
            .map(|r| map(r.mitte))
    };
    let menge = w
        .menge
        .map_or_else(|| "offen".to_string(), |v| zahl(v.abs()));
    let farbe = if w.menge.is_some() { UEBER } else { WARNUNG };
    let stift = Stroke::new(2_f32, farbe);
    let text = format!("Ü{} {menge}", w.id);
    let tuer = b
        .luft
        .wege
        .get(&w.id)
        .and_then(|w| w.tuer.as_ref())
        .and_then(|t| b.modell.tuer(t.id).filter(|o| o.kennung == t.kennung));
    let (a, z) = match (mitte(von), mitte(nach)) {
        (Some(a), Some(z)) => match tuer {
            // Durch die Tür, quer zur Wand und in Strömungsrichtung.
            Some(t) => {
                let m = map(t.mitte);
                let dort = |i: usize| b.modell.raeume[i].key == w.enden[von];
                let seite = if t.seiten[0].is_some_and(dort) {
                    -1.
                } else {
                    1.
                };
                let l = (0.55 * scale).clamp(14., 46.);
                let d = vec2(t.quer.x as f32, t.quer.y as f32) * (seite * l);
                (m - d, m + d)
            }
            None => (a + (z - a) * 0.25, a + (z - a) * 0.75),
        },
        // Weg in ein anderes Geschoss. Hier steht nur der Raum dieser Ebene.
        (a, z) => {
            let Some(m) = a.or(z) else { return };
            if scale >= TEXT_AB {
                let (wort, i) = if a.is_some() {
                    ("nach", nach)
                } else {
                    ("aus", von)
                };
                let text = format!("{text} {wort} {}", w.namen[i]);
                schild(p, m - vec2(0., 26.), Align2::CENTER_BOTTOM, &text, farbe);
            }
            return;
        }
    };
    if w.menge.is_some() {
        p.arrow(a, z - a, stift);
    } else {
        p.extend(Shape::dashed_line(&[a, z], stift, 5., 4.));
        p.arrow(
            z - (z - a).normalized() * 2.,
            (z - a).normalized() * 2.,
            stift,
        );
    }
    if scale >= TEXT_AB {
        schild(
            p,
            a + (z - a) * 0.5 + vec2(6., 6.),
            Align2::LEFT_TOP,
            &text,
            farbe,
        );
    }
}
