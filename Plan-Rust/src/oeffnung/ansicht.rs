//! Darstellung ausgestatteter Öffnungen: Grundrisssymbol mit Anschlag und
//! Teilung, Ansicht von innen, Körper für 3D, Schnittflächen und die
//! Bestellliste. Alle lesen dieselben berechneten Maße ([`super::masse`]).
use super::{
    anschlag, kennung, masse, vorlage, Ausstattung, Fluegelart, Kastenlage, Lage, Masse, Richtung, Seite,
    Verschattungsart,
};
use crate::app::{INK, SUB, TEAL, WHITE};
use crate::detail::Book;
use crate::kern::{Doc, Item, Kind, Pt};
use eframe::egui::{pos2, vec2, Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2};

/// Eine ausgestattete Öffnung mit Geschoss und Höhe des Geschossbodens.
pub(crate) struct Eintrag<'a> {
    pub ebene: usize,
    pub z: f64,
    pub item: &'a Item,
    pub wand: &'a Item,
    pub a: &'a Ausstattung,
}

/// Alle ausgestatteten Öffnungen des Projekts, nach Geschoss.
pub(crate) fn alle<'a>(doc: &'a Doc, book: &'a Book) -> Vec<Eintrag<'a>> {
    let mut out = Vec::new();
    if book.oeffnungen.is_empty() {
        return out;
    }
    let ebenen = book.house.as_ref().map_or(1, |h| h.levels.len().max(1));
    for ebene in 0..ebenen {
        let (plan, z) = match &book.house {
            Some(h) if !h.levels.is_empty() => (h.doc(doc, ebene), h.z(ebene)),
            _ => (doc, 0.),
        };
        for item in plan.items.iter().filter(|i| i.kind.is_opening()) {
            let Some(a) = book.oeffnungen.zu(item.id) else { continue };
            let Some(wand) = plan.items.iter().find(|w| w.id == item.host && w.kind == Kind::Wall) else {
                continue;
            };
            out.push(Eintrag { ebene, z, item, wand, a });
        }
    }
    out
}

/// Lage der Rahmenmitte quer zur Wand, positiv nach außen. Bei Wänden mit
/// Schichtaufbau sitzt das Fenster in der Ebene des Wandmodells, sonst auf
/// der Achse.
pub(crate) fn rahmenlage(book: &Book, item: &Item, wand: &Item, a: &Ausstattung) -> f64 {
    crate::schichten::rahmen_an(wand, book, item).map_or(0., |r| r.mitte * a.aussen.vorzeichen())
}

/// Dreht `start` in Richtung `ziel` (beide gleich lang, rechtwinklig).
fn bogen(mitte: Pos2, start: Vec2, ziel: Vec2, anteil: f32) -> Vec<Pos2> {
    let n = 14;
    (0..=n)
        .map(|k| {
            let w = std::f32::consts::FRAC_PI_2 * anteil * k as f32 / n as f32;
            mitte + start * w.cos() + ziel * w.sin()
        })
        .collect()
}

fn pfeil(p: &Painter, von: Pos2, nach: Pos2, s: Stroke) {
    p.line_segment([von, nach], s);
    let d = (nach - von).normalized();
    let q = vec2(-d.y, d.x);
    for k in [-1., 1.] {
        p.line_segment([nach, nach - d * 6. + q * (3. * k)], s);
    }
}

/// Grundrisssymbol über dem Symbol der Zeichnung: Flügel mit Anschlag,
/// Pfosten, Schiebeflügel mit Pfeil und die Verschattung. Bauteile über der
/// Schnittebene (Kasten) sind punktiert.
#[allow(clippy::too_many_arguments)]
pub(crate) fn grundriss(
    p: &Painter,
    map: &impl Fn(Pt) -> Pos2,
    scale: f32,
    book: &Book,
    item: &Item,
    wand: &Item,
    a: &Ausstattung,
    gewaehlt: bool,
) {
    let m = super::wandform::masse_an(book, item, wand, a);
    // Grundriss ohne Anlauf: Der Versatz hängt von der Schnitthöhe ab.
    let lage = super::wandform::lage(book, item, wand, a.aussen);
    let farbe = if gewaehlt { TEAL } else { INK.gamma_multiply(0.82) };
    let duenn = Stroke::new(0.9f32, farbe);
    let tf = rahmenlage(book, item, wand, a);
    let tuer = item.kind == Kind::Door;
    // Öffnungsseite: bei Türen aus der Zeichnung, bei Fenstern aus der Ausstattung.
    let (_, richtung) = anschlag(item, wand, a);
    let auf = if richtung == Richtung::Aussen { 1. } else { -1. };
    let links = -m.stock[0] / 2.;
    let px = 1. / scale.max(1e-6) as f64;
    let eigen = book.oeffnungen.eigenes_symbol(item);
    if eigen {
        // Wandöffnung freistellen und Laibungen zeichnen.
        let h = lage.dicke / 2.;
        let b = m.rohbau[0] / 2.;
        let ecke = |x: f64, t: f64| map(lage.punkt(x, t));
        p.add(Shape::convex_polygon(
            vec![ecke(-b, -h), ecke(b, -h), ecke(b, h), ecke(-b, h)],
            WHITE,
            Stroke::NONE,
        ));
        for x in [-b, b] {
            p.line_segment([ecke(x, -h), ecke(x, h)], Stroke::new(1.5f32, farbe));
        }
    } else if !tuer {
        // Glasband der Zeichnung ohne die pauschale Mittelteilung, dann die
        // Pfosten an ihrer wirklichen Stelle.
        let halb = crate::schichten::rahmen_an(wand, book, item)
            .map_or(lage.dicke * 0.5 * 0.44, |r| r.halb)
            .max(1.55 * px);
        let rand = (0.9 * px).min(halb * 0.5);
        let b = m.rohbau[0] / 2. - 2.5 * px;
        if b > 0. && halb > rand {
            let ecke = |x: f64, t: f64| map(lage.punkt(x, tf + t));
            let h = halb - rand;
            p.add(Shape::convex_polygon(
                vec![ecke(-b, -h), ecke(b, -h), ecke(b, h), ecke(-b, h)],
                Color32::from_rgb(222, 239, 247),
                Stroke::NONE,
            ));
            p.line_segment([ecke(-b, 0.), ecke(b, 0.)], Stroke::new(0.85f32, farbe));
            for i in 0..m.fluegel.len().saturating_sub(1) {
                let (x0, w0) = m.fluegel[i];
                let x1 = m.fluegel[i + 1].0;
                let mitte = links + (x0 + w0 + x1) / 2.;
                let d = ((x1 - x0 - w0) / 2.).max(0.9 * px);
                p.add(Shape::convex_polygon(
                    vec![ecke(mitte - d, -halb), ecke(mitte + d, -halb), ecke(mitte + d, halb), ecke(mitte - d, halb)],
                    farbe,
                    Stroke::NONE,
                ));
            }
        }
    }
    let einfache_tuer = tuer && !eigen;
    for (f, (x, w)) in a.fluegel.iter().zip(&m.fluegel) {
        let (xl, xr) = (links + x, links + x + w);
        if f.art.nur_tuer() {
            continue; // BIM-39, eigene Symbole unten
        }
        if f.art.dreht() && !einfache_tuer {
            // Türen und bodentiefe Fenster zeigen den vollen Bogen, Fenster
            // mit Brüstung einen angedeuteten Öffnungswinkel.
            let anteil = if tuer || item.sill < 0.1 { 1. } else { 0.34 };
            let (band, frei) = if f.band == Seite::Links { (xl, xr) } else { (xr, xl) };
            let dreh = map(lage.punkt(band, tf));
            let zu = map(lage.punkt(frei, tf)) - dreh;
            let offen = map(lage.punkt(band, tf + auf * *w)) - dreh;
            let kurve = bogen(dreh, zu, offen, anteil);
            let ende = *kurve.last().unwrap();
            p.add(Shape::line(kurve, Stroke::new(0.8f32, farbe.gamma_multiply(0.7))));
            p.line_segment([dreh, ende], Stroke::new(if tuer { 1.6f32 } else { 1.1 }, farbe));
            p.circle_filled(dreh, 1.8, farbe);
        } else if f.art.schiebt() {
            // Schiebeflügel laufen innen vor dem Rahmen, Schiebetüren vor der
            // Wand auf der Öffnungsseite.
            let t = if tuer { auf * (lage.dicke / 2. + 0.035) } else { tf - 0.05 };
            let s = if f.band == Seite::Links { -1. } else { 1. };
            p.line_segment([map(lage.punkt(xl, t)), map(lage.punkt(xr, t))], Stroke::new(2.2f32, farbe));
            if tuer {
                let offen = [map(lage.punkt(xl + s * *w, t)), map(lage.punkt(xr + s * *w, t))];
                p.extend(Shape::dashed_line(&offen, duenn, 5., 3.));
            }
            let mitte = (xl + xr) / 2.;
            let tp = t + if tuer { auf * 0.09 } else { -0.07 };
            pfeil(p, map(lage.punkt(mitte - s * w * 0.3, tp)), map(lage.punkt(mitte + s * w * 0.3, tp)), duenn);
        }
    }
    // BIM-39: Pendel-, Falt- und Taschentüren sowie Tore.
    for (k, _) in a.fluegel.iter().enumerate().filter(|(_, f)| f.art.nur_tuer()) {
        crate::tuer::ansicht::grundriss(p, map, &lage, item, a, &m, k, tf, auf, farbe);
    }
    let Some(v) = a.verschattung else { return };
    let h = lage.dicke / 2.;
    if let (Some(k), Some(kasten)) = (m.kasten, v.kasten) {
        let b = k[0] / 2.;
        let t0 = (h - kasten.tiefe).max(-h);
        let mut ring = vec![map(lage.punkt(-b, t0)), map(lage.punkt(b, t0)), map(lage.punkt(b, h)), map(lage.punkt(-b, h))];
        ring.push(ring[0]);
        // Bauteil über der Schnittebene: Punktlinie.
        p.extend(Shape::dotted_line(&ring, farbe, 4., 0.8));
    } else if let Some((anzahl, mass)) = m.laden {
        // Läden liegen geöffnet an der Fassade.
        let b = m.rohbau[0] / 2.;
        let t = h + 0.025;
        let seiten: &[f64] = if anzahl == 2 { &[-1., 1.] } else { &[-1.] };
        for s in seiten {
            // Bei schräger Laibung schlagen die Läden an der äußeren Kante an.
            let b = b + m.laibung[(*s > 0.) as usize];
            let (dreh, ende) = (map(lage.punkt(s * b, t)), map(lage.punkt(s * (b + mass[0]), t)));
            p.line_segment([dreh, ende], Stroke::new(1.8f32, farbe));
            let zu = map(lage.punkt(s * (b - mass[0]), t)) - dreh;
            let quer = map(lage.punkt(s * b, t + mass[0])) - dreh;
            let mut kurve = bogen(dreh, zu, quer, 1.);
            kurve.extend(bogen(dreh, quer, ende - dreh, 1.));
            p.extend(Shape::dashed_line(&kurve, Stroke::new(0.7f32, farbe.gamma_multiply(0.6)), 3., 3.));
        }
    }
}

/// Ansicht von innen mit Rohbauöffnung, Stock, Flügeln, Öffnungsarten und
/// Verschattung. Das Öffnungsdreieck zeigt mit der Spitze zum Griff, die
/// Linien enden an der Bandseite. Gestrichelt öffnet nach außen.
pub(crate) fn ansicht(p: &Painter, r: Rect, item: &Item, wand: &Item, a: &Ausstattung) {
    let m = masse(item, a);
    let (_, richtung) = anschlag(item, wand, a);
    let laden = m.laden.map_or(0., |(_, l)| l[0]);
    let ueber = (m.kasten_z[1] - m.sturz).max(0.);
    let breit = m.rohbau[0] + 2. * laden;
    let hoch = m.rohbau[1] + ueber;
    if breit <= 0. || hoch <= 0. {
        return;
    }
    let feld = r.shrink2(vec2(10., 18.));
    let k = (feld.width() as f64 / breit).min(feld.height() as f64 / hoch) as f32;
    let ox = feld.center().x;
    let oy = feld.center().y + hoch as f32 * k / 2.;
    let z0 = item.sill;
    let pt = |x: f64, z: f64| pos2(ox + x as f32 * k, oy - (z - z0) as f32 * k);
    let rb = Rect::from_two_pos(pt(-m.rohbau[0] / 2., z0), pt(m.rohbau[0] / 2., m.sturz));
    let ring = [rb.left_bottom(), rb.left_top(), rb.right_top(), rb.right_bottom(), rb.left_bottom()];
    p.extend(Shape::dashed_line(&ring, Stroke::new(1f32, SUB), 5., 3.));
    let tuer = item.kind == Kind::Door;
    let stock = Rect::from_two_pos(pt(-m.stock[0] / 2., m.stock_z[0]), pt(m.stock[0] / 2., m.stock_z[1]));
    p.rect_filled(stock, 0, Color32::from_rgb(244, 244, 240));
    p.rect_stroke(stock, 0, Stroke::new(1.4f32, INK), StrokeKind::Inside);
    let licht_unten = if tuer { m.stock_z[0] } else { m.stock_z[0] + a.rahmen.ansicht };
    let licht_oben = licht_unten + m.licht[1];
    let links = -m.stock[0] / 2.;
    let strich = Stroke::new(0.9f32, INK.gamma_multiply(0.75));
    for (f, (x, w)) in a.fluegel.iter().zip(&m.fluegel) {
        let feld = Rect::from_two_pos(pt(links + x, licht_unten), pt(links + x + w, licht_oben));
        let fuellung = if tuer && f.art != Fluegelart::Fest && !crate::tuer::glasblatt(a) {
            Color32::from_rgb(232, 222, 206)
        } else {
            Color32::from_rgb(222, 239, 247)
        };
        p.rect_filled(feld, 0, fuellung);
        p.rect_stroke(feld, 0, Stroke::new(1f32, INK), StrokeKind::Inside);
        let linie = |a: Pos2, b: Pos2| {
            if richtung == Richtung::Aussen {
                p.extend(Shape::dashed_line(&[a, b], strich, 4., 3.));
            } else {
                p.line_segment([a, b], strich);
            }
        };
        if f.art.dreht() {
            let (band, griff) = if f.band == Seite::Links {
                (feld.left(), feld.right())
            } else {
                (feld.right(), feld.left())
            };
            let spitze = pos2(griff, feld.center().y);
            linie(pos2(band, feld.top()), spitze);
            linie(pos2(band, feld.bottom()), spitze);
        }
        if matches!(f.art, Fluegelart::Kipp | Fluegelart::DrehKipp) {
            let spitze = pos2(feld.center().x, feld.top());
            linie(feld.left_bottom(), spitze);
            linie(feld.right_bottom(), spitze);
        }
        if f.art.schiebt() {
            let s = if f.band == Seite::Links { -1. } else { 1. };
            let c = feld.center();
            let l = feld.width() * 0.28;
            pfeil(p, c - vec2(s * l, 0.), c + vec2(s * l, 0.), strich);
        }
        crate::tuer::ansicht::ansicht(p, feld, f.art, f.band, [licht_unten, licht_oben], strich); // BIM-39
        p.text(
            feld.center_bottom() + vec2(0., -3.),
            Align2::CENTER_BOTTOM,
            f.art.kurz(),
            FontId::proportional(10.),
            SUB,
        );
    }
    if let Some(k) = m.kasten {
        let kasten = Rect::from_two_pos(pt(-k[0] / 2., m.kasten_z[0]), pt(k[0] / 2., m.kasten_z[1]));
        p.rect_filled(kasten, 0, Color32::from_rgb(210, 214, 216));
        p.rect_stroke(kasten, 0, Stroke::new(1f32, INK), StrokeKind::Inside);
        if let Some(b) = m.behang {
            // Behang ein Stück herabgelassen.
            let oben = m.kasten_z[0].min(m.stock_z[1]);
            for i in 1..=4 {
                let z = oben - 0.07 * i as f64;
                p.line_segment([pt(-b[0] / 2., z), pt(b[0] / 2., z)], Stroke::new(0.8f32, SUB));
            }
        }
    }
    if let Some((anzahl, l)) = m.laden {
        let seiten: &[f64] = if anzahl == 2 { &[-1., 1.] } else { &[-1.] };
        for s in seiten {
            let x0 = s * m.rohbau[0] / 2.;
            let feld = Rect::from_two_pos(pt(x0, z0), pt(x0 + s * l[0], m.sturz));
            p.rect_filled(feld, 0, Color32::from_rgb(196, 208, 198));
            p.rect_stroke(feld, 0, Stroke::new(1f32, INK), StrokeKind::Inside);
            for i in 1..6 {
                let y = feld.top() + feld.height() * i as f32 / 6.;
                p.line_segment([pos2(feld.left() + 2., y), pos2(feld.right() - 2., y)], Stroke::new(0.6f32, SUB));
            }
        }
    }
    p.text(
        r.left_top() + vec2(4., 2.),
        Align2::LEFT_TOP,
        format!("{} · Ansicht von innen", kennung(item)),
        FontId::proportional(10.5),
        SUB,
    );
    p.text(
        r.left_bottom() + vec2(4., -2.),
        Align2::LEFT_BOTTOM,
        format!(
            "Rohbau {} × {}   Stock {} × {}",
            super::mm(m.rohbau[0]),
            super::mm(m.rohbau[1]),
            super::mm(m.stock[0]),
            super::mm(m.stock[1])
        ),
        FontId::proportional(10.5),
        SUB,
    );
}

type Dreieck = [(Pt, f64); 3];

/// Quader zwischen den Ansichtskoordinaten `x`, den Abständen `t` von der
/// Wandachse und den Höhen `z`.
fn quader(lage: &Lage, x: [f64; 2], t: [f64; 2], z: [f64; 2], f: &mut impl FnMut(Dreieck)) {
    if (x[1] - x[0]).abs() < 1e-6 || (t[1] - t[0]).abs() < 1e-6 || (z[1] - z[0]).abs() < 1e-6 {
        return;
    }
    // Bei einer Wand mit Anlauf neigt sich der Körper mit der Wand.
    let e = |i: usize, j: usize, k: usize| (lage.punkt(x[i], t[j]) + lage.schub * (z[k] - lage.fuss), z[k]);
    let seiten = [
        [e(0, 0, 0), e(1, 0, 0), e(1, 1, 0), e(0, 1, 0)],
        [e(0, 0, 1), e(0, 1, 1), e(1, 1, 1), e(1, 0, 1)],
        [e(0, 0, 0), e(0, 0, 1), e(1, 0, 1), e(1, 0, 0)],
        [e(0, 1, 0), e(1, 1, 0), e(1, 1, 1), e(0, 1, 1)],
        [e(0, 0, 0), e(0, 1, 0), e(0, 1, 1), e(0, 0, 1)],
        [e(1, 0, 0), e(1, 0, 1), e(1, 1, 1), e(1, 1, 0)],
    ];
    for s in seiten {
        f([s[0], s[1], s[2]]);
        f([s[0], s[2], s[3]]);
    }
}

const RAHMEN: [u8; 3] = [236, 236, 232];
const KASTEN: [u8; 3] = [205, 209, 212];
const SCHIENE: [u8; 3] = [150, 155, 160];
const LADEN: [u8; 3] = [120, 142, 124];
const TUERBLATT: [u8; 3] = [196, 170, 132];
const FUGE: [u8; 3] = [72, 76, 80];
const STULP: [u8; 3] = [112, 90, 64];

/// Körper einer ausgestatteten Öffnung: Flügelrahmen, Pfosten, Kasten,
/// Führungsschienen, Läden, Schiebetürblatt, Einbaufuge und Stulp. Der
/// Blendrahmen selbst kommt weiterhin aus dem Wandmodell. In einer Bogenwand
/// stehen die Körper auf dem Bogen, bei Anlauf neigen sie sich mit der Wand.
pub(crate) fn koerper(book: &Book, e: &Eintrag, dz: f64, f: &mut impl FnMut(Dreieck, [u8; 3])) {
    let (item, a) = (e.item, e.a);
    let m = super::wandform::masse_an(book, item, e.wand, a);
    let mut lage = super::wandform::lage(book, item, e.wand, a.aussen);
    lage.fuss = e.z + dz;
    let tf = rahmenlage(book, item, e.wand, a);
    let z = |v: f64| e.z + dz + v;
    let tuer = item.kind == Kind::Door;
    let (_, richtung) = anschlag(item, e.wand, a);
    let auf = if richtung == Richtung::Aussen { 1. } else { -1. };
    let links = -m.stock[0] / 2.;
    let unten = if tuer { m.stock_z[0] } else { m.stock_z[0] + a.rahmen.ansicht };
    let oben = unten + m.licht[1];
    let holm = 0.05;
    for (i, (fl, (x, w))) in a.fluegel.iter().zip(&m.fluegel).enumerate() {
        let (xl, xr) = (links + x, links + x + w);
        if tuer {
            if fl.art == Fluegelart::Schiebe {
                let t0 = auf * (lage.dicke / 2. + 0.015);
                let t1 = t0 + auf * 0.04;
                quader(&lage, [xl - 0.03, xr + 0.03], [t0.min(t1), t0.max(t1)], [z(unten), z(oben + 0.03)], &mut |d| {
                    f(d, TUERBLATT)
                });
            }
        } else if fl.art != Fluegelart::Fest {
            // Flügelrahmen als vier Holme. Schiebeflügel laufen innen davor.
            let t = if fl.art.schiebt() { tf - 0.05 } else { tf - 0.01 };
            let tt = [t - 0.03, t + 0.03];
            let mut holme = |x: [f64; 2], h: [f64; 2]| quader(&lage, x, tt, [z(h[0]), z(h[1])], &mut |d| f(d, RAHMEN));
            holme([xl, xl + holm], [unten, oben]);
            holme([xr - holm, xr], [unten, oben]);
            holme([xl + holm, xr - holm], [unten, unten + holm]);
            holme([xl + holm, xr - holm], [oben - holm, oben]);
        }
        if let Some((x1, _)) = m.fluegel.get(i + 1) {
            let (p0, p1) = (xr, links + x1);
            if p1 - p0 > 1e-6 {
                let tt = [tf - a.rahmen.tiefe / 2., tf + a.rahmen.tiefe / 2.];
                quader(&lage, [p0, p1], tt, [z(unten), z(oben)], &mut |d| f(d, RAHMEN));
            }
        }
    }
    // Einbaufuge zwischen Rohbau und Stock als dunkles Band rund um den
    // Rahmen. Es steht wenige Millimeter vor dem Rahmen des Wandmodells.
    let halb = crate::schichten::rahmen_an(e.wand, book, item)
        .map_or((lage.dicke / 2.).min(0.055), |r| r.halb)
        .max(a.rahmen.tiefe / 2.)
        + 0.004;
    let tt = [tf - halb, tf + halb];
    let (rb, sb) = (m.rohbau[0] / 2., m.stock[0] / 2.);
    let mut fuge = |x: [f64; 2], h: [f64; 2]| quader(&lage, x, tt, [z(h[0]), z(h[1])], &mut |d| f(d, FUGE));
    fuge([-rb, -sb], [item.sill, m.sturz]);
    fuge([sb, rb], [item.sill, m.sturz]);
    fuge([-sb, sb], [m.stock_z[1] + a.aufsatz(), m.sturz]);
    fuge([-sb, sb], [item.sill, m.stock_z[0]]);
    // Zwei Drehflügel einer Tür: Das Wandmodell zeichnet ein Blatt über die
    // ganze Breite, der Stulp teilt es an der Flügelgrenze.
    if tuer {
        for (i, fl) in a.fluegel.iter().enumerate().skip(1) {
            if fl.art.dreht() && a.fluegel[i - 1].art.dreht() {
                let x = links + m.fluegel[i].0;
                quader(&lage, [x - 0.007, x + 0.007], [tf - 0.031, tf + 0.031], [z(unten), z(oben)], &mut |d| {
                    f(d, STULP)
                });
            }
        }
    }
    // BIM-39: Schienen, Welle oder Rollkasten eines Tors und die Fugen im Blatt.
    for t in crate::tuer::ansicht::teile(item, a, lage.dicke) {
        let (t0, t1) = (auf * t.t[0], auf * t.t[1]);
        quader(&lage, t.x, [t0.min(t1), t0.max(t1)], [z(t.z[0]), z(t.z[1])], &mut |d| f(d, t.rgb));
    }
    let breit = m.licht[0] / 2.;
    for t in crate::tuer::ansicht::blattfugen(a, [-breit, breit], tf, [unten, oben]) {
        quader(&lage, t.x, t.t, [z(t.z[0]), z(t.z[1])], &mut |d| f(d, t.rgb));
    }
    let Some(v) = a.verschattung else { return };
    let h = lage.dicke / 2.;
    if let (Some(k), Some(kasten)) = (m.kasten, v.kasten) {
        // Der Sturzkasten liegt in der Wand und zeigt sich an der Fassade.
        let vor = if kasten.lage == Kastenlage::Sturz { 0.006 } else { 0. };
        let t = [(h - kasten.tiefe).max(-h + 0.02), h + vor];
        quader(&lage, [-k[0] / 2., k[0] / 2.], t, [z(m.kasten_z[0]), z(m.kasten_z[1])], &mut |d| f(d, KASTEN));
        let ts = [h - 0.07, h - 0.04];
        let zs = [z(m.stock_z[0]), z(m.kasten_z[0].min(m.stock_z[1]))];
        let s = m.stock[0] / 2.;
        for x in [[-s, -s + v.fuehrung], [s - v.fuehrung, s]] {
            quader(&lage, x, ts, zs, &mut |d| f(d, SCHIENE));
        }
        if v.art == Verschattungsart::Raffstore {
            // Lamellen ein Stück herabgelassen.
            if let Some(b) = m.behang {
                for i in 0..4 {
                    let zl = zs[1] - 0.04 - 0.08 * i as f64;
                    quader(&lage, [-b[0] / 2., b[0] / 2.], [h - 0.09, h - 0.02], [zl - 0.004, zl], &mut |d| {
                        f(d, SCHIENE)
                    });
                }
            }
        }
    } else if let Some((anzahl, l)) = m.laden {
        let b = m.rohbau[0] / 2.;
        let seiten: &[f64] = if anzahl == 2 { &[-1., 1.] } else { &[-1.] };
        for s in seiten {
            let b = b + m.laibung[(*s > 0.) as usize];
            let x = if *s < 0. { [-b - l[0], -b] } else { [b, b + l[0]] };
            quader(&lage, x, [h + 0.006, h + 0.036], [z(item.sill), z(m.sturz)], &mut |d| f(d, LADEN));
        }
    }
}

/// Dreiecke aller ausgestatteten Öffnungen mit absoluter Höhe. Bei der
/// Explosionsansicht rückt jede Ebene um `gap` nach oben. `single` zeigt nur
/// eine Ebene.
pub(crate) fn flaechen(doc: &Doc, book: &Book, gap: f64, single: Option<usize>, mut f: impl FnMut(Dreieck, [u8; 3])) {
    for e in alle(doc, book).iter().filter(|e| single.is_none_or(|s| s == e.ebene)) {
        koerper(book, e, gap * e.ebene as f64, &mut f);
    }
}

/// Geschnittene Verschattungskästen als Vierecke (Abstand ab A, Höhe) mit
/// Füllfarbe im Format des Schnittbilds (0xRRGGBB). Die Rahmenprofile zeichnet
/// das Schnittbild selbst (`schnittbild::window`), sonst lägen sie doppelt.
pub(crate) fn schnitt(doc: &Doc, book: &Book, a: Pt, b: Pt) -> Vec<([[f64; 2]; 4], u32)> {
    let mut out = Vec::new();
    for e in alle(doc, book) {
        let m = super::wandform::masse_an(book, e.item, e.wand, e.a);
        let mut lage = super::wandform::lage(book, e.item, e.wand, e.a.aussen);
        // Anlauf: Lage des Kastens auf halber Kastenhöhe.
        lage.mitte = lage.mitte + lage.schub * ((m.kasten_z[0] + m.kasten_z[1]) / 2.);
        let feld =
            |x: f64, t: [f64; 2]| vec![lage.punkt(-x, t[0]), lage.punkt(x, t[0]), lage.punkt(x, t[1]), lage.punkt(-x, t[1])];
        let mut viereck = |s: (f64, f64), z: [f64; 2], c: u32| {
            out.push(([[s.0, e.z + z[0]], [s.1, e.z + z[0]], [s.1, e.z + z[1]], [s.0, e.z + z[1]]], c));
        };
        if let (Some(k), Some(kasten)) = (m.kasten, e.a.verschattung.and_then(|v| v.kasten)) {
            let h = lage.dicke / 2.;
            let poly = feld(k[0] / 2., [(h - kasten.tiefe).max(-h), h]);
            if let Some(s) = crate::stuetze::ansicht::durchgang(&poly, a, b) {
                viereck(s, m.kasten_z, 0xd2d6d8);
            }
        }
        // BIM-39: geschnittene Schienen, Welle oder Rollkasten eines Tors.
        let auf = if anschlag(e.item, e.wand, e.a).1 == Richtung::Aussen { 1. } else { -1. };
        for t in crate::tuer::ansicht::teile(e.item, e.a, lage.dicke) {
            let ecke = |x: f64, y: f64| lage.punkt(x, auf * y);
            let poly = [ecke(t.x[0], t.t[0]), ecke(t.x[1], t.t[0]), ecke(t.x[1], t.t[1]), ecke(t.x[0], t.t[1])];
            if let Some(s) = crate::stuetze::ansicht::durchgang(&poly, a, b) {
                viereck(s, t.z, u32::from_be_bytes([0, t.rgb[0], t.rgb[1], t.rgb[2]]));
            }
        }
    }
    out
}

/// Eine Zeile der Bestellliste.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Zeile {
    pub ebene: usize,
    pub id: u32,
    pub kennung: String,
    pub bauart: String,
    pub wand: u32,
    pub masse: Masse,
    pub anschlag: String,
    pub teilung: String,
    pub verschattung: String,
}

/// Bestellliste aller ausgestatteten Öffnungen aus dem aktuellen Modell.
pub(crate) fn zeilen(doc: &Doc, book: &Book) -> Vec<Zeile> {
    let mut rows: Vec<Zeile> = alle(doc, book)
        .into_iter()
        .map(|e| {
            let m = super::wandform::masse_an(book, e.item, e.wand, e.a);
            let (band, richtung) = anschlag(e.item, e.wand, e.a);
            let verschattung = match e.a.verschattung {
                None => "ohne".to_owned(),
                Some(v) => {
                    let mut t = v.text();
                    if let Some(k) = m.kasten {
                        t.push_str(&format!(" {} × {} × {}", super::mm(k[0]), super::mm(k[1]), super::mm(k[2])));
                    }
                    if let Some(b) = m.behang {
                        t.push_str(&format!(" · Behang {} × {}", super::mm(b[0]), super::mm(b[1])));
                    }
                    if let Some((n, l)) = m.laden {
                        t.push_str(&format!(" · {n} × {} × {}", super::mm(l[0]), super::mm(l[1])));
                    }
                    if m.laibung != [0., 0.] {
                        t.push_str(&format!(
                            " · Laibung außen {} / {}",
                            super::mm(m.laibung[0]),
                            super::mm(m.laibung[1])
                        ));
                    }
                    t
                }
            };
            Zeile {
                ebene: e.ebene,
                id: e.item.id,
                kennung: kennung(e.item),
                bauart: vorlage(&e.a.vorlage).map_or_else(|| e.a.vorlage.clone(), |v| v.titel.to_owned()),
                wand: e.wand.id,
                anschlag: format!("{} · {}", band.titel(), richtung.titel()),
                teilung: e.a.teilung(),
                verschattung,
                masse: m,
            }
        })
        .collect();
    rows.sort_by_key(|z| (z.ebene, z.id));
    rows
}

/// Tabelle „Bestellliste Fenster und Türen“ für den Mengenauszug. `None`,
/// wenn keine Öffnung ausgestattet ist.
pub(crate) fn tabelle(doc: &Doc, book: &Book, m: &crate::ausgabe::Meta) -> Option<crate::mengen::Table> {
    let liste = zeilen(doc, book);
    if liste.is_empty() {
        return None;
    }
    let paar = |v: [f64; 2]| format!("{} × {}", super::mm(v[0]), super::mm(v[1]));
    let rows = liste
        .iter()
        .map(|z| {
            vec![
                book.level_label(z.ebene, m.lang, false),
                format!("{} · {}", z.kennung, z.bauart),
                format!("W-{:02}", z.wand),
                paar(z.masse.rohbau),
                paar(z.masse.stock),
                format!("{} · BRH {}", paar(z.masse.licht), super::mm(z.masse.bruestung)),
                format!("{} · {}", z.anschlag, z.teilung),
                z.verschattung.clone(),
            ]
        })
        .collect();
    let s = |a: &'static str, b: &'static str, c: &'static str, d: &'static str| m.t(a, b, c, d).to_owned();
    Some(crate::mengen::Table {
        title: s(
            "Bestellliste Fenster und Türen",
            "Lista d'ordine finestre e porte",
            "Window and door order list",
            "Liste de commande fenêtres et portes",
        ),
        columns: vec![
            s("Ebene", "Piano", "Level", "Niveau"),
            s("Position · Bauart", "Posizione · Tipo", "Item · Type", "Repère · Type"),
            s("Wand", "Parete", "Wall", "Mur"),
            s("Rohbau B × H mm", "Foro grezzo L × H mm", "Structural opening W × H mm", "Baie brute L × H mm"),
            s("Bestellmaß Stock B × H mm", "Telaio L × H mm", "Frame size W × H mm", "Dormant L × H mm"),
            s("Licht B × H · Brüstung mm", "Luce L × H · Parapetto mm", "Clear W × H · Sill mm", "Clair L × H · Allège mm"),
            s("Anschlag · Teilung", "Apertura · Divisione", "Handing · Division", "Sens · Division"),
            s("Verschattung", "Schermatura", "Shading", "Occultation"),
        ],
        rows,
        info: s(
            "Alle Maße folgen der Rohbauöffnung im Modell: Stock ist Rohbau abzüglich Einbaufuge und Aufsatzkasten, Licht ist Stock abzüglich Rahmen. Anschlag bei Türen von der Öffnungsseite gesehen, Teilung in der Ansicht von innen. Öffnungen ohne Ausstattung stehen in der Öffnungsliste.",
            "Tutte le misure seguono il foro grezzo del modello: telaio = foro meno giunto e cassonetto, luce = telaio meno profilo.",
            "All sizes follow the structural opening in the model: frame is opening minus joint and top box, clear is frame minus profile.",
            "Toutes les cotes suivent la baie brute du modèle : dormant = baie moins joint et coffre, clair = dormant moins profilé.",
        ),
    })
}
