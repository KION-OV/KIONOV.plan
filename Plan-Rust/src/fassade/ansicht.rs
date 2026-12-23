//! Darstellung der Fassaden in Grundriss, Schnitt, Ansicht und 3D. Alle
//! Ausgaben lesen dieselbe Auswertung aus [`super::raster`].
use super::geometrie::{cross, dot};
use super::raster::{berechnen, Lage};
use super::staebe::Stab;
use super::*;
use crate::ausbau::geometrie::{abziehen, aus_kontur, dreiecke, raender, strecken, Flaeche};
use crate::detail::Book;
use crate::kern::{Doc, Item, Kind, Pt};
use std::cell::RefCell;
use std::rc::Rc;

/// Schnitthöhe des Grundrisses über OK FFB.
pub(crate) const SCHNITTHOEHE: f64 = 1.0;

pub(crate) type Auswertung = Rc<R<Lage>>;

/// Alles, wovon Feld und Raster abhängen. Ändert sich nichts davon, bleibt die
/// Auswertung gültig.
struct Modell {
    items: Vec<Item>,
    house: Option<crate::gebaeude::House>,
    walls: BTreeMap<u32, crate::detail::Spec>,
    volumes: Option<crate::baukoerper::Volumes>,
}
impl Modell {
    fn passt(&self, doc: &Doc, book: &Book) -> bool {
        self.items == doc.items
            && self.house == book.house
            && self.walls == book.walls
            && self.volumes.as_ref() == Self::formen(book)
    }
    /// Baukörper wirken nur über Wandformen auf das Feld.
    fn formen(book: &Book) -> Option<&crate::baukoerper::Volumes> {
        (!book.volumes.forms.is_empty()).then_some(&book.volumes)
    }
    fn neu(doc: &Doc, book: &Book) -> Self {
        Self {
            items: doc.items.clone(),
            house: book.house.clone(),
            walls: book.walls.clone(),
            volumes: Self::formen(book).cloned(),
        }
    }
}

#[derive(Default)]
struct Speicher {
    modell: Option<Modell>,
    lagen: Vec<(Fassade, Auswertung)>,
}
thread_local! {
    /// Auswertungen zum letzten Modellstand. Der Grundriss zeichnet in jedem Bild.
    static SPEICHER: RefCell<Speicher> = RefCell::new(Speicher::default());
}

/// Wertet Fassaden zum aktuellen Modell aus und behält das Ergebnis.
fn auswerten<'a>(doc: &Doc, book: &Book, liste: impl Iterator<Item = &'a Fassade>) -> Vec<Auswertung> {
    SPEICHER.with(|s| {
        let mut s = s.borrow_mut();
        if !s.modell.as_ref().is_some_and(|m| m.passt(doc, book)) {
            s.modell = Some(Modell::neu(doc, book));
            s.lagen.clear();
        }
        if s.lagen.len() > 2 * book.fassaden.liste.len() + 32 {
            s.lagen.clear();
        }
        liste
            .map(|f| {
                if let Some((_, l)) = s.lagen.iter().find(|(g, _)| g == f) {
                    return l.clone();
                }
                let l: Auswertung = Rc::new(berechnen(doc, book, f));
                s.lagen.push((f.clone(), l.clone()));
                l
            })
            .collect()
    })
}

pub(crate) fn lage(doc: &Doc, book: &Book, f: &Fassade) -> Auswertung {
    auswerten(doc, book, std::iter::once(f)).remove(0)
}

pub(super) fn alle<'a>(doc: &Doc, book: &'a Book) -> Vec<(&'a Fassade, Auswertung)> {
    if book.fassaden.is_empty() {
        return vec![];
    }
    let lagen = auswerten(doc, book, book.fassaden.liste.values());
    book.fassaden.liste.values().zip(lagen).collect()
}

pub(crate) fn komma(v: f64, n: usize) -> String {
    crate::ausbau::ansicht::komma(v, n)
}

fn hex(c: [u8; 3]) -> u32 {
    (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32
}

fn viereck(s: &Stab) -> Flaeche {
    aus_kontur(&[Pt::new(s.x[0], s.z[0]), Pt::new(s.x[1], s.z[0]), Pt::new(s.x[1], s.z[1]), Pt::new(s.x[0], s.z[1])])
}

/// Dreiecke aller Platten und Profile mit absoluter Höhe. In der
/// Explosionsansicht rückt jedes Geschoss um `gap` nach oben. `single` zeigt
/// nur eine Ebene.
pub(crate) fn flaechen(doc: &Doc, book: &Book, gap: f64, single: Option<usize>, mut f: impl FnMut([(Pt, f64); 3], [u8; 3])) {
    for (fassade, l) in alle(doc, book) {
        let Ok(l) = &*l else { continue };
        let zeigen = |e: usize| single.is_none_or(|s| s == e);
        let d = fassade.typ.plattentiefe();
        for s in l.stuecke.iter().filter(|s| zeigen(s.ebene)) {
            koerper(&mut f, fassade, l, &s.flaeche, d, gap * s.ebene as f64, fassade.typ.stoff.rgb());
        }
        for s in l.staebe.iter().filter(|s| zeigen(s.ebene)) {
            koerper(&mut f, fassade, l, &viereck(s), s.d, gap * s.ebene as f64, PROFILFARBE);
        }
    }
}

/// Prisma quer zur Fassadenebene, Dreiecke von außen gegen den Uhrzeigersinn.
fn koerper(
    f: &mut impl FnMut([(Pt, f64); 3], [u8; 3]),
    fassade: &Fassade,
    l: &Lage,
    flaeche: &Flaeche,
    [innen, aussen]: [f64; 2],
    dz: f64,
    farbe: [u8; 3],
) {
    let p = |q: Pt, d: f64| (l.lauf.punkt(q.x, d), q.y + dz);
    // Auf der Plusseite zeigt die Außenrichtung gegen u × z.
    let plus = fassade.seite == Wandseite::Plus;
    let mut lege = |t: [(Pt, f64); 3], c: [u8; 3]| f(if plus { [t[0], t[2], t[1]] } else { t }, c);
    for t in dreiecke(flaeche) {
        lege(t.map(|q| p(q, aussen)), farbe);
        lege([p(t[0], innen), p(t[2], innen), p(t[1], innen)], farbe);
    }
    let seite = farbe.map(|c| (c as f32 * 0.84) as u8);
    for (a, b) in raender(flaeche) {
        lege([p(a, innen), p(b, innen), p(b, aussen)], seite);
        lege([p(a, innen), p(b, aussen), p(a, aussen)], seite);
    }
}

/// Geschnittenes Bauteil im Grundriss.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Band {
    pub ecken: [Pt; 4],
    pub farbe: [u8; 3],
    pub profil: bool,
}

/// Waagerechter Schnitt durch eine Fassade in der Höhe `z`.
pub(crate) fn baender(f: &Fassade, l: &Lage, z: f64) -> Vec<Band> {
    let mut out = Vec::new();
    let mut band = |x: [f64; 2], d: [f64; 2], farbe: [u8; 3], profil: bool| {
        let p = |s: f64, d: f64| l.lauf.punkt(s, d);
        out.push(Band { ecken: [p(x[0], d[0]), p(x[1], d[0]), p(x[1], d[1]), p(x[0], d[1])], farbe, profil });
    };
    for s in l.staebe.iter().filter(|s| s.z[0] <= z && s.z[1] > z) {
        band(s.x, s.d, PROFILFARBE, true);
    }
    for s in l.stuecke.iter().filter(|s| s.z[0] <= z && s.z[1] > z) {
        let von = s.x[0] - 1.;
        for (a, b) in strecken(&s.flaeche, Pt::new(von, z), Pt::new(s.x[1] + 1., z)) {
            band([von + a, von + b], f.typ.plattentiefe(), f.typ.stoff.rgb(), false);
        }
    }
    out
}

/// Alle Fassaden im Grundriss einer Ebene.
pub(crate) fn grundriss(doc: &Doc, book: &Book, ix: usize) -> Vec<Band> {
    let z = book.house.as_ref().map_or(0., |h| if ix < h.levels.len() { h.z(ix) } else { f64::NAN }) + SCHNITTHOEHE;
    let mut out = Vec::new();
    for (f, l) in alle(doc, book) {
        if let Ok(l) = &*l {
            out.extend(baender(f, l, z));
        }
    }
    out
}

/// Geschnittene Platten und Profile als Vierecke (Abstand ab A, Höhe) mit
/// Füllfarbe im Format des Schnittbilds (0xRRGGBB).
pub(crate) fn schnitt(doc: &Doc, book: &Book, a: Pt, b: Pt) -> Vec<([[f64; 2]; 4], u32)> {
    let mut out = Vec::new();
    let mut lege = |(t0, t1): (f64, f64), z: [f64; 2], c: [u8; 3]| {
        out.push(([[t0, z[0]], [t1, z[0]], [t1, z[1]], [t0, z[1]]], hex(c)));
    };
    for (f, l) in alle(doc, book) {
        let Ok(l) = &*l else { continue };
        let auf = |x: [f64; 2], d: [f64; 2]| {
            let k = [l.lauf.punkt(x[0], d[0]), l.lauf.punkt(x[1], d[0]), l.lauf.punkt(x[1], d[1]), l.lauf.punkt(x[0], d[1])];
            crate::stuetze::ansicht::durchgang(&k, a, b)
        };
        for s in &l.staebe {
            if let Some(t) = auf(s.x, s.d) {
                lege(t, s.z, PROFILFARBE);
            }
        }
        // Stelle, an der die Schnittlinie die Plattenebene kreuzt.
        let d = f.typ.plattentiefe();
        let quer = cross(l.lauf.u, b - a);
        if quer.abs() < 1e-6 * a.dist(b) {
            continue;
        }
        let x = cross(a - l.lauf.punkt(0., (d[0] + d[1]) * 0.5), b - a) / quer;
        for s in l.stuecke.iter().filter(|s| s.x[0] <= x && s.x[1] > x) {
            let Some(t) = auf(s.x, d) else { continue };
            let von = s.z[0] - 1.;
            for (u, o) in strecken(&s.flaeche, Pt::new(x, von), Pt::new(x, s.z[1] + 1.)) {
                lege(t, [von + u, von + o], f.typ.stoff.rgb());
            }
        }
    }
    out
}

/// Ein sichtbares Teil in der Gebäudeansicht: Dreiecke für die Füllung und
/// Kanten, jeweils als waagerechte Ansichtskoordinate und Höhe.
pub(crate) struct Ansichtsteil {
    pub dreiecke: Vec<[[f64; 2]; 3]>,
    pub kanten: Vec<[[f64; 2]; 2]>,
    pub farbe: u32,
}

/// Fassaden in der Ansicht. `ax` liefert die waagerechte Koordinate und die
/// Tiefe, größere Tiefe liegt näher am Betrachter. Wände vor der Fassade
/// verdecken sie.
pub(crate) fn ansicht(doc: &Doc, book: &Book, ax: impl Fn(Pt) -> (f64, f64)) -> Vec<Ansichtsteil> {
    let null = ax(Pt::new(0., 0.));
    let mut out: Vec<(f64, Ansichtsteil)> = Vec::new();
    for (f, l) in alle(doc, book) {
        let Ok(l) = &*l else { continue };
        let (n, u) = (ax(l.lauf.n), ax(l.lauf.u));
        let (blick, quer) = (n.1 - null.1, u.0 - null.0);
        if blick < 0.02 || quer.abs() < 0.02 {
            continue;
        }
        let ursprung = ax(l.lauf.ursprung);
        let tiefe = ax(l.lauf.punkt((l.lauf.von + l.lauf.bis) * 0.5, 0.)).1;
        // Verdeckende Wände im Feldmaßstab der Fassade.
        let mut davor: Flaeche = Vec::new();
        for ix in 0..book.house.as_ref().map_or(1, |h| h.levels.len()) {
            let d = book.house.as_ref().map_or(doc, |h| h.doc(doc, ix));
            let z = book.house.as_ref().map_or(0., |h| h.z(ix));
            for w in d.items.iter().filter(|w| w.kind == Kind::Wall) {
                let (p, q) = (ax(w.a), ax(w.b));
                if (p.1 + q.1) * 0.5 <= tiefe + w.thick + 0.05 || (p.0 - q.0).abs() < 0.01 {
                    continue;
                }
                let s = [(p.0 - ursprung.0) / quer, (q.0 - ursprung.0) / quer];
                let s = [s[0].min(s[1]), s[0].max(s[1])];
                if s[1] > l.lauf.von && s[0] < l.lauf.bis {
                    davor.extend(aus_kontur(&[
                        Pt::new(s[0], z),
                        Pt::new(s[1], z),
                        Pt::new(s[1], z + w.height),
                        Pt::new(s[0], z + w.height),
                    ]));
                }
            }
        }
        let mut lege = |flaeche: &Flaeche, farbe: [u8; 3]| {
            let rest = if davor.is_empty() { flaeche.clone() } else { abziehen(flaeche, &davor) };
            let p = |q: Pt| [ursprung.0 + quer * q.x, q.y];
            let teil = Ansichtsteil {
                dreiecke: dreiecke(&rest).into_iter().map(|t| t.map(p)).collect(),
                kanten: raender(&rest).into_iter().map(|(a, b)| [p(a), p(b)]).collect(),
                farbe: hex(farbe),
            };
            if !teil.dreiecke.is_empty() {
                out.push((tiefe, teil));
            }
        };
        for s in &l.stuecke {
            lege(&s.flaeche, f.typ.stoff.rgb());
        }
        if f.typ.aufbau.pfosten_riegel() {
            for s in &l.staebe {
                lege(&viereck(s), PROFILFARBE);
            }
        }
    }
    // Von hinten nach vorn. Die Reihenfolge innerhalb einer Fassade bleibt.
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out.into_iter().map(|(_, t)| t).collect()
}

/// Bezugspunkt für Kennung und Meldung im Grundriss.
pub(crate) fn anker(doc: &Doc, book: &Book, f: &Fassade) -> Option<Pt> {
    let w = book.plan(doc, f.wand).items.iter().find(|i| i.id == f.wand)?;
    let v = w.b - w.a;
    let l = dot(v, v).sqrt();
    (l > 1e-6).then(|| (w.a + w.b) * 0.5 + Pt::new(-v.y, v.x) * (f.seite.vorzeichen() * (w.thick * 0.5 + 0.35) / l))
}
