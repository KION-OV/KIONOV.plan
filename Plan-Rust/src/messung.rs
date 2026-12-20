//! Reproduzierbarer lokaler Leistungsversuch. Keine Benutzerdaten.
//! Die Navigation misst die Erzeugung und Tessellierung eines egui-Frames auf
//! der CPU. Bildschirmausgabe, Treiber und Displaylatenz sind ausgeschlossen.
use crate::{
    app::Plan,
    detail::{self, Book},
    gebaeude::{Floor, House, Plate},
    kern::{self, Doc, Item, Kind, Op, Pt},
};
use eframe::egui::*;
use std::hint::black_box;
use std::time::Instant;
pub mod campus;

fn generate(total: usize) -> (Doc, Book) {
    let levels = if total > 10000 { 5 } else { 1 };
    let n = total / levels;
    let ring = vec![
        Pt::new(0., 0.),
        Pt::new(110., 0.),
        Pt::new(110., 110.),
        Pt::new(0., 110.),
    ];
    let mut d = Doc::default();
    let mut floors = vec![];
    for ix in 0..levels {
        let mut plan = Doc::default();
        for j in 0..n {
            let p = Pt::new(1. + (j % 100) as f64, 1. + (j / 100) as f64);
            let mut item = Item {
                id: (ix * n + j + 1) as u32,
                kind: Kind::Line,
                a: p,
                b: p + Pt::new(0.7, 0.3),
                ..Default::default()
            };
            if j < 4 {
                item.kind = Kind::Wall;
                item.a = ring[j];
                item.b = ring[(j + 1) % 4];
            } else if j % 10 == 0 {
                item.kind = Kind::Light;
                item.b = p;
            }
            plan.items.push(item);
        }
        if ix == 0 {
            std::mem::swap(&mut d, &mut plan);
        }
        floors.push(Floor {
            clear: 3.,
            plate: Plate::from_outline(ring.clone(), false),
            plan:plan.into(),
        });
    }
    let house = House {
        datum: Default::default(),
        active: 0,
        levels: floors,
        stairs: vec![],
        stair_log: vec![],
        roof: Plate::from_outline(ring, true),
    };
    house.check(&d).unwrap();
    let mut b = Book::default();
    b.meta = crate::ausgabe::Meta::project("Zeichenprobe");
    b.house = Some(house);
    b.sync(&d);
    (d, b)
}
fn measure(
    name: &str,
    runs: usize,
    mut op: impl FnMut(usize) -> Result<(), String>,
) -> serde_json::Value {
    let mut ms = Vec::<f64>::new();
    let mut failures = vec![];
    for i in 0..=runs {
        let start = Instant::now();
        match op(i) {
            Ok(()) => {
                if i > 0 {
                    ms.push(start.elapsed().as_secs_f64() * 1000.)
                }
            }
            Err(reason) => {
                failures.push(reason);
                break;
            }
        }
    }
    ms.sort_by(f64::total_cmp);
    let at = |p: f64| {
        ms.get(((ms.len() as f64 * p).ceil() as usize).saturating_sub(1))
            .map(|ms| (ms * 1000.).round() / 1000.)
    };
    serde_json::json!({"vorgang":name,"laeufe":ms.len(),"median_ms":at(0.5),"p95_ms":at(0.95),"fehler":failures})
}
pub fn run(total: usize) {
    assert!(matches!(total, 1000 | 10000 | 50000));
    let c = Context::default();
    let mut p = Plan::new(&c);
    let (d, b) = generate(total);
    let mut data = vec![];
    p.load_project(d.clone(), b.clone(), "Zeichenprobe");
    let bytes = detail::encode(&d, &b).into_bytes();
    data.push(measure("Projekt dekodieren", 20, |_| {
        let (doc, book) = detail::decode(black_box(&bytes))?;
        if doc != d || book != b {
            return Err("Wiederöffnung weicht ab.".into());
        }
        Ok(())
    }));
    data.push(measure("Fang und Treffertest", 80, |i| {
        let p = Pt::new((i % 97) as f64 + 1.04, 3.02);
        black_box(kern::snap(&d, p, 0.12, 0.1, None));
        black_box(kern::hit(&d, p, 0.12));
        Ok(())
    }));
    data.push(measure("Grundriss schwenken und tessellieren", 30, |i| {
        let out = c.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1440., 900.))),
                ..Default::default()
            },
            |ctx| {
                CentralPanel::default().show(ctx, |ui| {
                    crate::planbild::draw_layers(
                        ui.painter(),
                        &d,
                        &b,
                        pos2(12. + i as f32, 9.),
                        7.,
                        None,
                        &[],
                        None,
                    );
                });
            },
        );
        black_box(c.tessellate(out.shapes, out.pixels_per_point));
        Ok(())
    }));
    data.push(measure("Linie verschieben und zurücknehmen", 20, |_| {
        if !p.execute(&[Op::Move {
            id: 6,
            dx: 0.1,
            dy: 0.,
        }]) {
            return Err(format!("Änderung abgewiesen {:?}", p.notice));
        }
        p.history(false);
        if p.doc != d || p.book != b {
            return Err("Rücknahme weicht ab.".into());
        }
        Ok(())
    }));
    data.push(measure("IFC4 schreiben und intern prüfen", 10, |_| {
        let (s, _) = crate::ifc_check::checked(&d, &b, &b.meta)?;
        black_box(s);
        Ok(())
    }));
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Test/Leistung");
    std::fs::create_dir_all(&root).unwrap();
    let path = root.join(format!("{total}.json"));
    let results = serde_json::json!({"objekte":total,"aktive_ebene":d.items.len(),"bytes":bytes.len(),"version":env!("CARGO_PKG_VERSION"),"messungen":data});
    std::fs::write(path, serde_json::to_vec_pretty(&results).unwrap()).unwrap();
}
#[test]
fn three_classes_have_expected_size() {
    for count in [1000, 10000, 50000] {
        let (d, b) = generate(count);
        let h = b.house.as_ref().unwrap();
        assert_eq!(
            (0..h.levels.len())
                .map(|i| h.doc(&d, i).items.len())
                .sum::<usize>(),
            count
        );
    }
}
