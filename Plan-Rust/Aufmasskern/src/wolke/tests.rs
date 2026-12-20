use super::*;
use std::io::{Cursor, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
struct Temp(PathBuf);
impl Temp {
    fn new(k: Format) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .join("target")
            .join("Scan-Pruefung");
        std::fs::create_dir_all(&dir).unwrap();
        Self(
            dir.join(format!(
                "{}-{}-{}.{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos(),
                NEXT.fetch_add(1, Ordering::Relaxed),
                k.ext()
            )),
        )
    }
    fn bytes(k: Format, b: &[u8]) -> Self {
        let t = Self::new(k);
        File::create_new(&t.0).unwrap().write_all(b).unwrap();
        t
    }
    fn load(&self, unit: Unit) -> Result<(Info, Vec<Point>)> {
        let mut out = Vec::new();
        let info = read(
            File::open(&self.0).unwrap(),
            Format::from_ext(self.0.extension().unwrap().to_str().unwrap()).unwrap(),
            unit,
            |_, _| Ok(()),
            |p| {
                out.push(p);
                Ok(())
            },
        )?;
        Ok((info, out))
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}
#[test]
fn alle_dateiformate_einzeln_mit_rueckbezug_und_lage() {
    let ps = example::TARGETS;
    for k in [
        Format::Las,
        Format::Laz,
        Format::Ply,
        Format::Xyz,
        Format::E57,
    ] {
        let t = Temp::new(k);
        example::file(&t.0, k, &ps).unwrap();
        let (info, v) = t.load(Unit::Metre).unwrap_or_else(|e| panic!("{k:?}: {e}"));
        assert_eq!(v.len(), ps.len());
        assert_eq!(info.records, ps.len() as u64);
        for (i, p) in v.iter().enumerate() {
            assert_eq!(p.row, i as u64 + 1);
            for j in 0..3 {
                assert!((p.xyz[j] - ps[i][j]).abs() < 1e-8, "{k:?} {p:?}");
            }
        }
        if k == Format::Ply {
            assert_eq!(v[0].rgb, Some([52, 144, 172]));
        }
        assert!(example::file(&t.0, k, &ps).is_err());
    }
}
#[test]
fn e57_zweite_stationslage_wird_einmal_beruecksichtigt() {
    let mut b = Cursor::new(Vec::new());
    example::e57(&mut b, &example::TARGETS, true).unwrap();
    let t = Temp::bytes(Format::E57, &b.into_inner());
    let (info, pts) = t.load(Unit::Metre).unwrap();
    assert_eq!(pts.len(), 16);
    assert_eq!(info.poses.len(), 2);
    assert_eq!(pts[8].scan, 1);
    for i in 0..8 {
        for k in 0..3 {
            assert!((pts[i].xyz[k] - pts[i + 8].xyz[k]).abs() < 1e-9);
        }
    }
    assert!(t.load(Unit::Centimetre).is_err());
}
#[test]
fn ply_ascii_und_big_endian_gemischte_felder() {
    let mut buf = Vec::new();
    example::ply(&mut buf, &[[1., 2., 3.]], true).unwrap();
    let (_, v) = Temp::bytes(Format::Ply, &buf).load(Unit::Metre).unwrap();
    assert_eq!(v[0].xyz, [1., 2., 3.]);
    assert_eq!(v[0].rgb, Some([52, 144, 172]));
    let data=b"ply\nformat ascii 1.0\nelement vertex 1\nproperty int z\nproperty float y\nproperty double x\nproperty float variance\nelement face 1\nproperty list uchar int vertex_indices\nend_header\n500 200 1120 0.0001\n3 0 0 0\n";
    let (_, v) = Temp::bytes(Format::Ply, data)
        .load(Unit::Millimetre)
        .unwrap();
    assert_eq!(v[0].xyz, [1.12, 0.2, 0.5]);
    assert!(Temp::bytes(Format::Ply, &buf[..buf.len() - 1])
        .load(Unit::Metre)
        .is_err());
}
#[test]
fn xyz_unvollstaendig_oder_unlesbar_bleibt_fehler() {
    for s in [
        "1 2",
        "0 0 NaN",
        "2\n1 2 3",
        "1,5 2,5 3,5",
        "1;2;;3",
        "1 2 3\n4 5 6 7",
        "1 2 3 400 0 0",
        "200000000 0 0",
        "# leer\n",
    ] {
        assert!(
            Temp::bytes(Format::Xyz, s.as_bytes())
                .load(Unit::Metre)
                .is_err(),
            "{s}"
        );
    }
    let (_, v) = Temp::bytes(
        Format::Xyz,
        b"2\n# m\n1 2 3 17 24 31 34\n4 5 6 18 2 27 255\n",
    )
    .load(Unit::Centimetre)
    .unwrap();
    assert_eq!(v[1].rgb, Some([2, 27, 255]));
    assert_eq!(v[1].xyz, [0.04, 0.05, 0.06]);
}
#[test]
fn abbrechen_und_begrenzte_auswahl() {
    let t = Temp::bytes(Format::Xyz, &b"1 2 3\n".repeat(9000));
    let mut s = Sample::new(53);
    let st = read(
        File::open(&t.0).unwrap(),
        Format::Xyz,
        Unit::Metre,
        |n, _| {
            if n >= 8192 {
                Err("Abbruch".into())
            } else {
                Ok(())
            }
        },
        |p| {
            s.offer(p);
            Ok(())
        },
    );
    assert_eq!(st.unwrap_err(), "Abbruch");
    let pts = s.finish();
    assert_eq!(pts.len(), 53);
    assert!(pts.last().unwrap().row > 7000);
    assert!(pts.windows(2).all(|a| a[0].row < a[1].row));
}
#[test]
fn defekte_kopflaengen_nicht_als_speicheranfrage_verwenden() {
    for k in [Format::E57, Format::Laz, Format::Las] {
        let t = Temp::new(k);
        example::file(&t.0, k, &example::TARGETS).unwrap();
        let mut bytes = std::fs::read(&t.0).unwrap();
        if k == Format::E57 {
            bytes[32..40].fill(255)
        } else {
            bytes[96..100].fill(255)
        }
        assert!(Temp::bytes(k, &bytes).load(Unit::Metre).is_err());
        assert!(Temp::bytes(k, &bytes[..100]).load(Unit::Metre).is_err());
    }
}
