use super::*;
use crate::detail::Book;
use eframe::egui::{Context, LayerId, RawInput};
fn shape(id: u32, kind: Kind, a: [f64; 2], b: [f64; 2]) -> Item {
    Item {
        id,
        kind,
        a: Pt::new(a[0], a[1]),
        b: Pt::new(b[0], b[1]),
        thick: 0.36,
        ..Default::default()
    }
}
fn clip() -> Rect {
    Rect::from_min_max(pos2(0., 0.), pos2(200., 160.))
}
fn frame(c: &Context, mut draw: impl FnMut(&Painter)) -> Vec<Shape> {
    let out = c.run(
        RawInput {
            screen_rect: Some(clip()),
            ..Default::default()
        },
        |ctx| {
            let p = ctx
                .layer_painter(LayerId::background())
                .with_clip_rect(clip());
            draw(&p)
        },
    );
    out.shapes.into_iter().map(|s| s.shape).collect()
}
#[test]
fn innenflaeche_trotz_vier_achsen_ausserhalb_des_ausschnitts() {
    let mut d = Doc::default();
    let pts = [[-8., -4.], [12., -4.], [12., 8.], [-8., 8.]];
    for j in 0..4 {
        d.items
            .push(shape(j as u32 + 1, Kind::Wall, pts[j], pts[(j + 1) % 4]));
    }
    let c = Context::default();
    let out = frame(&c, |p| {
        draw_layers(p, &d, &Book::default(), Pos2::ZERO, 100., None, &[], None);
    });
    assert_eq!(out.len(), 1);
    let Shape::Mesh(m) = &out[0] else {
        panic!("fehlende Innenfläche")
    };
    assert_eq!(m.indices.len(), 6);
    assert!(m.vertices.iter().all(|v| v.color == WHITE));
    for q in [[-800., 0.], [1200., 0.], [1200., 160.], [-800., 160.]] {
        assert!(m.vertices.iter().any(|v| v.pos == pos2(q[0], q[1])));
    }
    d.items.pop();
    let out = frame(&c, |p| {
        draw_layers(p, &d, &Book::default(), Pos2::ZERO, 100., None, &[], None);
    });
    assert!(out.is_empty());
}
#[test]
fn anschlag_bemassung_und_lichtschein_ueber_den_ausschnittrand() {
    let c = Context::default();
    let items = vec![
        shape(1, Kind::Door, [0.25, -0.65], [1.35, -0.65]),
        shape(2, Kind::Light, [-0.14, 0.72], [-0.14, 0.72]),
        shape(3, Kind::Dim, [0.3, 1.66], [1.7, 1.66]),
        shape(4, Kind::Circle, [2.35, 1.1], [2.95, 1.1]),
    ];
    let d = Doc { items };
    let out = frame(&c, |p| draw(p, &d, Pos2::ZERO, 100., None, &[2], None));
    assert!(out
        .iter()
        .any(|s| matches!(s,Shape::Text(t) if t.galley.text()=="1,40 m")));
    assert!(out
        .iter()
        .any(|s| matches!(s,Shape::Circle(q) if q.center.x<0. && q.center.x+q.radius>0.)));
    assert!(out
        .iter()
        .any(|s| matches!(s,Shape::Circle(q) if q.center.x>200. && q.center.x-q.radius<200.)));
    assert!(out.iter().any(|s|matches!(s,Shape::Path(q) if q.points.len()>=16&&q.points.iter().any(|pt|clip().contains(*pt)))));
}
#[test]
fn schichten_und_knoten_nur_bei_waenden_oeffnungen_und_vorgaben_erneuern() {
    let c = Context::default();
    let mut d = crate::beispiel::haus();
    let mut b = Book::default();
    let p = c.layer_painter(LayerId::background());
    let a = Model::get(&p, &d, Some(&b));
    d.items.reverse();
    assert!(!a.matches(&d, Some(&b)));
    d.items.reverse();
    let light = d.items.iter_mut().find(|i| i.kind == Kind::Light).unwrap();
    light.a.x += 0.1;
    light.b = light.a;
    b.meta.author = "Test".into();
    let same = Model::get(&p, &d, Some(&b));
    assert!(Arc::ptr_eq(&a, &same));
    d.items.iter_mut().find(|i| i.id == 21).unwrap().sill += 0.03;
    let edited = Model::get(&p, &d, Some(&b));
    assert!(!Arc::ptr_eq(&a, &edited));
    b.windows.insert(
        21,
        crate::detail::Spec {
            recess: 105.,
            ..Default::default()
        },
    );
    let changed = Model::get(&p, &d, Some(&b));
    assert_ne!(
        edited.layers[&5].rahmen[&21].mitte,
        changed.layers[&5].rahmen[&21].mitte
    );
    b.walls.insert(5, crate::detail::Spec::default());
    assert!(!changed.matches(&d, Some(&b)));
    let updated = Model::get(&p, &d, Some(&b));
    b.house = Some(crate::gebaeude::House::new(&d).unwrap());
    assert!(updated.matches(&d, Some(&b)));
    d.items[4].thick += 0.01;
    assert!(!updated.matches(&d, Some(&b)));
    assert!(!updated.matches(&d, None));
    let full = crate::schichten::modell(&d, &b);
    let current = Model::get(&p, &d, Some(&b));
    for (id, w) in full {
        let expected: Vec<_> = w
            .teile
            .iter()
            .filter(|t| t.im_plan)
            .map(|t| (t.lage, t.polygon))
            .collect();
        let actual: Vec<_> = current.layers[&id]
            .teile
            .iter()
            .map(|t| (t.lage, t.polygon))
            .collect();
        assert_eq!(actual, expected);
    }
}
#[test]
fn ebene_stil_dokumentreihenfolge_und_griffe_bleiben_stabil() {
    let c = Context::default();
    let mut d = Doc::default();
    for x in 1..=7 {
        d.items.push(shape(
            x,
            if x == 4 { Kind::Circle } else { Kind::Line },
            [x as f64, 1.],
            [x as f64, 2.],
        ));
    }
    d.items.insert(0, shape(8, Kind::Air, [4., 4.], [4., 4.]));
    let out = frame(&c, |p| {
        draw(p, &d, Pos2::ZERO, 20., Some(1), &[3, 5], Some(2))
    });
    let expected = frame(&c, |p| {
        let view = View {
            origin: Pos2::ZERO,
            scale: 20.,
        };
        let order = [
            (4, Style::Plain),
            (6, Style::Plain),
            (7, Style::Plain),
            (2, Style::Hover),
            (3, Style::Changed),
            (5, Style::Changed),
            (1, Style::Selected),
            (0, Style::Plain),
        ];
        for (ix, s) in order {
            element(p, view, &d.items[ix], 3.6, s, &mut Vec::new());
        }
        handle(p, view.pos(d.items[1].a));
        handle(p, view.pos(d.items[1].b));
    });
    assert_eq!(out, expected);
}

#[test]
fn ein_fenster_von_hundert_und_viele_ausserhalb_liegende_installationen() {
    let c = Context::default();
    let b = Book::default();
    let mut d = Doc {
        items: vec![shape(1, Kind::Wall, [0., 0.8], [200., 0.8])],
    };
    for j in 0..100 {
        let x = 2. * j as f64;
        let mut window = shape(j + 2, Kind::Window, [x + 0.5, 0.8], [x + 1.5, 0.8]);
        window.host = 1;
        window.sill = 0.9;
        window.height = 1.5;
        d.items.push(window);
    }
    let origin = pos2(-10_000., 0.);
    let render = |d: &Doc| {
        frame(&c, |p| {
            draw_layers(p, d, &b, origin, 100., Some(52), &[1], Some(51));
        })
    };
    let expected = render(&d);
    // Aus dem Ausschnitt sollen weder 99 Fenster noch Hunderte von
    // Leibungs- und Wandpolygonen an die Tessellierung gelangen.
    assert!(expected.len() < 65, "{} Zeichenobjekte", expected.len());
    assert!(expected
        .iter()
        .any(|s| matches!(s,Shape::Circle(q) if q.center==pos2(50.,80.)&&q.radius==6.)));
    assert!(expected
        .iter()
        .any(|s| matches!(s,Shape::Circle(q) if q.center==pos2(150.,80.)&&q.radius==6.)));
    for i in 0..500 {
        let pos = [i as f64 * 0.25, 4.];
        d.items.push(shape(
            i + 102,
            if i % 2 == 0 { Kind::Air } else { Kind::Light },
            pos,
            pos,
        ));
    }
    assert_eq!(expected, render(&d));
    let moved = frame(&c, |p| {
        draw_layers(
            p,
            &d,
            &b,
            pos2(-10_200., 0.),
            100.,
            Some(53),
            &[1],
            Some(52),
        );
    });
    assert_eq!(expected, moved);
}
