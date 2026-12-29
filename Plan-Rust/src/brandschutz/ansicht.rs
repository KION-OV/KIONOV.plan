//! Brandabschnitte in Grundriss und Schnitt. Die Geometrie entsteht in reinen
//! Funktionen, damit Zeichnung und Test dieselben Linien verwenden. Farbe
//! steht nie allein: Abschnitte tragen ihre Nummer, offene Stellen sind
//! gestrichelt und mit L oder D nummeriert.
use super::formen::{self, Formen};
use super::grenze::{ableiten, Deckenteil, Grenzen, Paar, Wandteil};
use crate::app::{Plan, RED, TEAL, WARNUNG, WHITE};
use crate::detail::Book;
use crate::kern::{Doc, Pt};
use crate::papier::Bild;
use eframe::egui::{epaint::Mesh, vec2, Align2, Color32, FontId, Painter, Pos2, Shape, Stroke};

/// Grenzlinie in Zeichnungen, 0xRRGGBB. Entspricht `RED` der Oberfläche.
const GRENZE: u32 = 0xb42318;
const OFFEN: u32 = 0x914707;

pub(crate) fn zahl(v: f64, stellen: usize) -> String {
    format!("{v:.stellen$}").replace('.', ",")
}

/// Ton je Abschnitt. Wiederholt sich nach sechs, die Nummer bleibt eindeutig.
fn ton(id: u32) -> Color32 {
    const T: [[u8; 3]; 6] = [
        [0, 120, 140],
        [150, 90, 180],
        [70, 130, 60],
        [190, 120, 20],
        [60, 90, 190],
        [170, 60, 110],
    ];
    let [r, g, b] = T[(id as usize).wrapping_sub(1) % T.len()];
    Color32::from_rgb(r, g, b)
}

/// Teilstrecke einer Grenze im Grundriss.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Grundrisslinie {
    pub von: Pt,
    pub bis: Pt,
    /// Tür oder Fenster in der Grenze.
    pub oeffnung: bool,
    pub paar: Paar,
}

/// Grenzlinien eines Geschosses, an Öffnungen unterbrochen.
pub(crate) fn grundrisslinien(g: &Grenzen, ebene: usize) -> Vec<Grundrisslinie> {
    let mut out = Vec::new();
    for w in g.waende.iter().filter(|w| w.ebene == ebene) {
        let mut linie = |von: f64, bis: f64, oeffnung: bool| {
            if bis - von > 1e-6 {
                out.push(Grundrisslinie {
                    von: w.punkt(von),
                    bis: w.punkt(bis),
                    oeffnung,
                    paar: w.paar,
                });
            }
        };
        let mut s = 0_f64;
        for o in &w.oeffnungen {
            linie(s, o.von, false);
            linie(o.von.max(s), o.bis, true);
            s = s.max(o.bis);
        }
        linie(s, w.laenge(), false);
    }
    out
}

/// Grenzlinie im Schnitt als Station entlang a → b und absolute Höhe.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Schnittlinie {
    pub von: [f64; 2],
    pub bis: [f64; 2],
    /// Unterbrechung der Grenze: Öffnung, fehlende Decke oder Lücke über der Wand.
    pub offen: bool,
    pub paar: Paar,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Schnitt {
    pub linien: Vec<Schnittlinie>,
    /// Station, Höhe und Nummer der geschnittenen Abschnitte.
    pub marken: Vec<(f64, f64, u32)>,
}

/// Alle Grenzen, die die Schnittlinie a → b trifft.
pub(crate) fn schnitt(g: &Grenzen, a: Pt, b: Pt) -> Schnitt {
    let mut out = Schnitt::default();
    let laenge = a.dist(b);
    if laenge < 1e-6 {
        return out;
    }
    for w in &g.waende {
        if let Some((s, u)) = kreuzung(w, a, b) {
            wandlinien(w, s, u, &mut out.linien);
        }
    }
    for d in &g.decken {
        deckenlinien(d, a, b, &mut out.linien);
    }
    for r in &g.raeume {
        let (Some(id), Some(z)) = (r.abschnitt, hoehe_im_raum(g, r.ebene)) else {
            continue;
        };
        for (von, bis) in formen::strecken(&formen::aus(&r.punkte), a, b) {
            out.marken.push(((von + bis) * 0.5, z, id));
        }
    }
    out
}

/// Halbe Raumhöhe aus einem Bauteil des Geschosses. Ein Geschoss mit einem
/// Abschnitt hat immer eine Decke oder einen Boden in der Grenze, außer der
/// Abschnitt läuft nach oben und unten weiter.
fn hoehe_im_raum(g: &Grenzen, ebene: usize) -> Option<f64> {
    if let Some(w) = g.waende.iter().find(|w| w.ebene == ebene) {
        return Some(w.z + w.licht * 0.5);
    }
    let boden = g.decken.iter().find(|d| d.ebene == ebene).map(|d| d.oben);
    let decke = g
        .decken
        .iter()
        .find(|d| d.ebene == ebene + 1)
        .map(|d| d.unten);
    match (boden, decke) {
        (Some(u), Some(o)) => Some((u + o) * 0.5),
        (Some(u), None) => Some(u + 1.2),
        (None, Some(o)) => Some(o - 1.2),
        (None, None) => None,
    }
}

/// Station auf der Schnittlinie und Station auf dem Wandstück.
fn kreuzung(w: &Wandteil, a: Pt, b: Pt) -> Option<(f64, f64)> {
    let (r, s) = (b - a, w.b - w.a);
    let det = r.x * s.y - r.y * s.x;
    if det.abs() < 1e-9 {
        return None;
    }
    let d = w.a - a;
    let t = (d.x * s.y - d.y * s.x) / det;
    let q = (d.x * r.y - d.y * r.x) / det;
    // Halb offen: Am Knoten zweier Wandstücke zählt nur eines.
    ((0. ..=1.).contains(&t) && (0. ..1.).contains(&q)).then(|| (t * a.dist(b), q * w.laenge()))
}

fn wandlinien(w: &Wandteil, s: f64, u: f64, out: &mut Vec<Schnittlinie>) {
    let mut linie = |von: f64, bis: f64, offen: bool| {
        if bis - von > 1e-6 {
            out.push(Schnittlinie {
                von: [s, w.z + von],
                bis: [s, w.z + bis],
                offen,
                paar: w.paar,
            });
        }
    };
    let mut hier: Vec<(f64, f64)> = w
        .oeffnungen
        .iter()
        .filter(|o| o.von <= u && u <= o.bis)
        .map(|o| (o.unten, o.oben))
        .collect();
    hier.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut z = 0_f64;
    for (unten, oben) in hier {
        linie(z, unten, false);
        linie(unten.max(z), oben, true);
        z = z.max(oben);
    }
    linie(z, w.hoehe, false);
    linie(w.hoehe, w.licht, true);
}

fn deckenlinien(d: &Deckenteil, a: Pt, b: Pt, out: &mut Vec<Schnittlinie>) {
    let z = d.mitte();
    let durchlass = d.durchlass();
    let zu = formen::ohne(&d.flaeche, &durchlass);
    for (f, offen) in [(&zu, false), (&durchlass, true)] {
        for (von, bis) in formen::strecken(f, a, b) {
            out.push(Schnittlinie {
                von: [von, z],
                bis: [bis, z],
                offen,
                paar: d.paar,
            });
        }
    }
}

/// Zeichnet die Grenzen in den Gebäudeschnitt. `lage` rechnet Station und
/// absolute Höhe in Blattkoordinaten um.
pub(crate) fn schnitt_zeichnen(
    b: &mut Bild,
    doc: &Doc,
    book: &Book,
    [von, bis]: [Pt; 2],
    lage: &dyn Fn([f64; 2]) -> [f32; 2],
) {
    if !book.brandschutz.sichtbar() {
        return;
    }
    let s = schnitt(&ableiten(doc, book), von, bis);
    for l in &s.linien {
        let (p, q) = (lage(l.von), lage(l.bis));
        if l.offen {
            for [p, q] in striche(p, q) {
                b.line(p, q, 2., OFFEN);
            }
        } else {
            b.line(p, q, 2.6, GRENZE);
        }
    }
    for (x, z, id) in &s.marken {
        let [x, y] = lage([*x, *z]);
        b.text(x, y, format!("BA {id}"), 11., GRENZE, true, 0);
    }
}

fn striche(p: [f32; 2], q: [f32; 2]) -> Vec<[[f32; 2]; 2]> {
    const STRICH: f32 = 5.;
    let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
    let l = dx.hypot(dy);
    if !(l > 0.01 && l < 1e5) {
        return Vec::new();
    }
    let n = (l / (2. * STRICH)).ceil() as usize;
    (0..n)
        .map(|i| {
            let von = i as f32 * 2. * STRICH / l;
            let bis = (von + STRICH / l).min(1.);
            [
                [p[0] + dx * von, p[1] + dy * von],
                [p[0] + dx * bis, p[1] + dy * bis],
            ]
        })
        .collect()
}

fn fuellung(p: &Painter, kontur: &[Pt], farbe: Color32, map: &dyn Fn(Pt) -> Pos2) {
    let mut mesh = Mesh::default();
    for t in crate::platte::dreiecke(kontur) {
        let i = mesh.vertices.len() as u32;
        for q in t {
            mesh.colored_vertex(map(q), farbe);
        }
        mesh.add_triangle(i, i + 1, i + 2);
    }
    p.add(Shape::mesh(mesh));
}
fn umrisse(p: &Painter, f: &Formen, map: &dyn Fn(Pt) -> Pos2) {
    for r in f.iter().flatten() {
        let mut ring: Vec<Pos2> = formen::punkte(r).into_iter().map(map).collect();
        if let Some(erster) = ring.first().copied() {
            ring.push(erster);
        }
        p.extend(Shape::dashed_line(
            &ring,
            Stroke::new(1.8_f32, WARNUNG),
            6.,
            4.,
        ));
    }
}
pub(super) fn marke(p: &Painter, at: Pos2, text: &str, farbe: Color32) {
    let g = p.layout_no_wrap(text.into(), FontId::proportional(10.5), WHITE);
    let r = eframe::egui::Rect::from_center_size(at, g.size() + vec2(8., 4.));
    p.rect_filled(r, 4_f32, farbe);
    p.galley(r.min + vec2(4., 2.), g, WHITE);
}

/// Beschriftung der Räume mit Abschnitt. Der volle Name steht einmal je
/// Geschoss im größten Raum, sonst genügt die Nummer.
pub(super) fn namen(book: &Book, g: &Grenzen, ebene: usize) -> Vec<(Pt, u32, String)> {
    let raeume = || g.raeume.iter().filter(move |r| r.ebene == ebene);
    raeume()
        .filter_map(|r| {
            let id = r.abschnitt?;
            let groesster = raeume()
                .filter(|x| x.abschnitt == Some(id))
                .max_by(|a, b| a.flaeche.total_cmp(&b.flaeche).then(b.key.cmp(&a.key)))?;
            let voll = book.brandschutz.abschnitte.get(&id).filter(|_| groesster.key == r.key);
            Some((r.mitte, id, voll.map_or_else(|| format!("BA {id}"), |a| a.titel())))
        })
        .collect()
}

/// Grundriss eines Geschosses.
pub(crate) fn grundriss(
    p: &Painter,
    g: &Grenzen,
    ebene: usize,
    map: &dyn Fn(Pt) -> Pos2,
) {
    for r in g.raeume.iter().filter(|r| r.ebene == ebene) {
        let Some(id) = r.abschnitt else { continue };
        fuellung(p, &r.punkte, ton(id).gamma_multiply(0.14), map);
    }
    for l in grundrisslinien(g, ebene) {
        let (a, b) = (map(l.von), map(l.bis));
        if l.oeffnung {
            p.extend(Shape::dashed_line(
                &[a, b],
                Stroke::new(3_f32, WARNUNG),
                5.,
                4.,
            ));
        } else {
            p.line_segment([a, b], Stroke::new(3.2_f32, RED));
        }
    }
    // Deckenöffnungen betreffen das Geschoss darüber und das darunter.
    for d in &g.decken {
        if d.ebene == ebene || d.ebene == ebene + 1 {
            umrisse(p, &d.offen, map);
            umrisse(p, &d.fehlt, map);
            d.einbauten.iter().for_each(|e| umrisse(p, &e.formen, map)); // BIM-47
        }
    }
    let wo = |e: usize, wand: bool| -> Option<&'static str> {
        if e == ebene {
            Some(if wand { "" } else { " unten" })
        } else {
            (e == ebene + 1 && !wand).then_some(" oben")
        }
    };
    for l in &g.luecken {
        let wand = l.art == super::luecken::Lueckenart::UeberWand;
        if let Some(lage) = wo(l.ebene, wand) {
            marke(p, map(l.ort), &format!("{}{lage}", l.kennung()), WARNUNG);
        }
    }
    for x in g.durchdringungen.iter().flatten() {
        let wand = g.waende.iter().any(|w| x.key.ends_with(&w.key));
        if let Some(lage) = wo(x.ebene, wand) {
            marke(p, map(x.ort), &format!("{}{lage}", x.kennung()), RED);
        }
    }
}

/// Bauteile, deren Nachweis abweicht, und das im Fenster gewählte Bauteil.
/// Offene Angaben stehen nur in der Liste, sonst wäre der Plan voller Marken.
fn befundmarken(
    p: &Painter,
    befunde: &[super::eigenschaften::Befund],
    ebene: usize,
    gewaehlt: Option<&str>,
    map: &dyn Fn(Pt) -> Pos2,
) {
    for b in befunde.iter().filter(|b| b.ebene == ebene) {
        let ort = map(b.ort);
        if gewaehlt == Some(b.bauteil.key.as_str()) {
            p.circle_stroke(ort, 13_f32, Stroke::new(2.5_f32, TEAL));
        }
        if b.abweichend() > 0 {
            marke(p, ort + vec2(0., -20.), "Nachweis weicht ab", RED);
        }
    }
}

impl Plan {
    /// Über den Bauteilen, unter Auswahl und Griffen.
    /// Nach Treppen und Einbauten, damit nichts die Namen verdeckt.
    pub(crate) fn brandschutz_namen(&self, p: &Painter, o: Pos2, scale: f32) {
        if !self.book.brandschutz.sichtbar() {
            return;
        }
        let Ok(a) = self.brandschutz_stand() else { return };
        for (mitte, id, titel) in namen(&self.book, &a.grenzen, self.book.index()) {
            // Unter dem Raumstempel, der auf dem Mittelpunkt sitzt.
            let ort = o + vec2(mitte.x as f32, mitte.y as f32) * scale + vec2(0., 34.);
            p.text(ort, Align2::CENTER_CENTER, titel, FontId::proportional(11.), ton(id));
        }
    }
    pub(crate) fn brandschutz_zeichnen(&self, p: &Painter, o: Pos2, scale: f32) {
        let map = |q: Pt| o + vec2(q.x as f32, q.y as f32) * scale;
        if self.brandschutz.fenster {
            self.fluchtweg_zeichnen(p, &map); // BRA-03
        }
        if !self.book.brandschutz.sichtbar() {
            return;
        }
        if let Ok(a) = self.brandschutz_stand() {
            grundriss(p, &a.grenzen, self.book.index(), &map);
            let gewaehlt = self.brandschutz.bauteil.as_deref();
            befundmarken(p, &a.befunde, self.book.index(), gewaehlt, &map);
            if self.brandschutz.abschottungen_offen() {
                self.brandschutz
                    .schott
                    .zeichnen(p, &a.stellen, self.book.index(), &map); // BRA-04
            }
        }
    }
}
