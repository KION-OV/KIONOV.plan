use super::*;
use eframe::egui::{vec2, Context, Pos2, RawInput, Rect, Shape};
fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-8, "{a} ≠ {b}");
}

#[test]
fn breaklines_are_constrained_and_reproducible_at_every_control() {
    let site = Site::sample();
    site.validate().unwrap();
    let t = site.land.unwrap();
    let tris = t.triangulate().unwrap();
    assert_eq!(tris.len(), 18);
    near(platte::flaeche(&t.plot()), 480.);
    assert!(t.terrain_area(&tris) > 480.);
    for n in &t.points {
        near(t.height(&tris, n.p).unwrap(), n.z);
    }
    for (a, b) in [(4, 5), (5, 6), (6, 7), (2, 6), (6, 10), (10, 14)] {
        assert!(tris.iter().any(|tri| tri.contains(&a) && tri.contains(&b)));
        let p = &t.points[a];
        let q = &t.points[b];
        near(
            t.height(&tris, (p.p + q.p) * 0.5).unwrap(),
            (p.z + q.z) * 0.5,
        );
    }
    let restored = Terrain::parse(&t.csv(), t.source.clone()).unwrap();
    assert_eq!(restored, t);
    assert_eq!(restored.triangulate().unwrap(), tris);
}
#[test]
fn crossing_without_point_fails_and_concave_plot_is_clipped() {
    let points = "P;A;0;0;0,2\nP;B;5;0;0,5\nP;C;5;4;1\nP;D;0;4;0\n";
    assert!(Terrain::parse(&format!("{points}B;A;C\nB;B;D\nG;A;B;C;D"), "x.csv".into()).is_err());
    let t = Terrain::parse(&format!("{points}P;I;2;2;0,4\nG;A;B;C;I;D"), "x.csv".into()).unwrap();
    let tin = t.triangulate().unwrap();
    near(platte::flaeche(&t.plot()), 15.);
    assert!(t.height(&tin, Pt::new(2., 3.8)).is_none());
    assert!(!terrain::enclosed(
        &[
            Pt::new(0.1, 0.2),
            Pt::new(4.9, 0.2),
            Pt::new(4.9, 3.8),
            Pt::new(0.1, 3.8)
        ],
        &t.plot()
    ));
    assert!(Terrain::parse(
        &format!("{points}P;E;0;0;2\nG;A;B;C;D"),
        "doppelt.csv".into()
    )
    .is_err());
}
#[test]
fn selected_variant_alone_generates_real_floors_and_undo() {
    let c = Context::default();
    let mut p = Plan::new(&c);
    p.replace(Doc::default(), "Hofwiese");
    let mut e = Editor::start(&p.doc, &p.book);
    e.draft = Site::sample();
    let areas = e
        .draft
        .variants
        .iter()
        .map(Variant::area)
        .collect::<Vec<_>>();
    assert_eq!(areas, vec![192., 189., 154.]);
    e.draft.selected = 1;
    e.apply(&mut p).unwrap();
    assert!(p.book.house.is_none() && p.doc.items.is_empty());
    let mut e = Editor::start(&p.doc, &p.book);
    e.generate = true;
    e.apply(&mut p).unwrap();
    let h = p.book.house.as_ref().unwrap();
    assert_eq!(h.levels.len(), 3);
    for (n, f) in h.levels.iter().enumerate() {
        near(platte::flaeche(&f.plate.outline), 63.);
        near(h.z(n), 3.1 * n as f64);
        assert_eq!(h.doc(&p.doc, n).items.len(), 4);
    }
    let saved = crate::detail::encode(&p.doc, &p.book);
    let (_d, b) = crate::detail::decode(saved.as_bytes()).unwrap();
    assert_eq!(b.site, p.book.site);
    assert!(!b.site.mesh().is_empty());
    p.history(false);
    assert!(p.book.house.is_none() && p.doc.items.is_empty());
    assert_eq!(p.book.site.variants.len(), 3);
    p.history(true);
    assert_eq!(p.book.house.unwrap().levels.len(), 3);
}
#[test]
fn existing_project_rejects_overlaps_and_stores_a_separate_wing() {
    let mut p = Plan::new(&Context::default());
    p.sample_house();
    let original = (p.doc.clone(), p.book.clone());
    let mut e = Editor::start(&p.doc, &p.book);
    e.draft = Site::sample();
    e.generate = true;
    assert!(e.apply(&mut p).is_err());
    assert_eq!(original, (p.doc.clone(), p.book.clone()));
    let v = &mut e.draft.variants[0];
    v.p = Pt::new(13., 2.);
    v.width = 4.;
    v.depth = 5.;
    e.apply(&mut p).unwrap();
    assert_eq!(original.0, p.doc);
    assert_eq!(original.1.house, p.book.house);
    assert_eq!(p.book.volumes.bodies.len(), 2);
    near(p.book.volumes.bodies[0].net(), 20.);
    near(p.book.volumes.bodies[1].z(&p.book), 3.15);
}
#[test]
fn obj_roundtrip_and_external_edit_retain_three_controls_orientation_and_z() {
    let mut roof = Free::sample();
    roof.meta.matrix = [
        [0., 1., 0., 13.],
        [1., 0., 0., -4.],
        [0., 0., 1., 0.35],
        [0., 0., 0., 1.],
    ];
    roof.meta.unit = "mm".into();
    for p in &mut roof.nodes {
        for x in p {
            *x *= 1000.;
        }
    }
    let text = roof.obj().unwrap();
    assert_eq!(Free::parse(&text, "sample.obj", None).unwrap(), roof);
    let p = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!(".test-{}.obj", crate::baukoerper::uid()));
    dialog::write_local(&p, &text).unwrap();
    let loaded = dialog::read_local(&p).unwrap();
    std::fs::remove_file(&p).unwrap();
    assert_eq!(text, loaded);
    let mut after = roof.clone();
    after.nodes[5][2] += 125.;
    let edited = after
        .obj()
        .unwrap()
        .lines()
        .filter(|s| !s.starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n");
    dialog::write_local(&p, &edited).unwrap();
    let b = Book::default();
    let mut e = Editor::start(&Doc::default(), &b);
    e.free = true;
    e.draft.free = Some(roof.clone());
    let result = e.load(&p, true);
    std::fs::remove_file(&p).unwrap();
    result.unwrap();
    let updated = e.draft.free.unwrap();
    assert_eq!(updated.meta.source, roof.meta.source);
    assert_eq!(updated.meta.unit, "mm");
    assert_eq!(updated.meta.matrix, roof.meta.matrix);
    assert_eq!(updated.meta.version, 2);
    let controls = |m: &Free| [m.world(0), m.world(1), m.world(2)];
    let [a, b, c] = controls(&updated);
    assert_eq!([a, b, c], controls(&roof));
    near(a[0], 13.);
    near(a[1], -4.);
    near(a[2], 3.35);
    near(b[1], 5.);
    near(c[0], 10.);
    near(c[2], 5.95);
    assert!(normal(a, b, c)[2] > 0.);
    near(updated.world(5)[2] - roof.world(5)[2], 0.125);
    assert_eq!(updated.volume(), None);
}
#[test]
fn blender_ausgabe_und_rueckweg_durch_den_editor() {
    let Ok(mode) = std::env::var("KIONOV_BLENDER_PROBE") else {
        return;
    };
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Test/Blender");
    let source = dir.join("Pultdach-Nord.obj");
    let roof = Free::sample();
    if mode == "export" {
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(source, roof.obj().unwrap()).unwrap();
        return;
    }
    assert_eq!(mode, "import");
    let text = dialog::read_local(&source).unwrap();
    assert_eq!(text, roof.obj().unwrap());
    let mut editor = Editor::start(&Doc::default(), &Book::default());
    editor.free = true;
    editor.draft.free = Some(roof.clone());
    editor
        .load(&dir.join("Pultdach-Nord-Blender.obj"), true)
        .unwrap();
    let next = editor.draft.free.unwrap();
    assert_eq!(next.meta.source, roof.meta.source);
    assert_eq!(next.meta.unit, "m");
    assert_eq!(next.meta.matrix, roof.meta.matrix);
    assert_eq!(next.meta.version, 2);
    assert_eq!(next.nodes.len(), roof.nodes.len());
    let mut max_error = 0_f64;
    let mut rows = String::new();
    for i in 0..roof.nodes.len() {
        let mut target = roof.world(i);
        if i == 5 {
            target[2] += 0.125;
        }
        let got = next.world(i);
        for axis in 0..3 {
            let err = (target[axis] - got[axis]).abs();
            assert!(
                err <= 1e-6,
                "Punkt {}, Achse {axis}, Differenz {err} m",
                i + 1
            );
            max_error = max_error.max(err);
        }
        rows.push_str(&format!(
            "P{} · Soll {target:?} · Rückgabe {got:?}\n",
            i + 1
        ));
    }
    let oriented = |mesh: &Free| {
        let mut faces = mesh.triangles.clone();
        for f in &mut faces {
            while f[0] > f[1].min(f[2]) {
                f.rotate_left(1);
            }
        }
        faces.sort();
        faces
    };
    assert_eq!(oriented(&next), oriented(&roof));
    assert!(normal(next.world(0), next.world(1), next.world(2))[2] > 0.);
    assert!(next.volume().is_none());
    std::fs::write(dir.join("CAD-Rueckgabe.txt"),format!("CAD NG {} · OBJ aktualisieren · Pultdach-Nord.obj · Einheit m · Version 1 → 2\nProjektmatrix unverändert · Projektkoordinaten in Metern\n{rows}Maximale Abweichung pro Achse {max_error:.9} m (Toleranz 0,000001 m)\nAlle vier Dreiecke und ihre Orientierung erhalten. Offenes Netz ohne Volumenangabe.\n",env!("CARGO_PKG_VERSION"))).unwrap();
}
#[test]
fn open_obj_never_claims_volume_and_closed_tetrahedron_has_known_size() {
    let tetra = "v 0 0 0\nv 1 0 0\nv 0 1 0\nv 0 0 1\nf 1 3 2\nf 1 2 4\nf 1 4 3\nf 2 3 4";
    let mesh = Free::parse(tetra, "Tetra.obj", None).unwrap();
    near(mesh.volume().unwrap(), 1. / 6.);
    let mut open = mesh.clone();
    open.triangles.pop();
    assert!(open.volume().is_none());
    assert!(Free::parse("v 0 0 0\nf 1 2 3", "Defekt.obj", None).is_err());
    let quad = "v 0 0 0\nv 5 0 0\nv 4 3 0\nv 0 3 0\nf -4/1 -3/2 -2/3 -1/4\n";
    let plate = Free::parse(quad, "Polygon.obj", None).unwrap();
    near(plate.area(), 13.5);
    assert!(plate.volume().is_none());
}
#[test]
fn both_site_tabs_fit_compact_and_large_desktops() {
    for size in [vec2(1024., 620.), vec2(1440., 900.)] {
        let ctx = Context::default();
        let mut p = Plan::new(&ctx);
        p.replace(Doc::default(), "Standort");
        p.sample_site();
        p.open_site();
        let screen = Rect::from_min_size(Pos2::ZERO, size);
        for free in [false, true] {
            p.site.free = free;
            let mut out = None;
            for _ in 0..5 {
                out = Some(ctx.run(
                    RawInput {
                        screen_rect: Some(screen),
                        focused: true,
                        ..Default::default()
                    },
                    |ctx| p.site_ui(ctx),
                ));
            }
            let shapes = out.unwrap().shapes;
            for needle in [
                "Standort",
                "Übernehmen",
                if free {
                    "Kontrollpunkte im Projekt"
                } else {
                    "Varianten"
                },
            ] {
                assert!(
                    shapes.iter().any(|s| {
                        let Shape::Text(t) = &s.shape else {
                            return false;
                        };
                        let bounds = Rect::from_min_size(t.pos, t.galley.size());
                        t.galley.text() == needle
                            && screen.contains_rect(bounds)
                            && s.clip_rect.expand(1.).contains_rect(bounds)
                    }),
                    "{needle} sichtbar bei {size:?}"
                );
            }
        }
    }
}
