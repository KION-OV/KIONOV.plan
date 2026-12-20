//! Tageslichtstudie aus der tatsächlichen Hülle. Dieselbe Kameramatrix,
//! dieselben Materialrollen und derselbe Index liegen auf CPU und GPU.
use super::licht::{Plaster, Roof, Site};
use super::*;
use bytemuck::{Pod, Zeroable};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, AtomicU32};
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Quality {
    Motion,
    Preview,
    Still,
    Detail,
}
impl Quality {
    pub fn passes(self) -> u32 {
        match self {
            Self::Motion => 1,
            Self::Preview => 2,
            Self::Still => 4,
            Self::Detail => 12,
        }
    }
    pub fn shade(self) -> u32 {
        match self {
            Self::Motion => 0,
            Self::Preview => 1,
            Self::Still => 2,
            Self::Detail => 3,
        }
    }
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Params {
    pub eye: [f32; 4],
    pub x: [f32; 4],
    pub y: [f32; 4],
    pub z: [f32; 4],
    pub sun: [f32; 4],
    pub power: [f32; 4],
    pub bounce: [f32; 4],
    pub color: [[f32; 4]; 17],
    pub output: [u32; 4],
    pub style: [u32; 4],
    pub state: [u32; 4],
    pub well: [f32; 4],
    pub finishes: [[f32; 4]; fassade::MAX],
    pub areas: [[f32; 4]; fassade::MAX],
    pub heights: [[f32; 4]; fassade::MAX],
}
fn vec4(v: V, w: f32) -> [f32; 4] {
    [v.0, v.1, v.2, w]
}
fn rgb(a: [f32; 4]) -> V {
    V(a[0], a[1], a[2])
}
#[derive(Clone, Copy)]
pub struct Shot {
    pub frame: Frame,
    pub params: Params,
    pub recipe: Recipe,
}
#[derive(Debug, Clone)]
pub struct Raster {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}
impl Raster {
    pub fn validate(&self) -> R<()> {
        if !(1..=8192).contains(&self.w)
            || !(1..=8192).contains(&self.h)
            || self.rgba.len() != self.w as usize * self.h as usize * 4
        {
            return Err("Bildgröße oder Farbkanäle sind ungültig.".into());
        }
        Ok(())
    }
    pub fn png(&self) -> R<Vec<u8>> {
        self.validate()?;
        let mut bytes = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut bytes, self.w, self.h);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            enc.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
            enc.set_compression(png::Compression::Fast);
            let mut writer = enc.write_header().map_err(|e| e.to_string())?;
            writer
                .write_image_data(&self.rgba)
                .map_err(|e| e.to_string())?;
            writer.finish().map_err(|e| e.to_string())?;
        }
        Ok(bytes)
    }
    pub fn decode(data: &[u8]) -> R<Self> {
        let mut read = png::Decoder::new(std::io::Cursor::new(data));
        read.set_limits(png::Limits {
            bytes: 320 * 1024 * 1024,
        });
        read.set_transformations(png::Transformations::normalize_to_color8());
        let mut reader = read.read_info().map_err(|e| format!("PNG öffnen · {e}"))?;
        let info = reader.info();
        if !(1..=8192).contains(&info.width)
            || !(1..=8192).contains(&info.height)
            || info.animation_control.is_some()
        {
            return Err("Ein einzelnes Renderbild bis 8192 Pixel Kantenlänge wählen.".into());
        }
        let mut rgba = vec![
            0u8;
            reader
                .output_buffer_size()
                .ok_or("Ungültiges Pixelraster.")?
        ];
        let f = reader.next_frame(&mut rgba).map_err(|e| e.to_string())?;
        if f.color_type == png::ColorType::Rgb {
            rgba = rgba
                .chunks_exact(3)
                .flat_map(|p| [p[0], p[1], p[2], 255])
                .collect();
        } else if f.color_type != png::ColorType::Rgba {
            return Err("RGB-Bild erwartet.".into());
        }
        let image = Self {
            w: f.width,
            h: f.height,
            rgba,
        };
        image.validate()?;
        Ok(image)
    }
}
impl Shot {
    pub fn new(model: &Model, r: Recipe, long: u32, q: Quality) -> R<Self> {
        let [w, h] = r.dimensions(long)?;
        let mut f = model.frame(&r)?;
        // Auch bei Hochformat und gerundeter Kantenlänge entspricht die
        // Projektion exakt dem tatsächlich geschriebenen Pixelraster.
        f.aspect = w as f32 / h as f32;
        let (sun, env) = r.sun_rgb();
        let ground = if model.has_site {
            0
        } else {
            match r.paint.site {
                Site::None => 0,
                Site::Studio => 1,
                Site::Grass => 2,
                Site::Gravel => 3,
                Site::Park => 4,
            }
        };
        let params = Params {
            eye: vec4(f.eye, if f.orthographic { 1. } else { 0. }),
            x: vec4(f.right, f.shift[0]),
            y: vec4(f.up, f.shift[1]),
            z: vec4(f.forward, f.width),
            sun: vec4(r.sky_vector(), r.grade),
            power: vec4(sun, r.ev.exp2()),
            bounce: vec4(env, r.paint.window_warmth),
            color: Role::ALL.map(|k| vec4(r.paint.linear(k), 1.)),
            output: [w, h, q.passes(), q.shade()],
            style: [
                ground,
                match r.sky {
                    Light::Day => 0,
                    Light::Soft => 1,
                    Light::Sunset => 2,
                    Light::Blue => 3,
                },
                (r.paint.plaster == Plaster::Wood) as u32,
                match r.paint.roof {
                    Roof::Zinc => 0,
                    Roof::Slate => 1,
                    Roof::Tile => 2,
                    Roof::Copper => 3,
                },
            ],
            well: model.well_at(r.grade),
            finishes: r.paint.surfaces.parameters(r.paint),
            areas: r.paint.surfaces.zones(false),
            heights: r.paint.surfaces.zones(true),
            state: [
                0,
                0,
                ((f.eye - (model.lo + model.hi) * 0.5).length()
                    + (model.hi - model.lo).length() * 0.72
                    + 22.)
                    .to_bits(),
                r.camera.foot.is_some() as u32,
            ],
        };
        Ok(Self {
            frame: f,
            params,
            recipe: r,
        })
    }
    pub fn render(
        &self,
        tree: &Tree,
        threads: usize,
        stop: &AtomicBool,
        rows: &AtomicU32,
    ) -> R<Raster> {
        self.recipe.paint.surfaces.verify(tree)?;
        active(stop)?;
        let [w, h, _, _] = self.params.output;
        let mut pixels = vec![0u8; w as usize * h as usize * 4];
        let span = h.div_ceil(threads.clamp(1, 4) as u32);
        rows.store(0, Ordering::Relaxed);
        std::thread::scope(|scope| {
            for (i, slice) in pixels
                .chunks_mut(span as usize * w as usize * 4)
                .enumerate()
            {
                scope.spawn(move || {
                    for (j, line) in slice.chunks_exact_mut(w as usize * 4).enumerate() {
                        let y = i as u32 * span + j as u32;
                        for (x, p) in line.chunks_exact_mut(4).enumerate() {
                            if x % 64 == 0 && stop.load(Ordering::Relaxed) {
                                return;
                            }
                            p.copy_from_slice(&self.pixel(tree, x as u32, y));
                        }
                        rows.fetch_add(1, Ordering::Relaxed);
                    }
                });
            }
        });
        active(stop)?;
        self.finish(Raster { w, h, rgba: pixels }, stop)
    }
    pub fn finish(&self, image: Raster, stop: &AtomicBool) -> R<Raster> {
        if self.params.output[3] < 2 {
            return Ok(image);
        }
        abschattung::finish(image, stop)
    }
    fn pixel(&self, tree: &Tree, x: u32, y: u32) -> [u8; 4] {
        let [w, h, n, q] = self.params.output;
        let mut col = V::ZERO;
        let mut clean = V::ZERO;
        let mut guide = 7;
        let seed = rand2(x as i32, y as i32);
        for i in 0..n {
            let (dx, dy) = match n {
                1 => (0.5, 0.5),
                2 => {
                    if i == 0 {
                        (0.25, 0.25)
                    } else {
                        (0.75, 0.75)
                    }
                }
                4 => [
                    (0.375, 0.125),
                    (0.875, 0.375),
                    (0.125, 0.625),
                    (0.625, 0.875),
                ][i as usize],
                _ => (
                    ((i as f32 + 0.5) * 0.7548777 + seed).fract(),
                    ((i as f32 + 0.5) * 0.5698403 + seed * 3.13).fract(),
                ),
            };
            let (o, d) = self
                .frame
                .ray((x as f32 + dx) / w as f32, (y as f32 + dy) / h as f32);
            let (total, dir, k) = self.sample(tree, o, d, seed + (i as f32) * 0.618034, q);
            col = col + total;
            clean = clean + dir;
            if i == 0 {
                guide = k
            } else if guide != k {
                guide = 7
            }
        }
        let tone = |x: f32| {
            let f = x.max(0.) * 0.68;
            let c = ((f * (2.51 * f + 0.03)) / (f * (2.43 * f + 0.59) + 0.14)).clamp(0., 1.);
            (1.055 * c.powf(1. / 2.4) - 0.055).max(0.)
        };
        let m = self.params.power[3] / n as f32;
        let mut color = (col * m).map(tone);
        let mut encoded = 255;
        if q >= 2 && guide < 7 {
            let others = (clean * m).map(tone);
            let weights = V(0.224, 0.699, 0.077);
            let a = others.dot(weights);
            let b = color.dot(weights);
            let drop = if a > 0.004 {
                ((1. - b / a).clamp(0., 1.) * 48.).round().min(31.) as u8
            } else {
                0
            };
            color = others;
            encoded = guide * 32 + drop;
        }
        let [red, green, blue] = color.xyz().map(|x| (255. * x + 0.5) as u8);
        [red, green, blue, encoded]
    }
    fn sky(&self, d: V) -> V {
        if self.params.style[0] == 1 {
            return V(1.37, 1.34, 1.28);
        }
        let (horizon, zenith) = match self.params.style[1] {
            1 => (V(1.52, 1.57, 1.64), V(0.74, 0.87, 1.02)),
            2 => (V(2.84, 1.40, 0.66), V(0.21, 0.33, 0.65)),
            3 => (V(0.49, 0.47, 0.68), V(0.039, 0.117, 0.36)),
            _ => (V(1.44, 1.79, 2.14), V(0.21, 0.52, 1.15)),
        };
        let h = d.2.max(0.);
        let toward = d.dot(rgb(self.params.sun)).max(0.);
        let sky = horizon.mix(
            zenith,
            (1. - (-h * if self.params.style[1] == 3 { 8.8 } else { 4.6 }).exp()).clamp(0., 1.),
        );
        let halo = toward.powi(24) * 0.22 + toward.powi(320) * 0.55 + toward.powi(4096) * 6.;
        let c = sky + rgb(self.params.power) * halo;
        if self.params.style[0] == 4 {
            umfeld::horizon(d, c, self.params.style[1])
        } else {
            c
        }
    }
    fn sample(&self, tree: &Tree, o: V, d: V, seed: f32, q: u32) -> (V, V, u8) {
        // Der erste Treffer auf Glas liefert den Auftreffpunkt und die
        // Flächennormale für einen eigenen, nicht rekursiven Durchblick.
        let hit = self.trace(tree, o, d, seed, q, false);
        if hit.2 != 8 {
            return hit;
        }
        let (p, n, _) = hit;
        let c = if self.params.state[3] == 0 {
            self.glass(
                tree,
                Surface {
                    p,
                    n,
                    role: Role::Glass,
                    field: 0,
                },
                d,
                q,
            )
        } else {
            let view = self.trace(tree, p - n * 0.001, d, seed, q.min(1), true).0;
            let r = d - n * (2. * n.dot(d));
            let reflected = if let Some((z, f)) = tree.hit(p + n * 0.001, r, 65., true, false) {
                self.face_tint(f.role as usize, f.field, p + n * 0.001 + r * z)
                    .0
                    .mulv(rgb(self.params.bounce))
                    * 0.37
            } else {
                self.sky(r) * 0.54
            };
            let sheen = 0.052 + 0.78 * (1. - (-n.dot(d)).clamp(0., 1.)).powi(5);
            let behind = view.mulv(V(0.82, 0.89, 0.93));
            behind.mix(reflected, sheen)
        };
        (c, c, 7)
    }
    fn well(&self, p: V) -> bool {
        let [x, y, a, b] = self.params.well;
        p.0 > x && p.0 < a && p.1 > y && p.1 < b
    }
    fn trace(&self, tree: &Tree, o: V, d: V, seed: f32, q: u32, through: bool) -> (V, V, u8) {
        let mut distance = 2.0e6f32;
        let mut ground = false;
        let mut under = self.params.style[0] > 0 && o.2 < self.recipe.grade;
        if self.params.style[0] > 0
            && (under && d.2 > 1e-6 || o.2 > self.recipe.grade && d.2 < -1e-6)
        {
            let depth = (self.recipe.grade - o.2) / d.2;
            if self.well(o + d * depth) {
                under = false;
            } else {
                distance = distance.min(depth);
                ground = !under
            }
        }
        let mut n = V::Z;
        let mut field = 0;
        let mut role = Role::Ground;
        if let Some((t, f)) = tree.hit(o, d, distance, through, false) {
            distance = t;
            n = f.normal();
            if n.dot(d) > 0. {
                n = -n
            }
            role = Role::ALL[f.role as usize];
            field = f.field;
        } else if under {
            // Im Keller kann die Unterseite der Darstellungsebene den
            // Himmel verdecken. Eine Ausschachtung erfordert echtes Gelände.
            let c = rgb(self.params.bounce).mulv(rgb(self.params.color[16])) * 0.14;
            return (c, c, 7);
        } else if !ground {
            let c = self.sky(d);
            return (c, c, 7);
        }
        let p = o + d * distance;
        let horizon = if role == Role::Ground {
            if self.params.style[0] == 1 {
                V(1.37, 1.34, 1.28)
            } else if self.params.style[0] == 4 {
                self.sky(V(d.0, d.1, d.2.max(-0.027)).unit())
            } else {
                self.sky(V(d.0, d.1, 0.).unit())
            }
        } else {
            V::ZERO
        };
        let haze = if role == Role::Ground {
            let far = f32::from_bits(self.params.state[2]);
            if self.params.style[0] == 4 {
                fade(((distance / far - 0.8) * 1.25).clamp(0., 1.))
            } else {
                1. - (-(distance / (far * 0.52).max(15.) - 1.).max(0.) * 0.38).exp()
            }
        } else {
            0.
        };
        if haze > 0.996 {
            return (horizon, horizon, 7);
        }
        let overlay = Surface { role, p, n, field };
        if role == Role::Glass {
            return (p, n, 8);
        }
        let (base, clean) = self.surface(tree, overlay, seed, q, d);
        (
            base.mix(horizon, haze),
            clean.mix(horizon, haze),
            abschattung::tag(n, role),
        )
    }
    fn glass(&self, tree: &Tree, s: Surface, d: V, q: u32) -> V {
        let Surface { p, n, .. } = s;
        let r = d - n * (2. * n.dot(d));
        let mut at = self.sky(r);
        if r.2 < 0. {
            at = at.mix(rgb(self.params.color[16]) * 0.78, (-r.2 * 16.).min(1.))
        }
        let reflected = if q > 0 {
            tree.hit(p + n * 0.001, r, 60., true, false)
        } else {
            None
        };
        if let Some((z, f)) = reflected {
            at = self
                .face_tint(f.role as usize, f.field, p + n * 0.001 + r * z)
                .0
                * 0.53
        }
        let tint = V(0.036, 0.056, 0.064);
        let mut behind = tint;
        if q > 0 {
            if let Some((z, f)) = tree.hit(p - n * 0.001, d, 65., true, false) {
                let a = self
                    .face_tint(f.role as usize, f.field, p - n * 0.001 + d * z)
                    .0;
                behind = tint + a.mulv(rgb(self.params.bounce)) * (0.14 / (1. + z * 0.4));
            }
        }
        let light = self.params.bounce[3];
        let u = if n.0.abs() > n.1.abs() { p.1 } else { p.0 };
        let level = (p.2 / 3.2).floor();
        let curtains = noise(u * 15.3, level * 2.7 + 48.);
        let fade_in = 0.37 + noise(u * 0.53, p.2 * 0.61 + 43.) * 0.71 + 0.29 * curtains;
        let warm = V(2.15, 0.96, 0.34) * (light * fade_in);
        let facing = (-d.dot(n)).clamp(0., 1.);
        let f = 0.24 + 0.63 * (1. - facing).powi(5);
        (behind + warm).mix(at.mulv(V(0.63, 0.79, 0.91)), f)
    }
    fn face_tint(&self, role: usize, field: u32, p: V) -> (V, u32) {
        if field != 0 && self.params.finishes[0][3] != 0. {
            for (i, c) in self.params.finishes.iter().enumerate() {
                if c[3].abs() == field as f32 {
                    let [x, y, a, b] = self.params.areas[i];
                    let [lo, hi, _, _] = self.params.heights[i];
                    let u = p.0 * x + p.1 * y;
                    if a >= b || (u >= a && u <= b && p.2 >= lo && p.2 <= hi) {
                        return (rgb(*c), u32::from(c[3] < 0.));
                    }
                    break;
                }
                if c[3] == 0. {
                    break;
                }
            }
        }
        (rgb(self.params.color[role]), self.params.style[2])
    }
    fn surface(&self, tree: &Tree, s: Surface, seed: f32, q: u32, d: V) -> (V, V) {
        let Surface { p, n, role, field } = s;
        let mut sun = rgb(self.params.sun);
        let origin = p + n * 0.0007;
        let mut ambient = 1.;
        if q >= 2 {
            let theta = seed * std::f32::consts::TAU;
            let a = if n.2.abs() < 0.8 { V::Z } else { V::Y }.cross(n).unit();
            let b = n.cross(a);
            let disk = a * theta.cos() + b * theta.sin();
            let t = if q >= 3 { 2 } else { 1 };
            for j in 0..t {
                let rad = ((seed * 3.11 + j as f32 * 0.51).fract() * 0.76 + 0.05).sqrt();
                let u = if j == 0 { disk } else { -disk };
                let ray = n * (1. - rad * rad).sqrt() + u * rad;
                if let Some((z, _)) = tree.hit(origin, ray, 2.4, true, false) {
                    ambient -= 0.74 * (1. - z / 2.4) / (t as f32)
                }
            }
            if q >= 3 {
                sun = (sun + disk * 0.009).unit();
            }
        } else if q > 0 {
            let v = if n.2.abs() < 0.8 {
                (n + V::Z * 1.35).unit()
            } else {
                n
            };
            if let Some((z, _)) = tree.hit(origin, v, 1.4, true, false) {
                ambient = 0.69 + 0.31 * z / 1.4
            }
        }
        let lambert = n.dot(sun).max(0.);
        let shadow = lambert > 0.
            && ((self.params.style[0] > 0
                && origin.2 < self.recipe.grade
                && !self.well(origin + sun * ((self.recipe.grade - origin.2) / sun.2.max(1e-6))))
                || tree.hit(origin, sun, 2.0e6, true, true).is_some());
        let direct = if shadow {
            V::ZERO
        } else {
            rgb(self.params.power) * lambert
        };
        let mut diffuse = rgb(self.params.bounce) * (0.58 + 0.35 * n.2 + 0.075 * n.0);
        if self.params.state[3] != 0
            && matches!(
                role,
                Role::Inside | Role::Floor | Role::Stair | Role::Door | Role::Frame | Role::Sill
            )
        {
            diffuse = diffuse + V(0.73, 0.43, 0.21) * (self.params.bounce[3] * (0.66 + 0.3 * n.2));
        }
        let light = diffuse * ambient;
        let (mut base, wood) = self.face_tint(role as usize, field, p);
        if q > 0 {
            let mut style = self.params.style;
            style[2] = wood;
            base = base * texture(s, style, d)
        }
        let specular = match role {
            Role::Metal | Role::Roof | Role::Sill => 0.24,
            Role::Frame => 0.08,
            _ => 0.,
        };
        let shine = if specular > 0. && lambert > 0. && !shadow {
            rgb(self.params.power) * (n.dot((sun - d).unit()).max(0.).powi(32) * specular)
        } else {
            V::ZERO
        };
        (
            base.mulv(light + direct) + shine,
            base.mulv(light / ambient + direct) + shine,
        )
    }
}
#[derive(Clone, Copy)]
struct Surface {
    role: Role,
    field: u32,
    p: V,
    n: V,
}
fn rand2(x: i32, y: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9E3779B1) ^ (y as u32).wrapping_mul(0x85EBCA77);
    h ^= h >> 16;
    h = h.wrapping_mul(0x7feb352d);
    h ^= h >> 15;
    ((h >> 8) as f32) * (1. / 16777216.)
}
fn fade(t: f32) -> f32 {
    t * t * (3. - 2. * t)
}
fn noise(x: f32, y: f32) -> f32 {
    let i = x.floor() as i32;
    let j = y.floor() as i32;
    let u = fade(x - x.floor());
    let v = fade(y - y.floor());
    let a = rand2(i, j) * (1. - u) + rand2(i + 1, j) * u;
    let b = rand2(i, j + 1) * (1. - u) + rand2(i + 1, j + 1) * u;
    a * (1. - v) + b * v
}
fn texture(s: Surface, style: [u32; 4], d: V) -> f32 {
    let Surface {
        role,
        p: V(x, y, z),
        n,
        ..
    } = s;
    let u = if n.0.abs() > n.1.abs() { y } else { x };
    let raw = |r: f32| r - r.floor();
    let grain = |a: f32, b: f32| noise(62. * a, 7. * b);
    match role {
        Role::Ground | Role::Terrain => {
            let amount = if style[0] == 1 {
                0.
            } else if style[0] == 3 {
                0.42
            } else {
                1.18
            };
            let field = 0.29 * noise(x * 0.34, y * 0.34)
                + 0.17 * noise(x * 3.5, y * 3.5)
                + 0.54 * noise(x * 54., y * 54.);
            1. + (field - 0.5) * amount * (d.2.abs() * 12.).min(1.)
        }
        Role::Wall if style[2] != 0 => {
            let k = (u / 0.145).floor();
            let plank = if raw(u / 0.145) < 0.065 { 0.58 } else { 1. };
            plank * (0.75 + rand2(k as i32, 91) * 0.24 + grain(u, z) * 0.2)
        }
        Role::Floor => {
            let r = y / 0.18;
            let a = x / 1.76 + rand2(17, r.floor() as i32);
            let seam = if raw(a) < 0.002 || raw(r) < 0.016 {
                0.58
            } else {
                1.
            };
            seam * (0.78
                + 0.23 * rand2(a.floor() as i32, r.floor() as i32)
                + 0.23 * grain(y, x * 0.25))
        }
        Role::Timber | Role::Frame | Role::Door | Role::Stair => 0.84 + grain(u, z) * 0.3,
        Role::Wall | Role::Inside | Role::Slab => 0.971 + noise(u * 21., z * 21.) * 0.058,
        Role::Roof => {
            let row = if n.0.abs() > n.1.abs() { x } else { y };
            if style[3] == 0 || style[3] == 3 {
                let at = raw(u / 0.55);
                if at < 0.042 {
                    0.67
                } else if at < 0.084 {
                    1.24
                } else {
                    0.98 + noise(u * 4., row * 3.) * 0.045
                }
            } else {
                let r = row / 0.31;
                let c = u / 0.24 + 0.5 * r.floor();
                let joint = if raw(r) < 0.075 || raw(c) < 0.048 {
                    0.57
                } else {
                    1.
                };
                joint * (0.82 + 0.23 * rand2(c.floor() as i32, r.floor() as i32) + 0.11 * raw(r))
            }
        }
        _ => 1.,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn scene(pieces: u32) -> Model {
        let mut m = Model::default();
        for j in 0..pieces {
            let u = j as f32 * 6. / pieces as f32;
            let v = (j + 1) as f32 * 6. / pieces as f32;
            m.quad(
                [V(u, 0., 0.), V(v, 0., 0.), V(v, 0., 4.), V(u, 0., 4.)],
                Role::Wall,
                j + 3,
            )
            .unwrap();
        }
        m.quad(
            [
                V(1., -0.1, 1.),
                V(2., -0.1, 1.),
                V(2., -0.1, 2.4),
                V(1., -0.1, 2.4),
            ],
            Role::Glass,
            64,
        )
        .unwrap();
        m.quad(
            [
                V(1., -0.4, 2.4),
                V(2., -0.4, 2.4),
                V(2., 0., 2.4),
                V(1., 0., 2.4),
            ],
            Role::Metal,
            78,
        )
        .unwrap();
        m
    }
    fn image(m: &Model, r: Recipe, q: Quality, threads: usize) -> Raster {
        let stop = AtomicBool::new(false);
        let b = Tree::build(m, &stop).unwrap();
        let s = Shot::new(m, r, 192, q).unwrap();
        let count = AtomicU32::new(0);
        let pix = s.render(&b, threads, &stop, &count).unwrap();
        assert_eq!(count.load(Ordering::Relaxed), pix.h);
        pix
    }
    #[test]
    fn ortsfeste_oberflaeche_bei_geteilter_wand() {
        let a = scene(1);
        let b = scene(3);
        let mut r = Recipe::default();
        r.camera.yaw = 0.;
        r.camera.lens = Lens::Parallel;
        r.camera.pitch = 0.;
        let first = image(&a, r, Quality::Still, 1);
        let split = image(&b, r, Quality::Still, 3);
        assert!(first
            .rgba
            .iter()
            .zip(&split.rgba)
            .all(|(a, b)| a.abs_diff(*b) <= 1));
        assert_ne!(a.hash(), b.hash());
        assert_eq!(first.rgba, image(&a, r, Quality::Still, 4).rgba)
    }
    #[test]
    fn material_licht_und_bildspeicher() {
        let m = scene(1);
        let h = m.hash();
        let mut r = Recipe::default();
        let a = image(&m, r, Quality::Preview, 2);
        r.mood(Light::Sunset);
        let b = image(&m, r, Quality::Preview, 2);
        r.paint.plaster = Plaster::Wood;
        let c = image(&m, r, Quality::Preview, 2);
        let d = image(&m, r, Quality::Motion, 2);
        assert_ne!(a.rgba, b.rgba);
        assert_ne!(b.rgba, c.rgba);
        assert_ne!(c.rgba, d.rgba);
        let png = c.png().unwrap();
        let decoded = Raster::decode(&png).unwrap();
        assert_eq!(c.rgba, decoded.rgba);
        assert!(Raster::decode(&png[1..]).is_err());
        assert_eq!(m.hash(), h);
        assert_eq!(std::mem::offset_of!(Params, finishes), 448);
        assert_eq!(std::mem::offset_of!(Params, areas), 640);
        assert_eq!(std::mem::offset_of!(Params, heights), 832);
        assert_eq!(std::mem::size_of::<Params>(), 1024);
    }
    #[test]
    fn keine_ausgabe_nach_abbruch_oder_bei_fehlern() {
        let m = scene(1);
        let mut r = Recipe::default();
        let s = Shot::new(&m, r, 256, Quality::Detail).unwrap();
        let stop = AtomicBool::new(false);
        let t = Tree::build(&m, &stop).unwrap();
        stop.store(true, Ordering::Relaxed);
        assert!(s.render(&t, 4, &stop, &AtomicU32::new(0)).is_err());
        r.grade = 8.;
        assert!(Shot::new(&m, r, 64, Quality::Motion).is_err());
        r.paint.site = Site::None;
        assert!(Shot::new(&m, r, 64, Quality::Motion).is_ok());
        r.ev = f32::NAN;
        assert!(Shot::new(&m, r, 64, Quality::Motion).is_err());
    }
}
