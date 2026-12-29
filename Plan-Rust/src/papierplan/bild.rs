//! ENT-04 · Graustufenbild und Schwarzweißmaske mit den wenigen Rechenschritten,
//! die Entzerrung und Erkennung brauchen. Alles läuft auf dem eigenen Gerät.
use super::R;
use std::io::Cursor;

/// Graustufen, 0 ist schwarz. Zeilenweise abgelegt.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Grau {
    pub b: usize,
    pub h: usize,
    pub px: Vec<u8>,
}

/// Längste zulässige Seite eines gewählten Bildes.
const KANTE: u32 = 12_000;
/// Kleinste sinnvolle Seite.
const KLEINST: usize = 200;

impl Grau {
    pub fn neu(b: usize, h: usize, wert: u8) -> Self {
        Self { b, h, px: vec![wert; b * h] }
    }
    pub fn aus(b: usize, h: usize, px: Vec<u8>) -> R<Self> {
        if b == 0 || h == 0 || px.len() != b * h {
            return Err("Bildgröße und Bilddaten passen nicht zusammen.".into());
        }
        Ok(Self { b, h, px })
    }
    pub fn an(&self, x: usize, y: usize) -> u8 {
        self.px[y * self.b + x]
    }
    /// Liest JPEG oder PNG. Durchsichtige Stellen gelten als weißes Papier.
    pub fn laden(daten: &[u8]) -> R<Self> {
        let mut leser = image::ImageReader::new(Cursor::new(daten))
            .with_guessed_format()
            .map_err(|_| "Das Bildformat ist nicht lesbar.")?;
        let mut grenzen = image::Limits::default();
        grenzen.max_image_width = Some(KANTE);
        grenzen.max_image_height = Some(KANTE);
        grenzen.max_alloc = Some(768 << 20);
        leser.limits(grenzen);
        let bild = leser
            .decode()
            .map_err(|_| format!("Lesbares JPEG oder PNG bis {KANTE} Bildpunkte je Seite wählen."))?;
        let bild = bild.to_luma_alpha8();
        let (b, h) = (bild.width() as usize, bild.height() as usize);
        if b.min(h) < KLEINST {
            return Err("Das Bild ist zu klein für einen lesbaren Grundriss.".into());
        }
        let px = bild
            .pixels()
            .map(|p| 255 - (((255 - p.0[0] as u16) * p.0[1] as u16) / 255) as u8)
            .collect();
        Ok(Self { b, h, px })
    }
    pub fn png(&self) -> R<Vec<u8>> {
        let bild = image::GrayImage::from_raw(self.b as u32, self.h as u32, self.px.clone())
            .ok_or("Die Vorschau lässt sich nicht erzeugen.")?;
        let mut aus = Cursor::new(Vec::new());
        image::DynamicImage::ImageLuma8(bild)
            .write_to(&mut aus, image::ImageFormat::Png)
            .map_err(|_| "Die Vorschau lässt sich nicht erzeugen.")?;
        Ok(aus.into_inner())
    }
    /// Mittelt `n × n` Bildpunkte zu einem. Der Rest am Rand entfällt.
    pub fn verkleinern(&self, n: usize) -> Self {
        if n <= 1 || self.b < n || self.h < n {
            return self.clone();
        }
        let (b, h) = (self.b / n, self.h / n);
        let mut px = Vec::with_capacity(b * h);
        for y in 0..h {
            for x in 0..b {
                let summe: u32 = (0..n)
                    .map(|j| {
                        let z = (y * n + j) * self.b + x * n;
                        self.px[z..z + n].iter().map(|v| *v as u32).sum::<u32>()
                    })
                    .sum();
                px.push((summe / (n * n) as u32) as u8);
            }
        }
        Self { b, h, px }
    }
}

/// Ja/Nein je Bildpunkt.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Maske {
    pub b: usize,
    pub h: usize,
    pub v: Vec<bool>,
}
impl Maske {
    pub fn neu(b: usize, h: usize) -> Self {
        Self { b, h, v: vec![false; b * h] }
    }
    pub fn an(&self, x: usize, y: usize) -> bool {
        self.v[y * self.b + x]
    }
    /// Punkt mit beliebigen Koordinaten. Außerhalb ist nichts.
    pub fn frei(&self, x: f64, y: f64) -> bool {
        x >= 0. && y >= 0. && (x as usize) < self.b && (y as usize) < self.h && self.an(x as usize, y as usize)
    }
    /// Zeilen und Spalten vertauscht. Senkrechte Bauteile laufen so durch
    /// dieselben Rechenschritte wie waagrechte.
    pub fn gekippt(&self) -> Self {
        let mut m = Self::neu(self.h, self.b);
        for y in 0..self.h {
            for x in 0..self.b {
                m.v[x * self.h + y] = self.v[y * self.b + x];
            }
        }
        m
    }
    pub fn und(&self, o: &Self, f: impl Fn(bool, bool) -> bool) -> Self {
        Self { b: self.b, h: self.h, v: self.v.iter().zip(&o.v).map(|(a, b)| f(*a, *b)).collect() }
    }
    /// Wahr, wo im Quadrat mit Radius `r` mindestens ein Punkt gesetzt ist.
    pub fn geweitet(&self, r: usize) -> Self {
        let t = Summen::neu(self.b, self.h, |i| u32::from(self.v[i]));
        let mut m = Self::neu(self.b, self.h);
        for y in 0..self.h {
            for x in 0..self.b {
                m.v[y * self.b + x] = t.feld(x.saturating_sub(r), y.saturating_sub(r), x + r + 1, y + r + 1).0 > 0;
            }
        }
        m
    }
    /// Morphologische Öffnung mit einem Quadrat der Kante `k`. Übrig bleibt,
    /// was überall mindestens so dick ist.
    pub fn geoeffnet(&self, k: usize) -> Self {
        let mut aus = Self::neu(self.b, self.h);
        if k == 0 || self.b < k || self.h < k {
            return aus;
        }
        let t = Summen::neu(self.b, self.h, |i| u32::from(self.v[i]));
        let mut voll = Self::neu(self.b, self.h);
        for y in 0..=self.h - k {
            for x in 0..=self.b - k {
                voll.v[y * self.b + x] = t.feld(x, y, x + k, y + k).0 == (k * k) as u32;
            }
        }
        let t = Summen::neu(self.b, self.h, |i| u32::from(voll.v[i]));
        for y in 0..self.h {
            for x in 0..self.b {
                aus.v[y * self.b + x] = t.feld((x + 1).saturating_sub(k), (y + 1).saturating_sub(k), x + 1, y + 1).0 > 0;
            }
        }
        aus
    }
}

/// Summentafel. Die Summe eines Rechtecks braucht vier Zugriffe. Gerechnet wird
/// mit Überlauf, richtig bleibt das Ergebnis bis zu einer Teilsumme von 2³².
pub(super) struct Summen {
    b: usize,
    h: usize,
    s: Vec<u32>,
}
impl Summen {
    pub fn neu(b: usize, h: usize, f: impl Fn(usize) -> u32) -> Self {
        let w = b + 1;
        let mut s = vec![0u32; w * (h + 1)];
        for y in 0..h {
            let mut zeile = 0u32;
            for x in 0..b {
                zeile = zeile.wrapping_add(f(y * b + x));
                s[(y + 1) * w + x + 1] = s[y * w + x + 1].wrapping_add(zeile);
            }
        }
        Self { b, h, s }
    }
    /// Summe und Anzahl der Punkte in [x0, x1) × [y0, y1), am Rand gekürzt.
    pub fn feld(&self, x0: usize, y0: usize, x1: usize, y1: usize) -> (u32, usize) {
        let (x1, y1) = (x1.min(self.b), y1.min(self.h));
        if x0 >= x1 || y0 >= y1 {
            return (0, 0);
        }
        let w = self.b + 1;
        let s = self.s[y1 * w + x1]
            .wrapping_sub(self.s[y0 * w + x1])
            .wrapping_sub(self.s[y1 * w + x0])
            .wrapping_add(self.s[y0 * w + x0]);
        (s, (x1 - x0) * (y1 - y0))
    }
}

/// Zusammenhängende Läufe [von, bis). Lücken bis `luecke` werden überbrückt.
pub(super) fn laeufe(n: usize, f: impl Fn(usize) -> bool, luecke: usize) -> Vec<(usize, usize)> {
    let mut aus: Vec<(usize, usize)> = Vec::new();
    let mut i = 0;
    while i < n {
        if !f(i) {
            i += 1;
            continue;
        }
        let von = i;
        while i < n && f(i) {
            i += 1;
        }
        match aus.last_mut() {
            Some(l) if von - l.1 <= luecke => l.1 = i,
            _ => aus.push((von, i)),
        }
    }
    aus
}

/// Zusammenhängende Fläche mit ihren Zeilenläufen (Zeile, von, bis).
#[derive(Clone, Debug)]
pub(super) struct Fleck {
    pub flaeche: usize,
    pub x: (usize, usize),
    pub y: (usize, usize),
    pub zeilen: Vec<(usize, usize, usize)>,
}
pub(super) fn flecken(m: &Maske) -> Vec<Fleck> {
    fn wurzel(v: &mut [usize], mut i: usize) -> usize {
        while v[i] != i {
            v[i] = v[v[i]];
            i = v[i];
        }
        i
    }
    let (mut eltern, mut alle) = (Vec::<usize>::new(), Vec::<(usize, usize, usize)>::new());
    let mut vorige: Vec<(usize, usize, usize)> = Vec::new();
    for y in 0..m.h {
        let mut diese = Vec::new();
        let mut ab = 0;
        for (a, b) in laeufe(m.b, |x| m.an(x, y), 0) {
            let i = alle.len();
            eltern.push(i);
            alle.push((y, a, b));
            while ab < vorige.len() && vorige[ab].2 <= a {
                ab += 1;
            }
            for &(k, _, _) in vorige[ab..].iter().take_while(|v| v.1 < b) {
                let (p, q) = (wurzel(&mut eltern, k), wurzel(&mut eltern, i));
                if p != q {
                    eltern[q] = p;
                }
            }
            diese.push((i, a, b));
        }
        vorige = diese;
    }
    let mut aus: Vec<Fleck> = Vec::new();
    let mut platz = std::collections::HashMap::new();
    for (i, &(y, a, b)) in alle.iter().enumerate() {
        let w = wurzel(&mut eltern, i);
        let n = *platz.entry(w).or_insert_with(|| {
            aus.push(Fleck { flaeche: 0, x: (usize::MAX, 0), y: (usize::MAX, 0), zeilen: Vec::new() });
            aus.len() - 1
        });
        let f = &mut aus[n];
        f.flaeche += b - a;
        f.x = (f.x.0.min(a), f.x.1.max(b));
        f.y = (f.y.0.min(y), f.y.1.max(y + 1));
        f.zeilen.push((y, a, b));
    }
    aus
}
