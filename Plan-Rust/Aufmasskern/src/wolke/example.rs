//! Ausschließlich selbst erzeugte Prüfdaten für die lokale Abnahme.
use super::*;
use std::io::{BufWriter, Write};
use std::path::Path;
use std::fs::File;
/// Zweiter Standort ist um atan2(3,4) gedreht und um (2.4,-1.8,0.65) m verschoben.
pub fn local([x, y, z]: Xyz) -> Xyz {
    [
        (x - 2.4) * 0.8 + (y + 1.8) * 0.6,
        -(x - 2.4) * 0.6 + (y + 1.8) * 0.8,
        z - 0.65,
    ]
}
pub const TARGETS: [Xyz; 8] = [
    [0., 0., 0.],
    [6., 0., 0.],
    [0., 4., 0.],
    [6., 4., 3.],
    [0., 0., 3.],
    [1.2, 0., 2.2],
    [2.4, 0., 2.2],
    [6., 1., 1.5],
];
/// Schräg sichtbare Laibung, Nische, Fenster und zwei teilweise überdeckte Stationen.
pub fn room(second: bool) -> Vec<Xyz> {
    let mut pts = Vec::new();
    let mut add = |p: Xyz| {
        let [x, y, z] = p;
        if second && x < 0.7 && y > 1.5 || !second && y < 0.2 && x > 4.5 && z > 1. {
            return;
        }
        let mut p = if second { local(p) } else { p };
        if second {
            let code = 0.01 + 13.3 * x + 42.42 * y - 59.23 * z;
            for (i, n) in p.iter_mut().enumerate() {
                *n += 0.0012 * (code * (i as f64 + 1.)).sin()
            }
        }
        pts.push(p);
    };
    for ix in 0..=120 {
        let x = ix as f64 / 20.;
        for iy in 0..=80 {
            let y = iy as f64 / 20.;
            add([x, y, 0.]);
        }
        for iz in 1..=60 {
            let z = iz as f64 / 20.;
            if !((25..48).contains(&ix) && iz < 44
                || (69..99).contains(&ix) && (17..47).contains(&iz))
            {
                add([x, 0., z]);
            }
            if ix > 0 && ix < 120 {
                add([x, 4., z])
            }
        }
    }
    for iy in 1..=80 {
        let y = iy as f64 / 20.;
        for iz in 1..=60 {
            let z = iz as f64 / 20.;
            add([0., y, z]);
            add([6., y, z]);
            if iy <= 7 && iz <= 44 {
                add([1.2, -y, z]);
                add([2.4, -y, z]);
            }
        }
    }
    if second {
        for i in 0..330 {
            let a = i as f64;
            pts.push(local([
                3. + 1.8 * (3.28 * a).sin(),
                1.5 + (a * 4.32).cos(),
                1. + (a * 73.9).sin(),
            ]))
        }
    }
    pts
}

pub fn xyz(w: impl Write, points: &[Xyz]) -> Result<()> {
    let mut w = BufWriter::new(w);
    for [x, y, z] in points {
        writeln!(w, "{x:.9} {y:.9} {z:.9}").map_err(io)?;
    }
    w.flush().map_err(io)
}
pub fn ply(w: impl Write, points: &[Xyz], big: bool) -> Result<()> {
    let mut w = BufWriter::new(w);
    let ord = if big { "big" } else { "little" };
    writeln!(w,"ply\nformat binary_{ord}_endian 1.0\ncomment KIONOV Plan · Raumprobe\nelement vertex {}\nproperty double z\nproperty uchar red\nproperty double x\nproperty uchar green\nproperty double y\nproperty uchar blue\nend_header",points.len()).map_err(io)?;
    for &[x, y, z] in points {
        for (n, v) in [(z, 52), (x, 144), (y, 172)] {
            let b = if big {
                n.to_be_bytes()
            } else {
                n.to_le_bytes()
            };
            w.write_all(&b).map_err(io)?;
            w.write_all(&[v]).map_err(io)?;
        }
    }
    w.flush().map_err(io)
}
/// Version mit zwei tatsächlichen Stationslagen für den Importtest.
pub fn e57(w: impl Write + Read + Seek, points: &[Xyz], second: bool) -> Result<()> {
    use ::e57::{E57Writer, Quaternion, Record, RecordValue, Transform, Translation};
    let mut writer = E57Writer::new(w, "{c345e744-fc2d-4002-b862-03e3c83411aa}").map_err(io)?;
    for k in 0..if second { 2 } else { 1 } {
        let proto = vec![
            Record::CARTESIAN_X_F64,
            Record::CARTESIAN_Y_F64,
            Record::CARTESIAN_Z_F64,
        ];
        let mut pc = writer
            .add_pointcloud(
                &format!("{{c345e744-fc2d-4002-b862-03e3c83411a{k}}}"),
                proto,
            )
            .map_err(io)?;
        if k == 1 {
            pc.set_transform(Some(Transform {
                translation: Translation {
                    x: 2.4,
                    y: -1.8,
                    z: 0.65,
                },
                rotation: Quaternion {
                    w: 0.9_f64.sqrt(),
                    x: 0.,
                    y: 0.,
                    z: 0.1_f64.sqrt(),
                },
            }))
        }
        for &p in points {
            let n = if k == 1 { local(p) } else { p };
            pc.add_point(n.into_iter().map(RecordValue::Double).collect())
                .map_err(io)?;
        }
        pc.finalize().map_err(io)?;
    }
    writer.finalize().map_err(io)
}
/// Nur in einem neuen, leeren Probenordner verwenden.
pub fn file(path: &Path, kind: Format, pts: &[Xyz]) -> Result<()> {
    if path.extension().and_then(|a| a.to_str()) != Some(kind.ext()) {
        return Err("Prüfdatei und Zielformat weichen voneinander ab.".into());
    }
    let file = File::options()
        .read(true)
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(io)?;
    match kind {
        Format::Xyz => xyz(file, pts),
        Format::Ply => ply(file, pts, false),
        Format::E57 => e57(file, pts, false),
        Format::Las | Format::Laz => {
            let mut cfg = ::las::Builder::from((1, 2));
            cfg.point_format.is_compressed = kind == Format::Laz;
            let mut w = ::las::Writer::new(BufWriter::new(file), cfg.into_header().map_err(io)?)
                .map_err(io)?;
            for &[x, y, z] in pts {
                w.write_point(::las::Point {
                    x,
                    y,
                    z,
                    return_number: 1,
                    number_of_returns: 1,
                    ..Default::default()
                })
                .map_err(io)?;
            }
            w.close().map_err(io)
        }
    }
}
