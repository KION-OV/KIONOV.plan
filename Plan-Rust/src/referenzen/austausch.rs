//! Begrenzter ZIP- und XML-Leser ausschließlich im Speicher. Kein Entpacken
//! über Dateinamen aus dem Archiv und keine Auflösung externer Verweise.
use std::{collections::BTreeMap, io::Read};
#[derive(Default)]
pub(super) struct Node {
    pub name: String,
    pub attrs: BTreeMap<String, String>,
    pub value: String,
    pub children: Vec<Node>,
}
impl Node {
    pub fn first(&self, name: &str) -> Option<&Self> {
        self.children.iter().find(|c| c.name == name)
    }
    pub fn required(&self, name: &str) -> Result<&Self, String> {
        self.first(name)
            .ok_or_else(|| format!("XML-Element {name} fehlt."))
    }
    pub fn field(&self, name: &str) -> String {
        self.first(name)
            .map_or_else(String::new, |v| v.value.trim().into())
    }
    pub fn attr(&self, name: &str) -> String {
        self.attrs.get(name).cloned().unwrap_or_default()
    }
}
pub(super) fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}
pub(super) fn parse(bytes: &[u8]) -> Result<Node, String> {
    use xml::reader::{ParserConfig2, XmlEvent::*};
    if bytes.len() > 2 * 1024 * 1024 {
        return Err("XML-Datei größer als 2 MiB.".into());
    }
    let raw = std::str::from_utf8(bytes).map_err(|_| "UTF-8-XML erforderlich.")?;
    if raw.contains("<!DOCTYPE") || raw.contains("<!ENTITY") || raw.contains('\0') {
        return Err("XML-Deklarationen für externe Inhalte nicht unterstützt.".into());
    }
    let mut config = ParserConfig2::new();
    config.max_name_length = 512;
    config.max_attributes = 80;
    config.max_attribute_length = 8192;
    config.max_data_length = 128 * 1024;
    config.max_entity_expansion_depth = 1;
    let mut stack = vec![Node::default()];
    let mut count = 0;
    for event in config.create_reader(bytes) {
        match event.map_err(|_| "XML ist ungültig.")? {
            StartElement {
                name, attributes, ..
            } => {
                count += 1;
                if count > 30000 || stack.len() > 48 {
                    return Err("XML-Struktur zu umfangreich.".into());
                }
                stack.push(Node {
                    name: name.local_name,
                    attrs: attributes
                        .into_iter()
                        .map(|a| (a.name.local_name, a.value))
                        .collect(),
                    ..Default::default()
                });
            }
            EndElement { .. } => {
                let n = stack.pop().ok_or("Ungültiges XML-Ende.")?;
                stack
                    .last_mut()
                    .ok_or("Fehlerhafte Verschachtelung.")?
                    .children
                    .push(n);
            }
            Characters(s) | CData(s) | Whitespace(s) => {
                stack.last_mut().unwrap().value.push_str(&s)
            }
            _ => {}
        }
    }
    if stack.len() != 1 || stack[0].children.len() != 1 {
        return Err("Eindeutiges XML-Dokument erforderlich.".into());
    }
    Ok(stack[0].children.remove(0))
}
const LIMIT: usize = 32 * 1024 * 1024;
fn put16(b: &mut Vec<u8>, n: usize) {
    b.extend_from_slice(&(n as u16).to_le_bytes())
}
fn put(b: &mut Vec<u8>, n: usize) {
    b.extend_from_slice(&(n as u32).to_le_bytes())
}
pub(crate) fn zip(files: Vec<(String, Vec<u8>)>) -> Result<Vec<u8>, String> {
    let count = files.len();
    if count > 600 {
        return Err("Zu viele BCF-Einträge.".into());
    }
    let mut bytes = vec![];
    let mut directory = vec![];
    for (name, data) in files {
        if bytes.len() + data.len() > LIMIT || name.len() > 512 {
            return Err("BCF-Paket zu groß.".into());
        }
        let start = bytes.len();
        let mut common = vec![];
        for n in [20, 0x800, 0, 0, 33] {
            put16(&mut common, n)
        }
        for n in [crc32fast::hash(&data) as usize, data.len(), data.len()] {
            put(&mut common, n)
        }
        put16(&mut common, name.len());
        put16(&mut common, 0);
        put(&mut bytes, 0x04034b50);
        bytes.extend(&common);
        bytes.extend(name.as_bytes());
        bytes.extend(data);
        put(&mut directory, 0x02014b50);
        put16(&mut directory, 20);
        directory.extend(common);
        directory.extend([0u8; 10]);
        put(&mut directory, start);
        directory.extend(name.as_bytes());
    }
    let (offset, n) = (bytes.len(), directory.len());
    bytes.extend(directory);
    put(&mut bytes, 0x06054b50);
    put(&mut bytes, 0);
    put16(&mut bytes, count);
    put16(&mut bytes, count);
    put(&mut bytes, n);
    put(&mut bytes, offset);
    put16(&mut bytes, 0);
    if bytes.len() > LIMIT {
        return Err("BCF-Paket größer als 32 MiB.".into());
    }
    Ok(bytes)
}
pub(crate) fn unzip(data: &[u8]) -> Result<BTreeMap<String, Vec<u8>>, String> {
    if data.len() > LIMIT || data.len() < 22 {
        return Err("BCF-Paket leer oder größer als 32 MiB.".into());
    }
    let get = |i: usize, n: usize| data.get(i..i + n).ok_or("Unvollständiges ZIP-Paket.");
    let u16at = |i| -> Result<usize, &str> {
        Ok(u16::from_le_bytes(get(i, 2)?.try_into().unwrap()) as usize)
    };
    let u32at = |i| -> Result<usize, &str> {
        Ok(u32::from_le_bytes(get(i, 4)?.try_into().unwrap()) as usize)
    };
    let end = (data.len().saturating_sub(65557)..=data.len() - 22)
        .rev()
        .find(|&i| data[i..i + 4] == [0x50, 0x4b, 5, 6])
        .ok_or("ZIP-Verzeichnis fehlt.")?;
    let count = u16at(end + 10)?;
    let mut pos = u32at(end + 16)?;
    if count > 600
        || u32at(end + 4)? != 0
        || u16at(end + 8)? != count
        || end + 22 + u16at(end + 20)? != data.len()
        || pos + u32at(end + 12)? != end
    {
        return Err("Mehrteiliges oder ungültiges BCF-Paket.".into());
    }
    let mut result = BTreeMap::new();
    let mut total = 0;
    for _ in 0..count {
        if u32at(pos)? != 0x02014b50 || u16at(pos + 8)? & 1 != 0 {
            return Err("Verschlüsseltes oder ungültiges ZIP-Paket.".into());
        }
        let method = u16at(pos + 10)?;
        let (crc, packed, len) = (u32at(pos + 16)?, u32at(pos + 20)?, u32at(pos + 24)?);
        let n = u16at(pos + 28)?;
        let name = std::str::from_utf8(get(pos + 46, n)?).map_err(|_| "Dateiname nicht lesbar.")?;
        let local = u32at(pos + 42)?;
        if name.is_empty()
            || n > 512
            || name.contains(['\\', ':', '\0'])
            || name.starts_with('/')
            || name.split('/').any(|p| p == "..")
            || u32at(local)? != 0x04034b50
            || u16at(local + 8)? != method
            || u16at(local + 26)? != n
            || get(local + 30, n)? != name.as_bytes()
        {
            return Err("Ungültiger lokaler ZIP-Eintrag.".into());
        }
        total += len;
        if total > LIMIT || len > 4 * 1024 * 1024 {
            return Err("Entpackter BCF-Inhalt zu groß.".into());
        }
        let start = local + 30 + n + u16at(local + 28)?;
        if start + packed > pos {
            return Err("Überlappende ZIP-Daten.".into());
        }
        let raw = get(start, packed)?;
        let bytes = match method {
            0 if packed == len => raw.to_vec(),
            8 => {
                let mut b = vec![];
                flate2::read::DeflateDecoder::new(raw)
                    .take(len as u64 + 1)
                    .read_to_end(&mut b)
                    .map_err(|_| "Deflate-Fehler.")?;
                b
            }
            _ => return Err("Nur ZIP Store und Deflate werden unterstützt.".into()),
        };
        if bytes.len() != len
            || crc32fast::hash(&bytes) as usize != crc
            || result.insert(name.to_string(), bytes).is_some()
        {
            return Err("BCF-Prüfsumme oder Dateiliste stimmt nicht.".into());
        }
        pos += 46 + n + u16at(pos + 30)? + u16at(pos + 32)?;
    }
    if pos != end {
        return Err("ZIP-Verzeichnis unvollständig.".into());
    }
    Ok(result)
}
