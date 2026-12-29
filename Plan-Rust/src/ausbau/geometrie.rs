//! Flächen und Höhen der Innenausbauteile einer Ebene. Alle Darstellungen
//! und Mengen lesen nur von hier.
use super::*;
use crate::detail::Book;
use crate::kern::{Doc, Item, Kind};
use std::collections::BTreeMap;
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
    durchgaenge(doc, 1.6, |i| i.kind == Kind::Door)
}
/// Aussparung für die gewählten Öffnungen, `tief` Meter vor jeder Wandfläche.
fn durchgaenge(doc: &Doc, tief: f64, nimm: impl Fn(&Item) -> bool) -> Flaeche {
    let mut out = Vec::new();
    for t in doc.items.iter().filter(|i| i.kind.is_opening() && nimm(i)) {
        let l = t.a.dist(t.b);
        let host = if t.host != 0 { Some(t.host) } else { wand_an(doc, t.a, t.b) };
        let Some(w) = host.and_then(|id| doc.items.iter().find(|w| w.id == id && w.kind == Kind::Wall)) else {
            continue;
        };
        if l < 1e-6 {
            continue;
        }
        let u = (t.b - t.a) * l.recip();
        let n = Pt::new(-u.y, u.x) * (w.thick * 0.5 + tief);
        out.push(vec![ring(&[t.a - n, t.b - n, t.b + n, t.a + n])]);
    }
    out
}

/// Grundriss aller Wände der Ebene. Ein freier Bereich endet an ihnen.
fn wandflaechen(doc: &Doc) -> Flaeche {
    let mut quads: Flaeche = Vec::new();
    for w in doc.items.iter().filter(|i| i.kind == Kind::Wall) {
        let l = w.a.dist(w.b);
        if l < 1e-6 || w.thick <= EPS {
            continue;
        }
        // Halbe Dicke über die Enden hinaus schließt L-Ecken.
        let u = (w.b - w.a) * l.recip();
        let (e, n) = (u * (w.thick * 0.5), Pt::new(-u.y, u.x) * (w.thick * 0.5));
        let (a, b) = (w.a - e, w.b + e);
        quads.push(vec![ring(&[a - n, b - n, b + n, a + n])]);
    }
    vereinigen(&quads, &vec![])
}

/// Schnittpunkt zweier Geraden durch `p` und `q` mit den Richtungen `u` und `v`.
fn schnitt(p: Pt, u: Pt, q: Pt, v: Pt) -> Option<Pt> {
    let det = u.x * v.y - u.y * v.x;
    if det.abs() < 1e-9 {
        return None;
    }
    let d = q - p;
    Some(p + u * ((d.x * v.y - d.y * v.x) / det))
}

/// Band der Bekleidung von der Wandfläche bis zur Tiefe je Kante. Wo zwei
/// bekleidete Kanten zusammenstoßen, schließt ein Eckstück das Band. So bleibt
/// auch an vorspringenden Wandecken keine Kerbe.
fn band(r: &Raum, tiefe: &[f64], ohne: &Flaeche) -> Flaeche {
    let n = r.kanten.len();
    let mut quads: Flaeche = Vec::new();
    for (i, k) in r.kanten.iter().enumerate() {
        if tiefe[i] <= EPS {
            continue;
        }
        let d = k.innen * tiefe[i];
        quads.push(vec![ring(&[k.a, k.b, k.b + d, k.a + d])]);
        let j = (i + 1) % n;
        let m = &r.kanten[j];
        if j == i || tiefe[j] <= EPS || k.b.dist(m.a) > 1e-6 {
            continue;
        }
        let (p, q) = (k.b + d, m.a + m.innen * tiefe[j]);
        // Gehrungspunkt der beiden Bandkanten. Bei fast gestreckten Ecken
        // genügt das Dreieck.
        let e = schnitt(p, k.b - k.a, q, m.b - m.a)
            .filter(|e| e.dist(k.b) <= 4. * tiefe[i].max(tiefe[j]))
            .unwrap_or((p + q) * 0.5);
        quads.push(vec![ring(&[k.b, p, e, q])]);
    }
    if quads.is_empty() {
        return vec![];
    }
    let alle = vereinigen(&quads, &vec![]);
    abziehen(&schneiden(&alle, &aus_kontur(&r.kontur)), ohne)
}

/// Was der Innenausbau vom Rohbau liest: Putz der Wandtypen und Lage der
/// Fensterrahmen (BIM-14). Seite 0 liegt rechts, Seite 1 links der Wandachse
/// von A nach B, wie im Wandmodell (außen = Seite 0).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Rohbau {
    /// Wand → Putzdicke je Seite. Nur Wände mit stimmigem Schichtaufbau.
    pub putz: BTreeMap<u32, [f64; 2]>,
    pub fenster: BTreeMap<u32, Rahmenlage>,
    /// PLN-17: Öffnungen in der Decke unter und über dem Geschoss: Treppen,
    /// Lufträume, Schächte und Schornsteine.
    pub oeffnungen: [Vec<Vec<Pt>>; 2],
}

/// PLN-17: Öffnungen der Platte von `ix` als Umrisse. Die Zahl der Geschosse
/// steht für die Dachplatte.
pub(crate) fn deckenoeffnungen(book: &Book, ix: usize) -> Vec<Vec<Pt>> {
    let treppen = book.house.iter().filter(|h| ix < h.levels.len()).flat_map(|h| h.loecher(ix));
    let ecken = |(a, b): (Pt, Pt)| vec![a, Pt::new(b.x, a.y), b, Pt::new(a.x, b.y)];
    treppen.map(ecken).chain(crate::teilgeschoss::platte::loecher(book, ix)).collect()
}

/// Fenster in seiner Bezugswand.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Rahmenlage {
    /// Laibungstiefe von der Wandfläche bis zur Rahmenkante je Seite.
    pub tiefe: [f64; 2],
    /// Laibungsputz, den das Wandmodell an Seiten und Sturz schon zeichnet.
    pub putz: [f64; 2],
}

pub(crate) fn rohbau(d: &Doc, book: &Book) -> Rohbau {
    use crate::detail::Spec;
    let mut out = Rohbau::default();
    let waende: Vec<&Item> = d.items.iter().filter(|i| i.kind == Kind::Wall).collect();
    for w in &waende {
        let mm = (w.thick * 1000.) as f32;
        let s = book.walls.get(&w.id).cloned().unwrap_or_else(|| Spec::for_wall(mm));
        // Wie im Wandmodell: nur ein stimmiger Aufbau zeichnet Putz.
        if (s.total() - mm).abs() < 0.05 && s.range().is_ok() {
            out.putz.insert(w.id, [s.outside as f64 / 1000., s.inside as f64 / 1000.]);
        }
    }
    let standard = crate::oeffnung::vorlage(crate::oeffnung::standard(Kind::Window)).map_or(0.08, |v| v.rahmen.tiefe);
    for o in d.items.iter().filter(|i| i.kind == Kind::Window) {
        let host = if o.host != 0 { Some(o.host) } else { wand_an(d, o.a, o.b) };
        let Some(w) = waende.iter().find(|w| Some(w.id) == host) else { continue };
        let rahmen = crate::schichten::rahmen_an(w, book, o);
        let halb = book
            .oeffnungen
            .zu(o.id)
            .map(|a| a.rahmen.tiefe * 0.5)
            .or(rahmen.map(|r| r.halb))
            .unwrap_or(standard * 0.5);
        // Rahmenmitte quer zur Wand, positiv nach Seite 1.
        let c = rahmen.map_or(0., |r| r.mitte);
        let t = w.thick * 0.5;
        let mut lage = Rahmenlage {
            tiefe: [(c - halb + t).clamp(0., w.thick), (t - c - halb).clamp(0., w.thick)],
            putz: [0.; 2],
        };
        // Seiten und Sturz verputzt das Wandmodell bis zur Rahmenkante.
        if let Some(r) = rahmen {
            let p = out.putz.get(&w.id).copied().unwrap_or([0.; 2]);
            lage.putz = [p[0].min(r.fuge + 0.010), p[1].min(r.fuge + 0.010)];
        }
        out.fenster.insert(o.id, lage);
    }
    out
}

/// Rohbau mit den Deckenöffnungen unter und über dem Geschoss.
pub(crate) fn rohbau_mit_oeffnungen(d: &Doc, book: &Book, ix: usize) -> Rohbau {
    // Ein Schornstein steht auf der Rohdecke, der Fußboden endet an ihm.
    let mut unten = deckenoeffnungen(book, ix);
    unten.extend(crate::schornstein::oeffnung::im_geschoss(book, ix));
    Rohbau { oeffnungen: [unten, deckenoeffnungen(book, ix + 1)], ..rohbau(d, book) }
}

/// Seite der Wand, an der die Raumkante liegt.
fn seite(d: &Doc, k: &Kante) -> Option<(u32, usize)> {
    let id = k.wand?;
    let w = d.items.iter().find(|w| w.id == id)?;
    let v = Pt::new(-(w.b.y - w.a.y), w.b.x - w.a.x);
    Some((id, usize::from(k.innen.x * v.x + k.innen.y * v.y > 0.)))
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
    /// Wandbekleidung: Ansichtsfläche ohne Türen und Fenster in m².
    pub ansicht: f64,
}

/// Körper mit Grundriss und Höhenlage, etwa eine Laibung oder eine
/// Aussparung vor einem Fenster.
#[derive(Clone, Debug)]
pub(crate) struct Koerper {
    pub flaeche: Flaeche,
    pub unten: f64,
    pub oben: f64,
}

/// Laibungsbekleidung eines Fensters mit der raumseitigen Schicht des Typs.
#[derive(Clone, Debug)]
pub(crate) struct Laibung {
    pub stoff: Stoff,
    pub name: String,
    pub dicke: f64,
    /// Seiten, Sturz und Brüstung.
    pub koerper: Vec<Koerper>,
    /// Ansichtsfläche aller Laibungsteile in m².
    pub flaeche: f64,
    /// Seiten und Sturz liefert schon der Putz des Wandmodells.
    pub nur_bruestung: bool,
}

/// Ausgewertetes Bauteil.
#[derive(Clone, Debug)]
pub(crate) struct Lage {
    pub id: u32,
    pub art: Art,
    pub teile: Vec<Teil>,
    /// Gesamte Grundrissfläche. Deckenöffnungen fehlen nur in `teile`.
    pub umriss: Flaeche,
    pub hoehen: Hoehen,
    /// Wandbekleidung: Abwicklung der Wandfläche in Metern.
    pub laenge: f64,
    /// Wandbekleidung: Abzug für Fenster in m².
    pub fenster: f64,
    /// Wandbekleidung: Band vor den Fenstern zwischen Brüstung und Sturz.
    pub aussparungen: Vec<Koerper>,
    pub laibungen: Vec<Laibung>,
    /// Hinweis zur Bearbeitung, etwa übernommener Wandputz.
    pub hinweis: String,
    /// BIM-41: Tiefe der Bekleidung je Raumkante, damit der Sockel davor steht.
    pub tiefen: Vec<(Pt, Pt, f64)>,
    /// BIM-41: Sockelleiste: Länge der gewählten Wände ohne Abzug.
    pub umfang: f64,
    pub felder: Option<super::felder::Felder>,
    pub luken: Vec<super::felder::Luke>,
}

impl Lage {
    /// Grundriss einer Fläche in der Höhe `z`, ohne Aussparungen.
    pub(crate) fn scheibe(&self, f: &Flaeche, z: f64) -> Flaeche {
        let weg: Flaeche =
            self.aussparungen.iter().filter(|a| a.unten < z && a.oben > z).flat_map(|a| a.flaeche.iter().cloned()).collect();
        abziehen(f, &weg)
    }
    /// Die Schicht in Höhenscheiben, damit Fenster frei bleiben.
    pub(crate) fn scheiben(&self, t: &Teil) -> Vec<Koerper> {
        let mut z = vec![t.unten, t.oben];
        for a in &self.aussparungen {
            z.extend([a.unten, a.oben].into_iter().filter(|v| *v > t.unten && *v < t.oben));
        }
        z.sort_by(f64::total_cmp);
        z.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
        z.windows(2)
            .map(|p| Koerper { flaeche: self.scheibe(&t.flaeche, (p[0] + p[1]) * 0.5), unten: p[0], oben: p[1] })
            .filter(|k| !k.flaeche.is_empty())
            .collect()
    }
}

/// Fehlerfall einer Zuordnung, etwa nach einem Umbau.
pub(crate) const VERWAIST: &str = "Kein Raum mehr am Bezugspunkt. Zuordnung prüfen.";

/// Wertet alle Bauteile einer Ebene aus. Böden und Decken enden an den
/// Wandbekleidungen derselben Ebene.
pub(crate) fn ebene(doc: &Doc, book: &Book, ix: usize) -> Vec<(u32, R<Lage>)> {
    let Some(d) = ebenen_doc(doc, book, ix) else {
        return vec![];
    };
    auswerten(d, &book.ausbau, ix, hoehen(doc, book, ix), &rohbau_mit_oeffnungen(d, book, ix))
}

pub(crate) fn auswerten(d: &Doc, alle: &Innenausbau, ix: usize, h: Hoehen, rb: &Rohbau) -> Vec<(u32, R<Lage>)> {
    let ohne = tueren(d);
    let mut out = Vec::new();
    let mut baender: Flaeche = Vec::new();
    for a in alle.auf_ebene(ix).filter(|a| a.art() == Art::Wand && a.hoehe.is_none()) {
        let z = [h.rohdecke, h.decke];
        let r = wand(d, a, h, z, &ohne, rb).and_then(|l| match nachbarn(&l, z, &out) {
            n if n.is_empty() => Ok(l),
            n => wand(d, a, h, z, &vereinigen(&ohne, &n), rb),
        });
        if let Ok(l) = &r {
            baender.extend(l.umriss.iter().cloned());
        }
        out.push((a.id, r));
    }
    let baender = vereinigen(&baender, &vec![]);
    let mut waende = None;
    for a in alle.auf_ebene(ix).filter(|a| !a.art().an_wand()) {
        let w = waende.get_or_insert_with(|| wandflaechen(d));
        let loch = &rb.oeffnungen[usize::from(a.art() == Art::Decke)];
        out.push((a.id, flaechig(d, a, h, &baender, w, loch)));
    }
    // BIM-41: Bekleidung mit eigener Höhe und Sockel stehen auf dem fertigen
    // Fußboden und enden spätestens an der fertigen Decke.
    for art in [Art::Wand, Art::Sockel] {
        for a in alle.auf_ebene(ix).filter(|a| a.art() == art) {
            let (Some(hoch), Ort::Raum { punkt }) = (a.hoehe, &a.ort) else { continue };
            let rh = raumhoehe(&out, h, *punkt);
            let z = [rh.okff, (rh.okff + hoch).min(rh.ukfd)];
            let r = if z[1] - z[0] <= EPS {
                Err("Zwischen Fußboden und Decke bleibt keine Höhe.".into())
            } else if art == Art::Wand {
                let ohne = durchgaenge(d, a.typ.dicke() + 0.01, |i| i.kind == Kind::Door && h.ffb + i.sill + i.height >= z[1] - EPS);
                let r = wand(d, a, h, z, &ohne, rb).and_then(|l| match nachbarn(&l, z, &out) {
                    n if n.is_empty() => Ok(l),
                    n => wand(d, a, h, z, &vereinigen(&ohne, &n), rb),
                });
                r.map(|mut l| {
                    if rh.okff + hoch > rh.ukfd + EPS {
                        let t = format!("Endet an der Decke bei {} m Höhe.", super::ansicht::komma(z[1] - z[0], 3));
                        l.hinweis = if l.hinweis.is_empty() { t } else { format!("{} {t}", l.hinweis) };
                    }
                    l
                })
            } else {
                sockel(d, a, h, z, &out)
            };
            out.push((a.id, r));
        }
    }
    out.sort_by_key(|(id, _)| *id);
    out
}

/// PLN-16: Grundriss der schon ausgewerteten Bekleidungen, an denen `l` in der
/// Raumecke endet, etwa Fliesen neben einer Vorwand. An derselben Wand bleibt
/// die Überlagerung stehen und [`pruefe_ebene`] weist sie ab. Ebenso, wenn die
/// andere Bekleidung niedriger ist und die Höhe `z` nicht ganz abdeckt.
fn nachbarn(l: &Lage, z: [f64; 2], lagen: &[(u32, R<Lage>)]) -> Flaeche {
    let selbe_wand = |o: &Lage| {
        let tief = |x: &&(Pt, Pt, f64)| x.2 > EPS;
        l.tiefen.iter().filter(tief).any(|k| {
            o.tiefen.iter().filter(tief).any(|m| k.0.dist(m.0) < 1e-6 && k.1.dist(m.1) < 1e-6)
        })
    };
    let deckt = |o: &Lage| o.teile.first().is_some_and(|t| t.unten <= z[0] + EPS && t.oben >= z[1] - EPS);
    let alle = lagen.iter().filter_map(|(_, r)| r.as_ref().ok());
    alle.filter(|o| o.art == Art::Wand && deckt(o) && !selbe_wand(o))
        .filter(|o| inhalt(&schneiden(&l.umriss, &o.umriss)) > 1e-9)
        .flat_map(|o| o.umriss.iter().cloned())
        .collect()
}

/// Rechteck an der Kante von `t0` bis `t1` (ab A), von der Wandfläche um
/// `von` bis `bis` in Richtung Raum versetzt.
fn an_kante(k: &Kante, t0: f64, t1: f64, von: f64, bis: f64) -> Flaeche {
    let u = (k.b - k.a) * k.a.dist(k.b).recip();
    let p = |t: f64, s: f64| k.a + u * t + k.innen * s;
    if t1 - t0 <= EPS || bis - von <= EPS {
        return vec![];
    }
    vec![vec![ring(&[p(t0, von), p(t1, von), p(t1, bis), p(t0, bis)])]]
}

/// Lage der Öffnung auf der Kante, als Abstand ab A.
fn auf_kante(o: &Item, k: &Kante) -> Option<(f64, f64)> {
    let l = k.a.dist(k.b);
    let u = (k.b - k.a) * l.recip();
    let t = |p: Pt| (p - k.a).x * u.x + (p - k.a).y * u.y;
    let (t0, t1) = (t(o.a).min(t(o.b)), t(o.a).max(t(o.b)));
    let m = (t0 + t1) * 0.5;
    (-1e-3..=l + 1e-3).contains(&m).then_some((t0.max(0.), t1.min(l)))
}

/// BIM-41: Sockelleiste vor Wand oder Bekleidung. Türen und bodentiefe Fenster
/// unterbrechen sie auf ihrer Öffnungsbreite.
fn sockel(d: &Doc, a: &Ausbau, h: Hoehen, z: [f64; 2], lagen: &[(u32, R<Lage>)]) -> R<Lage> {
    let Ort::Raum { punkt } = &a.ort else {
        return Err("Eine Sockelleiste gehört zu einem Raum.".into());
    };
    let r = raum(d, *punkt).ok_or(VERWAIST)?;
    if let Some(w) = a.waende.iter().find(|w| !r.kanten.iter().any(|k| k.wand == Some(**w))) {
        return Err(format!("Wand {w} begrenzt den Raum nicht. Zuordnung prüfen."));
    }
    let gewaehlt = |k: &Kante| k.wand.is_some_and(|w| a.waende.is_empty() || a.waende.contains(&w));
    let vor: Vec<f64> = r
        .kanten
        .iter()
        .map(|k| {
            lagen
                .iter()
                .filter_map(|(_, l)| l.as_ref().ok())
                .flat_map(|l| &l.tiefen)
                .filter(|(p, q, _)| p.dist(k.a) < 1e-6 && q.dist(k.b) < 1e-6)
                .map(|t| t.2)
                .fold(0., f64::max)
        })
        .collect();
    let dicke = a.typ.dicke();
    let tief = vor.iter().copied().fold(0., f64::max) + dicke + 0.01;
    let ohne = durchgaenge(d, tief, |i| h.ffb + i.sill < z[1] - EPS && h.ffb + i.sill + i.height > z[0] + EPS);
    let mut innen = band(&r, &vor, &vec![]);
    let alle = innen.clone();
    let mut teile = Vec::new();
    let mut summe = 0.;
    for (i, s) in a.typ.schichten.iter().enumerate() {
        summe += s.dicke;
        let tiefen: Vec<f64> = r.kanten.iter().zip(&vor).map(|(k, v)| if gewaehlt(k) { v + summe } else { *v }).collect();
        let aussen = band(&r, &tiefen, &vec![]);
        let flaeche = abziehen(&abziehen(&aussen, &innen), &ohne);
        innen = aussen;
        teile.push(Teil {
            schicht: i,
            stoff: s.stoff,
            name: s.name.clone(),
            dicke: s.dicke,
            flaeche,
            unten: z[0],
            oben: z[1],
            ansicht: 0.,
        });
    }
    let umriss = abziehen(&abziehen(&innen, &alle), &ohne);
    if inhalt(&umriss) <= 1e-6 {
        return Err("Der Raum hat keine passende Wand für die Sockelleiste.".into());
    }
    let (mut laenge, mut umfang) = (0., 0.);
    let ganz = abziehen(&innen, &alle);
    for (k, v) in r.kanten.iter().zip(&vor).filter(|(k, _)| gewaehlt(k)) {
        // Länge an der Rückseite der Leiste.
        let (p, q) = (k.a + k.innen * (v + 1e-4), k.b + k.innen * (v + 1e-4));
        let summe = |f: &Flaeche| strecken(f, p, q).iter().map(|(l, r)| r - l).sum::<f64>();
        laenge += summe(&umriss);
        umfang += summe(&ganz);
    }
    for t in &mut teile {
        t.ansicht = laenge * (z[1] - z[0]);
    }
    Ok(Lage {
        id: a.id,
        art: Art::Sockel,
        teile,
        umriss,
        hoehen: h,
        laenge,
        fenster: 0.,
        aussparungen: vec![],
        laibungen: vec![],
        hinweis: String::new(),
        tiefen: vec![],
        umfang,
        felder: None,
        luken: vec![],
    })
}

/// Wandbekleidung zwischen den Höhen `z`. Türen, die darunter enden, zählen wie
/// Fenster als Ausschnitt, höhere stehen in `ohne`.
fn wand(d: &Doc, a: &Ausbau, ganz: Hoehen, z: [f64; 2], ohne: &Flaeche, rb: &Rohbau) -> R<Lage> {
    let h = Hoehen { rohdecke: z[0], decke: z[1], ..ganz };
    let teilhoch = a.hoehe.is_some();
    let ausschnitt =
        |o: &Item| o.kind == Kind::Window || (teilhoch && o.kind == Kind::Door && h.ffb + o.sill + o.height < h.decke - EPS);
    let Ort::Raum { punkt } = &a.ort else {
        return Err("Eine Wandbekleidung gehört zu einem Raum.".into());
    };
    let r = raum(d, *punkt).ok_or(VERWAIST)?;
    if let Some(w) = a.waende.iter().find(|w| !r.kanten.iter().any(|k| k.wand == Some(**w))) {
        return Err(format!("Wand {w} begrenzt den Raum nicht. Zuordnung prüfen."));
    }
    let gewaehlt: Vec<bool> =
        r.kanten.iter().map(|k| k.wand.is_some_and(|w| a.waende.is_empty() || a.waende.contains(&w))).collect();
    let seiten: Vec<Option<(u32, usize)>> = r.kanten.iter().map(|k| seite(d, k)).collect();
    // Putz an der Wandseite des Typs übernimmt der Wandtyp, wenn er dort
    // schon Putz hat. Sonst läge der Putz doppelt.
    let erste = a.typ.schichten.first().map(|s| (s.stoff, s.dicke));
    let uebernommen: Vec<bool> = (0..r.kanten.len())
        .map(|i| {
            gewaehlt[i]
                && erste.is_some_and(|(s, _)| s == Stoff::Putz)
                && seiten[i].is_some_and(|(w, s)| rb.putz.get(&w).is_some_and(|p| p[s] > EPS))
        })
        .collect();
    let abzug = |i: usize| if uebernommen[i] { erste.map_or(0., |e| e.1) } else { 0. };
    let hoehe = h.decke - h.rohdecke;
    let mut teile = Vec::new();
    let mut tiefe = 0.;
    let mut innen: Flaeche = vec![];
    let mut tiefen = vec![0.; r.kanten.len()];
    for (i, s) in a.typ.schichten.iter().enumerate() {
        tiefe += s.dicke;
        tiefen = (0..r.kanten.len()).map(|j| if gewaehlt[j] { (tiefe - abzug(j)).max(0.) } else { 0. }).collect();
        let aussen = band(&r, &tiefen, ohne);
        let f = abziehen(&aussen, &innen);
        // Abwicklung dieser Schicht entlang ihrer Kanten.
        let mut laenge = 0.;
        let mut fenster = 0.;
        for (j, k) in r.kanten.iter().enumerate().filter(|(j, _)| tiefen[*j] > EPS) {
            let mitte = (k.a + k.b) * 0.5 + k.innen * 0.001;
            let streifen = strecken(&aussen, mitte - (k.b - k.a) * 0.5, mitte + (k.b - k.a) * 0.5);
            laenge += streifen.iter().map(|(l, r)| r - l).sum::<f64>();
            fenster += fensterflaeche(d, k, h, seiten[j], &ausschnitt);
        }
        innen = aussen;
        teile.push(Teil {
            schicht: i,
            stoff: s.stoff,
            name: s.name.clone(),
            dicke: s.dicke,
            flaeche: f,
            unten: h.rohdecke,
            oben: h.decke,
            ansicht: (laenge * hoehe - fenster).max(0.),
        });
    }
    let n_ueber = uebernommen.iter().filter(|u| **u).count();
    if inhalt(&innen) <= 1e-6 && n_ueber == 0 {
        return Err("Der Raum hat keine passende Wand für die Bekleidung.".into());
    }
    let mut laenge = 0.;
    let mut fenster = 0.;
    let mut aussparungen = Vec::new();
    let mut laibungen = Vec::new();
    // Raumseitige Schicht des Typs bekleidet die Laibungen.
    let abschluss = a.typ.schichten.iter().rev().find(|s| !s.stoff.hohl());
    for (j, k) in r.kanten.iter().enumerate() {
        if !gewaehlt[j] {
            continue;
        }
        if tiefen[j] > EPS {
            let mitte = (k.a + k.b) * 0.5 + k.innen * 0.001;
            let streifen = strecken(&innen, mitte - (k.b - k.a) * 0.5, mitte + (k.b - k.a) * 0.5);
            laenge += streifen.iter().map(|(l, r)| r - l).sum::<f64>();
            fenster += fensterflaeche(d, k, h, seiten[j], &ausschnitt);
        }
        let Some((wid, sj)) = seiten[j] else { continue };
        for o in d.items.iter().filter(|o| ausschnitt(o)) {
            let host = if o.host != 0 { Some(o.host) } else { wand_an(d, o.a, o.b) };
            if host != Some(wid) {
                continue;
            }
            let Some((t0, t1)) = auf_kante(o, k) else { continue };
            let (z0, z1) = ((h.ffb + o.sill).max(h.rohdecke), (h.ffb + o.sill + o.height).min(h.decke));
            if z1 - z0 <= EPS {
                continue;
            }
            if tiefen[j] > EPS {
                aussparungen.push(Koerper { flaeche: an_kante(k, t0, t1, -1e-3, tiefen[j] + 1e-3), unten: z0, oben: z1 });
            }
            let Some(s) = abschluss.filter(|_| o.kind == Kind::Window) else { continue };
            // BIM-41: Endet die Bekleidung unter dem Sturz, bleibt er frei.
            let sturz = h.ffb + o.sill + o.height <= h.decke + EPS;
            let rl = rb.fenster.get(&o.id).copied().unwrap_or_default();
            let (tf, p) = (rl.tiefe[sj], rl.putz[sj]);
            if tf <= EPS {
                continue;
            }
            let nur_bruestung = uebernommen[j] && p > EPS;
            let (b0, b1) = (t0 + p, t1 - p);
            let mut koerper = Vec::new();
            let mut flaeche = 0.;
            if !nur_bruestung && !sturz {
                for (x0, x1) in [(b0, b0 + s.dicke), (b1 - s.dicke, b1)] {
                    koerper.push(Koerper { flaeche: an_kante(k, x0, x1, -tf, 0.), unten: z0, oben: z1 });
                }
                flaeche += tf * 2. * (z1 - z0);
            } else if !nur_bruestung {
                for (x0, x1) in [(b0, b0 + s.dicke), (b1 - s.dicke, b1)] {
                    koerper.push(Koerper { flaeche: an_kante(k, x0, x1, -tf, 0.), unten: z0, oben: z1 - p });
                }
                koerper.push(Koerper {
                    flaeche: an_kante(k, b0 + s.dicke, b1 - s.dicke, -tf, 0.),
                    unten: z1 - p - s.dicke,
                    oben: z1 - p,
                });
                flaeche += tf * (2. * (z1 - p - z0) + (b1 - b0 - 2. * s.dicke));
            }
            let (x0, x1) = if nur_bruestung { (b0, b1) } else { (b0 + s.dicke, b1 - s.dicke) };
            koerper.push(Koerper { flaeche: an_kante(k, x0, x1, -tf, 0.), unten: z0, oben: z0 + s.dicke });
            flaeche += tf * (x1 - x0);
            koerper.retain(|k| !k.flaeche.is_empty());
            laibungen.push(Laibung {
                stoff: s.stoff,
                name: s.name.clone(),
                dicke: s.dicke,
                koerper,
                flaeche,
                nur_bruestung,
            });
        }
    }
    let hinweis = if n_ueber > 0 {
        let mut w: Vec<u32> = (0..r.kanten.len()).filter(|i| uebernommen[*i]).filter_map(|i| seiten[i].map(|s| s.0)).collect();
        w.sort_unstable();
        w.dedup();
        let liste = w.iter().map(|w| w.to_string()).collect::<Vec<_>>().join(", ");
        format!("Putz aus dem Wandtyp übernommen an Wand {liste}, nicht doppelt gezählt.")
    } else {
        String::new()
    };
    let tiefen = r.kanten.iter().zip(&tiefen).map(|(k, t)| (k.a, k.b, *t)).collect();
    Ok(Lage {
        id: a.id,
        art: Art::Wand,
        teile,
        umriss: innen,
        hoehen: ganz,
        laenge,
        fenster,
        aussparungen,
        laibungen,
        hinweis,
        tiefen,
        umfang: 0.,
        felder: None,
        luken: vec![],
    })
}

/// Fensterfläche an einer Kante zwischen Rohdecke und Decke.
fn fensterflaeche(d: &Doc, k: &Kante, h: Hoehen, seite: Option<(u32, usize)>, nimm: &dyn Fn(&Item) -> bool) -> f64 {
    let Some((wid, _)) = seite else { return 0. };
    d.items
        .iter()
        .filter(|o| nimm(o))
        .filter(|o| (if o.host != 0 { Some(o.host) } else { wand_an(d, o.a, o.b) }) == Some(wid))
        .filter_map(|o| auf_kante(o, k).map(|(t0, t1)| (o, t1 - t0)))
        .map(|(o, b)| {
            let oben = (o.sill + o.height).min(h.decke - h.ffb);
            b * (oben - o.sill.max(h.rohdecke - h.ffb)).max(0.)
        })
        .sum()
}

/// BIM-41: Schichten mit angepasstem Hohlraum, wenn eine Höhe vorgegeben ist.
fn schichten(a: &Ausbau, h: Hoehen) -> R<Vec<Schicht>> {
    let mut out = a.typ.schichten.clone();
    let Some(soll) = a.hoehe else { return Ok(out) };
    let i = out.iter().position(|s| s.stoff.hohl()).ok_or("Der Aufbau hat keinen Hohlraum und damit eine feste Höhe.")?;
    let rest = a.typ.dicke() - out[i].dicke;
    let (lo, hi) = Stoff::Hohlraum.bereich();
    let gesamt = if a.art() == Art::Boden { soll } else { h.decke - h.ffb - soll };
    let hohl = gesamt - rest;
    let m = |v: f64| super::ansicht::komma(v, 3);
    if hohl < lo - 1e-9 {
        return Err(if a.art() == Art::Boden {
            format!("{} m Aufbauhöhe reichen nicht. {} braucht mindestens {} m.", m(soll), a.typ.id, m(rest + lo))
        } else {
            format!("Eine Unterkante auf {} m passt nicht unter die Rohdecke. Höchstens {} m möglich.", m(soll), m(h.decke - h.ffb - rest - lo))
        });
    }
    if hohl > hi + 1e-9 {
        return Err(format!("Der Hohlraum wäre {} m hoch. Höchstens {} m möglich.", m(hohl), m(hi)));
    }
    out[i].dicke = hohl;
    Ok(out)
}

fn flaechig(d: &Doc, a: &Ausbau, h: Hoehen, baender: &Flaeche, waende: &Flaeche, loch: &[Vec<Pt>]) -> R<Lage> {
    let umriss = match &a.ort {
        Ort::Raum { punkt } => abziehen(&aus_kontur(&raum(d, *punkt).ok_or(VERWAIST)?.kontur), baender),
        // Ein frei gezeichneter Bereich endet an Wänden und Bekleidungen.
        Ort::Bereich { kontur } => abziehen(&abziehen(&aus_kontur(kontur), waende), baender),
    };
    if inhalt(&umriss) <= 1e-6 {
        return Err("Die Fläche ist nach Abzug der Wände und Bekleidungen leer.".into());
    }
    // PLN-17: Über einer Treppenöffnung oder einem Luftraum gibt es weder Boden
    // noch Decke. `umriss` bleibt die ganze Fläche im Raum, damit Raumhöhe und
    // Zuordnung nicht davon abhängen.
    let loch: Flaeche = loch.iter().flat_map(|k| aus_kontur(k)).collect();
    let netto = abziehen(&umriss, &vereinigen(&loch, &vec![]));
    let mut teile = Vec::new();
    let mut z = if a.art() == Art::Boden { h.rohdecke } else { h.decke };
    for (i, s) in schichten(a, h)?.iter().enumerate() {
        let (unten, oben) = if a.art() == Art::Boden { (z, z + s.dicke) } else { (z - s.dicke, z) };
        z = if a.art() == Art::Boden { oben } else { unten };
        teile.push(Teil {
            schicht: i,
            stoff: s.stoff,
            name: s.name.clone(),
            dicke: s.dicke,
            flaeche: netto.clone(),
            unten,
            oben,
            ansicht: 0.,
        });
    }
    let (felder, luken, hinweis) = super::felder::auswerten(a, &umriss);
    Ok(Lage {
        id: a.id,
        art: a.art(),
        teile,
        umriss,
        hoehen: h,
        laenge: 0.,
        fenster: 0.,
        aussparungen: vec![],
        laibungen: vec![],
        hinweis,
        tiefen: vec![],
        umfang: 0.,
        felder,
        luken,
    })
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
                    "{} und {} überlagern sich. An derselben Stelle ist nur ein Bauteil der Art {} möglich.",
                    n(p.id),
                    n(q.id),
                    p.art.label()
                ));
            }
        }
    }
    Ok(())
}

/// BIM-41: Jede Revisionsöffnung liegt vollständig im Bauteil und überdeckt
/// keine andere.
pub(crate) fn pruefe_revision(doc: &Doc, book: &Book, ix: usize, id: u32) -> R<()> {
    let lagen = ebene(doc, book, ix);
    let Some(l) = lagen.iter().find(|(i, _)| *i == id).and_then(|(_, r)| r.as_ref().ok()) else { return Ok(()) };
    for (i, p) in l.luken.iter().enumerate() {
        if !p.passt {
            return Err(format!("Revisionsöffnung {} liegt nicht vollständig in der Fläche. Punkt weiter in den Raum legen oder kleiner wählen.", i + 1));
        }
        let q = aus_kontur(&p.ecken);
        if let Some(j) = l.luken[..i].iter().position(|o| inhalt(&schneiden(&aus_kontur(&o.ecken), &q)) > 1e-6) {
            return Err(format!("Die Revisionsöffnungen {} und {} überdecken sich.", j + 1, i + 1));
        }
    }
    Ok(())
}

/// BIM-41: Höchster Fußboden beiderseits einer Tür über ihrer Unterkante.
/// Ohne eigenen Aufbau 0 oder kleiner.
pub(crate) fn boden_an(t: &Item, w: &Item, lagen: &[(u32, R<Lage>)], h: Hoehen) -> f64 {
    if lagen.is_empty() {
        return 0.;
    }
    let len = w.a.dist(w.b).max(1e-9);
    let n = Pt::new(-(w.b.y - w.a.y), w.b.x - w.a.x) * ((w.thick * 0.5 + 0.2) / len);
    let m = (t.a + t.b) * 0.5;
    let boden = |p: Pt| raumhoehe(lagen, h, p).okff;
    boden(m + n).max(boden(m - n)) - h.ffb - t.sill
}

/// BIM-41: Übergang an einer Tür des Raums.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Schwelle {
    pub tuer: u32,
    /// Fußboden dieses Raums gegenüber der anderen Seite. Positiv ist höher.
    pub stufe: f64,
    /// Lichte Durchgangshöhe über dem höheren der beiden Fußböden.
    pub durchgang: f64,
}
/// Schwellen an allen Türen des Raums am Punkt. Ohne eigenen Aufbau auf der
/// anderen Seite gilt dort OK FFB des Geschosses.
pub(crate) fn schwellen(d: &Doc, book: &Book, lagen: &[(u32, R<Lage>)], h: Hoehen, punkt: Pt) -> Vec<Schwelle> {
    let Some(r) = raum(d, punkt) else { return vec![] };
    let mut out = Vec::new();
    for t in d.items.iter().filter(|i| i.kind == Kind::Door) {
        let Some(w) = d.items.iter().find(|w| w.id == t.host && w.kind == Kind::Wall) else { continue };
        let Some(k) = r.kanten.iter().find(|k| k.wand == Some(w.id) && auf_kante(t, k).is_some()) else { continue };
        let m = (t.a + t.b) * 0.5;
        let weit = w.thick * 0.5 + 0.2;
        let boden = |p: Pt| raumhoehe(lagen, h, p).okff;
        let (hier, dort) = (boden(m + k.innen * weit), boden(m - k.innen * weit));
        let oben = match book.oeffnungen.zu(t.id) {
            Some(a) => crate::oeffnung::masse(t, a).sturz - a.rahmen.fuge - a.rahmen.ansicht,
            None => t.sill + t.height,
        };
        out.push(Schwelle { tuer: t.id, stufe: hier - dort, durchgang: h.ffb + oben - hier.max(dort) });
    }
    out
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
        if l.art.an_wand() || !dreiecke(&l.umriss).iter().any(|t| in_dreieck(t, punkt)) {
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
