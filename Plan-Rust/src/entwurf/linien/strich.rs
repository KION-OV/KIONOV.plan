//! ENT-03 · Ein von Hand markierter Zug gibt nur den Suchbereich vor.
//! Auf jeder Seite wird die Ausrichtung einer durchgehenden Spur gesucht.
//! So bleiben schräge und einspringende Kanten auch bei schiefen Fotos möglich.
use super::{dist, GrayImage, P};
use crate::kern::Pt;
mod stift;

pub(in crate::entwurf) struct Vorschlag {
    pub ring: Vec<P>,
    pub versetzt: Vec<usize>,
    pub ohne_spur: Vec<usize>,
    pub aktiv: Vec<bool>,
}

impl Vorschlag {
    /// Eine ausgeschaltete Ecke bleibt genau an der ursprünglich gesetzten
    /// Bildposition. Bei der Übernahme erneut das gesamte Polygon prüfen.
    pub(in crate::entwurf) fn auswahl(&self, alt: &[P]) -> Vec<P> {
        alt.iter()
            .enumerate()
            .map(|(i, &a)| {
                if self.aktiv.get(i) == Some(&true) {
                    self.ring.get(i).copied().unwrap_or(a)
                } else {
                    a
                }
            })
            .collect()
    }
    pub(in crate::entwurf) fn kontur(&self, alt: &[P]) -> Result<Vec<P>, String> {
        if alt.len() != self.ring.len() || !self.versetzt.iter().any(|&i| self.aktiv[i]) {
            return Err(
                "Mindestens eine passende Ecke auswählen oder die eigenen Punkte behalten.".into(),
            );
        }
        let r = self.auswahl(alt);
        let p = |ring: &[P]| ring.iter().copied().map(punkt).collect::<Vec<_>>();
        let neu = p(&r);
        crate::platte::pruefe(&neu).map_err(|_| {
            "Die ausgewählten Ecken ergeben keinen geschlossenen, kreuzungsfreien Umriss."
        })?;
        let anteil = crate::platte::flaeche(&neu) / crate::platte::flaeche(&p(alt));
        if !(0.75..=1.33).contains(&anteil)
            || (0..r.len()).any(|i| dist(r[i], r[(i + 1) % r.len()]) < 6.)
        {
            return Err(
                "Die ausgewählten Ecken ändern den Umriss zu stark. Auswahl anpassen.".into(),
            );
        }
        Ok(r)
    }
}

fn punkt([x, y]: P) -> Pt {
    Pt::new(x, y)
}
fn kreuz(a: Pt, b: Pt) -> f64 {
    a.x * b.y - a.y * b.x
}
fn normalschnitt((a, b): (Pt, Pt), (c, d): (Pt, Pt)) -> Option<Pt> {
    let (u, v) = (b - a, d - c);
    let z = kreuz(u, v);
    if z.abs() < 0.20 * a.dist(b) * c.dist(d) {
        return None;
    }
    Some(a + u * (kreuz(c - a, v) / z))
}

fn helle(img: &GrayImage, p: Pt) -> f64 {
    let (x, y) = (p.x - 0.5, p.y - 0.5);
    if !(x >= 0. && y >= 0. && x < (img.width() - 1) as f64 && y < (img.height() - 1) as f64) {
        return 255.;
    }
    let (i, j) = (x as u32, y as u32);
    let (fx, fy) = (x - i as f64, y - j as f64);
    let v = |r| img.get_pixel(i, r)[0] as f64 * (1. - fx) + img.get_pixel(i + 1, r)[0] as f64 * fx;
    (1. - fy) * v(j) + fy * v(j + 1)
}

struct Profil {
    t: f64,
    tinte: Vec<f64>,
}

/// Pro Station auf dem Strich den lokalen Papierfarbton schätzen.
/// Flecken und Schrift in kurzen Abschnitten sollen die Richtung nicht bestimmen.
fn suchen(img: &GrayImage, a: Pt, b: Pt, radius: i32) -> Option<(Pt, Pt)> {
    let l = a.dist(b);
    if l < 28. {
        return None;
    }
    let r = radius.min((0.23 * l).floor() as i32);
    let n = Pt::new((b.y - a.y) / l, (a.x - b.x) / l);
    let anzahl = (l * 0.62).round().clamp(28., 144.) as usize;
    let mut profile = Vec::with_capacity(anzahl);
    for j in 0..anzahl {
        let t = 0.05 + 0.9 * (j as f64 + 0.5) / anzahl as f64;
        let ort = a + (b - a) * t;
        let reihe: Vec<_> = (-r - 3..=r + 3)
            .map(|d| helle(img, ort + n * d as f64))
            .collect();
        let mut sortiert = reihe.clone();
        sortiert.sort_by(f64::total_cmp);
        let hintergrund = sortiert[sortiert.len() / 2];
        let rauschen = (sortiert[sortiert.len() * 3 / 4] - hintergrund).max(0.);
        let dunkel =
            |v: f64| ((hintergrund - v - 3. - 1.8 * rauschen) / (24. + rauschen)).clamp(0., 1.);
        let tinte: Vec<_> = reihe
            .windows(3)
            .map(|p| dunkel(p[0]) * 0.2 + dunkel(p[1]) * 0.60 + dunkel(p[2]) * 0.2)
            .collect();
        profile.push(Profil { t, tinte });
    }

    let mut kandidaten = Vec::new();
    for x in -r..=r {
        for y in -r..=r {
            if (x - y).abs() as f64 > l * 0.24 {
                continue;
            }
            let mut je = [0usize; 3];
            let mut staerke = 0.;
            for (j, p) in profile.iter().enumerate() {
                let k = (x + r + 2) as f64 + (y - x) as f64 * p.t;
                let i = k.floor() as usize;
                let wert = p.tinte[i] + (p.tinte[i + 1] - p.tinte[i]) * (k - i as f64);
                staerke += wert;
                if wert > 0.10 {
                    je[j * 3 / anzahl] += 1;
                }
            }
            let deckung = je.iter().sum::<usize>() as f64 / anzahl as f64;
            if deckung < 0.51 || je.iter().any(|&v| v * 14 < anzahl) {
                continue;
            }
            let distanz = (x.abs() + y.abs()) as f64 / (2. * r as f64);
            let qualitaet = staerke / anzahl as f64 + 0.28 * deckung;
            kandidaten.push((qualitaet - 0.08 * distanz, qualitaet, x, y));
        }
    }
    let (_, staerke, u, v) = kandidaten
        .iter()
        .copied()
        .max_by(|a, b| a.0.total_cmp(&b.0))?;
    // Zwei ähnlich ausgeprägte, getrennte Striche ergeben keine eindeutige
    // Wandseite. Die Wahl der Wandachse bleibt bei der zeichnenden Person.
    if staerke < 0.31
        || kandidaten.iter().any(|&(_, q, x, y)| {
            q > 0.89 * staerke
                && (x - u) * (y - v) > 0
                && (x - u).abs().min((y - v).abs()) >= (r / 2).max(4)
        })
    {
        return None;
    }
    // An der Spur noch einmal beide Endpunkte gemeinsam anpassen.
    let mut x = u as f64;
    let mut y = v as f64;
    for _ in 0..3 {
        let (mut sw, mut st, mut stt, mut sh, mut sth) = (0., 0., 0., 0., 0.);
        for p in &profile {
            let d = x + (y - x) * p.t;
            let (mut w, mut summe) = (0., 0.);
            let mitte = d.round() as i32;
            for k in (mitte - 3).max(-r - 1)..=(mitte + 3).min(r + 1) {
                let z = p.tinte[(k + r + 2) as usize];
                let gewicht = z * z;
                w += gewicht;
                summe += gewicht * k as f64;
            }
            if w < 0.025 {
                continue;
            }
            let ort = summe / w;
            let gewicht = w.min(1.);
            sw += gewicht;
            st += gewicht * p.t;
            stt += gewicht * p.t * p.t;
            sh += gewicht * ort;
            sth += gewicht * ort * p.t;
        }
        let det = sw * stt - st * st;
        if det < 1e-6 {
            break;
        }
        x = ((sh * stt - sth * st) / det).clamp(-(r as f64), r as f64);
        y = (x + (sw * sth - st * sh) / det).clamp(-(r as f64), r as f64);
    }
    Some((a + n * x, b + n * y))
}

pub(in crate::entwurf) fn folgen(img: &GrayImage, ecken: &[P]) -> Result<Vorschlag, String> {
    pruefen(img, ecken, false)
}
pub(in crate::entwurf) fn blass(img: &GrayImage, ecken: &[P]) -> Result<Vorschlag, String> {
    pruefen(img, ecken, true)
}
fn pruefen(img: &GrayImage, ecken: &[P], bleistift: bool) -> Result<Vorschlag, String> {
    let z = ecken.len();
    let (w, h) = (img.width(), img.height());
    if w < 64
        || h < 64
        || !(3..=32).contains(&z)
        || ecken
            .iter()
            .any(|p| !(0.0..=w as f64).contains(&p[0]) || !(0.0..=h as f64).contains(&p[1]))
    {
        return Err("Drei bis 32 Ecken nahe an den Wänden setzen.".into());
    }
    // Die Vorschau und das gespeicherte Bild zeigen immer das Original.
    let negativ = super::dunkles_blatt(img).then(|| {
        let mut kopie = img.clone();
        image::imageops::invert(&mut kopie);
        kopie
    });
    let img = negativ.as_ref().unwrap_or(img);
    let polygon = |r: &[P]| r.iter().copied().map(punkt).collect::<Vec<_>>();
    let alt = polygon(ecken);
    crate::platte::pruefe(&alt)
        .map_err(|_| "Zuerst den groben Umriss ohne Kreuzungen zeichnen.")?;
    let r = if bleistift {
        (w.min(h) as f64 * 0.09).round().clamp(10., 56.) as i32
    } else {
        (w.min(h) as f64 * 0.021).round().clamp(6., 18.) as i32
    };
    let mut ring = ecken.to_vec();
    let mut versetzt = Vec::new();
    let mut ohne_spur = Vec::new();
    let linien: Vec<_> = (0..z)
        .map(|i| {
            if bleistift {
                stift::suchen(img, alt[i], alt[(i + 1) % z], r)
            } else {
                suchen(img, alt[i], alt[(i + 1) % z], r)
            }
        })
        .collect();
    for i in 0..z {
        if linien[i].is_none() {
            ohne_spur.push(i);
        }
        let j = (i + z - 1) % z;
        let Some(p) = linien[j]
            .zip(linien[i])
            .and_then(|(a, b)| normalschnitt(a, b))
        else {
            continue;
        };
        let grenze =
            (r as f64 * 1.7).min(0.25 * alt[j].dist(alt[i]).min(alt[i].dist(alt[(i + 1) % z])));
        if p.dist(alt[i]) > grenze
            || p.dist(alt[i]) < 0.25
            || !(0.0..=w as f64).contains(&p.x)
            || !(0.0..=h as f64).contains(&p.y)
        {
            continue;
        }
        ring[i] = [p.x, p.y];
        versetzt.push(i);
    }
    if versetzt.is_empty() && bleistift {
        return Err("Keine eindeutigen Wandachsen aus parallelen Strichen. Für eine einfache Linie die Suche an den eigenen Ecken verwenden.".into());
    }
    if versetzt.is_empty() {
        return Err("Keine eindeutigen Eckpunkte in der Nähe. Linie nachzeichnen oder die Eckpunkte beibehalten.".into());
    }
    let neu = polygon(&ring);
    crate::platte::pruefe(&neu)
        .map_err(|_| "Linien kreuzen sich. Die eigene Zeichnung bleibt erhalten.")?;
    let anteil = crate::platte::flaeche(&neu) / crate::platte::flaeche(&alt);
    if !(0.75..=1.33).contains(&anteil) || (0..z).any(|i| dist(ring[i], ring[(i + 1) % z]) < 6.) {
        return Err("Zu große Änderung am Umriss. Eckpunkte näher an die Linien setzen.".into());
    }
    let mut aktiv = vec![false; z];
    for &i in &versetzt {
        aktiv[i] = true;
    }
    Ok(Vorschlag {
        aktiv,
        ring,
        versetzt,
        ohne_spur,
    })
}
