//! Wiederholbare Lastprobe ohne kundenspezifische Daten. 4 Fassaden
//! mit je 10 000 × 2 500 Messpunkten auf einem Raster von 1/128 m.
use super::*;
pub const COUNT: u64 = 100_000_000;
pub const BASE: Xyz = [38_400_000.125, 5_189_000.25, 1450.375];
pub const ID: &str = "KIONOV · Messhaus 01 · 4 x 10000 x 2500 · Meter";
pub const TEST_ROWS: [u64; 2] = [12_504_969, 12_505_033];

pub fn source() -> Source {
    Source {
        hash: format!("{:x}", Sha256::digest(ID.as_bytes())),
        unit: Unit::Metre,
        points: COUNT,
        records: COUNT,
        bounds: Bounds {
            min: BASE,
            max: [
                BASE[0] + 9999. / 128.,
                BASE[1] + 9999. / 128.,
                BASE[2] + 2499. / 128.,
            ],
        },
    }
}
pub fn point(row: u64) -> Point {
    let id = row - 1;
    let side = (id / 25_000_000) as u16;
    let x = (id % 10_000) as i32;
    let z = (id / 10_000 % 2500) as i32;
    let u = x % 500;
    let v = z % 500;
    let mut inset = 0;
    let rgb =
        if side == 0 && (z - 1250).abs() <= 5 && ((x - 4968).abs() <= 5 || (x - 5032).abs() <= 5) {
            [252, 154, 31]
        } else if (120..380).contains(&u) && (110..400).contains(&v) {
            if !(130..370).contains(&u)
                || !(120..390).contains(&v)
                || (245..255).contains(&u)
                || (320..330).contains(&v)
            {
                inset = 10;
                [28, 54, 76]
            } else {
                inset = 16;
                let a = (x / 500 + z / 500) % 4;
                if a == 0 {
                    [139, 194, 214]
                } else {
                    [55, 117, 148]
                }
            }
        } else if v < 16 || z < 62 || z >= 2470 {
            [93, 117, 130]
        } else if side == 0 && z < 500 && (2100..2400).contains(&x) && z < 400 {
            inset = 24;
            [50, 74, 90]
        } else if side % 2 == 1 {
            [174, 169, 153]
        } else {
            [217, 206, 190]
        };
    let (a, b) = match side {
        0 => (x, inset),
        1 => (9999 - inset, x),
        2 => (9999 - x, 9999 - inset),
        _ => (inset, 9999 - x),
    };
    Point {
        xyz: [
            BASE[0] + a as f64 / 128.,
            BASE[1] + b as f64 / 128.,
            BASE[2] + z as f64 / 128.,
        ],
        rgb: Some(rgb),
        row,
        scan: side,
    }
}
pub fn generate(w: &mut Writer<File>, mut progress: impl FnMut(u64) -> Result<()>) -> Result<()> {
    progress(0)?;
    for row in 1..=COUNT {
        w.push(point(row))?;
        if row & 65535 == 0 {
            progress(row)?
        }
    }
    progress(COUNT)
}
