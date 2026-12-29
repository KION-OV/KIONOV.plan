//! ENT-04 · Lokale Erkennung im geraden, skalierten Blatt. Sie sucht dicke
//! Bänder für Wände, Unterbrechungen darin für Öffnungen, gleich weit entfernte
//! Linien für Treppen und Linien mit Strichen für Maßketten. Nur waagrechte
//! und senkrechte Bauteile. Texte liest sie nicht.
use super::bild::{flecken, laeufe, Grau, Maske, Summen};
use super::{Anschlag, Stelle, Typ, Was, R};
use crate::kern::Pt;

/// Tinte ist, was dunkler als dieser Anteil des Papiers ringsum ist.
pub(super) const SCHWELLE: f32 = 0.6;
/// Dünnste und dickste Wand in Metern.
const WAND: (f64, f64) = (0.05, 0.62);
/// Kleinste Dicke, ab der Tinte als Fläche und nicht als Strich gilt.
const FLAECHE: f64 = 0.07;
/// Lichte Weite, ab der eine Lücke ohne Symbol zwei Wände trennt.
const TRENNUNG: f64 = 2.;
const OEFFNUNG: f64 = 4.;
/// Anteil getroffener Punkte, ab dem ein Viertelkreis als Türbogen gilt.
const BOGEN: f64 = 0.75;

/// Darstellung der Wände im Papierplan.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Wandbild {
    /// Gefüllt, und wenn das kaum etwas liefert, als Umriss.
    #[default]
    Selbst,
    Gefuellt,
    /// Nur Umrisslinien oder Schraffur.
    Umriss,
}

/// Gefundene Teile in Blattmetern. Ein Text nennt den Grund der Unsicherheit.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Fund {
    pub teile: Vec<(Was, Option<String>)>,
    pub stellen: Vec<Stelle>,
}

/// Dunkle Punkte gegen das Papier in der Umgebung. Schatten und
/// Helligkeitsabfall stören dadurch nicht.
pub(super) fn tinte(g: &Grau, schwelle: f32) -> Maske {
    const Q: usize = 40;
    let (b, h) = (g.b, g.h);
    let t = Summen::neu(b, h, |i| g.px[i] as u32);
    let mut glatt = vec![0f32; b * h];
    for y in 0..h {
        for x in 0..b {
            let (s, n) = t.feld(x.saturating_sub(1), y.saturating_sub(1), x + 2, y + 2);
            glatt[y * b + x] = s as f32 / n as f32;
        }
    }
    let (bb, bh) = (b.div_ceil(Q), h.div_ceil(Q));
    let mut hell = vec![0f32; bb * bh];
    for j in 0..bh {
        for i in 0..bb {
            let mut v: Vec<f32> = (j * Q..((j + 1) * Q).min(h))
                .flat_map(|y| glatt[y * b + i * Q..y * b + ((i + 1) * Q).min(b)].iter().copied())
                .collect();
            let n = (v.len() as f32 * 0.8) as usize;
            v.select_nth_unstable_by(n, f32::total_cmp);
            hell[j * bb + i] = v[n];
        }
    }
    // Ein Block kann ganz in einer Wand liegen. Es zählt der hellste Nachbar.
    let papier: Vec<f32> = (0..bb * bh)
        .map(|n| {
            let (j, i) = (n / bb, n % bb);
            let mut m = 0f32;
            for v in j.saturating_sub(1)..(j + 2).min(bh) {
                for u in i.saturating_sub(1)..(i + 2).min(bb) {
                    m = m.max(hell[v * bb + u]);
                }
            }
            m
        })
        .collect();
    let ort = |v: usize, n: usize| {
        let p = ((v as f32 + 0.5) / Q as f32 - 0.5).clamp(0., (n - 1) as f32);
        let a = p as usize;
        (a, (a + 1).min(n - 1), p - a as f32)
    };
    // Am Blattrand steht nichts, dort liegen Schnittkante und Tischplatte.
    let rand = (b.min(h) / 100).max(1);
    let mut m = Maske::neu(b, h);
    for y in rand..h.saturating_sub(rand) {
        let (y0, y1, fy) = ort(y, bh);
        for x in rand..b.saturating_sub(rand) {
            let (x0, x1, fx) = ort(x, bb);
            let oben = papier[y0 * bb + x0] * (1. - fx) + papier[y0 * bb + x1] * fx;
            let unten = papier[y1 * bb + x0] * (1. - fx) + papier[y1 * bb + x1] * fx;
            m.v[y * b + x] = glatt[y * b + x] < (oben * (1. - fy) + unten * fy) * schwelle;
        }
    }
    m
}

/// Drehung in Bogenmaß, bei der die Zeichnung am besten auf Zeilen und Spalten
/// liegt. Gesucht wird bis sechs Grad.
pub(super) fn schraeglage(m: &Maske) -> f64 {
    let anzahl = m.v.iter().filter(|v| **v).count();
    if anzahl < 200 {
        return 0.;
    }
    let schritt = (anzahl / 40_000).max(1);
    let punkte: Vec<(f64, f64)> = m
        .v
        .iter()
        .enumerate()
        .filter(|(_, v)| **v)
        .step_by(schritt)
        .map(|(i, _)| ((i % m.b) as f64, (i / m.b) as f64))
        .collect();
    let halb = (m.b + m.h) as f64;
    let mut faecher = vec![0u32; (m.b + m.h) * 3];
    let mut guete = |grad: f64| {
        let t = grad.to_radians().tan();
        let mut summe = 0f64;
        for gekippt in [false, true] {
            faecher.iter_mut().for_each(|f| *f = 0);
            for &(x, y) in &punkte {
                let (u, v) = if gekippt { (y, -x) } else { (x, y) };
                let i = (v - u * t + halb).floor().max(0.) as usize;
                if let Some(f) = faecher.get_mut(i) {
                    *f += 1;
                }
            }
            summe += faecher.iter().map(|f| *f as f64 * *f as f64).sum::<f64>();
        }
        summe
    };
    let mut beste = (guete(0.), 0.);
    let mut probieren = |grad: f64, beste: &mut (f64, f64)| {
        let g = guete(grad);
        if g > beste.0 {
            *beste = (g, grad);
        }
    };
    for i in -12..=12 {
        probieren(i as f64 * 0.5, &mut beste);
    }
    let mitte = beste.1;
    for i in -10..=10 {
        probieren(mitte + i as f64 * 0.05, &mut beste);
    }
    beste.1.to_radians()
}

/// Band einer Wand. Laufende Koordinate `von`–`bis`, Kanten `lo` und `hi`.
#[derive(Clone, Debug)]
struct Band {
    von: f64,
    bis: f64,
    lo: f64,
    hi: f64,
    luecken: Vec<(usize, usize)>,
}
impl Band {
    fn achse(&self) -> f64 {
        (self.lo + self.hi) / 2.
    }
    fn dicke(&self) -> f64 {
        self.hi - self.lo
    }
}

fn mitte(v: &mut [usize]) -> f64 {
    v.sort_unstable();
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2] as f64
    } else {
        (v[n / 2 - 1] + v[n / 2]) as f64 / 2.
    }
}

/// Waagrechte Bänder. `s` ist die Größe eines Bildpunkts in Metern.
fn baender(t: &Maske, s: f64) -> Vec<Band> {
    struct Lauf {
        von: usize,
        bis: usize,
        letzter: (usize, usize),
        lo: Vec<usize>,
        hi: Vec<usize>,
    }
    let (duenn, dick) = (WAND.0 / s, WAND.1 / s);
    let nah = |a: usize, b: usize| a.abs_diff(b) <= 2;
    let (mut offen, mut fertig): (Vec<Lauf>, Vec<Lauf>) = (Vec::new(), Vec::new());
    for x in 0..=t.b {
        let spalte = if x < t.b { laeufe(t.h, |y| t.an(x, y), 0) } else { Vec::new() };
        let mut neu = Vec::new();
        for r in spalte {
            let d = (r.1 - r.0) as f64;
            if d < duenn || d > dick {
                continue;
            }
            let mut l = match offen.iter().position(|o| nah(o.letzter.0, r.0) && nah(o.letzter.1, r.1)) {
                Some(i) => offen.swap_remove(i),
                None => Lauf { von: x, bis: x, letzter: r, lo: Vec::new(), hi: Vec::new() },
            };
            l.bis = x + 1;
            l.letzter = r;
            l.lo.push(r.0);
            l.hi.push(r.1);
            neu.push(l);
        }
        fertig.append(&mut offen);
        offen = neu;
    }
    let mut stuecke: Vec<Band> = fertig
        .into_iter()
        .filter_map(|mut l| {
            let (lo, hi) = (mitte(&mut l.lo), mitte(&mut l.hi));
            let laenge = (l.bis - l.von) as f64;
            (laenge >= (0.2 / s).max(1.2 * (hi - lo))).then(|| Band {
                von: l.von as f64,
                bis: l.bis as f64,
                lo,
                hi,
                luecken: Vec::new(),
            })
        })
        .collect();
    // Fluchtende Stücke gleicher Dicke gehören zu einer Wand.
    stuecke.sort_by(|a, b| (b.bis - b.von).total_cmp(&(a.bis - a.von)));
    let mut aus = Vec::new();
    while !stuecke.is_empty() {
        let kopf = stuecke.remove(0);
        let (gleich, rest): (Vec<Band>, Vec<Band>) = stuecke
            .into_iter()
            .partition(|q| (q.achse() - kopf.achse()).abs() <= 0.05 / s && (q.dicke() - kopf.dicke()).abs() <= 0.07 / s);
        stuecke = rest;
        let gruppe: Vec<Band> = std::iter::once(kopf).chain(gleich).collect();
        let laenge: f64 = gruppe.iter().map(|q| q.bis - q.von).sum();
        let mittel = |f: &dyn Fn(&Band) -> f64| gruppe.iter().map(|q| f(q) * (q.bis - q.von)).sum::<f64>() / laenge;
        let (lo, hi) = (mittel(&|q: &Band| q.lo), mittel(&|q: &Band| q.hi));
        // Der Kern des Bandes entscheidet, wo die Wand unterbrochen ist.
        let d = hi - lo;
        let k0 = (lo + d * 0.2).round() as usize;
        let k1 = ((hi - d * 0.2).round() as usize).max(k0 + 1).min(t.h);
        let voll = |x: usize| (k0..k1).filter(|y| t.an(x, *y)).count() as f64 >= 0.8 * (k1 - k0) as f64;
        let mut von = gruppe.iter().map(|q| q.von).fold(f64::INFINITY, f64::min) as usize;
        let mut bis = gruppe.iter().map(|q| q.bis).fold(0., f64::max) as usize;
        while von > 0 && voll(von - 1) {
            von -= 1;
        }
        while bis < t.b && voll(bis) {
            bis += 1;
        }
        let luecken = laeufe(bis - von, |i| !voll(von + i), 0)
            .into_iter()
            .filter(|(p, q)| (q - p) as f64 >= 0.04 / s)
            .map(|(p, q)| (von + p, von + q))
            .collect();
        aus.push(Band { von: von as f64, bis: bis as f64, lo, hi, luecken });
    }
    aus
}

/// Was in einer Lücke gezeichnet ist.
#[derive(Clone, Copy, Debug)]
struct Symbol {
    linien: usize,
    bogen: f64,
    anschlag: Anschlag,
    zwei: bool,
}
fn symbol(duenn: &Maske, weit: &Maske, luecke: (usize, usize), w: &Band, waagrecht: bool) -> Symbol {
    let (p, q) = (luecke.0 as f64, luecke.1 as f64);
    let breite = q - p;
    let rand = (breite * 0.1) as usize + 1;
    let (x0, x1) = (luecke.0 + rand, luecke.1.saturating_sub(rand));
    // Glaslinien laufen über die ganze Breite.
    let y0 = (w.lo as usize).saturating_sub(2);
    let y1 = (w.hi.ceil() as usize + 3).min(duenn.h);
    let linien = if x1 > x0 {
        let zeile = |i: usize| (x0..x1).filter(|x| duenn.an(*x, y0 + i)).count() as f64 >= 0.75 * (x1 - x0) as f64;
        laeufe(y1.saturating_sub(y0), zeile, 1).len()
    } else {
        0
    };
    // Türbogen: Viertelkreis um eine Leibung mit der Türbreite als Radius.
    let bogen = |cx: f64, cy: f64, sx: f64, sy: f64, r: f64| {
        const N: usize = 24;
        let treffer = (0..N)
            .filter(|i| {
                let f = (8. + 74. * *i as f64 / (N - 1) as f64).to_radians();
                weit.frei(cx + sx * r * f.cos(), cy + sy * r * f.sin())
            })
            .count();
        treffer as f64 / N as f64
    };
    let mut beste = Symbol { linien, bogen: 0., anschlag: Anschlag { anfang: true, seite: true }, zwei: false };
    for cy in [w.achse(), w.lo, w.hi] {
        for sy in [-1., 1.] {
            // Im gekippten Bild zeigt die Wandseite nach der anderen Richtung.
            let seite = (sy > 0.) == waagrecht;
            for f in [0.94, 1., 1.06] {
                for (cx, sx) in [(p, 1.), (q, -1.)] {
                    let v = bogen(cx, cy, sx, sy, breite * f);
                    if v > beste.bogen {
                        beste = Symbol { linien, bogen: v, anschlag: Anschlag { anfang: sx > 0., seite }, zwei: false };
                    }
                }
                let v = bogen(p, cy, 1., sy, breite * f / 2.).min(bogen(q, cy, -1., sy, breite * f / 2.));
                if v > beste.bogen {
                    beste = Symbol { linien, bogen: v, anschlag: Anschlag { anfang: true, seite }, zwei: true };
                }
            }
        }
    }
    beste
}

/// Dünne senkrechte Linien: Lage, Anfang, Ende.
fn striche(m: &Maske, kuerzeste: f64) -> Vec<[f64; 3]> {
    struct Lauf {
        x: (usize, usize),
        y: (usize, usize),
    }
    const DICK: usize = 8;
    let (mut offen, mut aus): (Vec<Lauf>, Vec<[f64; 3]>) = (Vec::new(), Vec::new());
    for x in 0..=m.b {
        let spalte = if x < m.b { laeufe(m.h, |y| m.an(x, y), 3) } else { Vec::new() };
        let mut neu = Vec::new();
        for (a, b) in spalte {
            if ((b - a) as f64) < kuerzeste {
                continue;
            }
            let passt = |o: &Lauf| {
                let gemeinsam = b.min(o.y.1) as f64 - a.max(o.y.0) as f64;
                gemeinsam >= 0.6 * (b - a).min(o.y.1 - o.y.0) as f64
            };
            neu.push(match offen.iter().position(passt) {
                Some(i) => {
                    let o = offen.swap_remove(i);
                    Lauf { x: (o.x.0, x + 1), y: (o.y.0.min(a), o.y.1.max(b)) }
                }
                None => Lauf { x: (x, x + 1), y: (a, b) },
            });
        }
        for o in offen.drain(..) {
            if o.x.1 - o.x.0 <= DICK {
                aus.push([(o.x.0 + o.x.1) as f64 / 2., o.y.0 as f64, o.y.1 as f64]);
            }
        }
        offen = neu;
    }
    aus.sort_by(|a, b| a[0].total_cmp(&b[0]));
    aus
}

/// Lauf aus gleich langen Linien in gleichem Abstand.
#[derive(Clone, Copy, Debug)]
struct Lauflinien {
    von: f64,
    bis: f64,
    lo: f64,
    hi: f64,
    zahl: usize,
}
fn treppen(l: &[[f64; 3]], s: f64) -> Vec<Lauflinien> {
    let gleich = |a: &[f64; 3], b: &[f64; 3]| (a[1] - b[1]).abs() * s <= 0.1 && (a[2] - b[2]).abs() * s <= 0.1;
    let mut benutzt = vec![false; l.len()];
    let mut aus = Vec::new();
    for i in 0..l.len() {
        if benutzt[i] {
            continue;
        }
        let mut beste: Vec<usize> = Vec::new();
        for j in i + 1..l.len() {
            let d = (l[j][0] - l[i][0]) * s;
            if d > 0.40 {
                break;
            }
            if d < 0.20 || !gleich(&l[i], &l[j]) {
                continue;
            }
            let mut kette = vec![i, j];
            loop {
                let (a, z) = (l[kette[0]][0], l[kette[kette.len() - 1]][0]);
                let soll = z + (z - a) / (kette.len() - 1) as f64;
                let naechste = (kette[kette.len() - 1] + 1..l.len())
                    .take_while(|k| (l[*k][0] - soll) * s <= 0.03)
                    .filter(|k| (l[*k][0] - soll).abs() * s <= 0.03 && gleich(&l[i], &l[*k]))
                    .min_by(|a, b| (l[*a][0] - soll).abs().total_cmp(&(l[*b][0] - soll).abs()));
                match naechste {
                    Some(k) => kette.push(k),
                    None => break,
                }
            }
            if kette.len() > beste.len() {
                beste = kette;
            }
        }
        // Lange parallele Linien sind keine Stufen.
        let laenge = (l[i][2] - l[i][1]) * s;
        if beste.len() >= 4 && (0.5..=3.5).contains(&laenge) {
            beste.iter().for_each(|k| benutzt[*k] = true);
            let mittel = |n: usize| beste.iter().map(|k| l[*k][n]).sum::<f64>() / beste.len() as f64;
            aus.push(Lauflinien {
                von: l[beste[0]][0],
                bis: l[beste[beste.len() - 1]][0],
                lo: mittel(1),
                hi: mittel(2),
                zahl: beste.len(),
            });
        }
    }
    aus
}

/// Waagrechte Maßkette: Lage und Orte der Maßstriche.
fn massketten(m: &Maske, s: f64, sperre: &[[f64; 4]]) -> Vec<(f64, Vec<f64>)> {
    let mut stuecke = striche(&m.gekippt(), 0.3 / s);
    stuecke.sort_by(|a, b| a[1].total_cmp(&b[1]));
    // Eine leicht schiefe Linie zerfällt in Stücke auf benachbarten Zeilen.
    let mut linien: Vec<Vec<[f64; 3]>> = Vec::new();
    for l in stuecke {
        let anschluss = linien.iter_mut().find(|z| {
            let e = z[z.len() - 1];
            (e[0] - l[0]).abs() <= 4. && l[1] - e[2] <= 4. && l[2] > e[2]
        });
        match anschluss {
            Some(z) => z.push(l),
            None => linien.push(vec![l]),
        }
    }
    let e = ((0.09 / s).round() as i64).clamp(4, 12);
    let mut aus = Vec::new();
    for z in linien {
        let (x0, x1) = (z[0][1], z[z.len() - 1][2]);
        let mitte_y = z.iter().map(|l| l[0]).sum::<f64>() / z.len() as f64;
        let gesperrt = |f: &[f64; 4]| mitte_y >= f[2] && mitte_y <= f[3] && x0 < f[1] && x1 > f[0];
        if (x1 - x0) * s < 0.9 || sperre.iter().any(gesperrt) {
            continue;
        }
        let hoehe = |x: f64| {
            let mitte = |l: &[f64; 3]| (l[1] + l[2]) / 2.;
            if x <= mitte(&z[0]) {
                return z[0][0];
            }
            for p in z.windows(2) {
                let (a, b) = (mitte(&p[0]), mitte(&p[1]));
                if x <= b && b > a {
                    return p[0][0] + (p[1][0] - p[0][0]) * (x - a) / (b - a);
                }
            }
            z[z.len() - 1][0]
        };
        let von = (x0 as usize).saturating_sub(3).max(1);
        let bis = (x1 as usize + 4).min(m.b.saturating_sub(1));
        if bis <= von {
            continue;
        }
        let strich = |i: usize| {
            let x = (von + i) as i64;
            let y = hoehe(x as f64).round() as i64;
            let dunkel = |x: i64, y: i64| {
                x >= 0 && y >= 0 && x < m.b as i64 && y < m.h as i64 && m.an(x as usize, y as usize)
            };
            // Senkrechter Strich oder Schrägstrich, auf beiden Seiten der Linie.
            [-1, 0, 1].iter().any(|n| {
                let (mut treffer, mut alle) = (0, 0);
                for d in (-e..-2).chain(3..=e) {
                    let u = x + n * d;
                    alle += 1;
                    treffer += i32::from((u - 1..=u + 1).any(|u| dunkel(u, y + d)));
                }
                treffer as f64 >= 0.8 * alle as f64
            })
        };
        let orte: Vec<f64> = laeufe(bis - von, strich, 2)
            .into_iter()
            .map(|(a, b)| (a + b) as f64 / 2. + von as f64)
            .collect();
        if orte.len() >= 2 && (orte[orte.len() - 1] - orte[0]) * s >= 0.5 {
            aus.push((mitte_y, orte));
        }
    }
    aus
}

/// Füllt Wände, die nur als Umriss oder schraffiert gezeichnet sind. Gefüllt
/// werden schmale, von Linien umschlossene Felder. Glasfelder und Stufen
/// liegen paarweise gleich nebeneinander und bleiben leer.
fn umrisse_fuellen(m: &Maske, s: f64) -> Maske {
    let weiss = Maske { b: m.b, h: m.h, v: m.v.iter().map(|v| !v).collect() };
    let weit = weiss.geoeffnet((0.65 / s).round() as usize);
    let felder: Vec<_> = flecken(&weiss)
        .into_iter()
        .filter(|f| f.flaeche as f64 * s * s >= 0.0015)
        .filter(|f| !f.zeilen.iter().any(|&(y, a, b)| (a..b).any(|x| weit.an(x, y))))
        .collect();
    let nah = 0.05 / s;
    let rechteck: Vec<usize> = (0..felder.len())
        .filter(|i| {
            let f = &felder[*i];
            f.flaeche as f64 >= 0.85 * ((f.x.1 - f.x.0) * (f.y.1 - f.y.0)) as f64
        })
        .take(4000)
        .collect();
    let gleich = |a: usize, b: usize| a.abs_diff(b) as f64 <= nah;
    let zwilling = |i: usize| {
        rechteck.contains(&i)
            && rechteck.iter().any(|j| {
                let (f, g) = (&felder[i], &felder[*j]);
                *j != i
                    && [(f.x, f.y, g.x, g.y), (f.y, f.x, g.y, g.x)].iter().any(|(l, q, m, r)| {
                        gleich(l.0, m.0)
                            && gleich(l.1, m.1)
                            && (l.1 - l.0) as f64 > 1.5 * (q.1 - q.0) as f64
                            && (gleich(q.0, r.1) || gleich(r.0, q.1))
                    })
            })
    };
    let mut voll = Maske::neu(m.b, m.h);
    for (i, f) in felder.iter().enumerate() {
        if !zwilling(i) {
            for &(y, a, b) in &f.zeilen {
                voll.v[y * m.b + a..y * m.b + b].iter_mut().for_each(|v| *v = true);
            }
        }
    }
    let nahe = voll.geweitet(3);
    let linien = m.und(&nahe, |a, b| a && b);
    linien.und(&voll, |a, b| a || b)
}

fn laenge(b: &[Band]) -> f64 {
    b.iter().map(|b| b.bis - b.von - b.luecken.iter().map(|l| (l.1 - l.0) as f64).sum::<f64>()).sum()
}

fn wandgrund(umriss: bool, frei: bool, kurz: bool) -> Option<String> {
    if umriss {
        Some("Aus Umrisslinien gelesen. Dicke prüfen.".into())
    } else if frei {
        Some("Schließt an keine andere Wand an.".into())
    } else if kurz {
        Some("Kurzes Stück. Wand, Stütze oder Zeichen prüfen.".into())
    } else {
        None
    }
}

/// Liest das gerade Blatt. `s` ist die Größe eines Bildpunkts in Metern.
pub(super) fn lesen(g: &Grau, s: f64, wandbild: Wandbild) -> R<Fund> {
    if !(0.002..=0.05).contains(&s) {
        return Err("Der Maßstab passt nicht zum Blatt. Kontrollmaß prüfen.".into());
    }
    let m = tinte(g, SCHWELLE);
    let k = ((FLAECHE / s).round() as usize).max(5);
    let suchen = |m: &Maske| {
        let t = m.geoeffnet(k);
        let q = t.gekippt();
        let (w, v) = (baender(&t, s), baender(&q, s));
        (t, q, w, v)
    };
    let mut umriss = wandbild == Wandbild::Umriss;
    let mut fund = suchen(&if umriss { umrisse_fuellen(&m, s) } else { m.clone() });
    if wandbild == Wandbild::Selbst && (laenge(&fund.2) + laenge(&fund.3)) * s < 6. {
        let anders = suchen(&umrisse_fuellen(&m, s));
        if laenge(&anders.2) + laenge(&anders.3) > laenge(&fund.2) + laenge(&fund.3) {
            (fund, umriss) = (anders, true);
        }
    }
    let (t, tq, waagrecht, senkrecht) = fund;
    let (mq, mut aus) = (m.gekippt(), Fund::default());

    // 1. Wände und ihre Öffnungen.
    let duenn = m.und(&t, |a, b| a && !b);
    let duennq = duenn.gekippt();
    let (weit, weitq) = (duenn.geweitet(2), duennq.geweitet(2));
    let mut oeffnungen: Vec<(Was, Option<String>)> = Vec::new();
    for (hor, eigene, quer) in [(true, &waagrecht, &senkrecht), (false, &senkrecht, &waagrecht)] {
        // Ein Wandende in einer Querwand endet auf deren Achse.
        let ende = |e: f64, w: &Band| {
            quer.iter()
                .filter(|q| {
                    (e - q.achse()).abs() <= q.dicke() / 2. + 0.05 / s
                        && w.achse() >= q.von - w.dicke()
                        && w.achse() <= q.bis + w.dicke()
                })
                .map(Band::achse)
                .min_by(|a, b| (a - e).abs().total_cmp(&(b - e).abs()))
        };
        let punkt = |laufend: f64, lage: f64| {
            if hor {
                Pt::new(laufend * s, lage * s)
            } else {
                Pt::new(lage * s, laufend * s)
            }
        };
        for w in eigene {
            let (d, dq) = if hor { (&duenn, &weit) } else { (&duennq, &weitq) };
            let funde: Vec<_> = w.luecken.iter().map(|l| (*l, symbol(d, dq, *l, w, hor))).collect();
            // Eine weite Lücke ohne Zeichen trennt zwei Wände.
            let trennt = |l: (usize, usize), z: &Symbol| {
                let breite = (l.1 - l.0) as f64 * s;
                breite > OEFFNUNG || breite > TRENNUNG && z.linien == 0 && z.bogen < BOGEN
            };
            let mut grenzen = vec![w.von];
            for (l, z) in &funde {
                if trennt(*l, z) {
                    grenzen.extend([l.0 as f64, l.1 as f64]);
                }
            }
            grenzen.push(w.bis);
            for teil in grenzen.chunks_exact(2) {
                let (von, bis) = (teil[0], teil[1]);
                if (bis - von) * s < 0.2 {
                    continue;
                }
                let (a, b) = (ende(von, w), ende(bis, w));
                let frei = a.is_none() && b.is_none();
                let (a, b) = (a.unwrap_or(von), b.unwrap_or(bis));
                if (b - a) * s < 0.1 {
                    continue;
                }
                let grund = wandgrund(umriss, frei, (bis - von) * s < 0.5);
                let nr = aus.teile.len() as u32 + 1;
                aus.teile.push((Was::Wand { a: punkt(a, w.achse()), b: punkt(b, w.achse()), dicke: w.dicke() * s }, grund));
                for (l, z) in funde.iter().filter(|(l, z)| l.0 as f64 >= von && l.1 as f64 <= bis && !trennt(*l, z)) {
                    let breite = (l.1 - l.0) as f64 * s;
                    let (typ, anschlag, grund) = deuten(z, breite);
                    let mitte = punkt((l.0 + l.1) as f64 / 2., w.achse());
                    oeffnungen.push((Was::Oeffnung { wand: nr, mitte, breite, typ, anschlag }, grund));
                }
            }
        }
    }
    if aus.teile.is_empty() {
        return Err("Es sind keine Wände zu erkennen. Maßstab, Blattecken und Darstellung der Wände prüfen.".into());
    }
    let waende = aus.teile.len();
    aus.teile.append(&mut oeffnungen);

    // 2. Treppen und Maßketten aus den dünnen Linien ohne die Wände.
    let ohne = m.und(&t.geweitet(2), |a, b| a && !b);
    let ohneq = mq.und(&tq.geweitet(2), |a, b| a && !b);
    let mut laufwege: Vec<(bool, Lauflinien)> = Vec::new();
    laufwege.extend(treppen(&striche(&ohne, 0.5 / s), s).into_iter().map(|l| (true, l)));
    laufwege.extend(treppen(&striche(&ohneq, 0.5 / s), s).into_iter().map(|l| (false, l)));
    for (hor, l) in &laufwege {
        let q = (l.lo + l.hi) / 2. * s;
        let p = |v: f64| if *hor { Pt::new(v * s, q) } else { Pt::new(q, v * s) };
        let was = Was::Treppe {
            start: p(l.von),
            ende: p(l.bis),
            breite: (l.hi - l.lo) * s,
            linien: l.zahl,
            aufwaerts: None,
        };
        aus.teile.push((was, Some("Die Laufrichtung ist nicht lesbar.".into())));
    }
    for (hor, maske, eigene) in [(true, &ohne, &waagrecht), (false, &ohneq, &senkrecht)] {
        // Glaslinien und Stufen sind keine Maßketten.
        let mut sperre: Vec<[f64; 4]> = eigene.iter().map(|w| [w.von, w.bis, w.lo - 2., w.hi + 2.]).collect();
        for (h, l) in &laufwege {
            let r = 0.1 / s;
            sperre.push(if *h == hor {
                [l.von - r, l.bis + r, l.lo - r, l.hi + r]
            } else {
                [l.lo - r, l.hi + r, l.von - r, l.bis + r]
            });
        }
        for (y, orte) in massketten(maske, s, &sperre) {
            for w in orte.windows(2).filter(|w| (w[1] - w[0]) * s >= 0.05) {
                let p = |v: f64| if hor { Pt::new(v * s, y * s) } else { Pt::new(y * s, v * s) };
                aus.teile.push((
                    Was::Mass { a: p(w[0]), b: p(w[1]), text: String::new() },
                    Some("Die Maßzahl ist noch nicht gelesen.".into()),
                ));
            }
        }
    }

    // 3. Räume aus den gelesenen Wänden.
    for p in super::raeume_aus(&aus.teile[..waende]) {
        aus.teile.push((Was::Raum { punkt: p, name: String::new() }, Some("Der Raumname ist noch nicht gelesen.".into())));
    }

    // 4. Dunkle Flächen, die zu keiner Wand gehören.
    let mut rest = t.clone();
    for (hor, w) in waagrecht.iter().map(|w| (true, w)).chain(senkrecht.iter().map(|w| (false, w))) {
        let grenze = |v: f64, max: usize| (v.max(0.) as usize).min(max);
        let (l, q) = if hor { (t.b, t.h) } else { (t.h, t.b) };
        for i in grenze(w.von - 3., l)..grenze(w.bis + 3., l) {
            for j in grenze(w.lo - 3., q)..grenze(w.hi + 3., q) {
                rest.v[if hor { j * t.b + i } else { i * t.b + j }] = false;
            }
        }
    }
    for f in flecken(&rest).into_iter().filter(|f| f.flaeche as f64 * s * s > 0.03) {
        let (b, h) = ((f.x.1 - f.x.0) as f64 * s, (f.y.1 - f.y.0) as f64 * s);
        let m = |v: f64| format!("{v:.2}").replace('.', ",");
        aus.stellen.push(Stelle {
            punkt: Pt::new((f.x.0 + f.x.1) as f64 / 2. * s, (f.y.0 + f.y.1) as f64 / 2. * s),
            text: format!("Dunkle Fläche {} × {} m. Stütze, Schacht oder Zeichen prüfen.", m(b), m(h)),
        });
    }
    aus.stellen.truncate(200);
    Ok(aus)
}

fn deuten(z: &Symbol, breite: f64) -> (Typ, Option<Anschlag>, Option<String>) {
    let (typ, anschlag, mut grund) = match (z.linien, z.bogen >= BOGEN) {
        (0, true) if z.zwei => {
            (Typ::Tuer, Some(z.anschlag), Some("Zweiflügelig gezeichnet. Das Modell führt eine Tür mit einem Flügel."))
        }
        (0, true) => (Typ::Tuer, Some(z.anschlag), None),
        (0, false) => (Typ::Offen, None, Some("Kein Tür- oder Fenstersymbol. Art festlegen.")),
        (1, false) => (Typ::Fenster, None, Some("Nur eine Glaslinie erkannt.")),
        (_, false) => (Typ::Fenster, None, None),
        (_, true) => (Typ::Offen, Some(z.anschlag), Some("Glaslinien und Türbogen zugleich. Art festlegen.")),
    };
    if grund.is_none() && !(0.45..=3.5).contains(&breite) {
        grund = Some("Ungewöhnliche Breite. Prüfen.");
    }
    (typ, anschlag, grund.map(Into::into))
}
