//! LAND-13 · Körper der Umgebung für die vorhandene 3D-Ansicht.
//!
//! Gebäude mit belegter Höhe erscheinen als einfacher Körper bis zum First,
//! die Dachform ist unbekannt. Fehlt eine Höhe, gilt eine Annahme nur für die
//! Darstellung. Sie hat eine eigene Farbe, wird gezählt und nie gespeichert.
use super::*;
use crate::baukoerper::Face;
use crate::gelaende::{hoehenfeld::Hoehenfeld, Site};

/// Angenommene Höhen über Boden, nur für die Darstellung.
pub(crate) const HAUS_OHNE_HOEHE: f64 = 6.;
pub(crate) const BAUM_OHNE_HOEHE: f64 = 8.;
/// Symbolbreiten, die Quellen nennen keine.
const STRASSE_BREIT: f64 = 4.;
const BACH_BREIT: f64 = 2.;
/// Weiter entfernte Objekte bleiben im Lageplan.
pub(crate) const REICHWEITE: f64 = 500.;
const DREIECKE: usize = 20_000;
/// Straßen folgen dem Gelände in Stücken dieser Länge.
const STUECK: f64 = 5.;
/// So weit darf ein in den Garten übernommener Baum neben seinem Objekt stehen.
const GLEICHER_ORT: f64 = 0.05;

type Farbe = [u8; 3];
pub(crate) const HAUS: Farbe = [158, 134, 118];
const DACHZONE: Farbe = [188, 170, 158];
pub(crate) const KRONE: Farbe = [72, 122, 76];
const STAMM: Farbe = [112, 88, 66];
/// Blasses Gelb heißt überall: Höhe angenommen.
pub(crate) const ANGENOMMEN: Farbe = [232, 214, 150];
const STRASSE: Farbe = [128, 132, 140];
const WASSER: Farbe = [92, 142, 196];

/// Ein gezeigtes Objekt mit Höhen über Projekt-Null. Ort und Höhen dienen
/// dem Vergleich mit dem Lageplan in den Tests.
#[cfg_attr(not(test), allow(dead_code))]
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Gezeigt {
    pub name: String,
    pub ort: Pt,
    pub unten: f64,
    pub oben: f64,
    pub angenommen: bool,
}
/// Was von einer sichtbaren Ebene in 3D erscheint.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Ebenenbild {
    pub name: String,
    /// Nur Gebäude und Bäume haben Höhen.
    pub gezeigt: Vec<Gezeigt>,
    /// Etwa ein Gebäude, das nur als Linie vorliegt.
    pub ohne_koerper: usize,
    pub entfernt: usize,
    /// LAND-09 · Übernommene Bäume, für die der Garten zuständig ist.
    pub im_garten: usize,
}
impl Ebenenbild {
    pub(crate) fn angenommen(&self) -> usize {
        self.gezeigt.iter().filter(|g| g.angenommen).count()
    }
}
#[derive(Clone, Debug, Default)]
pub(crate) struct Umfeld {
    pub flaechen: Vec<Face>,
    pub ebenen: Vec<Ebenenbild>,
}

/// Arten mit einem Körper oder einer Fläche in 3D.
pub(crate) fn raeumlich(a: Ebenenart) -> bool {
    !matches!(a, Ebenenart::Luftbild | Ebenenart::Vermessung)
}

struct Boden<'a> {
    feld: Option<Hoehenfeld<'a>>,
    null: f64,
}
impl Boden<'_> {
    /// Aufgenommenes Gelände über Projekt-Null.
    fn aufgenommen(&self, p: Pt) -> Option<f64> {
        self.feld.as_ref()?.gelaende(p).map(|z| z - self.null)
    }
    /// Außerhalb gilt der nächste Geländerand, ganz ohne Gelände Projekt-Null.
    fn hoehe(&self, p: Pt) -> f64 {
        self.aufgenommen(p).or_else(|| self.feld.as_ref().map(|f| f.rand(p) - self.null)).unwrap_or(0.)
    }
}

/// Umgebung der sichtbaren Ebenen in lokalen Metern. Leer ohne Lage.
pub(crate) fn bilden(site: &Site) -> Umfeld {
    let mut out = Umfeld::default();
    let Some((g, lage)) = site.grundstueck.as_deref().and_then(|g| Some((g, g.lage?))) else { return out };
    if !g.ebenen.iter().any(|e| e.sichtbar && raeumlich(e.art)) {
        return out;
    }
    let boden = Boden { feld: site.hoehenfeld(), null: site.projektnull() };
    let garten = site.garten_statt_umgebung();
    let mut liste = Vec::new();
    for e in g.ebenen.iter().filter(|e| e.sichtbar && raeumlich(e.art)) {
        let ix = out.ebenen.len();
        out.ebenen.push(Ebenenbild { name: e.name.clone(), ..Default::default() });
        for o in &e.objekte {
            let mut punkte: Vec<Pt> = o.punkte.iter().map(|&p| lage.lokal(p)).collect();
            if !punkte.iter().all(|p| p.x.is_finite() && p.y.is_finite()) {
                continue;
            }
            let uebernommen = |(ebene, objekt, ort): &(String, String, Pt)| *ebene == e.name && *objekt == o.name && ort.dist(punkte[0]) <= GLEICHER_ORT;
            if e.art == Ebenenart::Baum && o.form == Form::Punkt && garten.iter().any(uebernommen) {
                out.ebenen[ix].im_garten += 1;
                continue;
            }
            if o.form == Form::Flaeche && signiert(&punkte) < 0. {
                punkte.reverse();
            }
            liste.push((abstand(&punkte, o.form == Form::Flaeche), ix, e.art, o, punkte));
        }
    }
    // Reicht die Zahl der Dreiecke nicht, bleibt das Nächste stehen.
    liste.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (weit, ix, art, o, punkte) in liste {
        let mut neu = Vec::new();
        let ergebnis = if weit > REICHWEITE { None } else { Some(objekt(art, o, &punkte, &boden, &mut neu)) };
        let bild = &mut out.ebenen[ix];
        match ergebnis {
            Some(_) if out.flaechen.len() + neu.len() > DREIECKE => bild.entfernt += 1,
            None => bild.entfernt += 1,
            Some(Teil::Ohne) => bild.ohne_koerper += 1,
            Some(Teil::Flach) => out.flaechen.extend(neu),
            Some(Teil::Hoch(g)) => {
                bild.gezeigt.push(g);
                out.flaechen.extend(neu);
            }
        }
    }
    out
}

enum Teil {
    Ohne,
    Flach,
    Hoch(Gezeigt),
}

fn objekt(art: Ebenenart, o: &Objekt, punkte: &[Pt], boden: &Boden, out: &mut Vec<Face>) -> Teil {
    let hoch = |ort: Pt, unten: f64, oben: f64, angenommen| Teil::Hoch(Gezeigt { name: o.name.clone(), ort, unten, oben, angenommen });
    let z = |h: Option<f64>| h.map(|h| h - boden.null);
    match (art, o.form) {
        (Ebenenart::Nachbar, Form::Flaeche) => {
            // Am Hang reicht der Körper bis zum tiefsten Geländepunkt.
            let tief = punkte.iter().filter_map(|&p| boden.aufgenommen(p)).fold(f64::INFINITY, f64::min);
            let gesucht = || punkte.iter().map(|&p| boden.hoehe(p)).fold(f64::INFINITY, f64::min);
            let unten = z(o.hoehen.gelaende).unwrap_or_else(gesucht);
            let (unten, oben, angenommen) = hoehen(unten, z(o.hoehen.oben), HAUS_OHNE_HOEHE);
            let fuss = unten.min(tief);
            let traufe = z(o.hoehen.traufe).filter(|t| !angenommen && *t > fuss && *t < oben);
            let farben = if angenommen { [ANGENOMMEN; 2] } else { [HAUS, DACHZONE] };
            if !prisma(punkte, fuss, traufe, oben, farben, out) {
                return Teil::Ohne;
            }
            hoch(mitte(punkte), unten, oben, angenommen)
        }
        (Ebenenart::Baum, Form::Punkt) => {
            let p = punkte[0];
            let (unten, oben, angenommen) = hoehen(z(o.hoehen.gelaende).unwrap_or_else(|| boden.hoehe(p)), z(o.hoehen.oben), BAUM_OHNE_HOEHE);
            baum(p, unten, oben, if angenommen { [ANGENOMMEN; 2] } else { [STAMM, KRONE] }, out);
            hoch(p, unten, oben, angenommen)
        }
        (Ebenenart::Strasse | Ebenenart::Gewaesser, Form::Linie | Form::Flaeche) => {
            let (breite, farbe, hub) = if art == Ebenenart::Strasse { (STRASSE_BREIT, STRASSE, 0.06) } else { (BACH_BREIT, WASSER, 0.04) };
            if o.form == Form::Linie {
                band(punkte, breite, hub, farbe, boden, out);
            } else {
                for t in dreiecke(punkte) {
                    out.push(Face { points: t.map(|p| (p, boden.hoehe(p) + hub)), color: farbe });
                }
            }
            if out.is_empty() { Teil::Ohne } else { Teil::Flach }
        }
        _ => Teil::Ohne,
    }
}
/// Fuß und oberster Punkt. Liegt das Gelände über der belegten Höhe, bleibt
/// die belegte Höhe stehen und der Fuß ist die Annahme.
fn hoehen(unten: f64, oben: Option<f64>, annahme: f64) -> (f64, f64, bool) {
    match oben {
        Some(oben) if oben > unten + 0.1 => (unten, oben, false),
        Some(oben) => (oben - annahme, oben, true),
        None => (unten, unten + annahme, true),
    }
}

fn signiert(r: &[Pt]) -> f64 {
    let o = r[0];
    (0..r.len())
        .map(|i| {
            let (a, b) = (r[i] - o, r[(i + 1) % r.len()] - o);
            a.x * b.y - a.y * b.x
        })
        .sum::<f64>()
        * 0.5
}
/// Dreiecke eines einfachen Rings mit positivem Umlaufsinn.
fn dreiecke(r: &[Pt]) -> Vec<[Pt; 3]> {
    let o = r[0];
    let xy: Vec<f64> = r.iter().flat_map(|&p| [p.x - o.x, p.y - o.y]).collect();
    let Ok(t) = earcutr::earcut(&xy, &[], 2) else { return vec![] };
    t.chunks_exact(3)
        .map(|t| [r[t[0]], r[t[1]], r[t[2]]])
        .map(|t| if signiert(&t) < 0. { [t[0], t[2], t[1]] } else { t })
        .collect()
}
fn mitte(r: &[Pt]) -> Pt {
    r.iter().fold(Pt::default(), |a, &b| a + b) * (1. / r.len() as f64)
}
/// Kürzester Abstand der Strecke vom lokalen Ursprung.
fn zur_strecke(a: Pt, b: Pt) -> f64 {
    let d = b - a;
    let t = (-(a.x * d.x + a.y * d.y) / (d.x * d.x + d.y * d.y).max(1e-12)).clamp(0., 1.);
    (a + d * t).dist(Pt::default())
}
fn abstand(p: &[Pt], ring: bool) -> f64 {
    if p.len() == 1 {
        return p[0].dist(Pt::default());
    }
    let zu = ring.then(|| (p[p.len() - 1], p[0]));
    p.windows(2).map(|w| (w[0], w[1])).chain(zu).map(|(a, b)| zur_strecke(a, b)).fold(f64::INFINITY, f64::min)
}

/// Geschlossener Körper über einem Umriss mit positivem Umlaufsinn.
fn prisma(r: &[Pt], fuss: f64, traufe: Option<f64>, oben: f64, [wand, dach]: [Farbe; 2], out: &mut Vec<Face>) -> bool {
    let deckel = dreiecke(r);
    if deckel.is_empty() {
        return false;
    }
    for t in deckel {
        out.push(Face { points: t.map(|p| (p, oben)), color: if traufe.is_some() { dach } else { wand } });
        out.push(Face { points: [t[0], t[2], t[1]].map(|p| (p, fuss)), color: wand });
    }
    let zonen = match traufe {
        Some(t) => vec![(fuss, t, wand), (t, oben, dach)],
        None => vec![(fuss, oben, wand)],
    };
    for (u, o, farbe) in zonen {
        for i in 0..r.len() {
            let (a, b) = (r[i], r[(i + 1) % r.len()]);
            out.push(Face { points: [(a, u), (b, u), (b, o)], color: farbe });
            out.push(Face { points: [(a, u), (b, o), (a, o)], color: farbe });
        }
    }
    true
}
/// Stamm und Krone als Zeichen. Der Kronendurchmesser ist nicht bekannt.
fn baum(p: Pt, unten: f64, oben: f64, [stamm, krone]: [Farbe; 2], out: &mut Vec<Face>) {
    let h = oben - unten;
    let kreis = |n: usize, r: f64| -> Vec<Pt> {
        (0..n)
            .map(|i| {
                let (s, c) = (i as f64 / n as f64 * std::f64::consts::TAU).sin_cos();
                p + Pt::new(c, s) * r
            })
            .collect()
    };
    let r = kreis(4, (0.02 * h).clamp(0.08, 0.4));
    let ansatz = unten + 0.3 * h;
    for i in 0..4 {
        let (a, b) = (r[i], r[(i + 1) % 4]);
        out.push(Face { points: [(a, unten), (b, unten), (b, ansatz)], color: stamm });
        out.push(Face { points: [(a, unten), (b, ansatz), (a, ansatz)], color: stamm });
    }
    let r = kreis(8, (0.25 * h).clamp(0.4, 5.));
    let bauch = unten + 0.55 * h;
    for i in 0..8 {
        let (a, b) = (r[i], r[(i + 1) % 8]);
        out.push(Face { points: [(a, bauch), (b, bauch), (p, oben)], color: krone });
        out.push(Face { points: [(b, bauch), (a, bauch), (p, ansatz - 0.05 * h)], color: krone });
    }
}
/// Band entlang einer Linie, knapp über dem Gelände.
fn band(linie: &[Pt], breite: f64, hub: f64, farbe: Farbe, boden: &Boden, out: &mut Vec<Face>) {
    let mut flach = |a: Pt, b: Pt, c: Pt| {
        let (u, v) = (b - a, c - a);
        let doppelt = u.x * v.y - u.y * v.x;
        if doppelt.abs() < 1e-9 {
            return;
        }
        let t = if doppelt > 0. { [a, b, c] } else { [a, c, b] };
        out.push(Face { points: t.map(|p| (p, boden.hoehe(p) + hub)), color: farbe });
    };
    let mut vorher: Option<[Pt; 2]> = None;
    for w in linie.windows(2) {
        let d = w[1] - w[0];
        let l = w[0].dist(w[1]);
        if l < 1e-6 || zur_strecke(w[0], w[1]) > REICHWEITE {
            vorher = None;
            continue;
        }
        let q = Pt::new(-d.y, d.x) * (0.5 * breite / l);
        // Außen am Knick bleibt sonst eine Lücke.
        if let Some([links, rechts]) = vorher {
            flach(w[0], links, w[0] + q);
            flach(w[0], rechts, w[0] - q);
        }
        let n = if boden.feld.is_some() { ((l / STUECK).ceil() as usize).clamp(1, 200) } else { 1 };
        for i in 0..n {
            let (a, b) = (w[0] + d * (i as f64 / n as f64), w[0] + d * ((i + 1) as f64 / n as f64));
            flach(a + q, a - q, b - q);
            flach(a + q, b - q, b + q);
        }
        vorher = Some([w[1] + q, w[1] - q]);
    }
}
