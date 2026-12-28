//! Temporäre CPU-Ansicht für die Kamerabewegung. Die echte Raumgeometrie
//! bleibt im Szenenmodell. Hier entfallen die Schatten, die Mehrfachabtastung,
//! Türblatt-Nuten und bei kleinem Maßstab Beschläge und schmale Profilteile.
//! Kleine Scheiben erhalten in großen Ansichten eine deckende Glasfarbe,
//! dicht liegende Technikpunkte eine einzelne farbige Rasterzelle.
//! Die Z-Prüfung arbeitet wie im Detailbild in Metern.
use super::{
    mix, Brick, Camera, Canvas, ColorImage, Deck, Kind, Pane, Rgb, Scene, Segment, DARK, V, WHITE,
};
use eframe::egui::Color32;
use rustc_hash::FxHashMap;

// Der projizierte Wert für festes y und z ist linear in x. Die beiden
// Endpunkte genügen für die exakte Einpassung bei jedem Drehwinkel.
// Einen zweiten Durchgang nutzen wir für die senkrechten Gebäudeseiten.
#[derive(Default)]
struct Extrema {
    rows: FxHashMap<(u32, u32), (f32, f32)>,
    points: Vec<V>,
}
impl Extrema {
    fn add(&mut self, v: V) {
        if self.rows.len() >= 65536 {
            self.flush();
        }
        let e = self
            .rows
            .entry((v.1.to_bits(), v.2.to_bits()))
            .or_insert((v.0, v.0));
        e.0 = e.0.min(v.0);
        e.1 = e.1.max(v.0);
    }
    fn flush(&mut self) {
        for ((y, z), (l, r)) in self.rows.drain() {
            let p = V(l, f32::from_bits(y), f32::from_bits(z));
            self.points.push(p);
            if l != r {
                self.points.push(V(r, p.1, p.2));
            }
        }
    }
    fn finish(mut self) -> Scene {
        self.flush();
        let first = std::mem::take(&mut self.points);
        for V(x, y, z) in first {
            self.add(V(y, x, z));
        }
        self.flush();
        // Camera::new bezieht Punktobjekte ohne zusätzliche Symbolränder ein.
        // Diese Stützpunkte dienen nur der Kamera und werden nie gezeichnet.
        Scene {
            markers: self
                .points
                .into_iter()
                .map(|V(y, x, z)| (V(x, y, z), Kind::Light, false))
                .collect(),
            ..Default::default()
        }
    }
}
#[derive(Clone, Copy)]
struct Bounds {
    min: V,
    max: V,
}
impl Bounds {
    fn point(p: V) -> Self {
        Self { min: p, max: p }
    }
    fn include(&mut self, p: V) {
        self.min = V(
            self.min.0.min(p.0),
            self.min.1.min(p.1),
            self.min.2.min(p.2),
        );
        self.max = V(
            self.max.0.max(p.0),
            self.max.1.max(p.1),
            self.max.2.max(p.2),
        );
    }
    fn on_screen(&self, c: &Camera, w: f32, h: f32) -> bool {
        let d = (self.max - self.min) * 0.5;
        let m = c.project(self.min + d);
        let width = (c.right.0.abs() * d.0 + c.right.1.abs() * d.1) * c.scale + 2.;
        let height =
            (c.down.0.abs() * d.0 + c.down.1.abs() * d.1 + c.down.2.abs() * d.2) * c.scale + 2.;
        m.0 >= -width && m.0 <= w + width && m.1 >= -height && m.1 <= h + height
    }
    fn slab(d: &Deck) -> Option<Self> {
        // Nur vollständig geschlossene, achsparallele Rechtecke. Bei einem
        // Treppenloch oder Rücksprung allein den Pixel-Tiefentest verwenden.
        if !d.wells.is_empty() || d.outline.len() != 4 || d.triangles.len() != 2 {
            return None;
        }
        let mut b = Self::point(d.outline[0].z(d.top));
        for j in 0..4 {
            let a = d.outline[j];
            let next = d.outline[(j + 1) % 4];
            if (a.0 == next.0) == (a.1 == next.1) {
                return None;
            }
            b.include(a.z(d.top));
        }
        let area = (b.max.0 - b.min.0) * (b.max.1 - b.min.1);
        let triangles = d
            .triangles
            .iter()
            .map(|[a, b, c]| (*b - *a).side().dot(*c - *a).abs() * 0.5)
            .sum::<f32>();
        (area > 0. && (area - triangles).abs() < area * 1e-5).then_some(b)
    }
    fn behind(&self, slab: &Self, eye: V) -> bool {
        if slab.min.2 <= self.max.2 + 0.001 || eye.2 <= 0.01 {
            return false;
        }
        // Auf die OK der potenziell verdeckenden Decke projizieren. Nur ein
        // vollständig innen liegender Block kann garantiert unsichtbar sein.
        let lo = (slab.min.2 - self.max.2) / eye.2;
        let hi = (slab.min.2 - self.min.2) / eye.2;
        let x = (eye.0 * lo, eye.0 * hi);
        let y = (eye.1 * lo, eye.1 * hi);
        self.min.0 + x.0.min(x.1) > slab.min.0 + 0.002
            && self.max.0 + x.0.max(x.1) < slab.max.0 - 0.002
            && self.min.1 + y.0.min(y.1) > slab.min.1 + 0.002
            && self.max.1 + y.0.max(y.1) < slab.max.1 - 0.002
    }
}

struct Batch {
    bounds: Bounds,
    first: usize,
    end: usize,
    slab: Option<Bounds>,
}
struct Solid {
    body: Brick,
    min_scale: f32,
    sides: [(Rgb, u8); 4],
}
fn accent(c: Rgb) -> bool {
    c[1].saturating_sub(c[0]) > 35 && c[2] > c[0]
}
fn same(a: V, b: V) -> bool {
    a.0 == b.0 && a.1 == b.1 && a.2 == b.2
}
fn straight(a: V, b: V, c: V) -> bool {
    let l = b - a;
    let r = c - b;
    l.dot(r) > 0. && l.side().dot(r).abs() <= 0.00001 * (l.len() + r.len())
}
fn combine(out: &mut Vec<Brick>, b: &Brick) {
    // Fluchtende Schichten zu einem Volumen verbinden. Bei Gehrungen mit
    // Knick, versetzten Fugen, anderen Höhen oder Auswahlgrenzen getrennt
    // bleiben. Auslassungen werden niemals mit Material überbrückt.
    if b.rise == 0. && matches!(b.color, [230, 199, 139] | [164, 180, 189] | [247, 248, 244]) {
        for a in out.iter_mut().rev().take(24) {
            if a.rise != 0. || a.top != b.top || !matches!(a.color, WHITE | [210, 223, 230]) {
                continue;
            }
            if same(a.floor[3], b.floor[0])
                && same(a.floor[2], b.floor[1])
                && straight(a.floor[0], a.floor[3], b.floor[3])
                && straight(a.floor[1], a.floor[2], b.floor[2])
            {
                a.floor[2] = b.floor[2];
                a.floor[3] = b.floor[3];
                return;
            }
        }
    }
    out.push(*b);
}
impl Solid {
    fn new(body: Brick) -> Self {
        let q = body.floor;
        let a = (q[1] - q[0]).len().max((q[3] - q[2]).len());
        let b = (q[3] - q[0]).len().max((q[2] - q[1]).len());
        let h = (body.top - q[0].2).abs().max((body.top - q[1].2).abs());
        let middle = a.min(b).max(a.max(b).min(h));
        let min_scale = if accent(body.color) || body.rise != 0. || middle >= 0.15 {
            0.
        } else {
            0.68 / middle.max(1e-6)
        };
        let sides = std::array::from_fn(|k| {
            let e = (q[(k + 1) % 4] - q[k]).z(0.);
            let n = e.side() * (-1. / e.len().max(1e-5));
            let light = n.dot(V(-0.49, 0.81, 0.));
            (
                mix(body.color, [58, 82, 106], 0.255 - light * 0.176),
                (128. + n.1.atan2(n.0) * 39.) as u8,
            )
        });
        Self {
            body,
            min_scale,
            sides,
        }
    }
    #[inline]
    fn paint(&self, img: &mut Canvas, cam: &Camera) {
        if self.min_scale > cam.scale {
            return;
        }
        let b = &self.body;
        let q = b.floor.map(|p| cam.project(p));
        let upper = if b.rise == 0. {
            let dz = b.top - b.floor[0].2;
            let dy = dz * cam.down.2 * cam.scale;
            let depth = dz * cam.eye.2;
            q.map(|p| V(p.0, p.1 + dy, p.2 + depth))
        } else {
            b.upper().map(|p| cam.project(p))
        };
        // Bei orthografischer Projektion sind die Hochkanten lotrecht
        // im Raster. Nur die zum Betrachter zeigenden Seiten zeichnen.
        for k in 0..4 {
            let n = (k + 1) % 4;
            if q[k].0 <= q[n].0 {
                continue;
            }
            let (rgb, key) = self.sides[k];
            img.face([q[k], q[n], upper[n], upper[k]], rgb, key, false);
        }
        img.face(upper, b.color, 255, false);
    }
}

pub(crate) struct Preview {
    pub(super) camera_points: Scene,
    solids: Vec<Solid>,
    batches: Vec<Batch>,
    decks: Vec<Deck>,
    pub(super) volumes: Vec<([V; 3], Rgb, u8)>,
    lines: Vec<Segment>,
    markers: Vec<(V, Kind, bool)>,
    glass: Vec<Pane>,
}
impl Preview {
    pub(super) fn new(sc: &Scene) -> Self {
        Self::prepare(sc, true)
    }
    // Der GPU-Pfad braucht nur den exakten Kamerarahmen und die Schattierung
    // freier Flächen. CPU-Detailnetze werden erst beim Umschalten aufgebaut.
    pub(super) fn projection(sc: &Scene) -> Self {
        Self::prepare(sc, false)
    }
    fn prepare(sc: &Scene, cpu: bool) -> Self {
        let mut extrema = Extrema::default();
        let mut simple = Vec::new();
        for b in &sc.bricks {
            for p in b.floor.into_iter().chain(b.upper()) {
                extrema.add(p);
            }
            if cpu {
                combine(&mut simple, b);
            }
        }
        let mut slabs = Vec::new();
        let mut decks = vec![];
        for d in &sc.decks {
            for p in &d.outline {
                extrema.add(p.z(d.low));
                extrema.add(p.z(d.top));
            }
            if !cpu {
                continue;
            }
            if let Some(s) = Bounds::slab(d) {
                slabs.push(s)
            }
            decks.push(Deck {
                outline: d.outline.clone(),
                wells: d.wells.clone(),
                triangles: d.triangles.clone(),
                low: d.low,
                joint: d.joint,
                top: d.top,
                active: d.active,
                roof: d.roof,
                footprints: Vec::new(),
                finish: d.finish.clone(),
                luft: d.luft.clone(), // BIM-11
                holz: d.holz, // BIM-04
                aufbau: d.aufbau,
            });
        }
        slabs.sort_by(|a, b| a.min.2.total_cmp(&b.min.2));
        let mut batches = Vec::new();
        let mut solids = Vec::with_capacity(simple.len());
        // Kleine, räumlich zusammenhängende Gruppen der echten Modellfolge.
        // Lange Wände und Sprünge werden an der Batchgrenze getrennt.
        let mut first = 0;
        while first < simple.len() {
            let mut bounds = Bounds::point(simple[first].floor[0]);
            let mut end = first;
            for b in simple[first..].iter().take(32) {
                let a = b.floor[0];
                if end != first
                    && (a.0 > bounds.max.0 + 4.
                        || a.0 < bounds.min.0 - 4.
                        || a.1 > bounds.max.1 + 8.
                        || a.1 < bounds.min.1 - 8.
                        || a.2 > bounds.max.2 + 0.2
                        || a.2 < bounds.min.2 - 0.2)
                {
                    break;
                }
                for p in b.floor.into_iter().chain(b.upper()) {
                    bounds.include(p);
                }
                solids.push(Solid::new(*b));
                end += 1;
            }
            let slab = slabs
                .iter()
                .find(|s| s.min.2 > bounds.max.2 + 0.001)
                .copied();
            batches.push(Batch {
                bounds,
                first,
                end,
                slab,
            });
            first = end;
        }
        drop(simple);
        let mut volumes = Vec::with_capacity(sc.volumes.len());
        // LAND-13 · Die Umgebung verändert den Bildausschnitt nicht.
        for p in sc.eigene().iter().flat_map(|(tri, _)| *tri) {
            extrema.add(p);
        }
        for &(tri, rgb) in &sc.volumes {
            let [a, b, c] = tri;
            let u = b - a;
            let v = c - a;
            let n = V(
                u.1 * v.2 - u.2 * v.1,
                u.2 * v.0 - u.0 * v.2,
                u.0 * v.1 - u.1 * v.0,
            );
            let n = n * (1. / n.len().max(1e-8));
            let shade = (0.17 - 0.2 * n.dot(V(-0.49, 0.53, 0.69))).clamp(0., 0.4);
            let key = if n.2.abs() > 0.995 {
                254
            } else {
                (128. + n.1.atan2(n.0) * 39.) as u8
            };
            let display = if matches!(rgb, WHITE | [247, 248, 244]) {
                mix(
                    rgb,
                    [58, 82, 106],
                    (1. - n.2.abs()) * (0.255 - n.dot(V(-0.49, 0.81, 0.)) * 0.176),
                )
            } else {
                mix(rgb, DARK, shade)
            };
            volumes.push((tri, display, key));
        }
        for seg in &sc.lines {
            extrema.add(seg.a);
            extrema.add(seg.b);
        }
        for &(p, _, _) in &sc.markers {
            extrema.add(p);
        }
        Self {
            camera_points: extrema.finish(),
            solids,
            batches,
            decks,
            volumes,
            lines: if cpu {
                sc.lines
                    .iter()
                    .filter(|l| l.weight >= 1.)
                    .copied()
                    .collect()
            } else {
                Vec::new()
            },
            markers: if cpu { sc.markers.clone() } else { Vec::new() },
            glass: if cpu { sc.panes.clone() } else { Vec::new() },
        }
    }
    pub(crate) fn render(
        &self,
        yaw: f32,
        pitch: f32,
        w: usize,
        h: usize,
        zoom: f32,
        pan: [f32; 2],
    ) -> ColorImage {
        if w == 0 || h == 0 {
            return ColorImage::from_rgb([w, h], &[]);
        }
        let mut cam = Camera::new(&self.camera_points, yaw, pitch, w, h);
        cam.adjust(w, h, zoom, pan);
        let mut color = Vec::with_capacity(w * h);
        for y in 0..h {
            let rgb = mix([229, 236, 241], [248, 250, 251], y as f32 / h as f32);
            color.resize(color.len() + w, rgb);
        }
        let mut img = Canvas::hintergrund(w, h, 1, &cam, color);
        for d in &self.decks {
            img.deck(d, &cam);
        }
        for g in &self.batches {
            if !g.bounds.on_screen(&cam, w as f32, h as f32)
                || g.slab.is_some_and(|s| g.bounds.behind(&s, cam.eye))
            {
                continue;
            }
            for body in &self.solids[g.first..g.end] {
                body.paint(&mut img, &cam);
            }
        }
        for &(t, rgb, key) in &self.volumes {
            let [a, b, c] = t.map(|p| cam.project(p));
            img.face([a, b, c, c], rgb, key, false);
        }
        img.edges();
        for seg in &self.lines {
            img.segment(seg, &cam);
        }
        // Bei einer Nahansicht ist die Durchsicht wichtig. Auf wenige Pixel
        // geschrumpfte Fenster in großen Ensembles brauchen keine Sortierung.
        let mut transparent = Vec::new();
        for pane in &self.glass {
            let q = pane.corners.map(|p| cam.project(p));
            if q.iter().all(|p| p.0 < 0.)
                || q.iter().all(|p| p.0 >= w as f32)
                || q.iter().all(|p| p.1 < 0.)
                || q.iter().all(|p| p.1 >= h as f32)
            {
                continue;
            }
            if self.glass.len() <= 256
                || pane.selected
                || ((q[1].0 - q[0].0) * (q[3].1 - q[0].1)).abs() >= 60.
            {
                transparent.push((q[0].2 + q[2].2, q, pane.selected));
            } else {
                img.face(q, [121, 181, 205], 0, false);
            }
        }
        transparent.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        for (_, q, picked) in transparent {
            img.face(
                q,
                if picked {
                    [30, 179, 197]
                } else {
                    [87, 162, 193]
                },
                0,
                true,
            );
        }
        let dense = self.markers.len() > 1200;
        for &(p, kind, picked) in &self.markers {
            if picked {
                continue;
            }
            let v = cam.project(p);
            if v.0 < -16. || v.0 >= w as f32 + 16. || v.1 < -16. || v.1 >= h as f32 + 16. {
                continue;
            }
            if dense && cam.scale < 14. {
                let x = v.0 as usize;
                let y = v.1 as usize;
                if v.0 >= 0. && v.1 >= 0. && x < w && y < h {
                    let i = y * w + x;
                    if v.2 >= img.depth[i] && !img.covered(i, y, p.2, &cam) {
                        img.depth[i] = v.2;
                        img.color[i] = if kind == Kind::Light {
                            [165, 85, 11]
                        } else {
                            [11, 100, 121]
                        };
                    }
                }
            } else {
                img.marker(p, kind, false, &cam, !self.decks.is_empty());
            }
        }
        for &(p, kind, picked) in &self.markers {
            if picked {
                img.marker(p, kind, true, &cam, false);
            }
        }
        ColorImage {
            size: [w, h],
            pixels: img.raster
                .color
                .into_iter()
                .map(|[r, g, b]| Color32::from_rgb(r, g, b))
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{building_scene, PETROL, STEP};
    use super::*;
    use crate::{
        gebaeude::{House, Plate},
        kern::Pt,
        treppe::Stair,
    };
    use std::f32::consts::FRAC_PI_2;
    fn col(rgb: Rgb) -> Color32 {
        Color32::from_rgb(rgb[0], rgb[1], rgb[2])
    }
    fn body(y: f32, depth: f32, rgb: Rgb) -> Brick {
        Brick {
            owner: 0,
            skin: true,
            massiv: false,
            floor: [
                V(2., y, 0.),
                V(6., y, 0.),
                V(6., y + depth, 0.),
                V(2., y + depth, 0.),
            ],
            top: 1.,
            rise: 0.,
            color: rgb,
        }
    }
    fn building() -> Scene {
        let d = crate::beispiel::haus();
        let mut h = House::new(&d).unwrap();
        h.add(&d, true).unwrap();
        h.stairs.push(Stair::sample());
        building_scene(&d, &h, Some(21), 0., false)
    }
    fn slab(hole: bool) -> Deck {
        let plate = Plate::from_outline(
            vec![
                Pt::new(0., 0.),
                Pt::new(8., 0.),
                Pt::new(8., 8.),
                Pt::new(0., 8.),
            ],
            false,
        );
        Deck::new(
            &plate,
            Pt::default(),
            3.,
            true,
            false,
            hole.then_some((Pt::new(3., 3.), Pt::new(5., 5.))).as_slice(),
        )
    }
    #[test]
    fn gpu_und_cpu_waehlen_den_identischen_bildausschnitt_ohne_doppelte_koerper() {
        let scene = building();
        let cpu = Preview::new(&scene);
        let gpu = Preview::projection(&scene);
        assert!(gpu.solids.is_empty() && gpu.batches.is_empty() && gpu.decks.is_empty());
        assert!(gpu.markers.is_empty() && gpu.lines.is_empty() && gpu.glass.is_empty());
        assert_eq!(
            cpu.camera_points.markers.len(),
            gpu.camera_points.markers.len()
        );
        assert_eq!(cpu.volumes.len(), gpu.volumes.len());
        for (yaw, pitch) in [(0.01, 0.07), (-0.74, 0.58), (2.52, 1.51)] {
            let a = Camera::new(&cpu.camera_points, yaw, pitch, 1920, 1200);
            let b = Camera::new(&gpu.camera_points, yaw, pitch, 1920, 1200);
            for (p, _, _) in &cpu.camera_points.markers {
                assert!((a.project(*p) - b.project(*p)).len() < 1e-4);
            }
        }
    }
    #[test]
    fn kamerarahmen_identisch_mit_schraegem_baukoerper_und_freien_linien() {
        let mut sc = building();
        sc.volumes
            .push(([V(-22., 9., 3.), V(-2., -17., 2.), V(-3., 14., 21.)], WHITE));
        sc.lines.push(Segment {
            owner: 0,
            a: V(24., -13., 4.),
            b: V(1., 9., 8.),
            weight: 1.6,
            color: DARK,
        });
        sc.markers.push((V(2., 30., 2.), Kind::Air, true));
        let nav = Preview::new(&sc);
        assert!(nav.camera_points.markers.len() < sc.bricks.len() * 8);
        for i in -12..=12 {
            for pitch in [0.06, 0.42, 1.15, FRAC_PI_2] {
                let yaw = i as f32 * 0.287;
                let mut a = Camera::new(&sc, yaw, pitch, 801, 477);
                let mut b = Camera::new(&nav.camera_points, yaw, pitch, 801, 477);
                for c in [&mut a, &mut b] {
                    c.adjust(801, 477, 5.25, [0.16, -0.23]);
                }
                assert_eq!([a.ox, a.oy, a.scale], [b.ox, b.oy, b.scale]);
            }
        }
    }
    #[test]
    fn verdeckung_durch_geschlossene_decke_aber_nicht_durch_treppenloch() {
        let mut sc = Scene::default();
        sc.bricks.push(body(2., 4., PETROL));
        sc.decks.push(slab(false));
        let mut closed = Preview::new(&sc);
        let batch = &closed.batches[0];
        let deck = batch.slab.unwrap();
        assert!(batch.bounds.behind(&deck, V(0., 0., 1.)));
        assert!(!batch.bounds.behind(&deck, V(0., 0.9, 0.1)));
        let top = |p: &Preview| p.render(0., FRAC_PI_2, 220, 220, 1., [0.; 2]);
        let image = top(&closed);
        assert_eq!(image[(110, 110)], col([241, 232, 212]));
        closed.batches[0].slab = None;
        assert_eq!(image.pixels, top(&closed).pixels);
        sc.decks[0] = slab(true);
        let open = Preview::new(&sc);
        assert!(open.batches[0].slab.is_none());
        assert_eq!(top(&open)[(110, 110)], col(PETROL));
        let example = building();
        let nav = Preview::new(&example);
        let view = nav.render(0., FRAC_PI_2, 640, 480, 1., [0.; 2]);
        assert!(view.pixels.contains(&col(STEP)));
    }
    #[test]
    fn tiefenpuffer_und_auswahl_unabhaengig_von_reihenfolge() {
        let mut sc = Scene::default();
        sc.bricks.push(body(2., 4., PETROL));
        let mut behind = body(2., 4., WHITE);
        behind.top = 0.6;
        sc.bricks.push(behind);
        let image = |sc: &Scene| Preview::new(sc).render(0., FRAC_PI_2, 180, 180, 1., [0.; 2]);
        let a = image(&sc);
        assert_eq!(a[(90, 90)], col(PETROL));
        sc.bricks.reverse();
        assert_eq!(a.pixels, image(&sc).pixels);
        sc.volumes.push((
            [V(2., 2., 2.), V(6., 2., 2.), V(4., 6., 2.)],
            [220, 130, 80],
        ));
        let cap = image(&sc);
        assert!(cap[(90, 90)].r() > 180);
        let c = Preview::new(&building());
        assert!(c.glass.iter().any(|g| g.selected));
    }
    #[test]
    fn materialgrenzen_vereinfachen_ohne_spalten_oder_auswahl_zu_ueberbruecken() {
        let mut solids = vec![body(0., 0.25, WHITE)];
        combine(&mut solids, &body(0.25, 0.25, [230, 199, 139]));
        combine(&mut solids, &body(0.5, 0.25, [164, 180, 189]));
        assert_eq!(solids.len(), 1);
        assert_eq!(solids[0].floor[3].1, 0.75);
        combine(&mut solids, &body(0.875, 0.125, [247, 248, 244]));
        assert_eq!(solids.len(), 2);
        combine(&mut solids, &body(0.75, 0.125, PETROL));
        assert_eq!(solids.len(), 3);
    }
    #[test]
    fn verschiebung_in_fensteranteilen_und_leere_groessen() {
        let mut sc = Scene::default();
        sc.markers.push((V(0., 0., 0.), Kind::Light, true));
        let p = Preview::new(&sc);
        let image = p.render(0., 0.6, 200, 100, 3., [0.1, -0.15]);
        assert_eq!(image[(120, 35)], col(PETROL));
        assert_ne!(image[(100, 50)], col(PETROL));
        assert!(p.render(0., 0., 0, 16, 1., [0.; 2]).pixels.is_empty());
        assert_eq!(
            Preview::new(&Scene::default())
                .render(0., 0., 1, 1, 1., [0.; 2])
                .size,
            [1, 1]
        );
    }
}
