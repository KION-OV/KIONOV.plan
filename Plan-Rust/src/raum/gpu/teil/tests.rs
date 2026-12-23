use super::*;
use crate::{
    app::Plan,
    kern::{Doc, Item, Kind, Op, Pt},
    raum::{self, aenderung::Change},
};
use eframe::egui::Context;

fn skin(d: &Doc, b: &crate::detail::Book, sel: Option<u32>) -> Scene {
    raum::prepare(d, b, sel, 0.4, true)
}
fn prepare(s: &Scene) -> Mesh {
    Mesh::new(s, &Preview::projection(s), u64::MAX).unwrap()
}
fn buffers(m: &Mesh) -> [Vec<u8>; 4] {
    [
        bytemuck::cast_slice(m.bodies.as_slice()).to_vec(),
        bytemuck::cast_slice(m.shared.placed.as_slice()).to_vec(),
        bytemuck::cast_slice(m.glass.as_slice()).to_vec(),
        bytemuck::cast_slice(m.overlays.as_slice()).to_vec(),
    ]
}
fn active(p: &mut Plan, id: u32, dx: f64, dy: f64, sel: Option<u32>, shared: bool) {
    let mut scene = skin(&p.doc, &p.book, sel);
    let mut old = prepare(&scene);
    let initial = buffers(&old);
    let mut data = initial.clone();
    let map = Slots::from(&mut old);
    let upload = |m: &Packet, data: &mut [Vec<u8>; 4]| {
        for piece in &m.writes {
            let i = piece.field as usize;
            let at = piece.offset as usize;
            data[i][at..at + piece.bytes.len()].copy_from_slice(&piece.bytes)
        }
    };
    assert!(p.execute(&[Op::Move { id, dx, dy }]), "{:?}", p.notice);
    let signal = p.back.last().unwrap().scene_delta(true).unwrap();
    let change = Change::build(&scene, &p.doc, &p.book, sel, 0.4, &signal).unwrap();
    let packet = map.packet(&scene, &change, &old.shared.groups).unwrap();
    assert!(packet.size > 0 && packet.size < 4096);
    assert_eq!(
        packet.writes.iter().any(|w| w.field == Target::Instance),
        shared
    );
    assert!(packet.writes.iter().any(|w| w.field == Target::Solid));
    upload(&packet, &mut data);
    change.replace(&mut scene);
    let new = skin(&p.doc, &p.book, sel);
    let check = prepare(&new);
    let compare = buffers(&check);
    for i in 0..4 {
        if i == 1 && shared {
            let sort = |src: &[u8]| {
                let mut a = src.chunks_exact(24).map(|p| p.to_vec()).collect::<Vec<_>>();
                a.sort_unstable();
                a
            };
            assert!(sort(&data[i]) == sort(&compare[i]), "Instanzdaten");
        } else {
            assert!(data[i] == compare[i], "Kanal {i} weicht ab")
        }
    }
    assert!(buffers(&prepare(&scene)) == compare);
    let undo = p.back.last().unwrap().scene_delta(false).unwrap();
    assert!(p.apply_step(false).unwrap());
    let back = Change::build(&scene, &p.doc, &p.book, sel, 0.4, &undo).unwrap();
    let packet = map.packet(&scene, &back, &old.shared.groups).unwrap();
    upload(&packet, &mut data);
    assert!(initial == data);
}
#[test]
fn bewegte_oeffnung_und_ruecknahme_stimmen_mit_vollaufbau_ueberein() {
    let mut p = Plan::new(&Context::default());
    let (d, b) = crate::wohnhaus::project().unwrap();
    p.show_residence(d, b);
    active(&mut p, 125, 0., 0.125, Some(125), false);
    active(&mut p, 125, 0., -0.125, None, false);
    // Durchgang und Wandfuß verschieben sich gemeinsam. Ein reines Wandupdate
    // würde den alten Fußabdruck auf der Platte hinterlassen.
    let scene = skin(&p.doc, &p.book, None);
    let initial = prepare(&scene);
    let faces = |m: &Mesh| bytemuck::cast_slice::<_, u8>(&m.faces.corners()).to_vec();
    assert!(p.execute(&[Op::Move {id:13, dx:0.08, dy:0.}]));
    let delta = p.back.last().unwrap().scene_delta(true).unwrap();
    assert!(Change::build(&scene, &p.doc, &p.book, None, 0.4, &delta).is_none());
    let moved = prepare(&skin(&p.doc, &p.book, None));
    assert!(faces(&initial) != faces(&moved));
    assert!(p.apply_step(false).unwrap());
    let restored = prepare(&skin(&p.doc, &p.book, None));
    assert!(faces(&initial) == faces(&restored));
    assert!(buffers(&initial) == buffers(&restored));
}
fn multi() -> Plan {
    let mut p = Plan::new(&Context::default());
    let mut d = Doc::default();
    for k in 0..48u32 {
        let x = k as f64 * 4.5;
        let id = 2 * k + 1;
        d.items.push(Item {
            id,
            kind: Kind::Wall,
            a: Pt::new(x, 0.),
            b: Pt::new(x + 4.5, 0.),
            thick: 0.36,
            height: 3.,
            ..Default::default()
        });
        d.items.push(Item {
            back_swing: false,
            id: id + 1,
            kind: Kind::Window,
            host: id,
            a: Pt::new(x + 1.25, 0.),
            b: Pt::new(x + 3.25, 0.),
            thick: 0.36,
            height: 1.5,
            sill: 0.9,
        });
    }
    let mut book = crate::detail::Book::default();
    let h = crate::gebaeude::House::new(&crate::beispiel::haus()).unwrap();
    book.house = Some(h);
    p.load_project(d, book, "Fensterband");
    p
}
#[test]
fn einbau_verschiebt_nur_eine_lage_und_seine_wand() {
    let mut p = multi();
    active(&mut p, 76, 0.125, 0., None, true);
    active(&mut p, 76, 0.125, 0., Some(76), false)
}
#[test]
fn anderer_typ_oder_neue_teilung_bekommt_keinen_falschen_puffer() {
    let mut p = multi();
    let s = skin(&p.doc, &p.book, None);
    let mut m = prepare(&s);
    let slots = Slots::from(&mut m);
    let mut item = p.doc.items[1].clone();
    item.height += 0.1;
    assert!(p.execute(&[Op::Set { item }]));
    let delta = p.back.last().unwrap().scene_delta(true).unwrap();
    let v = Change::build(&s, &p.doc, &p.book, None, 0.4, &delta).unwrap();
    assert!(slots.packet(&s, &v, &m.shared.groups).is_none());
    p.history(false);
    let mut w = p.doc.items[1].clone();
    w.b.x -= 1.;
    assert!(p.execute(&[Op::Set { item: w }]));
    let delta = p.back.last().unwrap().scene_delta(true).unwrap();
    assert!(Change::build(&s, &p.doc, &p.book, None, 0.4, &delta).is_none());
}
#[test]
fn pufferbudget_und_doppelte_schreibvorgaenge_werden_abgewiesen() {
    let mut p = Packet::default();
    let v = Glass::zeroed();
    p.push(Target::Glass, 0, &v).unwrap();
    p.push(Target::Glass, 0, &v).unwrap();
    assert!(p.join().is_none());
    let mut p = Packet::default();
    for i in 0..(MAX_WRITE / size_of::<Glass>()) as u32 {
        p.push(Target::Glass, i, &v).unwrap()
    }
    assert!(p.push(Target::Glass, 9999, &v).is_none())
}
