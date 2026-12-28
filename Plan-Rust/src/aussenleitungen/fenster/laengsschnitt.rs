//! Längsschnitt der gewählten Leitung: Gelände, Aushub, Stützmauer, Rohr und
//! querende Leitungen. Er folgt jeder Änderung, auch der Vorschau.
use super::super::ansicht::{farbe, ton};
use super::super::lauf::{ACHSE, SCHEITEL, UNTEN};
use super::super::pruefung::hoehe;
use super::*;
use crate::app::{EDGE, SUB, WARNUNG};

const BODEN: Color32 = Color32::from_rgb(120, 86, 48);

pub(super) fn zeigen(ui: &mut Ui, groesse: Vec2, u: &Umfeld, e: &Editor) {
    let (r, p) = ui.allocate_painter(groesse, Sense::hover());
    let flaeche = r.rect;
    p.rect_filled(flaeche, 9, WHITE);
    p.rect_stroke(flaeche, 9, Stroke::new(1_f32, EDGE), StrokeKind::Inside);
    let klein = FontId::proportional(11.);
    let leer = |t: &str| {
        p.text(flaeche.center(), Align2::CENTER_CENTER, t, FontId::proportional(13.), SUB);
    };
    let Some(bild) = &e.bild else { return };
    let (leitungen, ergebnis) = stand(u, bild);
    let neu = match &bild.vorschau {
        Some(Ok(v)) => v.teil,
        _ => None,
    };
    let id = match neu.or(e.wahl) {
        Some(Teil::Leitung(i)) => i,
        _ => return leer("Leitung wählen, um ihren Längsschnitt zu sehen."),
    };
    let (Some(d), Some(l), Some(f)) = (leitungen.leitungen.get(&id), ergebnis.lauf(id), ergebnis.profile.get(&id)) else {
        return leer("Leitung wählen, um ihren Längsschnitt zu sehen.");
    };

    let mut z: Vec<f64> = [&f.bestand, &f.planung, &f.aushub].into_iter().flatten().flatten().map(|p| p[1]).collect();
    z.extend(l.stellen.iter().flat_map(|s| s.kote).flatten());
    z.extend(f.mauern.iter().flat_map(|m| [m.fuss, m.fuss + m.hoehe]));
    let Some(&erste) = z.first() else {
        return leer("Weder Gelände noch Höhen vorhanden.");
    };
    let (lo, hi) = z.iter().fold((erste, erste), |(a, b), z| (a.min(*z), b.max(*z)));
    let (lo, hi) = (lo - 0.3, hi + 0.3);
    let feld = Rect::from_min_max(flaeche.min + vec2(54., 30.), flaeche.max - vec2(16., 26.));
    let lang = l.laenge().max(0.01);
    let map = |s: f64, z: f64| {
        pos2(
            feld.left() + (s / lang) as f32 * feld.width(),
            feld.bottom() - ((z - lo) / (hi - lo)) as f32 * feld.height(),
        )
    };
    let ueberhoeht = (f64::from(feld.height()) / (hi - lo)) / (f64::from(feld.width()) / lang);
    let titel = format!("{} · Längsschnitt, {}-fach überhöht", leitungen.titel(Teil::Leitung(id)), zahl(ueberhoeht, 1));
    p.text(flaeche.min + vec2(12., 8.), Align2::LEFT_TOP, titel, FontId::proportional(12.), INK);

    // Höhenraster in ganzen Stufen.
    let stufe = [0.25, 0.5, 1., 2., 5., 10., 20., 50.].into_iter().find(|s| (hi - lo) / s <= 6.).unwrap_or(100.);
    let mut h = (lo / stufe).ceil() * stufe;
    while h <= hi {
        let y = map(0., h).y;
        p.line_segment([pos2(feld.left(), y), pos2(feld.right(), y)], Stroke::new(0.5_f32, EDGE));
        p.text(pos2(feld.left() - 6., y), Align2::RIGHT_CENTER, zahl(h, 2), klein.clone(), SUB);
        h += stufe;
    }
    let mut letzte = f32::MIN;
    for s in &l.stellen {
        let x = map(s.station, lo).x;
        if x - letzte > 34. {
            p.text(pos2(x, feld.bottom() + 5.), Align2::CENTER_TOP, zahl(s.station, 1), klein.clone(), SUB);
            letzte = x;
        }
    }

    let zug = |z: &[[f64; 2]]| z.iter().map(|[s, h]| map(*s, *h)).collect::<Vec<_>>();
    for z in &f.aushub {
        // Fläche zwischen geplantem Gelände und Aushub.
        for w in z.windows(2).filter(|w| w[1][0] - w[0][0] > EPS) {
            let oben = |s: f64| hoehe(&f.planung, s).or_else(|| hoehe(&f.bestand, s));
            if let (Some(a), Some(b)) = (oben(w[0][0]), oben(w[1][0])) {
                let q = vec![map(w[0][0], a), map(w[1][0], b), map(w[1][0], w[1][1]), map(w[0][0], w[0][1])];
                p.add(Shape::convex_polygon(q, WARNUNG.gamma_multiply(0.12), Stroke::NONE));
            }
        }
        p.add(Shape::line(zug(z), Stroke::new(1.6_f32, WARNUNG)));
    }
    if f.bestand != f.planung {
        for z in &f.bestand {
            p.extend(Shape::dashed_line(&zug(z), Stroke::new(1.2_f32, BODEN), 6., 4.));
        }
    }
    for z in &f.planung {
        p.add(Shape::line(zug(z), Stroke::new(2_f32, BODEN)));
    }
    for m in &f.mauern {
        let b = map(m.station, m.fuss);
        let t = map(m.station, m.fuss + m.hoehe);
        let halb = ((m.breite / 2. / lang) as f32 * feld.width()).max(3.);
        p.rect_filled(Rect::from_min_max(pos2(b.x - halb, t.y), pos2(b.x + halb, b.y)), 0, SUB);
        p.text(pos2(b.x, t.y - 3.), Align2::CENTER_BOTTOM, format!("Stützmauer {}", m.nr), klein.clone(), SUB);
    }

    let c = farbe(ton(d));
    for [a, b] in l.strecken() {
        let punkte = |k: usize| Some([map(a.station, a.kote[k]?), map(b.station, b.kote[k]?)]);
        match (punkte(SCHEITEL), punkte(UNTEN), punkte(ACHSE)) {
            (Some([a, b]), Some([d, e]), _) => {
                p.add(Shape::convex_polygon(vec![a, b, e, d], c.gamma_multiply(0.35), Stroke::new(1.2_f32, c)));
            }
            (_, _, Some(k)) => {
                p.line_segment(k, Stroke::new(1.6_f32, c));
            }
            _ => {
                let t = map((a.station + b.station) / 2., (lo + hi) / 2.);
                p.text(t, Align2::CENTER_CENTER, "Tiefe unbekannt", FontId::proportional(13.), c);
            }
        }
    }
    for s in &l.stellen {
        if let Some(z) = s.kote[ACHSE].or(s.kote[SCHEITEL]).or(s.kote[super::super::lauf::SOHLE]) {
            p.circle(map(s.station, z), 3., WHITE, Stroke::new(1.4_f32, c));
        }
    }
    for q in &f.querungen {
        let (Some(o), Some(x)) = (ergebnis.lauf(q.andere), leitungen.leitungen.get(&q.andere)) else { continue };
        let farbe = farbe(ton(x));
        let name = Teil::Leitung(q.andere).kennung();
        match (o.kote(ACHSE, q.station_andere), x.aussen) {
            (Some(z), Some(da)) => {
                let r = vec2((da / 2. / lang) as f32 * feld.width(), (da / 2. / (hi - lo)) as f32 * feld.height());
                let m = map(q.station, z);
                p.add(Shape::ellipse_stroke(m, r.max(vec2(3., 3.)), Stroke::new(1.8_f32, farbe)));
                p.text(m + vec2(8., 8.), Align2::LEFT_TOP, name, klein.clone(), farbe);
            }
            _ => {
                let k = [map(q.station, lo), map(q.station, hi)];
                p.extend(Shape::dashed_line(&k, Stroke::new(1_f32, farbe), 2., 4.));
                p.text(k[0] + vec2(4., -4.), Align2::LEFT_BOTTOM, format!("{name}, Tiefe unbekannt"), klein.clone(), farbe);
            }
        }
    }
    for b in ergebnis.bedarf.iter().filter(|b| b.leitung == id) {
        let k = [map(b.station, lo), map(b.station, hi)];
        p.extend(Shape::dashed_line(&k, Stroke::new(1.2_f32, WARNUNG), 4., 3.));
        p.text(k[1], Align2::CENTER_BOTTOM, "Ortung", klein.clone(), WARNUNG);
    }
}
