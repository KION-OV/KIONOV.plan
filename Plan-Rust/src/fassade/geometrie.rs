//! Fassadenfeld aus dem Gebäudemodell. Bündige Wände der Geschosse ergeben die
//! Länge, Geschosshöhen und Wandköpfe die Höhe, Rohöffnungen die Aussparungen.
//!
//! Koordinaten: s läuft ab dem Anfang der Bezugswand entlang ihrer Achse, z ist
//! die absolute Höhe, d der Abstand von der Wandoberfläche nach außen.
use super::*;
use crate::ausbau::geometrie::ebenen_doc;
use crate::detail::Book;
use crate::kern::{Doc, Item, Kind, Pt};
use crate::schichten::Lage as Wandlage;

pub(crate) const EPS: f64 = 1e-6;
/// Wände bis zu diesem Versatz gelten als bündig und durchgehend.
const BUENDIG: f64 = 0.005;

pub(super) fn dot(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}
pub(super) fn cross(a: Pt, b: Pt) -> f64 {
    a.x * b.y - a.y * b.x
}

/// Abschnitt des Felds vor einer Wand. Die Oberkante läuft gerade von `von`
/// nach `bis`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Strecke {
    pub wand: u32,
    pub von: f64,
    pub bis: f64,
    pub oben: [f64; 2],
}
impl Strecke {
    pub fn oben_bei(&self, s: f64) -> f64 {
        let [a, b] = self.oben;
        a + (b - a) * (s - self.von) / (self.bis - self.von).max(1e-9)
    }
}

/// Fassadenfeld in einem Geschoss.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Feld {
    pub ebene: usize,
    pub unten: f64,
    /// Höchster Punkt der Oberkante.
    pub oben: f64,
    pub strecken: Vec<Strecke>,
}

/// Rohöffnung einschließlich Anschlussfuge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Loch {
    pub id: u32,
    pub x: [f64; 2],
    pub z: [f64; 2],
}
impl Loch {
    pub fn groesser(self, x: f64, z: f64) -> Self {
        Self { id: self.id, x: [self.x[0] - x, self.x[1] + x], z: [self.z[0] - z, self.z[1] + z] }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Lauf {
    /// Anfang der Bezugswand auf der Wandoberfläche.
    pub ursprung: Pt,
    /// Richtung von s.
    pub u: Pt,
    /// Richtung nach außen.
    pub n: Pt,
    pub von: f64,
    pub bis: f64,
    pub felder: Vec<Feld>,
    pub loecher: Vec<Loch>,
    pub hinweise: Vec<String>,
}
impl Lauf {
    pub fn punkt(&self, s: f64, d: f64) -> Pt {
        self.ursprung + self.u * s + self.n * d
    }
    pub fn laenge(&self) -> f64 {
        self.bis - self.von
    }
    pub fn schraeg(&self) -> bool {
        self.felder.iter().flat_map(|f| &f.strecken).any(|s| (s.oben[0] - s.oben[1]).abs() > EPS)
    }
}

fn hoehe(book: &Book, ix: usize) -> f64 {
    book.house.as_ref().map_or(0., |h| h.z(ix))
}

/// Bezugsebene der Fassade während der Auswertung.
struct Ebene<'a> {
    doc: &'a Doc,
    book: &'a Book,
    o: Pt,
    u: Pt,
    n: Pt,
}

/// Wand im Feld mit ihren Öffnungen.
struct Fund {
    strecke: Strecke,
    loecher: Vec<Loch>,
}

impl Ebene<'_> {
    fn s(&self, p: Pt) -> f64 {
        dot(p - self.o, self.u)
    }
    fn buendig(&self, w: &Item) -> bool {
        let l = w.a.dist(w.b);
        l > EPS
            && cross(self.u, (w.b - w.a) * l.recip()).abs() < 1e-5
            && [w.a, w.b].iter().all(|p| (dot(*p - self.o, self.n) + w.thick * 0.5).abs() <= BUENDIG)
    }
    /// Außenkante der Wand bis zu Ecken und Stößen, wie im Wandmodell.
    fn ausdehnung(&self, d: &Doc, w: &Item) -> [f64; 2] {
        let achse = [self.s(w.a), self.s(w.b)];
        let mut iv = [f64::MAX, f64::MIN];
        for t in crate::schichten::einzelwand(d, self.book, w, &[]).iter().flat_map(|q| &q.teile) {
            if !matches!(
                t.lage,
                Wandlage::Aussen | Wandlage::Daemmung | Wandlage::Kern | Wandlage::Innen | Wandlage::Massiv | Wandlage::Sturz
            ) {
                continue;
            }
            for p in t.polygon {
                if dot(p - self.o, self.n).abs() <= BUENDIG + EPS {
                    iv = [iv[0].min(self.s(p)), iv[1].max(self.s(p))];
                }
            }
        }
        if iv[1] - iv[0] > EPS {
            iv
        } else {
            [achse[0].min(achse[1]), achse[0].max(achse[1])]
        }
    }
    fn fund(&self, d: &Doc, ix: usize, w: &Item) -> R<Fund> {
        let z = hoehe(self.book, ix);
        let [von, bis] = self.ausdehnung(d, w);
        let uw = (w.b - w.a) * w.a.dist(w.b).recip();
        // In der Wandform ist 0 die äußere und 1 die innere Oberfläche. Die
        // innere liegt in Richtung der Normalen (−uy, ux).
        let q = if dot(self.n, Pt::new(-uw.y, uw.x)) > 0. { 1. } else { 0. };
        let lokal = |s: f64| dot(self.o + self.u * s - w.a, uw);
        let mut form = None;
        if let Some(p) = self.book.volumes.forms.0.get(&w.id) {
            let dicke = p.end_depth.is_some_and(|t| (t - w.thick).abs() > EPS);
            if p.bow.abs() > 1e-8 || p.lean.abs() > 1e-8 || dicke {
                return Err(format!(
                    "Wand {} ist gebogen, geneigt oder verjüngt. Die Fassade braucht eine ebene, senkrechte Wandfläche.",
                    w.id
                ));
            }
            form = Some((p.head.is_some() || p.end_height.is_some(), p.from_plan(self.doc, self.book, w.id)?));
        }
        let oben = match (&form, &self.book.house) {
            (Some((true, f)), _) => [z + f.top(lokal(von), q), z + f.top(lokal(bis), q)],
            (_, None) => [w.height; 2],
            (_, Some(h)) => {
                let t = if w.height < h.levels[ix].clear - 1e-4 {
                    z + w.height
                } else if ix + 1 < h.levels.len() {
                    h.z(ix + 1)
                } else {
                    h.top()
                };
                [t; 2]
            }
        };
        let loecher = d
            .items
            .iter()
            .filter(|t| t.kind.is_opening() && t.host == w.id)
            .map(|t| {
                let mut x = [self.s(t.a), self.s(t.b)];
                if let Some(h) = form.as_ref().and_then(|(_, f)| f.holes.iter().find(|h| h.id == t.id)) {
                    x = h.interval(q).map(|l| self.s(w.a + uw * l));
                }
                Loch { id: t.id, x: [x[0].min(x[1]), x[0].max(x[1])], z: [z + t.sill, z + t.sill + t.height] }
            })
            .collect();
        Ok(Fund { strecke: Strecke { wand: w.id, von, bis, oben }, loecher })
    }
}

/// Schließt Lücken bis zur Toleranz und entfernt Überdeckungen.
fn anreihen(s: &mut Vec<Strecke>) {
    s.sort_by(|a, b| a.von.total_cmp(&b.von));
    let mut out: Vec<Strecke> = Vec::with_capacity(s.len());
    for mut t in s.drain(..) {
        if let Some(l) = out.last() {
            if t.von < l.bis + BUENDIG {
                let von = l.bis;
                t.oben[0] = t.oben_bei(von);
                t.von = von;
            }
        }
        if t.bis - t.von > EPS {
            out.push(t);
        }
    }
    *s = out;
}

/// Beschneidet die Wandabschnitte auf die Fassadenlänge und verlängert sie an
/// den Rändern um den Überstand.
fn zuschneiden(s: Vec<Strecke>, roh: [f64; 2], netto: [f64; 2]) -> Vec<Strecke> {
    s.into_iter()
        .filter_map(|t| {
            let von = if t.von <= roh[0] + BUENDIG { netto[0] } else { t.von.max(netto[0]) };
            let bis = if t.bis >= roh[1] - BUENDIG { netto[1] } else { t.bis.min(netto[1]) };
            (bis - von > EPS && t.bis > netto[0] && t.von < netto[1]).then(|| Strecke {
                wand: t.wand,
                von,
                bis,
                oben: [t.oben_bei(von), t.oben_bei(bis)],
            })
        })
        .collect()
}

pub(crate) fn lauf(doc: &Doc, book: &Book, f: &Fassade) -> R<Lauf> {
    let start = book.level(f.wand);
    let wand = book
        .plan(doc, f.wand)
        .items
        .iter()
        .find(|i| i.id == f.wand && i.kind == Kind::Wall && i.a.dist(i.b) > EPS)
        .ok_or_else(|| format!("Bezugswand {} fehlt. Zuordnung prüfen.", f.wand))?;
    let u = (wand.b - wand.a) * wand.a.dist(wand.b).recip();
    let n = Pt::new(-u.y, u.x) * f.seite.vorzeichen();
    let e = Ebene { doc, book, o: wand.a + n * (wand.thick * 0.5), u, n };
    let ebenen = book.house.as_ref().map_or(1, |h| h.levels.len());
    let ende = (start + f.geschosse.max(1)).min(ebenen);
    let mut hinweise = Vec::new();
    if start + f.geschosse > ebenen {
        hinweise.push(format!("{} Geschosse gewählt, ab der Bezugswand gibt es {}.", f.geschosse, ebenen - start));
    }
    let (mut roh, mut netto) = ([0.; 2], [0.; 2]);
    let mut felder: Vec<Feld> = Vec::new();
    let mut loecher: Vec<Loch> = Vec::new();
    for ix in start..ende {
        let Some(d) = ebenen_doc(doc, book, ix) else { break };
        let mut strecken = Vec::new();
        let mut hier = Vec::new();
        for w in d.items.iter().filter(|w| w.kind == Kind::Wall && e.buendig(w)) {
            match e.fund(d, ix, w) {
                Ok(t) => {
                    hier.extend(t.loecher.into_iter().map(|l| (t.strecke.wand, l)));
                    strecken.push(t.strecke);
                }
                Err(e) if w.id == f.wand => return Err(e),
                Err(e) => hinweise.push(e),
            }
        }
        if ix == start {
            // Zusammenhängender Zug bündiger Wände um die Bezugswand.
            let mitte = strecken.iter().find(|s| s.wand == f.wand).map(|s| (s.von + s.bis) * 0.5).unwrap_or(0.);
            anreihen(&mut strecken);
            let i = strecken
                .iter()
                .position(|s| s.von <= mitte && s.bis >= mitte)
                .ok_or("Die Bezugswand liegt hinter einer anderen Wand.")?;
            let (mut lo, mut hi) = (i, i);
            while lo > 0 && strecken[lo].von - strecken[lo - 1].bis <= EPS {
                lo -= 1;
            }
            while hi + 1 < strecken.len() && strecken[hi + 1].von - strecken[hi].bis <= EPS {
                hi += 1;
            }
            strecken = strecken[lo..=hi].to_vec();
            roh = [strecken[0].von, strecken[strecken.len() - 1].bis];
            netto = [roh[0] - f.ueberstand[0], roh[1] + f.ueberstand[1]];
            if netto[1] - netto[0] < 0.1 {
                return Err("Nach Abzug der Ränder bleiben weniger als 100 mm Fassadenlänge.".into());
            }
        } else {
            anreihen(&mut strecken);
        }
        let mut strecken = zuschneiden(strecken, roh, netto);
        let unten = hoehe(book, ix) + if ix == start { f.sockel } else { 0. };
        if ix + 1 == ende {
            for s in &mut strecken {
                s.oben = s.oben.map(|z| z + f.oben);
            }
        }
        strecken.retain(|s| s.oben[0].max(s.oben[1]) > unten + 0.05);
        if strecken.is_empty() {
            hinweise.push(format!("{}: keine bündige Wand über der Bezugswand, dort entsteht kein Feld.", book.level_name(ix)));
            continue;
        }
        for (w, l) in hier {
            if l.x[1] > netto[0] + EPS && l.x[0] < netto[1] - EPS && strecken.iter().any(|s| s.wand == w) {
                loecher.push(l.groesser(f.anschluss, f.anschluss));
            }
        }
        let oben = strecken.iter().flat_map(|s| s.oben).fold(f64::MIN, f64::max);
        felder.push(Feld { ebene: ix, unten, oben, strecken });
    }
    if felder.is_empty() {
        return Err("Zwischen Unterkante und Wandkopf bleibt kein Fassadenfeld.".into());
    }
    Ok(Lauf { ursprung: e.o, u, n, von: netto[0], bis: netto[1], felder, loecher, hinweise })
}
