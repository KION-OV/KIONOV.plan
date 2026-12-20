use super::*;
use std::io::BufRead;
const HEADER: &str =
    "PLY-Kopf prüfen. Die Punktliste muss mit einem vertex-Block und den Feldern x, y, z beginnen.";
const BAD_ROW: &str = "Punkt fehlt oder enthält eine ungültige Zahl.";
const MAX_LINE: usize = 8192;

fn line(r: &mut impl BufRead, buf: &mut String) -> Result<bool> {
    buf.clear();
    let n = (&mut *r)
        .take((MAX_LINE + 1) as u64)
        .read_line(buf)
        .map_err(io)?;
    if n > MAX_LINE {
        return Err("Eine Zeile der Punktdatei ist zu lang.".into());
    }
    Ok(n > 0)
}
fn number(s: &str) -> Result<f64> {
    let x: f64 = s.parse().map_err(|_| BAD_ROW)?;
    x.is_finite().then_some(x).ok_or_else(|| BAD_ROW.to_owned())
}
fn color(n: f64) -> Result<u8> {
    if n.fract() != 0. || !(0. ..=255.).contains(&n) {
        return Err("RGB-Farbwert außerhalb 0 bis 255.".into());
    }
    Ok(n as u8)
}
pub(super) fn xyz(mut f: impl BufRead, c: &mut Collector) -> Result<()> {
    let mut buf = String::new();
    let mut count = 0_u64;
    let mut fields = None;
    while line(&mut f, &mut buf)? {
        count += 1;
        if count & 4095 == 0 {
            (c.progress)(c.info.records, c.total)?
        }
        let row = buf
            .trim_start_matches('\u{feff}')
            .split('#')
            .next()
            .unwrap_or("")
            .trim();
        if row.is_empty() || row.starts_with("//") {
            continue;
        }
        let mut v = [0.; 7];
        let mut cols = 0;
        let sep = if row.contains(';') {
            Some(';')
        } else if row.contains(',') {
            Some(',')
        } else {
            None
        };
        let split = |v: char| sep.map_or(v.is_ascii_whitespace(), |a| a == v);
        for s in row.split(split).filter(|s| sep.is_some() || !s.is_empty()) {
            let s = s.trim();
            if cols == 7 {
                return Err(format!("XYZ-Zeile {count} enthält zu viele Felder."));
            }
            v[cols] = number(s)
                .map_err(|_| format!("XYZ-Zeile {count} · {BAD_ROW} Dezimalpunkt verwenden."))?;
            cols += 1;
        }
        if cols == 1
            && fields.is_none()
            && c.total == 0
            && v[0] >= 1.
            && v[0] <= LIMIT as f64
            && v[0].fract() == 0.
        {
            c.total = v[0] as u64;
            continue;
        }
        if !matches!(cols, 3 | 4 | 6 | 7) || fields.is_some_and(|n| n != cols) {
            return Err(format!("XYZ-Zeile {count} · gleich viele Felder für X Y Z, optional Intensität und RGB verwenden."));
        }
        fields = Some(cols);
        let rgb = if cols >= 6 {
            Some([
                color(v[cols - 3])?,
                color(v[cols - 2])?,
                color(v[cols - 1])?,
            ])
        } else {
            None
        };
        c.add([v[0], v[1], v[2]], rgb)?;
        if c.total > 0 && c.info.points > c.total {
            return Err("Mehr XYZ-Punkte als angekündigt.".into());
        }
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Code {
    Text,
    Little,
    Big,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ty {
    U8,
    I8,
    I16,
    U16,
    I32,
    U32,
    F32,
    F64,
}
impl Ty {
    fn parse(s: &str) -> Result<Self> {
        match s {
            "char" | "int8" => Ok(Self::I8),
            "uchar" | "uint8" => Ok(Self::U8),
            "short" | "int16" => Ok(Self::I16),
            "ushort" | "uint16" => Ok(Self::U16),
            "int" | "int32" => Ok(Self::I32),
            "uint" | "uint32" => Ok(Self::U32),
            "float" | "float32" => Ok(Self::F32),
            "double" | "float64" => Ok(Self::F64),
            _ => Err(format!("Unbekanntes PLY-Zahlenformat {s}.")),
        }
    }
    fn width(self) -> usize {
        match self {
            Self::U8 | Self::I8 => 1,
            Self::U16 | Self::I16 => 2,
            Self::F64 => 8,
            _ => 4,
        }
    }
    fn value(self, s: &[u8], little: bool) -> f64 {
        macro_rules! read {
            ($t:ty) => {{
                let b = s[..self.width()].try_into().unwrap();
                if little {
                    <$t>::from_le_bytes(b) as f64
                } else {
                    <$t>::from_be_bytes(b) as f64
                }
            }};
        }
        match self {
            Self::U8 => s[0] as f64,
            Self::I8 => (s[0] as i8) as f64,
            Self::I16 => read!(i16),
            Self::U16 => read!(u16),
            Self::I32 => read!(i32),
            Self::U32 => read!(u32),
            Self::F32 => read!(f32),
            Self::F64 => read!(f64),
        }
    }
    fn text(self, s: &str) -> Result<f64> {
        macro_rules! n {
            ($t:ty) => {
                s.parse::<$t>()
                    .map(|n| n as f64)
                    .map_err(|_| BAD_ROW.to_owned())
            };
        }
        match self {
            Self::U8 => n!(u8),
            Self::I8 => n!(i8),
            Self::I16 => n!(i16),
            Self::U16 => n!(u16),
            Self::I32 => n!(i32),
            Self::U32 => n!(u32),
            Self::F32 => n!(f32),
            Self::F64 => n!(f64),
        }
    }
    fn channel(self, n: f64) -> Result<u8> {
        match self {
            Self::U16 => color((n / 257.).round()),
            Self::F32 | Self::F64 if (0. ..=1.).contains(&n) => color((n * 255.).round()),
            _ => color(n),
        }
    }
}
#[derive(Clone, Copy)]
struct Prop {
    ty: Ty,
    offset: usize,
}
pub(super) fn ply(mut f: impl BufRead, c: &mut Collector) -> Result<()> {
    let mut buf = String::new();
    if !line(&mut f, &mut buf)? || buf.trim() != "ply" {
        return Err(HEADER.into());
    }
    let mut code = None;
    let mut props = Vec::new();
    let mut map = [None; 6];
    let mut stride = 0;
    let mut header = 0;
    let mut trailing = false;
    loop {
        if !line(&mut f, &mut buf)? {
            return Err(HEADER.into());
        }
        header += buf.len();
        if header > 128 * 1024 {
            return Err(HEADER.into());
        }
        let fields = buf.split_ascii_whitespace().collect::<Vec<_>>();
        match fields.as_slice() {
            [] | ["comment", ..] | ["obj_info", ..] => {}
            ["format", rep, "1.0"] if code.is_none() && c.total == 0 => {
                code = Some(match *rep {
                    "ascii" => Code::Text,
                    "binary_little_endian" => Code::Little,
                    "binary_big_endian" => Code::Big,
                    _ => return Err(HEADER.into()),
                })
            }
            ["element", "vertex", n] if c.total == 0 && code.is_some() => {
                c.total = n.parse().map_err(|_| HEADER)?;
                if c.total == 0 || c.total > LIMIT {
                    return Err(HEADER.into());
                }
            }
            ["element", field, _] if c.total > 0 && *field != "vertex" => trailing = true,
            ["property", ..] if trailing => {}
            ["property", kind, name] if c.total > 0 && props.len() < 128 => {
                let ty = Ty::parse(kind)?;
                let k = match *name {
                    "x" => Some(0),
                    "y" => Some(1),
                    "z" => Some(2),
                    "red" | "r" | "diffuse_red" => Some(3),
                    "green" | "g" | "diffuse_green" => Some(4),
                    "blue" | "b" | "diffuse_blue" => Some(5),
                    _ => None,
                };
                if k.is_some_and(|k| map[k].replace(props.len()).is_some()) {
                    return Err(HEADER.into());
                }
                props.push(Prop { ty, offset: stride });
                stride += ty.width();
            }
            ["end_header"] => break,
            _ => return Err(HEADER.into()),
        }
    }
    let code = code.ok_or(HEADER)?;
    let [Some(x), Some(y), Some(z), r, g, b] = map else {
        return Err(HEADER.into());
    };
    let colors = match (r, g, b) {
        (None, None, None) => None,
        (Some(r), Some(g), Some(b)) => Some([r, g, b]),
        _ => return Err("Unvollständige RGB-Felder.".into()),
    };
    let mut data = vec![0u8; stride];
    let mut vals = vec![0.; props.len()];
    let mut cols = vec![x, y, z];
    if let Some(keys) = colors {
        cols.extend(keys)
    }
    if code != Code::Text && header as u64 + stride as u64 * c.total > c.info.bytes {
        return Err("Unvollständiger PLY-Datenblock.".into());
    }
    for _ in 0..c.total {
        if code == Code::Text {
            if !line(&mut f, &mut buf)? {
                return Err(BAD_ROW.into());
            }
            let mut cells = buf.split_ascii_whitespace();
            for (p, n) in props.iter().zip(vals.iter_mut()) {
                *n = p.ty.text(cells.next().ok_or(BAD_ROW)?)?;
            }
            if cells.next().is_some() {
                return Err(BAD_ROW.into());
            }
        } else {
            f.read_exact(&mut data).map_err(io)?;
            for &k in &cols {
                let p = props[k];
                vals[k] = p.ty.value(&data[p.offset..], code == Code::Little);
            }
        }
        let ch = |i: usize| props[i].ty.channel(vals[i]);
        let rgb = if let Some([r, g, b]) = colors {
            Some([ch(r)?, ch(g)?, ch(b)?])
        } else {
            None
        };
        c.add([vals[x], vals[y], vals[z]], rgb)?;
    }
    if !trailing {
        if code == Code::Text {
            while line(&mut f, &mut buf)? {
                if !buf.trim().is_empty() {
                    return Err("Mehr PLY-Punkte als angekündigt.".into());
                }
            }
        } else if !f.fill_buf().map_err(io)?.is_empty() {
            return Err("Unerwartete zusätzliche PLY-Daten.".into());
        }
    }
    Ok(())
}
