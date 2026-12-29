//! BIM-16 · Treppenläufe hinter der Schnittebene als Ansicht.
//!
//! Jede Stufe ist ein Körper aus Auftritt, Setzstufe und Laufplatte. Ihr
//! Umriss in Blickrichtung wird an jeder Stelle mit Wänden, Schachtwänden und
//! Decken verglichen, die näher an der Schnittebene stehen. Was sie
//! verdecken, bleibt weg, eine Teilfläche darüber oder daneben bleibt stehen.
//! Türen und Fenster gelten wie im übrigen Schnitt als geschlossen. Stufen
//! untereinander verdecken sich durch die Reihenfolge von hinten nach vorn.
//!
//! Alle Höhen gelten ab Oberkante Fußboden des Geschosses, in dem die Treppe
//! beginnt.
use super::*;
use crate::treppe::form::Abschnitt;

const EPS: f64 = 1e-7;
/// Laufplatte senkrecht unter den Stufen, wie beim geschnittenen Lauf.
const LAUFPLATTE: f64 = 0.10;
const STUFE: u32 = 0xf4e8d9;
const PODEST: u32 = 0xeaf0f1;

/// Sichtbares Stück einer Stufe, waagrecht ab Schnittbeginn A gemessen.
#[derive(Clone, Debug)]
pub(super) struct Flaeche {
    pub stufe: usize,
    pub podest: bool,
    pub ecken: Vec<[f64; 2]>,
    /// Kanten des Bauteils, ohne die Ränder verdeckender Bauteile.
    pub kanten: Vec<[[f64; 2]; 2]>,
}

/// Senkrechter Körper, der dahinter Liegendes verdeckt.
struct Hindernis {
    ring: Vec<Pt>,
    loecher: Vec<Vec<Pt>>,
    unten: f64,
    oben: f64,
}

/// Schnittlinie mit Blickrichtung wie die übrigen Sichtflächen.
struct Blick {
    a: Pt,
    dir: Pt,
    tief: Pt,
}
impl Blick {
    fn neu(p: &Profil) -> Self {
        let dir = (p.b - p.a) * (1. / p.len);
        Self { a: p.a, dir, tief: Pt::new(dir.y, -dir.x) }
    }
    fn u(&self, q: Pt) -> f64 {
        let q = q - self.a;
        q.x * self.dir.x + q.y * self.dir.y
    }
    /// Abstand hinter der Schnittebene.
    fn w(&self, q: Pt) -> f64 {
        let q = q - self.a;
        q.x * self.tief.x + q.y * self.tief.y
    }
    /// Abstand, in dem der Blick an der Stelle `u` auf den Umriss trifft.
    fn abstand(&self, ring: &[Pt], loecher: &[Vec<Pt>], u: f64, weit: f64) -> Option<f64> {
        let von = self.a + self.dir * u;
        let bis = von + self.tief * weit;
        let spans = crate::platte::strecken(ring, von, bis);
        let spans = crate::teilgeschoss::platte::ohne(loecher, spans, von, bis);
        spans.first().map(|s| s.0)
    }
    /// Teil des Umrisses hinter der Schnittebene.
    fn dahinter(&self, ring: &[Pt]) -> Vec<Pt> {
        let mut out = Vec::with_capacity(ring.len() + 2);
        for (i, &p) in ring.iter().enumerate() {
            let q = ring[(i + 1) % ring.len()];
            let (wp, wq) = (self.w(p), self.w(q));
            if wp >= 0. {
                out.push(p);
            }
            if (wp > EPS && wq < -EPS) || (wp < -EPS && wq > EPS) {
                out.push(p + (q - p) * (wp / (wp - wq)));
            }
        }
        out
    }
}

/// Kleinster und größter Wert.
fn spanne(werte: impl Iterator<Item = f64>) -> (f64, f64) {
    werte.fold((f64::MAX, f64::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)))
}
fn kreuz(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}
/// Konvexe Hülle gegen den Uhrzeigersinn.
fn huelle(mut p: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    p.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    p.dedup_by(|a, b| (a[0] - b[0]).abs() < EPS && (a[1] - b[1]).abs() < EPS);
    let kette = |punkte: &mut dyn Iterator<Item = [f64; 2]>| {
        let mut k: Vec<[f64; 2]> = Vec::new();
        for q in punkte {
            while k.len() > 1 && kreuz(k[k.len() - 2], k[k.len() - 1], q) <= EPS * EPS {
                k.pop();
            }
            k.push(q);
        }
        k.pop();
        k
    };
    let mut out = kette(&mut p.iter().copied());
    out.extend(kette(&mut p.iter().rev().copied()));
    out
}
/// Schneidet an einer Achse: behält `q[achse] · vorzeichen <= grenze · vorzeichen`.
fn halbebene(p: &[[f64; 2]], achse: usize, grenze: f64, vorzeichen: f64) -> Vec<[f64; 2]> {
    let mut out = Vec::with_capacity(p.len() + 1);
    let lage = |q: &[f64; 2]| (grenze - q[achse]) * vorzeichen;
    for (i, a) in p.iter().enumerate() {
        let b = &p[(i + 1) % p.len()];
        let (la, lb) = (lage(a), lage(b));
        if la >= 0. {
            out.push(*a);
        }
        if (la > EPS && lb < -EPS) || (la < -EPS && lb > EPS) {
            let t = la / (la - lb);
            out.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
        }
    }
    out
}
fn inhalt(p: &[[f64; 2]]) -> f64 {
    let n = p.len();
    (0..n).map(|i| p[i][0] * p[(i + 1) % n][1] - p[(i + 1) % n][0] * p[i][1]).sum::<f64>() * 0.5
}
/// Liegt die Kante auf dem Rand der Hülle?
fn am_rand(huelle: &[[f64; 2]], a: [f64; 2], b: [f64; 2]) -> bool {
    let nah = |p: [f64; 2], q: [f64; 2], x: [f64; 2]| {
        let l = (q[0] - p[0]).hypot(q[1] - p[1]);
        l > EPS && (kreuz(p, q, x) / l).abs() < 1e-6
    };
    (0..huelle.len()).any(|i| {
        let (p, q) = (huelle[i], huelle[(i + 1) % huelle.len()]);
        nah(p, q, a) && nah(p, q, b)
    })
}

/// Wände, Schachtwände und die Decke über Geschoss `i`.
fn hindernisse(house: &House, doc: &Doc, book: &Book, i: usize) -> Vec<Hindernis> {
    let z = house.z(i);
    let mut out = Vec::new();
    for w in house.doc(doc, i).items.iter().filter(|w| w.kind == Kind::Wall) {
        let d = w.b - w.a;
        let l = w.a.dist(w.b);
        if l < 0.001 {
            continue;
        }
        let n = Pt::new(-d.y, d.x) * (0.5 * w.thick / l);
        let ring = vec![w.a + n, w.b + n, w.b - n, w.a - n];
        out.push(Hindernis { ring, loecher: Vec::new(), unten: 0., oben: w.height });
    }
    let hoehen = crate::teilgeschoss::Hoehen::aus(book);
    for s in book.erschliessung.schaechte.values() {
        out.extend(s.angabe.waende(i, &hoehen).into_iter().map(|k| Hindernis {
            ring: k.ecken.to_vec(),
            loecher: Vec::new(),
            unten: k.unten[0] - z,
            oben: k.oben[0] - z,
        }));
    }
    let Some(f) = house.levels.get(i + 1) else { return out };
    let treppen = house.loecher(i + 1).into_iter();
    let mut loecher: Vec<Vec<Pt>> =
        treppen.map(|(lo, hi)| vec![lo, Pt::new(hi.x, lo.y), hi, Pt::new(lo.x, hi.y)]).collect();
    loecher.extend(crate::teilgeschoss::platte::loecher(book, i + 1));
    let oben = house.z(i + 1) - z;
    out.push(Hindernis { ring: f.plate.outline.clone(), loecher, unten: oben - f.plate.depth(), oben });
    for d in book.decken.auf_ebene(i + 1) {
        let offen = d.oeffnungen.iter().filter(|o| o.schichten.is_none());
        out.push(Hindernis {
            ring: d.kontur.clone(),
            loecher: offen.map(|o| o.kontur.clone()).collect(),
            unten: d.unterkante - z,
            oben: d.unterkante + d.typ.dicke() - z,
        });
    }
    out
}

/// Umriss einer Stufe in Blickrichtung.
fn umriss(blick: &Blick, s: &Stair, t: &Abschnitt, j: usize, rise: f64, platte: f64) -> Option<(Vec<Pt>, Vec<[f64; 2]>)> {
    let ring = blick.dahinter(&t.ecken);
    if ring.len() < 3 || ring.iter().all(|q| blick.w(*q) < EPS) {
        return None;
    }
    let oben = (j + 1) as f64 * rise;
    let podest = s.art.bauart.laufplatte().max(0.04);
    let unten = |q: Pt| {
        if t.podest { oben - podest } else { ((j as f64 + t.anteil(q)) * rise - platte).max(0.) }
    };
    let h = huelle(ring.iter().flat_map(|&q| [[blick.u(q), unten(q)], [blick.u(q), oben]]).collect());
    (h.len() > 2 && inhalt(&h) > 1e-6).then_some((ring, h))
}

/// Höhenbereiche ohne die verdeckten Intervalle.
fn frei(mut zu: Vec<(f64, f64)>, unten: f64, oben: f64) -> Vec<(f64, f64)> {
    zu.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out = Vec::new();
    let mut z = unten;
    for (a, b) in zu {
        if a > z + EPS {
            out.push((z, a.min(oben)));
        }
        z = z.max(b);
        if z >= oben {
            return out;
        }
    }
    out.push((z, oben));
    out
}

/// Sichtbare Stufen aller Treppen, die in Geschoss `i` beginnen, von hinten
/// nach vorn. `rahmen` begrenzt die Zeichnung längs der Schnittlinie.
pub(super) fn sichtbar(
    house: &House,
    doc: &Doc,
    book: &Book,
    p: &Profil,
    i: usize,
    rahmen: (f64, f64),
) -> Vec<Flaeche> {
    sichtbar_mit(house, doc, book, p, i, rahmen, |_, _| LAUFPLATTE)
}
/// PLN-14: `platte` liefert die lotrechte Dicke der Laufplatte aus Treppe und
/// Steigung.
pub(super) fn sichtbar_mit(
    house: &House,
    doc: &Doc,
    book: &Book,
    p: &Profil,
    i: usize,
    rahmen: (f64, f64),
    platte: impl Fn(&Stair, f64) -> f64,
) -> Vec<Flaeche> {
    if p.len < 1e-6 || i + 1 >= house.levels.len() {
        return Vec::new();
    }
    let blick = Blick::neu(p);
    let rahmen = (rahmen.0.max(0.), rahmen.1.min(p.len));
    let mut stufen = Vec::new();
    for s in house.laeufe(i).filter(|s| s.rises > 1) {
        let rise = s.height(house) / s.rises as f64;
        for (j, t) in s.abschnitte().iter().enumerate() {
            let Some((ring, h)) = umriss(&blick, s, t, j, rise, platte(s, rise)) else { continue };
            let mitte = ring.iter().map(|q| blick.w(*q)).sum::<f64>() / ring.len() as f64;
            stufen.push((mitte, j, t.podest, ring, h));
        }
    }
    if stufen.is_empty() {
        return Vec::new();
    }
    stufen.sort_by(|a, b| b.0.total_cmp(&a.0));
    let davor = hindernisse(house, doc, book, i);
    let mut out = Vec::new();
    for (_, stufe, podest, ring, h) in stufen {
        let (u0, u1) = spanne(h.iter().map(|q| q[0]));
        let (z0, z1) = spanne(h.iter().map(|q| q[1]));
        let (u0, u1) = (u0.max(rahmen.0), u1.min(rahmen.1));
        let weit = spanne(ring.iter().map(|q| blick.w(*q))).1 + 1.;
        let nah: Vec<&Hindernis> = davor
            .iter()
            .filter(|x| {
                let (a, b) = spanne(x.ring.iter().map(|q| blick.u(*q)));
                let (vorn, hinten) = spanne(x.ring.iter().map(|q| blick.w(*q)));
                a < u1 && b > u0 && vorn < weit && hinten > 0. && x.unten < z1 && x.oben > z0
            })
            .collect();
        let mut stellen = vec![u0, u1];
        for x in &nah {
            let punkte = x.ring.iter().chain(x.loecher.iter().flatten());
            stellen.extend(punkte.map(|q| blick.u(*q)).filter(|u| *u > u0 && *u < u1));
        }
        stellen.sort_by(f64::total_cmp);
        stellen.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
        // Nachbarn mit gleicher Verdeckung bleiben eine Fläche ohne Naht.
        let mut stuecke: Vec<(f64, f64, Vec<(f64, f64)>)> = Vec::new();
        for paar in stellen.windows(2) {
            let m = (paar[0] + paar[1]) * 0.5;
            let Some(hier) = blick.abstand(&ring, &[], m, weit) else { continue };
            let zu = nah
                .iter()
                .filter(|x| blick.abstand(&x.ring, &x.loecher, m, weit).is_some_and(|w| w <= hier + EPS))
                .map(|x| (x.unten, x.oben))
                .collect();
            let offen = frei(zu, z0, z1);
            match stuecke.last_mut() {
                Some(s) if s.1 == paar[0] && s.2 == offen => s.1 = paar[1],
                _ => stuecke.push((paar[0], paar[1], offen)),
            }
        }
        for (a, b, offen) in stuecke {
            for (u, o) in offen {
                let q = halbebene(&h, 0, a, -1.);
                let q = halbebene(&q, 0, b, 1.);
                let q = halbebene(&q, 1, u, -1.);
                let q = halbebene(&q, 1, o, 1.);
                if q.len() < 3 || inhalt(&q) < 1e-6 {
                    continue;
                }
                let kanten = (0..q.len())
                    .map(|k| [q[k], q[(k + 1) % q.len()]])
                    .filter(|[a, b]| am_rand(&h, *a, *b))
                    .collect();
                out.push(Flaeche { stufe, podest, ecken: q, kanten });
            }
        }
    }
    out
}

/// Zeichnet die Ansicht und liefert die belegten Breiten auf Höhe der
/// Raumstempel.
pub(super) fn zeichnen(b: &mut Bild, v: &Page, teile: &[Flaeche]) -> Vec<(f32, f32)> {
    let mitte = (v.top + v.ff) * 0.5;
    let mut belegt = Vec::new();
    for t in teile {
        let q: Vec<[f32; 2]> = t.ecken.iter().map(|q| [v.x(q[0]), v.y(q[1])]).collect();
        b.poly(&q, if t.podest { PODEST } else { STUFE }, NONE, 0.);
        for [a, c] in &t.kanten {
            b.line([v.x(a[0]), v.y(a[1])], [v.x(c[0]), v.y(c[1])], 0.65, FINE);
        }
        let (l, r) = spanne(q.iter().map(|q| q[0] as f64));
        let (o, u) = spanne(q.iter().map(|q| q[1] as f64));
        if (o as f32) < mitte + 23. && u as f32 > mitte - 23. {
            belegt.push((l as f32, r as f32));
        }
    }
    belegt
}

#[cfg(test)]
mod tests;
