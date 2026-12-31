//! Zusammenhängende, mit einem Stift gezeichnete Räume. Wandachsen müssen
//! im Bild belegt sein, auch bei zurückspringenden Fassaden.
//! Bei offenen oder mehrdeutigen Rändern bleibt die Kontursuche
//! für freie Grundrisse zuständig.
use super::{Lines, P};
mod fluegel;
mod auswahl;
pub(super) fn angeklickt(maske:&[bool],w:usize,h:usize,start:u32)->Option<Lines>{
    auswahl::lesen(maske,w,h,start)
}
pub(super) mod kontur;
pub(super) fn einzelkontur(maske:&[bool],w:usize,h:usize,wahl:Option<u32>)->Option<Lines>{
    kontur::lesen(maske,w,h,wahl)
}
mod netz;
mod raster;

#[derive(Debug)]
struct Feld {
    punkte: Vec<u32>,
    // Grenzen entlang x und y in Bildkoordinaten.
    von: P,
    bis: P,
    // Anteil der freien Pixel innerhalb der vier tragenden Linien.
    frei: f64,
}
impl Feld {
    fn breite(&self, k: usize) -> f64 {
        self.bis[k] - self.von[k]
    }
    fn klein(&self) -> f64 {
        self.breite(0).min(self.breite(1))
    }
    fn gross(&self) -> f64 {
        self.breite(0).max(self.breite(1))
    }
}

fn innen(punkte: Vec<u32>, [x, y, a, z]: [usize; 4]) -> Feld {
    let frei = punkte.len() as f64 / ((a - x + 1) * (z - y + 1)) as f64;
    Feld {
        von: [x as f64, y as f64],
        bis: [a as f64, z as f64],
        frei,
        punkte,
    }
}

// Vierer-Nachbarschaft lässt auch eine nur diagonal berührende
// Stiftlinie geschlossen. Die unbeschränkte Fläche am Bildrand entfällt.
fn felder(maske: &[bool], w: usize, h: usize, d: f64) -> Option<Vec<Feld>> {
    let min = (d * 0.017).max(5.) as usize;
    let mut besucht = maske.to_vec();
    let mut zu = Vec::with_capacity(w + h);
    let mut punkte = Vec::new();
    let mut ergebnis = vec![];
    for start in 0..besucht.len() {
        if besucht[start] {
            continue;
        }
        zu.push(start);
        besucht[start] = true;
        let mut b = [w, h, 0, 0];
        let mut rand = false;
        punkte.clear();
        while let Some(p) = zu.pop() {
            let (i, j) = (p % w, p / w);
            if i == 0 || j == 0 || i + 1 == w || j + 1 == h {
                rand = true
            }
            if !rand {
                b[0] = b[0].min(i);
                b[1] = b[1].min(j);
                b[2] = b[2].max(i);
                b[3] = b[3].max(j);
                punkte.push(p as u32);
            }
            let mut pruefe = |n: usize| {
                if !besucht[n] {
                    besucht[n] = true;
                    zu.push(n);
                }
            };
            if i > 0 {
                pruefe(p - 1)
            }
            if i + 1 < w {
                pruefe(p + 1)
            }
            if j > 0 {
                pruefe(p - w)
            }
            if j + 1 < h {
                pruefe(p + w)
            }
        }
        if rand || punkte.len() < min * min / 2 || b[2] - b[0] < min || b[3] - b[1] < min {
            continue;
        }
        ergebnis.push(innen(std::mem::take(&mut punkte), b));
        if ergebnis.len() > 320 {
            return None;
        }
    }
    ergebnis.sort_by(|x, y| y.punkte.len().cmp(&x.punkte.len()));
    Some(ergebnis)
}

/// Nur über eine gemeinsame Seite verbundene Felder zählen als
/// derselbe Baukörper. Eine einzelne gemeinsame Ecke reicht nicht aus.
fn zusammenhang(felder: &mut [Vec<Option<usize>>], nr: usize, einzel: bool) -> Option<bool> {
    let (w, h) = (felder.first()?.len(), felder.len());
    let start = felder.iter().flatten().position(|f| *f == Some(nr))?;
    let mut besucht = vec![false; w * h];
    let mut stapel = vec![start];
    besucht[start] = true;
    while let Some(p) = stapel.pop() {
        let mut pruefe = |i: usize| {
            let f = felder[i / w][i % w];
            if !besucht[i] && f.is_some() && (!einzel || f == Some(nr)) {
                besucht[i] = true;
                stapel.push(i)
            }
        };
        if p % w > 0 {
            pruefe(p - 1)
        }
        if p % w + 1 < w {
            pruefe(p + 1)
        }
        if p >= w {
            pruefe(p - w)
        }
        if p + w < w * h {
            pruefe(p + w)
        }
    }
    let mut getrennt = false;
    for (f, behalten) in felder.iter_mut().flatten().zip(besucht) {
        if !behalten && f.is_some() {
            // Eine in der Skizze zusammenhängende Fläche darf bei der
            // Rasterung nicht in zwei Teilräume zerfallen.
            if *f == Some(nr) {
                return None;
            }
            getrennt = true;
            *f = None;
        }
    }
    Some(getrennt)
}

pub(super) fn lesen(
    maske: &[bool],
    w: usize,
    h: usize,
    d: f64,
    wahl: Option<(u32, bool)>,
) -> Option<Result<Lines, String>> {
    if d < 280. || w > 3 * h || h > 3 * w {
        return None;
    }
    let mut alle = felder(maske, w, h, d)?;
    let groesste = alle.first()?.punkte.len() as f64;
    if groesste < 0.022 * (w * h) as f64 {
        return None;
    }
    let klein = (groesste * 0.082).max(d * d * 0.008);
    let n = alle.partition_point(|f| f.punkte.len() as f64 >= klein);
    if !(1..=36).contains(&n) || n < 2 && wahl.is_none() {
        return None;
    }
    let rest = alle.split_off(n);
    let raeume = &alle;
    for f in raeume {
        if f.klein() < d * 0.065 || f.klein() < f.gross() * 0.10 || f.frei < 0.16 || f.frei > 1. {
            return None;
        }
    }
    let (x, y, mut z, schraeg) = raster::aufteilen(raeume, w, h, d)?;
    let (nr, einzel) = match wahl {
        Some((p, einzel)) => (raeume.iter().position(|r| r.punkte.contains(&p))?, einzel),
        None => (0, false),
    };
    let getrennt = zusammenhang(&mut z, nr, einzel)?;
    let anzahl = z
        .iter()
        .flatten()
        .flatten()
        .collect::<std::collections::BTreeSet<_>>()
        .len();
    let mut linien = netz::verbinden(x, y, z, &schraeg, maske, w, h, d)?;
    let schnitte = fluegel::suchen(&linien, &rest, d, maske, w, h);
    // Nur geschlossene Raumgruppen mit belegten Türbögen. Damit bleibt
    // die Lesart eines Plankopfs oder einer Tabelle ausgeschlossen.
    if wahl.is_none() {
        // Eine Treppe mit gewendelten Stufen kann wie ein einzelner
        // Türbogen aussehen. Für große Raumgruppen mehrere voneinander
        // unabhängige Türzeichen fordern. Andernfalls die Methode für
        // technische Pläne verwenden. Gezielte Auswahl bleibt möglich.
        if schnitte.is_empty() || schnitte.len() * 2 < anzahl {
            return None;
        }
        if getrennt {
            return Some(Err("Mehrere getrennte Bereiche. Mit „Gebäudeteil wählen“ in einen Raum klicken oder den Ausschnitt eingrenzen.".into()));
        }
        if linien.inside.is_empty() {
            return None;
        }
    }
    linien.cuts = schnitte;
    Some(Ok(linien))
}
