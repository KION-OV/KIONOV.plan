//! LAND-11 · Fließwege, Einzugsgebiete und Senken auf dem Dreiecksnetz.
//!
//! Reine Rechnung ohne Oberfläche, Projekt und Datei. Wasser folgt auf jedem
//! Dreieck dem stärksten Gefälle. Jedes Dreieck wird in Streifen entlang
//! dieser Richtung geteilt, jeder Streifen läuft bis zu seinem Ziel weiter. So
//! gehört jeder Quadratmeter genau einem Einzugsgebiet, ohne Raster und ohne
//! Lücken. Laufen zwei Dreiecke auf ihre gemeinsame Kante zu, folgt das Wasser
//! der Kante zum tieferen Ende.
//!
//! Das Ergebnis folgt allein aus der Form des Geländes. Wassertiefe,
//! Geschwindigkeit, Rückstau und Versickerung unterwegs kommen darin nicht vor.
use super::*;
use std::collections::HashMap;
mod masche;
pub(in super::super) mod regen;
mod senke;
#[cfg(test)]
mod tests;
use masche::{kreuz, lage, skalar, Linie, Masche, NAH};
pub(in super::super) use senke::Senke;

/// Höhen werden in Schritten von 0,1 µm verglichen.
const STUFE: f64 = 1e7;
/// Flacher gilt ein Dreieck als waagerecht.
const FLACH: f64 = 1e-6;
/// Bis zu diesem Absatz läuft Wasser in eine Öffnung.
const SCHWELLE: f64 = 0.0005;
const STREIFEN: usize = 4_000_000;
pub(in super::super) const OEFFNUNGEN: usize = 64;

/// Wo Wasser das betrachtete Gelände verlässt oder stehen bleibt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(in super::super) enum Ziel {
    /// Seite der Grundstücksgrenze, gezählt ab 0.
    Grenze(usize),
    /// Aussparung im Gelände.
    Loch,
    Oeffnung(usize),
    Anlage(usize),
    Senke(usize),
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in super::super) struct Sperre {
    pub a: Pt,
    pub b: Pt,
    /// Über dem Gelände.
    pub hoehe: f64,
}
/// Ein Punkt, eine Kante oder ein Ring, durch den Wasser ins Haus gelangt.
#[derive(Clone, Debug, PartialEq)]
pub(in super::super) struct Oeffnung {
    pub punkte: Vec<Pt>,
    /// Absolute Höhe der Schwelle. Ohne Angabe gilt die Öffnung als bündig.
    pub oberkante: Option<f64>,
}
/// Ein Punkt, eine Linie oder ein Ring, der ankommendes Wasser aufnimmt.
#[derive(Clone, Debug, PartialEq)]
pub(in super::super) struct Auffang {
    pub punkte: Vec<Pt>,
}
#[derive(Clone, Debug, Default)]
pub(in super::super) struct Eingabe {
    pub orte: Vec<V>,
    /// Dreiecke mit positivem Umlauf.
    pub tin: Vec<[usize; 3]>,
    /// Außen die Grundstücksgrenze, danach die Aussparungen.
    pub grenze: Vec<Vec<Pt>>,
    /// Belag je Dreieck.
    pub belag: Vec<u8>,
    /// Beläge mit eigenem Umriss. Der erste passende gilt.
    pub flaechen: Vec<(Vec<Pt>, u8)>,
    pub gebaeude: Vec<Vec<Pt>>,
    pub sperren: Vec<Sperre>,
    pub oeffnungen: Vec<Oeffnung>,
    pub auffang: Vec<Auffang>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Gebiet {
    Frei,
    Haus,
    Schacht(usize),
    Anlage(usize),
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Rand {
    /// Weiter im Nachbardreieck, dazu dessen Kante.
    Offen(usize, usize),
    Zu(Ziel),
    Wand,
    /// Bordstein oder Mauer mit Höhe, dahinter Dreieck und Kante.
    Sperre(f64, usize, usize),
    /// Öffnung, deren Schwelle über dem Gelände liegt.
    Schwelle(usize),
}
/// Ort, an dem Wasser zusammenläuft. Beiderseits einer Mauer liegen zwei.
struct Knoten {
    ort: V,
    z: i64,
    /// Dreiecke und Ecken, die diesen Ort ohne Sperre teilen.
    ecken: Vec<(usize, usize)>,
    netz: usize,
    /// Öffnung oder Anlage nimmt das Wasser hier auf.
    ziel: Option<Ziel>,
    /// Liegt auf der Grenze oder an einer Aussparung.
    rand: Option<Ziel>,
    beruehrt: u64,
}
#[derive(Clone, Copy, Debug)]
enum Weg {
    Ende(Ziel),
    Kante(usize),
    /// Durch ein Dreieck zur Kante gegenüber, dort die Stelle 0 bis 1.
    Innen(usize, usize, f64),
}
#[derive(Clone, Copy, Debug)]
enum Hin {
    Kante(usize, usize, f64),
    Knoten(usize),
    Ende(Ziel),
}
/// Teil eines Dreiecks, dessen Wasser am selben Ziel ankommt.
#[derive(Clone, Debug)]
pub(in super::super) struct Stueck {
    pub ecken: Vec<V>,
    pub flaeche: f64,
    pub belag: u8,
    pub ziel: Ziel,
    /// Liegt in der Anlage selbst.
    pub eigen: bool,
    /// Öffnungen, an denen das Wasser nur entlangläuft, als Bits.
    pub beruehrt: u64,
}
pub(in super::super) struct Lauf {
    m: Masche,
    gebiet: Vec<Gebiet>,
    /// Richtung bergab mit Länge 1 und Gefälle. Waagerecht ohne Angabe.
    fall: Vec<Option<(Pt, f64)>>,
    rand: Vec<[Rand; 3]>,
    ecke: Vec<[usize; 3]>,
    knoten: Vec<Knoten>,
    weg: Vec<Weg>,
    ende: Vec<(Ziel, u64)>,
    oberkante: Vec<Option<f64>>,
    /// Tiefpunkte vor dem Zusammenfassen zu Senken.
    tief: Vec<usize>,
    senke_von: Vec<usize>,
    pub senken: Vec<Senke>,
    pub stuecke: Vec<Stueck>,
}

fn stufe(z: f64) -> i64 {
    (z * STUFE).round() as i64
}
/// Teil eines ebenen Vielecks, in dem `f` nicht negativ ist.
fn schneide(ecken: &[V], f: impl Fn(&V) -> f64) -> Vec<V> {
    let mut v = vec![];
    for i in 0..ecken.len() {
        let (a, b) = (ecken[i], ecken[(i + 1) % ecken.len()]);
        let (fa, fb) = (f(&a), f(&b));
        if fa >= 0. {
            v.push(a);
        }
        if (fa > 0. && fb < 0.) || (fa < 0. && fb > 0.) {
            let s = fa / (fa - fb);
            v.push(std::array::from_fn(|k| a[k] + (b[k] - a[k]) * s));
        }
    }
    v
}
pub(in super::super) fn grundflaeche(ecken: &[V]) -> f64 {
    let Some(o) = ecken.first().map(lage) else {
        return 0.;
    };
    ecken
        .windows(2)
        .map(|w| kreuz(lage(&w[0]) - o, lage(&w[1]) - o) / 2.)
        .sum()
}
fn mitte(v: [V; 3]) -> Pt {
    (lage(&v[0]) + lage(&v[1]) + lage(&v[2])) * (1. / 3.)
}
fn abstand(p: Pt, a: Pt, b: Pt) -> f64 {
    let d = b - a;
    let s = (skalar(p - a, d) / skalar(d, d).max(1e-18)).clamp(0., 1.);
    p.dist(a + d * s)
}
fn seiten(ring: &[Pt]) -> impl Iterator<Item = (Pt, Pt)> + '_ {
    (0..ring.len()).map(|i| (ring[i], ring[(i + 1) % ring.len()]))
}
/// Setzt den Teil einer Strecke ein, der auf dem Gelände liegt.
fn einsetzen(m: &mut Masche, grenze: &[Vec<Pt>], a: Pt, b: Pt, art: Option<Linie>) -> R<()> {
    let d = b - a;
    let len = skalar(d, d).sqrt();
    if len < NAH {
        return Ok(());
    }
    let mut orte = vec![0., 1.];
    for (c, e) in grenze.iter().flat_map(|r| seiten(r)) {
        let (q, e) = (c - a, e - c);
        let vor = skalar(q, d) / (len * len);
        if vor > 0. && vor < 1. && kreuz(d, q).abs() / len < NAH {
            orte.push(vor);
        }
        let n = kreuz(d, e);
        if n.abs() > 1e-12 {
            let (u, w) = (kreuz(q, e) / n, kreuz(q, d) / n);
            if u > 0. && u < 1. && (-1e-9..=1. + 1e-9).contains(&w) {
                orte.push(u);
            }
        }
    }
    orte.sort_by(f64::total_cmp);
    orte.dedup_by(|x, y| (*x - *y).abs() * len < NAH);
    if let Some(letzter) = orte.last_mut() {
        *letzter = 1.;
    }
    for w in orte.windows(2) {
        if m.dreieck(a + d * ((w[0] + w[1]) / 2.)).is_none() {
            continue;
        }
        if let (Some(p), Some(q)) = (m.punkt(a + d * w[0]), m.punkt(a + d * w[1])) {
            m.strecke(p, q, art)?;
        }
    }
    Ok(())
}
/// Kante oder Ring als Linien einsetzen. Ein einzelner Punkt ergibt keine.
fn umriss(m: &mut Masche, grenze: &[Vec<Pt>], punkte: &[Pt], art: Option<Linie>) -> R<()> {
    if punkte.len() > 2 {
        for (a, b) in seiten(punkte) {
            einsetzen(m, grenze, a, b, art)?;
        }
    } else if let [a, b] = punkte {
        einsetzen(m, grenze, *a, *b, art)?;
    }
    Ok(())
}
fn wurzel(v: &mut [usize], mut i: usize) -> usize {
    while v[i] != i {
        v[i] = v[v[i]];
        i = v[i];
    }
    i
}

impl Lauf {
    pub fn neu(e: &Eingabe) -> R<Self> {
        if e.tin.len() != e.belag.len() || e.grenze.is_empty() {
            return Err("Gelände und Beläge passen nicht zusammen.".into());
        }
        if e.oeffnungen.len() > OEFFNUNGEN {
            return Err(format!("Höchstens {OEFFNUNGEN} Öffnungen am Gelände."));
        }
        // Gefälle aus dem übergebenen Netz, damit Teildreiecke es behalten.
        let gefaelle = e
            .tin
            .iter()
            .map(|t| {
                let [a, b, c] = t.map(|k| e.orte[k]);
                let (u, w) = (lage(&b) - lage(&a), lage(&c) - lage(&a));
                let (du, dw, n) = (b[2] - a[2], c[2] - a[2], kreuz(u, w));
                let g = Pt::new(du * w.y - dw * u.y, dw * u.x - du * w.x) * (1. / n);
                let s = skalar(g, g).sqrt();
                (s > FLACH).then(|| (g * (-1. / s), s))
            })
            .collect::<Vec<_>>();
        let mut m = Masche::neu(&e.orte, &e.tin);
        for r in &e.gebaeude {
            umriss(&mut m, &e.grenze, r, None)?;
        }
        for (r, _) in &e.flaechen {
            umriss(&mut m, &e.grenze, r, None)?;
        }
        for s in e.sperren.iter().filter(|s| s.hoehe > 0.) {
            einsetzen(&mut m, &e.grenze, s.a, s.b, Some(Linie::Sperre(s.hoehe)))?;
        }
        for (i, o) in e.oeffnungen.iter().enumerate() {
            umriss(&mut m, &e.grenze, &o.punkte, Some(Linie::Oeffnung(i)))?;
        }
        for (k, a) in e.auffang.iter().enumerate() {
            umriss(&mut m, &e.grenze, &a.punkte, Some(Linie::Anlage(k)))?;
        }
        // Einzelne Punkte zuletzt, danach teilt keine Linie mehr das Netz.
        let mut einzeln = HashMap::new();
        for (i, o) in e.oeffnungen.iter().enumerate() {
            if let [p] = o.punkte[..] {
                if let Some(k) = m.punkt(p) {
                    einzeln.insert(k, (Ziel::Oeffnung(i), o.oberkante));
                }
            }
        }
        for (k, a) in e.auffang.iter().enumerate() {
            if let [p] = a.punkte[..] {
                if let Some(q) = m.punkt(p) {
                    einzeln.insert(q, (Ziel::Anlage(k), None));
                }
            }
        }
        let xyz = |m: &Masche, t: usize| m.dreiecke[t].map(|k| m.orte[k]);
        let n = m.dreiecke.len();
        let (mut gebiet, mut belag) = (Vec::with_capacity(n), Vec::with_capacity(n));
        for t in 0..n {
            let p = mitte(xyz(&m, t));
            let drin = |r: &[Pt]| r.len() > 2 && terrain::inside(p, r);
            gebiet.push(if e.gebaeude.iter().any(|r| drin(r)) {
                Gebiet::Haus
            } else if let Some(i) = e.oeffnungen.iter().position(|o| drin(&o.punkte)) {
                Gebiet::Schacht(i)
            } else if let Some(k) = e.auffang.iter().position(|a| drin(&a.punkte)) {
                Gebiet::Anlage(k)
            } else {
                Gebiet::Frei
            });
            let f = e.flaechen.iter().find(|(r, _)| drin(r));
            belag.push(f.map_or(e.belag[m.herkunft[t]], |f| f.1));
        }
        let fall = m.herkunft.iter().map(|&h| gefaelle[h]).collect::<Vec<_>>();
        let oberkante = e.oeffnungen.iter().map(|o| o.oberkante).collect::<Vec<_>>();
        let rand = raender(&m, &gebiet, e);
        let mut s = Self {
            ecke: vec![[usize::MAX; 3]; n],
            knoten: vec![],
            weg: vec![],
            ende: vec![],
            tief: vec![],
            senke_von: vec![],
            senken: vec![],
            stuecke: vec![],
            m,
            gebiet,
            fall,
            rand,
            oberkante,
        };
        s.knoten_bilden(&einzeln);
        s.wege_bilden();
        s.enden_bilden();
        s.stuecke = s.streifen(&belag)?;
        s.senken_bilden();
        Ok(s)
    }
    fn xyz(&self, t: usize) -> [V; 3] {
        self.m.dreiecke[t].map(|k| self.m.orte[k])
    }
    /// Ecken eines Dreiecks zusammenfassen, solange keine Sperre dazwischenliegt.
    fn knoten_bilden(&mut self, einzeln: &HashMap<usize, (Ziel, Option<f64>)>) {
        let n = self.m.dreiecke.len();
        let mut v = (0..3 * n).collect::<Vec<_>>();
        for t in 0..n {
            for e in 0..3 {
                if let Rand::Offen(q, f) = self.rand[t][e] {
                    // Die Kante läuft im Nachbardreieck andersherum.
                    for (a, b) in [(e, (f + 1) % 3), ((e + 1) % 3, f)] {
                        let (a, b) = (wurzel(&mut v, 3 * t + a), wurzel(&mut v, 3 * q + b));
                        v[a.max(b)] = a.min(b);
                    }
                }
            }
        }
        let mut nummer = HashMap::new();
        for t in (0..n).filter(|&t| self.gebiet[t] == Gebiet::Frei) {
            for i in 0..3 {
                let w = wurzel(&mut v, 3 * t + i);
                let netz = self.m.dreiecke[t][i];
                let k = *nummer.entry(w).or_insert_with(|| {
                    let ort = self.m.orte[netz];
                    self.knoten.push(Knoten {
                        ort,
                        z: stufe(ort[2]),
                        ecken: vec![],
                        netz,
                        ziel: None,
                        rand: None,
                        beruehrt: 0,
                    });
                    self.knoten.len() - 1
                });
                self.ecke[t][i] = k;
                let q = &mut self.knoten[k];
                q.ecken.push((t, i));
                for e in [i, (i + 2) % 3] {
                    match self.rand[t][e] {
                        Rand::Zu(z @ Ziel::Anlage(_)) => q.ziel = Some(z),
                        Rand::Zu(z @ Ziel::Oeffnung(_)) => q.ziel = q.ziel.or(Some(z)),
                        Rand::Zu(z) => q.rand = q.rand.or(Some(z)),
                        Rand::Schwelle(o) => q.beruehrt |= 1 << o,
                        _ => {}
                    }
                }
            }
        }
        for q in &mut self.knoten {
            match einzeln.get(&q.netz) {
                Some((z @ Ziel::Oeffnung(i), ok)) => {
                    if ok.is_none_or(|ok| q.ort[2] >= ok - SCHWELLE) {
                        q.ziel = q.ziel.or(Some(*z));
                    } else {
                        q.beruehrt |= 1 << *i;
                    }
                }
                Some((z, _)) => q.ziel = Some(*z),
                None => {}
            }
        }
    }
    /// Nachbarn entlang der Kanten eines Orts.
    fn nachbarn(&self, k: usize) -> impl Iterator<Item = usize> + '_ {
        self.knoten[k]
            .ecken
            .iter()
            .flat_map(|&(t, i)| [self.ecke[t][(i + 1) % 3], self.ecke[t][(i + 2) % 3]])
    }
    /// Stärkstes Gefälle an einem Ort, entlang einer Kante oder in ein Dreieck.
    fn bergab(&self, k: usize) -> Option<Weg> {
        let q = &self.knoten[k];
        let p = lage(&q.ort);
        let mut bestes: Option<(f64, Weg)> = None;
        let mut nimm = |s: f64, w: Weg| {
            if bestes.is_none_or(|(x, _)| s > x) {
                bestes = Some((s, w));
            }
        };
        for &(t, i) in &q.ecken {
            let (a, b) = ((i + 1) % 3, (i + 2) % 3);
            for j in [a, b] {
                let n = self.ecke[t][j];
                let r = &self.knoten[n];
                if r.z < q.z {
                    let l = p.dist(lage(&r.ort));
                    nimm((q.ort[2] - r.ort[2]) / l, Weg::Kante(n));
                }
            }
            let Some((d, s)) = self.fall[t] else {
                continue;
            };
            let v = self.xyz(t);
            let (u, w) = (lage(&v[a]) - p, lage(&v[b]) - p);
            let (lu, lw) = (skalar(u, u).sqrt(), skalar(w, w).sqrt());
            if kreuz(u, d) / lu > 1e-9 && kreuz(d, w) / lw > 1e-9 {
                let ort = kreuz(d, u) / (kreuz(d, u) - kreuz(d, w));
                nimm(s, Weg::Innen(t, a, ort.clamp(0., 1.)));
            }
        }
        bestes.map(|(_, w)| w)
    }
    fn wege_bilden(&mut self) {
        let n = self.knoten.len();
        let mut weg = (0..n)
            .map(|k| {
                let q = &self.knoten[k];
                q.ziel
                    .map(Weg::Ende)
                    .or_else(|| self.bergab(k))
                    .or(q.rand.map(Weg::Ende))
            })
            .collect::<Vec<_>>();
        // Waagerechte Stellen: auf kürzestem Weg zu einem Ort mit Gefälle.
        let mut heap = std::collections::BinaryHeap::new();
        let mut weite = vec![u64::MAX; n];
        let hat = weg.iter().map(Option::is_some).collect::<Vec<_>>();
        for k in (0..n).filter(|&k| hat[k]) {
            weite[k] = 0;
            heap.push(std::cmp::Reverse((0_u64, k)));
        }
        let mut offen = (0..n).filter(|&k| !hat[k]).collect::<Vec<_>>().into_iter();
        loop {
            while let Some(std::cmp::Reverse((d, k))) = heap.pop() {
                if d > weite[k] {
                    continue;
                }
                let o = &self.knoten[k];
                for q in self.nachbarn(k) {
                    let r = &self.knoten[q];
                    let l = stufe(lage(&o.ort).dist(lage(&r.ort))) as u64 + 1;
                    if !hat[q] && r.z == o.z && d + l < weite[q] {
                        weite[q] = d + l;
                        weg[q] = Some(Weg::Kante(k));
                        heap.push(std::cmp::Reverse((d + l, q)));
                    }
                }
            }
            // Was übrig bleibt, ist ein Tiefpunkt mit seiner ebenen Umgebung.
            let Some(k) = offen.find(|&k| weg[k].is_none()) else {
                break;
            };
            weg[k] = Some(Weg::Ende(Ziel::Senke(self.tief.len())));
            self.tief.push(k);
            weite[k] = 0;
            heap.push(std::cmp::Reverse((0, k)));
        }
        self.weg = weg.into_iter().flatten().collect();
    }
    /// Tieferes Ende einer Kante auf der Seite des Dreiecks.
    fn unten(&self, t: usize, e: usize) -> usize {
        let (a, b) = (self.ecke[t][e], self.ecke[t][(e + 1) % 3]);
        let eben = |k: usize| match self.weg[k] {
            Weg::Kante(q) => self.knoten[q].z == self.knoten[k].z,
            _ => false,
        };
        let wert = |k: usize| (self.knoten[k].z, eben(k));
        if wert(b) < wert(a) {
            b
        } else {
            a
        }
    }
    /// Kreuzt das Wasser die Kante in das Dreieck hinein? Dann die Stelle auf
    /// der Kante, ab der es auf die andere Seite der Spitze läuft.
    fn teilung(&self, t: usize, e: usize) -> Option<f64> {
        let (d, _) = self.fall[t]?;
        let v = self.xyz(t);
        let [a, b, c] = [v[e], v[(e + 1) % 3], v[(e + 2) % 3]].map(|q| lage(&q));
        let k = b - a;
        let hinein = kreuz(k, d);
        (hinein / skalar(k, k).sqrt() > 1e-9).then(|| kreuz(d, c - a) / -hinein)
    }
    /// Austrittskante und Stelle zu einer Eintrittsstelle.
    fn austritt(&self, t: usize, e: usize, x: f64, jenseits: bool) -> (usize, f64) {
        let Some((d, _)) = self.fall[t] else {
            return (e, x);
        };
        let v = self.xyz(t);
        let a = lage(&v[e]);
        let w = |i: usize| kreuz(d, lage(&v[(e + i) % 3]) - a);
        let (wb, wc) = (w(1), w(2));
        let q = wb * x;
        // Richtung Ende der Kante liegt die nächste Kante, sonst die vorige.
        let (kante, ort) = if jenseits {
            (1, (q - wb) / (wc - wb))
        } else {
            (2, (q - wc) / -wc)
        };
        let ort = if ort.is_finite() {
            ort.clamp(0., 1.)
        } else {
            0.5
        };
        ((e + kante) % 3, ort)
    }
    /// Nächster Schritt eines einzelnen Tropfens, der eine Kante erreicht.
    fn schritt(&self, t: usize, e: usize, x: f64) -> (Hin, u64) {
        if x < 1e-9 {
            return (Hin::Knoten(self.ecke[t][e]), 0);
        }
        if x > 1. - 1e-9 {
            return (Hin::Knoten(self.ecke[t][(e + 1) % 3]), 0);
        }
        let unten = || Hin::Knoten(self.unten(t, e));
        match self.rand[t][e] {
            Rand::Offen(n, f) => match self.teilung(n, f) {
                Some(s) => {
                    let y = 1. - x;
                    if (y - s).abs() < 1e-9 {
                        (Hin::Knoten(self.ecke[n][(f + 2) % 3]), 0)
                    } else {
                        let (k, y) = self.austritt(n, f, y, y > s);
                        (Hin::Kante(n, k, y), 0)
                    }
                }
                None => (unten(), 0),
            },
            Rand::Zu(z) => (Hin::Ende(z), 0),
            Rand::Wand | Rand::Sperre(..) => (unten(), 0),
            Rand::Schwelle(i) => (unten(), 1 << i),
        }
    }
    /// Ziel jedes Orts. Der Weg führt immer bergab, ein Kreis aus
    /// Rundungsfehlern endet als eigener Tiefpunkt.
    fn enden_bilden(&mut self) {
        let n = self.knoten.len();
        let mut ende: Vec<Option<(Ziel, u64)>> = vec![None; n];
        for start in 0..n {
            let mut spur: Vec<(usize, u64)> = vec![];
            let mut k = start;
            let mut schluss = loop {
                if let Some(e) = ende[k] {
                    break e;
                }
                if spur.iter().any(|s| s.0 == k) {
                    self.weg[k] = Weg::Ende(Ziel::Senke(self.tief.len()));
                    self.tief.push(k);
                    break (Ziel::Senke(self.tief.len() - 1), 0);
                }
                let mut bits = self.knoten[k].beruehrt;
                let hin = match self.weg[k] {
                    Weg::Ende(z) => Hin::Ende(z),
                    Weg::Kante(q) => Hin::Knoten(q),
                    Weg::Innen(t, e, x) => {
                        let mut hin = Hin::Kante(t, e, x);
                        for _ in 0..4 * self.m.dreiecke.len() {
                            let Hin::Kante(t, e, x) = hin else { break };
                            let (h, b) = self.schritt(t, e, x);
                            bits |= b;
                            hin = h;
                        }
                        hin
                    }
                };
                spur.push((k, bits));
                match hin {
                    Hin::Ende(z) => break (z, 0),
                    Hin::Knoten(q) => k = q,
                    Hin::Kante(t, e, _) => k = self.unten(t, e),
                }
            };
            for (k, bits) in spur.into_iter().rev() {
                schluss.1 |= bits;
                ende[k] = Some(schluss);
            }
        }
        self.ende = ende.into_iter().flatten().collect();
    }
    /// Teilt jedes Dreieck in Streifen und verfolgt sie bis zum Ziel.
    fn streifen(&self, belag: &[u8]) -> R<Vec<Stueck>> {
        struct Band {
            /// Lage quer zum Gefälle im Ausgangsdreieck.
            q: [f64; 2],
            t: usize,
            e: usize,
            /// Zugehörige Stellen auf der Kante.
            x: [f64; 2],
            bits: u64,
        }
        let mut stuecke = vec![];
        let mut zahl = 0;
        for t in 0..self.m.dreiecke.len() {
            let v = self.xyz(t);
            let flaeche = grundflaeche(&v);
            let ganz = |ziel, beruehrt| Stueck {
                ecken: v.to_vec(),
                flaeche,
                belag: belag[t],
                ziel,
                eigen: matches!(self.gebiet[t], Gebiet::Anlage(_)),
                beruehrt,
            };
            match self.gebiet[t] {
                Gebiet::Haus => continue,
                Gebiet::Schacht(i) => {
                    stuecke.push(ganz(Ziel::Oeffnung(i), 0));
                    continue;
                }
                Gebiet::Anlage(k) => {
                    stuecke.push(ganz(Ziel::Anlage(k), 0));
                    continue;
                }
                Gebiet::Frei => {}
            }
            let Some((d, _)) = self.fall[t] else {
                let k = (0..3)
                    .map(|i| self.ecke[t][i])
                    .min_by_key(|&k| self.knoten[k].z);
                let (ziel, bits) = self.ende[k.unwrap_or(self.ecke[t][0])];
                stuecke.push(ganz(ziel, bits));
                continue;
            };
            let o = lage(&v[0]);
            let quer = v.map(|q| kreuz(d, lage(&q) - o));
            let mut offen = vec![];
            for e in 0..3 {
                let k = lage(&v[(e + 1) % 3]) - lage(&v[e]);
                // Das Dreieck liegt auf der positiven Seite jeder Kante.
                if kreuz(k, d) < 0. {
                    offen.push(Band {
                        q: [quer[e], quer[(e + 1) % 3]],
                        t,
                        e,
                        x: [0., 1.],
                        bits: 0,
                    });
                }
            }
            let mut fertig: Vec<([f64; 2], Ziel, u64)> = vec![];
            while let Some(b) = offen.pop() {
                zahl += 1;
                if zahl > STREIFEN {
                    return Err("Das Gelände ist für die Berechnung der Fließwege zu fein. Punkte ausdünnen.".into());
                }
                let mut knoten = |k: usize, bits: u64| {
                    let (z, c) = self.ende[k];
                    fertig.push((b.q, z, b.bits | bits | c));
                };
                match self.rand[b.t][b.e] {
                    Rand::Zu(z) => fertig.push((b.q, z, b.bits)),
                    Rand::Wand | Rand::Sperre(..) => knoten(self.unten(b.t, b.e), 0),
                    Rand::Schwelle(i) => knoten(self.unten(b.t, b.e), 1 << i),
                    Rand::Offen(n, f) => {
                        let Some(s) = self.teilung(n, f) else {
                            knoten(self.unten(b.t, b.e), 0);
                            continue;
                        };
                        let y = b.x.map(|x| 1. - x);
                        let mut teile = vec![(b.q, y)];
                        let breit = (b.q[1] - b.q[0]).abs() > 1e-7;
                        if breit && (y[0] - s) * (y[1] - s) < 0. {
                            let l = (s - y[0]) / (y[1] - y[0]);
                            if l > 1e-9 && l < 1. - 1e-9 {
                                let q = b.q[0] + (b.q[1] - b.q[0]) * l;
                                teile = vec![([b.q[0], q], [y[0], s]), ([q, b.q[1]], [s, y[1]])];
                            }
                        }
                        for (q, y) in teile {
                            let jenseits = (y[0] + y[1]) / 2. > s;
                            let (e, x0) = self.austritt(n, f, y[0], jenseits);
                            let (_, x1) = self.austritt(n, f, y[1], jenseits);
                            offen.push(Band {
                                q,
                                t: n,
                                e,
                                x: [x0, x1],
                                bits: b.bits,
                            });
                        }
                    }
                }
            }
            for b in &mut fertig {
                b.0.sort_by(f64::total_cmp);
            }
            // Bei gleichem Anfang der schmalere zuerst. Sonst fiele die Fläche an
            // einen Streifen, der nur durch Rundung eine Breite hat.
            fertig.sort_by(|a, b| {
                let ende = a.0[1].total_cmp(&b.0[1]);
                a.0[0].total_cmp(&b.0[0]).then(ende)
            });
            fertig.dedup_by(|b, a| {
                let gleich = (a.1, a.2) == (b.1, b.2);
                if gleich {
                    a.0[1] = a.0[1].max(b.0[1]);
                }
                gleich
            });
            if let [(_, ziel, bits)] = fertig[..] {
                stuecke.push(ganz(ziel, bits));
                continue;
            }
            // Die Streifen schließen lückenlos aneinander an.
            let letzter = fertig.len().saturating_sub(1);
            for i in 0..fertig.len() {
                let (q, ziel, bits) = fertig[i];
                let ab = |x: &V| kreuz(d, lage(x) - o) - q[0];
                let bis = |x: &V| fertig[(i + 1).min(letzter)].0[0] - kreuz(d, lage(x) - o);
                let mut ecken = v.to_vec();
                if i > 0 {
                    ecken = schneide(&ecken, ab);
                }
                if i < letzter {
                    ecken = schneide(&ecken, bis);
                }
                let flaeche = grundflaeche(&ecken);
                if flaeche > 0. {
                    stuecke.push(Stueck {
                        ecken,
                        flaeche,
                        belag: belag[t],
                        ziel,
                        eigen: false,
                        beruehrt: bits,
                    });
                }
            }
        }
        Ok(stuecke)
    }
    /// Weg eines Tropfens von einem Ort bis zum ersten Ziel. Im Haus, in einem
    /// Schacht und außerhalb des Geländes gibt es keinen.
    pub fn verlauf(&self, p: Pt) -> Option<(Vec<V>, Ziel)> {
        let t = self.m.dreieck(p)?;
        match self.gebiet[t] {
            Gebiet::Frei => {}
            Gebiet::Haus => return None,
            Gebiet::Schacht(i) => return Some((vec![], Ziel::Oeffnung(i))),
            Gebiet::Anlage(k) => return Some((vec![], Ziel::Anlage(k))),
        }
        let v = self.xyz(t);
        let mut spur = vec![];
        let mut hin = if let Some((d, s)) = self.fall[t] {
            let a = lage(&v[0]);
            // Höhe aus der Ebene des Dreiecks.
            spur.push([p.x, p.y, v[0][2] - s * skalar(p - a, d)]);
            (0..3)
                .filter_map(|e| {
                    let (a, b) = (lage(&v[e]), lage(&v[(e + 1) % 3]));
                    let k = b - a;
                    let n = kreuz(k, d);
                    let x = kreuz(p - a, d) / n;
                    (n < 0.).then_some((x, e))
                })
                .min_by(|a, b| (a.0 - 0.5).abs().total_cmp(&(b.0 - 0.5).abs()))
                .map(|(x, e)| Hin::Kante(t, e, x.clamp(0., 1.)))?
        } else {
            spur.push([p.x, p.y, v[0][2]]);
            let k = (0..3)
                .map(|i| self.ecke[t][i])
                .min_by_key(|&k| self.knoten[k].z)?;
            Hin::Knoten(k)
        };
        for _ in 0..4 * self.m.dreiecke.len() + 2 * self.knoten.len() {
            hin = match hin {
                Hin::Ende(z) => return Some((spur, self.fertiges_ziel(z))),
                Hin::Kante(t, e, x) => {
                    let v = self.xyz(t);
                    let (a, b) = (v[e], v[(e + 1) % 3]);
                    spur.push(std::array::from_fn(|i| a[i] + (b[i] - a[i]) * x));
                    self.schritt(t, e, x).0
                }
                Hin::Knoten(k) => {
                    let o = self.knoten[k].ort;
                    if spur.last().is_none_or(|q| lage(q).dist(lage(&o)) > 1e-6) {
                        spur.push(o);
                    }
                    match self.weg[k] {
                        Weg::Ende(z) => Hin::Ende(z),
                        Weg::Kante(q) => Hin::Knoten(q),
                        Weg::Innen(t, e, x) => Hin::Kante(t, e, x),
                    }
                }
            };
        }
        None
    }
    fn fertiges_ziel(&self, z: Ziel) -> Ziel {
        match z {
            Ziel::Senke(i) => Ziel::Senke(self.senke_von[i]),
            z => z,
        }
    }
    /// Wohin das Wasser gelangt, wenn alle Senken auf dem Weg voll sind.
    pub fn zuletzt(&self, mut z: Ziel) -> Ziel {
        for _ in 0..=self.senken.len() {
            let Ziel::Senke(i) = z else { return z };
            match self.senken[i].ueber {
                Some((q, _)) => z = q,
                None => return z,
            }
        }
        z
    }
    /// Gelände ohne Häuser in m².
    #[cfg(test)]
    pub fn flaeche(&self) -> f64 {
        self.stuecke.iter().map(|s| s.flaeche).sum()
    }
}

fn raender(m: &Masche, gebiet: &[Gebiet], e: &Eingabe) -> Vec<[Rand; 3]> {
    let mut kanten = HashMap::new();
    for (t, d) in m.dreiecke.iter().enumerate() {
        for i in 0..3 {
            kanten.insert((d[i], d[(i + 1) % 3]), (t, i));
        }
    }
    let offen = |i: usize, a: usize, b: usize| {
        let z = m.orte[a][2].max(m.orte[b][2]);
        e.oeffnungen[i]
            .oberkante
            .is_none_or(|ok| z >= ok - SCHWELLE)
    };
    let oeffnung = |i, a, b| {
        if offen(i, a, b) {
            Rand::Zu(Ziel::Oeffnung(i))
        } else {
            Rand::Schwelle(i)
        }
    };
    let aussen = |p: Pt| {
        let am_haus = |r: &Vec<Pt>| seiten(r).any(|(a, b)| abstand(p, a, b) < 1e-3);
        if e.gebaeude.iter().any(am_haus) {
            return Rand::Wand;
        }
        let naechste = e
            .grenze
            .iter()
            .enumerate()
            .flat_map(|(r, ring)| {
                seiten(ring)
                    .enumerate()
                    .map(move |(i, (a, b))| (abstand(p, a, b), r, i))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        match naechste {
            Some((_, 0, i)) => Rand::Zu(Ziel::Grenze(i)),
            _ => Rand::Zu(Ziel::Loch),
        }
    };
    m.dreiecke
        .iter()
        .enumerate()
        .map(|(t, d)| {
            std::array::from_fn(|i| {
                // Im Haus und in Schächten fließt nichts.
                if gebiet[t] != Gebiet::Frei {
                    return Rand::Wand;
                }
                let (a, b) = (d[i], d[(i + 1) % 3]);
                let linie = m.linie(a, b);
                match linie {
                    Some(Linie::Anlage(k)) => return Rand::Zu(Ziel::Anlage(k)),
                    Some(Linie::Oeffnung(i)) => return oeffnung(i, a, b),
                    _ => {}
                }
                let Some(&(n, f)) = kanten.get(&(b, a)) else {
                    return aussen((m.ort(a) + m.ort(b)) * 0.5);
                };
                match (gebiet[n], linie) {
                    (Gebiet::Haus, _) => Rand::Wand,
                    (Gebiet::Schacht(i), _) => oeffnung(i, a, b),
                    (Gebiet::Anlage(k), _) => Rand::Zu(Ziel::Anlage(k)),
                    (Gebiet::Frei, Some(Linie::Sperre(h))) => Rand::Sperre(h, n, f),
                    (Gebiet::Frei, _) => Rand::Offen(n, f),
                }
            })
        })
        .collect()
}
