//! Zwei raue Bestandsflächen, eine freie Fensteröffnung und ein Boden.
//! Die Wand an der Längsseite neigt sich nach innen.
use super::*;
pub const CORNER: Xyz = [1.25, 2.50, -0.16];
pub const DEG: f64 = 103.;
pub const SLOPE: f64 = 0.024;
pub fn room() -> Vec<Point> {
    let mut out = Vec::new();
    let (sin, cos) = DEG.to_radians().sin_cos();
    let mut add = |q: Xyz, c: [u8; 3]| {
        let row = out.len() as u64 + 1;
        let xyz = std::array::from_fn(|k| {
            CORNER[k] + q[k] + ((row * 13 + 17 * k as u64) as f64 * 1.041).sin() * 0.0014
        });
        out.push(Point {
            xyz,
            rgb: Some(c),
            row,
            scan: 0,
        });
    };
    for j in 0..=70 {
        let z = j as f64 * 0.04;
        for i in 0..=150 {
            if (39..=78).contains(&i) && (23..=55).contains(&j) {
                continue;
            }
            let x = i as f64 * 0.04;
            add([x, SLOPE * z, z], [169, 156, 135]);
        }
        for i in 0..=100 {
            let d = i as f64 * 0.04;
            add(
                [cos * (d + SLOPE * z / sin), d * sin + SLOPE * z, z],
                [71, 115, 145],
            );
        }
    }
    for j in 0..=80 {
        for i in 0..=120 {
            let y = j as f64 * 0.05;
            add([i as f64 * 0.05 + cos * y, y * sin, 0.], [93, 109, 124]);
        }
    }
    let mut seed = 0x9E3779B97F4A7C15;
    for _ in 0..1800 {
        let mut q = || (next(&mut seed) >> 11) as f64 / ((1u64 << 53) as f64);
        add(
            [6.7 * q() - 0.7, 3.8 * q(), 0.06 + q() * 2.9],
            [146, 153, 167],
        );
    }
    out
}
