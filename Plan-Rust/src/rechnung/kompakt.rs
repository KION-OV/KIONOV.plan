//! Ein Block enthält bis zu 256 MiB Rohdaten. KPLAN-Z1 bindet Länge,
//! unveränderte Bytes und genau einen zlib-Datenstrom an SHA-256.
//! Die Prüfsumme dient der Fehlererkennung, sie ist keine Signatur.
use base64::{engine::general_purpose::STANDARD, Engine};
use flate2::{write::ZlibEncoder, Compression, Decompress, FlushDecompress, Status};
use sha2::{Digest, Sha256};
use std::io::Write;

const KENNUNG: &str = "KPLAN-Z1:";
pub(super) const MAX: usize = 256 * 1024 * 1024;
const FEHLER: &str = "Unbekannter, zu großer oder beschädigter Rechenblock.";

fn pruefwert(roh: &[u8], z: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(KENNUNG.as_bytes());
    h.update((roh.len() as u64).to_le_bytes());
    h.update(roh);
    h.update(z);
    format!("{:x}", h.finalize())
}

/// Deterministische zlib-Kompression ohne Datum oder Dateinamen.
pub(crate) fn packen(rohdaten: &[u8]) -> Result<String, String> {
    if rohdaten.len() > MAX {
        return Err("Ein Rechenblock darf höchstens 256 MiB Rohdaten enthalten.".into());
    }
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::fast());
    encoder.write_all(rohdaten).map_err(|e| e.to_string())?;
    let z = encoder.finish().map_err(|e| e.to_string())?;
    let mut block = format!("{KENNUNG}{}:{}:", rohdaten.len(), pruefwert(rohdaten, &z));
    STANDARD.encode_string(z, &mut block);
    Ok(block)
}

fn kopf(block: &str) -> Result<(usize, &str, &str), String> {
    let (zahl, rest) = block
        .strip_prefix(KENNUNG)
        .and_then(|s| s.split_once(':'))
        .ok_or(FEHLER)?;
    let (hash, text) = rest.split_once(':').ok_or(FEHLER)?;
    let n = zahl.parse::<usize>().map_err(|_| FEHLER)?;
    // Auch vor der Base64-Dekodierung begrenzen. Reserve für den
    // zlib-Rahmen und nicht komprimierbare Blöcke.
    if n > MAX
        || zahl != n.to_string()
        || hash.len() != 64
        || text.len() > (n + n / 16 + 1024).div_ceil(3) * 4
    {
        return Err(FEHLER.into());
    }
    Ok((n, hash, text))
}

/// Vorprüfung des Gesamtbudgets, ersetzt die Prüfung beim Entpacken nicht.
pub(super) fn rohgroesse(block: &str) -> Result<usize, String> {
    Ok(kopf(block)?.0)
}

pub(crate) fn entpacken(gesichert: &str) -> Result<Vec<u8>, String> {
    let (n, hash, text) = kopf(gesichert)?;
    let z = STANDARD.decode(text).map_err(|_| FEHLER)?;
    let mut decoder = Decompress::new(true);
    let mut roh = Vec::new();
    let mut puffer = [0; 32 * 1024];
    loop {
        let start = decoder.total_in() as usize;
        let platz = puffer.len().min(n - roh.len() + 1);
        let status = decoder
            .decompress(&z[start..], &mut puffer[..platz], FlushDecompress::None)
            .map_err(|_| FEHLER)?;
        let ende = decoder.total_in() as usize;
        let anzahl = decoder.total_out() as usize - roh.len();
        if anzahl > n - roh.len() || (start == ende && anzahl == 0 && status != Status::StreamEnd) {
            return Err(FEHLER.into());
        }
        roh.extend_from_slice(&puffer[..anzahl]);
        if status == Status::StreamEnd {
            if ende != z.len() || roh.len() != n || pruefwert(&roh, &z) != hash {
                return Err(FEHLER.into());
            }
            return Ok(roh);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn genau_ein_vollstaendiger_block() {
        for roh in [vec![], vec![3; 32768], vec![17; 90000]] {
            let block = packen(&roh).unwrap();
            assert_eq!(block, packen(&roh).unwrap());
            assert_eq!(entpacken(&block).unwrap(), roh);
            let (_, _, text) = kopf(&block).unwrap();
            let z = STANDARD.decode(text).unwrap();
            // Auch mit neu berechnetem Prüfwert müssen die Stromgrenzen gelten.
            for falsch in [
                z[..z.len() - 1].to_vec(),
                [&z[..], &z[..]].concat(),
                vec![1, 2, 3],
            ] {
                let b = format!(
                    "{KENNUNG}{}:{}:{}",
                    roh.len(),
                    pruefwert(&roh, &falsch),
                    STANDARD.encode(falsch)
                );
                assert!(entpacken(&b).is_err());
            }
            let n = roh.len();
            assert!(entpacken(&format!("{KENNUNG}{n}:{}:{text}", "0".repeat(64))).is_err());
            if n > 0 {
                assert!(entpacken(&format!("{KENNUNG}0:{}:{text}", pruefwert(&roh, &z))).is_err());
            }
            assert!(entpacken(&block.replace(KENNUNG, "KPLAN-Z2:")).is_err());
            assert!(entpacken(&format!("{block}!")).is_err());
            assert!(entpacken(&format!("{KENNUNG}{}:{}:{text}", MAX + 1, "a".repeat(64))).is_err());
        }
    }
}
