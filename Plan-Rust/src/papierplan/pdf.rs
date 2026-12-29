//! ENT-04 · Kleiner PDF-Leser für gescannte und gezeichnete Grundrisse. Er
//! rechnet eine Seite in ein Graustufenbild um: eingebettete Bilder, Linien und
//! Flächen. Schrift zeichnet er nicht und meldet das. Verschlüsselte Dateien
//! und Bilder mit Fax-, JBIG2- oder JPEG-2000-Kompression lehnt er ab.
use super::{bild::Grau, R};
use std::collections::BTreeMap;
use std::io::Read;

const DATEI: usize = 80 << 20;
const STROM: u64 = 400 << 20;
const TIEFE: usize = 40;
const BEFEHLE: usize = 4_000_000;

type Woerterbuch = BTreeMap<String, Ob>;
#[derive(Clone, Debug)]
enum Ob {
    Leer,
    Zahl(f64),
    Name(String),
    Text(Vec<u8>),
    Liste(Vec<Ob>),
    Buch(Woerterbuch),
    Verweis(u32),
    Strom(Woerterbuch, Vec<u8>),
    /// Befehl im Seiteninhalt.
    Wort(String),
}
impl Ob {
    fn zahl(&self) -> Option<f64> {
        match self {
            Self::Zahl(v) => Some(*v),
            _ => None,
        }
    }
    fn name(&self) -> Option<&str> {
        match self {
            Self::Name(v) => Some(v),
            _ => None,
        }
    }
}

struct Leser<'a> {
    d: &'a [u8],
    i: usize,
}
fn leer(b: u8) -> bool {
    matches!(b, 0 | 9 | 10 | 12 | 13 | 32)
}
fn trenner(b: u8) -> bool {
    matches!(b, b'(' | b')' | b'<' | b'>' | b'[' | b']' | b'{' | b'}' | b'/' | b'%')
}
impl<'a> Leser<'a> {
    fn neu(d: &'a [u8], i: usize) -> Self {
        Self { d, i }
    }
    fn an(&self, n: usize) -> u8 {
        self.d.get(self.i + n).copied().unwrap_or(0)
    }
    fn weiter(&mut self) {
        while self.i < self.d.len() {
            if self.d[self.i] == b'%' {
                while self.i < self.d.len() && !matches!(self.d[self.i], 10 | 13) {
                    self.i += 1;
                }
            } else if leer(self.d[self.i]) {
                self.i += 1;
            } else {
                break;
            }
        }
    }
    fn wort(&mut self) -> &'a [u8] {
        let von = self.i;
        while self.i < self.d.len() && !leer(self.d[self.i]) && !trenner(self.d[self.i]) {
            self.i += 1;
        }
        &self.d[von..self.i]
    }
    fn objekt(&mut self, tiefe: usize) -> Option<Ob> {
        self.weiter();
        if self.i >= self.d.len() || tiefe > TIEFE {
            return None;
        }
        match self.d[self.i] {
            b'/' => {
                self.i += 1;
                let w = self.wort();
                let mut n = Vec::with_capacity(w.len());
                let mut k = 0;
                while k < w.len() {
                    let hex = |b: u8| (b as char).to_digit(16);
                    match (w[k], w.get(k + 1).and_then(|b| hex(*b)), w.get(k + 2).and_then(|b| hex(*b))) {
                        (b'#', Some(a), Some(b)) => {
                            n.push((a * 16 + b) as u8);
                            k += 3;
                        }
                        (b, _, _) => {
                            n.push(b);
                            k += 1;
                        }
                    }
                }
                Some(Ob::Name(String::from_utf8_lossy(&n).into_owned()))
            }
            b'(' => Some(Ob::Text(self.klammertext())),
            b'<' if self.an(1) == b'<' => {
                self.i += 2;
                let mut m = Woerterbuch::new();
                loop {
                    self.weiter();
                    if self.an(0) == b'>' && self.an(1) == b'>' {
                        self.i += 2;
                        return Some(Ob::Buch(m));
                    }
                    let Some(Ob::Name(k)) = self.objekt(tiefe + 1) else { return None };
                    let v = self.objekt(tiefe + 1)?;
                    m.insert(k, v);
                }
            }
            b'<' => {
                self.i += 1;
                let (mut t, mut halb) = (Vec::new(), None);
                while self.i < self.d.len() && self.d[self.i] != b'>' {
                    if let Some(z) = (self.d[self.i] as char).to_digit(16) {
                        halb = match halb {
                            None => Some(z),
                            Some(a) => {
                                t.push((a * 16 + z) as u8);
                                None
                            }
                        };
                    }
                    self.i += 1;
                }
                t.extend(halb.map(|a| (a * 16) as u8));
                self.i += 1;
                Some(Ob::Text(t))
            }
            b'[' => {
                self.i += 1;
                let mut l = Vec::new();
                loop {
                    self.weiter();
                    if self.i >= self.d.len() {
                        return None;
                    }
                    if self.an(0) == b']' {
                        self.i += 1;
                        return Some(Ob::Liste(l));
                    }
                    l.push(self.objekt(tiefe + 1)?);
                }
            }
            b if trenner(b) => {
                self.i += 1;
                Some(Ob::Leer)
            }
            _ => {
                let w = std::str::from_utf8(self.wort()).unwrap_or("?");
                if let Some(v) = zahl(w) {
                    // „12 0 R“ ist ein Verweis.
                    if v >= 0. && v.fract() == 0. && w.bytes().all(|b| b.is_ascii_digit()) {
                        let merken = self.i;
                        self.weiter();
                        let g = self.wort();
                        if !g.is_empty() && g.iter().all(u8::is_ascii_digit) {
                            self.weiter();
                            if self.wort() == b"R" {
                                return Some(Ob::Verweis(v as u32));
                            }
                        }
                        self.i = merken;
                    }
                    return Some(Ob::Zahl(v));
                }
                Some(match w {
                    "null" | "true" | "false" => Ob::Leer,
                    _ => Ob::Wort(w.to_owned()),
                })
            }
        }
    }
    fn klammertext(&mut self) -> Vec<u8> {
        let (mut t, mut tief) = (Vec::new(), 0);
        while self.i < self.d.len() {
            let b = self.d[self.i];
            self.i += 1;
            match b {
                b'\\' => {
                    t.push(self.an(0));
                    self.i += 1;
                    continue;
                }
                b'(' => {
                    tief += 1;
                    if tief == 1 {
                        continue;
                    }
                }
                b')' => {
                    tief -= 1;
                    if tief == 0 {
                        break;
                    }
                }
                _ => {}
            }
            t.push(b);
        }
        t
    }
}
fn zahl(w: &str) -> Option<f64> {
    let gueltig = !w.is_empty() && w.bytes().all(|b| b.is_ascii_digit() || matches!(b, b'.' | b'-' | b'+'));
    gueltig.then(|| w.parse::<f64>().ok()).flatten().filter(|v| v.is_finite())
}
fn finden(d: &[u8], was: &[u8], ab: usize) -> Option<usize> {
    d.get(ab..)?.windows(was.len()).position(|w| w == was).map(|i| i + ab)
}

pub(super) struct Pdf {
    objekte: BTreeMap<u32, Ob>,
    seiten: Vec<Woerterbuch>,
}
impl Pdf {
    pub fn ist_pdf(d: &[u8]) -> bool {
        finden(&d[..d.len().min(1024)], b"%PDF-", 0).is_some()
    }
    pub fn lesen(d: &[u8]) -> R<Self> {
        if d.len() > DATEI {
            return Err("Das PDF ist größer als 80 MB. Bitte nur die Seite mit dem Grundriss speichern.".into());
        }
        let mut objekte = BTreeMap::new();
        let mut i = 0;
        while let Some(o) = finden(d, b"obj", i) {
            i = o + 3;
            let Some(nr) = nummer_davor(d, o) else { continue };
            let mut l = Leser::neu(d, i);
            let Some(ob) = l.objekt(0) else { continue };
            let ende = l.i;
            l.weiter();
            let ob = match ob {
                Ob::Buch(m) if d[l.i..].starts_with(b"stream") => {
                    let mut von = l.i + 6;
                    if d.get(von) == Some(&13) {
                        von += 1;
                    }
                    if d.get(von) == Some(&10) {
                        von += 1;
                    }
                    let genannt = m.get("Length").and_then(Ob::zahl).map(|n| von.saturating_add(n as usize)).filter(|e| {
                        let mut l = Leser::neu(d, *e);
                        l.weiter();
                        *e <= d.len() && d[l.i.min(d.len())..].starts_with(b"endstream")
                    });
                    let bis = genannt.or_else(|| finden(d, b"endstream", von)).unwrap_or(d.len());
                    i = bis;
                    Ob::Strom(m, d[von.min(bis)..bis].to_vec())
                }
                ob => {
                    i = ende.max(i);
                    ob
                }
            };
            objekte.insert(nr, ob);
        }
        // Der Schlüssel steht im Trailer oder im Verzeichnisstrom.
        let verschluesselt = objekte.values().any(|o| matches!(o, Ob::Strom(m, _) if m.contains_key("Encrypt")))
            || finden(d, b"/Encrypt", 0).is_some();
        if verschluesselt {
            return Err("Das PDF ist geschützt. Bitte ohne Kennwort speichern oder als Bild ausgeben.".into());
        }
        let mut pdf = Self { objekte, seiten: Vec::new() };
        pdf.buendel();
        let wurzel = pdf.objekte.values().find_map(|o| match o {
            Ob::Buch(m) if m.get("Type").and_then(Ob::name) == Some("Catalog") => m.get("Pages").cloned(),
            _ => None,
        });
        let mut seiten = Vec::new();
        if let Some(w) = wurzel {
            pdf.sammeln(&w, &Woerterbuch::new(), 0, &mut seiten);
        }
        if seiten.is_empty() {
            return Err("In diesem PDF ist keine Seite lesbar. Den Plan als PNG oder JPEG speichern.".into());
        }
        pdf.seiten = seiten;
        Ok(pdf)
    }
    /// Objekte aus komprimierten Bündeln.
    fn buendel(&mut self) {
        let mut neu = Vec::new();
        for o in self.objekte.values() {
            let Ob::Strom(m, _) = o else { continue };
            if m.get("Type").and_then(Ob::name) != Some("ObjStm") {
                continue;
            }
            let (Some(n), Some(erst)) = (self.zahl(m, "N"), self.zahl(m, "First")) else { continue };
            let Ok(Daten::Roh(d)) = self.auspacken(o) else { continue };
            let mut kopf = Leser::neu(&d, 0);
            for _ in 0..(n as usize).min(100_000) {
                let (Some(Ob::Zahl(nr)), Some(Ob::Zahl(ort))) = (kopf.objekt(0), kopf.objekt(0)) else { break };
                if let Some(ob) = Leser::neu(&d, (erst as usize).saturating_add(ort as usize)).objekt(0) {
                    neu.push((nr as u32, ob));
                }
            }
        }
        for (nr, ob) in neu {
            self.objekte.entry(nr).or_insert(ob);
        }
    }
    fn folgen<'a>(&'a self, o: &'a Ob) -> &'a Ob {
        let mut o = o;
        for _ in 0..8 {
            match o {
                Ob::Verweis(n) => o = self.objekte.get(n).unwrap_or(&Ob::Leer),
                _ => break,
            }
        }
        o
    }
    fn feld<'a>(&'a self, m: &'a Woerterbuch, k: &str) -> Option<&'a Ob> {
        m.get(k).map(|o| self.folgen(o))
    }
    fn zahl(&self, m: &Woerterbuch, k: &str) -> Option<f64> {
        self.feld(m, k)?.zahl()
    }
    fn buch<'a>(&'a self, m: &'a Woerterbuch, k: &str) -> Option<&'a Woerterbuch> {
        match self.feld(m, k)? {
            Ob::Buch(m) | Ob::Strom(m, _) => Some(m),
            _ => None,
        }
    }
    fn liste(&self, m: &Woerterbuch, k: &str) -> Option<Vec<f64>> {
        match self.feld(m, k)? {
            Ob::Liste(l) => l.iter().map(|o| self.folgen(o).zahl()).collect(),
            _ => None,
        }
    }
    fn sammeln(&self, o: &Ob, geerbt: &Woerterbuch, tiefe: usize, aus: &mut Vec<Woerterbuch>) {
        let Ob::Buch(m) = self.folgen(o) else { return };
        if tiefe > TIEFE || aus.len() >= 5000 {
            return;
        }
        let mut eigen = m.clone();
        for k in ["MediaBox", "CropBox", "Rotate", "Resources"] {
            if let (None, Some(v)) = (m.get(k), geerbt.get(k)) {
                eigen.insert(k.into(), v.clone());
            }
        }
        match self.feld(m, "Kids") {
            Some(Ob::Liste(l)) => l.iter().for_each(|k| self.sammeln(k, &eigen, tiefe + 1, aus)),
            _ => aus.push(eigen),
        }
    }
    pub fn anzahl(&self) -> usize {
        self.seiten.len()
    }

    /// Entpackt einen Strom. Fotodaten bleiben als JPEG stehen.
    fn auspacken(&self, o: &Ob) -> R<Daten> {
        let Ob::Strom(m, roh) = o else { return Err("Im PDF fehlen Daten.".into()) };
        let eins = |k: &str| -> Vec<Ob> {
            match self.feld(m, k) {
                Some(Ob::Liste(l)) => l.iter().map(|o| self.folgen(o).clone()).collect(),
                Some(o) => vec![o.clone()],
                None => Vec::new(),
            }
        };
        let (mut filter, mut angaben) = (eins("Filter"), eins("DecodeParms"));
        if filter.is_empty() {
            (filter, angaben) = (eins("F"), eins("DP"));
        }
        let mut d = roh.clone();
        for (i, f) in filter.iter().enumerate() {
            match f.name().unwrap_or_default() {
                "FlateDecode" | "Fl" => {
                    let mut aus = Vec::new();
                    let gelesen = flate2::read::ZlibDecoder::new(d.as_slice()).take(STROM).read_to_end(&mut aus);
                    if gelesen.is_err() && aus.is_empty() {
                        return Err("Ein Teil des PDFs ist beschädigt.".into());
                    }
                    d = match angaben.get(i) {
                        Some(Ob::Buch(p)) => self.vorhersage(aus, p),
                        _ => aus,
                    };
                }
                "DCTDecode" | "DCT" => return Ok(Daten::Jpeg(d)),
                "ASCIIHexDecode" | "AHx" => {
                    let mut t = vec![b'<'];
                    t.extend(d);
                    d = match Leser::neu(&t, 0).objekt(0) {
                        Some(Ob::Text(t)) => t,
                        _ => return Err("Ein Teil des PDFs ist beschädigt.".into()),
                    };
                }
                "ASCII85Decode" | "A85" => d = basis85(&d),
                "Crypt" => {}
                f => {
                    return Err(format!(
                        "Das PDF verwendet die Kompression {f}, die PLAN nicht liest. Den Plan als PNG oder JPEG speichern."
                    ))
                }
            }
        }
        Ok(Daten::Roh(d))
    }
    /// Kehrt die Zeilenvorhersage nach PNG um.
    fn vorhersage(&self, d: Vec<u8>, p: &Woerterbuch) -> Vec<u8> {
        if self.zahl(p, "Predictor").unwrap_or(1.) < 10. {
            return d;
        }
        let z = |k: &str, sonst: f64| self.zahl(p, k).unwrap_or(sonst).max(1.) as usize;
        let bits = z("Colors", 1.) * z("BitsPerComponent", 8.);
        let (bpp, zeile) = (bits.div_ceil(8), (bits * z("Columns", 1.)).div_ceil(8));
        let mut aus: Vec<u8> = Vec::with_capacity(d.len());
        let mut oben = vec![0u8; zeile];
        for z in d.chunks(zeile + 1) {
            let mut neu = z[1..].to_vec();
            neu.resize(zeile, 0);
            for i in 0..zeile {
                let a = if i >= bpp { neu[i - bpp] as i32 } else { 0 };
                let b = oben[i] as i32;
                let c = if i >= bpp { oben[i - bpp] as i32 } else { 0 };
                let v = match z[0] {
                    1 => a,
                    2 => b,
                    3 => (a + b) / 2,
                    4 => {
                        let p = a + b - c;
                        let (x, y, w) = ((p - a).abs(), (p - b).abs(), (p - c).abs());
                        if x <= y && x <= w {
                            a
                        } else if y <= w {
                            b
                        } else {
                            c
                        }
                    }
                    _ => 0,
                };
                neu[i] = neu[i].wrapping_add(v as u8);
            }
            aus.extend_from_slice(&neu);
            oben = neu;
        }
        aus
    }

    /// Rechnet eine Seite in Graustufen um. Der Text nennt, was fehlt.
    pub fn seite(&self, nr: usize) -> R<(Grau, Option<String>)> {
        let s = self.seiten.get(nr).ok_or("Diese Seite gibt es im PDF nicht.")?;
        let kasten = self
            .liste(s, "CropBox")
            .or_else(|| self.liste(s, "MediaBox"))
            .filter(|k| k.len() == 4 && (k[2] - k[0]).abs() > 1. && (k[3] - k[1]).abs() > 1.)
            .unwrap_or_else(|| vec![0., 0., 595., 842.]);
        let (x0, x1) = (kasten[0].min(kasten[2]), kasten[0].max(kasten[2]));
        let (y0, y1) = (kasten[1].min(kasten[3]), kasten[1].max(kasten[3]));
        let (b, h) = (x1 - x0, y1 - y0);
        // 300 Punkte je Zoll, bei großen Blättern weniger.
        let k = f64::min(300. / 72., 8000. / b.max(h)).min((36e6 / (b * h)).sqrt());
        let dreh = (self.zahl(s, "Rotate").unwrap_or(0.) / 90.).round().rem_euclid(4.) as u8;
        let ctm = match dreh {
            0 => [k, 0., 0., -k, -x0 * k, y1 * k],
            1 => [0., k, k, 0., -y0 * k, -x0 * k],
            2 => [-k, 0., 0., k, x1 * k, -y0 * k],
            _ => [0., -k, -k, 0., y1 * k, x1 * k],
        };
        let (b, h) = if dreh % 2 == 0 { (b, h) } else { (h, b) };
        let (pb, ph) = ((b * k).round() as usize, (h * k).round() as usize);
        if pb < 100 || ph < 100 {
            return Err("Die Seite ist zu klein für einen lesbaren Grundriss.".into());
        }
        let mut m = Maler { bild: Grau::neu(pb, ph, 255), schrift: false, gemalt: false, befehle: 0 };
        let mut inhalt = Vec::new();
        match self.feld(s, "Contents") {
            Some(Ob::Liste(l)) => {
                for o in l {
                    if let Daten::Roh(d) = self.auspacken(self.folgen(o))? {
                        inhalt.extend(d);
                        inhalt.push(b'\n');
                    }
                }
            }
            Some(o) => {
                if let Daten::Roh(d) = self.auspacken(o)? {
                    inhalt = d;
                }
            }
            None => {}
        }
        let leer = Woerterbuch::new();
        let mittel = self.buch(s, "Resources").unwrap_or(&leer);
        let rand = [0., 0., pb as f64, ph as f64];
        self.malen(&mut m, &inhalt, mittel, Zustand { ctm, flaeche: 0, linie: 0, breite: 1., rand }, 0)?;
        if !m.gemalt {
            return Err("Auf dieser Seite sind weder Linien noch Bilder lesbar.".into());
        }
        let text = m.schrift.then(|| {
            "Das PDF enthält Schrift, die hier nicht erscheint. Sollen Maßzahlen und Raumnamen gelesen werden, die Seite als PNG speichern.".to_owned()
        });
        Ok((m.bild, text))
    }

    fn malen(&self, m: &mut Maler, inhalt: &[u8], mittel: &Woerterbuch, start: Zustand, tiefe: usize) -> R<()> {
        let mut l = Leser::neu(inhalt, 0);
        let (mut z, mut stapel) = (start, Vec::<Zustand>::new());
        let mut werte: Vec<Ob> = Vec::new();
        let mut pfad: Vec<Vec<(f64, f64)>> = Vec::new();
        let (mut ort, mut anfang) = ((0., 0.), (0., 0.));
        let mut ausschnitt = false;
        while l.i < inhalt.len() {
            let Some(o) = l.objekt(0) else { break };
            let Ob::Wort(w) = o else {
                if werte.len() < 64 {
                    werte.push(o);
                }
                continue;
            };
            m.befehle += 1;
            if m.befehle > BEFEHLE {
                return Err("Die Seite enthält zu viele Einzelteile. Den Plan als PNG speichern.".into());
            }
            let v: Vec<f64> = werte.iter().filter_map(Ob::zahl).collect();
            let n = v.len();
            let mut fertig = false;
            match w.as_str() {
                "q" if stapel.len() < 256 => stapel.push(z),
                "Q" => z = stapel.pop().unwrap_or(z),
                "cm" if n == 6 => z.ctm = mal(&[v[0], v[1], v[2], v[3], v[4], v[5]], &z.ctm),
                "w" if n == 1 => z.breite = v[0],
                "g" | "G" | "rg" | "RG" | "k" | "K" | "sc" | "scn" | "SC" | "SCN" => {
                    let grau = match n {
                        1 => v[0],
                        3 => 0.299 * v[0] + 0.587 * v[1] + 0.114 * v[2],
                        4 => (1. - 0.299 * v[0] - 0.587 * v[1] - 0.114 * v[2]) * (1. - v[3]),
                        // Muster und Schraffuren als mittleres Grau.
                        _ => 0.6,
                    };
                    let grau = (grau.clamp(0., 1.) * 255.) as u8;
                    if w.starts_with(|c: char| c.is_uppercase()) {
                        z.linie = grau;
                    } else {
                        z.flaeche = grau;
                    }
                }
                "cs" => z.flaeche = 0,
                "CS" => z.linie = 0,
                "m" if n == 2 => {
                    (ort, anfang) = ((v[0], v[1]), (v[0], v[1]));
                    pfad.push(vec![z.punkt(ort)]);
                }
                "l" if n == 2 => {
                    ort = (v[0], v[1]);
                    if let Some(p) = pfad.last_mut() {
                        p.push(z.punkt(ort));
                    }
                }
                "c" | "v" | "y" if n == if w == "c" { 6 } else { 4 } => {
                    let (a, b, c) = match w.as_str() {
                        "c" => ((v[0], v[1]), (v[2], v[3]), (v[4], v[5])),
                        "v" => (ort, (v[0], v[1]), (v[2], v[3])),
                        _ => ((v[0], v[1]), (v[2], v[3]), (v[2], v[3])),
                    };
                    if let Some(p) = pfad.last_mut() {
                        for i in 1..=12 {
                            let t = i as f64 / 12.;
                            let u = 1. - t;
                            let g = [u * u * u, 3. * u * u * t, 3. * u * t * t, t * t * t];
                            let x = g[0] * ort.0 + g[1] * a.0 + g[2] * b.0 + g[3] * c.0;
                            let y = g[0] * ort.1 + g[1] * a.1 + g[2] * b.1 + g[3] * c.1;
                            p.push(z.punkt((x, y)));
                        }
                    }
                    ort = c;
                }
                "h" => {
                    ort = anfang;
                    schliessen(&mut pfad);
                }
                "re" if n == 4 => {
                    let (x, y, b, h) = (v[0], v[1], v[2], v[3]);
                    let ecken = [(x, y), (x + b, y), (x + b, y + h), (x, y + h), (x, y)];
                    pfad.push(ecken.iter().map(|p| z.punkt(*p)).collect());
                    (ort, anfang) = ((x, y), (x, y));
                }
                "W" | "W*" => ausschnitt = true,
                "S" | "s" | "f" | "F" | "f*" | "B" | "B*" | "b" | "b*" | "n" => {
                    if matches!(w.as_str(), "s" | "b" | "b*") {
                        schliessen(&mut pfad);
                    }
                    if matches!(w.as_str(), "f" | "F" | "f*" | "B" | "B*" | "b" | "b*") {
                        m.fuellen(&pfad, z.flaeche, w.ends_with('*'), &z.rand);
                    }
                    if matches!(w.as_str(), "S" | "s" | "B" | "B*" | "b" | "b*") {
                        let breite = z.breite.abs() * (z.ctm[0] * z.ctm[3] - z.ctm[1] * z.ctm[2]).abs().sqrt();
                        m.linien(&pfad, z.linie, breite, &z.rand);
                    }
                    fertig = true;
                }
                "BT" => {
                    // Schrift überspringen. Text in Klammern kann „ET“ enthalten.
                    while let Some(o) = l.objekt(0) {
                        match o {
                            Ob::Wort(w) if w == "ET" => break,
                            Ob::Text(t) if !t.is_empty() => m.schrift = true,
                            _ => {}
                        }
                    }
                }
                "BI" => {
                    let mut kopf = Woerterbuch::new();
                    while let Some(Ob::Name(k)) = l.objekt(0) {
                        let Some(v) = l.objekt(0) else { break };
                        let lang = match k.as_str() {
                            "W" => "Width",
                            "H" => "Height",
                            "BPC" => "BitsPerComponent",
                            "CS" => "ColorSpace",
                            "IM" => "ImageMask",
                            "D" => "Decode",
                            k => k,
                        };
                        kopf.insert(lang.into(), v);
                    }
                    // Die Schleife endet mit „ID“, danach folgt ein Trennzeichen.
                    let von = (l.i + 1).min(inhalt.len());
                    let mut bis = von;
                    while let Some(e) = finden(inhalt, b"EI", bis) {
                        bis = e + 2;
                        if e > von && leer(inhalt[e - 1]) && inhalt.get(e + 2).is_none_or(|b| leer(*b)) {
                            break;
                        }
                    }
                    l.i = bis.max(l.i + 1);
                    let ende = bis.saturating_sub(2).max(von);
                    self.einbetten(m, &Ob::Strom(kopf, inhalt[von..ende].to_vec()), &z)?;
                }
                "Do" => {
                    let name = werte.last().and_then(Ob::name).unwrap_or_default().to_owned();
                    let ob = self.buch(mittel, "XObject").and_then(|x| self.feld(x, &name));
                    if let Some(o @ Ob::Strom(kopf, _)) = ob {
                        match kopf.get("Subtype").and_then(Ob::name) {
                            Some("Image") => self.einbetten(m, o, &z)?,
                            Some("Form") if tiefe < 8 => {
                                if let Daten::Roh(d) = self.auspacken(o)? {
                                    let mut innen = z;
                                    if let Some(f) = self.liste(kopf, "Matrix").filter(|f| f.len() == 6) {
                                        innen.ctm = mal(&[f[0], f[1], f[2], f[3], f[4], f[5]], &z.ctm);
                                    }
                                    let eigene = self.buch(kopf, "Resources").unwrap_or(mittel);
                                    self.malen(m, &d, eigene, innen, tiefe + 1)?;
                                }
                            }
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
            if fertig {
                if ausschnitt {
                    z.beschneiden(&pfad);
                    ausschnitt = false;
                }
                pfad.clear();
            }
            werte.clear();
        }
        Ok(())
    }

    /// Setzt ein Bild in das Einheitsquadrat der aktuellen Lage.
    fn einbetten(&self, m: &mut Maler, o: &Ob, z: &Zustand) -> R<()> {
        let Ob::Strom(kopf, _) = o else { return Ok(()) };
        let maske = kopf.contains_key("ImageMask") && self.zahl(kopf, "BitsPerComponent").unwrap_or(1.) == 1. && !kopf.contains_key("ColorSpace");
        let bild = match self.auspacken(o)? {
            Daten::Jpeg(d) => {
                let mut leser = image::ImageReader::with_format(std::io::Cursor::new(d), image::ImageFormat::Jpeg);
                let mut grenzen = image::Limits::default();
                grenzen.max_alloc = Some(STROM);
                leser.limits(grenzen);
                let b = leser.decode().map_err(|_| "Das Bild im PDF ist nicht lesbar.")?.into_luma8();
                Grau::aus(b.width() as usize, b.height() as usize, b.into_raw())?
            }
            Daten::Roh(d) => self.punkte(kopf, &d, maske)?,
        };
        m.gemalt = true;
        let c = &z.ctm;
        let det = c[0] * c[3] - c[1] * c[2];
        if det.abs() < 1e-9 {
            return Ok(());
        }
        // Beim Verkleinern zuerst mitteln, sonst gehen dünne Linien verloren.
        let n = ((bild.b * bild.h) as f64 / det.abs()).sqrt().floor().clamp(1., 32.) as usize;
        let bild = bild.verkleinern(n);
        let ecken: Vec<(f64, f64)> = [(0., 0.), (1., 0.), (1., 1.), (0., 1.)].iter().map(|p| z.punkt(*p)).collect();
        let grenze = |f: fn(&(f64, f64)) -> f64| {
            let v: Vec<f64> = ecken.iter().map(f).collect();
            (v.iter().copied().fold(f64::INFINITY, f64::min), v.iter().copied().fold(f64::NEG_INFINITY, f64::max))
        };
        let ((x0, x1), (y0, y1)) = (grenze(|p| p.0), grenze(|p| p.1));
        for y in y0.max(z.rand[1]).floor() as usize..y1.min(z.rand[3]).ceil().max(0.) as usize {
            for x in x0.max(z.rand[0]).floor() as usize..x1.min(z.rand[2]).ceil().max(0.) as usize {
                let (dx, dy) = (x as f64 + 0.5 - c[4], y as f64 + 0.5 - c[5]);
                let u = (dx * c[3] - dy * c[2]) / det;
                let v = 1. - (dy * c[0] - dx * c[1]) / det;
                if !(0. ..1.).contains(&u) || !(0. ..1.).contains(&v) {
                    continue;
                }
                let g = bild.an((u * bild.b as f64) as usize, (v * bild.h as f64) as usize) as u16;
                let i = y * m.bild.b + x;
                if maske {
                    // Die Maske deckt mit der Flächenfarbe, 0 bedeutet Farbe.
                    let alt = m.bild.px[i] as u16;
                    m.bild.px[i] = ((alt * g + z.flaeche as u16 * (255 - g)) / 255) as u8;
                } else {
                    m.bild.px[i] = g as u8;
                }
            }
        }
        Ok(())
    }
    /// Bildpunkte mit 1 bis 8 Bit je Farbe als Graustufen.
    fn punkte(&self, kopf: &Woerterbuch, d: &[u8], maske: bool) -> R<Grau> {
        let z = |k: &str| self.zahl(kopf, k).unwrap_or(0.) as usize;
        let (b, h) = (z("Width"), z("Height"));
        let bits = if maske { 1 } else { z("BitsPerComponent").max(1) };
        if b == 0 || h == 0 || b.saturating_mul(h) > 400_000_000 || !matches!(bits, 1 | 2 | 4 | 8) {
            return Err("Das Bild im PDF hat eine Größe oder Farbtiefe, die PLAN nicht liest.".into());
        }
        let raum = self.feld(kopf, "ColorSpace");
        let mut tafel: Option<Vec<u8>> = None;
        let farben = match raum {
            None => 1,
            Some(Ob::Name(n)) => farbzahl(n)?,
            Some(Ob::Liste(l)) => match l.first().map(|o| self.folgen(o)).and_then(Ob::name) {
                Some("Indexed" | "I") => {
                    let grund = match l.get(1).map(|o| self.folgen(o)) {
                        Some(Ob::Name(n)) => farbzahl(n)?,
                        Some(Ob::Liste(g)) => self.profil(g)?,
                        _ => 3,
                    };
                    let roh = match l.get(3).map(|o| self.folgen(o)) {
                        Some(Ob::Text(t)) => t.clone(),
                        Some(o @ Ob::Strom(..)) => match self.auspacken(o)? {
                            Daten::Roh(d) => d,
                            Daten::Jpeg(_) => Vec::new(),
                        },
                        _ => Vec::new(),
                    };
                    tafel = Some(roh.chunks_exact(grund).map(helligkeit).collect());
                    1
                }
                _ => self.profil(l)?,
            },
            _ => 1,
        };
        let umgekehrt = self.liste(kopf, "Decode").is_some_and(|l| l.len() >= 2 && l[0] > l[1]);
        let zeile = (b * farben * bits).div_ceil(8);
        let hoch = ((1u32 << bits) - 1) as f64;
        let mut g = Grau::neu(b, h, 255);
        let mut punkt = vec![0u8; farben];
        for y in 0..h {
            let Some(r) = d.get(y * zeile..(y + 1) * zeile) else { break };
            for x in 0..b {
                for (f, p) in punkt.iter_mut().enumerate() {
                    let i = (x * farben + f) * bits;
                    let roh = (r[i / 8] >> (8 - bits - i % 8)) as u32 & ((1u32 << bits) - 1);
                    *p = match &tafel {
                        Some(t) => t.get(roh as usize).copied().unwrap_or(255),
                        None => (roh as f64 / hoch * 255.) as u8,
                    };
                }
                let w = helligkeit(&punkt);
                g.px[y * b + x] = if umgekehrt { 255 - w } else { w };
            }
        }
        Ok(g)
    }
    fn profil(&self, l: &[Ob]) -> R<usize> {
        match (l.first().map(|o| self.folgen(o)).and_then(Ob::name), l.get(1).map(|o| self.folgen(o))) {
            (Some("ICCBased"), Some(Ob::Strom(m, _))) => Ok((self.zahl(m, "N").unwrap_or(3.) as usize).clamp(1, 4)),
            (Some("CalGray"), _) => Ok(1),
            (Some("CalRGB" | "Lab"), _) => Ok(3),
            _ => Err("Das Bild im PDF verwendet einen Farbraum, den PLAN nicht liest. Den Plan als PNG speichern.".into()),
        }
    }
}
fn farbzahl(n: &str) -> R<usize> {
    match n {
        "DeviceGray" | "G" | "CalGray" => Ok(1),
        "DeviceRGB" | "RGB" | "CalRGB" => Ok(3),
        "DeviceCMYK" | "CMYK" => Ok(4),
        _ => Err("Das Bild im PDF verwendet einen Farbraum, den PLAN nicht liest. Den Plan als PNG speichern.".into()),
    }
}
fn helligkeit(p: &[u8]) -> u8 {
    let v = |i: usize| p.get(i).copied().unwrap_or(0) as f64;
    let w = match p.len() {
        3 => 0.299 * v(0) + 0.587 * v(1) + 0.114 * v(2),
        4 => (255. - 0.299 * v(0) - 0.587 * v(1) - 0.114 * v(2)) * (1. - v(3) / 255.),
        _ => v(0),
    };
    w.round().clamp(0., 255.) as u8
}
/// Objektnummer vor „obj“, wenn dort „12 0 obj“ steht.
fn nummer_davor(d: &[u8], obj: usize) -> Option<u32> {
    let zurueck = |mut e: usize| {
        while e > 0 && leer(d[e - 1]) {
            e -= 1;
        }
        let bis = e;
        while e > 0 && d[e - 1].is_ascii_digit() {
            e -= 1;
        }
        (e < bis).then_some((e, bis))
    };
    let (g, _) = zurueck(obj)?;
    let (von, bis) = zurueck(g)?;
    (bis < g).then(|| std::str::from_utf8(&d[von..bis]).ok()?.parse().ok()).flatten()
}
fn basis85(d: &[u8]) -> Vec<u8> {
    let mut aus = Vec::new();
    let mut gruppe: Vec<u32> = Vec::new();
    let mut ausgeben = |g: &mut Vec<u32>| {
        let n = g.len();
        if n > 1 {
            g.resize(5, 84);
            let v = g.iter().fold(0u32, |v, z| v.wrapping_mul(85).wrapping_add(*z));
            aus.extend_from_slice(&v.to_be_bytes()[..n - 1]);
        }
        g.clear();
    };
    for &b in d {
        match b {
            b'~' => break,
            b'z' if gruppe.is_empty() => {
                gruppe.resize(5, 0);
                ausgeben(&mut gruppe);
            }
            b'!'..=b'u' => {
                gruppe.push((b - b'!') as u32);
                if gruppe.len() == 5 {
                    ausgeben(&mut gruppe);
                }
            }
            _ => {}
        }
    }
    ausgeben(&mut gruppe);
    aus
}

enum Daten {
    Roh(Vec<u8>),
    Jpeg(Vec<u8>),
}

type M = [f64; 6];
/// Erst `a`, dann `b`.
fn mal(a: &M, b: &M) -> M {
    [
        a[0] * b[0] + a[1] * b[2],
        a[0] * b[1] + a[1] * b[3],
        a[2] * b[0] + a[3] * b[2],
        a[2] * b[1] + a[3] * b[3],
        a[4] * b[0] + a[5] * b[2] + b[4],
        a[4] * b[1] + a[5] * b[3] + b[5],
    ]
}
#[derive(Clone, Copy)]
struct Zustand {
    ctm: M,
    flaeche: u8,
    linie: u8,
    breite: f64,
    /// Rechteckiger Ausschnitt in Bildpunkten: links, oben, rechts, unten.
    rand: [f64; 4],
}
impl Zustand {
    fn punkt(&self, (x, y): (f64, f64)) -> (f64, f64) {
        let c = &self.ctm;
        (c[0] * x + c[2] * y + c[4], c[1] * x + c[3] * y + c[5])
    }
    /// Der Ausschnitt gilt als umschließendes Rechteck seines Pfads.
    fn beschneiden(&mut self, pfad: &[Vec<(f64, f64)>]) {
        let mut k = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
        for p in pfad.iter().flatten() {
            k = [k[0].min(p.0), k[1].min(p.1), k[2].max(p.0), k[3].max(p.1)];
        }
        if k[0] <= k[2] {
            let r = self.rand;
            self.rand = [r[0].max(k[0]), r[1].max(k[1]), r[2].min(k[2]), r[3].min(k[3])];
        }
    }
}
fn schliessen(pfad: &mut [Vec<(f64, f64)>]) {
    if let Some(p) = pfad.last_mut() {
        if let Some(a) = p.first().copied() {
            p.push(a);
        }
    }
}

struct Maler {
    bild: Grau,
    schrift: bool,
    gemalt: bool,
    befehle: usize,
}
impl Maler {
    fn fuellen(&mut self, pfad: &[Vec<(f64, f64)>], grau: u8, gerade: bool, rand: &[f64; 4]) {
        let (oben, unten) = (rand[1].max(0.) as usize, (rand[3].max(0.).ceil() as usize).min(self.bild.h));
        let (links, rechts) = (rand[0].max(0.), rand[2].min(self.bild.b as f64));
        if oben >= unten || links >= rechts {
            return;
        }
        let hoehen = pfad.iter().flatten().map(|p| p.1);
        let (y0, y1) = hoehen.fold((f64::INFINITY, f64::NEG_INFINITY), |v, y| (v.0.min(y), v.1.max(y)));
        if !(y0.is_finite() && y1.is_finite()) {
            return;
        }
        self.gemalt = true;
        // Flächen unter einem Bildpunkt Höhe blieben sonst zwischen den Zeilen liegen.
        let (ab, bis) = if y1 - y0 < 1. {
            let y = ((y0 + y1) / 2.).floor();
            (y, y + 1.)
        } else {
            ((y0 - 0.5).ceil(), (y1 - 0.5).ceil())
        };
        let (ab, bis) = (ab.max(oben as f64) as usize, bis.clamp(0., unten as f64) as usize);
        if ab >= bis {
            return;
        }
        let flach = y1 - y0 < 1.;
        let mut zeilen: Vec<Vec<(f64, i32)>> = vec![Vec::new(); bis - ab];
        for p in pfad {
            for i in 0..p.len() {
                let (a, b) = (p[i], p[(i + 1) % p.len()]);
                if flach {
                    zeilen[0].extend([(a.0, 1), (b.0, -1)]);
                    continue;
                }
                if a.1 == b.1 {
                    continue;
                }
                let (u, o, r) = if a.1 < b.1 { (a, b, 1) } else { (b, a, -1) };
                let von = (u.1 - 0.5).ceil().max(ab as f64) as usize;
                let nach = (o.1 - 0.5).ceil().clamp(0., bis as f64) as usize;
                for y in von..nach {
                    let t = (y as f64 + 0.5 - u.1) / (o.1 - u.1);
                    zeilen[y - ab].push((u.0 + (o.0 - u.0) * t, r));
                }
            }
        }
        for (n, mut s) in zeilen.into_iter().enumerate() {
            s.sort_by(|a, b| a.0.total_cmp(&b.0));
            if flach {
                if let (Some(a), Some(b)) = (s.first(), s.last()) {
                    self.strecke(ab + n, a.0.max(links), b.0.min(rechts), grau);
                }
                continue;
            }
            let mut w = 0;
            for p in s.windows(2) {
                w += if gerade { 1 } else { p[0].1 };
                if if gerade { w % 2 != 0 } else { w != 0 } {
                    self.strecke(ab + n, p[0].0.max(links), p[1].0.min(rechts), grau);
                }
            }
        }
    }
    fn strecke(&mut self, y: usize, a: f64, b: f64, grau: u8) {
        if b < a {
            return;
        }
        let von = a.round().max(0.) as usize;
        let bis = (b.round() as usize).max(von + 1).min(self.bild.b);
        if von < bis {
            let z = y * self.bild.b;
            self.bild.px[z + von..z + bis].fill(grau);
        }
    }
    fn linien(&mut self, pfad: &[Vec<(f64, f64)>], grau: u8, breite: f64, rand: &[f64; 4]) {
        let r = breite.max(1.6) / 2.;
        for s in pfad.iter().flat_map(|p| p.windows(2)) {
            let (a, b) = (s[0], s[1]);
            let l = (b.0 - a.0).hypot(b.1 - a.1);
            if l < 1e-9 || !l.is_finite() {
                continue;
            }
            let (ux, uy) = ((b.0 - a.0) / l * r, (b.1 - a.1) / l * r);
            let e = vec![
                (a.0 - ux + uy, a.1 - uy - ux),
                (b.0 + ux + uy, b.1 + uy - ux),
                (b.0 + ux - uy, b.1 + uy + ux),
                (a.0 - ux - uy, a.1 - uy + ux),
            ];
            self.fuellen(&[e], grau, false, rand);
        }
    }
}
