use super::*;
use crate::{
    app::Plan,
    raum::{self, Brick},
};

pub(super) fn example() -> Scene {
    let c = egui::Context::default();
    let mut p = Plan::new(&c);
    p.sample_stair();
    raum::prepare(p.current(), &p.book, p.sel, 0.75, true)
}
#[test]
fn gpu_camera_matches_cpu_at_pan_zoom_and_extreme_pitch() {
    let sc = example();
    let fast = Preview::new(&sc);
    let radius = fast
        .camera_points
        .markers
        .iter()
        .map(|(p, _, _)| p.len())
        .fold(1_f32, f32::max);
    for (yaw, pitch, zoom, pan) in [
        (-0.65, 0.69, 1., [0.; 2]),
        (0.0, 1.52, 6., [-0.2, 0.45]),
        (1.57, 0.08, 16., [0.7, -0.5]),
    ] {
        let (w, h) = (1024, 669);
        let mut cpu = Camera::new(&sc, yaw, pitch, w, h);
        let mut gpu = Camera::new(&fast.camera_points, yaw, pitch, w, h);
        cpu.adjust(w, h, zoom, pan);
        gpu.adjust(w, h, zoom, pan);
        let u = Uniform::new(&gpu, [w, h], radius, false);
        for b in &sc.bricks {
            for p in b.floor.into_iter().chain(b.upper()) {
                let test = |row: [f32; 4]| V(row[0], row[1], row[2]).dot(p) + row[3];
                let projected = cpu.project(p);
                assert!(((test(u.right) + 1.) * w as f32 * 0.5 - projected.0).abs() < 0.01);
                assert!(((1. - test(u.up)) * h as f32 * 0.5 - projected.1).abs() < 0.01);
                assert!((0.0..1.0).contains(&test(u.depth)));
            }
        }
        assert!(u.depth[2] < 0.);
    }
}
#[test]
fn gpu_covers_stairs_openings_and_decks_and_rejects_small_buffers() {
    let sc = example();
    let fast = Preview::new(&sc);
    assert!(Mesh::new(&sc, &fast, 16).is_none());
    let m = Mesh::new(&sc, &fast, 1 << 27).unwrap();
    assert_eq!(m.bodies.len(), sc.bricks.len());
    assert_eq!(m.glass.len(), sc.panes.len());
    assert!(!m.glass.is_empty());
    assert!(sc.bricks.iter().any(|b| b.rise > 0.));
    assert!(sc.decks.iter().any(|d| d.well.is_some()));
    let mut count = 3 * sc.volumes.len();
    for d in &sc.decks {
        let luft: usize = d.luft.iter().map(|(ring, _)| ring.len()).sum();
        let edges = d.outline.len() + if d.well.is_some() { 4 } else { 0 } + luft;
        let slab = d.holz.map_or(1, |b| b.iter().filter(|b| b.1 > b.0).count());
        let top = d.finish.as_ref().map_or(d.triangles.len(), |f| f.len());
        count += 3 * top + edges * 6 * (slab + usize::from(d.trim_top() > d.joint));
    }
    assert_eq!(m.faces.indices.len(), count);
    assert!(m.overlays.len() >= sc.markers.len() + sc.lines.len());
    assert_eq!(m.ranges.last().unwrap().1 as usize, sc.bricks.len());
    assert_eq!(std::mem::size_of::<Uniform>(), 112);
    assert_eq!(std::mem::size_of::<mesh::Body>(), 56);
}
#[test]
fn gpu_render_path_can_be_disabled_and_recovers_without_device() {
    let ctx = egui::Context::default();
    let mut view = raum::Viewport::default();
    assert!(view.backend(&ctx).is_none());
    assert!(!view.gpu_active());
    view.set_cpu(true);
    assert!(view.cpu_requested());
    assert!(!view.settled());
    view.set_cpu(false);
    assert_eq!(view.gpu_uploads(), 0);
    assert_eq!(view.gpu_frames(), 0);
    assert!(view.callback(egui::Rect::ZERO).is_none());
}
#[test]
fn gpu_large_scene_keeps_selection_in_first_detail_tier() {
    let b = Brick {
        owner: 0,
        skin: false,
        massiv: false,
        floor: [
            V(0., 0., 0.),
            V(0.01, 0., 0.),
            V(0.01, 0.01, 0.),
            V(0., 0.01, 0.),
        ],
        top: 0.01,
        rise: 0.,
        color: raum::METAL,
    };
    let mut sc = Scene::default();
    sc.bricks = vec![b; 12_001];
    sc.bricks.push(Brick { color: PETROL, ..b });
    let fast = Preview::new(&sc);
    let m = Mesh::new(&sc, &fast, 1 << 26).unwrap();
    assert_eq!(m.ranges[0], (0., 1));
    assert_eq!(m.ranges.last().unwrap().1 as usize, sc.bricks.len());
}
