//! LAND-12 · Schnitte durch Bestand und Planung.
//!
//! Zwei Schnitte durch die Mitte des größten Gebäudes entstehen von selbst:
//! A-A von Nord nach Süd und B-B von West nach Ost der Zeichnung. Eigene Linien
//! kommen dazu. Bei Hanglagen quer zum Raster zeigt eine eigene Linie mehr.
use super::lagebild::{Kote, Lagebild};
use super::*;
use crate::gelaende::erdarbeit::hanghaus::formen::koordination::{Oberflaeche, Zuege};

pub(crate) const AUTOMATISCH: [&str; 2] = ["A-A", "B-B"];

/// Leitung, die den Schnitt quert.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Querung {
    pub station: f64,
    pub kennung: String,
    pub kote: Option<Kote>,
    pub farbe: u32,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Schnitt {
    pub name: String,
    pub von: Pt,
    pub bis: Pt,
    pub bestand: Zuege,
    /// Nur mit einer Geländeplanung.
    pub planung: Option<Zuege>,
    /// Abschnitte innerhalb der Gebäude, mit Kennung.
    pub gebaeude: Vec<([f64; 2], String)>,
    pub querungen: Vec<Querung>,
    /// Abtrag und Auftrag in m² Schnittfläche.
    pub flaechen: Option<[f64; 2]>,
    /// Das Gelände ist nicht auf der ganzen Länge aufgenommen.
    pub luecken: bool,
}
impl Schnitt {
    pub(crate) fn laenge(&self) -> f64 {
        self.von.dist(self.bis)
    }
}

/// Höhe an einer Station, ohne Gelände keine.
pub(crate) fn hoehe(z: &[Vec<[f64; 2]>], s: f64) -> Option<f64> {
    z.iter().flat_map(|z| z.windows(2)).find_map(|w| {
        let ([a, x], [b, y]) = (w[0], w[1]);
        (a <= s && s <= b).then(|| if b - a < 1e-9 { x } else { x + (y - x) * (s - a) / (b - a) })
    })
}
/// Flächen zwischen zwei Profilen: unter dem ersten Abtrag, darüber Auftrag.
/// Gezählt wird nur, wo beide bekannt sind.
pub(crate) fn flaechen(alt: &[Vec<[f64; 2]>], neu: &[Vec<[f64; 2]>]) -> [f64; 2] {
    let mut s: Vec<f64> = alt.iter().chain(neu).flatten().map(|p| p[0]).collect();
    s.sort_by(f64::total_cmp);
    s.dedup_by(|a, b| (*a - *b).abs() < 1e-7);
    let (mut ab, mut auf) = (0., 0.);
    for w in s.windows(2) {
        let lang = w[1] - w[0];
        // Zwei Werte innerhalb der Strecke bestimmen die Gerade auch an Sprüngen.
        let d = [0.25, 0.75].map(|u| {
            let x = w[0] + lang * u;
            hoehe(neu, x).zip(hoehe(alt, x)).map(|(n, a)| n - a)
        });
        let [Some(p), Some(q)] = d else { continue };
        let (a, b) = (1.5 * p - 0.5 * q, 1.5 * q - 0.5 * p);
        let mut zaehlen = |f: f64| if f < 0. { ab -= f } else { auf += f };
        if a * b < 0. {
            let t = lang * a / (a - b);
            zaehlen(a * t / 2.);
            zaehlen(b * (lang - t) / 2.);
        } else {
            zaehlen((a + b) * lang / 2.);
        }
    }
    [ab, auf]
}

fn innen(p: Pt, r: &[Pt]) -> bool {
    let mut c = false;
    for i in 0..r.len() {
        let (a, b) = (r[i], r[(i + 1) % r.len()]);
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (b.x - a.x) * (p.y - a.y) / (b.y - a.y) {
            c = !c;
        }
    }
    c
}
/// Anteil auf der Strecke, an dem sie die Kante trifft.
fn treffer(a: Pt, b: Pt, [c, d]: [Pt; 2]) -> Option<f64> {
    let (u, v, w) = (b - a, d - c, c - a);
    let n = u.x * v.y - u.y * v.x;
    if n.abs() < 1e-12 {
        return None;
    }
    let (s, t) = ((w.x * v.y - w.y * v.x) / n, (w.x * u.y - w.y * u.x) / n);
    ((-1e-9..=1. + 1e-9).contains(&s) && (-1e-9..=1. + 1e-9).contains(&t)).then_some(s.clamp(0., 1.))
}
/// Abschnitte der Strecke innerhalb eines Umrisses, als Anteile.
fn abschnitte(a: Pt, b: Pt, ring: &[Pt]) -> Vec<[f64; 2]> {
    let n = ring.len();
    let mut s: Vec<f64> = (0..n).filter_map(|i| treffer(a, b, [ring[i], ring[(i + 1) % n]])).chain([0., 1.]).collect();
    s.sort_by(f64::total_cmp);
    s.dedup_by(|x, y| (*x - *y).abs() < 1e-9);
    let mut out: Vec<[f64; 2]> = vec![];
    for w in s.windows(2) {
        if innen(a + (b - a) * ((w[0] + w[1]) / 2.), ring) {
            match out.last_mut() {
                Some(l) if (l[1] - w[0]).abs() < 1e-9 => l[1] = w[1],
                _ => out.push([w[0], w[1]]),
            }
        }
    }
    out
}
fn rahmen(r: &[Pt]) -> Option<[Pt; 2]> {
    let mut i = r.iter().copied();
    let erst = i.next()?;
    Some(i.fold([erst; 2], |[lo, hi], p| [Pt::new(lo.x.min(p.x), lo.y.min(p.y)), Pt::new(hi.x.max(p.x), hi.y.max(p.y))]))
}

fn neu(l: &Lagebild, book: &Book, name: &str, von: Pt, bis: Pt) -> R<Schnitt> {
    let k = book.site.koordination()?;
    let lang = von.dist(bis);
    let bestand = k.profil(Oberflaeche::Bestand, von, bis);
    let planung = l.planung.as_ref().map(|_| k.profil(Oberflaeche::Planung, von, bis));
    let mut gebaeude: Vec<([f64; 2], String)> = l
        .gebaeude
        .iter()
        .flat_map(|g| abschnitte(von, bis, &g.ring).into_iter().map(|a| (a.map(|t| t * lang), g.kennung.clone())))
        .collect();
    gebaeude.sort_by(|a, b| a.0[0].total_cmp(&b.0[0]));
    let mut querungen = vec![];
    for z in &l.leitungen {
        for w in z.punkte.windows(2) {
            let ((a, ka), (b, kb)) = (w[0], w[1]);
            let (Some(s), Some(t)) = (treffer(von, bis, [a, b]), treffer(a, b, [von, bis])) else { continue };
            // Beide Enden brauchen dieselbe Art von Höhe.
            let kote = ka.zip(kb).filter(|(p, q)| p.bezug == q.bezug).map(|(p, q)| Kote { z: p.z + (q.z - p.z) * t, bezug: p.bezug });
            let q = Querung { station: s * lang, kennung: z.kennung.clone(), kote, farbe: z.farbe };
            if !querungen.iter().any(|p: &Querung| p.kennung == q.kennung && (p.station - q.station).abs() < 1e-6) {
                querungen.push(q);
            }
        }
    }
    querungen.sort_by(|a, b| a.station.total_cmp(&b.station));
    let flaechen = planung.as_ref().map(|p| flaechen(&bestand, p));
    let bekannt: f64 = bestand.iter().filter_map(|z| Some(z.last()?[0] - z.first()?[0])).sum();
    Ok(Schnitt { name: name.into(), von, bis, bestand, planung, gebaeude, querungen, flaechen, luecken: bekannt < lang - 0.001 })
}

pub(super) fn schnitte(l: &Lagebild, book: &Book) -> R<Vec<Schnitt>> {
    let Some([lo, hi]) = rahmen(&l.grenze).filter(|_| l.bestand.is_some()) else { return Ok(vec![]) };
    let groesstes = l.gebaeude.iter().max_by(|a, b| lagebild::flaeche(&a.ring).total_cmp(&lagebild::flaeche(&b.ring)));
    let [a, b] = groesstes.and_then(|g| rahmen(&g.ring)).unwrap_or([lo, hi]);
    let m = Pt::new(((a.x + b.x) / 2.).clamp(lo.x, hi.x), ((a.y + b.y) / 2.).clamp(lo.y, hi.y));
    let mut out = vec![];
    let ganz = [(Pt::new(m.x, lo.y), Pt::new(m.x, hi.y)), (Pt::new(lo.x, m.y), Pt::new(hi.x, m.y))];
    for (name, (von, bis)) in AUTOMATISCH.into_iter().zip(ganz) {
        // Der Schnitt endet an der Grenze der Aufnahme.
        let teile = abschnitte(von, bis, &l.grenze);
        let (Some(s), Some(e)) = (teile.first(), teile.last()) else { continue };
        let an = |t: f64| von + (bis - von) * t;
        out.push(neu(l, book, name, an(s[0]), an(e[1]))?);
    }
    for s in &book.site.lageplan.schnitte {
        out.push(neu(l, book, &s.name, Pt::new(s.von[0], s.von[1]), Pt::new(s.bis[0], s.bis[1]))?);
    }
    Ok(out)
}
