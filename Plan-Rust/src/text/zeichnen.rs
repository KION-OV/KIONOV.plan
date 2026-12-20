//! Gemeinsame Geometrie für Bildschirm und Planausgabe. Beide verwenden
//! dieselben Zeilen, Rahmen und Hinweislinien in Papier-mm.
use super::{drehen, lage, mm_zu_m, satz, Lage, Text};
use crate::{
    app::{Plan, INK, RED, TEAL},
    detail::Book,
    kern::{Doc, Pt},
    planblatt::Drawing,
};
use eframe::egui::{
    epaint::TextShape, pos2, Color32, FontId, Painter, Pos2, Shape, Stroke, Vec2,
};

/// Pfeillänge der Hinweislinie in Papier-mm.
const PFEIL: f64 = 2.2;

pub struct Geo {
    /// Zeilen mit Bezugspunkt im Modell. Der Bezugspunkt liegt links,
    /// mittig oder rechts auf halber Zeilenhöhe.
    pub zeilen: Vec<(String, Pt)>,
    pub rahmen: [Pt; 4],
    pub linie: Option<(Pt, Pt)>,
    pub pfeil: Option<[Pt; 3]>,
    /// Schriftgröße in Modellmetern.
    pub hoehe: f64,
}

pub fn geometrie(t: &Text, l: &Lage, massstab: u32) -> Geo {
    let f = mm_zu_m(massstab);
    let s = satz(&l.inhalt, t.groesse, t.ausrichtung);
    let welt = |v: [f64; 2]| {
        let r = drehen(v, t.drehung);
        l.pos + Pt::new(r[0] * f, r[1] * f)
    };
    let zeilen = s
        .zeilen
        .iter()
        .map(|(z, mitte, _)| (z.clone(), welt([0., mitte[1]])))
        .collect();
    let [mx, my] = s.mitte;
    let [hx, hy] = s.halb;
    let rahmen = [
        welt([mx - hx, my - hy]),
        welt([mx + hx, my - hy]),
        welt([mx + hx, my + hy]),
        welt([mx - hx, my + hy]),
    ];
    let (mut linie, mut pfeil) = (None, None);
    if let Some(ziel) = l.hinweis {
        let d = ziel - l.pos;
        let lokal = drehen([d.x / f, d.y / f], -t.drehung);
        let rand = [
            lokal[0].clamp(mx - hx, mx + hx),
            lokal[1].clamp(my - hy, my + hy),
        ];
        let laenge = (lokal[0] - rand[0]).hypot(lokal[1] - rand[1]);
        if laenge > 0.5 {
            let start = welt(rand);
            linie = Some((start, ziel));
            if laenge > PFEIL * 1.5 {
                let u = [(rand[0] - lokal[0]) / laenge, (rand[1] - lokal[1]) / laenge];
                let b = [lokal[0] + u[0] * PFEIL, lokal[1] + u[1] * PFEIL];
                let n = [-u[1] * PFEIL * 0.32, u[0] * PFEIL * 0.32];
                pfeil = Some([
                    ziel,
                    welt([b[0] + n[0], b[1] + n[1]]),
                    welt([b[0] - n[0], b[1] - n[1]]),
                ]);
            }
        }
    }
    Geo {
        zeilen,
        rahmen,
        linie,
        pfeil,
        hoehe: t.groesse * f,
    }
}

/// Zeichen, die die Helvetica der PDF-Ausgabe nicht kennt, werden ersetzt.
pub fn pdf_text(s: &str) -> String {
    s.chars()
        .map(|c| {
            if crate::planblatt::literal(&c.to_string()).is_ok() {
                c
            } else {
                '?'
            }
        })
        .collect()
}

/// Texte eines Geschosses in eine Planzeichnung in Papier-mm übernehmen.
pub(crate) fn ausgabe(d: &mut Drawing, doc: &Doc, book: &Book, ix: usize, at: impl Fn(Pt) -> Pos2) {
    const SCHRIFT: u32 = 0x172b3b;
    let m = book.meta.scale;
    for (_, t) in book.texte.auf_ebene(ix) {
        let l = lage(doc, book, t);
        let g = geometrie(t, &l, m);
        let winkel = -(t.drehung.to_radians()) as f32;
        let fs = t.groesse as f32;
        let ausr = t.ausrichtung;
        for (z, p) in &g.zeilen {
            if z.trim().is_empty() {
                continue;
            }
            let z = pdf_text(z);
            let w = crate::planblatt::width(&z, fs, false) as f64;
            // Die PDF-Marke steht in der Zeilenmitte.
            let k = match ausr {
                super::Ausrichtung::Links => 0.5,
                super::Ausrichtung::Mitte => 0.,
                super::Ausrichtung::Rechts => -0.5,
            };
            let v = drehen([k * w * mm_zu_m(m), 0.], t.drehung);
            let mitte = at(*p + Pt::new(v[0], v[1]));
            d.marks.push(crate::planblatt::Mark::Text(mitte, z, fs, SCHRIFT, false, winkel));
        }
        if t.rahmen {
            let r = g.rahmen.map(&at);
            d.path([r[0], r[1], r[2], r[3], r[0]], SCHRIFT, 0.18);
        }
        if let Some((a, b)) = g.linie {
            d.line(at(a), at(b), 0.18, SCHRIFT);
        }
        if let Some(p) = g.pfeil {
            d.path(p.map(&at).to_vec(), SCHRIFT, 0.);
        }
    }
}

impl Plan {
    /// Texte der aktiven Ebene auf der Zeichenfläche.
    pub(crate) fn texte_zeichnen(&self, p: &Painter, o: Pos2, scale: f32) {
        let ix = self.book.index();
        let m = self.book.meta.scale;
        let map = |q: Pt| pos2(o.x + (q.x * scale as f64) as f32, o.y + (q.y * scale as f64) as f32);
        let bearbeitet = self.text.editor.as_ref().and_then(|e| e.id);
        let doc = self.current();
        for (id, t) in self.book.texte.auf_ebene(ix) {
            if bearbeitet == Some(id) {
                continue;
            }
            let mut t = t.clone();
            if let Some(z) = self.text.zug.as_ref().filter(|z| z.id == id) {
                t.pos = t.pos + z.um;
                if t.bezug.is_none() {
                    t.hinweis = t.hinweis.map(|h| h + z.um);
                }
            }
            let l = lage(doc, &self.book, &t);
            let gewaehlt = self.text.gewaehlt == Some(id);
            let farbe = if l.verwaist { RED } else { INK };
            zeichne(p, &t, &l, m, &map, scale, farbe, gewaehlt);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn zeichne(
    p: &Painter,
    t: &Text,
    l: &Lage,
    massstab: u32,
    map: &impl Fn(Pt) -> Pos2,
    scale: f32,
    farbe: Color32,
    gewaehlt: bool,
) {
    let g = geometrie(t, l, massstab);
    let px = (g.hoehe * scale as f64) as f32;
    let strich = Stroke::new(1f32, farbe);
    let rahmen: Vec<Pos2> = g.rahmen.iter().map(|&q| map(q)).collect();
    if gewaehlt {
        p.add(Shape::convex_polygon(
            rahmen.clone(),
            Color32::from_rgba_unmultiplied(0, 120, 140, 28),
            Stroke::new(1.4f32, TEAL),
        ));
    } else if t.rahmen {
        p.add(Shape::closed_line(rahmen.clone(), strich));
    }
    if gewaehlt && t.rahmen {
        p.add(Shape::closed_line(rahmen, strich));
    }
    if let Some((a, b)) = g.linie {
        p.line_segment([map(a), map(b)], strich);
    }
    if let Some(q) = g.pfeil {
        p.add(Shape::convex_polygon(q.iter().map(|&v| map(v)).collect(), farbe, Stroke::NONE));
    }
    if px < 2.5 {
        // Zu klein zum Lesen: Platzhalter je Zeile.
        for (z, q) in &g.zeilen {
            if !z.is_empty() {
                p.circle_filled(map(*q), 1.2, farbe);
            }
        }
        return;
    }
    // Sehr große Schriften begrenzt der Bildschirm, die Lage bleibt richtig.
    let px = px.min(160.);
    let winkel = -(t.drehung.to_radians()) as f32;
    let (s, c) = winkel.sin_cos();
    let rot = |v: Vec2| Vec2::new(c * v.x - s * v.y, s * v.x + c * v.y);
    for (z, q) in &g.zeilen {
        if z.is_empty() {
            continue;
        }
        let galley = p.layout_no_wrap(z.clone(), FontId::proportional(px), farbe);
        let gs = galley.size();
        let ax = match t.ausrichtung {
            super::Ausrichtung::Links => 0.,
            super::Ausrichtung::Mitte => gs.x * 0.5,
            super::Ausrichtung::Rechts => gs.x,
        };
        let pos = map(*q) - rot(Vec2::new(ax, gs.y * 0.5));
        p.add(TextShape::new(pos, galley, farbe).with_angle(winkel));
    }
}
