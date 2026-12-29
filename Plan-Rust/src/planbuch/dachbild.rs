//! PLN-05 · Dachflächen in den Ansichten. Gezeichnet wird die Hülle der
//! Dachkörper. Aufbauten und Einbauten haben eigene Zeichnungen.
use super::hoehen::{dachhoehen, Kote};
use crate::{
    baukoerper::Kind,
    detail::Book,
    kern::{Doc, Kind as Bauteil, Pt},
};

/// Punkt in der Ansicht: Lage quer zum Blick und Höhe.
type Q = [f64; 2];

pub(crate) struct Dachkoerper {
    pub id: String,
    /// Eine Wand steht näher am Betrachter und verdeckt den Körper.
    pub hinten: bool,
    pub dreiecke: Vec<([Q; 3], u32)>,
    pub kanten: Vec<[Q; 2]>,
}

/// `ax` liefert Lage quer zum Blick und Nähe zum Betrachter. Die Körper sind
/// von hinten nach vorn sortiert.
pub(crate) fn koerper(doc: &Doc, b: &Book, ax: impl Fn(Pt) -> (f64, f64)) -> Vec<Dachkoerper> {
    // Wände als Rechteck in der Ansicht mit ihrer Nähe.
    let mut waende = Vec::new();
    for i in 0..b.house.as_ref().map_or(1, |h| h.levels.len()) {
        let z = b.house.as_ref().map_or(0., |h| h.z(i));
        for w in b.house.as_ref().map_or(doc, |h| h.doc(doc, i)).items.iter().filter(|w| w.kind == Bauteil::Wall) {
            let ((s, t), (u, v)) = (ax(w.a), ax(w.b));
            waende.push(([s.min(u), s.max(u)], [z, z + w.height], t.min(v)));
        }
    }
    let mut out: Vec<(f64, Dachkoerper)> = Vec::new();
    for k in b.volumes.bodies.iter().filter(|k| k.kind == Kind::Roof) {
        let netz = k.mesh(k.z(b));
        let punkte = || netz.iter().flat_map(|f| f.points.iter()).map(|&(p, z)| (ax(p), z));
        let spanne = |w: fn(((f64, f64), f64)) -> f64| {
            punkte().map(w).fold([f64::INFINITY, f64::NEG_INFINITY], |[lo, hi], x| [lo.min(x), hi.max(x)])
        };
        let (s, z, nah) = (spanne(|p| p.0 .0), spanne(|p| p.1), spanne(|p| p.0 .1)[1]);
        if !nah.is_finite() {
            continue;
        }
        let deckt = |a: [f64; 2], b: [f64; 2]| a[1].min(b[1]) - a[0].max(b[0]) > 0.05;
        let hinten = waende.iter().any(|w| w.2 >= nah - 1e-6 && deckt(w.0, s) && deckt(w.1, z));

        let mut flaechen = Vec::new();
        for f in &netz {
            let p = f.points.map(|(p, z)| (ax(p), z));
            // Der Umlauf des Netzes zeigt im Modell nach außen. Das Vorzeichen
            // von `ax` hängt nur an der Blickrichtung.
            let [a, c, e] = f.points;
            let (u, v) = ((c.0 - a.0, c.1 - a.1), (e.0 - a.0, e.1 - a.1));
            let n = Pt::new(u.0.y * v.1 - u.1 * v.0.y, u.1 * v.0.x - u.0.x * v.1);
            if ax(n).1 - ax(Pt::default()).1 <= 1e-9 {
                continue;
            }
            let tiefe = p.iter().map(|q| q.0 .1).sum::<f64>();
            let [r, g, bl] = f.color.map(u32::from);
            flaechen.push((tiefe, p.map(|((s, _), z)| [s, z]), r << 16 | g << 8 | bl));
        }
        flaechen.sort_by(|a, b| a.0.total_cmp(&b.0));

        let dick = k.depth * k.area_factor();
        let mut kanten = Vec::new();
        for (ring, e) in k.dachebenen() {
            // Neigung zum Betrachter: negativ, wenn die Fläche zu ihm abfällt.
            let blick = ax(Pt::new(-e[0], -e[1])).1 - ax(Pt::default()).1;
            if blick < -1e-9 {
                continue;
            }
            let quer = blick < 1e-9;
            let hoch = |p: Pt| k.z(b) + e[0] * p.x + e[1] * p.y + e[2];
            let tief = ring.iter().map(|&p| hoch(p)).fold(f64::INFINITY, f64::min);
            let [links, rechts] =
                ring.iter().fold([f64::INFINITY, f64::NEG_INFINITY], |[l, r], &p| [l.min(ax(p).0), r.max(ax(p).0)]);
            for (i, &p) in ring.iter().enumerate() {
                let q = ring[(i + 1) % ring.len()];
                let (s, u) = (ax(p).0, ax(q).0);
                if (s - u).abs() < 1e-6 && (hoch(p) - hoch(q)).abs() < 1e-6 {
                    continue;
                }
                kanten.push([[s, hoch(p)], [u, hoch(q)]]);
                // Unterkante an der Traufe und am Ortgang.
                if quer || (hoch(p) - tief).abs() < 1e-6 && (hoch(q) - tief).abs() < 1e-6 {
                    kanten.push([[s, hoch(p) - dick], [u, hoch(q) - dick]]);
                    // Lotrechte Ecke am linken und rechten Ende des Dachs.
                    for (x, z) in [(s, hoch(p)), (u, hoch(q))] {
                        let ecke = [[x, z], [x, z - dick]];
                        if ((x - links).abs() < 1e-6 || (x - rechts).abs() < 1e-6) && !kanten.contains(&ecke) {
                            kanten.push(ecke);
                        }
                    }
                }
            }
        }
        let dreiecke = flaechen.into_iter().map(|(_, q, c)| (q, c)).collect();
        out.push((nah, Dachkoerper { id: k.id.clone(), hinten, dreiecke, kanten }));
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out.into_iter().map(|x| x.1).collect()
}

/// Höhenkoten einer Ansicht: Fußböden, Dachplatte und die sichtbaren Dächer.
pub(super) fn koten(b: &Book, sichtbar: &[Dachkoerper]) -> Vec<Kote> {
    let mut out = Vec::new();
    if let Some(h) = &b.house {
        for i in 0..h.levels.len() {
            out.push(Kote { z: h.z(i), text: format!("{}  ·  FFB", h.name(i)) });
        }
        if !h.roof.outline.is_empty() {
            out.push(Kote { z: h.top(), text: "OK Dach".into() });
        }
    }
    let daecher: Vec<_> = dachhoehen(b)
        .into_iter()
        .filter(|d| sichtbar.iter().any(|k| !k.hinten && d.koerper.contains(&k.id)))
        .collect();
    let mehrere = daecher.len() > 1;
    for d in daecher {
        let name = |t: &str| if mehrere { format!("{t}  ·  {}", d.name) } else { t.to_owned() };
        out.push(Kote { z: d.traufe, text: name(if d.flach { "Dachrand" } else { "Traufe" }) });
        if d.first > d.traufe + 0.0005 {
            out.push(Kote { z: d.first, text: name(if d.flach { "Hochpunkt" } else { "OK First" }) });
        }
    }
    out
}
