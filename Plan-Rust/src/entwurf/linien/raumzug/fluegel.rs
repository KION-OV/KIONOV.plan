//! Türbogen und Türblatt an einer durchgezogenen Wand. Eine kurze
//! helle Fläche allein ist kein Beleg. Das Bogenzeichen muss am
//! Wandzug hängen und eindeutig in eine der vier Richtungen weisen.
use super::super::dist;
use super::{Feld, Lines};
type Schnitt = (usize, f64, f64, bool);

// Möbel können dieselben Maße und Rundungen haben wie ein Türflügel.
// Ihre Linien enden jedoch in der Zeichnung, ohne das Haus zu berühren.
struct Tinte<'a> {
    maske: &'a [bool],
    w: usize,
    h: usize,
    besucht: Vec<u8>,
}
impl Tinte<'_> {
    fn am_wandzug(&mut self, f: &Feld) -> bool {
        // Der erste Punkt liegt am oberen, linken Rand der freien Fläche.
        let start = f.punkte[0] as usize - self.w;
        if !self.maske[start] {
            return false;
        }
        if self.besucht[start] > 0 {
            return self.besucht[start] == 2;
        }
        let mut zusammen = vec![start];
        let mut von = [self.w, self.h];
        let mut bis = [0; 2];
        self.besucht[start] = 1;
        let mut i = 0;
        while i < zusammen.len() {
            let p = zusammen[i];
            i += 1;
            let (x, y) = (p % self.w, p / self.w);
            von[0] = von[0].min(x);
            von[1] = von[1].min(y);
            bis[0] = bis[0].max(x);
            bis[1] = bis[1].max(y);
            for j in y.saturating_sub(1)..=(y + 1).min(self.h - 1) {
                for k in x.saturating_sub(1)..=(x + 1).min(self.w - 1) {
                    let q = j * self.w + k;
                    if self.maske[q] && self.besucht[q] == 0 {
                        self.besucht[q] = 1;
                        zusammen.push(q)
                    }
                }
            }
        }
        let gross =
            (bis[0] - von[0]).max(bis[1] - von[1]) as f64 > 0.29 * self.w.min(self.h) as f64;
        if gross {
            for p in zusammen {
                self.besucht[p] = 2
            }
        }
        gross
    }
}

// Ein Viertelbogen schließt nur zu einer Seite mit beiden geraden
// Kanten. Die freie Fläche des Sektors liefert Öffnungsart und Lage.
fn anschlag(f: &Feld, w: usize) -> Option<Vec<[usize; 2]>> {
    let mut deckung = [0usize; 4];
    let mut ecken = [0usize; 4];
    for &p in &f.punkte {
        let p = p as usize;
        let x = (p % w) as f64;
        let y = (p / w) as f64;
        let dx = [(x - f.von[0]) / f.breite(0), (f.bis[0] - x) / f.breite(0)];
        let dy = [(y - f.von[1]) / f.breite(1), (f.bis[1] - y) / f.breite(1)];
        for (i, u) in dx.iter().enumerate() {
            for (j, v) in dy.iter().enumerate() {
                ecken[i + 2 * j] += usize::from(*u < 0.24 && *v < 0.24);
                deckung[i + 2 * j] += usize::from(u * u + v * v <= 1.);
            }
        }
    }
    let n = f.punkte.len() as f64;
    let mut richtung = [0, 1, 2, 3];
    richtung.sort_unstable_by_key(|&i| std::cmp::Reverse(deckung[i]));
    let i = richtung[0];
    let beste = deckung[i] as f64;
    // Bei einer schiefen Skizze können zwei benachbarte Kreismitten
    // passen. Die gemeinsame Wand muss eindeutig sein. Ein Tisch oder
    // ein Rahmen mit vier ähnlich gut passenden Ecken scheidet aus.
    if beste < 0.82 * n {
        return None;
    }
    if beste - (deckung[richtung[3]] as f64) < 0.065 * n {
        // Manche Türbögen sind sehr bauchig. Dort muss allein die dem
        // Anschlag gegenüberliegende Ecke im Begrenzungsrahmen fehlen.
        let eckflaeche = 0.24 * 0.24 * (f.breite(0) + 1.) * (f.breite(1) + 1.);
        for (j, &anzahl) in ecken.iter().enumerate() {
            let anteil = anzahl as f64 / eckflaeche;
            if (j == 3 - i && anteil > 0.34) || (j != 3 - i && anteil < 0.46) {
                return None;
            }
        }
        return Some(vec![[i % 2, i / 2]]);
    }
    let mut moeglich = vec![[i % 2, i / 2]];
    let j = richtung[1];
    if beste - (deckung[j] as f64) < 0.04 * n && i + j != 3 {
        moeglich.push([j % 2, j / 2]);
    }
    Some(moeglich)
}

pub(super) fn suchen(
    l: &Lines,
    klein: &[Feld],
    d: f64,
    bild: &[bool],
    w: usize,
    h: usize,
) -> Vec<Schnitt> {
    let mut tinte = Tinte {
        maske: bild,
        w,
        h,
        besucht: vec![0; bild.len()],
    };
    let mut neu: Vec<Schnitt> = vec![];
    for f in klein {
        if f.klein() < 0.015 * d
            || f.gross() > 0.185 * d
            || f.klein() < f.gross() * 0.49
            || !(0.43..0.945).contains(&f.frei)
            || !tinte.am_wandzug(f)
        {
            continue;
        }
        let Some(gelenk) = anschlag(f, w) else {
            continue;
        };
        let mut treffer = vec![];
        for (i, [a, b]) in l.edges().enumerate() {
            let k = if a[0] == b[0] {
                0
            } else if a[1] == b[1] {
                1
            } else {
                continue;
            };
            let neben = 1 - k;
            let mitte = (f.von[neben] + f.bis[neben]) * 0.5;
            let anteil = (mitte - a[neben]) / (b[neben] - a[neben]);
            let delta = gelenk
                .iter()
                .map(|g| ([f.von[k], f.bis[k]][g[k]] - a[k]).abs())
                .fold(f64::INFINITY, f64::min);
            if delta > 0.26 * f.breite(k) + 0.01 * d {
                continue;
            }
            let breit = f.breite(neben) + 0.005 * d;
            let laenge = dist(a, b);
            if anteil.min(1. - anteil) * laenge < breit * 0.52 {
                continue;
            }
            treffer.push((i, anteil, breit, false));
        }
        if let [t] = treffer.as_slice() {
            let [a, b] = l.edges().nth(t.0).unwrap();
            let lang = dist(a, b);
            if !neu
                .iter()
                .any(|q| q.0 == t.0 && (q.1 - t.1).abs() * lang <= (q.2 + t.2) * 0.5 + 0.006 * d)
            {
                neu.push(*t);
            }
        }
    }
    neu.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)));
    neu
}
