//! Zwei getrennte Grundrisse mit unterschiedlichen Höhen, Nische und einer
//! absichtlichen Sichtlücke. Keine echten Grundstücks- oder Aufnahmedaten.
use super::*;
pub const STUDIO: [Xy; 8] = [
    [0., 0.],
    [6.06, 0.20],
    [6.28, 4.32],
    [4.32, 4.28],
    [4.32, 5.08],
    [2.97, 5.08],
    [2.97, 4.25],
    [0.1, 4.17],
];
pub const HALL: [Xy; 4] = [[7.70, 0.45], [11.3, 0.55], [11.1, 3.8], [7.54, 3.69]];
pub const DATUM: f64 = 0.13;
pub fn rooms() -> Vec<Point> {
    let mut out = Vec::new();
    let mut add = |p: Xyz, c: [u8; 3]| {
        let row = out.len() as u64 + 1;
        let xyz = std::array::from_fn(|i| {
            p[i] + 0.00115 * ((row * 37 + 19 * i as u64) as f64 * 1.203).sin()
        });
        out.push(Point {
            row,
            xyz,
            rgb: Some(c),
            scan: 0,
        });
    };
    for (k, ring, height) in [(0, &STUDIO[..], 2.85_f64), (1, &HALL[..], 2.55)] {
        for (i, (&a, &b)) in ring.iter().zip(ring.iter().cycle().skip(1)).enumerate() {
            let delta = minus(b, a);
            let span = len(delta);
            let steps = (span / 0.048).round() as usize;
            let nz = (height / 0.048).round() as usize;
            for x in 0..steps {
                let pos = (x as f64 + 0.5) / steps as f64;
                let [e, n] = plus(a, mul(delta, pos));
                for z in 0..nz {
                    let h = (z as f64 + 0.5) / nz as f64 * height;
                    let t = pos * span;
                    let missing = match (k, i) {
                        (0, 0) => (1.50..3.60).contains(&t) && (0.85..2.10).contains(&h),
                        (0, 1) => (1.00..1.95).contains(&t) && h < 2.15,
                        (0, 7) => (0.40..1.52).contains(&t) && (0.20..1.68).contains(&h), // Verdeckt
                        (1, 0) => (1.00..2.20).contains(&t) && (0.75..2.10).contains(&h),
                        _ => false,
                    };
                    if !missing {
                        add(
                            [e, n, DATUM + h],
                            if k == 0 {
                                [135, 169, 187]
                            } else {
                                [186, 159, 145]
                            },
                        );
                    }
                }
            }
        }
        for i in 0..237 {
            for j in 0..107 {
                let q = [(i as f64 + 0.5) * 0.048, (j as f64 + 0.5) * 0.048];
                if inside(ring, q) {
                    add([q[0], q[1], DATUM], [106, 142, 146]);
                    add([q[0], q[1], DATUM + height], [162, 176, 186]);
                }
            }
        }
    }
    out
}
