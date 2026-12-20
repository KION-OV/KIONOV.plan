use super::*;
use eframe::egui::Context;
use std::sync::OnceLock;
fn base() -> (Plan, Scene, Study) {
    let mut p = Plan::new(&Context::default());
    let (d, b) = crate::wohnhaus::project().unwrap();
    p.show_residence(d, b);
    let pr = Progress::default();
    let s = befund::apartment(&pr).unwrap();
    static ST: OnceLock<Study> = OnceLock::new();
    let st = ST.get_or_init(|| probe::study(&s, 0.008, &pr).unwrap());
    (p, s, st.clone())
}
#[test]
fn meterraster_grosse_koordinaten_drehung_und_massstab() {
    let (p, s, st) = base();
    let e = probe::proposal(&p, &s, &st).unwrap();
    for frame in [
        Frame::Local {
            at: [15., 8., 0.4],
            angle: 33.,
        },
        Frame::Grid {
            code: "Übung".into(),
            height: "lokal".into(),
            placement: Placement {
                grid: [38450000., 4179000., 735.4],
                local: [-40., 53., -2.],
                angle: -62.,
                scale: 0.9996,
            },
        },
    ] {
        let mut r = e.data.rooms.clone();
        let loc = if let Frame::Grid { placement, .. } = &frame {
            placement.grid
        } else {
            [0.; 3]
        };
        for q in &mut r {
            for w in &mut q.walls {
                for v in [&mut w.a, &mut w.b] {
                    v[0] += loc[0];
                    v[1] += loc[1];
                }
            }
        }
        let t = Transform::for_plan(&p.doc, &p.book, &frame, &r).unwrap();
        for f in r.iter().flat_map(|q| &q.walls) {
            let test = frame.plan([f.a[0], f.a[1], loc[2]]).unwrap();
            let at = t.map(f.a);
            assert!(at.dist(Pt::new(test[0], test[1])) < 1e-7);
            assert!(vec(f.a).dist(vec(t.inverse(at))) < 1e-7);
            assert!((loc[2] + t.z - test[2]).abs() < 1e-7);
        }
    }
}
#[test]
fn auswahl_eigene_luecke_und_nachbarwand_zusammen_pruefen() {
    let (p, s, st) = base();
    let mut e = probe::proposal(&p, &s, &st).unwrap();
    let raw = e.data.rooms[0].walls[0].gaps[0].clone();
    let v = e.make(&p).unwrap();
    let first = &v.receipt.snapshot.items[0].item;
    let q = &mut e.recipe.rooms[0];
    q.walls[0].offset = Pt::new(0.030, -0.010);
    q.walls[0].cuts[0].label = Class::Open;
    q.walls[0].cuts.push(Cut {
        label: Class::Window,
        start: raw.start,
        width: 1.55,
        height: 1.22,
        sill: 0.9,
        source: None,
        picture: None,
    });
    q.walls[1].create = false;
    q.slab = false;
    q.ceiling = false;
    e.recipe.rooms[1].keep = false;
    let new = e.make(&p).unwrap();
    let a = &new.receipt.snapshot.items;
    assert_eq!(a.len(), 9);
    assert!(a[0].item.a.dist(first.a) > 0.01);
    assert!(
        a[0].item.a.dist(
            a.iter()
                .find(|q| q.wall == 7 && q.cut.is_none())
                .unwrap()
                .item
                .b
        ) < 1e-8
    );
    assert_eq!(e.data.rooms[0].walls[0].gaps[0], raw);
    let c = Comparison::calculate(&new.receipt, &p, &e.proof, false).unwrap();
    assert!(c.lines[1].delta_mm.is_none() && c.lines[1].cut == Some(1));
    e.recipe.rooms[0].walls[0].cuts[0].label = Class::Window;
    assert!(e.make(&p).is_err(), "überlappende Öffnungen");
    assert_eq!(p.book, e.start.book);
    assert_eq!(p.doc, e.start.doc);
}
#[test]
fn fehlende_messflaeche_z_lage_fremder_beleg_und_stand_blockieren() {
    let (mut p, s, st) = base();
    let mut e = probe::proposal(&p, &s, &st).unwrap();
    let raw = &e.data.rooms[0];
    let ignored = BTreeSet::from([raw.walls[0].plane.face - 1]);
    let (new, proof) = Bundle::new(&st, &ignored, &s.record().unwrap()).unwrap();
    assert!(!new.rooms.iter().any(|r| r.closed && r.walls.len() == 8));
    assert!(new.validate(&e.proof).is_err());
    assert!(e.data.validate(&proof).is_err());
    let mut malicious = (*e.data).clone();
    malicious.rooms[0].walls[0].gaps[0].evidence[1]
        .as_mut()
        .unwrap()
        .xyz[0] += 0.01;
    assert!(malicious.validate(&e.proof).is_err());
    let old = e.recipe.transform.z;
    e.recipe.transform.z = old + 0.0201;
    assert!(e.make(&p).is_err());
    e.recipe.transform.z = old;
    assert!(e.make(&p).is_ok());
    p.title.push_str(" · Neu");
    assert!(e.make(&p).is_err());
}
#[test]
fn nicht_angekreuzte_oeffnungen_bleiben_ohne_geometrie() {
    let (p, s, st) = base();
    let r = s.record().unwrap();
    let (a, b) = Bundle::new(&st, &BTreeSet::new(), &r).unwrap();
    let mut e = Edit::from(&p, r, a, b).unwrap();
    let v = e.make(&p).unwrap();
    assert_eq!(v.held, 4);
    assert_eq!(v.receipt.snapshot.items.len(), 12);
    assert!(v
        .receipt
        .snapshot
        .items
        .iter()
        .all(|w| w.item.kind == Kind::Wall));
    e.recipe.rooms[0].walls[0].create = false;
    assert!(e.make(&p).is_err());
    e.recipe.rooms[0].slab = false;
    e.recipe.rooms[0].ceiling = false;
    assert_eq!(e.make(&p).unwrap().receipt.snapshot.items.len(), 11);
}
#[test]
fn offen_und_geneigt_bleibt_sichtbar() {
    let p = Plan::new(&Context::default());
    let pr = Progress::default();
    let s = befund::example(&pr).unwrap();
    let r = s.record().unwrap();
    let st = probe::study(&s, 0.008, &pr).unwrap();
    let (data, proof) = Bundle::new(&st, &BTreeSet::new(), &r).unwrap();
    let e = Edit::from(&p, r, data, proof).unwrap();
    let v = e.make(&p).unwrap();
    assert!(v.receipt.snapshot.plates.is_empty());
    assert_eq!(v.receipt.snapshot.items.len(), 2);
    let c = Comparison::calculate(&v.receipt, &p, &e.proof, false).unwrap();
    assert!(c.lines.iter().any(|l| l.p95_mm.is_some_and(|x| x > 50.)));
}
