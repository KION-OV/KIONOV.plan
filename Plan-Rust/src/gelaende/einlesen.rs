//! LAND-02 · Gelände aus LandXML, DXF, XYZ und ASC-Raster.
//!
//! Ein vorhandenes Dreiecksnetz bleibt Fläche für Fläche erhalten. Punkte und
//! Linien werden zu einem Netz verbunden, Raster auf die mögliche Größe
//! ausgedünnt. Mit einem Umriss wird die Aufnahme auf das Grundstück
//! zugeschnitten, die Höhen am Rand folgen der Aufnahme.
use super::{
    terrain::{self, Node, Terrain, PUNKTE},
    *,
};
use crate::grundstueck::{
    bezug::{umrechnen, Bezug, XY},
    Lage,
};
use std::collections::{BTreeSet, HashMap};
pub(super) mod formate; // LAND-01 liest dieselben Rohdaten
#[cfg(test)]
mod tests;
pub(super) use formate::ENDUNGEN;
use formate::{Raster, Roh};
/// LAND-12 · Dreiecke und Lagebezug einer Datei, wie sie der Leser sieht.
#[cfg(test)]
pub(crate) fn probe(endung: &str, text: &str) -> R<(Vec<[[f64; 3]; 3]>, Option<Bezug>)> {
    formate::lesen(endung, text).map(|r| (r.dreiecke, r.bezug))
}

type R<T> = Result<T, String>;
/// Zwei Orte gelten als derselbe Punkt.
const ORT: f64 = 1e-3;
/// Rasterpunkte je Gelände. Der Rest bleibt für die Bearbeitung.
const RASTERPUNKTE: usize = 3000;
pub(super) const GROSS: f64 = 1e4;

pub(super) struct Vorgabe {
    /// Ohne Kataster ist nur der Nullpunkt einer früheren Datei bekannt.
    pub lage: Option<(Lage, Option<Bezug>)>,
    /// Grenzpunkte des vorhandenen Grundstücks, leer für die ganze Datei.
    pub umriss: Vec<Node>,
}
#[derive(Debug)]
pub(super) struct Ergebnis {
    pub land: Terrain,
    pub meldungen: Vec<String>,
}

/// Ältere CAD-Programme schreiben Umlaute nicht als UTF-8.
pub(super) fn text(daten: Vec<u8>) -> String {
    String::from_utf8(daten)
        .unwrap_or_else(|e| e.into_bytes().into_iter().map(char::from).collect())
}

pub(super) fn gelaende(name: &str, daten: &str, vorgabe: &Vorgabe) -> R<Ergebnis> {
    let endung = name.rsplit_once('.').map_or("", |v| v.1);
    aus_roh(name, formate::lesen(endung, daten)?, vorgabe)
}
/// LAND-01 · Derselbe Weg für eine gespeicherte Aufnahme.
pub(super) fn aus_roh(name: &str, mut roh: Roh, vorgabe: &Vorgabe) -> R<Ergebnis> {
    let mut meldungen = std::mem::take(&mut roh.meldungen);
    let format = roh.format;
    let (lage, herkunft) = einpassen(&mut roh, vorgabe, &mut meldungen)?;
    let umriss = vorgabe
        .umriss
        .iter()
        .map(|n| (n.p, None, n.code.clone()))
        .collect::<Vec<_>>();
    let mut land = match roh.raster.take() {
        Some(r) => aus_raster(&r, lage, umriss, &mut meldungen)?,
        None => aus_netz(roh, lage, umriss, &mut meldungen)?,
    };
    let mut quelle = name.chars().take(120).collect::<String>();
    if !herkunft.is_empty() {
        quelle = format!("{quelle} · {herkunft}");
    }
    land.source = quelle;
    // Dieselbe Prüfung wie später bei der Mengenermittlung.
    erdarbeit::surface(&land)?;
    meldungen.insert(
        0,
        format!(
            "{format}: {} Punkte und {} Bruchlinien übernommen, Höhen {} bis {} m.",
            land.points.len(),
            land.breaks.len(),
            meter(
                land.points
                    .iter()
                    .map(|n| n.z)
                    .fold(f64::INFINITY, f64::min)
            ),
            meter(
                land.points
                    .iter()
                    .map(|n| n.z)
                    .fold(f64::NEG_INFINITY, f64::max)
            )
        ),
    );
    Ok(Ergebnis { land, meldungen })
}
fn meter(x: f64) -> String {
    format!("{x:.2}").replace('.', ",")
}

/// Lage der Datei im lokalen System. Rechnet die Rohdaten bei Bedarf in das
/// Bezugssystem des Grundstücks um.
fn einpassen(roh: &mut Roh, v: &Vorgabe, meldungen: &mut Vec<String>) -> R<(Lage, String)> {
    let mut orte = Vec::<&mut [f64; 3]>::new();
    orte.extend(roh.punkte.iter_mut().map(|q| &mut q.1));
    orte.extend(roh.dreiecke.iter_mut().flatten());
    orte.extend(roh.linien.iter_mut().flat_map(|l| &mut l.punkte));
    let mut flach = Vec::<&mut [f64; 2]>::new();
    flach.extend(roh.raster.iter_mut().map(|r| &mut r.ecke));
    if orte.is_empty() && flach.is_empty() {
        return Err("Die Datei enthält kein Gelände mit Höhen.".into());
    }
    let mut lo = [f64::INFINITY; 2];
    let mut hi = [f64::NEG_INFINITY; 2];
    for [x, y] in orte
        .iter()
        .map(|q| [q[0], q[1]])
        .chain(flach.iter().map(|q| **q))
    {
        lo = [lo[0].min(x), lo[1].min(y)];
        hi = [hi[0].max(x), hi[1].max(y)];
    }
    let landes = lo.iter().chain(&hi).any(|x| x.abs() > GROSS);
    let null = Lage {
        ursprung: [0.; 2],
        drehung: 0.,
    };
    if !landes {
        meldungen.push("Lokale Koordinaten, Nord zeigt nach oben.".into());
        return Ok((null, String::new()));
    }
    if let Some((lage, None)) = v.lage {
        let weit = |q: [f64; 2]| (q[0] - lage.ursprung[0]).hypot(q[1] - lage.ursprung[1]) > 50_000.;
        if weit(lo) || weit(hi) {
            return Err("Die Datei liegt mehr als 50 km vom vorhandenen Gelände entfernt. Bezugssystem prüfen.".into());
        }
        return Ok((lage, herkunft(None, lage.ursprung)));
    }
    if let Some((lage, Some(ziel))) = v.lage {
        match roh.bezug {
            Some(b) if b != ziel => {
                if !flach.is_empty() {
                    return Err(format!(
                        "Das Raster liegt in {}. Bitte in {} ausgeben.",
                        b.text(),
                        ziel.text()
                    ));
                }
                let rand = roh.rand.iter_mut().chain(roh.loecher.iter_mut().flatten());
                for q in orte.into_iter().chain(rand) {
                    let p = umrechnen(b, ziel, [q[0], q[1]])?;
                    (q[0], q[1]) = (p[0], p[1]);
                }
                meldungen.push(format!(
                    "Von {} nach {} umgerechnet.",
                    b.text(),
                    ziel.text()
                ));
            }
            Some(_) => {}
            None if ziel.plausibel(lo) && ziel.plausibel(hi) => meldungen.push(format!(
                "Ohne Bezugssystem in der Datei, als {} gelesen.",
                ziel.text()
            )),
            None => {
                return Err(format!(
                    "Die Koordinaten passen nicht zu {} des Grundstücks.",
                    ziel.text()
                ))
            }
        }
        return Ok((lage, ziel.text()));
    }
    if !v.umriss.is_empty() {
        return Err("Die Datei liegt im Landessystem, die Lage des Grundstücks darin fehlt. Unter „Kataster und OSM“ Flurstücke wählen oder „Grundstücksgrenze behalten“ ausschalten.".into());
    }
    let u = lo.map(|x| (x / 100.).floor() * 100.);
    let text = herkunft(roh.bezug, u);
    meldungen.push(format!("{text}. Nord zeigt nach oben."));
    Ok((
        Lage {
            ursprung: u,
            drehung: 0.,
        },
        text,
    ))
}

fn herkunft(b: Option<Bezug>, u: XY) -> String {
    let b = b.map(|b| format!("{} · ", b.text())).unwrap_or_default();
    format!("{b}Nullpunkt Ost {:.0} Nord {:.0}", u[0], u[1])
}
/// Nullpunkt aus dem Quelltext eines früher eingelesenen Geländes.
pub(super) fn nullpunkt(quelle: &str) -> Option<Lage> {
    let (_, q) = quelle.rsplit_once("Nullpunkt Ost ")?;
    let (x, y) = q.split_once(" Nord ")?;
    Some(Lage {
        ursprung: [x.parse().ok()?, y.parse().ok()?],
        drehung: 0.,
    })
}

/// Punkte ohne Dopplung, mit schneller Suche nach dem Ort.
#[derive(Default)]
pub(super) struct Punkte {
    pub(super) v: Vec<(Pt, f64, String)>,
    zellen: HashMap<(i64, i64), Vec<usize>>,
    /// Stellen mit zwei verschiedenen Höhen.
    widerspruch: usize,
}
impl Punkte {
    fn zelle(p: Pt) -> (i64, i64) {
        ((p.x / ORT).floor() as i64, (p.y / ORT).floor() as i64)
    }
    fn finde(&self, p: Pt) -> Option<usize> {
        let (i, j) = Self::zelle(p);
        (-1..=1)
            .flat_map(|a| (-1..=1).map(move |b| (i + a, j + b)))
            .filter_map(|z| self.zellen.get(&z))
            .flatten()
            .copied()
            .filter(|&k| self.v[k].0.dist(p) < ORT)
            .min_by(|&a, &b| self.v[a].0.dist(p).total_cmp(&self.v[b].0.dist(p)))
    }
    pub(super) fn setze(&mut self, p: Pt, z: f64, id: String) -> usize {
        if let Some(k) = self.finde(p) {
            if (self.v[k].1 - z).abs() > 0.005 {
                self.widerspruch += 1;
            }
            if self.v[k].2.is_empty() {
                self.v[k].2 = id;
            }
            return k;
        }
        self.zellen
            .entry(Self::zelle(p))
            .or_default()
            .push(self.v.len());
        self.v.push((p, z, id));
        self.v.len() - 1
    }
}

/// Dreiecke mit schneller Höhenabfrage.
pub(super) struct Sucher<'a> {
    p: &'a [(Pt, f64)],
    tri: &'a [[usize; 3]],
    lo: Pt,
    weite: f64,
    n: [usize; 2],
    zellen: Vec<Vec<usize>>,
}
impl<'a> Sucher<'a> {
    pub(super) fn neu(p: &'a [(Pt, f64)], tri: &'a [[usize; 3]]) -> Self {
        let (lo, hi) = rahmen(tri.iter().flatten().map(|&k| p[k].0));
        let gross = (hi.x - lo.x).max(hi.y - lo.y).max(1e-3);
        let weite = gross / (tri.len() as f64).sqrt().ceil().min(400.);
        let n = [hi.x - lo.x, hi.y - lo.y].map(|w| (w / weite) as usize + 1);
        let mut s = Self {
            p,
            tri,
            lo,
            weite,
            n,
            zellen: vec![vec![]; n[0] * n[1]],
        };
        for (i, t) in tri.iter().enumerate() {
            let (a, b) = rahmen(t.iter().map(|&k| p[k].0));
            let ([x0, y0], [x1, y1]) = (s.zelle(a), s.zelle(b));
            for y in y0..=y1 {
                for x in x0..=x1 {
                    s.zellen[y * n[0] + x].push(i);
                }
            }
        }
        s
    }
    fn zelle(&self, p: Pt) -> [usize; 2] {
        let k = |x: f64, n: usize| ((x / self.weite).max(0.) as usize).min(n - 1);
        [k(p.x - self.lo.x, self.n[0]), k(p.y - self.lo.y, self.n[1])]
    }
    pub(super) fn hoehe(&self, q: Pt) -> Option<f64> {
        let [x, y] = self.zelle(q);
        let mut nah: Option<(f64, f64)> = None;
        for &i in &self.zellen[y * self.n[0] + x] {
            let [a, b, c] = self.tri[i].map(|k| self.p[k]);
            let f = kreuz(a.0, b.0, c.0);
            let u = kreuz(b.0, c.0, q) / f;
            let v = kreuz(c.0, a.0, q) / f;
            let tief = u.min(v).min(1. - u - v);
            if nah.is_none_or(|n| tief > n.0) {
                nah = Some((tief, u * a.1 + v * b.1 + (1. - u - v) * c.1));
            }
        }
        nah.filter(|n| n.0 > -1e-4).map(|n| n.1)
    }
}
fn rahmen(p: impl Iterator<Item = Pt>) -> (Pt, Pt) {
    p.fold(
        (
            Pt::new(f64::INFINITY, f64::INFINITY),
            Pt::new(f64::NEG_INFINITY, f64::NEG_INFINITY),
        ),
        |(a, b), q| {
            (
                Pt::new(a.x.min(q.x), a.y.min(q.y)),
                Pt::new(b.x.max(q.x), b.y.max(q.y)),
            )
        },
    )
}
pub(super) fn kreuz(a: Pt, b: Pt, c: Pt) -> f64 {
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}
fn abstand(p: Pt, a: Pt, b: Pt) -> f64 {
    p.dist(fusspunkt(p, a, b))
}
fn fusspunkt(p: Pt, a: Pt, b: Pt) -> Pt {
    let d = b - a;
    let s = ((p.x - a.x) * d.x + (p.y - a.y) * d.y) / (d.x * d.x + d.y * d.y).max(1e-18);
    a + d * s.clamp(0., 1.)
}
fn seiten<T: Copy>(ring: &[T]) -> impl Iterator<Item = (T, T)> + '_ {
    ring.iter()
        .zip(ring.iter().cycle().skip(1))
        .map(|(&a, &b)| (a, b))
}
fn flaeche(ring: &[Pt]) -> f64 {
    let o = ring[0];
    seiten(ring).map(|(a, b)| kreuz(o, a, b)).sum::<f64>() / 2.
}
/// Konvexe Hülle. Punkte auf einer Hüllkante sind keine Ecken.
pub(super) fn huelle(p: &[(Pt, f64)]) -> Vec<usize> {
    let mut v = (0..p.len()).collect::<Vec<_>>();
    v.sort_by(|&a, &b| (p[a].0.x.total_cmp(&p[b].0.x)).then(p[a].0.y.total_cmp(&p[b].0.y)));
    let mut out: Vec<usize> = Vec::new();
    for lauf in 0..2 {
        let start = out.len();
        for &k in &v {
            while out.len() >= start + 2
                && kreuz(p[out[out.len() - 2]].0, p[out[out.len() - 1]].0, p[k].0) <= 5e-9
            {
                out.pop();
            }
            out.push(k);
        }
        out.pop();
        if lauf == 0 {
            v.reverse();
        }
    }
    out
}

/// Kennungen aus der Datei, soweit sie gültig und eindeutig sind.
#[derive(Default)]
struct Kennungen {
    da: HashSet<String>,
    nummer: usize,
}
impl Kennungen {
    fn neu(&mut self, wunsch: &str, vorsilbe: &str) -> String {
        let gut = !wunsch.is_empty()
            && wunsch.len() <= 24
            && wunsch
                .chars()
                .all(|c| c.is_alphanumeric() || "_.-".contains(c));
        if gut && self.da.insert(wunsch.to_owned()) {
            return wunsch.to_owned();
        }
        loop {
            self.nummer += 1;
            let s = format!("{vorsilbe}{}", self.nummer);
            if self.da.insert(s.clone()) {
                return s;
            }
        }
    }
}
type Umriss = Vec<(Pt, Option<f64>, String)>;

/// Dreiecksnetz der Aufnahme mit den Kanten, die sie vorgibt.
struct Quelle {
    p: Vec<(Pt, f64)>,
    codes: Vec<String>,
    tri: Vec<[usize; 3]>,
    linien: BTreeSet<(usize, usize)>,
    /// Alle Netzkanten stammen aus der Datei.
    genau: bool,
}
fn paar(a: usize, b: usize) -> (usize, usize) {
    (a.min(b), a.max(b))
}
impl Quelle {
    fn kanten(&self) -> BTreeSet<(usize, usize)> {
        self.tri
            .iter()
            .flat_map(|&[a, b, c]| [paar(a, b), paar(b, c), paar(c, a)])
            .collect()
    }
    /// Randlinien des Netzes: außen im positiven, Lücken im negativen Umlauf.
    fn raender(&self) -> R<Vec<Vec<usize>>> {
        let mut gerichtet = HashSet::new();
        for &[a, b, c] in &self.tri {
            for e in [(a, b), (b, c), (c, a)] {
                if !gerichtet.insert(e) {
                    return Err("Dreiecke der Datei überdecken sich. Das Netz im Vermessungsprogramm bereinigen.".into());
                }
            }
        }
        let mut weiter = std::collections::BTreeMap::new();
        for &(a, b) in &gerichtet {
            if !gerichtet.contains(&(b, a)) && weiter.insert(a, b).is_some() {
                return Err("Der Rand der Fläche berührt sich selbst in einem Punkt.".into());
            }
        }
        let mut out = Vec::new();
        while let Some((&start, _)) = weiter.iter().next() {
            let mut ring = Vec::new();
            let mut k = start;
            while let Some(n) = weiter.remove(&k) {
                ring.push(k);
                k = n;
            }
            out.push(ring);
        }
        Ok(out)
    }
    fn ort(&self, ring: &[usize]) -> Vec<Pt> {
        ring.iter().map(|&k| self.p[k].0).collect()
    }
    /// Ohne Punkte, die auf der Verbindung ihrer Nachbarn liegen.
    fn ecken(&self, ring: &[usize]) -> Vec<usize> {
        let n = ring.len();
        let ort = |i: usize| self.p[ring[i % n]].0;
        (0..n)
            .filter(|&i| !terrain::on(ort(i), ort(i + n - 1), ort(i + 1)))
            .map(|i| ring[i])
            .collect()
    }

    fn ganz(self) -> R<Terrain> {
        let raender = self.raender()?;
        let (aussen, innen): (Vec<_>, Vec<_>) = raender
            .into_iter()
            .partition(|r| flaeche(&self.ort(r)) > 0.);
        let [aussen] = &aussen[..] else {
            return Err(format!(
                "Die Datei enthält {} getrennte Flächen. Zuerst ein Grundstück anlegen, dann wird darauf zugeschnitten.",
                aussen.len()
            ));
        };
        let mut namen = Kennungen::default();
        let mut neu = HashMap::new();
        let mut t = Terrain::default();
        for k in self.tri.iter().flatten().copied().collect::<BTreeSet<_>>() {
            neu.entry(k).or_insert_with(|| {
                t.points.push(Node {
                    code: namen.neu(&self.codes[k], "P"),
                    p: self.p[k].0,
                    z: self.p[k].1,
                });
                t.points.len() - 1
            });
        }
        let nach = |v: Vec<usize>| v.into_iter().map(|k| neu[&k]).collect::<Vec<_>>();
        t.limits = nach(self.ecken(aussen));
        t.holes = innen.iter().map(|r| nach(self.ecken(r))).collect();
        umfang(&t)?;
        t.breaks = self
            .linien
            .iter()
            .map(|&(a, b)| [neu[&a], neu[&b]])
            .collect();
        if self.genau {
            let soll = self
                .kanten()
                .into_iter()
                .map(|(a, b)| paar(neu[&a], neu[&b]));
            festhalten(&mut t, soll.collect())?;
        }
        Ok(t)
    }

    /// Auf den Umriss zuschneiden. Wo eine Netzkante ihn kreuzt, liegt ein
    /// Randpunkt auf der Aufnahme.
    fn schneiden(self, umriss: Umriss) -> R<Terrain> {
        let ring = umriss.iter().map(|u| u.0).collect::<Vec<_>>();
        platte::pruefe(&ring).map_err(|e| format!("Grundstücksgrenze · {e}"))?;
        let mut loecher = Vec::new();
        for r in self.raender()? {
            let orte = self.ort(&r);
            let kreuzt = seiten(&orte).any(|(a, b)| {
                seiten(&ring).any(|(c, d)| {
                    terrain::crossing_point(a, b, c, d).is_some()
                        && [
                            abstand(a, c, d),
                            abstand(b, c, d),
                            abstand(c, a, b),
                            abstand(d, a, b),
                        ]
                        .iter()
                        .all(|&w| w > ORT)
                })
            });
            let innen = |p: Pt| {
                terrain::inside(p, &ring) && seiten(&ring).all(|(a, b)| abstand(p, a, b) > ORT)
            };
            let drin = orte.iter().filter(|&&p| innen(p)).count();
            if flaeche(&orte) < 0. && drin == orte.len() && !kreuzt {
                loecher.push(r);
            } else if kreuzt || drin > 0 {
                return Err("Die Aufnahme deckt das Grundstück nicht vollständig ab. „Grundstücksgrenze behalten“ ausschalten, um sie ganz zu übernehmen.".into());
            }
        }
        let sucher = Sucher::neu(&self.p, &self.tri);
        let mut namen = Kennungen::default();
        let mut punkte = Punkte::default();
        for (p, z, code) in umriss {
            let z = z.or_else(|| sucher.hoehe(p)).ok_or_else(|| {
                format!("Die Aufnahme deckt das Grundstück bei Punkt {code} nicht ab.")
            })?;
            let code = namen.neu(&code, "G");
            punkte.setze(p, z, code);
        }
        let ecken = punkte.v.len();
        if ecken != ring.len() {
            return Err("Grundstücksgrenze mit doppelten Punkten.".into());
        }
        // Lage jedes Netzpunkts: innen, auf dem Rand oder außerhalb.
        let mut neu = vec![None; self.p.len()];
        for k in self.tri.iter().flatten().copied().collect::<BTreeSet<_>>() {
            let (p, z) = self.p[k];
            let rand = seiten(&ring)
                .map(|(a, b)| fusspunkt(p, a, b))
                .find(|q| q.dist(p) <= ORT);
            let ort = match rand {
                Some(q) => q,
                None if terrain::inside(p, &ring) => p,
                None => continue,
            };
            neu[k] = Some(match punkte.finde(ort) {
                Some(i) => i,
                None => {
                    let code = namen.neu(&self.codes[k], "P");
                    punkte.setze(ort, z, code)
                }
            });
        }
        let mut linien = BTreeSet::new();
        let mut soll = BTreeSet::new();
        for (a, b) in self.kanten() {
            let ((p, za), (q, zb)) = (self.p[a], self.p[b]);
            let laenge = p.dist(q);
            let mut teile = vec![(0., p, neu[a]), (laenge, q, neu[b])];
            for (c, d) in seiten(&ring) {
                let Some(r) = terrain::crossing_point(c, d, p, q) else {
                    continue;
                };
                let s = p.dist(r);
                let k = match punkte.finde(r) {
                    Some(k) => k,
                    None => {
                        let code = namen.neu("", "R");
                        punkte.setze(r, za + (zb - za) * (s / laenge), code)
                    }
                };
                teile.push((s, r, Some(k)));
            }
            teile.sort_by(|x, y| x.0.total_cmp(&y.0));
            for w in teile.windows(2) {
                let (Some(u), Some(v)) = (w[0].2, w[1].2) else {
                    continue;
                };
                let mitte = (punkte.v[u].0 + punkte.v[v].0) * 0.5;
                let am_rand = seiten(&ring).any(|(c, d)| abstand(mitte, c, d) <= ORT);
                if u == v || am_rand || !terrain::inside(mitte, &ring) {
                    continue;
                }
                if self.linien.contains(&(a, b)) {
                    linien.insert(paar(u, v));
                }
                if self.genau {
                    soll.insert(paar(u, v));
                }
            }
        }
        let mut t = Terrain {
            points: punkte
                .v
                .into_iter()
                .map(|(p, z, code)| Node { code, p, z })
                .collect(),
            limits: (0..ecken).collect(),
            breaks: linien.into_iter().map(|(a, b)| [a, b]).collect(),
            holes: loecher
                .iter()
                .map(|r| self.ecken(r).iter().filter_map(|&k| neu[k]).collect())
                .collect(),
            ..Default::default()
        };
        umfang(&t)?;
        festhalten(&mut t, soll)?;
        Ok(t)
    }
}
fn umfang(t: &Terrain) -> R<()> {
    if t.points.len() > PUNKTE {
        return Err(zu_viele(t.points.len()));
    }
    if t.limits.len() > terrain::GRENZPUNKTE {
        return Err(format!(
            "Der Rand hat {} Ecken, möglich sind {}. Zuerst ein Grundstück anlegen, dann wird darauf zugeschnitten.",
            t.limits.len(),
            terrain::GRENZPUNKTE
        ));
    }
    Ok(())
}
fn zu_viele(n: usize) -> String {
    format!("{n} Punkte, möglich sind {PUNKTE}. Ein kleineres Grundstück anlegen und die Aufnahme darauf zuschneiden oder die Datei ausdünnen.")
}
/// Erzwingt jene Kanten des Quellnetzes, die nicht ohnehin entstehen.
fn festhalten(t: &mut Terrain, soll: BTreeSet<(usize, usize)>) -> R<()> {
    for _ in 0..24 {
        let da = t
            .triangulate()?
            .into_iter()
            .flat_map(|[a, b, c]| [paar(a, b), paar(b, c), paar(c, a)])
            .collect::<HashSet<_>>();
        let vorher = t.breaks.len();
        t.breaks.extend(
            soll.iter()
                .filter(|e| !da.contains(e))
                .map(|&(a, b)| [a, b]),
        );
        if t.breaks.len() == vorher {
            return Ok(());
        }
    }
    Err("Das Dreiecksnetz der Datei lässt sich nicht genau übernehmen.".into())
}

fn aus_netz(roh: Roh, lage: Lage, umriss: Umriss, meldungen: &mut Vec<String>) -> R<Terrain> {
    let lokal = |q: [f64; 3]| lage.lokal([q[0], q[1]]);
    let genau = !roh.dreiecke.is_empty();
    let mut punkte = Punkte::default();
    let mut linien = BTreeSet::new();
    let mut tri = Vec::new();
    let mut umriss = umriss;
    // Nur der Bereich um das Grundstück wird gebraucht.
    let fenster = (!umriss.is_empty()).then(|| {
        let (a, b) = rahmen(umriss.iter().map(|u| u.0));
        let w = ((b.x - a.x).max(b.y - a.y) * 0.25).max(20.);
        (a - Pt::new(w, w), b + Pt::new(w, w))
    });
    let nah =
        |p: Pt| fenster.is_none_or(|(a, b)| p.x >= a.x && p.y >= a.y && p.x <= b.x && p.y <= b.y);
    for (id, q) in roh.punkte {
        let p = lokal(q);
        if nah(p) {
            punkte.setze(p, q[2], id);
        }
    }
    let mut schmal = 0;
    for d in &roh.dreiecke {
        let v = d.map(lokal);
        if !v.iter().any(|&p| nah(p)) && fenster.is_some() {
            // Große Dreiecke können das Fenster trotzdem überdecken.
            let (a, b) = rahmen(v.into_iter());
            let (c, e) = fenster.unwrap();
            if a.x > e.x || a.y > e.y || b.x < c.x || b.y < c.y {
                continue;
            }
        }
        let k: [usize; 3] = std::array::from_fn(|i| punkte.setze(v[i], d[i][2], String::new()));
        let [a, b, c] = k.map(|i| punkte.v[i].0);
        let f = kreuz(a, b, c);
        if f.abs() < 2e-6 {
            schmal += 1;
        } else {
            tri.push(if f > 0. { k } else { [k[0], k[2], k[1]] });
        }
    }
    if genau && punkte.widerspruch > 0 {
        return Err(format!(
            "An {} Stellen liegen zwei Höhen übereinander. Senkrechte und überhängende Flächen passen nicht in ein Geländenetz.",
            punkte.widerspruch
        ));
    }
    if schmal > 0 {
        meldungen.push(format!("{schmal} Dreiecke ohne Fläche ausgelassen."));
    }
    let mut hoehenlinie = 0;
    let mut fremd = 0;
    for l in &roh.linien {
        hoehenlinie += usize::from(l.hoehenlinie);
        let mut v = l.punkte.clone();
        if l.geschlossen {
            v.extend(l.punkte.first());
        }
        let mut vor = None;
        for (i, q) in v.iter().enumerate() {
            let p = lokal(*q);
            let k = if genau {
                punkte.finde(p)
            } else if nah(p) {
                let id = if l.hoehenlinie {
                    format!("H{hoehenlinie}.{}", i + 1)
                } else {
                    String::new()
                };
                Some(punkte.setze(p, q[2], id))
            } else {
                None
            };
            if let (Some(a), Some(b)) = (vor, k) {
                if a != b {
                    linien.insert(paar(a, b));
                }
            } else if genau && k.is_none() {
                fremd += 1;
            }
            vor = k;
        }
    }
    if !genau {
        // Die Grenze aus der Datei gilt, solange kein Grundstück feststeht.
        if umriss.is_empty() && roh.rand.len() > 2 {
            let mut r = roh.rand.clone();
            if r.first()
                .zip(r.last())
                .is_some_and(|(a, b)| lokal(*a).dist(lokal(*b)) < ORT)
            {
                r.pop();
            }
            for q in &r {
                let z = Some(q[2]).filter(|z| z.is_finite());
                if let Some(z) = z {
                    punkte.setze(lokal(*q), z, String::new());
                }
                umriss.push((lokal(*q), z, String::new()));
            }
        }
        if !roh.loecher.is_empty() {
            meldungen.push(format!(
                "{} Aussparungen der Datei nicht übernommen. Nach dem Öffnen unter „In 3D bearbeiten“ setzen.",
                roh.loecher.len()
            ));
        }
    }
    if punkte.widerspruch > 0 {
        meldungen.push(format!(
            "An {} Stellen nennt die Datei zwei Höhen. Es gilt jeweils die erste.",
            punkte.widerspruch
        ));
    }
    let (p, codes): (Vec<_>, Vec<_>) = punkte.v.iter().map(|q| ((q.0, q.1), q.2.clone())).unzip();
    if p.len() < 3 || genau && tri.is_empty() {
        return Err(if fenster.is_some() {
            "Die Aufnahme liegt nicht beim Grundstück. Lage prüfen oder „Grundstücksgrenze behalten“ ausschalten."
        } else {
            "Die Datei enthält zu wenige Höhenpunkte."
        }
        .into());
    }
    if !genau {
        if p.len() > PUNKTE {
            return Err(zu_viele(p.len()));
        }
        let t = Terrain {
            points: p
                .iter()
                .enumerate()
                .map(|(i, &(p, z))| Node {
                    code: format!("P{i}"),
                    p,
                    z,
                })
                .collect(),
            limits: huelle(&p),
            breaks: linien.iter().map(|&(a, b)| [a, b]).collect(),
            ..Default::default()
        };
        umfang(&t)?;
        tri = t.triangulate().map_err(|e| {
            // Die Nummern dieses Zwischenstands sagen niemandem etwas.
            if e.starts_with("Bruchlinie") {
                "Zwei Bruchlinien der Datei kreuzen sich ohne gemeinsamen Höhenpunkt.".to_owned()
            } else {
                e
            }
        })?;
        linien = t
            .elementar(&t.breaks, t.points.len())
            .into_iter()
            .map(|[a, b]| paar(a, b))
            .collect();
    }
    let q = Quelle {
        p,
        codes,
        tri,
        linien,
        genau,
    };
    let q = if genau {
        let da = q.kanten();
        let vorher = q.linien.len();
        let linien = q.linien.intersection(&da).copied().collect::<BTreeSet<_>>();
        fremd += vorher - linien.len();
        Quelle { linien, ..q }
    } else {
        q
    };
    if fremd > 0 {
        meldungen.push(format!(
            "{fremd} Linienstücke liegen nicht auf den Kanten der Fläche und fehlen."
        ));
    }
    if umriss.is_empty() {
        q.ganz()
    } else {
        q.schneiden(umriss)
    }
}

fn aus_raster(r: &Raster, lage: Lage, umriss: Umriss, meldungen: &mut Vec<String>) -> R<Terrain> {
    let ende = [
        r.ecke[0] + (r.spalten - 1) as f64 * r.weite,
        r.ecke[1] + (r.zeilen - 1) as f64 * r.weite,
    ];
    let eigen = umriss.is_empty();
    let umriss = if eigen {
        [r.ecke, [ende[0], r.ecke[1]], ende, [r.ecke[0], ende[1]]]
            .iter()
            .map(|&q| (lage.lokal(q), None, String::new()))
            .collect()
    } else {
        umriss
    };
    let ring = umriss.iter().map(|u| u.0).collect::<Vec<_>>();
    platte::pruefe(&ring).map_err(|e| format!("Grundstücksgrenze · {e}"))?;
    let hoch = |p: Pt| {
        let g = lage.gitter(p);
        // Rundung am Rand des Rasters auffangen.
        r.hoehe([0, 1].map(|k| {
            let (lo, hi) = (r.ecke[k], ende[k]);
            if g[k] > lo - 1e-6 && g[k] < hi + 1e-6 {
                g[k].clamp(lo, hi)
            } else {
                g[k]
            }
        }))
    };
    let fehlt = || {
        if eigen {
            "Am Rand des Rasters fehlen Höhen. Zuerst ein Grundstück anlegen, dann wird darauf zugeschnitten."
        } else {
            "Das Raster deckt das Grundstück nicht vollständig ab. „Grundstücksgrenze behalten“ ausschalten, um es ganz zu übernehmen."
        }
    };
    // Rasterpunkte im Rahmen des Grundstücks.
    let (lo, hi) = {
        let v = ring
            .iter()
            .map(|&p| lage.gitter(p))
            .map(|g| Pt::new(g[0], g[1]));
        rahmen(v)
    };
    let von = |x: f64, o: f64, n: usize| (((x - o) / r.weite).floor().max(0.) as usize).min(n - 1);
    let spalten = von(lo.x, r.ecke[0], r.spalten)..=von(hi.x + r.weite, r.ecke[0], r.spalten);
    let zeilen = von(lo.y, r.ecke[1], r.zeilen)..=von(hi.y + r.weite, r.ecke[1], r.zeilen);
    let ort = |i: usize, j: usize| {
        lage.lokal([
            r.ecke[0] + i as f64 * r.weite,
            r.ecke[1] + j as f64 * r.weite,
        ])
    };
    let umfang = seiten(&ring).map(|(a, b)| a.dist(b)).sum::<f64>();
    let schaetzung = |k: usize| {
        let w = k as f64 * r.weite;
        flaeche(&ring).abs() / (w * w) + umfang / w
    };
    let mut k = 1;
    while schaetzung(k) > RASTERPUNKTE as f64 {
        k += 1;
    }
    let w = k as f64 * r.weite;
    let mut namen = Kennungen::default();
    let mut punkte: Vec<Node> = Vec::new();
    let ecken = umriss.len();
    for (p, _, code) in umriss {
        punkte.push(Node {
            code: namen.neu(&code, "G"),
            p,
            z: hoch(p).ok_or_else(fehlt)?,
        });
    }
    // Der Rand folgt dem Gelände im selben Abstand.
    for (a, b) in seiten(&ring) {
        let n = (a.dist(b) / w - 1e-6).ceil().max(1.) as usize;
        for i in 1..n {
            let p = a + (b - a) * (i as f64 / n as f64);
            punkte.push(Node {
                code: namen.neu("", "R"),
                p,
                z: hoch(p).ok_or_else(fehlt)?,
            });
        }
    }
    let mut leer = 0;
    for j in zeilen.clone().step_by(k) {
        for i in spalten.clone().step_by(k) {
            let p = ort(i, j);
            if !terrain::inside(p, &ring) || seiten(&ring).any(|(a, b)| abstand(p, a, b) < 0.25 * w)
            {
                continue;
            }
            match r.an(i, j) {
                Some(z) => punkte.push(Node {
                    code: namen.neu("", "P"),
                    p,
                    z,
                }),
                None => leer += 1,
            }
        }
    }
    if punkte.len() > PUNKTE {
        return Err(zu_viele(punkte.len()));
    }
    let t = Terrain {
        points: punkte,
        limits: (0..ecken).collect(),
        ..Default::default()
    };
    let tin = t.triangulate()?;
    let p = t.points.iter().map(|n| (n.p, n.z)).collect::<Vec<_>>();
    let sucher = Sucher::neu(&p, &tin);
    let mut weicht = 0_f64;
    for j in zeilen {
        for i in spalten.clone() {
            let q = ort(i, j);
            if let Some(z) = r.an(i, j).filter(|_| terrain::inside(q, &ring)) {
                weicht = weicht.max((sucher.hoehe(q).unwrap_or(z) - z).abs());
            }
        }
    }
    meldungen.push(if k > 1 {
        format!(
            "Raster von {} m auf {} m ausgedünnt. Größte Abweichung von den Rasterpunkten {} m.",
            meter(r.weite),
            meter(w),
            meter(weicht)
        )
    } else {
        format!(
            "Raster mit {} m Weite. Größte Abweichung von den Rasterpunkten {} m.",
            meter(r.weite),
            meter(weicht)
        )
    });
    if leer > 0 {
        meldungen.push(format!(
            "{leer} Rasterpunkte ohne Höhe. Dort ist die Fläche aus den Nachbarn verbunden."
        ));
    }
    Ok(t)
}

/// Größte Vermessungsdatei. Ein Raster mit 1 m Weite über 1 km² passt hinein.
const BYTES: u64 = 64 << 20;
/// Liest eine Datei nach ihrer Endung, auch die eigene Gelände-CSV.
pub(super) fn datei(path: &std::path::Path, vorgabe: &Vorgabe) -> R<Ergebnis> {
    use std::io::Read;
    let name = path
        .file_name()
        .and_then(|x| x.to_str())
        .ok_or("Dateinamen prüfen.")?;
    if name.to_ascii_lowercase().ends_with(".csv") {
        let land = Terrain::parse(&dialog::read_local(path)?, name.into())?;
        return Ok(Ergebnis {
            land,
            meldungen: vec![],
        });
    }
    let mut daten = Vec::new();
    std::fs::File::open(path)
        .and_then(|f| f.take(BYTES + 1).read_to_end(&mut daten))
        .map_err(|e| e.to_string())?;
    if daten.len() as u64 > BYTES {
        return Err("Bis zu 64 MiB je Vermessungsdatei. Den Ausschnitt verkleinern.".into());
    }
    gelaende(name, &text(daten), vorgabe)
}
impl Site {
    /// Lage und Grenze für den Import. Ohne Grenze gilt die ganze Datei.
    pub(super) fn vorgabe(&self, grenze: bool) -> Vorgabe {
        let g = self.grundstueck.as_ref();
        let land = self.land.as_ref().filter(|_| grenze);
        Vorgabe {
            lage: g
                .and_then(|g| Some((g.lage?, Some(g.bezug))))
                .or_else(|| Some((nullpunkt(&land?.source)?, None))),
            umriss: land
                .map(|t| t.limits.iter().map(|&k| t.points[k].clone()).collect())
                .unwrap_or_default(),
        }
    }
}
