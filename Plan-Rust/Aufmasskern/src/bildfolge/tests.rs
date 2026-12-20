use super::*;
fn texture(dx: i32, dy: i32) -> Gray {
    let (w, h) = (440, 336);
    let mut px = vec![207u8; w * h];
    for y in 0..h {
        for x in 0..w {
            let [a, b] = [x as i32 - dx, y as i32 - dy];
            if a < 0 || b < 0 {
                continue;
            }
            let mut i = (a / 6 + 201 * b.div_euclid(5)) as u32;
            i = i.wrapping_mul(2345161);
            i ^= i >> 13;
            i = i.wrapping_mul(312419);
            let shade = (i % 195) as u8 + 20;
            px[y * w + x] = if (50..140).contains(&a) && b > 110 {
                if b % 24 < 11 {
                    25
                } else {
                    227
                }
            } else {
                shade
            };
        }
    }
    Gray::new(w, h, px).unwrap()
}
#[test]
fn richtung_und_pixelmitten_auf_ebener_textur() {
    let a = Frame::analyze(&texture(0, 0), || Ok(())).unwrap();
    let b = Frame::analyze(&texture(21, -7), || Ok(())).unwrap();
    assert!(a.quality.issue().is_none());
    let p = compare(&a, &b, || Ok(())).unwrap();
    assert!(p.planar && p.validate(a.quality, b.quality) && p.issue().is_none());
    let ok = p
        .inliers
        .iter()
        .filter(|m| (m.a[0] + 21. - m.b[0]).hypot(m.a[1] - 7. - m.b[1]) < 0.2)
        .count();
    assert!(
        ok > 140 && ok * 100 > p.inliers.len() * 96,
        "{ok} / {}",
        p.inliers.len()
    );
    let dup = compare(&a, &a, || Ok(())).unwrap();
    assert!(dup.motion < 0.1 && dup.issue().is_some());
}
#[test]
fn ohne_helligkeitsstruktur_oder_nach_abbruch_keine_scheinpaare() {
    let g = Gray::new(340, 230, vec![120; 340 * 230]).unwrap();
    let a = Frame::analyze(&g, || Ok(())).unwrap();
    assert!(a.quality.issue().is_some());
    assert_eq!(a.features.len(), 0);
    assert!(Gray::new(20, usize::MAX, vec![]).is_err());
    assert!(Frame::analyze(&g, || Err("Stopp".into())).is_err());
    assert_eq!(g.at([0.499, 25.]), None);
    assert_eq!(g.at([10., 29.]), Some(120.));
}
#[test]
fn fehlerhafte_paarungen_bei_verschiedenen_tiefen_entfernen() {
    let mut v = vec![];
    for i in 0..160 {
        let (x, y, z) = (
            (i * 97 % 260) as f64 * 0.02 - 2.6,
            (i * 39 % 226) as f64 * 0.018 - 2.,
            4. + (i * i * 3 % 239) as f64 * 0.024,
        );
        let a = [500. * x / z + 320., 500. * y / z + 270.];
        let b = [
            500. * (x - 0.44) / (z + 0.12) + 320.,
            500. * (y - 0.03) / (z + 0.12) + 270. + if i % 7 == 0 { 52. } else { 0. },
        ];
        v.push(Match {
            a,
            b,
            ia: i,
            ib: i,
            distance: 0,
            error: 0.,
        });
    }
    let (p, m, plane) = epipolar::filter(&v, &mut || Ok(())).unwrap();
    assert!(!plane && m.is_some());
    assert_eq!(p.len(), 137);
    assert!(p.iter().all(|w| w.ia % 7 != 0 && w.error < 0.0001))
}
