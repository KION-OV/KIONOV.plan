//! Darstellung von Rampen, Schächten und Aufzügen: Grundriss am Bildschirm
//! und im Druck, Körper für 3D, Schnittflächen und Mengentabelle.
use super::rampe::Stueck;
use crate::kern::Doc;
use super::*;
use super::grube::Grube;
use crate::ausgabe::Meta;
use crate::planblatt::Drawing;
use crate::stuetze::ansicht::durchgang;
use eframe::egui::{vec2, Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, Vec2};

const TINTE: u32 = 0x24343d;
const GRAU: u32 = 0x7b8a92;
const BLAU: u32 = 0x137a87;
const PAPIER: u32 = 0xffffff;
const LAUF: u32 = 0xf7d9b4;
const PODEST: u32 = 0xfae8cd;
const WAND: u32 = 0xb2b2ac;
const KABINE: u32 = 0xdce9ec;
const METALL: u32 = 0x606874;
/// Schnitthöhe des Grundrisses über dem Fußboden, wie bei Treppen.
const SCHNITTHOEHE: f64 = 1.0;

/// Grundriss in Zeichnungselementen, unabhängig von Bildschirm und Papier.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Form {
    Flaeche(Vec<Pt>, u32),
    Linie { punkte: Vec<Pt>, farbe: u32, kraeftig: bool, gestrichelt: bool },
    /// Spitze in `ort`, `von` liegt dahinter.
    Pfeil { ort: Pt, von: Pt, breite: f64 },
    Kreis { ort: Pt, breite: f64 },
    /// Text mittig in `ort`. Entfällt, wenn `platz` in Metern nicht reicht.
    Text { ort: Pt, text: String, platz: f64 },
}

fn ring(p: &[Pt]) -> Vec<Pt> {
    p.iter().chain(p.first()).copied().collect()
}
fn mitte(p: &[Pt]) -> Pt {
    p.iter().fold(Pt::default(), |a, b| a + *b) * (p.len().max(1) as f64).recip()
}
fn kante(p: &[Pt], farbe: u32, kraeftig: bool, gestrichelt: bool) -> Form {
    Form::Linie { punkte: ring(p), farbe, kraeftig, gestrichelt }
}
fn strecke(a: Pt, b: Pt, farbe: u32, gestrichelt: bool) -> Form {
    Form::Linie { punkte: vec![a, b], farbe, kraeftig: false, gestrichelt }
}

/// Zeichnung aller Bauteile, die auf `ebene` zu sehen sind.
pub(super) fn zeichnung(doc: &Doc, book: &Book, ebene: usize) -> Vec<(Bauteil, Vec<Form>)> {
    let h = Hoehen::aus(book);
    let e = &book.erschliessung;
    let mut out = Vec::new();
    for r in e.rampen.values().filter(|r| r.angabe.von == ebene || r.bereich.is_some() && r.angabe.nach() == ebene) {
        let mut f = Vec::new();
        if rampenplan(&mut f, book, &h, r, ebene).is_ok() {
            out.push((r.bauteil(), f));
        }
    }
    for s in e.schaechte.values().filter(|s| (s.angabe.von..=s.angabe.bis).contains(&ebene)) {
        out.push((s.bauteil(), schachtplan(&s.angabe, &s.bauteil().kennung(), ebene, &h, doc)));
    }
    out
}

fn rampenplan(f: &mut Vec<Form>, book: &Book, h: &Hoehen, r: &Rampe, ebene: usize) -> R<()> {
    let a = &r.angabe;
    let v = a.verlauf(h)?;
    let oben = a.von != ebene;
    let grenze = if oben {
        befund::decke_darueber(book, h, a)? - h.z(a.von) - crate::treppe::oeffnung::KOPFHOEHE
    } else {
        SCHNITTHOEHE
    };
    let sichtbar: Vec<(Stueck, bool)> = v
        .geteilt_bei(grenze)
        .into_iter()
        .map(|s| {
            let ueber = s.z[1] > grenze + EPS;
            (s, ueber)
        })
        .filter(|(_, ueber)| !oben || *ueber)
        .collect();
    let Some((erstes, _)) = sichtbar.first() else { return Ok(()) };
    for (s, ueber) in &sichtbar {
        let farbe = match (oben || *ueber, s.lauf) {
            (true, _) => PAPIER,
            (_, true) => LAUF,
            _ => PODEST,
        };
        f.push(Form::Flaeche(s.ecken.to_vec(), farbe));
        f.push(kante(&s.ecken, if oben || *ueber { GRAU } else { TINTE }, false, *ueber && !oben));
    }
    if a.gelaender.hoehe().is_some() {
        for s in &v.seiten {
            if oben && s.z[1] <= grenze + EPS {
                continue;
            }
            // Von oben beginnt die Kante dort, wo die Decke offen ist.
            let t = if oben && s.z[0] < grenze { (grenze - s.z[0]) / (s.z[1] - s.z[0]) } else { 0. };
            let a = s.a + (s.b - s.a) * t;
            f.push(Form::Linie { punkte: vec![a, s.b], farbe: TINTE, kraeftig: true, gestrichelt: false });
        }
    }
    if let Some(b) = r.bereich.and_then(|id| book.teilebenen.bereiche.get(&id)) {
        f.push(kante(&b.kontur, BLAU, true, !oben));
    }
    // Lauflinie mit Kreis am Antritt und Pfeil in Steigrichtung.
    let mut weg = vec![erstes.a];
    for (i, (s, _)) in sichtbar.iter().enumerate() {
        // Am Eckpodest knickt die Linie in der Mitte ab.
        let ecke = sichtbar.get(i + 1).is_some_and(|(n, _)| n.a.dist(s.b) > EPS);
        weg.push(if ecke { mitte(&s.ecken) } else { s.b });
    }
    let (vor, spitze) = (weg[weg.len() - 2], weg[weg.len() - 1]);
    if !oben {
        f.push(Form::Kreis { ort: weg[0], breite: a.breite });
    }
    f.push(Form::Linie { punkte: weg, farbe: BLAU, kraeftig: false, gestrichelt: false });
    f.push(Form::Pfeil { ort: spitze, von: vor, breite: a.breite });
    let text = format!("{} · {} %", r.bauteil().kennung(), zahl(v.steigung * 100., 1));
    let laengster = sichtbar.iter().map(|x| &x.0).filter(|s| s.lauf).max_by(|a, b| a.laenge().total_cmp(&b.laenge()));
    if let Some(s) = laengster {
        // Neben der Lauflinie, damit der Pfeil lesbar bleibt.
        let waagrecht = (s.b.x - s.a.x).abs() > (s.b.y - s.a.y).abs();
        let versatz = if waagrecht { Pt::new(0., -a.breite / 4.) } else { Pt::default() };
        let platz = if waagrecht { s.laenge() } else { a.breite };
        f.push(Form::Text { ort: (s.a + s.b) * 0.5 + versatz, text, platz });
    }
    Ok(())
}

fn schachtplan(a: &Schachtangabe, kennung: &str, ebene: usize, h: &Hoehen, doc: &Doc) -> Vec<Form> {
    let mut f = Vec::new();
    for w in a.waende(ebene, h).into_iter().filter(|w| w.oben[0] > h.z(ebene) + EPS) {
        // Über der Tür liegt nur der Sturz, die Öffnung bleibt im Plan frei.
        if w.unten[0] < h.z(ebene) + SCHNITTHOEHE {
            f.push(Form::Flaeche(w.ecken.to_vec(), WAND));
        }
    }
    f.push(Form::Flaeche(a.kontur.clone(), PAPIER));
    if a.wand > EPS {
        if let Ok(k) = a.aussen() {
            f.push(kante(&k, TINTE, true, false));
        }
    }
    f.push(kante(&a.kontur, TINTE, true, false));
    let kreuz = |f: &mut Vec<Form>, k: &[Pt], farbe: u32, gestrichelt: bool| {
        let n = k.len();
        for i in 0..n / 2 {
            let (p, q) = (k[i], k[i + n / 2]);
            if n == 4 || crate::teilgeschoss::innen(k, (p + q) * 0.5) {
                f.push(strecke(p, q, farbe, gestrichelt));
            }
        }
    };
    let Some(x) = &a.aufzug else {
        // Auf der untersten Ebene beginnt der Schacht, der Boden ist zu.
        kreuz(&mut f, &a.kontur, GRAU, ebene == a.von);
        f.push(Form::Text { ort: mitte(&a.kontur), text: kennung.into(), platz: breite(&a.kontur) });
        return f;
    };
    if let Ok(Some(k)) = a.kabine() {
        f.push(Form::Flaeche(k.to_vec(), KABINE));
        f.push(kante(&k, METALL, true, false));
        kreuz(&mut f, &k, METALL, false);
        f.push(Form::Text { ort: mitte(&k), text: kennung.into(), platz: breite(&k) });
    }
    if let Some(t) = a.tuer().filter(|_| x.halte.contains(&ebene)) {
        f.push(Form::Flaeche(t.to_vec(), PAPIER));
        f.push(strecke(t[0], t[3], TINTE, false));
        f.push(strecke(t[1], t[2], TINTE, false));
        f.push(Form::Linie { punkte: vec![t[0], t[1]], farbe: BLAU, kraeftig: true, gestrichelt: false });
    }
    if let Some(v) = a.vorplatz_im_plan(doc).filter(|_| x.halte.contains(&ebene)) {
        f.push(kante(&v, GRAU, false, true));
    }
    f
}
fn grenzen(p: &[Pt]) -> (Pt, Pt) {
    let start = (Pt::new(f64::MAX, f64::MAX), Pt::new(f64::MIN, f64::MIN));
    p.iter().fold(start, |(lo, hi), p| {
        (Pt::new(lo.x.min(p.x), lo.y.min(p.y)), Pt::new(hi.x.max(p.x), hi.y.max(p.y)))
    })
}
fn breite(p: &[Pt]) -> f64 {
    let (lo, hi) = grenzen(p);
    hi.x - lo.x
}

/// Umschließendes Rechteck je sichtbarem Bauteil, für freie Textplätze.
pub(crate) fn rechtecke(doc: &Doc, book: &Book, ebene: usize) -> Vec<(Pt, Pt)> {
    zeichnung(doc, book, ebene)
        .into_iter()
        .map(|(_, f)| {
            let p: Vec<Pt> = f
                .iter()
                .filter_map(|f| match f {
                    Form::Flaeche(p, _) => Some(p.as_slice()),
                    _ => None,
                })
                .flatten()
                .copied()
                .collect();
            grenzen(&p)
        })
        .filter(|(lo, hi)| lo.x < hi.x)
        .collect()
}

fn farbe(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}
/// Spitze und die beiden hinteren Ecken eines Pfeils.
fn pfeil(spitze: Pos2, von: Pos2, laenge: f32) -> [Pos2; 3] {
    let u = (spitze - von).normalized();
    let (zurueck, quer) = (spitze - u * laenge, vec2(-u.y, u.x) * laenge * 0.45);
    [spitze, zurueck + quer, zurueck - quer]
}

/// Füllflächen ohne Fuge: ein konvexes Viereck bleibt ganz.
fn konvex(k: Vec<Pt>) -> Vec<Vec<Pt>> {
    let n = k.len();
    let dreh = |i: usize| {
        let (a, b, c) = (k[i], k[(i + 1) % n], k[(i + 2) % n]);
        (b.x - a.x) * (c.y - b.y) - (b.y - a.y) * (c.x - b.x)
    };
    if n == 4 && ((0..4).all(|i| dreh(i) > 0.) || (0..4).all(|i| dreh(i) < 0.)) {
        return vec![k];
    }
    crate::platte::dreiecke(&k).into_iter().map(|t| t.to_vec()).collect()
}

/// Zeichnet am Bildschirm. `wahl` hebt ein Bauteil hervor.
pub(super) fn malen(p: &Painter, doc:&Doc, book: &Book, ebene: usize, scale: f32, wahl: Option<Bauteil>, map: impl Fn(Pt) -> Pos2) {
    for (b, formen) in zeichnung(doc, book, ebene) {
        formen_malen(p, formen, scale, wahl == Some(b), &map);
    }
}
/// Zeichnet Formen am Bildschirm, auch für andere Bauteile im Grundriss.
pub(crate) fn formen_malen(p: &Painter, formen: Vec<Form>, scale: f32, betont: bool, map: &impl Fn(Pt) -> Pos2) {
    for f in formen {
        match f {
            Form::Flaeche(k, c) => {
                for t in konvex(k) {
                    p.add(Shape::convex_polygon(t.into_iter().map(map).collect(), farbe(c), Stroke::NONE));
                }
            }
            Form::Linie { punkte, farbe: c, kraeftig, gestrichelt } => {
                let c = if betont { farbe(BLAU) } else { farbe(c) };
                let stift = Stroke::new(if kraeftig { 1.6f32 } else { 0.9 } + if betont { 0.6 } else { 0. }, c);
                let k: Vec<Pos2> = punkte.into_iter().map(map).collect();
                if gestrichelt {
                    p.extend(Shape::dashed_line(&k, stift, 5., 4.));
                } else {
                    p.add(Shape::line(k, stift));
                }
            }
            Form::Pfeil { ort, von, breite } => {
                let l = (breite as f32 * scale * 0.22).clamp(4., 11.);
                p.add(Shape::convex_polygon(pfeil(map(ort), map(von), l).to_vec(), farbe(BLAU), Stroke::NONE));
            }
            Form::Kreis { ort, breite } => {
                let r = (breite as f32 * scale * 0.1).clamp(2.6, 5.);
                p.circle_stroke(map(ort), r, Stroke::new(1.4f32, farbe(BLAU)));
            }
            Form::Text { ort, text, platz } => {
                let g = p.layout_no_wrap(text, FontId::proportional(11.), farbe(TINTE));
                if g.size().x + 6. > platz as f32 * scale {
                    continue;
                }
                let r = Align2::CENTER_CENTER.anchor_size(map(ort), g.size() + vec2(6., 2.));
                p.rect_filled(r, 3, Color32::WHITE.gamma_multiply(0.88));
                p.galley(r.min + vec2(3., 1.), g, farbe(TINTE));
            }
        }
    }
}

/// Grundriss auf Papier. `mm` sind Millimeter je Meter.
pub(crate) fn drucken(d: &mut Drawing, doc: &Doc, book: &Book, ebene: usize, mm: f32, avoid: &mut Vec<Rect>, at: impl Fn(Pt) -> Pos2) {
    for (_, formen) in zeichnung(doc, book, ebene) {
        formen_drucken(d, formen, mm, &at);
    }
    avoid.extend(rechtecke(doc, book, ebene).into_iter().map(|(lo, hi)| Rect::from_two_pos(at(lo), at(hi))));
}
/// Formen auf Papier. `mm` sind Millimeter je Meter.
pub(crate) fn formen_drucken(d: &mut Drawing, formen: Vec<Form>, mm: f32, at: &impl Fn(Pt) -> Pos2) {
    for f in formen {
        match f {
            Form::Flaeche(k, c) => {
                for t in konvex(k) {
                    d.path(t.into_iter().map(at).collect::<Vec<_>>(), c, 0.);
                }
            }
            Form::Linie { punkte, farbe, kraeftig, gestrichelt } => {
                let w = if kraeftig { 0.35 } else { 0.18 };
                let k: Vec<Pos2> = punkte.into_iter().map(at).collect();
                if gestrichelt {
                    for s in k.windows(2) {
                        striche(s[0], s[1], |a, b| d.line(a, b, w, farbe));
                    }
                } else {
                    d.path(k, farbe, w);
                }
            }
            Form::Pfeil { ort, von, breite } => {
                d.path(pfeil(at(ort), at(von), (breite as f32 * mm * 0.22).min(2.4)), BLAU, 0.);
            }
            Form::Kreis { ort, breite } => d.circle(at(ort), (breite as f32 * mm * 0.1).min(0.7), BLAU, 0.25),
            Form::Text { ort, text, platz } => {
                let b = crate::planblatt::width(&text, 2.2, false);
                if b + 1. <= platz as f32 * mm {
                    let m = at(ort);
                    d.fill(Rect::from_center_size(m, vec2(b + 1., 3.)), PAPIER);
                    d.text(m.x, m.y, text, 2.2, TINTE, false, 0);
                }
            }
        }
    }
}
fn striche(a: Pos2, b: Pos2, mut f: impl FnMut(Pos2, Pos2)) {
    let l = a.distance(b);
    if l < 0.01 {
        return;
    }
    let u: Vec2 = (b - a) / l;
    let mut s = 0.;
    while s < l {
        f(a + u * s, a + u * (s + 1.4).min(l));
        s += 2.2;
    }
}

type Dreieck = [(Pt, f64); 3];

/// Alle Dreiecke eines Körpers. `unten` und `oben` liegen über denselben Ecken.
pub(crate) fn dreiecke(k: &Koerper, dz: f64, mut f: impl FnMut(Dreieck)) {
    let u: Vec<(Pt, f64)> = k.ecken.iter().zip(k.unten).map(|(p, z)| (*p, z + dz)).collect();
    let o: Vec<(Pt, f64)> = k.ecken.iter().zip(k.oben).map(|(p, z)| (*p, z + dz)).collect();
    let mut neu = |t: Dreieck| {
        // Die Keilspitze am unteren Ende hat keine Stirnfläche.
        let d = |a: (Pt, f64), b: (Pt, f64)| a.0.dist(b.0).hypot(a.1 - b.1);
        if d(t[0], t[1]) > 1e-6 && d(t[1], t[2]) > 1e-6 && d(t[2], t[0]) > 1e-6 {
            f(t);
        }
    };
    for i in 1..3 {
        neu([u[0], u[i + 1], u[i]]);
        neu([o[0], o[i], o[i + 1]]);
    }
    for i in 0..4 {
        let j = (i + 1) % 4;
        neu([u[i], u[j], o[j]]);
        neu([u[i], o[j], o[i]]);
    }
}

fn quader(ecken: [Pt; 4], u: f64, o: f64) -> Koerper {
    Koerper { ecken, unten: [u; 4], oben: [o; 4] }
}
/// Handlauf und Pfosten der Rampe, Höhen über dem unteren Ende.
pub(crate) fn gelaender(a: &Rampenangabe, v: &Verlauf) -> Vec<Koerper> {
    const STAB: f64 = 0.04;
    let Some(hoch) = a.gelaender.hoehe() else { return Vec::new() };
    let mut out = Vec::new();
    for s in &v.seiten {
        let l = s.a.dist(s.b);
        if l < STAB {
            continue;
        }
        let d = (s.b - s.a) * l.recip();
        let n = Pt::new(-d.y, d.x) * (STAB / 2.);
        let z = s.z.map(|z| z + hoch);
        out.push(Koerper {
            ecken: [s.a + n, s.a - n, s.b - n, s.b + n],
            unten: [z[0] - STAB, z[0] - STAB, z[1] - STAB, z[1] - STAB],
            oben: [z[0], z[0], z[1], z[1]],
        });
        // Pfosten nur beim Geländer, höchstens alle 1,2 m.
        let anzahl = match a.gelaender {
            Gelaender::Gelaender { .. } => (l / 1.2).ceil() as usize,
            _ => 0,
        };
        for i in 0..anzahl {
            let t = (i as f64 + 0.5) / anzahl as f64;
            let m = s.a + (s.b - s.a) * t;
            let z = s.z[0] + (s.z[1] - s.z[0]) * t;
            let e = d * (STAB / 2.);
            out.push(quader([m + n - e, m - n - e, m - n + e, m + n + e], z, z + hoch - STAB));
        }
    }
    out
}

fn rgb(c: u32) -> [u8; 3] {
    [(c >> 16) as u8, (c >> 8) as u8, c as u8]
}

/// Alle Körper mit Ebene, absoluten Höhen und Farbe.
fn koerper(book: &Book, mut f: impl FnMut(usize, Koerper, u32)) {
    let h = Hoehen::aus(book);
    for r in book.erschliessung.rampen.values() {
        let Ok(v) = r.angabe.verlauf(&h) else { continue };
        let z = h.z(r.angabe.von);
        let mut hoch = |mut k: Koerper, farbe| {
            k.unten.iter_mut().chain(&mut k.oben).for_each(|x| *x += z);
            f(r.angabe.von, k, farbe);
        };
        v.koerper(r.angabe.dicke).into_iter().for_each(|k| hoch(k, WAND));
        gelaender(&r.angabe, &v).into_iter().for_each(|k| hoch(k, METALL));
    }
    for s in book.erschliessung.schaechte.values() {
        let a = &s.angabe;
        for i in a.von..=a.bis {
            a.waende(i, &h).into_iter().for_each(|k| f(i, k, WAND));
        }
        if let Some(g) = a.grube(book, &h) {
            g.koerper().for_each(|k| f(a.von, k.clone(), WAND));
        }
        // Die Kabine steht am untersten Halt.
        if let (Some(x), Ok(Some(k))) = (&a.aufzug, a.kabine()) {
            let z = h.z(a.von);
            f(a.von, quader(k, z, z + x.kabinenhoehe()), KABINE);
        }
    }
}

/// Dreiecke für die 3D-Ansicht. In der Explosionsansicht rückt jede Ebene um
/// `gap` nach oben, `single` zeigt nur eine Ebene.
pub(crate) fn flaechen(book: &Book, gap: f64, single: Option<usize>, mut f: impl FnMut(Dreieck, [u8; 3])) {
    koerper(book, |ebene, k, c| {
        if single.is_none_or(|e| e == ebene) {
            dreiecke(&k, gap * ebene as f64, |t| f(t, rgb(c)));
        }
    });
}

/// Schnittflächen als Vierecke aus Abstand ab A und absoluter Höhe.
pub(crate) fn schnitt(book: &Book, a: Pt, b: Pt) -> Vec<([[f64; 2]; 4], u32)> {
    let mut out = Vec::new();
    let l = a.dist(b);
    koerper(book, |_, k, c| {
        let Some((s0, s1)) = durchgang(&k.ecken, a, b) else { return };
        let [e0, e1, e2, e3] = k.ecken;
        let (m0, m1) = ((e0 + e1) * 0.5, (e2 + e3) * 0.5);
        let d = m1 - m0;
        let anteil = |s: f64| {
            let p = a + (b - a) * (s / l) - m0;
            ((p.x * d.x + p.y * d.y) / (d.x * d.x + d.y * d.y).max(EPS)).clamp(0., 1.)
        };
        let z = |v: &[f64; 4], s: f64| v[0] + (v[2] - v[0]) * anteil(s);
        let q = [[s0, z(&k.unten, s0)], [s1, z(&k.unten, s1)], [s1, z(&k.oben, s1)], [s0, z(&k.oben, s0)]];
        out.push((q, c));
    });
    out
}

/// Tiefster und höchster geschnittener Punkt.
pub(crate) fn spanne(teile: &[([[f64; 2]; 4], u32)]) -> Option<(f64, f64)> {
    let z = teile.iter().flat_map(|(q, _)| q.iter().map(|p| p[1]));
    z.fold(None, |s, z| Some(s.map_or((z, z), |(u, o): (f64, f64)| (u.min(z), o.max(z)))))
}

/// Mengentabelle. `None` ohne Rampen und Schächte.
pub(crate) fn tabelle(book: &Book, m: &Meta) -> Option<crate::mengen::Table> {
    let e = &book.erschliessung;
    if e.is_empty() {
        return None;
    }
    let h = Hoehen::aus(book);
    let n = |v: f64, stellen: usize| {
        if m.lang == 2 {
            format!("{v:.stellen$}")
        } else {
            zahl(v, stellen)
        }
    };
    let ort = |i: usize| book.level_label(i, m.lang, false);
    let leer = String::new;
    let mut rows = Vec::new();
    for r in e.rampen.values() {
        let Ok(v) = r.angabe.verlauf(&h) else { continue };
        let a = &r.angabe;
        let volumen: f64 = v.koerper(a.dicke).iter().map(Koerper::volumen).sum();
        rows.push(vec![
            ort(a.von),
            format!("{} {}", m.t("Rampe", "Rampa", "Ramp", "Rampe"), r.titel()),
            format!(
                "{} {} m · {} % · {} {}",
                m.t("Breite", "Larghezza", "Width", "Largeur"),
                n(a.breite, 2),
                n(v.steigung * 100., 2),
                v.podeste,
                m.t("Podeste", "pianerottoli", "landings", "paliers")
            ),
            "1".into(),
            n(v.lauflaenge, 2),
            n(v.belag(), 2),
            n(volumen, 3),
            leer(),
        ]);
        if let Some(hoch) = a.gelaender.hoehe() {
            let was = match a.gelaender {
                Gelaender::Handlauf { .. } => m.t("Handlauf", "Corrimano", "Handrail", "Main courante"),
                _ => m.t("Geländer", "Parapetto", "Railing", "Garde-corps"),
            };
            rows.push(vec![
                ort(a.von),
                format!("{was} {}", r.bauteil().kennung()),
                format!("{} {} m", m.t("Höhe", "Altezza", "Height", "Hauteur"), n(hoch, 2)),
                v.seiten.len().to_string(),
                n(v.seitenlaenge(), 2),
                leer(),
                leer(),
                leer(),
            ]);
        }
    }
    let oeffnung = |rows: &mut Vec<Vec<String>>, b: &Bereich, kennung: &str| {
        for i in b.ebene + 1..=b.bis {
            rows.push(vec![
                ort(i),
                format!("{} {kennung}", m.t("Deckenöffnung", "Foro nel solaio", "Slab opening", "Trémie")),
                b.kennung(),
                "1".into(),
                leer(),
                n(b.flaeche(), 2),
                leer(),
                leer(),
            ]);
        }
    };
    for s in e.schaechte.values() {
        let a = &s.angabe;
        let was = if a.aufzug.is_some() {
            m.t("Aufzug", "Ascensore", "Lift", "Ascenseur")
        } else {
            m.t("Installationsschacht", "Cavedio impianti", "Service shaft", "Gaine technique")
        };
        let masse = match &a.aufzug {
            Some(x) => format!(
                "{} {} × {} m · {} {}",
                m.t("Kabine", "Cabina", "Car", "Cabine"),
                n(x.kabine_breite, 2),
                n(x.kabine_tiefe, 2),
                x.halte.len(),
                m.t("Halte", "fermate", "stops", "arrêts")
            ),
            None => format!("{} {} m²", m.t("Licht", "Luce", "Clear", "Vide"), n(crate::platte::flaeche(&a.kontur), 2)),
        };
        let hoehe = h.z(a.bis) - h.z(a.von);
        rows.push(vec![ort(a.von), format!("{was} {}", s.titel()), masse, "1".into(), n(hoehe, 2), leer(), leer(), leer()]);
        if a.wand > EPS {
            for i in a.von..=a.bis {
                let v = a.wandvolumen(i, &h);
                rows.push(vec![
                    ort(i),
                    format!("{} {}", m.t("Schachtwände", "Pareti vano", "Shaft walls", "Parois de gaine"), s.bauteil().kennung()),
                    format!("{} {} m", m.t("Dicke", "Spessore", "Thickness", "Épaisseur"), n(a.wand, 3)),
                    leer(),
                    leer(),
                    leer(),
                    n(v, 3),
                    leer(),
                ]);
            }
        }
        if let Some(g) = a.grube(book, &h) {
            let kennung = s.bauteil().kennung();
            let mut zeile = |was: &str, masse: String, flaeche: String, volumen: String| {
                rows.push(vec![ort(a.von), format!("{was} {kennung}"), masse, "1".into(), leer(), flaeche, volumen, leer()]);
            };
            let dick = |d: Option<f64>| match d {
                Some(d) => format!("{} {} m", m.t("Dicke", "Spessore", "Thickness", "Épaisseur"), n(d, 3)),
                None => m.t("Dicke offen", "Spessore da definire", "Thickness open", "Épaisseur à définir").into(),
            };
            zeile(
                m.t("Ausschnitt für Schachtgrube", "Foro per fossa", "Slab cut-out for pit", "Réservation pour fosse"),
                format!("{} {} m", m.t("Tiefe", "Profondità", "Depth", "Profondeur"), n(a.aufzug.as_ref().map_or(0., |x| x.grube), 2)),
                n(crate::platte::flaeche(&g.kontur), 2),
                leer(),
            );
            if g.wand != Some(0.) {
                let v = if g.waende.is_empty() { leer() } else { n(Grube::volumen(&g.waende), 3) };
                zeile(m.t("Grubenwände", "Pareti fossa", "Pit walls", "Parois de fosse"), dick(g.wand), leer(), v);
            }
            let (fl, v) = match g.dicke {
                Some(_) => (n(g.sohlflaeche(), 2), n(Grube::volumen(&g.sohle), 3)),
                None => (leer(), leer()),
            };
            zeile(m.t("Grubensohle", "Fondo fossa", "Pit slab", "Radier de fosse"), dick(g.dicke), fl, v);
        }
    }
    for (b, _) in e.liste() {
        if let Some(x) = e.bereich(b).and_then(|id| book.teilebenen.bereiche.get(&id)) {
            oeffnung(&mut rows, x, &b.kennung());
        }
    }
    let s = |a: &'static str, b: &'static str, c: &'static str, d: &'static str| m.t(a, b, c, d).to_owned();
    Some(crate::mengen::Table {
        title: s("Rampen, Schächte und Aufzüge", "Rampe, vani e ascensori", "Ramps, shafts and lifts", "Rampes, gaines et ascenseurs"),
        columns: vec![
            s("Ebene", "Piano", "Level", "Niveau"),
            s("Bauteil", "Elemento", "Element", "Élément"),
            s("Maße", "Misure", "Dimensions", "Dimensions"),
            s("Stück", "Pezzi", "Pieces", "Pièces"),
            s("Länge m", "Lunghezza m", "Length m", "Longueur m"),
            s("Fläche m²", "Superficie m²", "Area m²", "Surface m²"),
            s("Volumen m³", "Volume m³", "Volume m³", "Volume m³"),
            String::new(),
        ],
        rows,
        info: s(
            "Rampe: Länge der geneigten Läufe im Grundriss, Fläche in der Neigung mit Podesten. Handlauf und Geländer in wahrer Länge beider Seiten. Aufzug und Schacht: Höhe vom untersten zum obersten Fußboden. Schachtwände ohne Türöffnungen und ohne Deckendicke. Deckenöffnungen sind in den Decken bereits abgezogen.",
            "Rampa: lunghezza delle tratte inclinate in pianta, superficie inclinata con pianerottoli. Corrimano e parapetti in lunghezza reale sui due lati. Ascensore e vano: altezza dal pavimento più basso al più alto. Pareti senza porte e senza spessore dei solai. I fori sono già detratti dai solai.",
            "Ramp: plan length of sloped runs, sloped area including landings. Handrail and railing in true length on both sides. Lift and shaft: height from lowest to highest floor. Shaft walls without door openings and slab thickness. Slab openings are already deducted from the slabs.",
            "Rampe : longueur en plan des volées inclinées, surface inclinée avec paliers. Mains courantes et garde-corps en longueur réelle des deux côtés. Ascenseur et gaine : hauteur du sol le plus bas au plus haut. Parois sans portes ni épaisseur des dalles. Les trémies sont déjà déduites des dalles.",
        ),
    })
}
