//! Gezeichnete Dreiecke und Speicherbedarf vor und nach dem Zusammenlegen.
use super::*;
use crate::{
    app::Plan,
    raum::{self, mix, DARK, WHITE},
};
use eframe::egui::Context;

fn corner(x: f32, y: f32, z: f32, rgb: [u8; 4]) -> Point {
    Point { p: [x, y, z], rgb }
}
fn raw(list: &[Point]) -> &[u8] {
    bytemuck::cast_slice(list)
}
/// Bisherige Ausgabe ohne Index: drei eigene Ecken je Dreieck, Platten von
/// oben nach unten, danach die freien Körper.
fn former(sc: &Scene, fast: &Preview) -> Vec<Point> {
    let mut out = Vec::new();
    let mut tri = |t: [V; 3], rgb: Rgb| {
        let alpha = if matches!(rgb, WHITE | [247, 248, 244]) {
            0
        } else {
            255
        };
        out.extend(t.map(|v| corner(v.0, v.1, v.2, [rgb[0], rgb[1], rgb[2], alpha])));
    };
    for d in sc.decks.iter().rev() {
        if d.triangles.is_empty() || d.outline.len() < 3 {
            continue;
        }
        let (surface, concrete, trim) = if d.roof {
            ([164, 184, 194], [104, 128, 144], [71, 97, 114])
        } else if d.active {
            ([241, 232, 212], [88, 155, 167], PETROL)
        } else {
            ([232, 231, 222], [146, 166, 178], [185, 193, 192])
        };
        match &d.finish {
            Some(faces) => faces.iter().for_each(|f| tri(f.triangle, f.color(surface))),
            None => d
                .triangles
                .iter()
                .for_each(|t| tri(t.map(|p| p.z(d.top)), surface)),
        }
        let well = d.well.as_ref().map(|q| q.to_vec()).unwrap_or_default();
        let mut rings = vec![(d.outline.clone(), false), (well, true)];
        rings.extend(d.luft.iter().cloned());
        let mut bands = match d.holz {
            Some(layers) => layers.to_vec(),
            None => vec![(d.low, d.joint, concrete)],
        };
        bands.push((d.joint, d.trim_top(), trim));
        for (ring, inside) in rings {
            let n = ring.len();
            let sum: f32 = (0..n).map(|i| ring[i].side().dot(ring[(i + 1) % n])).sum();
            let sign = sum.signum() * if inside { -1. } else { 1. };
            for i in 0..n {
                let (a, b) = (ring[i], ring[(i + 1) % n]);
                let e = b - a;
                if e.len() < 0.00001 {
                    continue;
                }
                let light = (e.side() * (-sign / e.len())).dot(V(-0.49, 0.81, 0.));
                for &(lo, hi, rgb) in &bands {
                    if hi > lo {
                        let color = mix(rgb, DARK, 0.22 - light * 0.16);
                        tri([a.z(lo), b.z(lo), b.z(hi)], color);
                        tri([a.z(lo), b.z(hi), a.z(hi)], color);
                    }
                }
            }
        }
    }
    for (&(t, lit, _), &(_, plain)) in fast.volumes.iter().zip(&sc.volumes) {
        let plaster = matches!(plain, WHITE | [247, 248, 244]);
        tri(t, if plaster { plain } else { lit });
    }
    out
}
/// Bedarf der bisherigen Prüfung vor dem Zusammenfassen gleicher Bauteile.
fn former_need(sc: &Scene, corners: usize) -> u64 {
    let luft = |d: &Deck| d.luft.iter().map(|(ring, _)| ring.len()).sum::<usize>();
    let edges: usize = sc
        .decks
        .iter()
        .map(|d| d.outline.len() + if d.well.is_some() { 4 } else { 0 } + luft(d))
        .sum();
    let strokes = sc.markers.len() + sc.lines.len() + edges;
    (sc.bricks.len() * 56 + corners * 16 + sc.panes.len() * 36 + strokes * 36) as u64
}
fn compare(sc: &Scene) -> Mesh {
    let fast = Preview::projection(sc);
    let old = former(sc, &fast);
    let mesh = Mesh::within(sc, &fast, u64::MAX, u64::MAX).unwrap();
    assert!(mesh.faces.safe(u64::MAX));
    assert_eq!(mesh.faces.indices.len(), old.len());
    // Gleiche Lage, Farbe und Reihenfolge, Bit für Bit. Der vierte Farbwert
    // nennt zusätzlich den Baustoff geschlossener Körper für den Schnitt.
    let mut neu = mesh.faces.corners();
    for p in &mut neu {
        p.rgb[3] = if p.rgb[3] < 128 { 0 } else { 255 }
    }
    assert!(
        raw(&neu) == raw(&old),
        "Dreiecke weichen ab"
    );
    assert!(mesh.need().total() <= former_need(sc, old.len()));
    mesh
}

#[test]
fn haus_treppe_und_wohnhaus_zeichnen_dieselben_dreiecke() {
    compare(&super::super::tests::example());
    let (d, b) = crate::wohnhaus::project().unwrap();
    let mut p = Plan::new(&Context::default());
    p.show_residence(d, b);
    for (selected, gap, cap) in [(None, 0., true), (Some(125), 0.4, false)] {
        let sc = raum::prepare(p.current(), &p.book, selected, gap, cap);
        assert!(sc.decks.iter().any(|d| d.finish.is_some()));
        assert!(!sc.volumes.is_empty());
        let mesh = compare(&sc);
        assert!(mesh.faces.points.len() < mesh.faces.indices.len());
    }
}

// Referenzfall zum Nachrechnen. Vier Rechtecke bilden einen geschlossenen
// Randstreifen mit 8 Dreiecken. Bisher 24 Ecken zu 16 Byte = 384 Byte. Jetzt
// 8 Ecken zu 16 Byte und 24 Indizes zu 2 Byte = 176 Byte.
#[test]
fn randstreifen_teilt_seine_acht_ecken() {
    let rgb = [203, 205, 202, 255];
    let ring = [[0., 0.], [4., 0.], [4., 3.], [0., 3.]];
    let mut list = Vec::new();
    for i in 0..4 {
        let ([x, y], [u, v]) = (ring[i], ring[(i + 1) % 4]);
        let q = [(x, y, 0.), (u, v, 0.), (u, v, 0.1), (x, y, 0.1)];
        let [a, b, c, d] = q.map(|(x, y, z)| corner(x, y, z, rgb));
        list.extend([a, b, c, a, c, d]);
    }
    let faces = Faces::from_corners(&list).unwrap();
    assert_eq!(std::mem::size_of_val(list.as_slice()), 384);
    assert_eq!(faces.bytes(), [128, 48]);
    assert_eq!(
        faces.patches,
        [Patch {
            vertex: 0,
            first: 0,
            count: 24
        }]
    );
    assert!(raw(&faces.corners()) == raw(&list));
}

// Referenzfall am ganzen Weg. Eine Rechteckplatte ohne Bodenaufbau hat oben
// 2 Dreiecke und an 4 Seiten je 2 Bänder zu 2 Dreiecken, zusammen 18. Jede
// Seite hat einen eigenen Farbton. Es bleiben 4 + 4 · 2 · 4 = 36 Ecken und
// 54 Indizes, also 576 + 108 = 684 statt 54 · 16 = 864 Byte.
#[test]
fn rechteckplatte_von_hand_gerechnet() {
    let v = [V(0., 0., 0.), V(4., 0., 0.), V(4., 6., 0.), V(0., 6., 0.)];
    let mut sc = Scene::default();
    sc.decks.push(Deck {
        outline: v.to_vec(),
        well: None,
        triangles: vec![[v[0], v[1], v[2]], [v[2], v[3], v[0]]],
        low: 3.,
        joint: 3.1,
        top: 3.3,
        active: false,
        roof: true,
        footprints: vec![],
        finish: None,
        luft: Vec::new(),
        holz: None,
        aufbau: [(3.1, 3.3, [217, 190, 144]); 3],
    });
    let need = compare(&sc).need();
    assert_eq!((need.points, need.indices), (576, 108));
    assert_eq!(need.total(), 684);
}

/// Platte 4 × 6 m ohne Bodenaufbau, Rohdecke 3,00 bis 3,10, Belag bis 3,30.
fn plate(luft: Vec<(Vec<V>, bool)>, holz: Option<[(f32, f32, Rgb); 3]>) -> Deck {
    let v = square([0., 0.], [4., 6.]);
    Deck {
        triangles: vec![[v[0], v[1], v[2]], [v[2], v[3], v[0]]],
        outline: v,
        well: None,
        low: 3.,
        joint: 3.1,
        top: 3.3,
        active: false,
        roof: false,
        footprints: vec![],
        finish: None,
        luft,
        holz,
        aufbau: [(3.1, 3.3, [217, 190, 144]); 3],
    }
}
fn square([x, y]: [f32; 2], [u, v]: [f32; 2]) -> Vec<V> {
    vec![V(x, y, 0.), V(u, y, 0.), V(u, v, 0.), V(x, v, 0.)]
}
fn only(deck: Deck) -> Scene {
    let mut sc = Scene::default();
    sc.decks.push(deck);
    sc
}
/// Farbe des ersten Dreiecks, dessen Ecken alle auf y liegen und ab lo beginnen.
fn side(mesh: &Mesh, y: f32, lo: f32) -> Rgb {
    let list = mesh.faces.corners();
    let t = list
        .chunks_exact(3)
        .find(|t| t.iter().all(|q| q.p[1] == y) && t[0].p[2] == lo)
        .expect("Stirnfläche fehlt");
    [t[0].rgb[0], t[0].rgb[1], t[0].rgb[2]]
}

// Referenzfall zum Nachrechnen. Der Ring um den Luftraum hat 8 Deckdreiecke
// auf 8 Ecken. Außen und innen liegen je 4 Kanten mit 2 Bändern, das sind 16
// Rechtecke mit je 2 Dreiecken und 4 Ecken. Zusammen 40 Dreiecke, also
// 120 Indizes zu 2 Byte = 240 Byte, und 8 + 64 = 72 Ecken zu 16 Byte = 1.152.
// Die Laibung bei y = 2 zeigt nach +y zur Sonne: 0,22 - 0,81 · 0,16 = 0,0904
// Dunkelanteil. Die Außenkante bei y = 0 zeigt nach -y und erhält 0,3496.
#[test]
fn luftraum_laibung_von_hand_gerechnet() {
    let hole = square([1., 2.], [3., 4.]);
    let build = |ring: Vec<V>, active| {
        let mut d = plate(vec![(ring, true)], None);
        let (o, i) = (d.outline.clone(), hole.clone());
        d.triangles = (0..4)
            .flat_map(|k| {
                let n = (k + 1) % 4;
                [[o[k], o[n], i[n]], [o[k], i[n], i[k]]]
            })
            .collect();
        d.active = active;
        compare(&only(d))
    };
    let mesh = build(hole.clone(), false);
    let need = mesh.need();
    assert_eq!((need.points, need.indices), (1_152, 240));
    assert!(mesh.overlays.is_empty());
    assert_eq!(side(&mesh, 2., 3.), [137, 157, 169]);
    assert_eq!(side(&mesh, 0., 3.), [111, 131, 144]);
    // Der Umlaufsinn der Kontur ändert die Richtung der Laibung nicht.
    let turned = build(hole.iter().rev().copied().collect(), false);
    assert_eq!(side(&turned, 2., 3.), [137, 157, 169]);
    // Am aktiven Geschoss erhält auch der Luftraum seine vier Randlinien.
    assert_eq!(build(hole.clone(), true).overlays.len(), 8);
}

// Referenzfall zum Nachrechnen. Eine Holzbalkendecke hat an jeder der 4 Kanten
// Untersicht, Balkenlage, Beplankung und Belagsrand. Das sind 16 Rechtecke und
// 2 Deckdreiecke, zusammen 34 Dreiecke mit 102 Indizes und 4 + 64 = 68 Ecken.
// An der Kante y = 0 bleiben mit 0,3496 Dunkelanteil von [196, 150, 96]
// noch [144, 121, 91].
#[test]
fn stirnbaender_der_holzbalkendecke_von_hand_gerechnet() {
    let bands = |low: f32| {
        Some([
            (low, 3.02, [226, 224, 216]),
            (3.02, 3.08, [196, 150, 96]),
            (3.08, 3.1, [214, 182, 128]),
        ])
    };
    let mesh = compare(&only(plate(vec![], bands(3.))));
    let need = mesh.need();
    assert_eq!((need.points, need.indices), (68 * 16, 102 * 2));
    assert_eq!(side(&mesh, 0., 3.02), [144, 121, 91]);
    // Randfall ohne Untersicht: Das Band ohne Höhe entfällt an allen Kanten.
    let bare = compare(&only(plate(vec![], bands(3.02))));
    assert_eq!(bare.faces.indices.len(), 102 - 4 * 6);
}

#[test]
fn abgetrennter_plattenteil_und_doppelte_ecke_am_rand() {
    // Ein Rücksprung kann die Platte teilen. Der zweite Teil ist ein weiterer
    // Außenrand und zeigt nach außen, also an y = 8 wie die Kante y = 0.
    let mut ring = square([0., 8.], [4., 9.]);
    ring.insert(1, ring[0]);
    let mesh = compare(&only(plate(vec![(ring, false)], None)));
    assert_eq!(side(&mesh, 8., 3.), side(&mesh, 0., 3.));
    // Die Kante ohne Länge zeichnet nichts: 2 + 8 · 2 · 2 = 34 Dreiecke.
    assert_eq!(mesh.faces.indices.len(), 102);
    // Eine leere Kontur bleibt ohne Wirkung.
    let mesh = compare(&only(plate(vec![(vec![], true)], None)));
    assert_eq!(mesh.faces.indices.len(), 54);
}

/// Haus mit Luftraum und Holzbalkendecke im Obergeschoss, nur die Platten.
fn timber_and_void() -> Scene {
    use crate::teilgeschoss::{Art, Auftrag};
    let mut p = crate::teilgeschoss::plattentest::haus_ohne_decken();
    let kontur = [(0.5, 0.5), (4., 0.5), (4., 2.5), (0.5, 2.5)];
    Auftrag::Bereich {
        art: Art::Luftraum,
        ebene: 0,
        bis: None,
        kontur: kontur.map(|(x, y)| crate::kern::Pt::new(x, y)).to_vec(),
    }
    .ausfuehren(&mut p)
    .unwrap();
    p.book.house.as_mut().unwrap().levels[1]
        .plate
        .holzbalken(Some(Default::default()));
    let mut sc = raum::prepare(&p.doc, &p.book, None, 0., false);
    assert!(sc
        .decks
        .iter()
        .any(|d| !d.luft.is_empty() && d.holz.is_some()));
    compare(&sc);
    // Der Kontaktschatten unter Wänden und die Randlinien gehören nicht zu
    // den Flächen.
    for d in &mut sc.decks {
        d.footprints.clear();
        d.active = false;
    }
    Scene {
        decks: sc.decks,
        ..Scene::default()
    }
}
/// Abweichende Bildpunkte zwischen der CPU-Zeichnung der Platten und den
/// Dreiecken der GPU. Beide laufen durch denselben Tiefenpuffer.
fn differing(sc: &Scene, mesh: &Mesh, yaw: f32, pitch: f32) -> usize {
    const BACK: Rgb = [255, 0, 255];
    let (w, h) = (960, 640);
    let cam = Camera::new(sc, yaw, pitch, w, h);
    let empty = || raum::Canvas::hintergrund(w, h, 1, &cam, vec![BACK; w * h]);
    let (mut cpu, mut gpu) = (empty(), empty());
    for d in sc.decks.iter().rev() {
        cpu.deck(d, &cam);
    }
    for t in mesh.faces.corners().chunks_exact(3) {
        let q = [t[0], t[1], t[2], t[2]].map(|v| cam.project(V(v.p[0], v.p[1], v.p[2])));
        gpu.face(q, [t[0].rgb[0], t[0].rgb[1], t[0].rgb[2]], 255, false);
    }
    assert!(cpu.color.iter().filter(|c| **c != BACK).count() > w * h / 10);
    let pairs = cpu.color.iter().zip(&gpu.color);
    pairs.filter(|(a, b)| a != b).count()
}
#[test]
fn luftraum_und_holzbalkendecke_sehen_auf_cpu_und_gpu_gleich_aus() {
    let mut sc = timber_and_void();
    let mesh = compare(&sc);
    let views = [(-0.65, 0.69), (0.9, 0.4), (2.4, 1.1), (4., 0.25)];
    let same = views.map(|(yaw, pitch)| differing(&sc, &mesh, yaw, pitch));
    // Gegenprobe: Ohne Laibungen und Stirnbänder fällt der Unterschied auf.
    let (mut voids, mut layers) = (vec![], vec![]);
    for d in &mut sc.decks {
        voids.push(std::mem::take(&mut d.luft));
        layers.push(d.holz.take());
    }
    let former = compare(&sc);
    for ((d, luft), holz) in sc.decks.iter_mut().zip(voids).zip(layers) {
        (d.luft, d.holz) = (luft, holz);
    }
    let before = views.map(|(yaw, pitch)| differing(&sc, &former, yaw, pitch));
    println!("Abweichende Bildpunkte jetzt {same:?}, vorher {before:?}");
    assert!(same.iter().all(|&n| n <= 20), "{same:?}");
    assert!(before.iter().all(|&n| n > 1_000), "{before:?}");
}

#[test]
fn abschnitt_endet_vor_dem_letzten_index() {
    // 30.000 getrennte Dreiecke. In 65.536 Ecken passen 21.845 davon.
    let list: Vec<_> = (0..90_000)
        .map(|i| corner(i as f32, 1., 2., [1, 2, 3, 255]))
        .collect();
    let faces = Faces::from_corners(&list).unwrap();
    let cut = |vertex, count| Patch {
        vertex,
        first: vertex,
        count,
    };
    assert_eq!(faces.patches, [cut(0, 65_535), cut(65_535, 24_465)]);
    assert!(raw(&faces.corners()) == raw(&list));
    assert!(faces.safe(u64::MAX));
    assert!(!faces.safe(90_000 * 16 - 1));
    assert!(Faces::from_corners(&list[..4]).is_none());
    let empty = Faces::from_corners(&[]).unwrap();
    assert!(empty.safe(0) && empty.patches.is_empty());
}

#[test]
fn farbe_und_kleinste_lageabweichung_trennen_ecken() {
    let red = [200, 0, 0, 255];
    let tri = |x: f32, rgb| [[x, 0., 0.], [1., 0., 0.], [0., 1., 0.]].map(|p| Point { p, rgb });
    let mut faces = Faces::default();
    faces.tri(tri(0., red));
    faces.tri(tri(0., red));
    assert_eq!(faces.points.len(), 3);
    faces.tri(tri(f32::from_bits(1), red));
    assert_eq!(faces.points.len(), 4);
    // Putz trägt im vierten Kanal eine andere Lichtfunktion.
    faces.tri(tri(0., [200, 0, 0, 0]));
    assert_eq!(faces.points.len(), 7);
    assert_eq!(faces.indices.len(), 12);
}

#[test]
fn beschaedigte_abschnitte_werden_abgewiesen() {
    let build = || {
        let list: Vec<_> = (0..90_000)
            .map(|i| corner(i as f32, 0., 0., [9, 9, 9, 255]))
            .collect();
        Faces::from_corners(&list).unwrap()
    };
    let broken = |change: fn(&mut Faces)| {
        let mut faces = build();
        change(&mut faces);
        !faces.safe(u64::MAX)
    };
    assert!(build().safe(u64::MAX));
    assert!(broken(|f| f.patches[1].vertex += 1));
    assert!(broken(|f| f.patches[1].first += 3));
    assert!(broken(|f| f.patches[1].count -= 3));
    assert!(broken(|f| f.patches[0].count = 0));
    assert!(broken(|f| f.patches.clear()));
    assert!(broken(|f| f.patches[1].vertex = u32::MAX));
    assert!(broken(|f| f.indices[89_999] = 24_465));
    assert!(broken(|f| f.points[5].p[0] = f32::NAN));
}

#[test]
fn grenze_zaehlt_nach_dem_zusammenfassen() {
    // Ein Geschoss des Komplexmodells mit vielen gleichen Öffnungen.
    let sc = storey();
    let fast = Preview::projection(&sc);
    let mesh = compare(&sc);
    let need = mesh.need();
    assert!(mesh.shared.original_count() > 0);
    let before = former_need(&sc, mesh.faces.indices.len());
    assert!(need.total() < before);
    // Der tatsächliche Bedarf reicht genau. Ein Byte weniger führt auf die CPU.
    assert!(Mesh::within(&sc, &fast, u64::MAX, need.total()).is_some());
    assert!(Mesh::within(&sc, &fast, u64::MAX, need.total() - 1).is_none());
    // Dasselbe gilt für den größten einzelnen Puffer.
    let largest = [
        need.bodies,
        need.points,
        need.indices,
        need.overlays,
        need.glass,
    ]
    .into_iter()
    .max()
    .unwrap();
    assert!(Mesh::within(&sc, &fast, largest, u64::MAX).is_some());
    assert!(Mesh::within(&sc, &fast, largest - 1, u64::MAX).is_none());
}
fn storey() -> Scene {
    let (doc, mut book) = crate::messung::campus::complex().unwrap();
    book.house.as_mut().unwrap().levels.truncate(1);
    raum::prepare(&doc, &book, None, 0., true)
}
#[test]
fn komplex_passt_hochgerechnet_in_das_budget() {
    // 25 gleich große Geschosse. Dach und Vorlagen zählen dabei 25-mal mit,
    // die Hochrechnung liegt deshalb geringfügig über dem Bedarf.
    let need = compare(&storey()).need();
    println!("Ein Geschoss {need:?}, zusammen {} Byte", need.total());
    assert!(need.total() * 25 <= mesh::BUDGET, "{need:?}");
}
#[test]
#[ignore = "Separater Lasttest mit 500.000 Objekten"]
fn komplex_500000_bleibt_auf_der_gpu() {
    let (doc, book) = crate::messung::campus::complex().unwrap();
    let sc = raum::prepare(&doc, &book, None, 0., true);
    let fast = Preview::projection(&sc);
    let start = std::time::Instant::now();
    // 256 MiB je Puffer ist die Vorgabe von WGPU.
    let mesh = Mesh::new(&sc, &fast, 256 * 1024 * 1024).expect("Komplex auf der GPU");
    let ms = start.elapsed().as_millis();
    let before = former_need(&sc, mesh.faces.indices.len());
    println!(
        "Bisher {before} Byte, jetzt {} Byte in {ms} ms, {} Abschnitte, {:?}",
        mesh.need().total(),
        mesh.faces.patches.len(),
        mesh.need()
    );
    assert!(before > mesh::BUDGET && mesh.need().total() <= mesh::BUDGET);
    drop(mesh);
    compare(&sc);
}
