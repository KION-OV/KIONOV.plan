//! Flächen und Höhen der Innenausbauteile einer Ebene. Alle Darstellungen
//! und Mengen lesen nur von hier.
use super::*;
use crate::detail::Book;
use crate::kern::{Doc, Item, Kind};
use crate::platte::decke::{dialog::wand_an, werkzeug::raum_kontur};
use i_overlay::{
    core::{fill_rule::FillRule, overlay_rule::OverlayRule},
    float::single::SingleFloatOverlay,
};

pub(crate) type Ring = Vec<[f64; 2]>;
pub(crate) type Shape = Vec<Ring>;
/// Fläche mit beliebig vielen Teilen und Löchern.
pub(crate) type Flaeche = Vec<Shape>;

const EPS: f64 = 1e-7;

fn signiert(p: &[Pt]) -> f64 {
    let n = p.len();
    if n < 3 {
        return 0.;
    }
    let o = p[0];
    (0..n)
        .map(|i| {
            let (a, b) = (p[i] - o, p[(i + 1) % n] - o);
            a.x * b.y - a.y * b.x
        })
        .sum::<f64>()
        * 0.5
}

fn ring(p: &[Pt]) -> Ring {
    let mut r: Ring = p.iter().map(|q| [q.x, q.y]).collect();
    if signiert(p) < 0. {
        r.reverse();
    }
    r
}

pub(crate) fn aus_kontur(p: &[Pt]) -> Flaeche {
    vec![vec![ring(p)]]
}

fn verknuepfen(a: &Flaeche, b: &Flaeche, regel: OverlayRule) -> Flaeche {
    if a.is_empty() {
        return if regel == OverlayRule::Union && !b.is_empty() { verknuepfen(b, &vec![], regel) } else { vec![] };
    }
    a.overlay_as::<i64>(b, regel, FillRule::NonZero)
}
pub(crate) fn vereinigen(a: &Flaeche, b: &Flaeche) -> Flaeche {
    verknuepfen(a, b, OverlayRule::Union)
}
pub(crate) fn schneiden(a: &Flaeche, b: &Flaeche) -> Flaeche {
    if b.is_empty() {
        return vec![];
    }
    verknuepfen(a, b, OverlayRule::Intersect)
}
pub(crate) fn abziehen(a: &Flaeche, b: &Flaeche) -> Flaeche {
    if b.is_empty() {
        return a.clone();
    }
    verknuepfen(a, b, OverlayRule::Difference)
}

/// Dreiecke mit positivem Umlaufsinn.
pub(crate) fn dreiecke(f: &Flaeche) -> Vec<[Pt; 3]> {
    let mut out = Vec::new();
    for shape in f {
        let mut punkte = Vec::new();
        let mut loecher = Vec::new();
        for (i, r) in shape.iter().enumerate() {
            if i > 0 {
                loecher.push(punkte.len());
            }
            punkte.extend(r.iter().map(|&[x, y]| Pt::new(x, y)));
        }
        let Some(&o) = punkte.first() else { continue };
        let xy: Vec<f64> = punkte.iter().flat_map(|p| [p.x - o.x, p.y - o.y]).collect();
        let Ok(idx) = earcutr::earcut(&xy, &loecher, 2) else { continue };
        for t in idx.chunks_exact(3) {
            let mut tri = [punkte[t[0]], punkte[t[1]], punkte[t[2]]];
            if signiert(&tri) < 0. {
                tri.swap(1, 2);
            }
            if signiert(&tri) > EPS * EPS {
                out.push(tri);
            }
        }
    }
    out
}

pub(crate) fn inhalt(f: &Flaeche) -> f64 {
    dreiecke(f).iter().map(|t| signiert(t)).sum()
}

/// Alle Randkanten der Fläche, Außenrand und Löcher.
pub(crate) fn raender(f: &Flaeche) -> Vec<(Pt, Pt)> {
    let mut out = Vec::new();
    for r in f.iter().flatten() {
        let n = r.len();
        for i in 0..n {
            let (a, b) = (r[i], r[(i + 1) % n]);
            out.push((Pt::new(a[0], a[1]), Pt::new(b[0], b[1])));
        }
    }
    out
}

/// Abschnitte der Strecke A–B in der Fläche als Abstand ab A.
pub(crate) fn strecken(f: &Flaeche, a: Pt, b: Pt) -> Vec<(f64, f64)> {
    let len = a.dist(b);
    if len <= EPS {
        return vec![];
    }
    let u = (b - a) * len.recip();
    let mut iv = Vec::new();
    for t in dreiecke(f) {
        let h = t.map(|p| {
            let d = p - a;
            (u.x * d.y - u.y * d.x, u.x * d.x + u.y * d.y)
        });
        let mut s = Vec::new();
        for i in 0..3 {
            let (p, q) = (h[i], h[(i + 1) % 3]);
            if p.0.abs() <= 1e-12 {
                s.push(p.1);
            }
            if (p.0 > 1e-12 && q.0 < -1e-12) || (p.0 < -1e-12 && q.0 > 1e-12) {
                s.push(p.1 + (q.1 - p.1) * (p.0 / (p.0 - q.0)));
            }
        }
        if s.len() >= 2 {
            let lo = s.iter().copied().fold(f64::MAX, f64::min).max(0.);
            let hi = s.iter().copied().fold(f64::MIN, f64::max).min(len);
            if hi - lo > 1e-9 {
                iv.push((lo, hi));
            }
        }
    }
    iv.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut out: Vec<(f64, f64)> = Vec::new();
    for (l, r) in iv {
        match out.last_mut() {
            Some(last) if l <= last.1 + 1e-6 => last.1 = last.1.max(r),
            _ => out.push((l, r)),
        }
    }
    out.retain(|(l, r)| r - l > 1e-4);
    out
}

/// Grundriss der Ebene. Ohne Gebäude nur Ebene 0.
pub(crate) fn ebenen_doc<'a>(doc: &'a Doc, book: &'a Book, ix: usize) -> Option<&'a Doc> {
    match &book.house {
        Some(h) => h.levels.get(ix).map(|_| h.doc(doc, ix)),
        None => (ix == 0).then_some(doc),
    }
}

/// Höhen der Ebene in absoluten Metern.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Hoehen {
    /// Oberkante Rohdecke.
    pub rohdecke: f64,
    /// Oberkante Fertigfußboden nach Geschossplatte.
    pub ffb: f64,
    /// Fußbodenzone der Geschossplatte.
    pub zone: f64,
    /// Unterkante der Rohdecke darüber.
    pub decke: f64,
}
pub(crate) fn hoehen(doc: &Doc, book: &Book, ix: usize) -> Hoehen {
    match &book.house {
        Some(h) if ix < h.levels.len() => {
            let z = h.z(ix);
            let f = &h.levels[ix];
            Hoehen { rohdecke: z - f.plate.finish, ffb: z, zone: f.plate.finish, decke: z + f.clear }
        }
        // Ohne Gebäude gilt die Standardzone einer Geschossplatte unter FFB ±0.
        _ => {
            let top = doc.items.iter().filter(|i| i.kind == Kind::Wall).map(|i| i.height).fold(0., f64::max);
            let zone = crate::gebaeude::Plate::from_outline(vec![], false).finish;
            Hoehen { rohdecke: -zone, ffb: 0., zone, decke: top }
        }
    }
}

/// Kante der Rauminnenkontur mit der anliegenden Wand.
#[derive(Clone, Debug)]
pub(crate) struct Kante {
    pub a: Pt,
    pub b: Pt,
    /// Richtung in den Raum.
    pub innen: Pt,
    pub wand: Option<u32>,
}

/// Raum unter dem Punkt mit seinen Kanten.
#[derive(Clone, Debug)]
pub(crate) struct Raum {
    pub kontur: Vec<Pt>,
    pub kanten: Vec<Kante>,
}
pub(crate) fn raum(doc: &Doc, punkt: Pt) -> Option<Raum> {
    let kontur = raum_kontur(doc, punkt, false)?;
    let sinn = signiert(&kontur).signum();
    let n = kontur.len();
    let kanten = (0..n)
        .filter_map(|i| {
            let (a, b) = (kontur[i], kontur[(i + 1) % n]);
            let l = a.dist(b);
            (l > 1e-6).then(|| {
                let u = (b - a) * l.recip();
                Kante { a, b, innen: Pt::new(-u.y, u.x) * sinn, wand: wand_an(doc, a, b) }
            })
        })
        .collect();
    Some(Raum { kontur, kanten })
}

/// Aussparung für Türen: durch die ganze Wand und das Band beidseits.
fn tueren(doc: &Doc) -> Flaeche {
    let mut out = Vec::new();
    for t in doc.items.iter().filter(|i| i.kind == Kind::Door) {
        let l = t.a.dist(t.b);
        let host = if t.host != 0 { Some(t.host) } else { wand_an(doc, t.a, t.b) };
        let Some(w) = host.and_then(|id| doc.items.iter().find(|w| w.id == id && w.kind == Kind::Wall)) else {
            continue;
        };
        if l < 1e-6 {
            continue;
        }
        let u = (t.b - t.a) * l.recip();
        let n = Pt::new(-u.y, u.x) * (w.thick * 0.5 + 1.6);
        out.push(vec![ring(&[t.a - n, t.b - n, t.b + n, t.a + n])]);
    }
    out
}

/// Band der Bekleidung von der Wandfläche bis zum Abstand `tiefe`.
fn band(r: &Raum, waende: &[u32], tiefe: f64, ohne: &Flaeche) -> Flaeche {
    if tiefe <= EPS {
        return vec![];
    }
    let mut quads: Flaeche = Vec::new();
    for k in &r.kanten {
        let gewaehlt = match k.wand {
            Some(w) => waende.is_empty() || waende.contains(&w),
            None => false,
        };
        if gewaehlt {
            let n = k.innen * tiefe;
            quads.push(vec![ring(&[k.a, k.b, k.b + n, k.a + n])]);
        }
    }
    if quads.is_empty() {
        return vec![];
    }
    let alle = vereinigen(&quads, &vec![]);
    abziehen(&schneiden(&alle, &aus_kontur(&r.kontur)), ohne)
}

/// Eine Schicht eines Bauteils mit Fläche und Höhenlage.
#[derive(Clone, Debug)]
pub(crate) struct Teil {
    pub schicht: usize,
    pub stoff: Stoff,
    pub name: String,
    pub dicke: f64,
    pub flaeche: Flaeche,
    pub unten: f64,
    pub oben: f64,
}

/// Ausgewertetes Bauteil.
#[derive(Clone, Debug)]
pub(crate) struct Lage {
    pub id: u32,
    pub art: Art,
    pub teile: Vec<Teil>,
    /// Gesamte Grundrissfläche.
    pub umriss: Flaeche,
    pub hoehen: Hoehen,
    /// Wandbekleidung: Abwicklung der Wandfläche in Metern.
    pub laenge: f64,
    /// Wandbekleidung: Abzug für Fenster in m².
    pub fenster: f64,
}

/// Fehlerfall einer Zuordnung, etwa nach einem Umbau.
pub(crate) const VERWAIST: &str = "Kein Raum mehr am Bezugspunkt. Zuordnung prüfen.";

/// Wertet alle Bauteile einer Ebene aus. Böden und Decken enden an den
/// Wandbekleidungen derselben Ebene.
pub(crate) fn ebene(doc: &Doc, book: &Book, ix: usize) -> Vec<(u32, R<Lage>)> {
    let Some(d) = ebenen_doc(doc, book, ix) else {
        return vec![];
    };
    auswerten(d, &book.ausbau, ix, hoehen(doc, book, ix))
}

pub(crate) fn auswerten(d: &Doc, alle: &Innenausbau, ix: usize, h: Hoehen) -> Vec<(u32, R<Lage>)> {
    let ohne = tueren(d);
    let mut out = Vec::new();
    let mut baender: Flaeche = Vec::new();
    for a in alle.auf_ebene(ix).filter(|a| a.art() == Art::Wand) {
        let r = wand(d, a, h, &ohne);
        if let Ok(l) = &r {
            baender.extend(l.umriss.iter().cloned());
        }
        out.push((a.id, r));
    }
    let baender = vereinigen(&baender, &vec![]);
    for a in alle.auf_ebene(ix).filter(|a| a.art() != Art::Wand) {
        out.push((a.id, flaechig(d, a, h, &baender)));
    }
    out.sort_by_key(|(id, _)| *id);
    out
}

fn wand(d: &Doc, a: &Ausbau, h: Hoehen, ohne: &Flaeche) -> R<Lage> {
    let Ort::Raum { punkt } = &a.ort else {
        return Err("Eine Wandbekleidung gehört zu einem Raum.".into());
    };
    let r = raum(d, *punkt).ok_or(VERWAIST)?;
    if let Some(w) = a.waende.iter().find(|w| !r.kanten.iter().any(|k| k.wand == Some(**w))) {
        return Err(format!("Wand {w} begrenzt den Raum nicht. Zuordnung prüfen."));
    }
    let mut teile = Vec::new();
    let mut tiefe = 0.;
    let mut innen: Flaeche = vec![];
    for (i, s) in a.typ.schichten.iter().enumerate() {
        tiefe += s.dicke;
        let aussen = band(&r, &a.waende, tiefe, ohne);
        let f = abziehen(&aussen, &innen);
        innen = aussen;
        teile.push(Teil {
            schicht: i,
            stoff: s.stoff,
            name: s.name.clone(),
            dicke: s.dicke,
            flaeche: f,
            unten: h.rohdecke,
            oben: h.decke,
        });
    }
    if inhalt(&innen) <= 1e-6 {
        return Err("Der Raum hat keine passende Wand für die Bekleidung.".into());
    }
    // Abwicklung entlang der gewählten Kanten ohne Türbreiten.
    let mut laenge = 0.;
    let mut fenster = 0.;
    for k in r.kanten.iter().filter(|k| k.wand.is_some_and(|w| a.waende.is_empty() || a.waende.contains(&w))) {
        let mitte = (k.a + k.b) * 0.5 + k.innen * 0.001;
        let streifen = strecken(&innen, mitte - (k.b - k.a) * 0.5, mitte + (k.b - k.a) * 0.5);
        laenge += streifen.iter().map(|(l, r)| r - l).sum::<f64>();
        for o in d.items.iter().filter(|o| o.kind == Kind::Window) {
            let host = if o.host != 0 { Some(o.host) } else { wand_an(d, o.a, o.b) };
            if host == k.wand && auf_kante(o, k) {
                let oben = (o.sill + o.height).min(h.decke - h.ffb);
                fenster += o.a.dist(o.b) * (oben - o.sill.max(h.rohdecke - h.ffb)).max(0.);
            }
        }
    }
    Ok(Lage { id: a.id, art: Art::Wand, teile, umriss: innen, hoehen: h, laenge, fenster })
}

/// Liegt die Öffnung an diesem Kantenabschnitt?
fn auf_kante(o: &Item, k: &Kante) -> bool {
    let l = k.a.dist(k.b);
    let u = (k.b - k.a) * l.recip();
    let m = (o.a + o.b) * 0.5 - k.a;
    let t = m.x * u.x + m.y * u.y;
    (-1e-3..=l + 1e-3).contains(&t)
}

fn flaechig(d: &Doc, a: &Ausbau, h: Hoehen, baender: &Flaeche) -> R<Lage> {
    let kontur = match &a.ort {
        Ort::Raum { punkt } => raum(d, *punkt).ok_or(VERWAIST)?.kontur,
        Ort::Bereich { kontur } => kontur.clone(),
    };
    let umriss = abziehen(&aus_kontur(&kontur), baender);
    if inhalt(&umriss) <= 1e-6 {
        return Err("Die Fläche ist nach Abzug der Bekleidungen leer.".into());
    }
    let mut teile = Vec::new();
    let mut z = if a.art() == Art::Boden { h.rohdecke } else { h.decke };
    for (i, s) in a.typ.schichten.iter().enumerate() {
        let (unten, oben) = if a.art() == Art::Boden { (z, z + s.dicke) } else { (z - s.dicke, z) };
        z = if a.art() == Art::Boden { oben } else { unten };
        teile.push(Teil {
            schicht: i,
            stoff: s.stoff,
            name: s.name.clone(),
            dicke: s.dicke,
            flaeche: umriss.clone(),
            unten,
            oben,
        });
    }
    Ok(Lage { id: a.id, art: a.art(), teile, umriss, hoehen: h, laenge: 0., fenster: 0. })
}

/// Prüft eine Ebene: Jedes genannte Bauteil muss sich auflösen lassen,
/// gleichartige Bauteile dürfen sich nicht überlagern.
pub(crate) fn pruefe_ebene(doc: &Doc, book: &Book, ix: usize, pflicht: &[u32]) -> R<()> {
    let lagen = ebene(doc, book, ix);
    for (id, r) in &lagen {
        if let (true, Err(e)) = (pflicht.contains(id), r) {
            let name = book.ausbau.get(*id).map_or(String::new(), |a| a.name());
            return Err(format!("{name}: {e}"));
        }
    }
    let ok: Vec<&Lage> = lagen.iter().filter_map(|(_, r)| r.as_ref().ok()).collect();
    for (i, p) in ok.iter().enumerate() {
        for q in &ok[i + 1..] {
            if p.art == q.art && inhalt(&schneiden(&p.umriss, &q.umriss)) > 1e-4 {
                let n = |id| book.ausbau.get(id).map_or(String::new(), |a| a.name());
                return Err(format!(
                    "{} und {} überlagern sich. Je Raum und Bereich ist nur ein {} möglich.",
                    n(p.id),
                    n(q.id),
                    p.art.label()
                ));
            }
        }
    }
    Ok(())
}

/// Raumbezogene Kennwerte für Dialog und Mengen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Raumhoehe {
    /// Oberkante Fertigfußboden aus dem Fußbodenaufbau.
    pub okff: f64,
    /// Unterkante der fertigen Decke.
    pub ukfd: f64,
    /// Abweichung des Fußbodenaufbaus von der Fußbodenzone der Platte.
    pub versatz: f64,
}
impl Raumhoehe {
    pub fn frei(&self) -> f64 {
        self.ukfd - self.okff
    }
}
/// Lichte Höhe am Punkt aus Fußbodenaufbau und Deckenbekleidung.
pub(crate) fn raumhoehe(lagen: &[(u32, R<Lage>)], h: Hoehen, punkt: Pt) -> Raumhoehe {
    let mut okff = h.ffb;
    let mut ukfd = h.decke;
    let mut versatz = 0.;
    for l in lagen.iter().filter_map(|(_, r)| r.as_ref().ok()) {
        if l.art == Art::Wand || !dreiecke(&l.umriss).iter().any(|t| in_dreieck(t, punkt)) {
            continue;
        }
        let dicke: f64 = l.teile.iter().map(|t| t.dicke).sum();
        if l.art == Art::Boden {
            okff = h.rohdecke + dicke;
            versatz = dicke - h.zone;
        } else {
            ukfd = h.decke - dicke;
        }
    }
    Raumhoehe { okff, ukfd, versatz }
}

fn in_dreieck(t: &[Pt; 3], p: Pt) -> bool {
    (0..3).all(|i| {
        let (a, b) = (t[i], t[(i + 1) % 3]);
        (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x) >= -1e-9
    })
}
