//! Vorschläge aus der Dachgeometrie: Anschlagpunkte entlang der freien
//! Dachränder einer Fläche und ein Schneefang parallel zur Traufe. Gerechnet
//! wird mit den eingegebenen Grenzwerten, eigene Werte bringt das Programm
//! nicht mit.
use super::flaeche::*;
use super::kontrolle::{hindernis, module, Modul};
use super::*;
use crate::baukoerper::dach::{daecher, innen, Dach};
use crate::detail::Book;
use crate::platte::strecken;

fn dach<'a>(b: &'a Book, id: &str) -> R<&'a Dach> {
    daecher(b).iter().find(|d| d.id == id).ok_or_else(|| "Das Dach fehlt.".into())
}
/// Nächster freier Name, etwa „AP 3“.
pub(super) fn neuer_name(s: &Dachsicherheit, art: &str) -> String {
    let mut i = 1;
    while s.bauteile.iter().any(|t| t.name == format!("{art} {i}")) {
        i += 1;
    }
    format!("{art} {i}")
}

/// Stellen entlang eines Rands, der von 0 bis `l` reicht. `von` und `bis` sind
/// die Stellen an Ecken, an denen ein weiterer freier Rand anschließt. Vom Seil
/// aus reicht jede Stelle um `halb` nach beiden Seiten.
fn teilung(l: f64, von: Option<f64>, bis: Option<f64>, halb: f64) -> Vec<f64> {
    let weite = 2. * halb;
    let stuecke = |x: f64| (x - 1e-9).ceil().max(1.);
    let ab_ecke = |rest: f64| {
        if rest <= halb + 1e-9 {
            return vec![0.];
        }
        // Die letzte Stelle deckt noch einen halben Schritt bis zum Ende.
        let n = stuecke(rest / weite - 0.5);
        (0..=n as usize).map(|i| rest / (n + 0.5) * i as f64).collect()
    };
    match (von, bis) {
        (Some(a), Some(b)) if b - a < 1e-6 => vec![(a + b) * 0.5],
        (Some(a), Some(b)) => {
            let n = stuecke((b - a) / weite);
            (0..=n as usize).map(|i| a + (b - a) * i as f64 / n).collect()
        }
        (Some(a), None) => ab_ecke(l - a).into_iter().map(|t| a + t).collect(),
        (None, Some(b)) => ab_ecke(b).into_iter().map(|t| b - t).collect(),
        (None, None) => {
            let n = stuecke(l / weite);
            (0..n as usize).map(|i| l * (i as f64 + 0.5) / n).collect()
        }
    }
}

/// Anschlagpunkte im geforderten Randabstand, so dicht, dass sich die
/// erreichbaren Bereiche am Dachrand berühren.
pub(super) fn punkte(b: &Book, id: &str, dach_id: &str, (teil, kante): (usize, usize)) -> R<(Vec<Bauteil>, String)> {
    let d = dach(b, dach_id)?;
    let s = &b.dachsicherheit;
    let (Some(rand), Some(seil)) = (s.grenze(dach_id, Grenze::Randabstand), s.grenze(dach_id, Grenze::Seillaenge))
    else {
        return Err("Zuerst Randabstand und Seillänge mit Quelle eintragen.".into());
    };
    if seil <= rand + 1e-6 {
        return Err("Die Seillänge muss größer sein als der Randabstand, sonst ist kein Dachrand erreichbar.".into());
    }
    let halb = (seil * seil - rand * rand).sqrt();
    let h = Haut::mit_einbauten(b, d)?;
    let r = Rahmen::neu(d, &h.f, teil, kante)?;
    let ringe: Vec<&[Pt]> =
        h.f.iter().filter(|f| (f.teil, f.kante) == (teil, kante)).map(|f| f.ring.as_slice()).collect();
    let auf = |p: Pt| ringe.iter().any(|x| innen(x, p));
    let eben = |p: Pt| {
        let (s, v) = r.lokal(p);
        Pt::new(s, v)
    };
    // Freie Ränder dieser Fläche, abgewickelt in die Dachfläche.
    struct Kante {
        a: Pt,
        b: Pt,
        u: Pt,
        n: Pt,
    }
    let kanten: Vec<Kante> = h
        .rand
        .iter()
        .filter_map(|x| {
            let (a, b) = (eben(x.a), eben(x.b));
            let (u, m) = (richtung(a, b), (a + b) * 0.5);
            let n = Pt::new(-u.y, u.x);
            let n = [n, n * -1.].into_iter().find(|n| {
                let q = m + *n * 2e-3;
                auf(r.punkt(q.x, q.y))
            })?;
            Some(Kante { a, b, u, n })
        })
        .collect();
    if kanten.is_empty() {
        return Err("Diese Dachfläche hat keinen freien Dachrand.".into());
    }
    let mut stellen: Vec<Pt> = Vec::new();
    for (i, k) in kanten.iter().enumerate() {
        // Schnitt der beiden Linien im Randabstand, gemessen entlang `k`.
        let ecke = |p: Pt| {
            let nachbar = kanten.iter().enumerate().find(|(j, x)| {
                *j != i && x.a.dist(p).min(x.b.dist(p)) < 1e-6 && cross(k.u, x.u).abs() > 1e-6
            })?;
            let x = nachbar.1;
            let (p0, q0) = (k.a + k.n * rand, x.a + x.n * rand);
            Some(cross(q0 - p0, x.u) / cross(k.u, x.u))
        };
        let l = k.a.dist(k.b);
        let (von, bis) = (ecke(k.a), ecke(k.b));
        // An Grat und Kehle endet die Linie schon vor dem Ende des Rands.
        let linie = [k.a + k.n * rand, k.b + k.n * rand].map(|q| r.punkt(q.x, q.y));
        let frei = ringe.iter().flat_map(|x| strecken(x, linie[0], linie[1]));
        let plan = linie[0].dist(linie[1]);
        let (lo, hi) = frei.fold((f64::MAX, f64::MIN), |(lo, hi), (u, v)| (lo.min(u / plan * l), hi.max(v / plan * l)));
        for t in teilung(l, von, bis, halb) {
            let t = if lo > hi {
                t
            } else {
                t.max(if von.is_none() { lo } else { f64::MIN }).min(if bis.is_none() { hi } else { f64::MAX })
            };
            let q = k.a + k.n * rand + k.u * t;
            let q = r.punkt(q.x, q.y);
            if !stellen.iter().any(|p| p.dist(q) < 1e-3) {
                stellen.push(q);
            }
        }
    }
    let alle = module(b);
    let module: Vec<&Modul> = alle.iter().filter(|m| m.dach == dach_id).collect();
    let frei = s.grenze(dach_id, Grenze::Freiraum);
    let vorhanden: Vec<Pt> = s.bauteile.iter().filter(|t| t.dach == dach_id).filter_map(|t| s.punkt(&t.id)).collect();
    let gesamt = stellen.len();
    stellen.retain(|p| {
        h.randabstand(*p).is_some_and(|a| a >= rand - 1e-6)
            && h.gaube_an(*p).is_none()
            && !h.einbauten.iter().any(|e| innen(&e.0, *p))
            && hindernis(&h, &module, *p, frei).is_none()
            && !vorhanden.iter().any(|v| v.dist(*p) < 0.05)
    });
    if stellen.is_empty() {
        return Err(format!(
            "Auf dieser Dachfläche findet sich keine freie Stelle mit {} m Randabstand für einen weiteren Anschlagpunkt.",
            zahl(rand, 2)
        ));
    }
    let mut neu = s.clone();
    let mut out = Vec::new();
    for (n, p) in stellen.iter().enumerate() {
        let f = h.flaeche_an(*p).map_or((teil, kante), |f| (f.teil, f.kante));
        let t = Bauteil {
            id: format!("{id}-{}", n + 1),
            name: neuer_name(&neu, "AP"),
            dach: dach_id.into(),
            lage: Lage::Anschlagpunkt { ort: Ort::neu(f, *p) },
        };
        neu.bauteile.push(t.clone());
        out.push(t);
    }
    let mut text = if out.len() == 1 { "1 Anschlagpunkt".to_owned() } else { format!("{} Anschlagpunkte", out.len()) };
    text += &format!(" auf {} {} vorgeschlagen", d.name, d.teilname((teil, kante)));
    match gesamt - out.len() {
        0 => {}
        1 => text += ", 1 Stelle ist nicht frei",
        n => text += &format!(", {n} Stellen sind nicht frei"),
    }
    Ok((out, text))
}

/// Schneefang im Abstand `hoehe` von der Traufe, in der Dachfläche gemessen.
/// `seite` bleibt an den Enden und an Gauben, Einbauten und Modulen frei.
pub(super) fn schneefang(
    b: &Book,
    id: &str,
    dach_id: &str,
    (teil, kante): (usize, usize),
    hoehe: f64,
    seite: f64,
) -> R<(Vec<Bauteil>, String)> {
    let d = dach(b, dach_id)?;
    let h = Haut::mit_einbauten(b, d)?;
    let r = Rahmen::neu(d, &h.f, teil, kante)?;
    if d.teile[teil].neigung_von(kante) <= FLACH_BIS {
        return Err("Ein Schneefang gehört auf eine geneigte Dachfläche.".into());
    }
    bereich(hoehe, 0., r.tiefe, "Schneefang", "Abstand zur Traufe", "m")?;
    bereich(seite, 0., 20., "Schneefang", "Abstand zu den Seiten", "m")?;
    let (a, e) = (r.punkt(-1., hoehe), r.punkt(r.breite + 1., hoehe));
    let u = richtung(a, e);
    let ringe = h.f.iter().filter(|f| (f.teil, f.kante) == (teil, kante));
    let ganz = vereinen(ringe.flat_map(|f| strecken(&f.ring, a, e)).collect());
    let alle = module(b);
    let mut stoert: Vec<(f64, f64)> = h.gauben.iter().flat_map(|g| strecken(&g.0, a, e)).collect();
    stoert.extend(h.einbauten.iter().flat_map(|g| strecken(&g.0, a, e)));
    stoert.extend(alle.iter().filter(|m| m.dach == dach_id).flat_map(|m| strecken(&m.ecken, a, e)));
    let frei: Vec<(f64, f64)> = ganz
        .into_iter()
        .flat_map(|(x, y)| luecken(x, y, stoert.clone()))
        .map(|(x, y)| (x + seite, y - seite))
        .filter(|(x, y)| y - x >= 0.1)
        .collect();
    if frei.is_empty() {
        return Err("In diesem Abstand zur Traufe bleibt kein Platz für einen Schneefang.".into());
    }
    let mut neu = b.dachsicherheit.clone();
    let mut out = Vec::new();
    for (n, (x, y)) in frei.iter().enumerate() {
        let ort = |x: f64| Ort::neu((teil, kante), a + u * x);
        let t = Bauteil {
            id: format!("{id}-{}", n + 1),
            name: neuer_name(&neu, "Schneefang"),
            dach: dach_id.into(),
            lage: Lage::Schneefang { von: ort(*x), bis: ort(*y) },
        };
        neu.bauteile.push(t.clone());
        out.push(t);
    }
    let summe: f64 = frei.iter().map(|(x, y)| y - x).sum();
    let was = if out.len() == 1 { "Schneefang".to_owned() } else { format!("Schneefang in {} Abschnitten", out.len()) };
    let text = format!(
        "{was} auf {} {} mit {} m vorgeschlagen",
        d.name,
        d.teilname((teil, kante)),
        zahl(summe, 2)
    );
    Ok((out, text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn teilung_deckt_den_ganzen_rand() {
        let halb = 5f64.sqrt();
        // Beide Ecken frei: 7,28 m brauchen zwei Schritte zu höchstens 4,47 m.
        assert_eq!(teilung(11.28, Some(2.), Some(9.28), halb), vec![2., 5.64, 9.28]);
        for (l, von, bis) in [
            (5.625, Some(2.), None),
            (5.625, None, Some(3.625)),
            (11., None, None),
            (3., Some(2.), None),
            (20., Some(2.), Some(18.)),
        ] {
            let mut t = teilung(l, von, bis, halb);
            t.sort_by(f64::total_cmp);
            assert!(t.windows(2).all(|w| w[1] - w[0] <= 2. * halb + 1e-9), "{t:?}");
            if von.is_none() {
                assert!(t[0] <= halb + 1e-9, "{t:?}");
            }
            if bis.is_none() {
                assert!(l - t[t.len() - 1] <= halb + 1e-9, "{t:?}");
            }
        }
    }
}
