//! Gemeinsame fachliche Auswahl und wiederverwendbare Zeichenobjekte.
use super::*;
use crate::{
    app::Plan,
    kern::{Doc, Item, Kind, Op, Pt},
    raum::{self, Axis},
};
use eframe::egui::Context;
use std::collections::BTreeSet;

fn front() -> Plan {
    let mut p = Plan::new(&Context::default());
    let mut d = Doc::default();
    d.items.push(Item {
        id: 1,
        kind: Kind::Wall,
        a: Pt::new(0., 0.),
        b: Pt::new(81., 0.),
        thick: 0.36,
        height: 3.,
        ..Default::default()
    });
    for k in 0..32 {
        let x = 0.5 + k as f64 * 2.5;
        let door = k >= 16;
        d.items.push(Item {
            back_swing: false,
            id: k + 2,
            kind: if door { Kind::Door } else { Kind::Window },
            a: Pt::new(x, 0.),
            b: Pt::new(x + 1.5, 0.),
            host: 1,
            thick: 0.36,
            height: if door { 2.1 } else { 1.5 },
            sill: if door { 0. } else { 0.8 },
        });
    }
    p.replace(d, "Raster");
    p
}

#[test]
fn verschiedene_einbauten_selbes_netz_und_einzelne_auswahl() {
    let mut p = front();
    let scene = raum::prepare(&p.doc, &p.book, None, 0., false);
    let mut view = Camera::new(&scene, 0., 0.22, 1760, 780);
    view.adjust(1760, 780, 1., [0., 0.]);
    let (shares, mask) = Shared::classify(&scene, false, true);
    assert_eq!(shares.groups.len(), 2);
    assert_eq!(shares.placed.len(), 32);
    assert_eq!(mask.iter().filter(|x| **x).count(), shares.original_count());
    assert_eq!(
        shares.placed.iter().map(|x| x.id).collect::<BTreeSet<_>>(),
        (2..=33).collect()
    );
    for k in [0, 5, 12, 15, 16, 24, 31] {
        let point = view.project(V(1.25 + k as f32 * 2.5, 0., 1.4));
        assert_eq!(
            raum::treffer::pick(&p, &scene, &view, point.0, point.1),
            Some((0, k + 2))
        );
    }
    let old = p.doc.clone();
    let mut i = old.items.iter().find(|x| x.id == 7).unwrap().clone();
    i.b.x -= 0.075;
    assert!(p.execute(&[Op::Set { item: i }]));
    assert_eq!(
        p.doc
            .items
            .iter()
            .zip(&old.items)
            .filter(|(i, j)| i != j)
            .count(),
        1
    );
    let changed = raum::prepare(&p.doc, &p.book, Some(7), 0., false);
    let (new, _) = Shared::classify(&changed, false, true);
    assert_eq!(new.placed.len(), 31);
    assert!(!new.placed.iter().any(|q| q.id == 7));
    assert!(changed.bricks.iter().any(|b| b.color == raum::PETROL));
    let image = Mesh::new(&changed, &Preview::projection(&changed), 32 * 1024 * 1024).unwrap();
    assert_eq!(
        image.bodies.len() + image.shared.original_count(),
        changed.bricks.len()
    );
    p.history(false);
    assert_eq!(p.doc, old)
}

// Das abweichende Möbel hat eine verlängerte Platte, das Lüftungsgerät
// eine andere Verkleidung. Beide dürfen nicht in die Vorlage geraten.
fn workshop() -> Scene {
    let mut scene = Scene::default();
    for n in 0..128 {
        let device = n >= 64;
        let a = n as f32 * 0.095;
        let u = V(a.cos(), a.sin(), 0.);
        let axis = Axis {
            origin: V((n % 16) as f32 * 4., (n / 16) as f32 * 4., 0.),
            u,
            v: u.side(),
        };
        let from = scene.bricks.len() as u32;
        if device {
            axis.brick(
                &mut scene,
                [0., 1.45],
                [0., 0.62],
                [0.20, 1.56],
                if n == 115 {
                    [0, 0, 180]
                } else {
                    [115, 123, 136]
                },
            );
            for row in 0..6 {
                let z = 0.44 + row as f32 * 0.11;
                axis.brick(
                    &mut scene,
                    [0.19, 1.24],
                    [-0.03, 0.],
                    [z, z + 0.032],
                    raum::METAL,
                )
            }
        } else {
            axis.brick(
                &mut scene,
                [0., if n == 15 { 1.835 } else { 1.80 }],
                [0., 0.80],
                [0.72, 0.76],
                raum::OAK,
            );
            for x in [0.05, 1.69] {
                for y in [0.05, 0.69] {
                    axis.brick(
                        &mut scene,
                        [x, x + 0.06],
                        [y, y + 0.06],
                        [0., 0.72],
                        raum::DARK,
                    )
                }
            }
        }
        let to = scene.bricks.len() as u32;
        scene.parts.push(Part {
            id: 100 + n,
            key: if device { 200 } else { 100 },
            axis: [u.0, u.1],
            from,
            to,
        });
    }
    scene
}

#[test]
fn gekippte_achsen_objekte_und_abweichende_varianten() {
    let sc = workshop();
    let (s, m) = Shared::classify(&sc, true, true);
    assert_eq!(s.groups.len(), 2);
    assert_eq!(s.placed.len(), 126);
    assert_eq!(s.original_count(), (5 + 7) * 63);
    assert!(s.safe(1024 * 1024));
    assert!(s.bytes() * 8 < s.original_count() * 52);
    for a in &sc.parts {
        let own = matches!(a.id, 115 | 215);
        assert!(m[a.from as usize..a.to as usize].iter().all(|v| *v != own));
    }
    for g in &s.groups {
        for pl in &s.placed[g.first as usize..(g.first + g.instances) as usize] {
            let part = sc.parts.iter().find(|q| q.id == pl.id).unwrap();
            let solids = part.solid(&sc);
            let mut ids: Vec<_> = (0..solids.len()).collect();
            ids.sort_by_key(|i| mesh::bucket(&solids[*i]));
            let start = g.vertex as usize;
            for (j, &i) in ids.iter().enumerate() {
                let b = solids[i];
                let [a, b_y] = pl.axis;
                let [ox, oy, oz] = pl.xyz;
                for (k, v) in b.floor.into_iter().chain(b.upper()).enumerate() {
                    let node = s.points[start + 8 * j + k];
                    let [x, y, z] = node.p;
                    let mapped = V(ox + (a * x - b_y * y), oy + (a * y + b_y * x), oz + z);
                    assert!((mapped - v).len() < 0.000022);
                    assert_eq!(node.rgb[..3], b.color);
                }
            }
        }
    }
}

#[test]
fn gemeinsames_netz_aus_dem_vorschaustand_gegen_defekte_abgesichert() {
    let sc = workshop();
    let (mut s, _) = Shared::classify(&sc, true, true);
    let mut v = vec![];
    s.encode(&mut v).unwrap();
    let mut tail = v.as_slice();
    let t = Shared::decode(&mut tail).unwrap();
    assert!(tail.is_empty() && t.safe(1 << 24));
    let mut second = vec![];
    t.encode(&mut second).unwrap();
    assert_eq!(v, second);
    for n in [0, 1, 7, 128, v.len() / 2, v.len() - 1] {
        assert!(Shared::decode(&mut &v[..n]).is_none())
    }
    s.placed[2].axis = [f32::NAN, 0.];
    assert!(!s.safe(1 << 28));
    s.placed[2].axis = [1., 0.];
    s.groups[1].first = u32::MAX;
    assert!(!s.safe(1 << 28));
    s.groups[1].first = s.groups[0].instances;
    s.groups[1].counts[3] = 65;
    assert!(!s.safe(1 << 28));
    assert_eq!(indices().len(), MAX_PARTS as usize * mesh::INDICES.len());
    assert!(indices().iter().all(|n| (*n as u32) < MAX_PARTS * 8));
}

#[test]
fn keine_instanz_ohne_pruefbare_zuordnung() {
    let mut sc = workshop();
    let (s, m) = Shared::classify(&sc, true, false);
    assert!(s.placed.is_empty() && m.is_empty());
    sc.parts[1].from = 0;
    let (s, m) = Shared::classify(&sc, true, true);
    assert!(s.placed.is_empty() && m.is_empty());
    sc.parts.truncate(1);
    let (s, _) = Shared::classify(&sc, false, true);
    assert!(s.placed.is_empty());
}
