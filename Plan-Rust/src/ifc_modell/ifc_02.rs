//! Von Hand definierte IFC4-Referenzen. Keine Erzeugung durch crate::ifc.
use super::*;
use crate::ifc_check;

macro_rules! reference {
    ($name:literal) => {
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/Test/IFC-02/",
            $name,
            ".ifc"
        ))
        .as_slice()
    };
}
fn load(bytes: &[u8]) -> Result<Scene, String> {
    ifc_check::read(bytes)?;
    decode(bytes.to_vec(), &AtomicBool::new(false))
}
fn component(scene: &Scene, id: u32) -> &Body {
    scene.bodies.iter().find(|b| b.info.step == id).unwrap()
}
fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 0.00005, "{a} statt {b}")
}
fn position(body: &Body, lo: V, hi: V) {
    for (actual, expected) in body
        .bounds
        .lo
        .into_iter()
        .zip(lo)
        .chain(body.bounds.hi.into_iter().zip(hi))
    {
        close(actual, expected)
    }
}
fn volume(body: &Body) -> f64 {
    let ref_point = body.bounds.lo;
    body.tri
        .iter()
        .map(|&face| {
            let [a, b, c] = face.map(|p| sub(p, ref_point));
            dot(a, cross(b, c)) / 6.
        })
        .sum::<f64>()
        .abs()
}
fn verify_room(scene: &Scene) {
    assert_eq!(scene.bodies.len(), 7);
    assert_eq!(scene.skipped, 0);
    assert!(scene.suspect.is_none());
    assert_eq!(scene.bodies.iter().filter(|b| b.visible(0)).count(), 6);
    assert_eq!(scene.bodies.iter().filter(|b| b.visible(2)).count(), 4);
    let opening = component(scene, 27);
    assert_eq!(opening.openings, 1);
    assert!(opening.wall().is_none());
    close(volume(opening), 2.944);
    close(volume(component(scene, 37)), 3.36);
    close(volume(component(scene, 67)), 4.32);
    close(volume(component(scene, 87)), 0.1352);
    close(volume(component(scene, 97)), 56.448);
}
#[test]
fn room_in_metres() {
    let bytes = reference!("01-Raum-m");
    let inv = ifc_check::read(bytes).unwrap();
    assert!(inv.warnings.is_empty(), "{:?}", inv.warnings);
    let model = load(bytes).unwrap();
    assert_eq!(model.unit.label, "m");
    verify_room(&model);
    position(component(&model, 27), [0., 0., 0.], [6., 0.2, 2.8]);
    position(component(&model, 87), [1.4, 0.0675, 0.9], [3., 0.1325, 2.2]);
    position(component(&model, 97), [0.2, 0.2, 0.], [5.8, 3.8, 2.8]);
}
#[test]
fn millimetre_model_has_same_dimensions() {
    let model = load(reference!("02-Raum-mm")).unwrap();
    assert_eq!(model.unit.label, "mm");
    verify_room(&model);
    position(component(&model, 67), [0., 0., -0.18], [6., 4., 0.]);
    position(component(&model, 87), [1.4, 0.0675, 0.9], [3., 0.1325, 2.2]);
    let wall = component(&model, 37).wall().unwrap();
    close(wall.a.dist(wall.b), 6.);
    close(wall.thick, 0.2);
    close(wall.a.y, -3.9);
}
#[test]
fn rotated_mm_file_and_implicit_wall_axis() {
    let model = load(reference!("03-Raum-mm-gedreht")).unwrap();
    verify_room(&model);
    position(component(&model, 27), [9.88, 20., 0.], [14.8, 23.76, 2.8]);
    position(component(&model, 67), [7.6, 20., -0.18], [14.8, 26.8, 0.]);
    let wall = component(&model, 37).wall().unwrap();
    let (a, b) = if wall.a.x < wall.b.x {
        (wall.a, wall.b)
    } else {
        (wall.b, wall.a)
    };
    close(a.x, 7.66);
    close(a.y, -23.12);
    close(b.x, 12.46);
    close(b.y, -26.72);
    close(wall.thick, 0.2);
}
#[test]
fn nested_placements_apply_each_rotation_once() {
    let model = load(reference!("04-Achsen-verschachtelt")).unwrap();
    let wall = component(&model, 27);
    position(wall, [7., 5.91, 3.], [10.6, 6.09, 5.5]);
    close(volume(wall), 1.62);
}
#[test]
fn duplicate_id_stops_inventory() {
    let e = ifc_check::read(reference!("05-ID-doppelt")).unwrap_err();
    assert!(
        e.contains("Doppelte GlobalId") && e.contains("#27") && e.contains("#37"),
        "{e}"
    );
}
#[test]
fn invalid_id_stops_inventory() {
    let e = ifc_check::read(reference!("06-ID-ungueltig")).unwrap_err();
    assert!(e.contains("GlobalId") && e.contains("#27"), "{e}");
}
#[test]
fn no_body_leaves_inventory_available() {
    let bytes = reference!("07-Koerper-fehlt");
    let inv = ifc_check::read(bytes).unwrap();
    assert_eq!(inv.objects.len(), 1);
    assert!(inv.warnings.iter().any(|w| w.contains("#32")));
    let e = load(bytes).err().unwrap();
    assert!(
        e.contains("#32") && e.contains("Keine darstellbaren"),
        "{e}"
    );
}
#[test]
fn partial_model_preserves_good_body_and_names_missing_one() {
    let model = load(reference!("08-Teilmodell-mm")).unwrap();
    assert_eq!((model.bodies.len(), model.skipped), (1, 1));
    position(component(&model, 27), [0., 0., 0.], [6., 0.2, 2.8]);
    assert!(model.partial().unwrap().contains("#32"));
}
#[test]
fn unused_unit_entity_is_not_a_project_unit() {
    let bytes = reference!("09-Einheit-fehlt");
    let inv = ifc_check::read(bytes).unwrap();
    assert!(inv.warnings.iter().any(|w| w.contains("Längeneinheit")));
    assert!(load(bytes).err().unwrap().contains("Maßstab"));
}
#[test]
fn conflicting_units_block_geometry() {
    let e = load(reference!("10-Einheiten-Konflikt")).err().unwrap();
    assert!(e.contains("Mehrere Längeneinheiten"), "{e}");
}
#[test]
fn thousandfold_excess_stays_visible_and_marked() {
    let model = load(reference!("11-mm-als-m")).unwrap();
    close(component(&model, 27).bounds.size()[2], 2800.);
    assert!(model.suspect.as_ref().unwrap().contains("Maßstab"));
}
#[test]
fn thousandfold_reduction_stays_visible_and_marked() {
    let model = load(reference!("12-m-als-mm")).unwrap();
    close(component(&model, 27).bounds.size()[2], 0.0028);
    assert!(model.suspect.as_ref().unwrap().contains("Maßstab"));
}
#[test]
fn unresolved_step_reference_is_reported() {
    let e = ifc_check::read(reference!("13-Defekter-Verweis")).unwrap_err();
    assert!(e.contains("#999"), "{e}");
}
#[test]
fn axis_only_representation_is_not_a_solid() {
    let model = load(reference!("14-Inventar-Achse")).unwrap();
    assert_eq!((model.bodies.len(), model.skipped), (1, 1));
    assert!(model.partial().unwrap().contains("#37"));
}
