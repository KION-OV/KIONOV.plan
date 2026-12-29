//! Rechtwinkliges Raster einer Decke mit ihren Auflagern und Spannweiten.
//!
//! Die Rasterlinien liegen auf Wandachsen, Deckenrändern und Öffnungen. Dicht
//! benachbarte Linien fallen zusammen. Schräge Ränder und Wände folgen dem
//! Raster in Stufen.
use std::collections::{BTreeMap, BTreeSet};

pub(super) type P2 = [f64; 2];

/// Linien mit kleinerem Abstand in m fallen auf die wichtigere zusammen.
const FANG: f64 = 0.12;
const FEIN: f64 = 0.35;
const GROB: f64 = 0.8;
/// Beiwert K für Einfeld, Endfeld, Innenfeld nach DIN EN 1992-1-1/NA 7.4.2.
const K_FELD: [f64; 3] = [1., 1.3, 1.5];
const K_FLACH: f64 = 1.2;
const K_KRAG: f64 = 0.4;

/// Eingaben einer Decke im Grundriss in m, kN und kN/m².
#[derive(Clone, Debug, Default)]
pub(super) struct Aufgabe {
    pub umriss: Vec<P2>,
    pub loecher: Vec<Vec<P2>>,
    /// Achsen der Wände und Träger, die die Decke tragen.
    pub lager: Vec<[P2; 2]>,
    pub stuetzen: Vec<P2>,
    /// Linienlasten G und Q in kN/m aus Wänden auf der Decke.
    pub linien: Vec<([P2; 2], P2)>,
    pub einzeln: Vec<(P2, P2)>,
    /// Räume mit ihrer Nutzlast, sonst gilt `nutzlast`.
    pub raeume: Vec<(Vec<P2>, f64)>,
    pub nutzlast: f64,
    /// Balkenrichtung in rad. Die Decke trägt dann nur in dieser Richtung.
    pub balken: Option<f64>,
}
impl Aufgabe {
    /// Vollständiger Inhalt als Schlüssel. Gleicher Schlüssel, gleiche Lösung.
    pub fn schluessel(&self) -> Vec<u64> {
        let mut k = vec![];
        let ring = |r: &[P2], k: &mut Vec<u64>| {
            k.push(r.len() as u64);
            k.extend(r.iter().flatten().map(|v| v.to_bits()));
        };
        ring(&self.umriss, &mut k);
        k.push(self.loecher.len() as u64);
        self.loecher.iter().for_each(|r| ring(r, &mut k));
        k.push(self.lager.len() as u64);
        self.lager.iter().for_each(|r| ring(r, &mut k));
        ring(&self.stuetzen, &mut k);
        k.push(self.linien.len() as u64);
        for (l, w) in &self.linien {
            ring(l, &mut k);
            ring(&[*w], &mut k);
        }
        k.push(self.einzeln.len() as u64);
        for (p, w) in &self.einzeln {
            ring(&[*p, *w], &mut k);
        }
        k.push(self.raeume.len() as u64);
        for (r, q) in &self.raeume {
            ring(r, &mut k);
            k.push(q.to_bits());
        }
        k.push(self.nutzlast.to_bits());
        k.push(self.balken.map_or(u64::MAX, f64::to_bits));
        k
    }
    /// Vorherrschende Richtung der Wände und Ränder in rad, 0 bis 90°.
    fn richtung(&self) -> f64 {
        if let Some(w) = self.balken {
            return w;
        }
        let n = self.umriss.len();
        let kanten = (0..n).map(|i| [self.umriss[i], self.umriss[(i + 1) % n]]);
        let (mut c, mut s) = (0., 0.);
        for [a, b] in kanten.chain(self.lager.iter().copied()) {
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let l = dx.hypot(dy);
            let w = 4. * dy.atan2(dx);
            c += l * w.cos();
            s += l * w.sin();
        }
        let w = s.atan2(c) / 4.;
        if w.abs() < 1e-4 {
            0.
        } else {
            w
        }
    }
}

pub(crate) fn innen(ring: &[P2], p: P2) -> bool {
    let mut drin = false;
    for i in 0..ring.len() {
        let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]
        {
            drin = !drin;
        }
    }
    drin
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Ende {
    Frei,
    Wand,
    Stuetze,
}
/// Strecke einer Rasterreihe zwischen zwei Auflagern oder Rändern.
#[derive(Clone, Copy, Debug)]
struct Strecke {
    von: usize,
    bis: usize,
    laenge: f64,
    enden: [Ende; 2],
    k: f64,
}
impl Strecke {
    fn getragen(&self) -> bool {
        self.enden.iter().all(|e| *e != Ende::Frei)
    }
    fn krag(&self) -> bool {
        self.enden.iter().filter(|e| **e == Ende::Frei).count() == 1
    }
    fn flach(&self) -> bool {
        self.enden.contains(&Ende::Stuetze)
    }
}

/// Zusammenhängender Deckenbereich mit gleicher Spannweite.
#[derive(Clone, Debug)]
pub(super) struct Bereich {
    /// 0 spannt entlang der ersten, 1 entlang der zweiten Rasterachse.
    pub achse: usize,
    pub laenge: f64,
    pub k: f64,
    pub krag: bool,
    pub flach: bool,
    pub breite: f64,
    pub zellen: Vec<usize>,
    /// Nummern der Auflagerlinien an beiden Enden.
    pub lager: BTreeSet<usize>,
}

pub(super) struct Raster {
    pub winkel: f64,
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    pub aktiv: Vec<bool>,
    /// Auflager je Knoten. Linien zuerst, danach Stützen.
    pub gestuetzt: BTreeMap<usize, BTreeSet<usize>>,
    /// Gestützte Kanten quer zur ersten und zur zweiten Achse.
    kanten: [BTreeMap<(usize, usize), usize>; 2],
    pub lagerknoten: Vec<Vec<usize>>,
    /// Mitten der Deckenteile ohne ausreichendes Auflager.
    pub lose: Vec<P2>,
}

/// Ab dieser Breite in m zählt ein Streifen einer Holzbalkendecke mit eigener
/// Spannweite. Darin liegt bei üblichem Abstand mehr als ein Balken.
const BALKENSTREIFEN: f64 = 1.;

impl Raster {
    pub fn neu(a: &Aufgabe) -> Result<Self, String> {
        let winkel = a.richtung();
        let d = |p: &P2| drehen(*p, winkel);
        let umriss: Vec<_> = a.umriss.iter().map(d).collect();
        if umriss.len() < 3 {
            return Err("Der Deckenrand fehlt.".into());
        }
        let loecher: Vec<Vec<_>> = a.loecher.iter().map(|r| r.iter().map(d).collect()).collect();
        let strecke = |s: &[P2; 2]| [d(&s[0]), d(&s[1])];
        let lager: Vec<_> = a.lager.iter().map(strecke).collect();
        let linien: Vec<_> = a.linien.iter().map(|(l, _)| strecke(l)).collect();
        let grenzen: [[f64; 2]; 2] = std::array::from_fn(|i| {
            umriss.iter().fold([f64::INFINITY, f64::NEG_INFINITY], |g, p| {
                [g[0].min(p[i]), g[1].max(p[i])]
            })
        });
        let flaeche = (grenzen[0][1] - grenzen[0][0]) * (grenzen[1][1] - grenzen[1][0]);
        if !flaeche.is_finite() || flaeche <= 0. || flaeche > 1e5 {
            return Err("Die Deckenfläche liegt außerhalb des Überschlags.".into());
        }
        let masche = (flaeche / 2500.).sqrt().clamp(FEIN, GROB);
        let mut achsen: [Vec<(u8, f64)>; 2] = Default::default();
        for (s, stufe) in lager
            .iter()
            .map(|s| (s, 0))
            .chain(linien.iter().map(|s| (s, 2)))
        {
            for i in 0..2 {
                if parallel(s, 1 - i) {
                    achsen[i].push((stufe, (s[0][i] + s[1][i]) / 2.));
                } else {
                    achsen[i].extend([(3, s[0][i]), (3, s[1][i])]);
                }
            }
        }
        for i in 0..2 {
            achsen[i].extend(umriss.iter().map(|p| (1, p[i])));
            achsen[i].extend(loecher.iter().flatten().map(|p| (2, p[i])));
            achsen[i].extend(a.stuetzen.iter().map(|p| (1, d(p)[i])));
        }
        let [x, y] = std::array::from_fn(|i| teilen(&achsen[i], grenzen[i], masche));
        if x.len() < 2 || y.len() < 2 || x.len() * y.len() > 40_000 {
            return Err("Die Deckenform ist für den Überschlag zu groß oder zu schmal.".into());
        }
        let mut r = Self {
            winkel,
            aktiv: vec![],
            x,
            y,
            gestuetzt: BTreeMap::new(),
            kanten: Default::default(),
            lagerknoten: vec![vec![]; lager.len() + a.stuetzen.len()],
            lose: vec![],
        };
        r.aktiv = (0..r.zellen())
            .map(|z| {
                let p = r.lokal(z);
                innen(&umriss, p) && !loecher.iter().any(|l| innen(l, p))
            })
            .collect();
        for (nr, s) in lager.iter().enumerate() {
            let weg = r.weg(s);
            for w in weg.windows(2) {
                let (a, b) = (w[0].min(w[1]), w[0].max(w[1]));
                let (i, j) = (a % r.x.len(), a / r.x.len());
                // Über Lücken in der Decke entsteht keine gestützte Kante.
                let quer = match b - a {
                    1 => 1,
                    n if n == r.x.len() => 0,
                    _ => continue,
                };
                r.kanten[quer].entry((i, j)).or_insert(nr);
            }
            r.stuetzen(nr, weg);
        }
        for (i, p) in a.stuetzen.iter().enumerate() {
            let weg = r.punkt(d(p)).into_iter().collect();
            r.stuetzen(lager.len() + i, weg);
        }
        r.loses_entfernen();
        Ok(r)
    }
    fn stuetzen(&mut self, nr: usize, knoten: Vec<usize>) {
        for &k in &knoten {
            self.gestuetzt.entry(k).or_default().insert(nr);
        }
        self.lagerknoten[nr] = knoten;
    }
    pub fn zellen(&self) -> usize {
        (self.x.len() - 1) * (self.y.len() - 1)
    }
    pub fn feld(&self, z: usize) -> (usize, usize) {
        (z % (self.x.len() - 1), z / (self.x.len() - 1))
    }
    pub fn zelle(&self, i: usize, j: usize) -> usize {
        j * (self.x.len() - 1) + i
    }
    pub fn masse(&self, z: usize) -> P2 {
        let (i, j) = self.feld(z);
        [self.x[i + 1] - self.x[i], self.y[j + 1] - self.y[j]]
    }
    pub fn flaeche(&self, z: usize) -> f64 {
        let [a, b] = self.masse(z);
        a * b
    }
    /// Ecken gegen den Uhrzeigersinn.
    pub fn ecken(&self, z: usize) -> [usize; 4] {
        let (i, j) = self.feld(z);
        let n = self.x.len();
        let a = j * n + i;
        [a, a + 1, a + n + 1, a + n]
    }
    pub fn lokal(&self, z: usize) -> P2 {
        let (i, j) = self.feld(z);
        [
            (self.x[i] + self.x[i + 1]) / 2.,
            (self.y[j] + self.y[j + 1]) / 2.,
        ]
    }
    /// Zellenmitte im Grundriss.
    pub fn mitte(&self, z: usize) -> P2 {
        drehen(self.lokal(z), -self.winkel)
    }
    pub fn knoten(&self, k: usize) -> P2 {
        [self.x[k % self.x.len()], self.y[k / self.x.len()]]
    }
    fn belegt(&self, k: usize) -> bool {
        let (i, j) = (k % self.x.len(), k / self.x.len());
        [(i, j), (i.wrapping_sub(1), j), (i, j.wrapping_sub(1)), (i.wrapping_sub(1), j.wrapping_sub(1))]
            .iter()
            .any(|&(i, j)| i < self.x.len() - 1 && j < self.y.len() - 1 && self.aktiv[self.zelle(i, j)])
    }
    /// Nächster Knoten der Decke zu einem lokalen Punkt.
    fn punkt(&self, p: P2) -> Option<usize> {
        let k = naechste(&self.y, p[1]) * self.x.len() + naechste(&self.x, p[0]);
        let q = self.knoten(k);
        ((q[0] - p[0]).hypot(q[1] - p[1]) <= GROB && self.belegt(k)).then_some(k)
    }
    /// Zusammenhängende Knotenfolge entlang einer Achse, nur auf der Decke.
    fn weg(&self, s: &[P2; 2]) -> Vec<usize> {
        let n = self.x.len();
        let mut s = *s;
        for i in 0..2 {
            if parallel(&s, 1 - i) {
                let m = (s[0][i] + s[1][i]) / 2.;
                s[0][i] = m;
                s[1][i] = m;
            }
        }
        let l = (s[1][0] - s[0][0]).hypot(s[1][1] - s[0][1]);
        let teile = (l / (FANG / 2.)).ceil().clamp(1., 4000.) as usize;
        let mut weg: Vec<(usize, usize)> = vec![];
        for t in 0..=teile {
            let f = t as f64 / teile as f64;
            let p = [
                s[0][0] + f * (s[1][0] - s[0][0]),
                s[0][1] + f * (s[1][1] - s[0][1]),
            ];
            // Außerhalb des Rasters trägt oder belastet die Achse nichts.
            let rand = |v: &[f64], w: f64| w < v[0] - FANG || w > v[v.len() - 1] + FANG;
            if rand(&self.x, p[0]) || rand(&self.y, p[1]) {
                continue;
            }
            let ziel = (naechste(&self.x, p[0]), naechste(&self.y, p[1]));
            match weg.last() {
                Some(&q) if q == ziel => {}
                Some(&q) => {
                    // Schräge Achsen laufen in Stufen von Knoten zu Knoten.
                    let mut q = q;
                    while q.0 != ziel.0 {
                        q.0 = if q.0 < ziel.0 { q.0 + 1 } else { q.0 - 1 };
                        weg.push(q);
                    }
                    while q.1 != ziel.1 {
                        q.1 = if q.1 < ziel.1 { q.1 + 1 } else { q.1 - 1 };
                        weg.push(q);
                    }
                }
                None => weg.push(ziel),
            }
        }
        weg.into_iter()
            .map(|(i, j)| j * n + i)
            .filter(|&k| self.belegt(k))
            .collect()
    }
    /// Verteilt eine Linienlast. Die Summe bleibt auch bei Rasterung gleich.
    pub fn linienlast(&self, s: &[P2; 2], je_meter: P2) -> Vec<(usize, P2)> {
        let l = (s[1][0] - s[0][0]).hypot(s[1][1] - s[0][1]);
        let s = [drehen(s[0], self.winkel), drehen(s[1], self.winkel)];
        let weg = self.weg(&s);
        let mut gewicht = vec![0.; weg.len()];
        for i in 1..weg.len() {
            let (a, b) = (self.knoten(weg[i - 1]), self.knoten(weg[i]));
            let halb = (a[0] - b[0]).hypot(a[1] - b[1]) / 2.;
            gewicht[i - 1] += halb;
            gewicht[i] += halb;
        }
        let summe: f64 = gewicht.iter().sum();
        if summe <= 0. {
            return weg
                .first()
                .map(|&k| (k, je_meter.map(|w| w * l)))
                .into_iter()
                .collect();
        }
        weg.into_iter()
            .zip(gewicht)
            .map(|(k, g)| (k, je_meter.map(|w| w * l * g / summe)))
            .collect()
    }
    pub fn einzellast(&self, p: P2) -> Option<usize> {
        self.punkt(drehen(p, self.winkel))
    }

    /// Entfernt Deckenteile, die nicht standsicher aufliegen.
    fn loses_entfernen(&mut self) {
        let mut gesehen = vec![false; self.zellen()];
        for start in 0..self.zellen() {
            if !self.aktiv[start] || gesehen[start] {
                continue;
            }
            let mut teil = vec![start];
            gesehen[start] = true;
            let mut n = 0;
            while n < teil.len() {
                let (i, j) = self.feld(teil[n]);
                n += 1;
                for (a, b) in [(i + 1, j), (i.wrapping_sub(1), j), (i, j + 1), (i, j.wrapping_sub(1))] {
                    if a < self.x.len() - 1 && b < self.y.len() - 1 {
                        let z = self.zelle(a, b);
                        if self.aktiv[z] && !gesehen[z] {
                            gesehen[z] = true;
                            teil.push(z);
                        }
                    }
                }
            }
            let punkte: Vec<_> = teil
                .iter()
                .flat_map(|&z| self.ecken(z))
                .filter(|k| self.gestuetzt.contains_key(k))
                .collect::<BTreeSet<_>>()
                .into_iter()
                .map(|k| self.knoten(k))
                .collect();
            if standsicher(&punkte) {
                continue;
            }
            let f: f64 = teil.iter().map(|&z| self.flaeche(z)).sum();
            let m = teil.iter().fold([0.; 2], |s, &z| {
                let (p, a) = (self.lokal(z), self.flaeche(z));
                [s[0] + p[0] * a / f, s[1] + p[1] * a / f]
            });
            for z in teil {
                self.aktiv[z] = false;
            }
            // Schmale Reste aus der Rasterung sind keine Deckenteile.
            if f > 0.5 {
                self.lose.push(drehen(m, -self.winkel));
            }
        }
    }

    /// Zerlegt jede Rasterreihe an Auflagern und Rändern.
    fn strecken(&self, achse: usize, stuetzen: &[P2]) -> Vec<Option<Strecke>> {
        let (nx, ny) = (self.x.len() - 1, self.y.len() - 1);
        let (n, reihen) = if achse == 0 { (nx, ny) } else { (ny, nx) };
        let werte = if achse == 0 { &self.x } else { &self.y };
        let quer = if achse == 0 { &self.y } else { &self.x };
        let z = |i: usize, r: usize| if achse == 0 { self.zelle(i, r) } else { self.zelle(r, i) };
        let mut out = vec![None; self.zellen()];
        for r in 0..reihen {
            let wand = |i: usize| {
                let ort = if achse == 0 { (i, r) } else { (r, i) };
                self.kanten[achse].contains_key(&ort)
            };
            let mitte = (quer[r] + quer[r + 1]) / 2.;
            let mut reihe: Vec<Strecke> = vec![];
            let mut i = 0;
            while i < n {
                if !self.aktiv[z(i, r)] {
                    i += 1;
                    continue;
                }
                let von = i;
                while i < n && self.aktiv[z(i, r)] && (i == von || !wand(i)) {
                    i += 1;
                }
                let ende = |k: usize| if wand(k) { Ende::Wand } else { Ende::Frei };
                let mut punkte = vec![(von, ende(von)), (i, ende(i))];
                // Flachdecke: Stützen teilen das Feld, wenn sie näher liegen
                // als die halbe Spannweite.
                let l = werte[i] - werte[von];
                for s in stuetzen {
                    let k = naechste(werte, s[achse]);
                    if (von..=i).contains(&k) && (s[1 - achse] - mitte).abs() <= l / 2. {
                        if let Some(p) = punkte.iter_mut().find(|p| p.0 == k) {
                            if p.1 == Ende::Frei {
                                p.1 = Ende::Stuetze;
                            }
                        } else {
                            punkte.push((k, Ende::Stuetze));
                        }
                    }
                }
                punkte.sort_unstable();
                reihe.extend(punkte.windows(2).map(|w| Strecke {
                    von: w[0].0,
                    bis: w[1].0,
                    laenge: werte[w[1].0] - werte[w[0].0],
                    enden: [w[0].1, w[1].1],
                    k: 1.,
                }));
            }
            let alt = reihe.clone();
            for (t, s) in reihe.iter_mut().enumerate() {
                // Ein Nachbarfeld wirkt mit, wenn es mindestens halb so lang ist.
                let nachbar = |o: Option<&Strecke>, grenze: usize, links: bool| {
                    o.is_some_and(|o| {
                        (if links { o.bis } else { o.von }) == grenze && o.laenge >= s.laenge / 2.
                    })
                };
                let mit = usize::from(nachbar(t.checked_sub(1).map(|t| &alt[t]), s.von, true))
                    + usize::from(nachbar(alt.get(t + 1), s.bis, false));
                s.k = if s.krag() {
                    K_KRAG
                } else if s.flach() {
                    K_FLACH
                } else {
                    K_FELD[mit]
                };
                for i in s.von..s.bis {
                    out[z(i, r)] = Some(*s);
                }
            }
        }
        out
    }

    /// Spannrichtung und Spannweite jeder Zelle, zu Bereichen gesammelt. Bei
    /// Auflagern in beiden Richtungen gilt die kürzere.
    pub fn bereiche(&self, a: &Aufgabe) -> Vec<Bereich> {
        let stuetzen: Vec<_> = a.stuetzen.iter().map(|p| drehen(*p, self.winkel)).collect();
        let s = [self.strecken(0, &stuetzen), self.strecken(1, &stuetzen)];
        let mut gruppen: BTreeMap<(usize, usize, usize, [Ende; 2], u64), Bereich> = BTreeMap::new();
        for z in (0..self.zellen()).filter(|z| self.aktiv[*z]) {
            let Some((achse, t)) = self.wahl([s[0][z], s[1][z]], a.balken.is_some()) else {
                continue;
            };
            let b = gruppen
                .entry((achse, t.von, t.bis, t.enden, t.k.to_bits()))
                .or_insert_with(|| Bereich {
                    achse,
                    laenge: t.laenge,
                    k: t.k,
                    krag: t.krag(),
                    flach: t.flach(),
                    breite: 0.,
                    zellen: vec![],
                    lager: BTreeSet::new(),
                });
            b.zellen.push(z);
            let (i, j) = self.feld(z);
            for ende in [t.von, t.bis] {
                let ort = if achse == 0 { (ende, j) } else { (i, ende) };
                b.lager.extend(self.kanten[achse].get(&ort));
            }
        }
        let mut out: Vec<_> = gruppen.into_values().collect();
        for b in &mut out {
            let f: f64 = b.zellen.iter().map(|&z| self.flaeche(z)).sum();
            b.breite = f / b.laenge;
        }
        // Streifen neben Wandenden und Öffnungen bestimmen keine Spannweite. Eine
        // Platte verteilt dort quer, Holzbalken tragen jeder für sich (STR-09).
        let schmal = |b: &Bereich| {
            let grenze = 0.25 * b.laenge;
            if a.balken.is_some() { grenze.min(BALKENSTREIFEN) } else { grenze }
        };
        let echt = |b: &Bereich| {
            b.breite >= schmal(b) - 1e-6 && (!b.krag || b.laenge >= 0.3) && b.laenge >= 0.5
        };
        if out.iter().any(echt) {
            out.retain(echt);
        }
        out.sort_by(|a, b| (b.laenge / b.k).total_cmp(&(a.laenge / a.k)));
        out
    }
    fn wahl(&self, s: [Option<Strecke>; 2], nur_erste: bool) -> Option<(usize, Strecke)> {
        let [a, b] = s;
        if nur_erste {
            return a.filter(|t| t.getragen() || t.krag()).map(|t| (0, t));
        }
        let nimm = |f: &dyn Fn(&Strecke) -> bool| match (a.filter(|t| f(t)), b.filter(|t| f(t))) {
            (Some(p), Some(q)) => {
                let gleich = (p.laenge - q.laenge).abs() < 0.01;
                let flach = p.flach() && q.flach();
                let erste = if gleich {
                    p.k >= q.k
                } else {
                    // Bei Flachdecken zählt die größere Stützweite.
                    (p.laenge < q.laenge) != flach
                };
                Some(if erste { (0, p) } else { (1, q) })
            }
            (Some(p), None) => Some((0, p)),
            (None, Some(q)) => Some((1, q)),
            _ => None,
        };
        nimm(&|t| t.getragen()).or_else(|| nimm(&|t| t.krag()))
    }

    /// Einachsiger Lastabtrag für Holzbalken: Jede Zelle gibt ihre Last nach
    /// dem Hebel an die Auflager ihres Bereichs ab. Wände und Stützen darüber
    /// zählen an ihrer genauen Stelle. Stehen sie auf einem Auflager, geht ihre
    /// Last unmittelbar dorthin (STR-09). Zurück kommen Auflager, Stelle im
    /// Grundriss und Kraft.
    pub fn hebel(&self, a: &Aufgabe, lasten: &[[f64; 3]]) -> Vec<(usize, P2, [f64; 3])> {
        let mut h = Hebel {
            r: self,
            strecken: self.strecken(0, &[]),
            kraft: BTreeMap::new(),
        };
        for z in (0..self.zellen()).filter(|z| self.aktiv[*z]) {
            h.zelle(z, self.lokal(z)[0], lasten[z]);
        }
        for (s, w) in &a.linien {
            for (k, [g, q]) in self.kantenlast(s, *w) {
                h.kante(k, [0., g, q]);
            }
        }
        for (p, [g, q]) in &a.einzeln {
            if let Some(k) = self.einzellast(*p) {
                h.knoten(k, [0., *g, *q]);
            }
        }
        h.kraft
            .into_iter()
            .map(|((nr, stelle), f)| (nr, drehen(self.ort(stelle), -self.winkel), f))
            .collect()
    }
    /// Teilt eine Linienlast auf die Rasterkanten ihres Wegs auf.
    fn kantenlast(&self, s: &[P2; 2], je_meter: P2) -> Vec<([usize; 2], P2)> {
        let l = (s[1][0] - s[0][0]).hypot(s[1][1] - s[0][1]);
        let weg = self.weg(&[drehen(s[0], self.winkel), drehen(s[1], self.winkel)]);
        let lang = |w: &[usize]| {
            let (a, b) = (self.knoten(w[0]), self.knoten(w[1]));
            (a[0] - b[0]).hypot(a[1] - b[1])
        };
        let summe: f64 = weg.windows(2).map(lang).sum();
        if summe <= 0. {
            let alles = weg.first().map(|&k| ([k, k], je_meter.map(|w| w * l)));
            return alles.into_iter().collect();
        }
        weg.windows(2)
            .map(|w| ([w[0], w[1]], je_meter.map(|v| v * l * lang(w) / summe)))
            .collect()
    }
    fn ort(&self, s: Stelle) -> P2 {
        let mitte = |v: &[f64], i: usize| (v[i] + v[i + 1]) / 2.;
        match s {
            Stelle::Quer(i, j) => [self.x[i], mitte(&self.y, j)],
            Stelle::Laengs(i, j) => [mitte(&self.x, i), self.y[j]],
            Stelle::Knoten(k) => self.knoten(k),
        }
    }
    /// Eine Zelle an diesem Knoten.
    pub fn zelle_an(&self, k: usize) -> Option<usize> {
        let (i, j) = (k % self.x.len(), k / self.x.len());
        [(i, j), (i.wrapping_sub(1), j), (i, j.wrapping_sub(1)), (i.wrapping_sub(1), j.wrapping_sub(1))]
            .into_iter()
            .filter(|&(i, j)| i < self.x.len() - 1 && j < self.y.len() - 1)
            .map(|(i, j)| self.zelle(i, j))
            .find(|&z| self.aktiv[z])
    }
}

/// Stelle einer Auflagerkraft im Raster.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Stelle {
    /// Rasterkante quer zu den Balken.
    Quer(usize, usize),
    /// Rasterkante in Balkenrichtung.
    Laengs(usize, usize),
    Knoten(usize),
}
/// Sammelt die Auflagerkräfte einer Holzbalkendecke.
struct Hebel<'a> {
    r: &'a Raster,
    strecken: Vec<Option<Strecke>>,
    kraft: BTreeMap<(usize, Stelle), [f64; 3]>,
}
impl Hebel<'_> {
    fn dazu(&mut self, nr: usize, stelle: Stelle, f: [f64; 3]) {
        let ziel = self.kraft.entry((nr, stelle)).or_default();
        (0..3).for_each(|i| ziel[i] += f[i]);
    }
    /// Last in der Rasterreihe der Zelle `z` an der Stelle `p` der Balkenachse.
    fn zelle(&mut self, z: usize, p: f64, f: [f64; 3]) {
        let r = self.r;
        let Some((_, t)) = r.wahl([self.strecken[z], None], true) else {
            return;
        };
        let j = r.feld(z).1;
        let rechts = match t.enden {
            [Ende::Frei, _] => 1.,
            [_, Ende::Frei] => 0.,
            _ => (p - r.x[t.von]) / t.laenge,
        };
        for (ende, anteil) in [(t.von, 1. - rechts), (t.bis, rechts)] {
            if let Some(&nr) = r.kanten[0].get(&(ende, j)) {
                self.dazu(nr, Stelle::Quer(ende, j), f.map(|v| v * anteil));
            }
        }
    }
    /// Verteilt gleichmäßig auf die genannten Zellen, soweit es sie gibt.
    fn zellen(&mut self, orte: &[(usize, usize)], p: f64, f: [f64; 3]) {
        let r = self.r;
        let da: Vec<usize> = orte
            .iter()
            .filter(|(i, j)| *i < r.x.len() - 1 && *j < r.y.len() - 1)
            .map(|&(i, j)| r.zelle(i, j))
            .filter(|&z| r.aktiv[z])
            .collect();
        for &z in &da {
            self.zelle(z, p, f.map(|v| v / da.len() as f64));
        }
    }
    fn kante(&mut self, [a, b]: [usize; 2], f: [f64; 3]) {
        let r = self.r;
        let n = r.x.len();
        let ((i, j), (k, l)) = ((a.min(b) % n, a.min(b) / n), (a.max(b) % n, a.max(b) / n));
        if i == k && l == j + 1 {
            if let Some(&nr) = r.kanten[0].get(&(i, j)) {
                self.dazu(nr, Stelle::Quer(i, j), f);
            } else {
                // Beide Zellen neben der Kante gehören zum selben Feld.
                let links = i > 0 && r.aktiv[r.zelle(i - 1, j)];
                self.zellen(&[(if links { i - 1 } else { i }, j)], r.x[i], f);
            }
        } else if j == l && k == i + 1 {
            if let Some(&nr) = r.kanten[1].get(&(i, j)) {
                self.dazu(nr, Stelle::Laengs(i, j), f);
            } else {
                let p = (r.x[i] + r.x[k]) / 2.;
                self.zellen(&[(i, j), (i, j.wrapping_sub(1))], p, f);
            }
        } else {
            // Einzelner Punkt oder Sprung über eine Öffnung.
            for k in [a, b] {
                self.knoten(k, f.map(|v| v / 2.));
            }
        }
    }
    fn knoten(&mut self, k: usize, f: [f64; 3]) {
        let r = self.r;
        if let Some(wer) = r.gestuetzt.get(&k) {
            for &nr in wer {
                self.dazu(nr, Stelle::Knoten(k), f.map(|v| v / wer.len() as f64));
            }
            return;
        }
        let (i, j) = (k % r.x.len(), k / r.x.len());
        let links = |j: usize| i > 0 && j < r.y.len() - 1 && r.aktiv[r.zelle(i - 1, j)];
        let reihen = [j, j.wrapping_sub(1)].map(|j| (if links(j) { i - 1 } else { i }, j));
        self.zellen(&reihen, r.x[i], f);
    }
}

pub(super) fn drehen(p: P2, w: f64) -> P2 {
    let (s, c) = w.sin_cos();
    [c * p[0] + s * p[1], c * p[1] - s * p[0]]
}
/// Läuft die Strecke bis auf etwa 2° entlang der Achse `i`?
fn parallel(s: &[P2; 2], i: usize) -> bool {
    let d = [s[1][0] - s[0][0], s[1][1] - s[0][1]];
    d[1 - i].abs() <= 0.035 * d[i].abs()
}
fn naechste(v: &[f64], w: f64) -> usize {
    let i = v.partition_point(|x| *x < w);
    if i == 0 {
        0
    } else if i == v.len() || w - v[i - 1] <= v[i] - w {
        i - 1
    } else {
        i
    }
}
fn teilen(linien: &[(u8, f64)], [lo, hi]: [f64; 2], masche: f64) -> Vec<f64> {
    let mut nach: Vec<_> = linien
        .iter()
        .copied()
        .filter(|(_, v)| (lo - FANG..=hi + FANG).contains(v))
        .collect();
    nach.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let mut fest: Vec<f64> = vec![];
    for (_, v) in nach {
        if fest.iter().all(|w| (w - v).abs() >= FANG) {
            fest.push(v);
        }
    }
    fest.sort_by(f64::total_cmp);
    let mut out: Vec<f64> = fest.first().copied().into_iter().collect();
    for w in fest.windows(2) {
        let n = ((w[1] - w[0]) / masche - 1e-9).ceil().max(1.) as usize;
        out.extend((1..=n).map(|i| w[0] + (w[1] - w[0]) * i as f64 / n as f64));
    }
    out
}
/// Drei Auflagerpunkte, die nicht auf einer Geraden liegen.
fn standsicher(p: &[P2]) -> bool {
    let Some(a) = p.first() else { return false };
    let weit = |p: &&P2| (p[0] - a[0]).hypot(p[1] - a[1]);
    let Some(b) = p.iter().max_by(|p, q| weit(p).total_cmp(&weit(q))) else {
        return false;
    };
    let l = weit(&b);
    l > 0.1
        && p.iter().any(|c| {
            ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])).abs() / l > 0.1
        })
}
