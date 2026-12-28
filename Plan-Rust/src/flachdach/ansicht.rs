//! Gefälleplan, 3D, Schnitt und Mengen. Alle Ansichten lesen denselben
//! [`Stand`].
use super::anstau::wasser;
use super::ergebnis::{mm, prozent};
use super::*;
use crate::app::{sem, INK, RED, TEAL, WHITE};
use crate::ausgabe::Meta;
use crate::baukoerper::dach::{innen, wand, Flaeche, Linienart};
use crate::baukoerper::Face;
use eframe::egui::{vec2, Align2, Color32, Galley, Painter, Pos2, Rect, Shape, Stroke, Vec2};

pub(super) const KEHLE: Color32 = Color32::from_rgb(52, 104, 168);
const WASSER: Color32 = Color32::from_rgb(96, 160, 214);
const NOTWEG: Color32 = Color32::from_rgb(168, 78, 16);

/// Maße und Lage eines Notwegs in einem Satz.
pub(super) fn wegtext(w: &Notweg) -> String {
    let mass = match w.art {
        Wegart::Ueberlauf => format!("Öffnung {} × {} mm", zahl(w.breite, 0), zahl(w.hoehe, 0)),
        Wegart::Ablauf => format!("Durchmesser {} mm", zahl(w.breite, 0)),
    };
    format!("{mass}, {} mm über Abdichtung, X {}\u{a0}m, Y {}\u{a0}m", zahl(w.ueber, 0), zahl(w.ort.x, 2), zahl(w.ort.y, 2))
}

/// Schwerpunkt eines konvexen Rings.
fn schwerpunkt(ring: &[Pt]) -> Pt {
    let (mut summe, mut flaeche) = (Pt::default(), 0.);
    for i in 2..ring.len() {
        let (a, b, c) = (ring[0], ring[i - 1], ring[i]);
        let f = ((b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)).abs();
        summe = summe + (a + b + c) * (f / 3.);
        flaeche += f;
    }
    summe * (1. / flaeche.max(1e-12))
}
/// Größtes Stück jeder Gefällefläche.
fn hauptstuecke(k: &Keil) -> Vec<&Flaeche> {
    let mut out: Vec<&Flaeche> = Vec::new();
    for f in &k.flaechen {
        match out.iter_mut().find(|x| (x.teil, x.kante) == (f.teil, f.kante)) {
            Some(x) if x.grundflaeche() < f.grundflaeche() => *x = f,
            Some(_) => {}
            None => out.push(f),
        }
    }
    out
}
/// Pfeil in Fließrichtung: Mitte, Richtung und halbe Länge in Bildpunkten.
/// Den Stellen in `meiden` und den Schildern in `belegt` weicht er auf seiner
/// Fläche zur Seite aus.
fn pfeil(f: &Flaeche, meiden: &[Pos2], belegt: &[Rect], map: &impl Fn(Pt) -> Pos2) -> (Pos2, Vec2, f32) {
    let g = f.ebene.steigung();
    let m = schwerpunkt(&f.ring);
    let mitte = map(m);
    let richtung = (map(m - g * (1. / g.dist(Pt::default()).max(1e-12))) - mitte).normalized();
    let weite = f.ring.iter().map(|p| (map(*p) - mitte).dot(richtung).abs()).fold(0_f32, f32::max);
    let halb = (weite * 0.45).min(26.);
    let ring: Vec<Pt> = f.ring.iter().map(|p| map(*p)).map(|q| Pt::new(q.x as f64, q.y as f64)).collect();
    let frei = |m: &Pos2| {
        innen(&ring, Pt::new(m.x as f64, m.y as f64))
            && meiden.iter().all(|q| {
                let v = *q - *m;
                (v - richtung * v.dot(richtung).clamp(-halb, halb)).length() > 16.
            })
            && (-3..=3).map(|i| *m + richtung * (halb * i as f32 / 3.)).all(|q| !belegt.iter().any(|b| b.expand(2.).contains(q)))
    };
    // Zuerst nach oben, darunter steht der Name des Notwegs.
    let quer = vec2(-richtung.y, richtung.x) * if richtung.x > 0. { -1. } else { 1. };
    let ort = [0_f32, 20., 36., -20., -36.].map(|t| mitte + quer * t).into_iter().find(frei);
    (ort.unwrap_or(mitte), richtung, halb)
}
/// Notwege und Abläufe im Bild.
fn stellen(d: &Dach, g: &Flachdach, map: &impl Fn(Pt) -> Pos2) -> Vec<Pos2> {
    g.notwege.iter().map(|w| map(w.ort)).chain(d.ablaeufe.iter().map(|a| map(a.ort))).collect()
}
/// Halbe Breite eines Notwegs im Bild.
fn halbe_breite(w: &Notweg, map: &impl Fn(Pt) -> Pos2) -> f32 {
    let meter = (map(Pt::new(1., 0.)) - map(Pt::default())).length();
    ((w.breite / 2000.) as f32 * meter).max(5.)
}
/// Hier endet eine Hoch- oder Kehllinie oder der Dachrand hat eine Ecke. Die
/// übrigen Ecken der Flächenstücke stammen nur aus der Zerlegung.
fn wendepunkt(k: &Keil, q: Pt) -> bool {
    let nah = |p: Pt| p.dist(q) < 0.02;
    let mut rand = k.rand.iter().filter(|r| nah(r.1) || nah(r.2)).map(|r| (r.2 - r.1) * (1. / r.1.dist(r.2)));
    let ecke = rand.next().is_some_and(|u| rand.any(|v| (u.x * v.y - u.y * v.x).abs() > 0.02));
    ecke || k.linien.iter().any(|l| nah(l.a) || nah(l.b))
}

struct Schild {
    rect: Rect,
    text: Arc<Galley>,
    farbe: Color32,
}
/// Beschriftungen, die einander nicht überdecken. Wichtiges steht vorn, was
/// keinen freien Platz findet, entfällt.
fn schilder(p: &Painter, d: &Dach, g: &Flachdach, s: &Stand, mut belegt: Vec<Rect>, map: &impl Fn(Pt) -> Pos2) -> Vec<Schild> {
    let mut out = Vec::new();
    if (map(Pt::new(1., 0.)) - map(Pt::default())).length() < 16. {
        return out;
    }
    let k = &s.keil;
    let meiden = stellen(d, g, map);
    let pfeile: Vec<_> = hauptstuecke(k).into_iter().map(|f| pfeil(f, &meiden, &belegt, map)).filter(|x| x.2 >= 9.).collect();
    for (mitte, r, halb) in &pfeile {
        belegt.extend((-3..=3).map(|i| Rect::from_center_size(*mitte + *r * (*halb * i as f32 / 3.), Vec2::splat(4.))));
    }
    let sichtbar = p.clip_rect();
    let mut setze = |text: String, groesse: f32, farbe: Color32, at: Pos2, versatz: &[Vec2]| {
        let text = p.layout_no_wrap(text, sem(groesse), farbe);
        for v in versatz {
            // Der Versatz zählt ab dem Rand des Schilds.
            let halb = text.size() * 0.5;
            let mitte = at + *v + vec2(v.x.signum() * halb.x * f32::from(v.x != 0.), v.y.signum() * halb.y * f32::from(v.y != 0.));
            let rect = Align2::CENTER_CENTER.anchor_size(mitte, text.size()).expand2(vec2(3., 1.));
            // Derselbe Wert gleich daneben hilft nicht weiter.
            if out.iter().any(|x: &Schild| x.text.text() == text.text() && x.rect.center().distance(mitte) < 40.) {
                return;
            }
            // Ein angeschnittenes Schild wäre nicht lesbar.
            if sichtbar.contains_rect(rect) && !belegt.iter().any(|b| b.intersects(rect)) {
                belegt.push(rect);
                out.push(Schild { rect, text, farbe });
                return;
            }
        }
    };
    let rundum = [vec2(9., 0.), vec2(-9., 0.), vec2(0., 9.), vec2(0., -9.), vec2(9., 9.), vec2(-9., -9.), vec2(9., -9.), vec2(-9., 9.)];
    for (w, lage) in g.notwege.iter().zip(&s.stau.wege) {
        let at = map(w.ort);
        // Beim Überlauf zuerst nach innen, dann neben die Öffnung.
        let ein = vec2(-lage.aussen.x as f32, -lage.aussen.y as f32) * 11.;
        let quer = vec2(-ein.y, ein.x) / 11.;
        let neben = quer * (halbe_breite(w, map) + 5.);
        let vorn = [ein, ein + quer * 12., ein - quer * 12., neben, -neben];
        let platz: Vec<Vec2> = vorn.into_iter().filter(|_| ein != Vec2::ZERO).chain(rundum).collect();
        setze(format!("{} · +{} mm", w.name, zahl(w.ueber, 0)), 11., NOTWEG, at, &platz);
    }
    for (mitte, r, _) in pfeile {
        let q = vec2(-r.y, r.x) * 7.;
        setze(prozent(g.gefaelle), 11., INK, mitte, &[q, -q]);
    }
    for a in &d.ablaeufe {
        setze(format!("{} mm", mm(k.kleinste)), 10.5, KEHLE, map(a.ort), &[vec2(0., 8.), vec2(-9., 0.), vec2(9., 0.), vec2(-9., 9.), vec2(9., 9.)]);
    }
    let mut punkte: Vec<(Pt, f64, usize)> = Vec::new();
    for f in &k.flaechen {
        for &q in &f.ring {
            if !punkte.iter().any(|x| x.0.dist(q) < 0.02) && !d.ablaeufe.iter().any(|a| a.ort.dist(q) < 0.02) {
                punkte.push((q, f.ebene.at(q), f.teil));
            }
        }
    }
    punkte.retain(|x| wendepunkt(k, x.0));
    punkte.sort_by(|a, b| b.1.total_cmp(&a.1));
    for (q, t, teil) in punkte.into_iter().take(60) {
        let at = map(q);
        // Zum Ablauf hin, damit das Schild auf dem Dach steht.
        let r = (map(d.ablaeufe[teil].ort) - at).normalized();
        let platz = [vec2(r.x.signum() * 5., r.y.signum() * 4.), vec2(r.x.signum() * 6., 0.), vec2(0., r.y.signum() * 5.)];
        setze(format!("{} mm", mm(t)), 10.5, INK, at, &platz);
    }
    out
}

/// Gefälleplan. `wahl` hebt einen Notweg hervor, `nass` zeigt die Wasserfläche
/// bis zum Überlaufen, `belegt` sind schon vergebene Stellen.
#[allow(clippy::too_many_arguments)]
pub(super) fn aufsicht(p: &Painter, d: &Dach, g: &Flachdach, s: &Stand, wahl: Option<&str>, nass: bool, belegt: Vec<Rect>, map: &impl Fn(Pt) -> Pos2) {
    let k = &s.keil;
    if nass {
        for (ring, _) in s.stau.becken.iter().flat_map(|b| wasser(k, b)) {
            p.add(Shape::convex_polygon(ring.into_iter().map(map).collect(), WASSER.gamma_multiply(0.28), Stroke::NONE));
        }
    }
    for l in &k.linien {
        let strecke = [map(l.a), map(l.b)];
        p.add(match l.art {
            Linienart::Kehle => Shape::dashed_line(&strecke, Stroke::new(1.5_f32, KEHLE), 5., 3.),
            _ => Shape::dashed_line(&strecke, Stroke::new(1.8_f32, TEAL), 11., 3.),
        });
    }
    if d.attika.is_some() {
        for (a, b) in &k.stau {
            p.line_segment([map(*a), map(*b)], Stroke::new(4_f32, RED));
        }
    }
    let meiden = stellen(d, g, map);
    for f in hauptstuecke(k) {
        let (mitte, r, halb) = pfeil(f, &meiden, &belegt, map);
        if halb >= 5. {
            p.arrow(mitte - r * halb, r * (2. * halb), Stroke::new(1.3_f32, INK));
        }
    }
    let meter = (map(Pt::new(1., 0.)) - map(Pt::default())).length();
    for (w, lage) in g.notwege.iter().zip(&s.stau.wege) {
        let an = wahl == Some(w.id.as_str());
        let farbe = if lage.fehler.is_some() { RED } else { NOTWEG };
        let stift = Stroke::new(if an { 2.6_f32 } else { 1.6 }, farbe);
        let at = map(w.ort);
        let halb = halbe_breite(w, map);
        match (w.art, d.attika) {
            (Wegart::Ueberlauf, Some(attika)) => {
                let aussen = vec2(lage.aussen.x as f32, lage.aussen.y as f32);
                let quer = vec2(-aussen.y, aussen.x) * halb;
                let tief = aussen * (attika.breite as f32 * meter).max(6.);
                p.add(Shape::convex_polygon(vec![at - quer, at + quer, at + quer + tief, at - quer + tief], WHITE, stift));
                p.arrow(at, tief + aussen * 12., stift);
            }
            _ => {
                let r = Rect::from_center_size(at, Vec2::splat(2. * halb.min(9.)));
                p.rect_filled(r, 1, WHITE);
                p.rect_stroke(r, 1, stift, eframe::egui::StrokeKind::Middle);
                p.line_segment([r.left_top(), r.right_bottom()], stift);
                p.line_segment([r.right_top(), r.left_bottom()], stift);
            }
        }
    }
    for x in schilder(p, d, g, s, belegt, map) {
        p.rect_filled(x.rect, 2, WHITE.gamma_multiply(0.88));
        p.galley(x.rect.min + vec2(3., 1.), x.text, x.farbe);
    }
}
/// Platz, den das Dachwerkzeug für Name und Fläche eines Ablaufs braucht.
fn ablaufplatz(d: &Dach, map: &impl Fn(Pt) -> Pos2) -> Vec<Rect> {
    let platz = |a: &crate::baukoerper::dach::Ablauf| {
        let at = map(a.ort);
        let breite = 60. + a.name.chars().count() as f32 * 6.2;
        [Rect::from_center_size(at, Vec2::splat(12.)), Align2::LEFT_BOTTOM.anchor_size(at + vec2(5., -7.), vec2(breite, 16.))]
    };
    d.ablaeufe.iter().flat_map(platz).collect()
}
/// Gefälleplan eines Dachs im Grundriss. Umriss und Abläufe zeichnet das
/// Dachwerkzeug darüber.
pub(crate) fn zeichnen(p: &Painter, b: &Book, d: &Dach, map: impl Fn(Pt) -> Pos2) {
    if let Some((g, s)) = finden(b, &d.id).zip(gueltig(b, d)) {
        aufsicht(p, d, g, &s, None, false, ablaufplatz(d, &map), &map);
    }
}
/// Schilder des Gefälleplans, damit Raumschilder ausweichen.
pub(crate) fn belegte(p: &Painter, b: &Book, d: &Dach, map: impl Fn(Pt) -> Pos2) -> Vec<Rect> {
    let Some((g, s)) = finden(b, &d.id).zip(gueltig(b, d)) else { return Vec::new() };
    schilder(p, d, g, &s, ablaufplatz(d, &map), &map).into_iter().map(|x| x.rect).collect()
}

fn viereck(out: &mut Vec<Face>, p: [(Pt, f64); 4], color: [u8; 3]) {
    for i in [[0, 1, 2], [0, 2, 3]] {
        out.push(Face { points: i.map(|i| p[i]), color });
    }
}
/// Dachkörper mit ebener Unterseite, geneigter Oberseite und Notwegen. `z` ist
/// die Höhe des Bezugsgeschosses.
pub(crate) fn flaechennetz(b: &Book, d: &Dach, z: f64) -> Vec<Face> {
    // Die Flächen unterscheiden sich leicht, sonst wären 2 % nicht zu sehen.
    const OBEN: [[u8; 3]; 4] = [[152, 184, 193], [127, 162, 173], [143, 176, 186], [135, 169, 180]];
    const DAEMMUNG: [u8; 3] = [230, 199, 139];
    const HAUT: [u8; 3] = [54, 91, 111];
    const UNTEN: [u8; 3] = [106, 122, 135];
    let Some((g, s)) = finden(b, &d.id).zip(gueltig(b, d)) else { return Vec::new() };
    let k = &s.keil;
    let mut out = Vec::new();
    let (sohle, unten, deckung) = (z + k.sohle, z + k.unten(), k.deckung());
    for &(i, a, e) in &k.rand {
        let (ta, te) = (unten + k.flaechen[i].ebene.at(a), unten + k.flaechen[i].ebene.at(e));
        viereck(&mut out, [(a, sohle), (e, sohle), (e, unten), (a, unten)], UNTEN);
        viereck(&mut out, [(a, unten), (e, unten), (e, te), (a, ta)], DAEMMUNG);
        viereck(&mut out, [(a, ta), (e, te), (e, te + deckung), (a, ta + deckung)], HAUT);
    }
    // Notwege: Kasten durch die Attika oder Aufkantung über dem Belag.
    for (w, lage) in g.notwege.iter().zip(&s.stau.wege).filter(|x| x.1.fehler.is_none()) {
        let halb = w.breite / 2000.;
        let einlauf = z + k.abdichtung(lage.spiegel);
        let (ring, lo, hi) = match (w.art, d.attika) {
            (Wegart::Ueberlauf, Some(attika)) => {
                let quer = Pt::new(-lage.aussen.y, lage.aussen.x) * halb;
                let (innen, aussen) = (w.ort - lage.aussen * 0.03, w.ort + lage.aussen * (attika.breite + 0.08));
                (vec![innen - quer, innen + quer, aussen + quer, aussen - quer], einlauf, einlauf + w.hoehe / 1000.)
            }
            _ => {
                let ecke = |i: usize| {
                    let (sin, cos) = (i as f64 * std::f64::consts::FRAC_PI_4).sin_cos();
                    w.ort + Pt::new(cos, sin) * halb
                };
                // Der Einlaufkorb ragt über den Belag, sonst läge der Notablauf
                // unsichtbar im Kies.
                let dach = unten + lage.spiegel - w.ueber / 1000.;
                ((0..8).map(ecke).collect(), dach, einlauf.max(dach + deckung + 0.03))
            }
        };
        for i in 0..ring.len() {
            let (a, e) = (ring[i], ring[(i + 1) % ring.len()]);
            viereck(&mut out, [(a, lo), (e, lo), (e, hi), (a, hi)], [196, 104, 40]);
        }
        for i in 2..ring.len() {
            for h in [lo, hi] {
                out.push(Face { points: [(ring[0], h), (ring[i - 1], h), (ring[i], h)], color: [150, 74, 24] });
            }
        }
    }
    // BIM-24: Dacheinbauten unterbrechen den Aufbau.
    let offen = luecken::ringe(b, d);
    out.extend(luecken::laibungen(k, &offen, z, [UNTEN, DAEMMUNG, HAUT]));
    for f in &k.flaechen {
        for ecken in luecken::dreiecke(&f.ring, &offen) {
            out.push(Face { points: ecken.map(|p| (p, unten + f.ebene.at(p) + deckung)), color: OBEN[f.kante % 4] });
            out.push(Face { points: [ecken[2], ecken[1], ecken[0]].map(|p| (p, sohle)), color: UNTEN });
        }
    }
    out
}

/// Geschnittener Körper in Modellhöhen an `x0` und `x1`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Schnittlage {
    pub name: &'static str,
    pub x0: f64,
    pub x1: f64,
    pub unten: [f64; 2],
    pub oben: [f64; 2],
}
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Schnittbild {
    /// Ganzer Aufbau je Gefällefläche.
    pub koerper: Vec<Schnittlage>,
    /// Schichten, von unten nach oben.
    pub lagen: Vec<Schnittlage>,
    /// Notüberläufe, die die Schnittlinie trifft.
    pub oeffnungen: Vec<Schnittlage>,
}
impl Schnittbild {
    pub fn hoechster_punkt(&self) -> Option<f64> {
        self.koerper.iter().map(|k| k.oben[0].max(k.oben[1])).reduce(f64::max)
    }
}
/// Fügt aneinanderstoßende Strecken derselben Ebene zusammen.
fn zusammen(mut s: Vec<(usize, f64, f64)>) -> Vec<(usize, f64, f64)> {
    s.retain(|s| s.2 - s.1 > 1e-6);
    s.sort_by(|x, y| x.0.cmp(&y.0).then(x.1.total_cmp(&y.1)));
    let mut ganz: Vec<(usize, f64, f64)> = Vec::new();
    for x in s {
        match ganz.last_mut() {
            Some(l) if l.0 == x.0 && x.1 <= l.2 + 1e-6 => l.2 = l.2.max(x.2),
            _ => ganz.push(x),
        }
    }
    ganz
}
/// Alle Flachdächer mit Gefälledämmung entlang a → e.
pub(crate) fn schnitt(b: &Book, a: Pt, e: Pt) -> Schnittbild {
    let mut out = Schnittbild::default();
    let laenge = a.dist(e);
    if laenge < 1e-6 || b.flachdach.is_empty() {
        return out;
    }
    let u = (e - a) * (1. / laenge);
    for d in daecher(b) {
        let Some((g, s)) = finden(b, &d.id).zip(gueltig(b, d)) else { continue };
        let Some(ix) = wand::ebene_von(b, d) else { continue };
        let (k, z) = (&s.keil, wand::hoehe_von(b, ix));
        let offen = luecken::ringe(b, d); // BIM-24
        let mut alle: Vec<(usize, f64, f64)> = Vec::new();
        for (i, f) in k.flaechen.iter().enumerate() {
            let ganz = crate::platte::strecken(&f.ring, a, e);
            alle.extend(crate::teilgeschoss::platte::ohne(&offen, ganz, a, e).into_iter().map(|(x, y)| (i, x, y)));
        }
        // Ebene Schichten laufen unter allen Gefälleflächen durch.
        for (_, x0, x1) in zusammen(alle.iter().map(|&(_, x, y)| (0, x, y)).collect()) {
            let mut h = z + k.sohle;
            for &(name, dicke) in &k.unter {
                out.lagen.push(Schnittlage { name, x0, x1, unten: [h; 2], oben: [h + dicke; 2] });
                h += dicke;
            }
        }
        // Stücke derselben Ebene bekommen denselben Schlüssel.
        let gleich = |i: usize| {
            let e = k.flaechen[i].ebene;
            k.flaechen.iter().position(|f| {
                let d = f.ebene;
                (d.gx - e.gx).abs() < 1e-9 && (d.gy - e.gy).abs() < 1e-9 && (d.c - e.c).abs() < 1e-7
            })
        };
        let geneigt = zusammen(alle.iter().map(|&(i, x, y)| (gleich(i).unwrap_or(i), x, y)).collect());
        for (i, x0, x1) in geneigt {
            let unten = z + k.unten();
            let mut h = [x0, x1].map(|x| unten + k.flaechen[i].ebene.at(a + u * x));
            out.lagen.push(Schnittlage { name: k.daemmung, x0, x1, unten: [unten; 2], oben: h });
            for &(name, dicke) in &k.ueber {
                let oben = h.map(|h| h + dicke);
                out.lagen.push(Schnittlage { name, x0, x1, unten: h, oben });
                h = oben;
            }
            out.koerper.push(Schnittlage { name: "", x0, x1, unten: [z + k.sohle; 2], oben: h });
        }
        let Some(attika) = d.attika else { continue };
        for (w, lage) in g.notwege.iter().zip(&s.stau.wege) {
            if w.art != Wegart::Ueberlauf || lage.fehler.is_some() {
                continue;
            }
            let quer = Pt::new(-lage.aussen.y, lage.aussen.x) * (w.breite / 2000.);
            let aussen = w.ort + lage.aussen * attika.breite;
            let ring = [w.ort - quer, w.ort + quer, aussen + quer, aussen - quer];
            let h = z + k.abdichtung(lage.spiegel);
            for (x0, x1) in crate::platte::strecken(&ring, a, e) {
                if x1 - x0 > 1e-3 {
                    let oben = [h + w.hoehe / 1000.; 2];
                    out.oeffnungen.push(Schnittlage { name: "Notüberlauf", x0, x1, unten: [h; 2], oben });
                }
            }
        }
    }
    out
}

/// Zeile der Mengenliste.
pub(crate) struct Mengenzeile {
    pub ebene: usize,
    pub name: String,
    pub geometrie: String,
    /// Schichtdicke in Metern, bei der Dämmung im Mittel.
    pub dicke: f64,
    pub flaeche: f64,
    /// KOS-02 · Dauerhafte Kennung des Dachs und Bezeichnung der Schicht.
    pub dach: String,
    pub schicht: String,
}
/// Je Schicht eine Zeile. Sie ersetzen den gleichmäßig dicken Dachkörper.
pub(crate) fn mengenzeilen(b: &Book, m: &Meta) -> Vec<Mengenzeile> {
    let mut out = Vec::new();
    for d in daecher(b) {
        let Some((g, s)) = finden(b, &d.id).zip(gueltig(b, d)) else { continue };
        let Some(ebene) = wand::ebene_von(b, d) else { continue };
        let k = &s.keil;
        let n = luecken::netto(k, &luecken::ringe(b, d)); // BIM-24
        let mut zeile = |name: String, geometrie: String, dicke: f64, flaeche: f64| {
            let dach = d.id.clone();
            out.push(Mengenzeile { ebene, name: format!("{} · {name}", d.name), geometrie, dicke, flaeche, dach, schicht: name })
        };
        let eben = m.t("Eben", "Piano", "Level", "Plan");
        for &(name, dicke) in &k.unter {
            zeile(name.into(), eben.into(), dicke, n.grund);
        }
        let bereich = format!("{}  ·  {}–{} mm", prozent(g.gefaelle), mm(k.kleinste), mm(k.groesste));
        let mittel = m.t("im Mittel", "in media", "on average", "en moyenne");
        zeile(format!("{} {mittel}", k.daemmung), bereich, n.mittlere(), n.grund);
        for &(name, dicke) in &k.ueber {
            zeile(name.into(), prozent(g.gefaelle), dicke, n.geneigt);
        }
    }
    out
}

/// Gefälledämmung, Anstau und Notwege als eigene Tabelle.
pub(crate) fn tabelle(b: &Book, m: &Meta) -> Option<crate::mengen::Table> {
    if b.flachdach.is_empty() {
        return None;
    }
    let t = |a: &'static str, b: &'static str, c: &'static str, d: &'static str| m.t(a, b, c, d).to_owned();
    let wert = |v: f64, n: usize| if m.lang == 2 { zahl(v, n).replace(',', ".") } else { zahl(v, n) };
    let offen = || t("offen", "da definire", "open", "à définir");
    let strich = || "–".to_string();
    let mut rows = Vec::new();
    for g in &b.flachdach.daecher {
        let Ok(d) = dach(b, &g.dach) else { continue };
        let ebene = wand::ebene_von(b, d).map_or_else(strich, |i| b.level_label(i, m.lang, false));
        let e = match auswerten(b, g) {
            Ok(e) => e,
            Err(f) => {
                let was = t("Gefälledämmung", "Isolamento in pendenza", "Tapered insulation", "Isolation en pente");
                rows.push(vec![ebene, d.name.clone(), was, strich(), strich(), strich(), strich(), strich(), f]);
                continue;
            }
        };
        let k = &e.stand.keil;
        let hinweise = match e.meldungen.len() {
            0 => String::new(),
            n => format!("{}: {n}", m.t("Befunde", "Rilievi", "Findings", "Constats")),
        };
        rows.push(vec![
            ebene.clone(),
            d.name.clone(),
            k.daemmung.into(),
            format!("{} · {}–{} mm · Ø {} mm", prozent(g.gefaelle), mm(k.kleinste), mm(k.groesste), wert(e.netto.mittlere() * 1000., 1)),
            wert(e.netto.grund, 2),
            wert(e.netto.volumen, 3),
            strich(),
            strich(),
            hinweise,
        ]);
        for x in &e.stand.stau.becken {
            rows.push(vec![
                ebene.clone(),
                d.name.clone(),
                format!("{} · {}", m.t("Anstau", "Ristagno", "Ponding", "Retenue"), e.becken_name(x)),
                strich(),
                wert(x.wasserflaeche, 2),
                wert(x.volumen, 3),
                wert(x.anstau * 1000., 0),
                x.bedarf.map_or_else(offen, |q| wert(q, 2)),
                strich(),
            ]);
        }
        for w in &g.notwege {
            let mass = match w.art {
                Wegart::Ueberlauf => format!("{} × {} mm", wert(w.breite, 0), wert(w.hoehe, 0)),
                Wegart::Ablauf => format!("Ø {} mm", wert(w.breite, 0)),
            };
            let ueber = m.t("über Abdichtung", "sopra impermeabilizzazione", "above waterproofing", "au-dessus de l’étanchéité");
            rows.push(vec![
                ebene.clone(),
                d.name.clone(),
                w.name.clone(),
                format!("{mass} · {} mm {ueber}", wert(w.ueber, 0)),
                strich(),
                strich(),
                strich(),
                w.angaben.wert("leistung").map_or_else(offen, |q| wert(q, 2)),
                strich(),
            ]);
        }
    }
    Some(crate::mengen::Table {
        title: t("Flachdachgefälle", "Pendenze tetto piano", "Flat roof falls", "Pentes de toiture plate"),
        columns: vec![
            t("Ebene", "Piano", "Level", "Niveau"),
            t("Dach", "Tetto", "Roof", "Toiture"),
            t("Bauteil", "Elemento", "Element", "Élément"),
            t("Abmessung", "Dimensioni", "Dimensions", "Dimensions"),
            t("Fläche m²", "Superficie m²", "Area m²", "Surface m²"),
            t("Volumen m³", "Volume m³", "Volume m³", "Volume m³"),
            t("Wassertiefe mm", "Altezza acqua mm", "Water depth mm", "Hauteur d’eau mm"),
            t("Abfluss l/s", "Portata l/s", "Flow l/s", "Débit l/s"),
            t("Hinweis", "Nota", "Note", "Remarque"),
        ],
        rows,
        info: t(
            "Anstau bei verschlossenen Abläufen bis zum Überlaufen, Kies nicht abgezogen. Abfluss beim Anstau: Regenwasser, beim Notweg: belegte Leistung. Kein Nachweis.",
            "Ristagno con scarichi ostruiti fino al troppo pieno, ghiaia non detratta. Portata del ristagno: acqua piovana, dello scarico: valore documentato. Nessuna verifica.",
            "Ponding with blocked outlets up to overflow, gravel not deducted. Flow for ponding: rainwater, for overflows: documented capacity. No verification.",
            "Retenue avec évacuations obstruées jusqu’au débordement, gravier non déduit. Débit de la retenue : eau de pluie, du trop-plein : valeur documentée. Aucune vérification.",
        ),
    })
}
