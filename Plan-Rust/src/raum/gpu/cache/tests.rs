use super::*;
use crate::{app::Plan, wohnhaus::project};
fn original() -> (Ready, Revision) {
    let (d, b) = project().unwrap();
    let mut p = Plan::new(&egui::Context::default());
    p.show_residence(d, b);
    let sc = crate::raum::prepare(p.current(), &p.book, None, 0., true);
    let s = Ready::make(&sc, View::default()).unwrap();
    (
        s,
        Revision {
            number: 5,
            digest: "fc".repeat(32),
        },
    )
}
/// Eine alte Anzeige unabhängig vom aktuellen Schreiber herstellen.
fn legacy(src: &Ready, r: &Revision, ver: u32) -> Vec<u8> {
    // Bis Schema 3 fehlte die Objektkennung am Ende jedes Eintrags.
    fn bytes<T: Pod>(d: &mut Vec<u8>, fields: &[T], ver: u32) {
        let cut = if ver < 4 { 4 } else { 0 };
        d.extend_from_slice(&(fields.len() as u32).to_le_bytes());
        for t in fields {
            let raw = bytemuck::bytes_of(t);
            d.extend_from_slice(&raw[..raw.len() - cut])
        }
    }
    let m = &src.mesh;
    let mut data = vec![];
    let points: Vec<[f32; 3]> = src
        .frame
        .markers
        .iter()
        .map(|(p, _, _)| [p.0, p.1, p.2])
        .collect();
    push(&mut data, &points).unwrap();
    bytes(&mut data, &m.bodies, ver);
    if ver >= 5 {
        push(&mut data, &m.faces.points).unwrap();
        push(&mut data, &m.faces.indices).unwrap();
        push(&mut data, &m.faces.patches).unwrap();
    } else {
        push(&mut data, &m.faces.corners()).unwrap();
    }
    bytes(&mut data, &m.glass, ver);
    bytes(&mut data, &m.overlays, ver);
    let (covers, blocks) = m.index.packed();
    push(&mut data, &covers).unwrap();
    push(&mut data, &blocks).unwrap();
    if ver >= 3 {
        m.shared.encode(&mut data).unwrap()
    }
    let h = Header {
        schema: ver,
        revision: r.clone(),
        view: src.view,
        ranges: m.ranges.clone(),
        strokes: m.strokes_at,
        raw: data.len(),
    };
    let head = serde_json::to_vec(&h).unwrap();
    let mut file = format!("KPLVIEW{ver}").into_bytes();
    file.extend_from_slice(&(head.len() as u32).to_le_bytes());
    file.extend_from_slice(&head);
    let mut enc = ZlibEncoder::new(file, Compression::fast());
    enc.write_all(&data).unwrap();
    let mut file = enc.finish().unwrap();
    let hash = Sha256::digest(&file);
    file.extend_from_slice(&hash);
    file
}
#[test]
fn kview_zwei_und_drei_erhalten_geometrie_aber_keine_geratenen_kennungen() {
    let (a, r) = original();
    for ver in [2, 3] {
        let mut bytes = legacy(&a, &r, ver);
        let b = Ready::decode(&bytes, &r).unwrap();
        assert_eq!(a.mesh.bodies.len(), b.mesh.bodies.len());
        assert_eq!(a.mesh.glass.len(), b.mesh.glass.len());
        assert_eq!(a.mesh.overlays.len(), b.mesh.overlays.len());
        for (v, w) in a.mesh.bodies.iter().zip(&b.mesh.bodies) {
            assert_eq!(&bytemuck::bytes_of(v)[..52], &bytemuck::bytes_of(w)[..52]);
            assert_eq!(w.owner, 0);
        }
        assert!(b.mesh.glass.iter().all(|q| q.owner == 0));
        assert!(b.mesh.overlays.iter().all(|q| q.owner == 0));
        assert!(same_faces(&a, &b));
        bytes[7] = b'4';
        assert!(Ready::decode(&bytes, &r).is_none());
    }
}
fn same_faces(a: &Ready, b: &Ready) -> bool {
    let raw = |r: &Ready| bytemuck::cast_slice::<_, u8>(&r.mesh.faces.corners()).to_vec();
    raw(a) == raw(b)
}
#[test]
fn kview_vier_bis_sechs_sind_lesbar_und_gelten_als_veraltet() {
    let (a, r) = original();
    assert!(!a.outdated);
    for ver in [4, 5, 6] {
        let b = Ready::decode(&legacy(&a, &r, ver), &r).unwrap();
        assert!(b.outdated, "Schema {ver}");
        assert!(same_faces(&a, &b));
        assert_eq!(a.mesh.need(), b.mesh.need());
        assert!(b.mesh.bodies.iter().any(|q| q.owner != 0));
        // Schnittflächen fehlen den alten Dateien. Sie entstehen erst beim
        // Neuschreiben aus dem Modell.
        assert!(b.mesh.kappen.is_empty() && !a.mesh.kappen.is_empty());
    }
}
#[test]
fn kview_sieben_behaelt_wand_scheibe_und_technik_am_richtigen_ort() {
    let (a, r) = original();
    let mut file = a.encode(&r).unwrap();
    assert_eq!(&file[..8], b"KPLVIEW7");
    let b = Ready::decode(&file, &r).unwrap();
    assert!(same_faces(&a, &b));
    assert_eq!(a.mesh.faces.patches, b.mesh.faces.patches);
    assert_eq!(a.mesh.kappen.len(), b.mesh.kappen.len());
    let m = &b.mesh;
    for n in [4, 122, 127] {
        assert!(m.bodies.iter().any(|q| q.owner == n))
    }
    assert!(m.glass.iter().any(|q| q.owner == 125));
    for n in [128, 129] {
        assert!(m.overlays.iter().any(|q| q.owner == n))
    }
    let check = |x: &[u8], y: &[u8]| assert_eq!(x, y);
    check(
        bytemuck::cast_slice(&m.bodies),
        bytemuck::cast_slice(&a.mesh.bodies),
    );
    check(
        bytemuck::cast_slice(&m.glass),
        bytemuck::cast_slice(&a.mesh.glass),
    );
    check(
        bytemuck::cast_slice(&m.overlays),
        bytemuck::cast_slice(&a.mesh.overlays),
    );
    assert!(Ready::decode(
        &file,
        &Revision {
            number: 6,
            ..r.clone()
        }
    )
    .is_none());
    file[23] ^= 1;
    assert!(Ready::decode(&file, &r).is_none())
}
#[test]
fn alte_ansicht_zu_kurz_oder_zu_viele_eintraege() {
    let header = [11u8, 0, 0, 0];
    let mut stream = header.as_slice();
    assert!(owners::<Body, 13>(&mut stream, 10, 3).is_none());
    assert!(owners::<Body, 13>(&mut stream, 11, 3).is_none());
    assert!(owners::<Body, 12>(&mut stream, 11, 3).is_none());
    assert!(owners::<Glass, 8>(&mut stream, 11, 4).is_none())
}
