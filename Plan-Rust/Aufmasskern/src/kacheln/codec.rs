use super::*;
use flate2::{bufread::ZlibDecoder, write::ZlibEncoder, Compression};
const STRIDE: usize = 38;

/// Byteweise Spalten für die Bits der drei Koordinaten, die Quellnummer,
/// Station und optionale Farbe. Differenzen in den Bitmustern erfolgen
/// modulo 2^64. Dadurch bleiben auch negative Zahlen und große Ostwerte
/// nach dem Entpacken bitgenau erhalten.
pub(super) fn pack(data: &[Point]) -> Result<Vec<u8>> {
    let n = data.len();
    let mut raw = vec![0u8; n * STRIDE];
    let mut last = [0u64; 4];
    for (i, p) in data.iter().enumerate() {
        let bits = [
            p.xyz[0].to_bits(),
            p.xyz[1].to_bits(),
            p.xyz[2].to_bits(),
            p.row,
        ];
        for j in 0..4 {
            let delta = bits[j].wrapping_sub(last[j]);
            for k in 0..8 {
                raw[(j * 8 + k) * n + i] = (delta >> (k * 8)) as u8
            }
        }
        last = bits;
        raw[32 * n + i] = p.scan as u8;
        raw[33 * n + i] = (p.scan >> 8) as u8;
        if let Some([r, g, b]) = p.rgb {
            raw[34 * n + i] = 1;
            raw[35 * n + i] = r;
            raw[36 * n + i] = g;
            raw[37 * n + i] = b;
        }
    }
    let mut enc = ZlibEncoder::new(Vec::new(), Compression::fast());
    enc.write_all(&raw).map_err(io)?;
    enc.finish().map_err(io)
}

pub(super) fn read(file: &mut (impl Read + Seek), page: &Page, records: u64) -> Result<Vec<Point>> {
    let mut data = vec![0; page.bytes as usize];
    file.seek(SeekFrom::Start(page.start))
        .and_then(|_| file.read_exact(&mut data))
        .map_err(io)?;
    if format!("{:x}", Sha256::digest(&data)) != page.sha {
        return Err(BAD.into());
    }
    let mut decoder = ZlibDecoder::new(&data[..]);
    let n = page.count as usize;
    let mut raw = vec![0u8; n * STRIDE];
    decoder.read_exact(&mut raw).map_err(io)?;
    if decoder.read(&mut [0u8]).map_err(io)? != 0 || decoder.total_in() != u64::from(page.bytes) {
        return Err(BAD.into());
    }
    let mut out = Vec::with_capacity(n);
    let mut bits = [0u64; 4];
    for i in 0..n {
        let last = bits[3];
        for j in 0..4 {
            let delta = u64::from_le_bytes(std::array::from_fn(|k| raw[(j * 8 + k) * n + i]));
            bits[j] = bits[j].wrapping_add(delta);
        }
        let xyz = std::array::from_fn(|k| f64::from_bits(bits[k]));
        let row = bits[3];
        let scan = u16::from_le_bytes([raw[32 * n + i], raw[33 * n + i]]);
        let rgb = match raw[34 * n + i] {
            0 => None,
            1 => Some([raw[35 * n + i], raw[36 * n + i], raw[37 * n + i]]),
            _ => return Err(BAD.into()),
        };
        if !page.bounds.contains(xyz) || row <= last || row > records || scan > 4096 {
            return Err(BAD.into());
        }
        out.push(Point {
            xyz,
            scan,
            rgb,
            row,
        });
    }
    Ok(out)
}
