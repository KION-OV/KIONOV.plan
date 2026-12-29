//! Verlegeraster, Teilung in Kreise und Rohrschleife.
//!
//! Die belegbare Fläche füllen quadratische Felder mit der doppelten Weite des
//! Verlegeabstands. Benachbarte Felder verbindet ein Baum. Das Rohr läuft
//! einmal um diesen Baum herum. So entsteht aus N Feldern ein geschlossener
//! Zug der Länge 4 · N · VA, Vor- und Rücklauf liegen nebeneinander und kein
//! Rohr kreuzt ein anderes.
use super::*;
use crate::ausbau::geometrie::{raender, Flaeche, Shape};
use std::collections::{BTreeMap, BTreeSet};

/// Spiel in m, um das ein Feld über den Rand ragen darf. Es gleicht Rundung
/// und die Dicke der gezeichneten Fuge aus.
const SPIEL: f64 = 1e-3;
/// Höchste Zahl geprüfter Rasterlagen je Richtung.
const LAGEN: usize = 8;
/// Kleinere Restflächen in m² bleiben ohne Rohr, wenn es größere gibt.
pub(super) const KLEINSTE: f64 = 0.5;

type Feld = (i32, i32);

/// Zusammenhängende Felder in einem gedrehten Raster.
#[derive(Clone, Debug)]
pub(super) struct Belegung {
    ursprung: Pt,
    /// Richtung der Spalten und der Reihen.
    u: Pt,
    v: Pt,
    pub abstand: f64,
    pub felder: BTreeSet<Feld>,
}

/// Richtung einer Kante, einheitlich nach rechts oder unten.
pub(super) fn richtung(a: Pt, b: Pt) -> Pt {
    let l = a.dist(b).max(1e-12);
    let u = (b - a) * l.recip();
    if u.x < -1e-9 || (u.x.abs() <= 1e-9 && u.y < 0.) { u * -1. } else { u }
}
fn skalar(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}

/// Trifft die Strecke das Innere des Rechtecks um den Nullpunkt?
fn trifft(a: Pt, b: Pt, halb: f64) -> bool {
    let d = b - a;
    let (mut t0, mut t1) = (0_f64, 1_f64);
    for (p, q) in [(-d.x, a.x + halb), (d.x, halb - a.x), (-d.y, a.y + halb), (d.y, halb - a.y)] {
        if p.abs() < 1e-12 {
            if q <= 0. {
                return false;
            }
        } else if p < 0. {
            t0 = t0.max(q / p);
        } else {
            t1 = t1.min(q / p);
        }
    }
    t0 < t1
}
/// Liegt der Punkt in der Fläche? Löcher zählen über die Randwechsel.
pub(super) fn enthalten(kanten: &[(Pt, Pt)], p: Pt) -> bool {
    let quert = |(a, b): &&(Pt, Pt)| (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x);
    kanten.iter().filter(quert).count() % 2 == 1
}

/// Rasterlagen einer Richtung: zuerst mittig, dann bündig mit den Ecken.
fn lagen(werte: impl Iterator<Item = f64> + Clone, weite: f64) -> Vec<f64> {
    let (lo, hi) = werte.clone().fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(v), b.max(v)));
    let n = ((hi - lo + SPIEL) / weite).floor().max(1.);
    let mitte = lo + (hi - lo - n * weite) * 0.5;
    let mut out = vec![mitte];
    for v in werte {
        let rest = (v - mitte).rem_euclid(weite);
        let neu = |o: &f64| {
            let d = ((*o - mitte).rem_euclid(weite) - rest).abs();
            d.min(weite - d) > SPIEL
        };
        if out.len() < LAGEN && out.iter().all(neu) {
            out.push(mitte + rest);
        }
    }
    out
}

/// Legt das Raster so in die Teilfläche, dass die meisten Felder ganz
/// hineinpassen. Liefert jede zusammenhängende Gruppe für sich.
pub(super) fn belegen(teil: &Shape, u: Pt, abstand: f64) -> Vec<Belegung> {
    let v = Pt::new(-u.y, u.x);
    let flaeche: Flaeche = vec![teil.clone()];
    let dreh = |p: Pt| Pt::new(skalar(p, u), skalar(p, v));
    let kanten: Vec<(Pt, Pt)> = raender(&flaeche).into_iter().map(|(a, b)| (dreh(a), dreh(b))).collect();
    if kanten.is_empty() {
        return Vec::new();
    }
    let weite = 2. * abstand;
    let xs = lagen(kanten.iter().map(|k| k.0.x), weite);
    let ys = lagen(kanten.iter().map(|k| k.0.y), weite);
    let grenze = |f: fn(&(Pt, Pt)) -> f64| {
        kanten.iter().map(f).fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(v), b.max(v)))
    };
    let (x, y) = (grenze(|k| k.0.x), grenze(|k| k.0.y));
    let mut beste: Option<(Pt, BTreeSet<Feld>)> = None;
    for ox in &xs {
        for oy in &ys {
            let nummer = |v: f64, o: f64| ((v - o) / weite).floor() as i32;
            let mut felder = BTreeSet::new();
            for i in nummer(x.0, *ox)..=nummer(x.1, *ox) {
                for j in nummer(y.0, *oy)..=nummer(y.1, *oy) {
                    let m = Pt::new(ox + (f64::from(i) + 0.5) * weite, oy + (f64::from(j) + 0.5) * weite);
                    let frei = enthalten(&kanten, m) && !kanten.iter().any(|k| trifft(k.0 - m, k.1 - m, abstand - SPIEL));
                    if frei {
                        felder.insert((i, j));
                    }
                }
            }
            if beste.as_ref().is_none_or(|b| felder.len() > b.1.len()) {
                beste = Some((Pt::new(*ox, *oy), felder));
            }
        }
    }
    let Some((o, felder)) = beste else { return Vec::new() };
    let ursprung = u * o.x + v * o.y;
    gruppen(&felder).into_iter().map(|felder| Belegung { ursprung, u, v, abstand, felder }).collect()
}

fn nachbarn((i, j): Feld) -> [Feld; 4] {
    [(i + 1, j), (i - 1, j), (i, j + 1), (i, j - 1)]
}
/// Zusammenhängende Gruppen, die größte zuerst.
fn gruppen(felder: &BTreeSet<Feld>) -> Vec<BTreeSet<Feld>> {
    let mut rest = felder.clone();
    let mut out: Vec<BTreeSet<Feld>> = Vec::new();
    while let Some(start) = rest.pop_first() {
        let mut gruppe = BTreeSet::from([start]);
        let mut offen = vec![start];
        while let Some(f) = offen.pop() {
            for n in nachbarn(f) {
                if rest.remove(&n) {
                    gruppe.insert(n);
                    offen.push(n);
                }
            }
        }
        out.push(gruppe);
    }
    out.sort_by_key(|g| std::cmp::Reverse(g.len()));
    out
}

/// Vereinigungsbaum mit Pfadverkürzung.
struct Baum(Vec<usize>);
impl Baum {
    fn wurzel(&mut self, mut i: usize) -> usize {
        while self.0[i] != i {
            self.0[i] = self.0[self.0[i]];
            i = self.0[i];
        }
        i
    }
    /// Falsch, wenn beide schon verbunden waren.
    fn verbinde(&mut self, a: usize, b: usize) -> bool {
        let (a, b) = (self.wurzel(a), self.wurzel(b));
        self.0[a] = b;
        a != b
    }
}

impl Belegung {
    /// Belegte Fläche in m².
    pub fn flaeche(&self) -> f64 {
        self.felder.len() as f64 * 4. * self.abstand * self.abstand
    }
    /// Rohrlänge im Raum ohne Anbindung in m.
    pub fn laenge(&self) -> f64 {
        self.felder.len() as f64 * 4. * self.abstand
    }
    /// Mitte des Felds, das dem Schwerpunkt am nächsten liegt.
    pub fn mitte(&self) -> Pt {
        let n = self.felder.len().max(1) as f64;
        let (x, y) = self.felder.iter().fold((0., 0.), |(x, y), f| (x + f64::from(f.0), y + f64::from(f.1)));
        let ab = |f: &Feld| (f64::from(f.0) - x / n).hypot(f64::from(f.1) - y / n);
        let f = self.felder.iter().min_by(|a, b| ab(a).total_cmp(&ab(b))).copied().unwrap_or_default();
        let t = |k: i32| (f64::from(k) + 0.5) * 2. * self.abstand;
        self.ursprung + self.u * t(f.0) + self.v * t(f.1)
    }
    fn mit(&self, felder: BTreeSet<Feld>) -> Self {
        Self { felder, ..self.clone() }
    }

    /// Teilt die Felder quer zur längsten Raumkante in `k` zusammenhängende
    /// Gruppen. Die größte Gruppe wird dabei so klein wie möglich.
    pub fn teilen(&self, k: usize) -> Vec<Self> {
        if k < 2 {
            return vec![self.clone()];
        }
        let mut spalten: BTreeMap<i32, Vec<Feld>> = BTreeMap::new();
        for f in &self.felder {
            spalten.entry(f.0).or_default().push(*f);
        }
        let spalten: Vec<Vec<Feld>> = spalten.into_values().collect();
        match streifen(&spalten, k) {
            Some(grenzen) => grenzen
                .windows(2)
                .map(|g| self.mit(spalten[g[0]..g[1]].iter().flatten().copied().collect()))
                .collect(),
            None => self.halbieren(k),
        }
    }
    /// Rückfall für verwinkelte Flächen: immer wieder die größte Gruppe an der
    /// mittleren Spalte oder Reihe trennen.
    fn halbieren(&self, k: usize) -> Vec<Self> {
        let mut out = vec![self.felder.clone()];
        while out.len() < k {
            out.sort_by_key(|g| std::cmp::Reverse(g.len()));
            let g = out.remove(0);
            let breite = |f: fn(&Feld) -> i32| {
                let (lo, hi) = g.iter().map(f).fold((i32::MAX, i32::MIN), |(a, b), v| (a.min(v), b.max(v)));
                hi - lo
            };
            let achse: fn(&Feld) -> i32 = if breite(|f| f.0) >= breite(|f| f.1) { |f| f.0 } else { |f| f.1 };
            let mut werte: Vec<i32> = g.iter().map(achse).collect();
            werte.sort_unstable();
            let mitte = werte[werte.len() / 2];
            let (a, b): (BTreeSet<Feld>, BTreeSet<Feld>) = g.iter().copied().partition(|f| achse(f) < mitte);
            if a.is_empty() || b.is_empty() {
                out.push(g);
                break;
            }
            out.extend(gruppen(&a));
            out.extend(gruppen(&b));
        }
        out.into_iter().map(|g| self.mit(g)).collect()
    }

    /// Geschlossene Rohrschleife um den Baum. Der erste Punkt steht am Ende
    /// noch einmal. Jeder Abschnitt ist genau einen Verlegeabstand lang.
    pub fn schleife(&self) -> Vec<Pt> {
        let felder: Vec<Feld> = self.felder.iter().copied().collect();
        let Some(start) = felder.first().copied() else { return Vec::new() };
        let nummer: BTreeMap<Feld, usize> = felder.iter().enumerate().map(|(i, f)| (*f, i)).collect();
        // Erst alle Verbindungen in der langen Richtung, dann quer. So laufen
        // die Rohre lange gerade.
        let mut baum = Baum((0..felder.len()).collect());
        let mut verbunden: BTreeSet<(Feld, bool)> = BTreeSet::new();
        for laengs in [true, false] {
            for (i, f) in felder.iter().enumerate() {
                let n = if laengs { (f.0 + 1, f.1) } else { (f.0, f.1 + 1) };
                if nummer.get(&n).is_some_and(|j| baum.verbinde(i, *j)) {
                    verbunden.insert((*f, laengs));
                }
            }
        }
        // Viertel eines Felds in halben Schritten. Jedes hat genau zwei
        // Nachbarn auf der Schleife.
        let weiter = |(x, y): Feld| -> [Feld; 2] {
            let f = (x.div_euclid(2), y.div_euclid(2));
            let (rechts, unten) = (x.rem_euclid(2) == 1, y.rem_euclid(2) == 1);
            let quer = if rechts { verbunden.contains(&(f, true)) } else { verbunden.contains(&((f.0 - 1, f.1), true)) };
            let hoch = if unten { verbunden.contains(&(f, false)) } else { verbunden.contains(&((f.0, f.1 - 1), false)) };
            // Die Schleife läuft um den Baum herum. Eine Verbindung zur Seite
            // ersetzt die senkrechte Kante im eigenen Feld, eine Verbindung
            // nach oben oder unten die waagrechte.
            [
                if quer { (if rechts { x + 1 } else { x - 1 }, y) } else { (x, if unten { y - 1 } else { y + 1 }) },
                if hoch { (x, if unten { y + 1 } else { y - 1 }) } else { (if rechts { x - 1 } else { x + 1 }, y) },
            ]
        };
        let ort = |(x, y): Feld| {
            let t = |k: i32| (f64::from(k) + 0.5) * self.abstand;
            self.ursprung + self.u * t(x) + self.v * t(y)
        };
        let anfang = (start.0 * 2, start.1 * 2);
        let (mut vorher, mut jetzt) = (anfang, weiter(anfang)[0]);
        let mut out = vec![ort(anfang)];
        while jetzt != anfang && out.len() <= 4 * felder.len() {
            out.push(ort(jetzt));
            let [a, b] = weiter(jetzt);
            let naechster = if a == vorher { b } else { a };
            vorher = jetzt;
            jetzt = naechster;
        }
        out.push(out[0]);
        out
    }
}

/// Grenzen von `k` Spaltengruppen mit kleinster größter Gruppe. Jede Gruppe
/// hängt zusammen. `None`, wenn es keine solche Teilung gibt.
fn streifen(spalten: &[Vec<Feld>], k: usize) -> Option<Vec<usize>> {
    let n = spalten.len();
    if k > n {
        return None;
    }
    // Größe der Gruppe von Spalte a bis vor b, sonst unendlich.
    const NIE: usize = usize::MAX;
    let mut groesse = vec![vec![NIE; n + 1]; n];
    for a in 0..n {
        let mut felder: Vec<Feld> = Vec::new();
        let mut nummer: BTreeMap<Feld, usize> = BTreeMap::new();
        let (mut baum, mut teile) = (Baum(Vec::new()), 0usize);
        for b in a..n {
            for f in &spalten[b] {
                let i = felder.len();
                felder.push(*f);
                nummer.insert(*f, i);
                baum.0.push(i);
                teile += 1;
                for m in nachbarn(*f) {
                    if nummer.get(&m).is_some_and(|j| baum.verbinde(i, *j)) {
                        teile -= 1;
                    }
                }
            }
            if teile == 1 {
                groesse[a][b + 1] = felder.len();
            }
        }
    }
    // beste[t][b]: kleinste größte Gruppe, wenn t Gruppen bis vor b reichen.
    let mut beste = vec![vec![(NIE, 0usize); n + 1]; k + 1];
    beste[0][0] = (0, 0);
    for t in 1..=k {
        for b in 1..=n {
            for a in 0..b {
                let (vor, g) = (beste[t - 1][a].0, groesse[a][b]);
                if vor != NIE && g != NIE && vor.max(g) < beste[t][b].0 {
                    beste[t][b] = (vor.max(g), a);
                }
            }
        }
    }
    if beste[k][n].0 == NIE {
        return None;
    }
    let mut grenzen = vec![n];
    let mut b = n;
    for t in (1..=k).rev() {
        b = beste[t][b].1;
        grenzen.push(b);
    }
    grenzen.reverse();
    Some(grenzen)
}

/// Lässt Zwischenpunkte auf geraden Strecken weg.
pub(super) fn geglaettet(p: &[Pt]) -> Vec<Pt> {
    let mut out: Vec<Pt> = Vec::with_capacity(p.len());
    for q in p {
        if out.last().is_some_and(|l| l.dist(*q) < 1e-9) {
            continue;
        }
        while let [.., a, b] = out[..] {
            let (d, e) = (b - a, *q - b);
            let gerade = (d.x * e.y - d.y * e.x).abs() < 1e-9 * d.x.hypot(d.y).max(1e-9) && skalar(d, e) > 0.;
            if !gerade {
                break;
            }
            out.pop();
        }
        out.push(*q);
    }
    out
}
pub(super) fn laenge(p: &[Pt]) -> f64 {
    p.windows(2).map(|w| w[0].dist(w[1])).sum()
}
