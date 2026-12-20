//! Orthografische Vorschau aus dem gleichen Dreiecksnetz wie die Modellansicht.
use super::Piece;
use image::{Rgba, RgbaImage};

pub(super) fn render(
    piece: &Piece,
    opened: Option<usize>,
    yaw: f32,
    pitch: f32,
    w: u32,
    h: u32,
) -> RgbaImage {
    let mut f = piece.clone();
    f.centre = Default::default();
    f.angle = 0.;
    f.offset = 0.;
    let (s, c) = yaw.sin_cos();
    let (a, b) = pitch.sin_cos();
    let mut min = [f32::INFINITY; 2];
    let mut max = [f32::NEG_INFINITY; 2];
    let faces = f
        .asset_mesh(0., opened)
        .into_iter()
        .map(|tri| {
            let p = tri.points.map(|(p, z)| {
                let (x, y, z) = (p.x as f32, p.y as f32, z as f32);
                let d = s * x + c * y;
                let v = [c * x - s * y, a * d - b * z, b * d + a * z];
                for i in 0..2 {
                    min[i] = min[i].min(v[i]);
                    max[i] = max[i].max(v[i]);
                }
                v
            });
            (p, tri.color)
        })
        .collect::<Vec<_>>();
    let (width, height) = (w as f32, h as f32);
    let scale = (width * 0.91 / (max[0] - min[0])).min(height * 0.84 / (max[1] - min[1]));
    let cx = (width - (max[0] + min[0]) * scale) * 0.5;
    let cy = (height - (max[1] + min[1]) * scale) * 0.5;
    let mut img = RgbaImage::from_pixel(w, h, Rgba([245, 247, 247, 255]));
    let mut zbuf = vec![f32::NEG_INFINITY; (w * h) as usize];
    let rx = (max[0] - min[0]) * scale * 0.54;
    let ry = height * 0.115;
    let ground = cy + max[1] * scale - ry * 0.52;
    for y in ((ground - ry).max(0.) as u32)..h.min((ground + ry) as u32) {
        let dy = ((y as f32 - ground) / ry).powi(2);
        for x in 0..w {
            let q = (1. - dy - ((x as f32 - width * 0.5) / rx).powi(2)).max(0.);
            let shade = (29. * q * q) as u8;
            img.put_pixel(x, y, Rgba([245 - shade, 247 - shade, 247 - shade, 255]));
        }
    }
    for (tri, color) in faces {
        let [p, q, r] = tri.map(|[x, y, z]| [cx + x * scale, cy + y * scale, z * scale]);
        let [dx, dy, dz] = std::array::from_fn(|i| q[i] - p[i]);
        let [ux, uy, uz] = std::array::from_fn(|i| r[i] - p[i]);
        let det = dx * uy - dy * ux;
        if det.abs() < 1e-5 {
            continue;
        }
        let (nx, ny) = (dy * uz - dz * uy, dz * ux - dx * uz);
        let sun = (-0.46 * nx - 0.77 * ny + 0.43 * det) / (nx * nx + ny * ny + det * det).sqrt();
        let k = 0.76 + 0.33 * sun;
        let [red, green, blue] = color.map(|c| (c as f32 * k) as u8);
        let rgb = Rgba([red, green, blue, 255]);
        let range = |i: usize, limit: u32| {
            let lo = p[i].min(q[i]).min(r[i]);
            let hi = p[i].max(q[i]).max(r[i]);
            (lo as u32)..limit.min(hi.ceil() as u32)
        };
        for y in range(1, h) {
            let j = y as f32 + 0.5 - p[1];
            for x in range(0, w) {
                let i = x as f32 + 0.5 - p[0];
                let t = (i * uy - j * ux) / det;
                let u = (j * dx - i * dy) / det;
                if t >= -1e-5 && u >= -1e-5 && t + u <= 1.00001 {
                    let z = p[2] + t * dz + u * uz;
                    let dest = &mut zbuf[(y * w + x) as usize];
                    if z > *dest {
                        *dest = z;
                        img.put_pixel(x, y, rgb);
                    }
                }
            }
        }
    }
    // Kurze Kontaktschatten in den Fugen.
    let radius = (h / 80).clamp(1, 6);
    for y in radius..h - radius {
        for x in radius..w - radius {
            let i = (y * w + x) as usize;
            let z = zbuf[i];
            if !z.is_finite() {
                continue;
            }
            let mut k = 1.;
            for step in [radius, radius * w, radius * (w - 1), radius * (w + 1)] {
                for j in [i - step as usize, i + step as usize] {
                    let d = zbuf[j] - z;
                    if d > radius as f32 * 1.6 && d < height * 0.26 {
                        k -= 0.045;
                    }
                }
            }
            if k < 1. {
                for c in &mut img.get_pixel_mut(x, y).0[..3] {
                    *c = (*c as f32 * k) as u8;
                }
            }
        }
    }
    img
}
