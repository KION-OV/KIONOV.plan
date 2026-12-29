//! Einmessen von Punkten ab der Rohbaukante.
//!
//! Ein Punkt auf einer Wandoberfläche braucht ein Maß entlang dieser Wand, die
//! Höhe steht am Zeichen. Alle Punkte derselben Wandseite teilen sich eine
//! Kette von Rohkante zu Rohkante. Ein freier Punkt braucht zwei Maße. Die
//! freien Punkte eines Raums teilen sich je Richtung so wenige Ketten wie
//! möglich. Jede Kette beginnt und endet an einer Rohkante.
use super::super::rohbau::{cross, dot, Rohbau};
use crate::ausbau::geometrie::Flaeche;
use crate::kern::Pt;
use std::collections::BTreeMap;

/// Gleiche Kante oder gleiche Station, wie in [`super::super::mass`].
const GLEICH: f64 = 0.0005;
/// So weit darf ein Punkt vor oder hinter der Wandoberfläche liegen.
const AN_WAND: f64 = 0.02;
/// Größter Abstand zwischen Wandoberfläche und Rohkante, etwa Dämmung außen.
const BEKLEIDUNG: f64 = 0.45;

/// Rohe Kante eines Raums oder des ganzen Gebäudes, ohne Punkte auf geraden
/// Stücken.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Kontur {
    pub punkte: Vec<Pt>,
    /// Außenkante des Gebäudes. Der freie Raum liegt dann außerhalb.
    pub aussen: bool,
}
impl Kontur {
    fn neu(roh: &[[f64; 2]], aussen: bool) -> Option<Self> {
        let mut p: Vec<Pt> = Vec::new();
        for q in roh.iter().map(|q| Pt::new(q[0], q[1])) {
            if p.last().is_none_or(|l| l.dist(q) > GLEICH) {
                p.push(q);
            }
        }
        while p.len() > 1 && p[0].dist(p[p.len() - 1]) <= GLEICH {
            p.pop();
        }
        // Zwischenpunkte auf einer Geraden entfernen, bis keiner mehr da ist.
        while p.len() > 3 {
            let n = p.len();
            let gerade = (0..n).find(|&i| {
                let (a, b, c) = (p[(i + n - 1) % n], p[i], p[(i + 1) % n]);
                let l = a.dist(c);
                l > GLEICH && (cross(b - a, c - a) / l).abs() < GLEICH && dot(b - a, c - b) > 0.
            });
            match gerade {
                Some(i) => p.remove(i),
                None => break,
            };
        }
        (p.len() >= 3).then_some(Self { punkte: p, aussen })
    }
    pub fn kante(&self, i: usize) -> (Pt, Pt) {
        (self.punkte[i], self.punkte[(i + 1) % self.punkte.len()])
    }
    fn kanten(&self) -> impl Iterator<Item = (Pt, Pt)> + '_ {
        (0..self.punkte.len()).map(|i| self.kante(i))
    }
    pub fn umschliesst(&self, p: Pt) -> bool {
        self.kanten().filter(|(a, b)| (a.y > p.y) != (b.y > p.y) && a.x + (b.x - a.x) * (p.y - a.y) / (b.y - a.y) > p.x).count() % 2 == 1
    }
    /// Von der Kante in den freien Raum.
    pub fn hinaus(&self, i: usize) -> Pt {
        let (a, b) = self.kante(i);
        let u = (b - a) * a.dist(b).recip();
        let n = Pt::new(-u.y, u.x);
        let innen = self.umschliesst((a + b) * 0.5 + n * 0.002);
        if innen != self.aussen {
            n
        } else {
            n * -1.
        }
    }
    /// Längste Kante als Hauptrichtung, nach rechts oder unten.
    fn richtung(&self) -> Pt {
        let mut best = self.kante(0);
        for k in self.kanten() {
            if k.0.dist(k.1) > best.0.dist(best.1) + GLEICH {
                best = k;
            }
        }
        let u = (best.1 - best.0) * best.0.dist(best.1).recip();
        if u.x < -1e-6 || (u.x.abs() <= 1e-6 && u.y < 0.) {
            u * -1.
        } else {
            u
        }
    }
    /// Schnitte der Geraden `quer = r` mit der Kontur, geordnet entlang `u`.
    fn schnitte(&self, u: Pt, v: Pt, r: f64) -> Vec<f64> {
        let mut out: Vec<f64> = self
            .kanten()
            .filter_map(|(a, b)| {
                let (p, q) = (dot(a, v), dot(b, v));
                ((p > r) != (q > r)).then(|| {
                    let t = (r - p) / (q - p);
                    dot(a, u) + (dot(b, u) - dot(a, u)) * t
                })
            })
            .collect();
        out.sort_by(f64::total_cmp);
        out
    }
    /// Läuft die Strecke, ohne eine Kante zu kreuzen?
    fn frei(&self, a: Pt, b: Pt) -> bool {
        a.dist(b) < GLEICH
            || self.kanten().all(|(p, q)| {
                let seite = |o: Pt, r: Pt, x: Pt| cross(r - o, x - o);
                seite(a, b, p) * seite(a, b, q) >= -1e-12 || seite(p, q, a) * seite(p, q, b) >= -1e-12
            })
    }
}

/// Alle rohen Konturen eines Geschosses. Öffnungen gelten als geschlossen.
pub(crate) fn konturen(umriss: &Flaeche) -> Vec<Kontur> {
    umriss.iter().flat_map(|s| s.iter().enumerate().filter_map(|(i, r)| Kontur::neu(r, i == 0))).collect()
}

/// Was einzumessen ist.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Messpunkt {
    pub id: u32,
    pub ort: Pt,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Art {
    Wand,
    /// Entlang der Hauptrichtung des Raums.
    Laengs,
    Quer,
}
/// Eine Kette in Modellmetern. `stationen` zählen ab `null` in Richtung `u`,
/// die Maßlinie liegt dort. `punkte` nennt je Station ihre Punkte, an den
/// beiden Enden keinen.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Messkette {
    pub art: Art,
    pub kontur: usize,
    pub null: Pt,
    pub u: Pt,
    pub stationen: Vec<f64>,
    pub punkte: Vec<Vec<u32>>,
    /// Ende der Hilfslinie je Station, an der Rohkante oder am Punkt.
    pub ziele: Vec<Pt>,
}
impl Messkette {
    pub fn ort(&self, i: usize) -> Pt {
        self.null + self.u * self.stationen[i]
    }
}
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Einmessung {
    pub ketten: Vec<Messkette>,
    /// Punkte ohne vollständiges Maß mit Grund.
    pub offen: BTreeMap<u32, &'static str>,
    /// Tiefe hinter der Rohkante für Punkte in der Wand.
    pub tiefen: BTreeMap<u32, f64>,
    /// Richtung von der Wand in den Raum für Punkte an oder in einer Wand.
    pub normalen: BTreeMap<u32, Pt>,
}
impl Einmessung {
    /// Zahl der Ketten, die einen Punkt nennen. Ein Punkt an der Wand braucht
    /// eine, ein freier Punkt zwei.
    #[cfg(test)]
    pub fn nennungen(&self, id: u32) -> usize {
        self.ketten.iter().filter(|k| k.punkte.iter().any(|p| p.contains(&id))).count()
    }
}

struct Wandlage {
    kontur: usize,
    kante: usize,
    station: f64,
    tiefe: f64,
}
/// Rohkante zu einem Punkt auf oder in einer Wand.
fn wandlage(rohbau: &Rohbau, konturen: &[Kontur], p: Pt) -> Option<Wandlage> {
    let mut best: Option<(f64, Wandlage)> = None;
    for w in rohbau.waende.iter().filter(|w| w.gerade()) {
        let (x, q) = (dot(p - w.a, w.u), dot(p - w.a, w.v));
        if x < -w.dicke || x > w.a.dist(w.b) + w.dicke || q.abs() > w.dicke * 0.5 + AN_WAND {
            continue;
        }
        for (k, kontur) in konturen.iter().enumerate() {
            for (i, (a, b)) in kontur.kanten().enumerate() {
                let l = a.dist(b);
                let e = (b - a) * l.recip();
                let station = dot(p - a, e);
                if cross(e, w.u).abs() > 2e-4 || station < -GLEICH || station > l + GLEICH {
                    continue;
                }
                // Positiv vor der Rohkante, negativ dahinter in der Wand.
                let davor = dot(p - a, kontur.hinaus(i));
                // Die Kante muss zu dieser Wand gehören.
                let quer = dot(a - w.a, w.v);
                if w.quer.iter().all(|k| (k - quer).abs() > 0.001) || !(-w.dicke..=BEKLEIDUNG).contains(&davor) {
                    continue;
                }
                let weit = davor.abs();
                if best.as_ref().is_none_or(|b| weit < b.0 - 1e-9) {
                    let tiefe = if davor < -GLEICH { -davor } else { 0. };
                    best = Some((weit, Wandlage { kontur: k, kante: i, station: station.clamp(0., l), tiefe }));
                }
            }
        }
    }
    best.map(|b| b.1)
}

/// Ordnet Stationen und fasst gleiche zusammen.
fn stationen(null: Pt, enden: [f64; 2], u: Pt, mut punkte: Vec<(f64, Messpunkt)>, art: Art, kontur: usize, ziel: impl Fn(&Messpunkt) -> Pt) -> Messkette {
    punkte.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.id.cmp(&b.1.id)));
    let ende = |s: f64| null + u * s;
    let mut k = Messkette { art, kontur, null, u, stationen: vec![enden[0]], punkte: vec![vec![]], ziele: vec![ende(enden[0])] };
    for (s, p) in punkte {
        let letzte = k.stationen.len() - 1;
        if s - k.stationen[letzte] < GLEICH {
            k.punkte[letzte].push(p.id);
        } else {
            k.stationen.push(s);
            k.punkte.push(vec![p.id]);
            k.ziele.push(ziel(&p));
        }
    }
    let letzte = k.stationen.len() - 1;
    if enden[1] - k.stationen[letzte] >= GLEICH {
        k.stationen.push(enden[1]);
        k.punkte.push(vec![]);
        k.ziele.push(ende(enden[1]));
    }
    k
}

/// Misst alle Punkte ein. `abstand` ist die Entfernung der Maßlinie von der
/// Rohkante, `luecke` der kleinste Abstand zweier Maßlinien, beides in Metern.
pub(crate) fn einmessen(rohbau: &Rohbau, konturen: &[Kontur], punkte: &[Messpunkt], abstand: f64, luecke: f64) -> Einmessung {
    let mut out = Einmessung::default();
    let mut wand: BTreeMap<(usize, usize), Vec<(f64, Messpunkt)>> = BTreeMap::new();
    let mut frei: BTreeMap<usize, Vec<Messpunkt>> = BTreeMap::new();
    for p in punkte {
        if let Some(l) = wandlage(rohbau, konturen, p.ort) {
            if l.tiefe > 0. {
                out.tiefen.insert(p.id, l.tiefe);
            }
            out.normalen.insert(p.id, konturen[l.kontur].hinaus(l.kante));
            wand.entry((l.kontur, l.kante)).or_default().push((l.station, *p));
        } else if let Some(k) = konturen.iter().position(|k| !k.aussen && k.umschliesst(p.ort)) {
            frei.entry(k).or_default().push(*p);
        } else {
            let grund = if konturen.iter().any(|k| k.aussen && k.umschliesst(p.ort)) {
                "liegt in einer Wand ohne gerade Rohkante"
            } else {
                "liegt außerhalb der Räume"
            };
            out.offen.insert(p.id, grund);
        }
    }
    for ((k, i), liste) in wand {
        let (a, b) = konturen[k].kante(i);
        let l = a.dist(b);
        let (u, hin) = ((b - a) * l.recip(), konturen[k].hinaus(i));
        // Die Hilfslinie führt zum Punkt an der Wand, an den Enden zur Ecke.
        let mut kette = stationen(a + hin * abstand, [0., l], u, liste, Art::Wand, k, |p| p.ort);
        kette.ziele[0] = a;
        if let Some(z) = kette.ziele.last_mut().filter(|_| kette.punkte.last().is_some_and(Vec::is_empty)) {
            *z = b;
        }
        out.ketten.push(kette);
    }
    for (k, liste) in frei {
        let kontur = &konturen[k];
        let u = kontur.richtung();
        let v = Pt::new(-u.y, u.x);
        for (art, u, v) in [(Art::Laengs, u, v), (Art::Quer, v, u)] {
            let mut rest = liste.clone();
            while !rest.is_empty() {
                let Some((kette, erfasst)) = beste_kette(kontur, k, &out.ketten, &rest, punkte, (art, u, v), luecke) else {
                    for p in &rest {
                        out.offen.insert(p.id, "ohne gerade Verbindung zu einer Rohkante");
                    }
                    break;
                };
                rest.retain(|p| !erfasst.contains(&p.id));
                out.ketten.push(kette);
            }
        }
    }
    out
}

/// Kette quer durch den Raum, die möglichst viele Punkte erfasst. Bei
/// Gleichstand entscheidet der Platz: Abstand zu Zeichen und anderen Ketten,
/// danach kurze Hilfslinien.
fn beste_kette(
    kontur: &Kontur,
    k: usize,
    ketten: &[Messkette],
    rest: &[Messpunkt],
    alle: &[Messpunkt],
    (art, u, v): (Art, Pt, Pt),
    luecke: f64,
) -> Option<(Messkette, Vec<u32>)> {
    let quer: Vec<f64> = kontur.punkte.iter().map(|p| dot(*p, v)).collect();
    let (lo, hi) = quer.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), q| (a.min(*q), b.max(*q)));
    // Feste Teilung ab der Rohkante, dazu die Reihen der Punkte selbst. So hat
    // auch ein sehr schmaler Raum eine Lage.
    let teile = ((hi - lo) / 0.05).floor().clamp(1., 2000.) as usize;
    let lagen = (1..teile).map(|i| lo + (hi - lo) * i as f64 / teile as f64).chain(rest.iter().map(|p| dot(p.ort, v) + 0.001));
    let parallele: Vec<f64> = ketten.iter().filter(|c| c.kontur == k && cross(c.u, u).abs() < 0.02).map(|c| dot(c.null, v)).collect();
    let mut best: Option<((usize, i64, i64), f64, [f64; 2], Vec<Messpunkt>)> = None;
    for r in lagen {
        let schnitte = kontur.schnitte(u, v, r);
        for s in schnitte.chunks_exact(2) {
            let dabei: Vec<Messpunkt> = rest
                .iter()
                .filter(|p| {
                    let x = dot(p.ort, u);
                    x > s[0] - GLEICH && x < s[1] + GLEICH && kontur.frei(p.ort, u * x + v * r)
                })
                .copied()
                .collect();
            if dabei.is_empty() {
                continue;
            }
            // Zu nah an einem Zeichen, einer Maßlinie oder der Wand kostet Platz.
            let eng = |x: f64, soll: f64| ((soll - (x - r).abs()).max(0.) * 1000.).round() as i64;
            let zeichen: i64 =
                alle.iter().filter(|p| (s[0]..=s[1]).contains(&dot(p.ort, u))).map(|p| eng(dot(p.ort, v), luecke * 0.4)).sum();
            let linien: i64 = parallele.iter().map(|q| 3 * eng(*q, luecke)).sum();
            let rand = 2 * (eng(lo, luecke * 0.6) + eng(hi, luecke * 0.6));
            let weg: f64 = dabei.iter().map(|p| (dot(p.ort, v) - r).abs()).sum();
            let wert = (usize::MAX - dabei.len(), zeichen + linien + rand, (weg * 1000.).round() as i64);
            if best.as_ref().is_none_or(|b| wert < b.0) {
                best = Some((wert, r, [s[0], s[1]], dabei));
            }
        }
    }
    let (_, r, [von, bis], dabei) = best?;
    let ids = dabei.iter().map(|p| p.id).collect();
    let null = u * von + v * r;
    let punkte = dabei.into_iter().map(|p| (dot(p.ort, u) - von, p)).collect();
    Some((stationen(null, [0., bis - von], u, punkte, art, k, |p| p.ort), ids))
}
