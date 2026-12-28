//! LAND-09 · Freianlagen im Lageplan und im 3D-Bild: Umrisse, Mauern, Zäune,
//! Tore, Bäume mit Krone, Wurzelbereich und Schutzabstand, Konflikte in Rot.
//! Bestand und Entfall sind gestrichelt und stehen zusätzlich als Wort dabei.
use super::*;
use eframe::egui::{Painter, Rect, Shape};
use garten::{konflikt::Stufe, Flaechenart, Linienart, Zustand};

const FEHLER: Color32 = Color32::from_rgb(180, 35, 24);
const GRUEN: Color32 = Color32::from_rgb(52, 98, 48);
const WURZEL: Color32 = Color32::from_rgb(128, 84, 40);

fn kreis(m: Pt, r: f64) -> Vec<Pt> {
    (0..=48)
        .map(|i| {
            let (s, c) = (f64::from(i) * std::f64::consts::TAU / 48.).sin_cos();
            m + Pt::new(c, s) * r
        })
        .collect()
}
fn titel(name: &str, z: Zustand) -> String {
    match z {
        Zustand::Planung => name.into(),
        _ => format!("{name} · {}", z.titel()),
    }
}

impl Editor {
    pub(super) fn garten_malen(&self, pen: &Painter, cam: Camera, data: &Study) {
        if self.tool != Tool::Garten && !self.review {
            return;
        }
        let gewaehlt = self.garten.gewaehlt.as_ref().filter(|_| !self.review);
        // Die Meldungen gehören zum neuen Stand.
        let meldungen = if self.original_view {
            &[][..]
        } else {
            self.garten.meldungen.as_slice()
        };
        let konflikte = || meldungen.iter().filter(|m| m.stufe == Stufe::Konflikt);
        let farbe = |name: &String, sonst: Color32| {
            if konflikte().any(|m| m.betrifft(name)) {
                FEHLER
            } else if Some(name) == gewaehlt {
                TEAL
            } else {
                sonst
            }
        };
        let hoch = |p: Pt| {
            let z = data.surface.height(&data.tin, p);
            cam.project(v(p, z.unwrap_or(cam.origin[2])))
        };
        let zug = |pts: &[Pt], zu: bool, breite: f32, farbe: Color32, z: Zustand| {
            let mut v = pts.iter().map(|&p| hoch(p)).collect::<Vec<_>>();
            if zu {
                v.extend(v.first().copied());
            }
            let s = Stroke::new(breite, farbe);
            if z == Zustand::Planung {
                pen.add(Shape::line(v, s));
            } else {
                pen.extend(Shape::dashed_line(&v, s, 7., 4.));
            }
        };
        let mut belegt: Vec<Rect> = vec![];
        let mut schild = |at: Pos2, text: String, farbe: Color32| {
            let g = pen.layout_no_wrap(text, FontId::proportional(12.), farbe);
            let r = Rect::from_center_size(at, g.size()).expand(3.);
            if !belegt.iter().any(|b| b.intersects(r)) {
                pen.rect_filled(r, 3., Color32::from_white_alpha(225));
                pen.galley(r.min + vec2(3., 3.), g, farbe);
                belegt.push(r);
            }
        };
        if let Some(g) = data.garten() {
            // Der Text zum Konflikt geht vor allen Namen.
            for m in konflikte() {
                let baum = g.baeume.iter().find(|b| m.betrifft(&b.name));
                if let (Some(b), Some(d)) = (baum, m.fehlt) {
                    let at = hoch(b.ort) + vec2(0., -30.);
                    schild(at, format!("Es fehlen {} m", netz::meter(d)), FEHLER);
                }
            }
            for b in &g.baeume {
                let grund = farbe(&b.name, GRUEN);
                if b.zustand != Zustand::Entfall {
                    if let Some(a) = &b.krone {
                        zug(&kreis(b.ort, a.wert / 2.), true, 1.6, GRUEN, Zustand::Planung);
                    }
                    for (a, col) in [(&b.wurzel, WURZEL), (&b.schutz, grund)] {
                        if let Some(a) = a {
                            zug(&kreis(b.ort, a.wert), true, 1.4, col, Zustand::Bestand);
                        }
                    }
                }
                let at = hoch(b.ort);
                pen.circle_filled(at, 5., grund);
                pen.circle_stroke(at, 5., Stroke::new(1.2_f32, WHITE));
                schild(at + vec2(0., 16.), titel(&b.name, b.zustand), grund);
            }
            for d in &g.dinge {
                let col = farbe(&d.name, INK);
                zug(&d.ecken(), true, 1.8, col, d.zustand);
                schild(hoch(d.ort) + vec2(0., 14.), titel(&d.name, d.zustand), col);
            }
            for l in &g.linien {
                let col = farbe(&l.name, INK);
                let breite = match l.art {
                    Linienart::Mauer => 3.4,
                    Linienart::Zaun => 2.,
                };
                let (voll, tore) = l.zerlegt();
                for &(a, b) in &voll {
                    zug(&[a, b], false, breite, col, l.zustand);
                }
                for &(a, b) in &tore {
                    // Aufgeschlagenes Tor.
                    let auf = a + verkehr::rechts(b - a);
                    zug(&[a, auf], false, 1.8, col, l.zustand);
                    zug(&[auf, b], false, 0.9, col, l.zustand);
                }
                if let Some(&(a, b)) = voll.first() {
                    schild(hoch((a + b) * 0.5), titel(&l.name, l.zustand), col);
                }
            }
            for f in &g.flaechen {
                let sonst = match f.art {
                    Flaechenart::Terrasse | Flaechenart::Belag => INK,
                    _ => GRUEN,
                };
                let col = farbe(&f.name, sonst);
                let ist = Some(&f.name) == gewaehlt;
                zug(&f.ring, true, if ist { 2.8 } else { 1.7 }, col, f.zustand);
                let n = f.ring.len().max(1) as f64;
                let m = f.ring.iter().fold(Pt::default(), |m, &p| m + p) * (1. / n);
                schild(hoch(m), titel(&f.name, f.zustand), col);
            }
        }
        if let Some((_, pts)) = &self.garten.neu {
            zug(pts, false, 2.6, TEAL, Zustand::Planung);
            for (i, &p) in pts.iter().enumerate() {
                pen.circle_filled(hoch(p), 9., TEAL);
                pen.text(
                    hoch(p),
                    Align2::CENTER_CENTER,
                    (i + 1).to_string(),
                    FontId::proportional(12.),
                    WHITE,
                );
            }
        }
    }
}
