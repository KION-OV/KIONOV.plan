//! Karopapier kann auch ohne Zeichnung geschlossene Flächen ergeben.
//! Nur regelmäßige Reihen in beiden Richtungen gelten als Raster. Der
//! Maßstab bleibt eine bewusste Eingabe und folgt nie aus der Kästchenzahl.
use super::*;
mod auswahl;

#[derive(Clone, Copy, Debug)]
pub(super) struct Karo {
    pub schritt: [f64; 2],
    pub grenze: usize,
}

struct Reihe {
    punkte: Vec<usize>,
    schritt: f64,
}

fn teilung(p: &[u32], quer: usize) -> Option<Reihe> {
    let n = p.len();
    let mut spitzen = Vec::new();
    let rand = 5;
    let netto = |i: usize| (2 * p[i]).saturating_sub(p[i - rand] + p[i + rand]);
    for i in rand + 3..n - rand - 3 {
        let wert = netto(i);
        if wert < 6 * quer as u32
            || netto(i + 1) >= wert
            || (i - 3..=i + 3).any(|j| netto(j) > wert)
        {
            continue;
        }
        spitzen.push(i)
    }
    if spitzen.len() < 8 {
        return None;
    }
    // Auch ein unterbrochener Teilstrich und eine dazwischenliegende
    // Schriftkante dürfen die ganze Reihe nicht zum Verschwinden bringen.
    let mut beste = Vec::new();
    let mut schritt = 0.;
    let mut anteil = 0.;
    let max = (n / 6).min(160);
    let mut stimmen = vec![0usize; max + 1];
    for a in spitzen.windows(2) {
        let s = a[1] - a[0];
        for i in s.saturating_sub(1).max(7)..=(s + 1).min(max) {
            stimmen[i] += 1;
        }
    }
    let mut moeglich = (7..=max).filter(|&i| stimmen[i] >= 4).collect::<Vec<_>>();
    moeglich.sort_by_key(|&i| std::cmp::Reverse(stimmen[i]));
    for k in moeglich.into_iter().take(6) {
        let toleranz = (k as f64 * 0.095).max(1.6);
        for (i, &start) in spitzen.iter().enumerate() {
            let mut pass = vec![start];
            let mut z = 0;
            let mut dx = k as f64;
            for &punkt in &spitzen[i + 1..] {
                let abstand = (punkt - start) as f64;
                let nr = (abstand / dx).round() as usize;
                if nr > z + 2 {
                    break;
                }
                if nr <= z || (abstand - nr as f64 * dx).abs() > toleranz {
                    continue;
                }
                let neu = abstand / nr as f64;
                if (neu - k as f64).abs() > 1.5 {
                    continue;
                }
                pass.push(punkt);
                z = nr;
                dx = neu;
                let deckung = pass.len() as f64 / (z + 1) as f64;
                if pass.len() >= 8
                    && deckung >= 0.76
                    && abstand >= 0.48 * n as f64
                    && (pass.len() > beste.len() || pass.len() == beste.len() && deckung > anteil)
                {
                    beste.clone_from(&pass);
                    schritt = dx;
                    anteil = deckung;
                }
            }
        }
    }
    (!beste.is_empty()).then_some(Reihe {
        punkte: beste,
        schritt,
    })
}

impl Karo {
    pub(super) fn suchen(bild: &GrayImage, papier: usize) -> Option<Self> {
        let (w, h) = (bild.width() as usize, bild.height() as usize);
        if w.min(h) < 128 || papier < 142 {
            return None;
        }
        let mut x = vec![0u32; w];
        let mut y = vec![0u32; h];
        for (j, zeile) in bild.as_raw().chunks_exact(w).enumerate() {
            for (p, &wert) in x.iter_mut().zip(zeile) {
                let dunkel = papier.saturating_sub(wert as usize).min(100) as u32;
                *p += dunkel;
                y[j] += dunkel;
            }
        }
        let reihen = [teilung(&x, h)?, teilung(&y, w)?];
        let schritt = reihen.each_ref().map(|r| r.schritt);
        if schritt[0].max(schritt[1]) > 1.8 * schritt[0].min(schritt[1]) {
            return None;
        }
        let mut helligkeit = [0usize; 256];
        let mut summe = 0;
        for (k, r) in reihen.iter().enumerate() {
            let quer = if k == 0 { h } else { w };
            let breite = (r.schritt * 0.11).round().clamp(1., 4.) as usize;
            for &q in &r.punkte {
                for i in (0..quer).step_by(2) {
                    let wert = (q - breite..=q + breite)
                        .map(|p| {
                            let index = if k == 0 { i * w + p } else { p * w + i };
                            bild.as_raw()[index] as usize
                        })
                        .min()?;
                    if wert + 10 < papier {
                        helligkeit[wert] += 1;
                        summe += 1;
                    }
                }
            }
        }
        if summe < w + h {
            return None;
        }
        let mut s = 0;
        let raster = helligkeit.iter().position(|v| {
            s += v;
            s * 100 >= summe * 45
        })?;
        let grenze = raster.saturating_sub(46).min(papier.saturating_sub(46));
        Some(Self { schritt, grenze })
    }
}
