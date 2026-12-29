//! BIM-48 · Plattenkante an Bogenwänden.
//!
//! Die Kontur einer Platte liegt auf den Wandachsen. An einer Bogenwand folgt
//! sie dem Bogen als Sehnenzug, der dieselbe Fläche umschließt.
use super::{flanke::Lauf, schichtung::BILD, *};

/// So weit darf ein Eckpunkt der Kontur neben dem Wandende liegen.
const NAH: f64 = 0.002;

fn achse(book: &Book, w: &Item) -> Lauf {
    Lauf::eigen(book, w).filter(Lauf::gebogen).unwrap_or_else(|| gerade(w))
}
fn gerade(w: &Item) -> Lauf {
    Lauf::gerade(w.a, w.b, w.thick)
}
fn auf_strecke(p: Pt, a: Pt, b: Pt) -> bool {
    let d = b - a;
    let t = dot(p - a, d) / dot(d, d).max(EPS);
    (0. ..=1.).contains(&t) && (a + d * t).dist(p) < NAH
}
/// Stelle des Punkts in der Kontur. Auf einer durchgehenden Kante entsteht
/// dafür ein Eckpunkt.
fn ecke(ring: &mut Vec<Pt>, p: Pt) -> Option<()> {
    if ring.iter().any(|q| q.dist(p) < NAH) {
        return Some(());
    }
    let n = ring.len();
    let i = (0..n).find(|&i| auf_strecke(p, ring[i], ring[(i + 1) % n]))?;
    ring.insert(i + 1, p);
    Some(())
}
/// Führt die Kontur zwischen den Wandenden vom Lauf `alt` auf den Lauf `neu`.
/// `None`, wenn die Kontur diesem Lauf nicht folgt.
fn ersetzen(ring: &[Pt], w: &Item, alt: &Lauf, neu: &Lauf) -> Option<Vec<Pt>> {
    let mut ring = ring.to_vec();
    let erster = *ring.first()?;
    if !alt.gebogen() {
        ecke(&mut ring, w.a)?;
        ecke(&mut ring, w.b)?;
    }
    let n = ring.len();
    let folgt = |p: Pt| {
        let [s, d] = alt.lage(p);
        d.abs() < NAH && s > -NAH && s < alt.laenge() + NAH
    };
    for (von, bis) in [(w.a, w.b), (w.b, w.a)] {
        let start = ring.iter().position(|q| q.dist(von) < NAH)?;
        let mut k: Vec<Pt> = (0..n).map(|i| ring[(start + i) % n]).collect();
        let ende = k.iter().position(|q| q.dist(bis) < NAH)?;
        if !k[..=ende].windows(2).all(|e| folgt(e[0]) && folgt(e[1]) && folgt((e[0] + e[1]) * 0.5)) {
            continue;
        }
        let mut zug = Vec::new();
        if neu.gebogen() {
            let p = neu.abstand(0.).punkte(0., neu.laenge(), 0., BILD);
            zug.extend_from_slice(&p[1..p.len() - 1]);
            if von != w.a {
                zug.reverse();
            }
        }
        let laenge = zug.len();
        k.splice(1..ende, zug);
        if alt.gebogen() && laenge == 0 {
            // Wandenden mitten in einer geraden Kante sind keine Ecken.
            for i in [1, 0] {
                let (m, p) = (k.len(), k[i]);
                if m > 3 && auf_strecke(p, k[(i + m - 1) % m], k[(i + 1) % m]) {
                    k.remove(i);
                }
            }
        }
        // Der erste Eckpunkt bleibt der erste.
        if let Some(i) = k.iter().position(|p| *p == erster) {
            k.rotate_left(i);
        }
        return crate::platte::pruefe(&k).is_ok().then_some(k);
    }
    None
}

/// Kontur auf den Wandachsen mit den Bögen der Wände aus `doc`.
pub(crate) fn gebogen(doc: &Doc, book: &Book, ring: Vec<Pt>) -> Vec<Pt> {
    if book.volumes.forms.is_empty() {
        return ring;
    }
    let waende = doc.items.iter().filter(|w| w.kind == Kind::Wall && book.volumes.forms.0.contains_key(&w.id));
    waende.fold(ring, |ring, w| {
        let neu = achse(book, w);
        neu.gebogen().then(|| ersetzen(&ring, w, &gerade(w), &neu)).flatten().unwrap_or(ring)
    })
}
/// Umriss der Außenwände auf ihren Achsen, an Bogenwänden entlang des Bogens.
pub(crate) fn umriss(doc: &Doc, book: &Book) -> R<Vec<Pt>> {
    Ok(gebogen(doc, book, crate::platte::umriss(doc)?))
}

/// Konturen von Geschossplatte und Dachplatte, die der Achse der Wand vom Stand
/// `alt` auf den Stand `neu` folgen. Eine Kante neben der Wandachse bleibt.
fn folgen(d: &Doc, alt: &Book, neu: &Book, wand: u32) -> [Option<Vec<Pt>>; 2] {
    let (Some(h), Some(w)) =
        (&neu.house, neu.plan(d, wand).items.iter().find(|w| w.id == wand && w.kind == Kind::Wall))
    else {
        return [None, None];
    };
    let ix = neu.level(wand);
    let (vorher, nachher) = (achse(alt, w), achse(neu, w));
    // Ein Projekt von vor BIM-48 hat am Bogen noch eine gerade Kante.
    let neu = |ring: &Vec<Pt>| {
        ersetzen(ring, w, &vorher, &nachher)
            .or_else(|| ersetzen(ring, w, &gerade(w), &nachher))
            .filter(|k| k != ring)
    };
    let dach = ix + 1 == h.levels.len();
    [h.levels.get(ix).and_then(|l| neu(&l.plate.outline)), dach.then(|| neu(&h.roof.outline)).flatten()]
}
/// Zieht die Plattenkanten der Wand nach. `false`, wenn keine Kante folgt.
pub(super) fn nachziehen(d: &Doc, alt: &Book, neu: &mut Book, wand: u32) -> bool {
    let [platte, dach] = folgen(d, alt, neu, wand);
    let ix = neu.level(wand);
    let Some(h) = &mut neu.house else { return false };
    let geaendert = platte.is_some() || dach.is_some();
    if let Some(k) = platte {
        h.levels[ix].plate.outline = k;
    }
    if let Some(k) = dach {
        h.roof.outline = k;
    }
    geaendert
}
/// Liegt die Plattenkante noch auf der Sehne einer Bogenwand?
pub(super) fn veraltet(d: &Doc, b: &Book, wand: u32) -> bool {
    b.volumes.forms.0.get(&wand).is_some_and(|p| p.bow != 0.) && folgen(d, b, b, wand).iter().any(Option::is_some)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wand(a: Pt, b: Pt) -> Item {
        Item { id: 1, kind: Kind::Wall, a, b, thick: 0.3, height: 2.5, ..Default::default() }
    }
    fn stand(stich: f64) -> Book {
        let mut b = Book::default();
        b.volumes.forms.0.insert(1, Profile { bow: stich, ..Default::default() });
        b
    }

    /// Rechteck 6 × 5 m und Kreisabschnitt mit r = 5 m über der Sehne von 6 m:
    /// 30 + 25·asin(0,6) − 12 m².
    #[test]
    fn plattenkante_folgt_dem_bogen_und_wird_wieder_gerade() {
        let ring: Vec<Pt> = [(6., 5.), (0., 5.), (0., 0.), (6., 0.)].map(|(x, y)| Pt::new(x, y)).into();
        for (a, b, stich) in [(ring[2], ring[3], -1.), (ring[3], ring[2], 1.)] {
            let w = wand(a, b);
            let bogen = achse(&stand(stich), &w);
            let rund = ersetzen(&ring, &w, &gerade(&w), &bogen).unwrap();
            let soll = 30. + 25. * 0.6f64.asin() - 12.;
            assert!((crate::platte::flaeche(&rund) - soll).abs() < 1e-9);
            assert_eq!(rund[0], ring[0]);
            assert_eq!(ersetzen(&rund, &w, &bogen, &gerade(&w)).unwrap(), ring);
            // Ein zweiter Lauf ändert nichts mehr.
            assert_eq!(ersetzen(&rund, &w, &bogen, &bogen).unwrap(), rund);
        }
    }

    #[test]
    fn wand_in_einer_durchgehenden_kante_erhaelt_eigene_ecken() {
        let ring: Vec<Pt> = [(0., 0.), (9., 0.), (9., 5.), (0., 5.)].map(|(x, y)| Pt::new(x, y)).into();
        let w = wand(Pt::new(2., 0.), Pt::new(8., 0.));
        let bogen = achse(&stand(-1.), &w);
        let rund = ersetzen(&ring, &w, &gerade(&w), &bogen).unwrap();
        assert!((crate::platte::flaeche(&rund) - (45. + 25. * 0.6f64.asin() - 12.)).abs() < 1e-9);
        assert_eq!(ersetzen(&rund, &w, &bogen, &gerade(&w)).unwrap(), ring);
        // Eine Kante neben der Wand bleibt, wie sie ist.
        let daneben = wand(Pt::new(2., 1.), Pt::new(8., 1.));
        assert!(ersetzen(&ring, &daneben, &gerade(&daneben), &achse(&stand(-1.), &daneben)).is_none());
    }
}
