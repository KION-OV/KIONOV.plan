//! Darstellung von Hallen und Tiefgaragen: Grundriss am Bildschirm und im
//! Druck, Körper für 3D, Schnitt und Ansicht. Stützen und Binder zeichnet das
//! Tragwerk selbst.
use super::garage::Umfeld;
use super::*;
use crate::erschliessung::{dreiecke, form_drucken, form_malen, Form, Koerper};
use crate::fassade::ansicht::Ansichtsteil;
use crate::kern::Doc;
use crate::planblatt::Drawing;
use crate::stellplatz::{quer, richtung, BERUEHRT};
use crate::stuetze::ansicht::durchgang;
use eframe::egui::{Painter, Pos2, Rect};

const TINTE: u32 = 0x24343d;
const GRAU: u32 = 0x7b8a92;
const ROT: u32 = 0xb3261e;
const PAPIER: u32 = 0xffffff;
const BETON: u32 = 0xb2b2ac;
const PANEEL: u32 = 0xd9dee1;
const BLECH: u32 = 0xb7c1c7;
const PLATZ: u32 = 0xeef4f5;
const ENG: u32 = 0xfbe3e0;
const GASSE: u32 = 0xf6f5f1;
/// Schnitthöhe des Grundrisses über dem Fußboden.
const SCHNITTHOEHE: f64 = 1.0;
/// Breite und Höhe der Markierung in 3D.
const STRICH: f64 = 0.1;
const HOCH: f64 = 0.01;

fn farbe(a: &Aufbau) -> u32 {
    match a {
        Aufbau::Sandwich { .. } => PANEEL,
        Aufbau::Trapezblech { .. } => BLECH,
        _ => BETON,
    }
}
/// Jede zweite Platte etwas dunkler, damit die Teilung ohne Linien lesbar ist.
fn abgesetzt(c: u32, dunkler: bool) -> u32 {
    if !dunkler {
        return c;
    }
    let k = |s: u32| ((c >> s & 0xff) * 94 / 100) << s;
    k(16) | k(8) | k(0)
}
fn rgb(c: u32) -> [u8; 3] {
    [(c >> 16) as u8, (c >> 8) as u8, c as u8]
}
fn linie(punkte: Vec<Pt>, farbe: u32, kraeftig: bool, gestrichelt: bool) -> Form {
    Form::Linie { punkte, farbe, kraeftig, gestrichelt }
}
fn ring(k: &[Pt]) -> Vec<Pt> {
    k.iter().chain(k.first()).copied().collect()
}

/// Zeichnung aller Hallen und Tiefgaragen auf `ebene`.
pub(super) fn zeichnung(doc: &Doc, book: &Book, ebene: usize) -> Vec<(Bauteil, Vec<Form>)> {
    let b = &book.hallenbau;
    let garagen = b.garagen.values().filter(|g| g.angabe.ebene == ebene);
    let hallen = b.hallen.values().filter(|h| h.angabe.ebene == ebene);
    garagen
        .map(|g| (g.bauteil(), garagenplan(doc, book, g)))
        .chain(hallen.map(|h| (h.bauteil(), hallenplan(h))))
        .collect()
}

fn hallenplan(h: &Halle) -> Vec<Form> {
    let a = &h.angabe;
    let mut f = Vec::new();
    for w in huelle::flaechen(a).iter().flat_map(|f| f.iter()).filter(|f| !f.dach()) {
        let c = farbe(&w.huelle.aufbau);
        let geschnitten = |t: &[f64; 2]| t[0] <= SCHNITTHOEHE && t[1] > SCHNITTHOEHE;
        for s in &w.stuecke {
            for r in s.teile.iter().filter(|r| geschnitten(&r[1])) {
                let (k, ..) = w.quader(r);
                f.push(Form::Flaeche(k.to_vec(), c));
                f.push(linie(ring(&k), TINTE, false, false));
            }
        }
        for o in w.oeffnungen.iter().filter(|o| geschnitten(&o[1])) {
            let (k, ..) = w.quader(o);
            f.push(linie(vec![k[0], k[1]], GRAU, false, false));
            f.push(linie(vec![k[3], k[2]], GRAU, false, false));
        }
    }
    // Rahmenachsen mit Nummern, nur außerhalb der Halle.
    let (x, y) = (richtung(a.drehung), quer(richtung(a.drehung)));
    let ort = |px: f64, py: f64| a.ursprung + x * px + y * py;
    let rand = a.stuetze.querschnitt.tiefe() / 2. + a.wand.as_ref().map_or(0., |w| w.aufbau.dicke());
    for (i, s) in a.achsen.lagen().into_iter().enumerate() {
        for (von, bis) in [(-rand - 0.2, -rand - 1.2), (a.breite + rand + 0.2, a.breite + rand + 1.2)] {
            f.push(linie(vec![ort(s, von), ort(s, bis)], GRAU, false, true));
        }
        f.push(Form::Text { ort: ort(s, -rand - 1.6), text: (i + 1).to_string(), platz: 1.5 });
    }
    let text = format!("{} · {} × {} m", h.bauteil().kennung(), zahl(a.laenge(), 2), zahl(a.breite, 2));
    // Zwischen zwei Bindern bleibt der Text frei.
    let lagen = a.achsen.lagen();
    let feld = (lagen.len() - 1) / 2;
    let mitte = (lagen[feld] + lagen[feld + 1]) / 2.;
    f.push(Form::Text { ort: ort(mitte, a.breite / 2.), text, platz: a.laenge().min(a.breite) });
    f
}

fn garagenplan(doc: &Doc, book: &Book, g: &Garage) -> Vec<Form> {
    let a = &g.angabe;
    let umfeld = Umfeld::aus(doc, book, a.ebene);
    let mut f = Vec::new();
    for (i, w) in a.gassen.iter().enumerate() {
        let feld = w.feld();
        let eng = umfeld.gasse(&feld).filter(|e| zu_eng(e.breite(), w.breite, a.vorgaben.gassenbreite.as_ref()));
        f.push(Form::Flaeche(feld.kontur().to_vec(), if eng.is_some() { ENG } else { GASSE }));
        f.push(linie(ring(&feld.kontur()), if eng.is_some() { ROT } else { GRAU }, false, false));
        f.push(linie(vec![w.von, w.bis], GRAU, false, true));
        let breite = eng.map_or(format!("{} m", zahl(w.breite, 2)), |e| format!("nur {} m frei", zahl(e.breite(), 2)));
        let ort = w.von + (w.bis - w.von) * 0.25;
        f.push(Form::Text { ort, text: format!("Fahrgasse {} · {breite}", i + 1), platz: w.laenge() / 2. });
    }
    for p in a.plaetze() {
        let k = p.feld.kontur();
        let eng = umfeld.platz(&p.feld).filter(|e| zu_eng(e.breite(), p.feld.breite, a.vorgaben.platzbreite.as_ref()));
        let farbe = if eng.is_some() { ROT } else { TINTE };
        f.push(Form::Flaeche(k.to_vec(), if eng.is_some() { ENG } else { PLATZ }));
        f.push(linie(ring(&k), farbe, eng.is_some(), false));
        let waagrecht = p.feld.u.x.abs() > 0.7;
        let platz = if waagrecht { p.feld.breite } else { p.feld.laenge };
        f.push(Form::Text { ort: p.feld.mitte(), text: p.nummer.to_string(), platz });
        if let Some(e) = eng {
            // Der freie Streifen mit seinem Maß.
            let l = p.feld.laenge * 0.72;
            let [von, bis] = e.frei.map(|b| p.feld.punkt(b, l));
            f.push(linie(vec![von, bis], ROT, true, false));
            let ort = p.feld.punkt((e.frei[0] + e.frei[1]) / 2., p.feld.laenge * 0.84);
            f.push(Form::Text { ort, text: format!("{} m", zahl(e.breite(), 2)), platz });
        }
    }
    f
}
/// Unter dem Grenzmaß oder, ohne Vorgabe, unter dem geplanten Maß.
fn zu_eng(frei: f64, geplant: f64, v: Option<&Vorgabe>) -> bool {
    frei + BERUEHRT < v.map_or(geplant, |v| v.wert)
}

fn umfang(k: &[Pt]) -> (Pt, Pt) {
    k.iter().fold((k[0], k[0]), |(lo, hi), p| {
        (Pt::new(lo.x.min(p.x), lo.y.min(p.y)), Pt::new(hi.x.max(p.x), hi.y.max(p.y)))
    })
}
/// Umschließendes Rechteck je Bauteil, für den Ausschnitt.
pub(crate) fn rechtecke(book: &Book, ebene: usize) -> Vec<(Pt, Pt)> {
    let b = &book.hallenbau;
    let hallen = b.hallen.values().filter(|h| h.angabe.ebene == ebene).filter_map(|h| befund::grundflaeche(&h.angabe));
    let garagen = b.garagen.values().filter(|g| g.angabe.ebene == ebene).map(|g| {
        let a = &g.angabe;
        let plaetze = a.plaetze().into_iter().flat_map(|p| p.feld.kontur());
        plaetze.chain(a.gassen.iter().flat_map(|g| g.feld().kontur())).collect()
    });
    hallen.chain(garagen).map(|k: Vec<Pt>| umfang(&k)).collect()
}
/// Stellplatzreihen, die Raumstempel freihalten sollen.
pub(crate) fn belegt(book: &Book, ebene: usize) -> Vec<(Pt, Pt)> {
    let garagen = book.hallenbau.garagen.values().filter(|g| g.angabe.ebene == ebene);
    let reihen = garagen.flat_map(|g| &g.angabe.reihen);
    reihen.map(|r| umfang(&r.plaetze(1).flat_map(|p| p.feld.kontur()).collect::<Vec<_>>())).collect()
}

/// Zeichnet am Bildschirm. `wahl` hebt ein Bauteil hervor.
pub(super) fn malen(
    p: &Painter,
    (doc, book): (&Doc, &Book),
    ebene: usize,
    scale: f32,
    wahl: Option<Bauteil>,
    map: impl Fn(Pt) -> Pos2,
) {
    for (b, formen) in zeichnung(doc, book, ebene) {
        let betont = wahl == Some(b);
        formen.into_iter().for_each(|f| form_malen(p, f, scale, betont, &map));
    }
}

/// Stützen und Binder für die Vorschau im Arbeitsbereich.
pub(super) fn tragwerk_malen(p: &Painter, book: &Book, ebene: usize, scale: f32, map: impl Fn(Pt) -> Pos2) {
    let t = &book.tragwerk;
    let binder = t.traeger.values().filter(|b| b.ebene == ebene).map(|b| linie(ring(&b.kontur()), GRAU, false, true));
    let stuetzen = t.stuetzen.values().filter(|s| s.ebene == ebene).flat_map(|s| {
        let k = s.kontur();
        [Form::Flaeche(k.clone(), GRAU), linie(ring(&k), TINTE, true, false)]
    });
    binder.chain(stuetzen).for_each(|f| form_malen(p, f, scale, false, &map));
}

/// Grundriss auf Papier. `mm` sind Millimeter je Meter. Nennt die Flächen, die
/// Raumstempel freihalten.
pub(crate) fn drucken(
    d: &mut Drawing,
    (doc, book): (&Doc, &Book),
    ebene: usize,
    mm: f32,
    at: impl Fn(Pt) -> Pos2,
) -> Vec<Rect> {
    if book.hallenbau.is_empty() {
        return Vec::new();
    }
    for (_, formen) in zeichnung(doc, book, ebene) {
        formen.into_iter().for_each(|f| form_drucken(d, f, mm, &at));
    }
    belegt(book, ebene).into_iter().map(|(lo, hi)| Rect::from_two_pos(at(lo), at(hi))).collect()
}

/// Wand- und Dachplatten mit absoluten Höhen.
fn platten(book: &Book, mut f: impl FnMut(usize, Koerper, u32)) {
    let h = Hoehen::aus(book);
    for x in book.hallenbau.hallen.values() {
        let z = h.z(x.angabe.ebene);
        for w in huelle::flaechen(&x.angabe).iter().flat_map(|f| f.iter()) {
            for s in &w.stuecke {
                let c = abgesetzt(farbe(&w.huelle.aufbau), (s.reihe + s.feld) % 2 == 1);
                for r in &s.teile {
                    let (ecken, u, o) = w.quader(r);
                    f(x.angabe.ebene, Koerper { ecken, unten: [z + u; 4], oben: [z + o; 4] }, c);
                }
            }
        }
    }
}
/// Markierung der Stellplätze als dünne Streifen auf dem Fußboden.
fn markierung(book: &Book, mut f: impl FnMut(usize, Koerper, u32)) {
    let h = Hoehen::aus(book);
    for x in book.hallenbau.garagen.values() {
        let a = &x.angabe;
        let z = h.z(a.ebene);
        for r in &a.reihen {
            let feld = |i: usize| Stellplatzreihe { anfang: r.anfang + richtung(r.richtung) * (i as f64 * r.breite), ..r.clone() };
            for i in 0..=r.anzahl {
                // Je eine Linie zwischen zwei Plätzen, dazu die beiden Ränder.
                let Some(p) = feld(i).plaetze(1).next() else { continue };
                let [b0, b1] = [-STRICH / 2., STRICH / 2.];
                let q = |b: f64, l: f64| p.feld.punkt(b, l);
                let ecken = [q(b0, 0.), q(b1, 0.), q(b1, r.laenge), q(b0, r.laenge)];
                f(a.ebene, Koerper { ecken, unten: [z; 4], oben: [z + HOCH; 4] }, PAPIER);
            }
        }
    }
}

type Dreieck = [(Pt, f64); 3];

/// Dreiecke für die 3D-Ansicht. In der Explosionsansicht rückt jede Ebene um
/// `gap` nach oben, `single` zeigt nur eine Ebene.
pub(crate) fn flaechen(book: &Book, gap: f64, single: Option<usize>, mut f: impl FnMut(Dreieck, [u8; 3])) {
    let mut zeigen = |ebene: usize, k: Koerper, c: u32| {
        if single.is_none_or(|e| e == ebene) {
            dreiecke(&k, gap * ebene as f64, |t| f(t, rgb(c)));
        }
    };
    platten(book, &mut zeigen);
    markierung(book, &mut zeigen);
}

/// Schnittflächen der Platten als Vierecke aus Abstand ab A und absoluter
/// Höhe.
pub(crate) fn schnitt(book: &Book, a: Pt, b: Pt) -> Vec<([[f64; 2]; 4], u32)> {
    let mut out = Vec::new();
    platten(book, |_, k, c| {
        if let Some((s0, s1)) = durchgang(&k.ecken, a, b) {
            let (u, o) = (k.unten[0], k.oben[0]);
            out.push(([[s0, u], [s1, u], [s1, o], [s0, o]], c));
        }
    });
    out
}

/// Platten in der Ansicht, von hinten nach vorn. `ax` liefert die waagrechte
/// Koordinate und die Tiefe, größere Tiefe liegt näher am Betrachter.
pub(crate) fn ansicht(book: &Book, ax: impl Fn(Pt) -> (f64, f64)) -> Vec<Ansichtsteil> {
    let h = Hoehen::aus(book);
    let null = ax(Pt::new(0., 0.));
    let mut out: Vec<(f64, Ansichtsteil)> = Vec::new();
    let viereck = |a: [f64; 2], b: [f64; 2], farbe: u32| {
        let k = [a, [b[0], a[1]], b, [a[0], b[1]]];
        Ansichtsteil {
            dreiecke: vec![[k[0], k[1], k[2]], [k[0], k[2], k[3]]],
            kanten: (0..4).map(|i| [k[i], k[(i + 1) % 4]]).collect(),
            farbe,
        }
    };
    for x in book.hallenbau.hallen.values() {
        let z = h.z(x.angabe.ebene);
        for w in huelle::flaechen(&x.angabe).iter().flat_map(|f| f.iter()) {
            let c = farbe(&w.huelle.aufbau);
            if w.dach() {
                // Sichtbar sind nur die Ränder, zusammen so breit wie das Dach.
                let (k, u, o) = w.quader(&[[0., w.laenge], [0., w.hoehe]]);
                let q = k.map(&ax);
                let (s0, s1) = q.iter().fold((f64::MAX, f64::MIN), |(a, b): (f64, f64), p| (a.min(p.0), b.max(p.0)));
                let tiefe = q.iter().map(|p| p.1).fold(f64::MIN, f64::max);
                out.push((tiefe, viereck([s0, z + u], [s1, z + o], c)));
                continue;
            }
            let (n, u) = (ax(w.n), ax(w.u));
            if n.1 - null.1 < 0.02 || (u.0 - null.0).abs() < 0.02 {
                continue;
            }
            let d = w.huelle.aufbau.dicke();
            let ort = |s: f64, t: f64| [ax(w.anfang + w.u * s + w.n * d).0, z + t];
            let tiefe = ax(w.anfang + w.u * (w.laenge / 2.) + w.n * d).1;
            for s in &w.stuecke {
                let mut teil = Ansichtsteil { dreiecke: Vec::new(), kanten: Vec::new(), farbe: c };
                for [[s0, s1], [t0, t1]] in &s.teile {
                    let v = viereck(ort(*s0, *t0), ort(*s1, *t1), c);
                    teil.dreiecke.extend(v.dreiecke);
                    // Kanten zwischen zwei Teilen derselben Platte entfallen.
                    if s.teile.len() == 1 {
                        teil.kanten.extend(v.kanten);
                    }
                }
                if s.teile.len() > 1 {
                    teil.kanten = umriss(&s.teile).into_iter().map(|k| k.map(|[a, b]| ort(a, b))).collect();
                }
                out.push((tiefe, teil));
            }
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out.into_iter().map(|x| x.1).collect()
}

/// Außenkanten zusammenhängender Rasterfelder. Gemeinsame Kanten kommen
/// zweimal vor und entfallen.
fn umriss(teile: &[huelle::Rechteck]) -> Vec<[[f64; 2]; 2]> {
    let mut out: Vec<[[f64; 2]; 2]> = Vec::new();
    for [[s0, s1], [t0, t1]] in teile.iter().copied() {
        for k in [[[s0, t0], [s1, t0]], [[s0, t1], [s1, t1]], [[s0, t0], [s0, t1]], [[s1, t0], [s1, t1]]] {
            let gleich = |q: &[[f64; 2]; 2]| (0..2).all(|i| (0..2).all(|j| (q[i][j] - k[i][j]).abs() < 1e-6));
            match out.iter().position(gleich) {
                Some(i) => {
                    out.swap_remove(i);
                }
                None => out.push(k),
            }
        }
    }
    out
}
