//! PLN-11 · Was hat sich seit der letzten Ausgabe auf dem Papier geändert?
//!
//! Verglichen werden zwei Zeichnungen derselben Ansicht: der ausgegebene und
//! der heutige Modellstand, beide mit heutigem Maßstab, Stift und Schriftfeld
//! und vor der Anordnung der Texte. So bleibt nur übrig, was aus dem Modell
//! kommt. Linien zählen mit Farbe und Lage, Texte nur mit ihrem Inhalt.
//! Alle Längen sind Papiermillimeter.
use super::{Addition, Sheet, Source, View};
use crate::planblatt::{width, Drawing, Mark};
use eframe::egui::{pos2, vec2, Pos2, Rect, Vec2};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::{Hash, Hasher};

/// Kleinere Verschiebungen sind auf dem Papier nicht zu sehen.
pub(super) const TOLERANZ: f32 = 0.02;
/// Rand der Wolke um die geänderten Linien.
pub(super) const RAND: f32 = 2.;
/// Rand des Rahmens um einen geänderten Text.
const RAND_ANGABE: f32 = 0.8;
/// Zelle des Suchgitters.
const ZELLE: f32 = 8.;
/// Mehr Wolken je Ansicht fasst der Vergleich gröber zusammen.
const HOECHSTENS: usize = 60;
pub(super) const ROT: u32 = 0xb54231;

/// Art einer Markierung.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Art {
    /// Geänderte Linien und Flächen, als Wolke mit Index.
    Form,
    /// Geänderter Text oder Wert, als einfacher Rahmen.
    Angabe,
    /// Die ganze Ansicht ist neu oder lässt sich nicht vergleichen.
    Ansicht,
}
/// Markierter Bereich auf dem Blatt.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Bereich {
    pub art: Art,
    pub von: [f32; 2],
    pub bis: [f32; 2],
}
impl Bereich {
    pub fn neu(art: Art, r: Rect) -> Self {
        Self { art, von: [r.min.x, r.min.y], bis: [r.max.x, r.max.y] }
    }
    pub fn rahmen(&self) -> Rect {
        Rect::from_min_max(pos2(self.von[0], self.von[1]), pos2(self.bis[0], self.bis[1]))
    }
    /// Auf das Blatt geschoben und auf die Ansicht begrenzt.
    pub fn auf_blatt(&self, um: Vec2, ansicht: Rect) -> Option<Self> {
        let r = self.rahmen().translate(um).intersect(ansicht);
        r.is_positive().then(|| Self::neu(self.art, r))
    }
    pub fn gueltig(&self) -> bool {
        let [a, b] = [self.von, self.bis];
        a.iter().chain(&b).all(|v| v.is_finite() && v.abs() <= 4000.) && a[0] <= b[0] && a[1] <= b[1]
    }
}

/// Unterschied zweier Zeichnungen in den Koordinaten der neuen.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Vergleich {
    pub bereiche: Vec<Bereich>,
    /// Etwas ist weggefallen, wofür es auf dem neuen Blatt keine Stelle gibt.
    pub entfallen: bool,
    /// Beide Zeichnungen lassen sich nicht vergleichen.
    pub ganz: bool,
}
impl Vergleich {
    pub fn ganz() -> Self {
        Self { ganz: true, ..Self::default() }
    }
    pub fn gleich(&self) -> bool {
        self.bereiche.is_empty() && !self.entfallen && !self.ganz
    }
}

/// Wie eine Zeichnung ihre Texte ordnet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Lesart {
    /// Texte stehen an ihrem Bauteil.
    Zeichnung,
    /// Texte stehen in Spalten neben der Zeichnung.
    Detail,
    /// Tabelle, eine Zeile gehört zusammen.
    Liste,
}
impl Lesart {
    pub fn von(s: &Source) -> Self {
        match s {
            Source::Detail(..) => Self::Detail,
            Source::Liste(_) => Self::Liste,
            _ => Self::Zeichnung,
        }
    }
}

#[derive(Clone, Copy)]
struct Strecke {
    a: Pos2,
    b: Pos2,
    farbe: u32,
    /// Rand einer Füllung, sonst ein Strich.
    voll: bool,
    /// Zeichenreihenfolge.
    reihe: usize,
}
struct Flaeche {
    reihe: usize,
    punkte: Vec<Pos2>,
    rahmen: Rect,
}
#[derive(Clone, Copy)]
struct Schrift<'a> {
    text: &'a str,
    ort: Pos2,
    groesse: f32,
    fett: bool,
    winkel: f32,
}
impl Schrift<'_> {
    fn rahmen(&self) -> Rect {
        let h = vec2(width(self.text, self.groesse, self.fett) * 0.5, self.groesse * 0.55);
        let u = Vec2::angled(self.winkel);
        let halb = vec2(u.x.abs() * h.x + u.y.abs() * h.y, u.y.abs() * h.x + u.x.abs() * h.y);
        Rect::from_center_size(self.ort, halb * 2.)
    }
}

fn kreuz(a: Vec2, b: Vec2) -> f32 {
    a.x * b.y - a.y * b.x
}
fn zelle(p: Pos2) -> (i32, i32) {
    ((p.x / ZELLE).floor() as i32, (p.y / ZELLE).floor() as i32)
}
/// Zellen entlang einer Strecke, mit einem Punkt je halber Zelle.
fn zellen(a: Pos2, b: Pos2) -> Vec<(i32, i32)> {
    let n = (a.distance(b) / (ZELLE * 0.5)).ceil().clamp(1., 100_000.) as usize;
    let mut out: Vec<_> = (0..=n).map(|i| zelle(a + (b - a) * (i as f32 / n as f32))).collect();
    out.dedup();
    out
}
#[derive(Default)]
struct Raster {
    zellen: HashMap<(i32, i32), Vec<u32>>,
    /// Sehr große Flächen, die in jeder Zelle liegen können.
    gross: Vec<u32>,
}
impl Raster {
    fn strecken(alle: &[Strecke]) -> Self {
        let mut out = Self::default();
        for (i, s) in alle.iter().enumerate() {
            for z in zellen(s.a, s.b) {
                out.zellen.entry(z).or_default().push(i as u32);
            }
        }
        out
    }
    fn flaechen(alle: &[Flaeche]) -> Self {
        let mut out = Self::default();
        for (i, f) in alle.iter().enumerate() {
            let (a, b) = (zelle(f.rahmen.min), zelle(f.rahmen.max));
            if (b.0 as i64 - a.0 as i64 + 1) * (b.1 as i64 - a.1 as i64 + 1) > 400 {
                out.gross.push(i as u32);
                continue;
            }
            for x in a.0..=b.0 {
                for y in a.1..=b.1 {
                    out.zellen.entry((x, y)).or_default().push(i as u32);
                }
            }
        }
        out
    }
    /// Alles, was die Strecke berühren kann, in fester Reihenfolge.
    fn nahe(&self, a: Pos2, b: Pos2) -> Vec<u32> {
        let mut out: Vec<u32> = Vec::new();
        for (x, y) in zellen(a, b) {
            for dx in -1..=1 {
                for dy in -1..=1 {
                    if let Some(da) = self.zellen.get(&(x + dx, y + dy)) {
                        out.extend_from_slice(da);
                    }
                }
            }
        }
        out.sort_unstable();
        out.dedup();
        out
    }
}

type Kante = ([(i32, i32); 2], u32, bool);
fn kante(s: &Strecke) -> Kante {
    let q = |p: Pos2| ((p.x * 100.).round() as i32, (p.y * 100.).round() as i32);
    let (a, b) = (q(s.a), q(s.b));
    ([a.min(b), a.max(b)], s.farbe, s.voll)
}

/// Kleine gefüllte Scheibe, der Zielpunkt einer Bezugslinie.
fn zielpunkt(m: &Mark) -> Option<Pos2> {
    let Mark::Path(p, _, w) = m else { return None };
    if *w != 0. || p.len() < 12 {
        return None;
    }
    let r = Rect::from_points(p);
    let halb = r.width() * 0.5;
    let rund = (r.width() - r.height()).abs() < 0.05 && p.iter().all(|q| (q.distance(r.center()) - halb).abs() < 0.05);
    (rund && r.width() <= 1.6).then(|| r.center())
}
/// Marken, die zu einer Beschriftung gehören: alles aus den Kennungen von
/// PLN-07 und in den Details die Bezugslinien mit Zielpunkt. Ihr Platz sagt
/// nichts über das Modell, ihr Text wird für sich verglichen. Maßlinien stehen
/// am Bauteil und zählen mit.
fn beiwerk(d: &Drawing) -> Vec<bool> {
    /// Bezugslinien der Details, der Wandblätter und der Anordnung.
    const FARBEN: [u32; 3] = [0x455b6b, 0x536b79, 0x7d919e];
    let mut weg = vec![false; d.marks.len()];
    for n in &d.namen {
        weg.iter_mut().take(n.bis).skip(n.von).for_each(|w| *w = true);
        if let Some(w) = n.faden.and_then(|i| weg.get_mut(i)) {
            *w = true;
        }
    }
    let ziele: Vec<(usize, Pos2)> = d.marks.iter().enumerate().filter_map(|(i, m)| Some((i, zielpunkt(m)?))).collect();
    if ziele.is_empty() {
        return weg;
    }
    let faeden: Vec<(usize, Pos2, Pos2)> = d
        .marks
        .iter()
        .enumerate()
        .filter_map(|(i, m)| match m {
            Mark::Path(p, c, w) if *w > 0. && *w <= 0.3 && p.len() == 2 && FARBEN.contains(c) => Some((i, p[0], p[1])),
            _ => None,
        })
        .collect();
    let eng = |a: Pos2, b: Pos2| a.distance(b) < TOLERANZ;
    for (i, ziel) in ziele {
        let mut ende = ziel;
        let mut davor = usize::MAX;
        // Ein Knick in der Bezugslinie setzt sie fort, eine Verzweigung nicht.
        for _ in 0..5 {
            let da: Vec<_> = faeden.iter().filter(|f| f.0 != davor && (eng(f.1, ende) || eng(f.2, ende))).collect();
            let [f] = da[..] else { break };
            weg[f.0] = true;
            weg[i] = true;
            ende = if eng(f.1, ende) { f.2 } else { f.1 };
            davor = f.0;
        }
        // Der helle Ring um den Zielpunkt.
        if weg[i] {
            for (k, m) in d.marks.iter().enumerate().skip(i + 1).take(2) {
                if let Mark::Path(p, _, w) = m {
                    let r = Rect::from_points(p);
                    weg[k] |= *w > 0. && p.len() >= 12 && r.width() <= 1.6 && eng(r.center(), ziel);
                }
            }
        }
    }
    weg
}

struct Bild<'a> {
    strecken: Vec<Strecke>,
    flaechen: Vec<Flaeche>,
    texte: Vec<Schrift<'a>>,
}
impl<'a> Bild<'a> {
    fn lesen(d: &'a Drawing, um: Vec2) -> Self {
        let weg = beiwerk(d);
        let mut out = Self { strecken: Vec::new(), flaechen: Vec::new(), texte: Vec::new() };
        // Innere Kanten einer aus Dreiecken gefüllten Fläche sind unsichtbar.
        let mut innen: HashMap<Kante, (bool, bool)> = HashMap::new();
        for (reihe, m) in d.marks.iter().enumerate() {
            let (p, farbe, voll) = match m {
                Mark::Text(p, t, groesse, _, fett, winkel) => {
                    let text = t.trim();
                    if !text.is_empty() {
                        out.texte.push(Schrift { text, ort: *p + um, groesse: *groesse, fett: *fett, winkel: *winkel });
                    }
                    continue;
                }
                Mark::Path(p, farbe, w) => (p, *farbe, *w == 0.),
            };
            if p.iter().any(|q| !q.is_finite()) || (voll && p.len() < 3) {
                continue;
            }
            let mut p: Vec<Pos2> = p.iter().map(|q| *q + um).collect();
            let rahmen = Rect::from_points(&p);
            // Schwerpunkt der Ecken: Bei einem rechtwinkligen Dreieck läge die
            // Mitte des Rahmens genau auf der Schräge.
            let mitte = (p.iter().fold(Vec2::ZERO, |a, q| a + q.to_vec2()) / p.len() as f32).to_pos2();
            if voll {
                out.flaechen.push(Flaeche { reihe, punkte: p.clone(), rahmen });
                p.push(p[0]);
            }
            if weg[reihe] {
                continue;
            }
            for q in p.windows(2) {
                let s = Strecke { a: q[0], b: q[1], farbe, voll, reihe };
                if s.a.distance(s.b) < 1e-4 {
                    continue;
                }
                if voll {
                    let vorn = (s.a.x, s.a.y) <= (s.b.x, s.b.y);
                    let (von, bis) = if vorn { (s.a, s.b) } else { (s.b, s.a) };
                    let seite = kreuz(bis - von, mitte - von) > 0.;
                    let e = innen.entry(kante(&s)).or_default();
                    e.0 |= seite;
                    e.1 |= !seite;
                }
                out.strecken.push(s);
            }
        }
        out.strecken.retain(|s| !s.voll || innen.get(&kante(s)) != Some(&(true, true)));
        out
    }
    /// Sichtbarer Teil einer Strecke. Später gezeichnete Flächen verdecken sie.
    fn sichtbar(&self, raster: &Raster, [a, b]: [Pos2; 2], reihe: usize) -> Option<[Pos2; 2]> {
        let n = (a.distance(b).ceil() as usize).clamp(3, 60);
        let deckt = |p: Pos2| {
            let hier = raster.zellen.get(&zelle(p)).map_or(&[][..], |v| &v[..]);
            hier.iter().chain(&raster.gross).any(|&i| {
                let f = &self.flaechen[i as usize];
                f.reihe > reihe && f.rahmen.contains(p) && im_inneren(&f.punkte, p)
            })
        };
        let frei: Vec<usize> = (0..n).filter(|&i| !deckt(a + (b - a) * ((i as f32 + 0.5) / n as f32))).collect();
        let (von, bis) = (*frei.first()?, *frei.last()?);
        if von == 0 && bis + 1 == n {
            return Some([a, b]);
        }
        let an = |i: usize| a + (b - a) * (i as f32 / n as f32);
        Some([an(von), an(bis + 1)])
    }
}
/// Punkt mit Abstand zum Rand in einem Vieleck.
fn im_inneren(v: &[Pos2], p: Pos2) -> bool {
    const ABSTAND: f32 = 0.03;
    let mut innen = false;
    for (i, &a) in v.iter().enumerate() {
        let b = v[(i + 1) % v.len()];
        let d = b - a;
        let t = ((p - a).dot(d) / d.length_sq().max(1e-12)).clamp(0., 1.);
        if (a + d * t).distance(p) < ABSTAND {
            return false;
        }
        if (a.y > p.y) != (b.y > p.y) && a.x + d.x * (p.y - a.y) / d.y > p.x {
            innen = !innen;
        }
    }
    innen
}

/// Gemeinsame Verschiebung beider Zeichnungen. Wandert ihr Nullpunkt, etwa
/// weil sich die erste Wand geändert hat, sind die übrigen Bauteile nicht neu.
/// Es zählt nur eine klare Mehrheit der Linienlängen.
fn versatz(alt: &Drawing, neu: &Drawing) -> Vec2 {
    let formen = |d: &Drawing| {
        let mut out: BTreeMap<u64, (usize, Pos2, f32)> = BTreeMap::new();
        for m in &d.marks {
            let Mark::Path(p, c, w) = m else { continue };
            if p.len() < 2 || p.iter().any(|q| !q.is_finite()) {
                continue;
            }
            let mut h = std::collections::hash_map::DefaultHasher::new();
            (*c, *w == 0., p.len()).hash(&mut h);
            for q in p {
                let v = (*q - p[0]) * 20.;
                (v.x.round() as i32, v.y.round() as i32).hash(&mut h);
            }
            let laenge = p.windows(2).map(|s| s[0].distance(s[1])).sum::<f32>().min(400.);
            out.entry(h.finish()).or_insert((0, p[0], laenge)).0 += 1;
        }
        out
    };
    let (a, n) = (formen(alt), formen(neu));
    let mut gesamt = 0f32;
    let mut stimmen: BTreeMap<(i32, i32), (f32, Vec2)> = BTreeMap::new();
    for (k, &(anzahl, p, laenge)) in &n {
        let Some(&(frueher, q, _)) = a.get(k) else { continue };
        if anzahl != 1 || frueher != 1 {
            continue;
        }
        let d = p - q;
        gesamt += laenge;
        let e = stimmen.entry(((d.x * 50.).round() as i32, (d.y * 50.).round() as i32)).or_insert((0., Vec2::ZERO));
        e.0 += laenge;
        e.1 += d * laenge;
    }
    let mut beste = (0f32, Vec2::ZERO);
    for (l, d) in stimmen.into_values() {
        if l > beste.0 {
            beste = (l, d / l);
        }
    }
    if beste.0 > 0.5 * gesamt && beste.1.length() > TOLERANZ {
        beste.1
    } else {
        Vec2::ZERO
    }
}

/// Teile einer Strecke, die in der anderen Zeichnung fehlen.
fn rest(s: &Strecke, andere: &[Strecke], raster: &Raster) -> Vec<[Pos2; 2]> {
    let d = s.b - s.a;
    let len = d.length();
    let u = d / len;
    let mut da: Vec<(f32, f32)> = Vec::new();
    for i in raster.nahe(s.a, s.b) {
        let t = &andere[i as usize];
        if t.farbe != s.farbe || t.voll != s.voll {
            continue;
        }
        let (p, q) = (t.a - s.a, t.b - s.a);
        let (pl, ql, pq, qq) = (p.dot(u), q.dot(u), kreuz(u, p), kreuz(u, q));
        if (ql - pl).abs() < 1e-4 {
            continue;
        }
        let quer = |l: f32| pq + (qq - pq) * (l - pl) / (ql - pl);
        let (lo, hi) = (pl.min(ql).max(0.), pl.max(ql).min(len));
        if hi >= lo && quer(lo).abs() <= TOLERANZ && quer(hi).abs() <= TOLERANZ {
            da.push((lo - TOLERANZ, hi + TOLERANZ));
        }
    }
    da.sort_by(|a, b| a.0.total_cmp(&b.0));
    da.push((len, len));
    let mut out = Vec::new();
    let mut ab = 0f32;
    for (lo, hi) in da {
        if lo - ab > TOLERANZ {
            out.push([s.a + u * ab, s.a + u * lo]);
        }
        ab = ab.max(hi);
    }
    out
}
/// Sichtbare Linien von `von`, die in `gegen` fehlen.
fn unterschied(von: &Bild, gegen: &Bild, out: &mut Vec<Rect>) {
    let da: HashSet<Kante> = gegen.strecken.iter().map(kante).collect();
    let offen: Vec<&Strecke> = von.strecken.iter().filter(|s| !da.contains(&kante(s))).collect();
    if offen.is_empty() {
        return;
    }
    let (linien, flaechen) = (Raster::strecken(&gegen.strecken), Raster::flaechen(&von.flaechen));
    for s in offen {
        for r in rest(s, &gegen.strecken, &linien) {
            if let Some([a, b]) = von.sichtbar(&flaechen, r, s.reihe) {
                out.push(Rect::from_two_pos(a, b));
            }
        }
    }
}

/// Vereint, was sich überdeckt.
fn vereinen(mut r: Vec<Rect>) -> Vec<Rect> {
    loop {
        r.sort_by(|a, b| a.min.x.total_cmp(&b.min.x).then(a.min.y.total_cmp(&b.min.y)));
        let vorher = r.len();
        let mut out: Vec<Rect> = Vec::new();
        for q in r {
            match out.iter().position(|o| o.intersects(q)) {
                Some(i) => out[i] = out[i].union(q),
                None => out.push(q),
            }
        }
        if out.len() == vorher {
            return out;
        }
        r = out;
    }
}
fn wolken(roh: Vec<Rect>) -> Vec<Rect> {
    // Liegen zwei Mitten in derselben Zelle von 4 mm, berühren sich die
    // Ränder ohnehin. Das hält auch einen ganz neuen Grundriss schnell.
    let mut zellen: BTreeMap<(i32, i32), Rect> = BTreeMap::new();
    for r in roh {
        let m = r.center().to_vec2() / (2. * RAND);
        let r = r.expand(RAND);
        zellen.entry((m.x.floor() as i32, m.y.floor() as i32)).and_modify(|a| *a = a.union(r)).or_insert(r);
    }
    let mut out = vereinen(zellen.into_values().collect());
    while out.len() > HOECHSTENS {
        out = vereinen(out.into_iter().map(|r| r.expand(5.)).collect());
    }
    out
}

/// Ordnet Orte paarweise zu, die nächsten zuerst. Liefert die Partner von `a`.
fn paaren(a: &[Pos2], b: &[Pos2], weit: f32) -> Vec<Option<usize>> {
    let mut alle: Vec<(f32, usize, usize)> = Vec::new();
    for (i, p) in a.iter().enumerate() {
        alle.extend(b.iter().enumerate().map(|(j, q)| (p.distance(*q), i, j)).filter(|t| t.0 <= weit));
    }
    alle.sort_by(|x, y| x.0.total_cmp(&y.0).then((x.1, x.2).cmp(&(y.1, y.2))));
    let (mut out, mut belegt) = (vec![None; a.len()], vec![false; b.len()]);
    for (_, i, j) in alle {
        if out[i].is_none() && !belegt[j] {
            out[i] = Some(j);
            belegt[j] = true;
        }
    }
    out
}
fn orte(l: &[Schrift<'_>]) -> Vec<Pos2> {
    l.iter().map(|t| t.ort).collect()
}
fn steht_bei(l: &[Schrift<'_>], text: &str, ort: Pos2) -> bool {
    l.iter().any(|s| s.text == text && s.ort.distance(ort) < 1.)
}
/// Geänderte Texte: neue mit neuem Inhalt und ersatzlos entfallene.
fn texte<'a>(alt: &[Schrift<'a>], neu: &[Schrift<'a>], art: Lesart) -> (Vec<Schrift<'a>>, Vec<Schrift<'a>>) {
    let mut je: BTreeMap<&str, (Vec<Schrift<'a>>, Vec<Schrift<'a>>)> = BTreeMap::new();
    for t in alt {
        je.entry(t.text).or_default().0.push(*t);
    }
    for t in neu {
        je.entry(t.text).or_default().1.push(*t);
    }
    let (mut weg, mut dazu) = (Vec::new(), Vec::new());
    for (a, n) in je.into_values() {
        let partner = paaren(&orte(&n), &orte(&a), f32::INFINITY);
        for (j, t) in a.iter().enumerate() {
            if !partner.contains(&Some(j)) {
                weg.push(*t);
            }
        }
        for (t, p) in n.iter().zip(&partner) {
            let Some(j) = *p else {
                dazu.push(*t);
                continue;
            };
            // Zwei vertauschte Angaben: Am neuen Platz stand vorher etwas
            // anderes, das jetzt nicht mehr dort steht.
            if art == Lesart::Zeichnung && a[j].ort.distance(t.ort) > 1. {
                let vertauscht = |s: &Schrift<'_>| {
                    s.text != t.text && s.ort.distance(t.ort) < 1. && !steht_bei(neu, s.text, t.ort)
                };
                if alt.iter().any(vertauscht) {
                    dazu.push(*t);
                }
            }
        }
    }
    // Ein ersetzter Wert steht nahe am alten. Nur der neue wird markiert.
    let ersatz = paaren(&orte(&weg), &orte(&dazu), 25.);
    let ersatzlos = weg.into_iter().zip(ersatz).filter(|(_, p)| p.is_none()).map(|(t, _)| t).collect();
    (dazu, ersatzlos)
}
type Zeile<'a> = Vec<Schrift<'a>>;
fn zeilen<'a>(t: &[Schrift<'a>]) -> Vec<Zeile<'a>> {
    let mut je: BTreeMap<i32, Zeile<'a>> = BTreeMap::new();
    for s in t {
        je.entry((s.ort.y * 5.).round() as i32).or_default().push(*s);
    }
    let mut out: Vec<Zeile<'a>> = je.into_values().collect();
    for z in &mut out {
        z.sort_by(|a, b| a.rahmen().min.x.total_cmp(&b.rahmen().min.x));
    }
    out
}
fn gleiche_zeile(a: &[Schrift<'_>], b: &[Schrift<'_>]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.text == y.text)
}
/// Tabelle: Eine Zeile mit gleichem Inhalt ist dieselbe, auch wenn sie nach
/// unten rückt. In einer geänderten Zeile zählen nur die anderen Felder.
fn tabelle<'a>(alt: &[Schrift<'a>], neu: &[Schrift<'a>]) -> (Vec<Schrift<'a>>, bool) {
    let mut frei = zeilen(alt);
    let mut offen = Vec::new();
    for z in zeilen(neu) {
        match frei.iter().position(|a| gleiche_zeile(a, &z)) {
            Some(i) => {
                frei.remove(i);
            }
            None => offen.push(z),
        }
    }
    let mut dazu = Vec::new();
    for z in offen {
        match frei.iter().position(|a| a.len() == z.len() && a[0].text == z[0].text) {
            Some(i) => {
                let a = frei.remove(i);
                dazu.extend(z.iter().zip(&a).filter(|(n, a)| n.text != a.text).map(|(n, _)| *n));
            }
            None => dazu.extend(z),
        }
    }
    (dazu, !frei.is_empty())
}

/// Vergleicht zwei ungeordnete Zeichnungen. `fertig` ist die neue Zeichnung
/// mit ihren endgültigen Textplätzen.
pub(super) fn vergleichen(alt: &Drawing, neu: &Drawing, fertig: &Drawing, art: Lesart) -> Vergleich {
    let um = versatz(alt, neu);
    let (a, n) = (Bild::lesen(alt, um), Bild::lesen(neu, Vec2::ZERO));
    let mut roh = Vec::new();
    unterschied(&n, &a, &mut roh);
    unterschied(&a, &n, &mut roh);
    let mut formen = wolken(roh);
    let (dazu, weg, entfallen) = if art == Lesart::Liste {
        let (dazu, entfallen) = tabelle(&a.texte, &n.texte);
        (dazu, Vec::new(), entfallen)
    } else {
        let (dazu, weg) = texte(&a.texte, &n.texte, art);
        (dazu, weg, false)
    };
    let mut angaben: Vec<Rect> = Vec::new();
    for t in dazu {
        // Die Anordnung kann den Text verschoben haben. Markiert wird er dort,
        // wo er auf dem Blatt steht.
        let mut ort = t.ort;
        let mut weit = f32::INFINITY;
        for m in &fertig.marks {
            if let Mark::Text(p, x, ..) = m {
                if x.trim() == t.text && p.distance(t.ort) < weit {
                    (ort, weit) = (*p, p.distance(t.ort));
                }
            }
        }
        angaben.push(Schrift { ort, ..t }.rahmen().expand(RAND_ANGABE));
    }
    angaben.extend(weg.iter().map(|t| t.rahmen().expand(RAND_ANGABE)));
    let mut angaben = vereinen(angaben);
    // Eine Angabe in einer Wolke gehört zu ihr.
    angaben.retain(|r| match formen.iter().position(|f| f.intersects(*r)) {
        Some(i) => {
            formen[i] = formen[i].union(*r);
            false
        }
        None => true,
    });
    let mut bereiche: Vec<Bereich> = vereinen(formen).into_iter().map(|r| Bereich::neu(Art::Form, r)).collect();
    bereiche.extend(angaben.into_iter().map(|r| Bereich::neu(Art::Angabe, r)));
    Vergleich { bereiche, entfallen, ganz: false }
}

/// Dieselbe Ansicht auf zwei Fassungen eines Blatts. Lage, Maßstab und Stift
/// spielen keine Rolle, ein Geschoss folgt seiner dauerhaften Kennung.
fn dieselbe(a: &View, b: &View) -> bool {
    let gleich = match (&a.source, &b.source) {
        (Source::Plan(_), Source::Plan(_)) | (Source::Section(_), Source::Section(_)) => true,
        (Source::Liste(x), Source::Liste(y)) => {
            let ohne = |l: &crate::listen::Blattliste| crate::listen::Blattliste { geschoss: None, ..*l };
            x.geschoss.is_some() == y.geschoss.is_some() && ohne(x) == ohne(y)
        }
        (x, y) => x == y,
    };
    gleich && a.token == b.token
}
/// Frühere Ansicht je heutiger und die Nummern der entfallenen.
pub(super) fn paare(alt: &Sheet, neu: &Sheet) -> (Vec<Option<usize>>, Vec<usize>) {
    let mut belegt = vec![false; alt.views.len()];
    let mut out = vec![None; neu.views.len()];
    for genau in [true, false] {
        for (i, v) in neu.views.iter().enumerate() {
            if out[i].is_some() {
                continue;
            }
            let da = (0..alt.views.len()).find(|&j| {
                let a = &alt.views[j];
                !belegt[j] && dieselbe(a, v) && (!genau || a.scale == v.scale)
            });
            if let Some(j) = da {
                belegt[j] = true;
                out[i] = Some(j);
            }
        }
    }
    let entfallen = (0..belegt.len()).filter(|&j| !belegt[j]).collect();
    (out, entfallen)
}
/// Neue oder geänderte Ergänzungen von Hand und ob welche entfallen sind.
pub(super) fn ergaenzungen(alt: &[Addition], neu: &[Addition]) -> (Vec<usize>, bool) {
    let mut frei: Vec<&Addition> = alt.iter().collect();
    let mut dazu = Vec::new();
    for (i, n) in neu.iter().enumerate() {
        match frei.iter().position(|a| a.a == n.a && a.b == n.b && a.text == n.text) {
            Some(j) => {
                frei.remove(j);
            }
            None => dazu.push(i),
        }
    }
    (dazu, !frei.is_empty())
}

/// Wolke um ein Rechteck. Die Bögen ragen 1,15 mm darüber hinaus.
fn wolke(d: &mut Drawing, r: Rect) {
    let mut pts = Vec::new();
    let ecken = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()];
    for i in 0..4 {
        let a = ecken[i];
        let side = ecken[(i + 1) % 4] - a;
        let n = (side.length() / 5.).ceil().clamp(1., 500.) as usize;
        let out = vec2(side.y, -side.x).normalized();
        for j in 0..n {
            for k in 0..8 {
                let u = k as f32 / 8.;
                pts.push(a + side * ((j as f32 + u) / n as f32) + out * (1.15 * (std::f32::consts::PI * u).sin()));
            }
        }
    }
    pts.push(r.left_top());
    d.path(pts, ROT, 0.24);
}
/// Zeichnet alle Markierungen. Eine Wolke trägt an der rechten oberen Ecke ein
/// Dreieck mit dem neuen Index.
pub(super) fn markieren(d: &mut Drawing, bereiche: &[Bereich], index: &str, feld: Rect) {
    for b in bereiche {
        let r = b.rahmen();
        if b.art == Art::Angabe {
            d.border(r, ROT, 0.18);
            continue;
        }
        wolke(d, r);
        if index.trim().is_empty() || index.chars().count() > 4 {
            continue;
        }
        let (halb, hoch) = (3.1, 5.4);
        let x = (r.right() - halb).max(feld.left() + halb).min(feld.right() - halb);
        let y = (r.top() - 1.3).max(feld.top() + hoch);
        let (oben, rechts, links) = (pos2(x, y - hoch), pos2(x + halb, y), pos2(x - halb, y));
        d.path([oben, rechts, links], 0xffffff, 0.);
        d.path([oben, rechts, links, oben], ROT, 0.24);
        let groesse = (2.2 * 2.9 / width(index, 2.2, true).max(2.9)).max(1.2);
        d.text(x, y - 1.75, index, groesse, ROT, true, 0);
    }
}

#[cfg(test)]
mod tests;
