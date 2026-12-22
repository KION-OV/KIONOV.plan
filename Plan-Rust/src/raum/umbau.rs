//! Gemeinsame Projektion beider Stände. Gelände bleibt ein neutraler Hintergrund.
use super::*;
use crate::{detail::Book, querschnitt::Axis};
pub(crate) const NAMES: [&str; 7] = [
    "3D",
    "Süd",
    "Ost",
    "Nord",
    "West",
    "Schnitt A–A",
    "Schnitt B–B",
];
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct View {
    pub index: usize,
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
    pub roof: bool,
    pub spread: bool,
    pub land: bool,
}
impl Default for View {
    fn default() -> Self {
        Self {
            index: 0,
            yaw: 0.68,
            pitch: 0.46,
            zoom: 1.,
            roof: true,
            spread: false,
            land: true,
        }
    }
}
type Tri = ([V; 3], u8);
fn geometry(d: &Doc, b: &Book, refpt: Pt, view: View, axis: Option<Axis>) -> Vec<Tri> {
    let mut b = b.clone();
    let land = std::mem::take(&mut b.site);
    let origin = b
        .house
        .as_ref()
        .and_then(|h| {
            h.levels
                .iter()
                .find_map(|f| f.plate.outline.first().copied())
        })
        .map(|p| Pt::new(p.x.round(), p.y.round()))
        .unwrap_or_else(|| drawing_origin(d));
    let sc = prepare(
        d,
        &b,
        None,
        if view.index == 0 && view.spread {
            2.8
        } else {
            0.
        },
        view.index != 0 || view.roof,
    );
    let mut out = vec![];
    let shift = V::from(origin - refpt);
    let (yaw, pitch) = match view.index {
        0 => (view.yaw, view.pitch),
        1..=4 => ((view.index - 1) as f32 * std::f32::consts::FRAC_PI_2, 0.),
        _ => {
            let a = axis.unwrap();
            let u = a.b - a.a;
            ((-u.y).atan2(u.x) as f32, 0.)
        }
    };
    let (s, c) = yaw.sin_cos();
    let (h, k) = pitch.sin_cos();
    let project = |v: V| {
        let V(x, y, z) = v + shift;
        let t = s * x + c * y;
        V(c * x - s * y, h * t - k * z, k * t + h * z)
    };
    let mut quad = |[a, b, c, d]: [V; 4], kind| {
        out.push(([a, b, c], kind));
        out.push(([a, c, d], kind));
    };
    for v in sc.panes {
        quad(v.corners.map(project), 2)
    }
    for brick in sc.bricks {
        let lo = brick.floor.map(project);
        let hi = brick.upper().map(project);
        quad(lo, 1);
        quad(hi, 1);
        let mut hit = vec![];
        for i in 0..4 {
            let j = (i + 1) % 4;
            quad([lo[i], lo[j], hi[j], hi[i]], 1);
            if axis.is_some() && (lo[i].2 > 0.) != (lo[j].2 > 0.) {
                let t = lo[i].2 / (lo[i].2 - lo[j].2);
                hit.push((lo[i] + (lo[j] - lo[i]) * t, hi[i] + (hi[j] - hi[i]) * t));
            }
        }
        if hit.len() == 2 {
            quad([hit[0].0, hit[1].0, hit[1].1, hit[0].1].map(|p| p.z(0.)), 3)
        }
    }
    for deck in sc.decks {
        for path in [
            Some(deck.outline.as_slice()),
            deck.well.as_ref().map(|w| w.as_slice()),
        ]
        .into_iter()
        .flatten()
        {
            for (a, b) in path.iter().zip(path.iter().cycle().skip(1)) {
                quad(
                    [a.z(deck.low), b.z(deck.low), b.z(deck.top), a.z(deck.top)].map(project),
                    1,
                );
            }
        }
        if axis.is_some() {
            for t in &deck.triangles {
                let mut cut = vec![];
                for i in 0..3 {
                    let a = t[i];
                    let b = t[(i + 1) % 3];
                    let da = project(a).2;
                    let db = project(b).2;
                    if (da > 0.) != (db > 0.) {
                        cut.push(a + (b - a) * (da / (da - db)))
                    }
                }
                if let [a, b] = cut[..] {
                    quad(
                        [a.z(deck.low), b.z(deck.low), b.z(deck.top), a.z(deck.top)]
                            .map(|p| project(p).z(0.)),
                        3,
                    )
                }
            }
        }
        for t in deck.triangles {
            for z in [deck.low, deck.top] {
                let [a, b, c] = t.map(|p| project(p.z(z)));
                quad([a, b, c, c], 1);
            }
        }
    }
    for (t, _) in sc.volumes {
        out.push((t.map(project), 1))
    }
    if view.land {
        for f in land.mesh() {
            out.push((
                f.points
                    .map(|(p, z)| project(V::from(p - origin).z(z as f32))),
                0,
            ))
        }
    }
    out
}
#[derive(Clone, Copy)]
struct Pixel(f32, u8, u8);
fn raster(
    data: Vec<Tri>,
    [w, h]: [usize; 2],
    cx: f32,
    cy: f32,
    scale: f32,
    clip: bool,
) -> Vec<Pixel> {
    let mut buf = vec![Pixel(f32::NEG_INFINITY, 0, 0); w * h];
    for (t, kind) in data {
        let [a, b, c] = t.map(|V(x, y, z)| {
            V(
                (x - cx) * scale + w as f32 * 0.5,
                (y - cy) * scale + h as f32 * 0.5,
                z,
            )
        });
        let u = b - a;
        let v = c - a;
        let area = u.0 * v.1 - v.0 * u.1;
        if area.abs() < 0.0001 {
            continue;
        }
        let dzdx = (u.2 * v.1 - v.2 * u.1) / area * scale;
        let dzdy = (v.2 * u.0 - u.2 * v.0) / area * scale;
        let tone = (110.
            + 95. * (0.8 - 0.42 * dzdx + 0.48 * dzdy) / (1. + dzdx * dzdx + dzdy * dzdy).sqrt())
            as u8;
        for y in (a.1.min(b.1).min(c.1) as usize)..(a.1.max(b.1).max(c.1).ceil() as usize).min(h) {
            for x in
                (a.0.min(b.0).min(c.0) as usize)..(a.0.max(b.0).max(c.0).ceil() as usize).min(w)
            {
                let dx = x as f32 + 0.5 - a.0;
                let dy = y as f32 + 0.5 - a.1;
                let i = (dx * v.1 - dy * v.0) / area;
                let j = (dy * u.0 - dx * u.1) / area;
                if i < -1e-5 || j < -1e-5 || i + j > 1.00001 {
                    continue;
                }
                let z = a.2 + i * u.2 + j * v.2;
                if clip && z > 0.0001 {
                    continue;
                }
                let p = &mut buf[y * w + x];
                if (kind > 0 && p.1 == 0) || ((kind == 0) == (p.1 == 0) && z > p.0) {
                    *p = Pixel(z, kind, tone)
                }
            }
        }
    }
    buf
}
pub(crate) fn draw(
    before: (&Doc, &Book),
    after: (&Doc, &Book),
    axes: [Axis; 2],
    view: View,
    size: [usize; 2],
) -> Vec<u8> {
    projected(before, after, axes, view, size).0
}
pub(crate) fn projected(
    before: (&Doc, &Book),
    after: (&Doc, &Book),
    axes: [Axis; 2],
    view: View,
    size: [usize; 2],
) -> (Vec<u8>, f32, f32) {
    let axis = view.index.checked_sub(5).map(|i| axes[i]);
    let origin = axis.map_or_else(|| drawing_origin(before.0), |a| a.a);
    let a = geometry(before.0, before.1, origin, view, axis);
    let b = geometry(after.0, after.1, origin, view, axis);
    let mut rect = eframe::egui::Rect::NOTHING;
    for (t, k) in a.iter().chain(&b) {
        if *k > 0 {
            for v in t {
                rect.extend_with(eframe::egui::pos2(v.0, v.1));
            }
        }
    }
    let [w, h] = size;
    if !rect.is_finite() {
        return (vec![255; w * h * 3], 0., 0.);
    }
    let sc =
        0.87 * view.zoom * (w as f32 / rect.width().max(1.)).min(h as f32 / rect.height().max(1.));
    let depth = |v| {
        raster(
            v,
            size,
            rect.center().x,
            rect.center().y,
            sc,
            axis.is_some(),
        )
    };
    let old = depth(a);
    let new = depth(b);
    let mut rgb = Vec::with_capacity(w * h * 3);
    for i in 0..w * h {
        let a = old[i];
        let b = new[i];
        let edge = |v: &[Pixel]| {
            [i.checked_sub(w), if i % w > 0 { Some(i - 1) } else { None }]
                .into_iter()
                .flatten()
                .any(|j| v[i].1 != v[j].1 || (v[i].0 - v[j].0).abs() > 0.09)
        };
        let color = if a.1 == 0 && b.1 == 0 {
            if b.0.is_finite() {
                let l = 195 + b.2 / 5;
                [l - 6, l, l - 4]
            } else {
                [252, 252, 251]
            }
        } else if a.1 == 0 || b.1 > 0 && b.0 > a.0 + 0.002 {
            if edge(&new) {
                [145, 12, 22]
            } else {
                [202 + b.2 / 5, 27 + b.2 / 6, 32 + b.2 / 7]
            }
        } else if b.1 == 0 || a.0 > b.0 + 0.002 {
            if edge(&old) {
                [148, 97, 0]
            } else {
                [255, 175 + a.2 / 5, 4]
            }
        } else if edge(&new) || b.1 == 3 {
            [24, 26, 29]
        } else if b.1 == 2 {
            [87, 111, 118]
        } else {
            [b.2; 3]
        };
        rgb.extend_from_slice(&color);
    }
    (rgb, h as f32 * 0.5 - rect.center().y * sc, sc)
}
