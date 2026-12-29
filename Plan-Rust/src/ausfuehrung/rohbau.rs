//! Rohbaukanten der Wände im Grundriss. Maßgebend ist die Tragschicht. Putz und
//! Dämmung liegen davor und stehen im Aufbau, siehe [`super::kennung`].
//!
//! Alle Lagen kommen aus dem Wandmodell [`crate::schichten`], auch bei Bogen,
//! veränderlicher Dicke und schräger Laibung. Eine Wand ohne festgelegten Aufbau
//! gilt über ihre ganze Dicke und hat keinen Baustoff.
use super::schraffur::Baustoff;
use crate::ausbau::geometrie::{abziehen, aus_kontur, vereinigen, Flaeche};
use crate::detail::{Book, Spec};
use crate::kern::{Doc, Item, Kind, Pt};
use crate::schichten::{Lage, Stueck};
use std::collections::BTreeMap;

const EPS: f64 = 1e-6;
/// Dickster Putz, den ein T-Stoß bis zum Kern der durchgehenden Wand überbrückt.
const PUTZ: f64 = 0.12;

pub(super) fn dot(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}
pub(super) fn cross(a: Pt, b: Pt) -> f64 {
    a.x * b.y - a.y * b.x
}

/// Schicht einer Wand im Grundriss, mit ausgesparten Öffnungen.
#[derive(Clone, Debug)]
pub(crate) struct Schichtflaeche {
    pub lage: Lage,
    pub stoff: Option<Baustoff>,
    pub flaeche: Flaeche,
}
#[derive(Clone, Debug)]
pub(crate) struct Rohwand {
    pub id: u32,
    /// Zeichenachse.
    pub a: Pt,
    pub b: Pt,
    /// Richtung der Achse und quer dazu, von außen nach innen.
    pub u: Pt,
    pub v: Pt,
    /// Dicke mit allen Schichten.
    pub dicke: f64,
    /// Rohbaukanten quer zur Achse als Abstand in Richtung `v`: außen, innen.
    pub quer: [f64; 2],
    /// Anfang und Ende des Kerns entlang `u`, je an der äußeren und der inneren
    /// Kante. Nur bei gerader Wand.
    pub laengs: [[f64; 2]; 2],
    /// Baustoff des Kerns. `None` ohne festgelegten Aufbau.
    pub stoff: Option<Baustoff>,
    /// Ist der Aufbau festgelegt?
    pub belegt: bool,
    /// Glastrennwand.
    pub glas: bool,
    /// Stich eines Bogens, null bei gerader Wand.
    pub stich: f64,
    /// Kern mit ausgesparten Öffnungen.
    pub kern: Flaeche,
    /// Kern ohne Öffnungen.
    pub voll: Flaeche,
    /// Alle übrigen Schichten.
    pub schichten: Vec<Schichtflaeche>,
}
impl Rohwand {
    /// Dicke des Rohbaus.
    pub fn kerndicke(&self) -> f64 {
        self.quer[1] - self.quer[0]
    }
    pub fn gerade(&self) -> bool {
        self.stich.abs() < EPS
    }
    /// Punkt auf der Wand: `x` entlang der Achse, `q` quer dazu.
    pub fn ort(&self, x: f64, q: f64) -> Pt {
        self.a + self.u * x + self.v * q
    }
}

/// Alle Wände eines Geschosses.
#[derive(Clone, Debug, Default)]
pub(crate) struct Rohbau {
    pub waende: Vec<Rohwand>,
}
impl Rohbau {
    /// `doc` ist der Grundriss des Geschosses.
    pub fn lesen(doc: &Doc, book: &Book) -> Self {
        let modell = crate::schichten::modell(doc, book);
        let mut waende = Vec::new();
        for w in doc.items.iter().filter(|w| w.kind == Kind::Wall) {
            let Some(m) = modell.get(&w.id) else { continue };
            let form = crate::baukoerper::wandform::schichtung::plan(book, doc, w.id, &m.teile);
            waende.push(wand(book, w, form.as_deref().unwrap_or(&m.teile)));
        }
        verlaengern(&mut waende);
        let kern = sammeln(waende.iter().map(|w| &w.voll));
        for w in &mut waende {
            for s in w.schichten.iter_mut().filter(|s| s.lage != Lage::Daemmung) {
                s.flaeche = abziehen(&s.flaeche, &kern);
            }
        }
        Self { waende }
    }
    pub fn wand(&self, id: u32) -> Option<&Rohwand> {
        self.waende.iter().find(|w| w.id == id)
    }
    /// Zusammenhängender Rohbau aller Wände. `voll` schließt die Öffnungen.
    pub fn umriss(&self, voll: bool) -> Flaeche {
        sammeln(self.waende.iter().filter(|w| !w.glas).map(|w| if voll { &w.voll } else { &w.kern }))
    }
    /// Kern je Baustoff, über Wandstöße zusammengefasst.
    pub fn je_stoff(&self) -> BTreeMap<Option<Baustoff>, Flaeche> {
        let mut out = BTreeMap::<Option<Baustoff>, Vec<&Flaeche>>::new();
        for w in self.waende.iter().filter(|w| !w.glas) {
            out.entry(w.stoff).or_default().push(&w.kern);
        }
        out.into_iter().map(|(s, f)| (s, sammeln(f.into_iter()))).collect()
    }
    /// Wände, deren Aufbau noch fehlt.
    pub fn offen(&self) -> Vec<u32> {
        self.waende.iter().filter(|w| !w.belegt).map(|w| w.id).collect()
    }
}

/// Vereinigt viele Flächen in einem Schritt.
pub(crate) fn sammeln<'a>(f: impl Iterator<Item = &'a Flaeche>) -> Flaeche {
    let alle: Flaeche = f.flatten().cloned().collect();
    ohne_spalt(vereinigen(&alle, &Vec::new()))
}
/// Schließt Spalte unter einem Millimeter Weite. Sie entstehen, wo zwei Wände
/// an der Gehrung nicht auf den letzten Bruchteil genau zusammentreffen, und
/// stünden sonst als schräger Strich in der Ecke.
pub(crate) fn ohne_spalt(mut f: Flaeche) -> Flaeche {
    const WEITE: f64 = 0.001;
    let weg = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
    let gerichtet = |r: &[[f64; 2]]| {
        let o = r[0];
        let ecke = |i: usize| [r[i % r.len()][0] - o[0], r[i % r.len()][1] - o[1]];
        (0..r.len()).map(|i| ecke(i)[0] * ecke(i + 1)[1] - ecke(i + 1)[0] * ecke(i)[1]).sum::<f64>() * 0.5
    };
    let inhalt = |r: &[[f64; 2]]| gerichtet(r).abs();
    // Läuft ein Umriss durch den Spalt nach innen, um den Raum herum und durch
    // denselben Spalt zurück, sind es in Wahrheit zwei Ringe.
    let trennen = |r: &[[f64; 2]], aussen: bool| {
        let n = r.len();
        (0..n).flat_map(|i| (i + 2..n).map(move |j| (i, j))).find_map(|(i, j)| {
            let gleich = weg(r[i], r[i + 1]) > 4. * WEITE && weg(r[i], r[(j + 1) % n]) < WEITE && weg(r[i + 1], r[j]) < WEITE;
            if !gleich {
                return None;
            }
            let a = r[i + 1..j].to_vec();
            let b: Vec<[f64; 2]> = (j + 1..i + 1 + n).map(|k| r[k % n]).skip(1).collect();
            let ganz = a.len() > 2 && b.len() > 2 && (gerichtet(&a) * gerichtet(&b) < 0.) == aussen;
            ganz.then(|| if inhalt(&a) > inhalt(&b) { [a, b] } else { [b, a] })
        })
    };
    for teil in &mut f {
        let mut nr = 0;
        while nr < teil.len() {
            match trennen(&teil[nr], nr == 0) {
                Some([gross, klein]) => {
                    teil[nr] = gross;
                    teil.push(klein);
                }
                None => nr += 1,
            }
        }
        for r in teil.iter_mut() {
            let mut i = 0;
            while i < r.len() {
                // Hin und zurück über höchstens drei Punkte.
                let spitze = (2..=4).find(|&n| {
                    let ab: Vec<[f64; 2]> = (0..=n).map(|k| r[(i + k) % r.len()]).collect();
                    let laenge: f64 = ab.windows(2).map(|p| weg(p[0], p[1])).sum();
                    r.len() >= n + 3 && weg(ab[0], ab[n]) < WEITE && laenge > 4. * WEITE && inhalt(&ab) < laenge * WEITE * 0.5
                });
                match spitze {
                    Some(n) => {
                        r.rotate_left(i);
                        r.drain(1..=n);
                        i = 0;
                    }
                    None => i += 1,
                }
            }
        }
        let mut nr = 0;
        teil.retain(|r| {
            nr += 1;
            let umfang: f64 = (0..r.len()).map(|i| weg(r[i], r[(i + 1) % r.len()])).sum();
            nr == 1 || inhalt(r) > umfang * WEITE * 0.5
        });
    }
    f
}
fn stuecke<'a>(t: impl Iterator<Item = &'a Stueck>) -> Flaeche {
    let alle: Flaeche = t.flat_map(|t| aus_kontur(&t.polygon)).collect();
    vereinigen(&alle, &Vec::new())
}

/// Aufbau der Wand, sofern er zu ihrer Dicke passt.
pub(super) fn aufbau<'a>(book: &'a Book, w: &Item) -> Option<&'a Spec> {
    if book.glaswaende.zu(w.id).is_some() {
        return None;
    }
    book.walls.get(&w.id).filter(|s| (f64::from(s.total()) - w.thick * 1000.).abs() < 0.05 && s.range().is_ok())
}
/// Baustoff der Schicht `i` eines Wandaufbaus: 0 außen, 1 Dämmung, 2 Kern, 3 innen.
pub(super) fn schichtstoff(s: &Spec, i: usize) -> Option<Baustoff> {
    match i {
        2 => Some(Baustoff::kern(s.material())),
        1 => s.layer_material(1).and_then(|m| Baustoff::aus_name(&m.name)).or(Some(Baustoff::DaemmungWeich)),
        _ => Some(Baustoff::Putz),
    }
}

fn wand(book: &Book, w: &Item, teile: &[Stueck]) -> Rohwand {
    let len = w.a.dist(w.b).max(EPS);
    let u = (w.b - w.a) * len.recip();
    let v = Pt::new(-u.y, u.x);
    let halb = w.thick * 0.5;
    let spec = aufbau(book, w);
    let glas = book.glaswaende.zu(w.id).is_some();
    let quer = spec.map_or([-halb, halb], |s| {
        let d = f64::from(s.outside + s.insulation) / 1000. - halb;
        [d, d + f64::from(s.core) / 1000.]
    });
    let stich = book.volumes.forms.0.get(&w.id).map_or(0., |f| f.bow);
    let traegt = |t: &&Stueck| match spec {
        Some(_) => t.lage == Lage::Kern,
        None => {
            let schicht = matches!(t.lage, Lage::Aussen | Lage::Daemmung | Lage::Kern | Lage::Innen | Lage::Massiv);
            !t.laibung && (schicht || matches!(t.lage, Lage::Glas | Lage::Profil))
        }
    };
    let kern = stuecke(teile.iter().filter(|t| t.im_plan).filter(traegt));
    // Anfang und Ende je Kante aus allen Teilen, auch über und unter Öffnungen.
    let mut laengs = [[f64::INFINITY, f64::NEG_INFINITY]; 2];
    for t in teile.iter().filter(traegt) {
        for p in t.polygon {
            let (x, q) = (dot(p - w.a, u), dot(p - w.a, v));
            for (l, kante) in laengs.iter_mut().zip(quer) {
                if (q - kante).abs() < 1e-5 {
                    *l = [l[0].min(x), l[1].max(x)];
                }
            }
        }
    }
    for l in &mut laengs {
        if !(l[0].is_finite() && l[1].is_finite()) {
            *l = [0., len];
        }
    }
    let mut voll = stuecke(teile.iter().filter(traegt));
    if stich.abs() < EPS {
        let p = |i: usize, e: usize| w.a + u * laengs[i][e] + v * quer[i];
        voll = vereinigen(&voll, &aus_kontur(&[p(0, 0), p(0, 1), p(1, 1), p(1, 0)]));
    }
    let mut schichten = Vec::new();
    if let Some(s) = spec {
        for (lage, i) in [(Lage::Aussen, 0), (Lage::Daemmung, 1), (Lage::Innen, 3)] {
            let flaeche = stuecke(teile.iter().filter(|t| t.im_plan && t.lage == lage));
            if !flaeche.is_empty() {
                schichten.push(Schichtflaeche { lage, stoff: schichtstoff(s, i), flaeche });
            }
        }
    }
    Rohwand {
        id: w.id,
        a: w.a,
        b: w.b,
        u,
        v,
        dicke: w.thick,
        quer,
        laengs,
        stoff: spec.and_then(|s| schichtstoff(s, 2)),
        belegt: spec.is_some() || glas,
        glas,
        stich,
        kern,
        voll,
        schichten,
    }
}

/// Führt den Kern einer anstoßenden Wand durch den Putz der durchgehenden Wand
/// bis an deren Kern. So steht es im Rohbau, und so wird es gemessen.
fn verlaengern(waende: &mut [Rohwand]) {
    let mut neu = Vec::new();
    for (i, w) in waende.iter().enumerate().filter(|(_, w)| w.gerade() && !w.glas) {
        for ende in 0..2 {
            let richtung = if ende == 0 { -1. } else { 1. };
            let ecken = [w.ort(w.laengs[0][ende], w.quer[0]), w.ort(w.laengs[1][ende], w.quer[1])];
            let mut best: Option<[f64; 2]> = None;
            for (_, n) in waende.iter().enumerate().filter(|(k, n)| *k != i && n.gerade() && !n.glas) {
                let steil = dot(w.u, n.v) * richtung;
                if steil.abs() < 0.17 {
                    continue;
                }
                // Getroffen wird die zugewandte Kernkante der anderen Wand.
                let kante = usize::from(steil < 0.);
                let weg = ecken.map(|p| (n.quer[kante] - dot(p - n.a, n.v)) / steil);
                let trifft = |k: usize| {
                    let x = dot(ecken[k] + w.u * (richtung * weg[k]) - n.a, n.u);
                    x > n.laengs[kante][0] - EPS && x < n.laengs[kante][1] + EPS
                };
                if weg.iter().all(|w| (-EPS..=PUTZ).contains(w))
                    && weg.iter().any(|w| *w > EPS)
                    && (trifft(0) || trifft(1))
                    && best.is_none_or(|b| weg[0] + weg[1] < b[0] + b[1])
                {
                    best = Some(weg);
                }
            }
            if let Some(weg) = best {
                neu.push((i, ende, ecken, weg.map(|w| w * richtung)));
            }
        }
    }
    for (i, ende, ecken, weg) in neu {
        let w = &mut waende[i];
        let u = w.u;
        let stueck = aus_kontur(&[ecken[0], ecken[1], ecken[1] + u * weg[1], ecken[0] + u * weg[0]]);
        w.kern = vereinigen(&w.kern, &stueck);
        w.voll = vereinigen(&w.voll, &stueck);
        for k in 0..2 {
            w.laengs[k][ende] += weg[k];
        }
    }
}

/// Liegen zwei Richtungen auf etwa ein Hundertstel Grad gleich?
pub(super) fn parallel(a: Pt, b: Pt) -> bool {
    cross(a, b).abs() < 2e-4
}
