//! ENT-04 · Prüfvorlagen aus dem erfundenen Referenzwohnhaus. Der Grundriss
//! wird als Bild ausgegeben, daraus entstehen ein Scan und ein schräges Foto.
//! Die Sollwerte stehen in `Test/ENT-04/Handrechnung.md`.
use super::{
    bild::Grau,
    entzerren::{abtasten, homographie},
    Lesart, Teil, Was, R,
};
use crate::{
    kern::{Doc, Kind, Pt},
    referenzgebaeude, referenzwohnhaus,
};

const B: usize = 1782;
const H: usize = 1260;
/// Bildpunkt des Modellnullpunkts.
const NULL: Pt = Pt { x: 400., y: 250. };
/// Bildpunkte je Meter.
const MASS: f64 = 100.;
/// Blattecken im Foto von 2400 × 1800 Bildpunkten.
pub(crate) const ECKEN: [Pt; 4] =
    [Pt { x: 260., y: 210. }, Pt { x: 2170., y: 120. }, Pt { x: 2290., y: 1640. }, Pt { x: 140., y: 1530. }];
const FOTO: (usize, usize) = (2400, 1800);

/// Absichtliche Eingriffe am Blatt. Öffnungen nach ihrer Mitte im Modell.
#[derive(Clone, Debug, Default)]
pub(crate) struct Eingriffe {
    /// Nur die Lücke in der Wand, ohne Tür- oder Fensterzeichen.
    pub ohne_symbol: Vec<Pt>,
    /// Die Öffnung ist zugezeichnet.
    pub zugezeichnet: Vec<Pt>,
    /// Weiß überdecktes Rechteck.
    pub verdeckt: Option<(Pt, Pt)>,
    /// Richtige Maßkette statt des Lesefehlers 3,67.
    pub fehlerfrei: bool,
}

/// Erdgeschoss des Referenzwohnhauses mit Wänden und Öffnungen.
pub(crate) fn erdgeschoss() -> R<Doc> {
    let mut p = referenzgebaeude::leer("Prüfvorlage");
    referenzgebaeude::ausfuehren(&mut p, &referenzwohnhaus::NEUBAU[..2])?;
    Ok(p.doc.clone())
}

/// Punkt des Modells auf dem Blatt in Metern.
pub(crate) fn auf_blatt(p: Pt) -> Pt {
    p + NULL * (1. / MASS)
}

struct Zeichner(Grau);
impl Zeichner {
    fn punkt(p: Pt) -> Pt {
        NULL + p * MASS
    }
    fn feld(&mut self, a: Pt, b: Pt, wert: u8) {
        let n = |v: f64, max: usize| (v.round().max(0.) as usize).min(max);
        let (x0, x1) = (n(a.x.min(b.x), B), n(a.x.max(b.x), B));
        for y in n(a.y.min(b.y), H)..n(a.y.max(b.y), H) {
            self.0.px[y * B + x0..y * B + x1].fill(wert);
        }
    }
    /// Linie mit zwei Bildpunkten Breite, Punkte im Modell.
    fn linie(&mut self, a: Pt, b: Pt) {
        let (a, b) = (Self::punkt(a), Self::punkt(b));
        let n = ((b.x - a.x).abs().max((b.y - a.y).abs()) * 2.) as usize + 1;
        for i in 0..=n {
            let p = a + (b - a) * (i as f64 / n as f64);
            self.feld(p - Pt::new(1., 1.), p + Pt::new(1., 1.), 0);
        }
    }
    /// Ziffern als Raster von 5 × 7 Feldern zu je zwei Bildpunkten.
    fn text(&mut self, text: &str, ort: Pt, stehend: bool) {
        for (i, z) in text.chars().enumerate() {
            for (j, _) in ziffer(z).bytes().enumerate().filter(|(_, b)| *b == b'1') {
                let (u, v) = (((i * 6 + j % 5) * 2) as f64, ((j / 5) * 2) as f64);
                let p = ort + if stehend { Pt::new(v, -u) } else { Pt::new(u, v) };
                self.feld(p, p + Pt::new(2., 2.), 0);
            }
        }
    }
    fn kette(&mut self, stellen: &[f64], lage: f64, quer: bool, texte: &[&str]) {
        let p = |v: f64, d: f64| if quer { Pt::new(lage + d, v) } else { Pt::new(v, lage + d) };
        let (Some(von), Some(bis)) = (stellen.first(), stellen.last()) else { return };
        self.linie(p(von - 0.15, 0.), p(bis + 0.15, 0.));
        for v in stellen {
            self.linie(p(*v, -0.2), p(*v, 0.3));
            let c = p(*v, 0.);
            self.linie(c + Pt::new(-0.08, 0.08), c + Pt::new(0.08, -0.08));
        }
        for (w, t) in stellen.windows(2).zip(texte) {
            let halb = t.chars().count() as f64 * 6.;
            let m = Self::punkt(p((w[0] + w[1]) / 2., 0.));
            let ort = if quer { Pt::new(m.x - 26., m.y + halb) } else { Pt::new(m.x - halb, m.y - 26.) };
            self.text(t, Pt::new(ort.x.round(), ort.y.round()), quer);
        }
    }
}
fn ziffer(z: char) -> &'static str {
    match z {
        '0' => "01110100011001110101110011000101110",
        '1' => "00100011000010000100001000010001110",
        '2' => "01110100010000100010001000100011111",
        '3' => "11111000100010000010000011000101110",
        '4' => "00010001100101010010111110001000010",
        '5' => "11111100001111000001000011000101110",
        '6' => "00110010001000011110100011000101110",
        '7' => "11111000010001000100010000100001000",
        '8' => "01110100011000101110100011000101110",
        '9' => "01110100011000101111000010001001100",
        ',' => "00000000000000000000001100010001000",
        _ => "",
    }
}

/// Direkte Ausgabe, schwarz auf weiß.
pub(crate) fn sauber(doc: &Doc, e: &Eingriffe) -> Grau {
    let mut z = Zeichner(Grau::neu(B, H, 255));
    for w in doc.items.iter().filter(|i| i.kind == Kind::Wall) {
        let halb = w.thick / 2.;
        let u = (w.b - w.a) * (1. / w.a.dist(w.b));
        let n = Pt::new(-u.y, u.x) * halb;
        // Außenwände schließen die Hausecken.
        let u = u * if w.thick > 0.3 { halb } else { 0. };
        z.feld(Zeichner::punkt(w.a - u - n), Zeichner::punkt(w.b + u + n), 0);
    }
    for o in doc.items.iter().filter(|i| i.kind.is_opening()) {
        let mitte = (o.a + o.b) * 0.5;
        let nah = |l: &[Pt]| l.iter().any(|p| p.dist(mitte) < 0.05);
        if nah(&e.zugezeichnet) {
            continue;
        }
        let dicke = doc.items.iter().find(|w| w.id == o.host).map_or(o.thick, |w| w.thick);
        let breite = o.a.dist(o.b);
        let u = (o.b - o.a) * (1. / breite);
        let n = Pt::new(-u.y, u.x);
        z.feld(Zeichner::punkt(o.a - n * (dicke / 2.)), Zeichner::punkt(o.b + n * (dicke / 2.)), 255);
        if nah(&e.ohne_symbol) {
            continue;
        }
        if o.kind == Kind::Door && breite < 2. {
            let blatt = o.leaf();
            z.linie(o.a, blatt);
            let v = (blatt - o.a) * (1. / breite);
            let bogen = |k: usize| {
                let (s, c) = (k as f64 / 40. * std::f64::consts::FRAC_PI_2).sin_cos();
                o.a + u * (breite * c) + v * (breite * s)
            };
            for k in 0..40 {
                z.linie(bogen(k), bogen(k + 1));
            }
        } else {
            for d in [-dicke / 2. + 0.01, 0., dicke / 2. - 0.01] {
                z.linie(o.a + n * d, o.b + n * d);
            }
        }
    }
    // Treppe mit 17 Linien, ohne Pfeil.
    for i in 0..17 {
        let x = 3.5 + 0.27 * i as f64;
        z.linie(Pt::new(x, 3.7), Pt::new(x, 4.7));
    }
    for y in [3.7, 4.2, 4.7] {
        z.linie(Pt::new(3.5, y), Pt::new(7.82, y));
    }
    let k2 = ["36", "5,76", "12", if e.fehlerfrei { "3,76" } else { "3,67" }, "36"];
    z.kette(&[-0.18, 10.18], -1.9, false, &["10,36"]);
    z.kette(&[-0.18, 0.18, 5.94, 6.06, 9.82, 10.18], -1.2, false, &k2);
    let k3 = ["36", "3,20", "24", "2,22", "12", "2,86", "36"];
    z.kette(&[-0.18, 0.18, 3.38, 3.62, 5.84, 5.96, 8.82, 9.18], -1.2, true, &k3);
    if let Some((a, b)) = e.verdeckt {
        z.feld(Zeichner::punkt(a), Zeichner::punkt(b), 255);
    }
    z.0
}

/// Beschriftung zu den Maßstrecken der Vorlage, gefunden über ihre Lage. Oben
/// steht der absichtliche Lesefehler 3,67.
pub(crate) fn beschriftung(teile: &[Teil]) -> Vec<Lesart> {
    let ketten: [(f64, bool, &[f64], &[&str]); 3] = [
        (-1.9, false, &[-0.18, 10.18], &["10,36"]),
        (-1.2, false, &[-0.18, 0.18, 5.94, 6.06, 9.82, 10.18], &["36", "5,76", "12", "3,67", "36"]),
        (
            -1.2,
            true,
            &[-0.18, 0.18, 3.38, 3.62, 5.84, 5.96, 8.82, 9.18],
            &["36", "3,20", "24", "2,22", "12", "2,86", "36"],
        ),
    ];
    let mut aus = Vec::new();
    for (lage, quer, stellen, texte) in ketten {
        for (w, text) in stellen.windows(2).zip(texte) {
            let m = (w[0] + w[1]) / 2.;
            let mitte = auf_blatt(if quer { Pt::new(lage, m) } else { Pt::new(m, lage) });
            let passt = |t: &&Teil| match &t.was {
                Was::Mass { a, b, .. } => {
                    ((*a + *b) * 0.5).dist(mitte) < 0.06 && (a.dist(*b) - (w[1] - w[0])).abs() < 0.06
                }
                _ => false,
            };
            if let Some(t) = teile.iter().find(passt) {
                aus.push(Lesart { teil: t.nr, text: (*text).into() });
            }
        }
    }
    aus
}

/// Wiederholbare Zufallszahlen von 0 bis 1.
struct Zufall(u64);
impl Zufall {
    fn wert(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
    fn um(&mut self, r: f64) -> f64 {
        (self.wert() * 2. - 1.) * r
    }
}

/// Um 1,2 Grad gedreht, weich, verrauscht, fleckig und nach rechts dunkler.
pub(crate) fn scan(g: &Grau) -> Grau {
    let (s, c) = 1.2f64.to_radians().sin_cos();
    let (x, y) = (g.b as f64 / 2., g.h as f64 / 2.);
    let m = [c, s, x - c * x - s * y, -s, c, y + s * x - c * y, 0., 0., 1.];
    let gedreht = abtasten(g, &m, g.b, g.h);
    let mut z = Zufall(0x5eed_0004);
    let mut aus = gedreht.clone();
    for y in 0..g.h {
        for x in 0..g.b {
            let mut summe = 0.;
            for (i, j) in (0..9).map(|k| (k % 3, k / 3)) {
                let (u, v) = ((x + i).saturating_sub(1).min(g.b - 1), (y + j).saturating_sub(1).min(g.h - 1));
                summe += gedreht.an(u, v) as f64;
            }
            let hell = 40. + summe / 9. * 215. / 255. - 50. * x as f64 / g.b as f64 + z.um(18.);
            let korn = z.wert();
            let wert = if korn < 0.004 {
                60.
            } else if korn > 0.996 {
                250.
            } else {
                hell
            };
            aus.px[y * g.b + x] = wert.clamp(0., 255.) as u8;
        }
    }
    for _ in 0..60 {
        let (x, y) = ((z.wert() * (g.b - 3) as f64) as usize, (z.wert() * (g.h - 3) as f64) as usize);
        for j in y..y + 3 {
            aus.px[j * g.b + x..j * g.b + x + 3].fill(70);
        }
    }
    aus
}

/// Schräges Foto auf dunklem Tisch mit Lichtabfall.
pub(crate) fn foto(g: &Grau) -> R<Grau> {
    let (b, h) = (g.b as f64, g.h as f64);
    let blatt = [Pt::new(0., 0.), Pt::new(b, 0.), Pt::new(b, h), Pt::new(0., h)];
    let m = homographie(&ECKEN, &blatt)?;
    let mut aus = abtasten(g, &m, FOTO.0, FOTO.1);
    let mut z = Zufall(0x5eed_0009);
    for y in 0..FOTO.1 {
        for x in 0..FOTO.0 {
            let (u, v) = (x as f64 + 0.5, y as f64 + 0.5);
            let d = m[6] * u + m[7] * v + m[8];
            let (p, q) = ((m[0] * u + m[1] * v + m[2]) / d, (m[3] * u + m[4] * v + m[5]) / d);
            let licht = 1. - 0.35 * (x as f64 / FOTO.0 as f64 * 0.6 + y as f64 / FOTO.1 as f64 * 0.4);
            let i = y * FOTO.0 + x;
            let innen = (0. ..b).contains(&p) && (0. ..h).contains(&q);
            let wert = if innen { (35. + aus.px[i] as f64 * 205. / 255.) * licht } else { 70. };
            aus.px[i] = (wert + z.um(6.)).clamp(0., 255.) as u8;
        }
    }
    Ok(aus)
}

/// Eine PDF-Seite mit dem Bild als Flate-Strom, 10 Punkte Rand ringsum.
#[cfg(test)]
pub(crate) fn pdf(g: &Grau) -> Vec<u8> {
    use std::io::Write;
    let mut packer = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
    // Schreiben in den Arbeitsspeicher schlägt nicht fehl.
    let _ = packer.write_all(&g.px);
    let bild = packer.finish().unwrap_or_default();
    let (b, h) = (g.b as f64 * 0.24, g.h as f64 * 0.24);
    let inhalt = format!("q {b:.3} 0 0 {h:.3} 10 10 cm /Plan Do Q");
    let mut d = b"%PDF-1.4\n".to_vec();
    let mut objekt = |nr: u32, kopf: String, strom: Option<&[u8]>| {
        d.extend(format!("{nr} 0 obj\n{kopf}\n").bytes());
        if let Some(s) = strom {
            d.extend(b"stream\n");
            d.extend(s);
            d.extend(b"\nendstream\n");
        }
        d.extend(b"endobj\n");
    };
    objekt(1, "<< /Type /Catalog /Pages 2 0 R >>".into(), None);
    objekt(2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(), None);
    let seite = format!(
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {:.3} {:.3}] /Contents 4 0 R /Resources << /XObject << /Plan 5 0 R >> >> >>",
        b + 20.,
        h + 20.
    );
    objekt(3, seite, None);
    objekt(4, format!("<< /Length {} >>", inhalt.len()), Some(inhalt.as_bytes()));
    let kopf = format!(
        "<< /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /FlateDecode /Length {} >>",
        g.b,
        g.h,
        bild.len()
    );
    objekt(5, kopf, Some(&bild));
    d.extend(b"trailer << /Root 1 0 R /Size 6 >>\n%%EOF\n");
    d
}
