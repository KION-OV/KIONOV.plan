//! Frei berechnete Kulisse. Der Rundblick ist flach, ohne Bauwerksdaten.
//! Norden liegt in der Bildmitte. Der Höhenwert ist der Sinus des Blickwinkels.
//! Alle Backends lesen dieselbe Maske für Fernlandschaft und Reflexion.
use super::*;
use std::sync::OnceLock;
pub const W: usize = 8192;
pub const H: usize = 704;
const ZERO: i32 = 106;
const SCALE: f32 = 1280.;
fn hash(ix: i32, j: i32) -> f32 {
    let mut x = (ix as u32).wrapping_mul(0x429a62b5) ^ (j as u32).wrapping_mul(0x1b873593);
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846ca68b);
    x ^= x >> 16;
    (x >> 8) as f32 * (1. / 16777216.)
}
struct Stream(i32, i32);
impl Stream {
    fn x(&mut self) -> f32 {
        self.0 += 1;
        hash(self.0, self.1)
    }
    fn f(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.x()
    }
    fn i(&mut self, lo: i32, hi: i32) -> i32 {
        self.f(lo as f32, hi as f32 + 0.99999).floor() as i32
    }
}
fn wrap(x: i32) -> usize {
    (x as usize) & (W - 1)
}
fn blend(a: f32, b: f32, u: f32) -> f32 {
    a + (b - a) * u
}
fn ease(t: f32) -> f32 {
    let s = t.clamp(0., 1.);
    s * s * (3. - 2. * s)
}
fn band(x: f32, scale: i32, seed: i32, soft: f32) -> f32 {
    let t = x / (W as f32) * scale as f32;
    let i = t.floor() as i32;
    let dx = t - i as f32;
    let f = |i: i32| hash(i.rem_euclid(scale), seed);
    blend(f(i), f(i + 1), blend(dx, ease(dx), soft))
}
fn grain(x: i32, y: i32, s: i32, seed: i32) -> f32 {
    let i = x.div_euclid(s);
    let j = y.div_euclid(s);
    let u = ease((x - i * s) as f32 / s as f32);
    let v = ease((y - j * s) as f32 / s as f32);
    let f = |x: i32, y: i32| hash(x.rem_euclid(W as i32 / s), y + seed);
    blend(
        blend(f(i, j), f(i + 1, j), u),
        blend(f(i, j + 1), f(i + 1, j + 1), u),
        v,
    )
}
fn pack(rgb: V, a: f32) -> u32 {
    let f = |z: f32| (z.clamp(0., 1.) * 255. + 0.5) as u8;
    u32::from_le_bytes([f(rgb.0), f(rgb.1), f(rgb.2), f(a)])
}
fn unpack(v: u32) -> (V, f32) {
    let [r, g, b, a] = v.to_le_bytes();
    (
        V(r as f32, g as f32, b as f32) * (1. / 255.),
        a as f32 * (1. / 255.),
    )
}
struct Plate(Vec<u32>);
impl Plate {
    fn put(&mut self, x: i32, y: i32, color: V) {
        if (0..H as i32).contains(&y) {
            self.0[y as usize * W + wrap(x)] = pack(color, 1.);
        }
    }
    fn ridge(layer: i32, x: f32) -> f32 {
        let (base, range, smooth) = match layer {
            0 => (142., 167., 0.19),
            1 => (71., 132., 0.54),
            _ => (25., 85., 0.82),
        };
        let mut a = 0.;
        let mut f = 0.58;
        for i in 0..7 {
            let xx = x + layer as f32 * 418.;
            let q = band(xx, (15 + 3 * layer) << i, 331 + layer * 7 + i, smooth);
            a += f * q;
            f *= 0.49;
        }
        base + range * (a - 0.18)
    }
    fn landscape(&mut self) {
        let dark = V(0.18, 0.244, 0.258);
        for j in 0..W as i32 {
            let x = j as f32;
            let peak = Self::ridge(0, x);
            let slope = Self::ridge(1, x);
            let woods = Self::ridge(2, x);
            let fall = (Self::ridge(0, x - 3.) - Self::ridge(0, x + 3.)) * 0.13;
            for k in 0..H as i32 {
                let y = (k - ZERO) as f32;
                let fine = hash(j, k);
                let mut alpha = 1.;
                let c = if y > peak.max(slope).max(woods) {
                    // Helle Schleierwolken. Ihre Ränder laufen vor dem oberen
                    // Bildrand auf Null aus, der restliche Himmel ist analytisch.
                    let q = grain(j, k * 3, 128, 1731) * 0.46
                        + grain(j, k * 3, 64, 442) * 0.28
                        + grain(j, k * 3, 32, 220) * 0.16
                        + grain(j, k * 4, 8, 2321) * 0.10;
                    alpha = ease((q - 0.49) * 3.25) * ease((H as f32 - k as f32) / 131.) * 0.41;
                    V(0.95, 0.94, 0.93)
                } else if y > woods && y > slope {
                    let camber = grain(j + (y * 0.56) as i32, k, 32, 80);
                    let rock = grain(j - (y * 0.71) as i32, k, 8, 478) * 0.55
                        + grain(j - (y * 0.50) as i32, k, 4, 451) * 0.28
                        + 0.17 * fine;
                    let light = (0.49 + fall * 0.23 + camber * 0.5 + rock * 0.23).clamp(0.32, 1.33);
                    let snow =
                        ease((y - 196. + (rock - 0.6) * 148. + (camber - 0.48) * 84.) * 0.043)
                            * ease((light - 0.44) * 2.1)
                            * 0.81;
                    let c = (V(0.486, 0.588, 0.66) * (0.65 + 0.27 * light))
                        .mix(V(0.88, 0.91, 0.93), snow);
                    c.mix(V(0.69, 0.76, 0.80), ease((peak - y) / 146.) * 0.69)
                } else if y > woods {
                    let hillside = grain(j, k + ((x * 0.02).sin() * 13.) as i32, 64, 918) * 0.53
                        + grain(j, k, 16, 623) * 0.28
                        + fine * 0.19;
                    let hill = V(0.29, 0.406, 0.424) * (0.78 + 0.54 * hillside);
                    hill.mix(V(0.65, 0.721, 0.78), ease((slope - y) / 84.) * 0.6)
                } else {
                    let p = grain(j, k, 16, 40);
                    let q = grain(j, k, 4, 44);
                    let e = grain(j, k, 64, 91);
                    let c = dark.mix(V(0.312, 0.389, 0.214), 0.66 * e)
                        * (0.725 + 0.40 * p + 0.23 * q + 0.16 * fine);
                    c.mix(V(0.492, 0.565, 0.606), ease((woods - y) / 84.) * 0.77)
                };
                self.0[k as usize * W + j as usize] = pack(c, alpha);
            }
        }
    }
    fn bough(&mut self, a: (f32, f32), b: (f32, f32), width: f32, c: V) {
        let n = ((a.0 - b.0).abs().max((a.1 - b.1).abs()) * 1.27).ceil() as usize;
        for k in 0..=n {
            let t = k as f32 / n.max(1) as f32;
            let x = blend(a.0, b.0, t).round() as i32;
            let y = blend(a.1, b.1, t).round() as i32;
            let w = (width * (1. - t * 0.64)).round() as i32;
            for u in -w..=w {
                self.put(x + u, y, c);
            }
        }
    }
    fn pine(&mut self, x: i32, base: i32, height: i32, n: &mut Stream, shade: V) {
        let w = height as f32 * n.f(0.117, 0.21);
        let lean = n.f(-0.034, 0.034) * height as f32;
        for j in 0..height {
            let u = j as f32 / height as f32;
            let x = x + (u * lean).round() as i32;
            let tip = base + height - j;
            self.put(x, tip, shade * 0.73);
            if u > 0.94 {
                continue;
            }
            let radius =
                w * (0.012 + u) * (0.72 + 0.31 * n.x()) * (1. - 0.30 * ((j as f32 * 0.4).sin()));
            for sign in [-1, 1] {
                let r = (radius * n.f(0.45, 1.35)) as i32;
                for u in 0..=r {
                    let z = tip - (u as f32 * 0.76) as i32 + n.i(-1, 1);
                    let f = shade * (0.59 + 0.56 * n.x() + if sign < 0 { 0.20 } else { 0. });
                    self.put(x + sign * u, z, f);
                }
            }
        }
    }
    fn broadleaf(&mut self, x: i32, y: i32, h: i32, n: &mut Stream) {
        let a = x as f32;
        let b = y as f32;
        let s = h as f32;
        let tint = V(n.f(0.197, 0.295), n.f(0.245, 0.334), n.f(0.114, 0.194));
        let trunk = V(0.174, 0.151, 0.119);
        let stem = (a + s * n.f(-0.062, 0.062), b + s * 0.56);
        self.bough((a, b), stem, s * 0.018, trunk);
        for j in 0..17 {
            let side = if j % 2 == 0 { 1. } else { -1. };
            let t = j as f32 / 16.;
            let crown = (
                stem.0 + n.f(0.08, 0.33) * s * side * (1. - t * 0.77),
                b + (0.43 + t * 0.49 + n.f(-0.065, 0.065)) * s,
            );
            let root = (
                blend(a, stem.0, t * 0.47 + 0.44),
                b + s * (0.235 + t * 0.315),
            );
            let bent = (blend(root.0, crown.0, 0.56), blend(root.1, crown.1, 0.31));
            self.bough(root, bent, s * 0.0058, trunk);
            self.bough(bent, crown, s * 0.0038, trunk);
            for _ in 0..16 {
                let pt = (
                    crown.0 + s * n.f(-0.114, 0.114),
                    crown.1 + s * n.f(-0.10, 0.075),
                );
                let r = s * n.f(0.048, 0.092);
                self.bough(crown, pt, 0., trunk * 1.2);
                let light = n.f(0.45, 0.99) + 0.29 * t + 0.12 * (a - pt.0) / s;
                for _ in 0..(r * r * 1.8) as usize {
                    let i = n.f(-1., 1.);
                    let j = n.f(-1., 1.);
                    if i * i + j * j > 1. {
                        continue;
                    }
                    let shade = tint * ((light + 0.26 * j - 0.15 * i) * n.f(0.59, 1.33)).max(0.26);
                    let px = (pt.0 + i * r).round() as i32;
                    let py = (pt.1 + j * r).round() as i32;
                    self.put(px, py, shade);
                    self.put(px + 1, py, shade * 0.93);
                    if n.x() > 0.44 {
                        self.put(px, py + 1, shade * 1.17)
                    }
                }
            }
        }
    }
    fn plant(&mut self) {
        let mut n = Stream(0, 513);
        for j in 0..W as i32 {
            let y = Self::ridge(2, j as f32);
            if n.x() < 0.45 {
                let h = n.i(7, 24);
                let c = V(0.183, 0.252, 0.217) * n.f(0.82, 1.28);
                self.pine(j, (y as i32) + ZERO - 8, h, &mut n, c)
            }
        }
        for layer in 0..3 {
            let mut j = 0i32;
            while j < W as i32 {
                let h = (n.f(0.45, 1.)
                    * (24. + 37. * layer as f32 + 72. * band(j as f32, 14, 700, 1.)))
                    as i32;
                let shade = V(0.15, 0.226, 0.161) * n.f(0.85, 1.35)
                    + V(0.052, 0.062, 0.095) * (2. - layer as f32);
                self.pine(j, ZERO + n.i(-14, -2), h, &mut n, shade);
                j += n.i(4, 9 + 3 * layer);
            }
        }
        // Ein bewachsener Waldrand vor den Stämmen deckt den Übergang zur
        // horizontalen Wiese auch bei niedriger Blickhöhe ab.
        for j in 0..W as i32 {
            let rim =
                (19. + 8. * band(j as f32, 71, 81, 1.) + 6. * band(j as f32, 391, 321, 1.)) as i32;
            for k in -ZERO..rim {
                let u = ease((k + 9) as f32 / (rim + 9) as f32);
                let shade = 0.81
                    + 0.12 * grain(j, k, 32, 1)
                    + 0.13 * grain(j, k, 4, 451)
                    + 0.095 * hash(j, k);
                let a = V(0.47, 0.539, 0.339).mix(V(0.20, 0.283, 0.158), u);
                self.put(j, k + ZERO, a * shade)
            }
            let h = rim + n.i(0, 4) + (band(j as f32, 551, 412, 0.5) * 16.) as i32;
            for k in rim..h {
                let v = ((k - rim) as f32 / (h - rim) as f32).min(1.);
                if n.x() < v * 0.17 {
                    continue;
                }
                let c = V(0.203, 0.271, 0.181)
                    * (0.56 + 0.54 * grain(j, k, 4, 711) + n.x() * 0.32 + 0.19 * v);
                self.put(j, k + ZERO, c)
            }
        }
        let mut n = Stream(0, 839);
        for k in 0..61 {
            let x = k * (W as i32 / 61) + n.i(-69, 75);
            let h = n.i(84, 166);
            self.broadleaf(x, ZERO + 14, h, &mut n);
        }
        for x in [2820, 3876, 5336, 7784] {
            let h = n.i(301, 414);
            for k in -8_i32..=8 {
                let radius = (110.0_f32 - 1.4 * k as f32 * k as f32).max(5.) as i32;
                for u in -radius..=radius {
                    let i = ZERO - 7 + k;
                    let j = x + u - 46;
                    let prior = unpack(self.0[i as usize * W + wrap(j)]).0;
                    self.put(
                        j,
                        i,
                        prior
                            * (1.
                                - 0.4
                                    * ease(1. - u.abs() as f32 / radius as f32)
                                    * ease(1. - k.abs() as f32 / 8.)),
                    );
                }
            }
            self.broadleaf(x, ZERO - 6, h, &mut n);
        }
    }
}
/// Eine unveränderliche Maske pro Prozess. Erst beim ersten Einsatz in einem
/// lokalen Bildauftrag aufbauen. Sie enthält weder Text noch Projektkennungen.
static DATA: OnceLock<Vec<u32>> = OnceLock::new();
/// Das erste Bild braucht die Kulisse noch nicht. Die Anwendung kann sofort mit
/// dem einfachen Himmel zeichnen und die Landschaft einsetzen, sobald sie da ist.
pub fn prepare() -> bool {
    use std::sync::atomic::{AtomicBool, Ordering};
    static LAUNCHED: AtomicBool = AtomicBool::new(false);
    if DATA.get().is_some() {
        return true;
    }
    if !LAUNCHED.swap(true, Ordering::AcqRel) {
        struct Reset;
        impl Drop for Reset {
            fn drop(&mut self) {
                LAUNCHED.store(false, Ordering::Release);
            }
        }
        if std::thread::Builder::new()
            .name("Bildkulisse".into())
            .spawn(|| {
                let _guard = Reset;
                let _ = plate();
            })
            .is_err()
        {
            LAUNCHED.store(false, Ordering::Release);
            // Den Aufbau im vorhandenen Render-Worker zulassen.
            return true;
        }
    }
    false
}
pub fn ready() -> bool {
    DATA.get().is_some()
}
pub fn plate() -> &'static [u32] {
    DATA.get_or_init(|| {
        let mut p = Plate(vec![0; W * H]);
        p.landscape();
        p.plant();
        p.0
    })
}
pub fn gain(kind: u32) -> V {
    match kind {
        1 => V(0.97, 1.01, 1.07),
        2 => V(1.09, 0.71, 0.52),
        3 => V(0.15, 0.225, 0.43),
        _ => V(1.05, 1.11, 1.16),
    }
}
pub fn horizon(d: V, sky: V, kind: u32) -> V {
    let t = d.2 * SCALE + ZERO as f32;
    if !(0.0..H as f32 - 1.).contains(&t) {
        return sky;
    }
    let u = d.0.atan2(d.1) * (W as f32 / std::f32::consts::TAU) + 0.5 * W as f32;
    let x = u.floor() as i32;
    let y = t.floor() as usize;
    let mix_row = |i: usize| {
        let (a, f) = unpack(plate()[i * W + wrap(x)]);
        let (b, g) = unpack(plate()[i * W + wrap(x + 1)]);
        (a.mix(b, u - u.floor()), blend(f, g, u - u.floor()))
    };
    let (a, f) = mix_row(y);
    let (b, g) = mix_row(y + 1);
    let v = a.mix(b, t.fract());
    let w = blend(f, g, t.fract());
    let tint = v.mulv(v).mulv(gain(kind));
    sky.mix(tint, w * ease(t / 26.))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rundblick_ohne_naht_oder_ungewollte_oberkante() {
        assert_eq!(plate().len(), W * H);
        for kind in 0..4 {
            for y in 0..48 {
                let v = y as f32 / 100.;
                let a = horizon(V(0.0000001, -1., v).unit(), V::ONE, kind);
                let b = horizon(V(-0.0000001, -1., v).unit(), V::ONE, kind);
                assert!((a - b).length() < 0.01);
            }
            assert_eq!(horizon(V::Z, V::ONE, kind), V::ONE);
            assert_eq!(horizon(-V::Z, V::ONE, kind), V::ONE);
        }
    }
}
