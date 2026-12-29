//! BIM-13 · Wandanschluss. Das Dach führt die Außenwände bis an seine
//! Unterseite.
//!
//! Die Wand bleibt im Grundriss ein Bauteil. Über ihrer Krone entstehen je
//! Wandschicht senkrechte Körper mit geneigtem Kopf, die Dachebenen schneiden
//! sie an First, Grat und Kehle selbst. Eine Wand muss dafür nicht geteilt
//! werden. 3D, Schnitt, Mengen, Kosten und IFC lesen dieselben Körper.
//!
//! Alle Höhen gelten über OK Fertigfußboden des Bezugsgeschosses.
use super::flaechen::{ccw, clip, halbebenen, konvex, signed, Ebene, Flaeche};
use super::*;
use crate::baukoerper::Face;
use crate::kern::{Doc, Item, Kind as ItemKind};
use crate::schichten::Lage;

const EPS: f64 = 1e-7;
/// Kleinere Grundflächen sind Rechenreste. Eine Putzschicht ist oft nur
/// wenige Millimeter breit, deshalb liegt die Grenze unter der des Dachs.
pub(super) const REST: f64 = 1e-7;
/// So genau muss eine Wandseite in der Gebäudeflucht liegen.
const FLUCHT: f64 = 0.02;

pub(super) fn dot(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}
fn cross(a: Pt, b: Pt) -> f64 {
    a.x * b.y - a.y * b.x
}
pub(super) fn gegen(f: Ebene) -> Ebene {
    Ebene { gx: -f.gx, gy: -f.gy, c: -f.c }
}
pub(super) fn eben(z: f64) -> Ebene {
    Ebene { gx: 0., gy: 0., c: z }
}

/// Senkrechter Körper über einem konvexen Grundriss, unten waagerecht, oben
/// auf einer Ebene.
#[derive(Clone, Debug)]
pub(crate) struct Kopf {
    pub lage: Lage,
    /// Gegen den Uhrzeigersinn.
    pub ring: Vec<Pt>,
    pub unten: f64,
    pub oben: Ebene,
}
impl Kopf {
    pub fn volumen(&self) -> f64 {
        let r = &self.ring;
        (2..r.len())
            .map(|i| {
                let (a, b, c) = (r[0], r[i - 1], r[i]);
                let h = (self.oben.at(a) + self.oben.at(b) + self.oben.at(c)) / 3. - self.unten;
                cross(b - a, c - a) * 0.5 * h
            })
            .sum()
    }
}

/// Alle Körper einer Wand unter einem Dach.
#[derive(Clone, Debug)]
pub(crate) struct Wandkopf {
    pub dach: String,
    /// Bezugsgeschoss des Dachs.
    pub ix: usize,
    pub wand: u32,
    pub dicke: f64,
    /// Je Wandschicht.
    pub teile: Vec<Kopf>,
    /// Der ganze Wandquerschnitt ohne Schichten.
    pub huelle: Vec<Kopf>,
    /// Wandanfang und Richtung der Wandachse.
    pub achse: (Pt, Pt),
    /// Innenwand, die das Dach nach `innenwand.rs` führt.
    pub innen: bool,
    /// Querschnitt vor dem Abzug der Giebelöffnungen, sonst leer.
    pub voll: Vec<Kopf>,
    /// Giebelöffnungen mit ihren Fenstern, siehe `giebel.rs`.
    pub fenster: Vec<giebel::Einbau>,
}
impl Wandkopf {
    /// Wandquerschnitt ohne Rücksicht auf Öffnungen.
    pub fn ganz(&self) -> &[Kopf] {
        if self.voll.is_empty() { &self.huelle } else { &self.voll }
    }
    /// Wandfläche in der Wandachse (brutto, Öffnungen) in m².
    pub fn flaechen(&self) -> (f64, f64) {
        let ganz: f64 = self.ganz().iter().map(Kopf::volumen).sum();
        (ganz / self.dicke, (ganz - self.volumen()) / self.dicke)
    }
    pub fn volumen(&self) -> f64 {
        self.huelle.iter().map(Kopf::volumen).sum()
    }
    /// Höchster Punkt über dem Bezugsgeschoss.
    pub fn hoechste(&self) -> f64 {
        self.ganz().iter().flat_map(|k| k.ring.iter().map(|&p| k.oben.at(p))).fold(f64::MIN, f64::max)
    }
}

/// Umriss mit den Ecken der anderen Körper, die auf seinen Seiten liegen.
fn geteilt(ring: &[Pt], koepfe: &[Kopf]) -> Vec<Pt> {
    let mut out = Vec::with_capacity(ring.len());
    for i in 0..ring.len() {
        let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
        let len = a.dist(b);
        out.push(a);
        if len < 1e-6 {
            continue;
        }
        let u = (b - a) * (1. / len);
        let mut v: Vec<(f64, Pt)> = koepfe
            .iter()
            .flat_map(|k| &k.ring)
            .map(|&p| (dot(p - a, u), p))
            .filter(|&(x, p)| x > 1e-6 && x < len - 1e-6 && cross(u, p - a).abs() < 1e-6)
            .collect();
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        v.dedup_by(|a, b| (a.0 - b.0).abs() < 1e-6);
        out.extend(v.into_iter().map(|p| p.1));
    }
    out
}

/// Dreiecke der Körper, nach außen gerichtet. Wo sich die Seiten zweier
/// Körper berühren, entfallen sie auf der gemeinsamen Höhe. Dadurch bleibt
/// der Wandkopf unter First und Grat und um eine Giebelöffnung ein
/// geschlossener Körper.
pub(crate) fn dreiecke(koepfe: &[Kopf], z: f64, farbe: [u8; 3]) -> Vec<Face> {
    let gleich = |a: Pt, b: Pt| a.dist(b) < 1e-6;
    let mut out = Vec::new();
    let mut face = |a: (Pt, f64), b: (Pt, f64), c: (Pt, f64)| {
        let flach = |p: (Pt, f64), q: (Pt, f64)| gleich(p.0, q.0) && (p.1 - q.1).abs() < 1e-9;
        if !flach(a, b) && !flach(b, c) && !flach(a, c) {
            out.push(Face { points: [a, b, c].map(|(p, h)| (p, h + z)), color: farbe });
        }
    };
    // Stößt die Ecke eines Körpers mitten an die Seite des nächsten, bekommt
    // auch diese Seite dort einen Punkt. Nur dann passen die Kanten zusammen.
    let teile: Vec<Kopf> = koepfe.iter().map(|k| Kopf { ring: geteilt(&k.ring, koepfe), ..k.clone() }).collect();
    // Alle Höhen, auf denen an einem Punkt ein Körper beginnt oder endet.
    // Senkrechte Kanten bekommen dort Punkte, sonst klafft das Netz.
    let hoehen = |p: Pt| {
        let mut v: Vec<f64> = teile
            .iter()
            .filter(|k| k.ring.iter().any(|&q| gleich(p, q)))
            .flat_map(|k| [k.unten, k.oben.at(p)])
            .collect();
        v.sort_by(f64::total_cmp);
        v.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
        v
    };
    for (i, k) in teile.iter().enumerate() {
        let n = k.ring.len();
        // Zusätzliche Punkte liegen auf einer Geraden mit ihren Nachbarn. Von
        // der Mitte aus entsteht trotzdem kein Dreieck ohne Fläche.
        let mitte = (n > koepfe[i].ring.len()).then(|| k.ring.iter().fold(Pt::default(), |a, &b| a + b) * (1. / n as f64));
        let faecher: Vec<[Pt; 3]> = match mitte {
            Some(m) => (0..n).map(|j| [m, k.ring[j], k.ring[(j + 1) % n]]).collect(),
            None => (2..n).map(|j| [k.ring[0], k.ring[j - 1], k.ring[j]]).collect(),
        };
        for [a, b, c] in faecher {
            face((a, k.oben.at(a)), (b, k.oben.at(b)), (c, k.oben.at(c)));
            face((a, k.unten), (c, k.unten), (b, k.unten));
        }
        for e in 0..n {
            let (a, b) = (k.ring[e], k.ring[(e + 1) % n]);
            let (ha, hb) = (k.oben.at(a), k.oben.at(b));
            // Berührte Höhen als (unten a, unten b, oben a, oben b). Kreuzen
            // sich die Ränder zweier Seiten, bleiben beide stehen.
            let mut belegt: Vec<(f64, f64, f64, f64)> = teile
                .iter()
                .enumerate()
                .filter(|&(j, o)| {
                    j != i && (0..o.ring.len()).any(|q| gleich(o.ring[q], b) && gleich(o.ring[(q + 1) % o.ring.len()], a))
                })
                .filter_map(|(_, o)| {
                    let (oa, ob) = (o.oben.at(a), o.oben.at(b));
                    let kreuzt = |x: f64, y: f64| (x > 1e-6 && y < -1e-6) || (x < -1e-6 && y > 1e-6);
                    if kreuzt(ha - oa, hb - ob) || kreuzt(ha - o.unten, hb - o.unten) || kreuzt(oa - k.unten, ob - k.unten) {
                        return None;
                    }
                    let unten = k.unten.max(o.unten);
                    let (oa, ob) = (ha.min(oa), hb.min(ob));
                    let frei = |h: f64, o: f64| (unten.min(h), o.max(unten.min(h)));
                    let ((ua, oa), (ub, ob)) = (frei(ha, oa), frei(hb, ob));
                    (oa - ua > 1e-6 || ob - ub > 1e-6).then_some((ua, ub, oa, ob))
                })
                .collect();
            belegt.sort_by(|x, y| (x.0 + x.1).total_cmp(&(y.0 + y.1)));
            belegt.push((ha, hb, ha, hb));
            let (mut za, mut zb) = (k.unten, k.unten);
            for (ua, ub, oa, ob) in belegt {
                if ua - za > 1e-6 || ub - zb > 1e-6 {
                    let (ua, ub) = (ua.max(za), ub.max(zb));
                    let zwischen = |p: Pt, lo: f64, hi: f64| {
                        hoehen(p).into_iter().filter(move |z| *z > lo + 1e-6 && *z < hi - 1e-6).map(move |z| (p, z))
                    };
                    let mut p = vec![(a, za), (b, zb)];
                    p.extend(zwischen(b, zb, ub));
                    p.push((b, ub));
                    p.push((a, ua));
                    p.extend(zwischen(a, za, ua).rev());
                    if p.len() == 4 {
                        face(p[0], p[1], p[2]);
                        face(p[0], p[2], p[3]);
                    } else {
                        let n = p.len() as f64;
                        let m = (a * 0.5 + b * 0.5, p.iter().map(|q| q.1).sum::<f64>() / n);
                        for j in 0..p.len() {
                            face(m, p[j], p[(j + 1) % p.len()]);
                        }
                    }
                }
                za = za.max(oa);
                zb = zb.max(ob);
            }
        }
    }
    out
}

/// Schnitt der Körper mit der Strecke a → b: (x0, x1, unten, oben x0, oben x1).
pub(crate) fn schnitt(k: &Kopf, a: Pt, b: Pt) -> Vec<(f64, f64, f64, f64, f64)> {
    let len = a.dist(b);
    if len < 1e-9 {
        return Vec::new();
    }
    let d = (b - a) * (1. / len);
    crate::platte::strecken(&k.ring, a, b)
        .into_iter()
        .map(|(u, v)| (u, v, k.unten, k.oben.at(a + d * u), k.oben.at(a + d * v)))
        .collect()
}

/// Konvexes Stück ohne einen konvexen Bereich.
pub(crate) fn ohne(p: Vec<Pt>, bereich: &[Pt]) -> Vec<Vec<Pt>> {
    let mut out = Vec::new();
    let mut rest = p;
    for f in halbebenen(bereich) {
        let aussen = clip(&rest, gegen(f));
        if signed(&aussen).abs() > REST {
            out.push(aussen);
        }
        rest = clip(&rest, f);
        if rest.is_empty() {
            break;
        }
    }
    out
}
pub(crate) fn und(mut p: Vec<Pt>, bereich: &[Pt]) -> Vec<Pt> {
    for f in halbebenen(bereich) {
        p = clip(&p, f);
    }
    if signed(&p).abs() > REST { p } else { Vec::new() }
}
/// Konvexe Teile eines beliebigen Umrisses.
pub(crate) fn konvexe(ring: &[Pt]) -> Vec<Vec<Pt>> {
    let ring = ccw(ring.to_vec());
    if konvex(&ring) {
        vec![ring]
    } else {
        crate::platte::dreiecke(&ring).into_iter().map(|t| ccw(t.to_vec())).collect()
    }
}

/// Abschnitte einer Wand (Meter ab Wandanfang), deren Seite in einer der
/// Fluchten liegt. An den Wandenden laufen sie für die Gehrung weiter.
fn aussenabschnitte(w: &Item, fluchten: &[Vec<Pt>]) -> Vec<(f64, f64)> {
    let len = w.a.dist(w.b);
    let u = (w.b - w.a) * (1. / len);
    let n = Pt::new(-u.y, u.x);
    let mut v: Vec<(f64, f64)> = Vec::new();
    for ring in fluchten {
        for i in 0..ring.len() {
            let (a, b) = (ring[i] - w.a, ring[(i + 1) % ring.len()] - w.a);
            let (da, db) = (dot(a, n).abs() - w.thick * 0.5, dot(b, n).abs() - w.thick * 0.5);
            if da.abs() > FLUCHT || db.abs() > FLUCHT || dot(a, n) * dot(b, n) < 0. {
                continue;
            }
            let (x, y) = (dot(a, u), dot(b, u));
            let (lo, hi) = (x.min(y).max(0.), x.max(y).min(len));
            if hi - lo > 0.01 {
                v.push((lo, hi));
            }
        }
    }
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<(f64, f64)> = Vec::new();
    for (lo, hi) in v {
        match out.last_mut() {
            Some(l) if lo <= l.1 + 1e-6 => l.1 = l.1.max(hi),
            _ => out.push((lo, hi)),
        }
    }
    for (lo, hi) in &mut out {
        // Der Umriss endet an der Außenkante, die Achse eine halbe Wand davor.
        if *lo < w.thick {
            *lo = f64::NEG_INFINITY;
        }
        if *hi > len - w.thick {
            *hi = f64::INFINITY;
        }
    }
    out
}

/// Wände mit eigener Form aus BIM-10 führt das Dach nicht.
fn eigene_form(book: &Book, w: &Item) -> bool {
    book.volumes.forms.0.get(&w.id).is_some_and(|f| {
        f.head.is_some() || f.end_height.is_some() || f.end_depth.is_some() || f.bow != 0. || f.lean != 0.
    })
}
/// Innenwände führt das Dach ebenfalls nicht.
fn innenwand(book: &Book, w: &Item) -> bool {
    book.walls.get(&w.id).is_some_and(|s| s.partition())
}

/// Kann das Dach diese Wand führen, wenn sie in der Flucht steht?
pub(crate) fn fuehrbar(book: &Book, w: &Item) -> bool {
    !innenwand(book, w) && !eigene_form(book, w)
}

/// Geschossindex eines Dachs.
pub(crate) fn ebene_von(book: &Book, d: &Dach) -> Option<usize> {
    let n = book.house.as_ref().map_or(1, |h| h.levels.len());
    (0..n).find(|i| book.identity.part("storey", i) == d.level)
}

/// Oberkante, auf der das Dach einer Ebene aufliegt: Dachplatte im obersten
/// Geschoss, sonst die Wandkrone.
pub(crate) fn auflager(doc: &Doc, book: &Book, ix: usize) -> f64 {
    match &book.house {
        Some(h) if ix < h.levels.len() => {
            h.levels[ix].clear + if ix + 1 == h.levels.len() { h.roof.depth() } else { 0. }
        }
        _ => doc.items.iter().filter(|w| w.kind == ItemKind::Wall).map(|w| w.height).fold(0., f64::max),
    }
}

/// Außenwände der Ebene, die ein Dach führen kann, mit ihren Abschnitten.
/// `doc` ist der Plan des Bezugsgeschosses. Die Wände eines Wintergartens
/// tragen dessen Glasdach und bleiben außen vor.
pub(crate) fn aussenwaende<'a>(doc: &'a Doc, book: &Book, d: &Dach) -> Vec<(&'a Item, Vec<(f64, f64)>)> {
    let mut fluchten = vec![d.umriss.clone()];
    fluchten.extend(umriss::hausflucht(doc, book).ok());
    doc.items
        .iter()
        .filter(|w| w.kind == ItemKind::Wall && w.a.dist(w.b) > 1e-6)
        .filter(|w| !crate::vorbau::ist_vorbauwand(book, w.id))
        .map(|w| (w, aussenabschnitte(w, &fluchten)))
        .filter(|(_, v)| !v.is_empty())
        .collect()
}

/// Dachflächen mit der Ebene ihrer Unterseite in konvexen Stücken, ohne
/// Gaubenöffnungen.
fn unterseiten(d: &Dach) -> Vec<(Vec<Pt>, Ebene)> {
    let Ok(f) = d.flaechen() else { return Vec::new() };
    if let Some(s) = tonne::stuecke(d, &f) {
        return s.into_iter().map(|s| (s.ring, s.unten)).collect(); // BIM-36
    }
    let dicke = d.dachtyp().dicke();
    let mut cuts: Vec<Vec<Vec<Pt>>> = vec![Vec::new(); f.len()];
    for g in &d.gauben {
        if let (Ok(i), Ok(c)) = (g.flaeche(d, &f), g.oeffnung(d)) {
            cuts[i].push(ccw(c.ring().to_vec()));
        }
    }
    let unter = |x: &Flaeche| Ebene { c: x.ebene.c - dicke / x.neigung.to_radians().cos(), ..x.ebene };
    f.iter()
        .zip(cuts)
        .flat_map(|(x, cuts)| {
            let mut teile = konvexe(&x.ring);
            for c in &cuts {
                teile = teile.into_iter().flat_map(|p| ohne(p, c)).collect();
            }
            let e = unter(x);
            teile.into_iter().map(move |p| (p, e))
        })
        .collect()
}

/// BIM-47: So tief reicht die Fläche `oben` im Bereich höchstens über die
/// Dachunterseite. Ohne Berührung null. Der Bereich ist konvex.
pub(crate) fn eindringtiefe(d: &Dach, bereich: &[Pt], oben: impl Fn(Pt) -> f64) -> f64 {
    let stuecke = unterseiten(d);
    let punkte = stuecke.iter().flat_map(|(ring, e)| und(ring.clone(), bereich).into_iter().map(|p| oben(p) - e.at(p)));
    punkte.fold(0., f64::max)
}

/// Wandköpfe aller Dächer über dem Geschoss `ix`. `doc` ist dessen Plan.
pub(crate) fn koepfe_ebene(doc: &Doc, book: &Book, ix: usize) -> Vec<Wandkopf> {
    let mut out: Vec<Wandkopf> = Vec::new();
    for d in daecher(book).iter().filter(|d| d.waende && ebene_von(book, d) == Some(ix)) {
        let unter = unterseiten(d);
        if unter.is_empty() {
            continue;
        }
        let haus = book.house.as_ref().filter(|h| ix < h.levels.len());
        let oben = haus.is_none_or(|h| ix + 1 == h.levels.len());
        // Dachplatte im obersten Geschoss oder die Platte des Geschosses darüber.
        let platte = haus.map(|h| h.levels.get(ix + 1).map_or(&h.roof, |l| &l.plate));
        let attika = d.attika_oben();
        // Unter der Fußpfette endet die Wand an deren Unterkante.
        let pfetten = rand::traufe::pfettenstuecke(book, d);
        // Innenwände unter First, Grat und Kehle führt das Dach auf Wunsch mit.
        let aussen = aussenwaende(doc, book, d)
            .into_iter()
            .filter(|(w, _)| !innenwand(book, w) && !innenwand::gefuehrt(book, &d.id, w.id))
            .map(|(w, v)| (w, v, false));
        let innen = innenwand::waende(doc, book, d).into_iter().map(|(w, v)| (w, v, true));
        for (w, abschnitte, innen) in aussen.chain(innen) {
            if eigene_form(book, w)
                || out.iter().any(|k| k.wand == w.id)
                || haus.is_some_and(|h| w.height < h.levels[ix].clear - 1e-3)
            {
                continue;
            }
            let Some(modell) = crate::schichten::einzelwand(doc, book, w, &[]) else { continue };
            let schichten: Vec<_> = modell
                .teile
                .iter()
                .filter(|t| matches!(t.lage, Lage::Aussen | Lage::Daemmung | Lage::Kern | Lage::Innen | Lage::Massiv))
                .filter(|t| t.oben > w.height - 1e-6)
                .collect();
            let (Some(erste), Some(letzte)) = (schichten.first(), schichten.last()) else { continue };
            // Läuft die Fassade schon bis OK Dachplatte, beginnt der Kopf dort.
            let rand = modell
                .teile
                .iter()
                .filter(|t| matches!(t.lage, Lage::Randbeton | Lage::Randdaemmung | Lage::Randputz) && t.unten > EPS)
                .map(|t| t.oben)
                .reduce(f64::max);
            let bau = |polygon: [Pt; 4], lage: Lage| -> Vec<Kopf> {
                let ring = ccw(polygon.to_vec());
                if !konvex(&ring) || signed(&ring) < REST {
                    return Vec::new();
                }
                let len = w.a.dist(w.b);
                let u = (w.b - w.a) * (1. / len);
                let quer = |x: f64, s: f64| Ebene { gx: s * u.x, gy: s * u.y, c: -s * (dot(w.a, u) + x) };
                let mut stuecke: Vec<Vec<Pt>> = Vec::new();
                for &(lo, hi) in &abschnitte {
                    let mut p = ring.clone();
                    if lo.is_finite() {
                        p = clip(&p, quer(lo, -1.));
                    }
                    if hi.is_finite() {
                        p = clip(&p, quer(hi, 1.));
                    }
                    if signed(&p).abs() > REST {
                        stuecke.push(p);
                    }
                }
                // (Grundriss, Unterkante) getrennt nach Lage auf der Platte.
                let mut teile: Vec<(Vec<Pt>, f64)> = Vec::new();
                match (platte, rand) {
                    (Some(_), Some(z)) if oben => teile.extend(stuecke.into_iter().map(|p| (p, z))),
                    (Some(p), _) => {
                        let z = auflager(doc, book, ix);
                        let mut frei = stuecke;
                        for k in konvexe(&p.outline) {
                            let mut rest = Vec::new();
                            for s in frei {
                                let i = und(s.clone(), &k);
                                if oben && !i.is_empty() {
                                    teile.push((i, z));
                                }
                                rest.extend(ohne(s, &k));
                            }
                            frei = rest;
                        }
                        // Außen vor der Platte des Geschosses darüber steht dessen
                        // Wand. Dort endet kein Dach.
                        if !oben {
                            // An den Ecken zählt die Diagonale der halben Wand.
                            let nah = |s: &[Pt]| {
                                let m = s.iter().fold(Pt::default(), |a, &b| a + b) * (1. / s.len() as f64);
                                (0..p.outline.len()).any(|i| {
                                    let (a, b) = (p.outline[i], p.outline[(i + 1) % p.outline.len()]);
                                    werkzeug::abstand(m, a, b) < w.thick * 0.71 + 1e-3
                                })
                            };
                            frei.retain(|s| !nah(s));
                        }
                        teile.extend(frei.into_iter().map(|p| (p, w.height)));
                    }
                    (None, _) => teile.extend(stuecke.into_iter().map(|p| (p, w.height))),
                }
                let mut out = Vec::new();
                for (grund, unten) in teile {
                    let mut rest = vec![grund.clone()];
                    for (ring, e) in &unter {
                        // unten − Dachunterseite ≤ 0
                        let hoch = Ebene { gx: -e.gx, gy: -e.gy, c: unten - e.c };
                        let p = clip(&und(grund.clone(), ring), hoch);
                        if signed(&p).abs() > REST && p.iter().any(|&q| e.at(q) > unten + 1e-6) {
                            out.push(Kopf { lage, ring: ccw(p), unten, oben: *e });
                        }
                        rest = rest.into_iter().flat_map(|p| ohne(p, ring)).collect();
                    }
                    // Vor dem Dachrand steht die Attika bis zu ihrer Oberkante.
                    if let Some(z) = attika.filter(|z| !innen && *z > unten + 1e-6) {
                        out.extend(rest.into_iter().map(|p| Kopf { lage, ring: ccw(p), unten, oben: eben(z) }));
                    }
                }
                rand::traufe::unter_pfetten(out, &pfetten)
            };
            let teile: Vec<Kopf> = schichten.iter().flat_map(|t| bau(t.polygon, t.lage)).collect();
            if teile.is_empty() {
                continue;
            }
            let mut lagen: Vec<Lage> = Vec::new();
            for t in &schichten {
                if !lagen.contains(&t.lage) {
                    lagen.push(t.lage);
                }
            }
            let huelle = if lagen.len() == schichten.len() {
                bau([erste.polygon[0], erste.polygon[1], letzte.polygon[2], letzte.polygon[3]], Lage::Massiv)
            } else {
                teile.clone()
            };
            let achse = (w.a, (w.b - w.a) * (1. / w.a.dist(w.b)));
            let mut k = Wandkopf {
                dach: d.id.clone(),
                ix,
                wand: w.id,
                dicke: w.thick,
                teile,
                huelle,
                achse,
                innen,
                voll: Vec::new(),
                fenster: Vec::new(),
            };
            let oeffnungen = giebel::der_wand(book, &d.id, w.id);
            if !oeffnungen.is_empty() {
                k.teile = giebel::schneiden(&k.teile, achse, &oeffnungen);
                k.voll = std::mem::take(&mut k.huelle);
                k.huelle = giebel::schneiden(&k.voll, achse, &oeffnungen);
                k.fenster = oeffnungen.iter().map(|o| giebel::einbau(book, w, o)).collect();
            }
            out.push(k);
        }
    }
    out
}

/// Wandköpfe aller Geschosse. `doc` ist der Plan des aktiven Geschosses.
pub(crate) fn koepfe(doc: &Doc, book: &Book) -> Vec<Wandkopf> {
    if !daecher(book).iter().any(|d| d.waende) {
        return Vec::new();
    }
    match &book.house {
        Some(h) => (0..h.levels.len()).flat_map(|ix| koepfe_ebene(h.doc(doc, ix), book, ix)).collect(),
        None => koepfe_ebene(doc, book, 0),
    }
}
/// Fußbodenhöhe des Bezugsgeschosses über OK FFB Erdgeschoss.
pub(crate) fn hoehe_von(book: &Book, ix: usize) -> f64 {
    book.house.as_ref().map_or(0., |h| h.z(ix))
}

/// Farbe einer Wandschicht in 3D, wie im Wandmodell.
pub(crate) fn farbe(l: Lage) -> [u8; 3] {
    match l {
        Lage::Kern => [164, 180, 189],
        Lage::Daemmung => [230, 199, 139],
        Lage::Innen => [247, 248, 244],
        _ => [250, 249, 242],
    }
}

impl Dach {
    /// Lotrecht gemessene Dicke des Dachs in der Außenwandflucht.
    /// Eine Traufe um dieses Maß über dem Auflager setzt das Dach genau auf.
    pub(crate) fn aufbauhoehe(typ: &Dachtyp, neigung: f64) -> f64 {
        typ.dicke() / neigung.to_radians().cos()
    }
    /// Oberkante der Attika über dem Bezugsgeschoss.
    pub(crate) fn attika_oben(&self) -> Option<f64> {
        let a = self.attika?;
        let f = self.flaechen().ok()?;
        let hoch = f.iter().flat_map(|x| x.ring.iter().map(|&p| x.ebene.at(p))).fold(f64::MIN, f64::max);
        Some(hoch + a.hoehe)
    }
}
