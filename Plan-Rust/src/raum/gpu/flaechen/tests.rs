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
        let well = d.well.as_ref().map(|q| q.as_slice()).unwrap_or_default();
        for (ring, inside) in [(d.outline.as_slice(), false), (well, true)] {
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
                for (lo, hi, rgb) in [(d.low, d.joint, concrete), (d.joint, d.trim_top(), trim)] {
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
    let edges: usize = sc
        .decks
        .iter()
        .map(|d| d.outline.len() + if d.well.is_some() { 4 } else { 0 })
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
    // Gleiche Lage, Farbe und Reihenfolge, Bit für Bit.
    assert!(
        raw(&mesh.faces.corners()) == raw(&old),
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
    });
    let need = compare(&sc).need();
    assert_eq!((need.points, need.indices), (576, 108));
    assert_eq!(need.total(), 684);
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
