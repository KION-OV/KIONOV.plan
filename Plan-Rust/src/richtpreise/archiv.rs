//! ZIP-Archiv mit genau einer XML-Datei, wie es das Land anbietet. Der Inhalt
//! wird beim Lesen entpackt und liegt nie als Ganzes im Speicher.
use super::{einlesen::MAX_XML, R};
use std::io::Read;

pub(super) struct Archiv<'a> {
    gepackt: &'a [u8],
    deflate: bool,
    crc: u32,
    /// Entpackte Größe in Bytes.
    pub laenge: u64,
}
fn zahl(d: &[u8], i: usize, n: usize) -> R<usize> {
    let b = d.get(i..i + n).ok_or("Das ZIP-Archiv ist unvollständig.")?;
    Ok(b.iter().rev().fold(0, |z, b| z << 8 | *b as usize))
}
impl<'a> Archiv<'a> {
    pub fn oeffnen(d: &'a [u8]) -> R<Self> {
        let ende = (d.len().saturating_sub(65_557)..=d.len().saturating_sub(22))
            .rev()
            .find(|i| d[*i..].starts_with(b"PK\x05\x06"))
            .ok_or("Das ZIP-Archiv ist unvollständig.")?;
        let mut stelle = zahl(d, ende + 16, 4)?;
        let mut treffer = None;
        for _ in 0..zahl(d, ende + 10, 2)? {
            if zahl(d, stelle, 4)? != 0x0201_4b50 {
                return Err("Das ZIP-Archiv ist beschädigt.".into());
            }
            let laengen = [28, 30, 32].map(|i| zahl(d, stelle + i, 2));
            let [name, extra, kommentar] = laengen;
            let (name, rest) = (name?, extra? + kommentar?);
            let text = d.get(stelle + 46..stelle + 46 + name).ok_or("Das ZIP-Archiv ist unvollständig.")?;
            if text.to_ascii_lowercase().ends_with(b".xml") && treffer.replace(stelle).is_some() {
                return Err("Das ZIP-Archiv enthält mehrere XML-Dateien.".into());
            }
            stelle += 46 + name + rest;
        }
        let e = treffer.ok_or("Das ZIP-Archiv enthält keine XML-Datei.")?;
        let art = zahl(d, e + 10, 2)?;
        if zahl(d, e + 8, 2)? & 1 != 0 || !matches!(art, 0 | 8) {
            return Err("Das ZIP-Archiv ist verschlüsselt oder ungewöhnlich gepackt.".into());
        }
        let laenge = zahl(d, e + 24, 4)? as u64;
        if laenge > MAX_XML {
            return Err("Die XML-Datei im Archiv ist zu groß.".into());
        }
        let lokal = zahl(d, e + 42, 4)?;
        if zahl(d, lokal, 4)? != 0x0403_4b50 {
            return Err("Das ZIP-Archiv ist beschädigt.".into());
        }
        let anfang = lokal + 30 + zahl(d, lokal + 26, 2)? + zahl(d, lokal + 28, 2)?;
        Ok(Self {
            gepackt: d
                .get(anfang..anfang + zahl(d, e + 20, 4)?)
                .ok_or("Das ZIP-Archiv ist unvollständig.")?,
            deflate: art == 8,
            crc: zahl(d, e + 16, 4)? as u32,
            laenge,
        })
    }
    /// Gibt den entpackten Inhalt an `f` und prüft danach Länge und Prüfsumme.
    pub fn lesen<T>(&self, f: impl FnOnce(&mut dyn Read) -> R<T>) -> R<T> {
        let roh: Box<dyn Read + '_> = if self.deflate {
            Box::new(flate2::read::DeflateDecoder::new(self.gepackt))
        } else {
            Box::new(self.gepackt)
        };
        let mut p = Pruefer {
            quelle: roh.take(self.laenge + 1),
            crc: crc32fast::Hasher::new(),
            laenge: 0,
        };
        let ergebnis = f(&mut p)?;
        std::io::copy(&mut p, &mut std::io::sink()).map_err(|_| "Das ZIP-Archiv ist beschädigt.")?;
        if p.laenge != self.laenge || p.crc.finalize() != self.crc {
            return Err("Das ZIP-Archiv ist beschädigt. Die Prüfsumme stimmt nicht.".into());
        }
        Ok(ergebnis)
    }
}
struct Pruefer<L> {
    quelle: L,
    crc: crc32fast::Hasher,
    laenge: u64,
}
impl<L: Read> Read for Pruefer<L> {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        let n = self.quelle.read(b)?;
        self.crc.update(&b[..n]);
        self.laenge += n as u64;
        Ok(n)
    }
}
