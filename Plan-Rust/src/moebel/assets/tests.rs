use super::*;
#[test]
fn schrank_bezug_im_editor_wechseln() {
    use eframe::egui::*;
    let c = Context::default();
    let _plan = Box::new(Plan::new(&c));
    let mut f = sample("R02");
    let mut selected = 0;
    let mut opened = false;
    for (label, mode) in [("Oben", 2), ("Unten", 1), ("Relativ", 0)] {
        let mut frame = |events| {
            c.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(302., 900.))),
                    events,
                    focused: true,
                    ..Default::default()
                },
                |ctx| {
                    CentralPanel::default().show(ctx, |ui| {
                        parameter::edit(ui, &mut f, &mut selected, &mut opened);
                    });
                },
            )
        };
        let _ = frame(vec![]);
        let out = frame(vec![]);
        let pos = out
            .shapes
            .iter()
            .find_map(|s| {
                let Shape::Text(t) = &s.shape else {
                    return None;
                };
                let m = t.pos + t.galley.size() * 0.5;
                (t.galley.text() == label && s.clip_rect.contains(m)).then_some(m)
            })
            .expect("Höhenbezug fehlt");
        for pressed in [true, false] {
            let _ = frame(vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                },
            ]);
        }
        let a = f.asset.as_ref().unwrap();
        a.validate(&f).unwrap();
        let stop = a.bays[0].stops[0];
        assert!(
            matches!(
                (mode, stop),
                (2, Stop::Top { .. }) | (1, Stop::Bottom { .. }) | (0, Stop::Ratio(_))
            ),
            "{label} {stop:?}"
        );
    }
}
#[test]
fn schrank_anzahl_zwischen_festen_achsen() {
    let pins = vec![Stop::Bottom { mm: 253 }, Stop::Top { top_mm: 207 }];
    let mut stops = pins.clone();
    for n in [3, 6, 12, 8, 2] {
        assert!(Stop::resize(&mut stops, n, 1983.));
        assert_eq!(stops.len(), n);
        assert_eq!(
            stops
                .iter()
                .copied()
                .filter(Stop::pinned)
                .collect::<Vec<_>>(),
            pins
        );
        assert!(Stop::valid(&stops, 1983., 19., false));
    }
    assert!(!Stop::resize(&mut stops, 1, 1983.));
    assert_eq!(stops, pins);
}
#[test]
fn schrank_stellplatz_griffmodell() {
    let mut f = sample("R02");
    let old = serde_json::to_string(&f).unwrap();
    assert!(!old.contains("grip"));
    let bay = &mut f.asset.as_mut().unwrap().bays[0];
    bay.front = Front::Left;
    bay.stack = Some(Stack {
        above: true,
        percent: 40,
        stops: Bay::new(Front::Drawers, 3).stops,
    });
    for grip in [Grip::Knopf, Grip::Senkrecht, Grip::Waagrecht] {
        for x in [5, 95] {
            let bay = &mut f.asset.as_mut().unwrap().bays[0];
            bay.grip = Some(grip);
            bay.grip_x = Some(x);
            f.asset.as_ref().unwrap().validate(&f).unwrap();
            let parts = f.solids(None);
            let moving: Vec<_> = parts
                .iter()
                .filter(|part| matches!(part.motion, Some((0, _))))
                .collect();
            assert_eq!(moving.len(), 8);
            for pair in moving.chunks_exact(2) {
                let [l, _, lo, r, end, hi] = pair[0].bounds;
                let [a, y, z, b, _, top] = pair[1].bounds;
                assert!(l < a && b < r && lo < z && top < hi && y == end);
                assert!(((a - l) / (r - l - b + a) * 100. - f64::from(x)).abs() < 1e-6);
                let dw = b - a;
                let dh = top - z;
                assert!(match grip {
                    Grip::Knopf => (dw - dh).abs() < 1e-7,
                    Grip::Waagrecht => dw > dh,
                    _ => dh > dw,
                });
            }
        }
    }
    assert_eq!(
        serde_json::from_str::<Piece>(&serde_json::to_string(&f).unwrap()).unwrap(),
        f
    );
}
#[test]
fn schrank_achsen_und_fugen_mit_festen_bezuegen() {
    let legacy = r#"[128,500,852]"#;
    let old: Vec<Stop> = serde_json::from_str(legacy).unwrap();
    assert_eq!(serde_json::to_string(&old).unwrap(), legacy);
    assert!(serde_json::from_str::<Stop>(r#"{"mm":230,"top_mm":245}"#).is_err());
    let mut f = sample("R02");
    let b = &mut f.asset.as_mut().unwrap().bays[0];
    b.stops = vec![
        Stop::Bottom { mm: 253 },
        Stop::Ratio(500),
        Stop::Top { top_mm: 207 },
    ];
    b.stack = Some(Stack {
        above: false,
        percent: 32,
        stops: vec![Stop::Bottom { mm: 151 }, Stop::Top { top_mm: 117 }],
    });
    for (height, above) in [(2027., false), (2309., true), (2557., false)] {
        f.size[2] = height / 1000.;
        f.asset.as_mut().unwrap().bays[0]
            .stack
            .as_mut()
            .unwrap()
            .above = above;
        let a = f.asset.as_ref().unwrap();
        a.validate(&f).unwrap();
        let (_, t, low, high) = koerper::inside(720., 330., height, a.lift);
        let ((lo, hi), block) = a.bays[0].zones(low, high, t);
        let parts = f.solids(None);
        for axis in [lo + 253., (lo + hi) / 2., hi - 207.] {
            assert!(parts.iter().any(|b| {
                let [_, _, z, _, _, top] = b.bounds;
                ((top + z) / 2. - axis).abs() < 1e-7 && (top - z - t).abs() < 1e-7
            }));
        }
        let (start, end) = block.unwrap();
        for joint in [start + 151., end - 117.] {
            assert!(parts
                .iter()
                .any(|b| (b.bounds[5] + 0.09 * t - joint).abs() < 1e-7));
            assert!(parts
                .iter()
                .any(|b| (b.bounds[2] - 0.09 * t - joint).abs() < 1e-7));
        }
    }
    f.size[2] = 0.7;
    assert!(f.asset.as_ref().unwrap().validate(&f).is_err());
}
// Reproduzierbares Austauschpaket nur aus eigenen Vorlagen, ohne Projektdaten.
#[test]
fn export_bibliothek() {
    use std::{fmt::Write, fs};
    let Some(dir) = std::env::var_os("KIONOV_MOEBEL_3D_DIR") else {
        return;
    };
    let dir = std::path::PathBuf::from(dir);
    let mut list = String::from("Code;Modell;Gruppe;Breite_mm;Tiefe_mm;Hoehe_mm;Dreiecke\n");
    let mut sheet = image::RgbaImage::from_pixel(1280, 848, image::Rgba([255, 255, 255, 255]));
    let picks = [
        "S06", "N09", "E01", "B01", "C01", "R09", "A05", "K05", "B12", "S09", "F03", "N08", "S12",
        "R12", "T01", "C11",
    ];
    for s in ALL {
        let f = sample(s.key);
        let mesh = f.asset_mesh(0., None);
        let mut obj = format!(
            "# KIONOV {} / m / Z up\nmtllib {}.mtl\no {}\n",
            s.name, s.key, s.key
        );
        let mut mtl = String::new();
        let mut last = None;
        let mut colors = std::collections::BTreeSet::new();
        for (i, t) in mesh.iter().enumerate() {
            let [r, g, b] = t.color;
            let name = format!("M_{r:02X}{g:02X}{b:02X}");
            if colors.insert(t.color) {
                writeln!(
                    mtl,
                    "newmtl {name}\nKd {:.5} {:.5} {:.5}\nillum 1",
                    r as f64 / 255.,
                    g as f64 / 255.,
                    b as f64 / 255.
                )
                .unwrap();
            }
            if last != Some(t.color) {
                writeln!(obj, "usemtl {name}").unwrap();
                last = Some(t.color);
            }
            for (p, z) in t.points {
                writeln!(obj, "v {:.8} {:.8} {:.8}", p.x, p.y, z).unwrap();
            }
            let v = i * 3 + 1;
            writeln!(obj, "f {v} {} {}", v + 1, v + 2).unwrap();
        }
        let [w, d, h] = s.mm;
        writeln!(
            list,
            "{};{};{};{w};{d};{h};{}",
            s.key,
            s.name,
            s.group,
            mesh.len()
        )
        .unwrap();
        let file = dir.join(s.key);
        fs::write(file.with_extension("obj"), obj).unwrap();
        fs::write(file.with_extension("mtl"), mtl).unwrap();
        if let Some(i) = picks.iter().position(|k| *k == s.key) {
            let bitmap = vorschau::render(
                &f,
                match s.key {
                    "N09" => Some(0),
                    "N08" => Some(0),
                    _ => None,
                },
                0.55,
                0.42,
                624,
                408,
            );
            let bitmap =
                image::imageops::resize(&bitmap, 312, 204, image::imageops::FilterType::Lanczos3);
            image::imageops::replace(
                &mut sheet,
                &bitmap,
                4 + 320 * (i as i64 % 4),
                4 + 212 * (i as i64 / 4),
            );
        }
    }
    for k in picks {
        assert!(ALL.iter().any(|s| s.key == k), "fehlend {k}");
    }
    fs::write(dir.join("Katalog.csv"), list).unwrap();
    sheet.save(dir.join("Galerie.png")).unwrap();
}
fn sample(key: &str) -> Piece {
    Piece::preset(ALL.iter().find(|s| s.key == key).unwrap(), "EG".into())
}
#[test]
fn aufteilung_anschlag_auszug() {
    let mut cabinet = sample("R05");
    for above in [true, false] {
        cabinet.asset.as_mut().unwrap().bays[0]
            .stack
            .as_mut()
            .unwrap()
            .above = above;
        let front = cabinet
            .asset_mesh(0., Some(0))
            .into_iter()
            .flat_map(|f| f.points)
            .filter(|(p, _)| p.y > cabinet.size[1] * 0.55)
            .map(|(_, z)| z)
            .collect::<Vec<_>>();
        assert!(!front.is_empty());
        assert!(front.iter().all(|z| (*z > cabinet.size[2] / 2.) == above));
    }
    let f = sample("N09");
    let mesh = |f: &Piece, k| {
        f.asset_mesh(0., k)
            .into_iter()
            .flat_map(|t| t.points)
            .map(|(p, z)| [p.x, p.y, z])
            .collect::<Vec<_>>()
    };
    let closed = mesh(&f, None);
    for bay in 0..3 {
        let points = mesh(&f, Some(bay));
        assert!(points.iter().any(|v| v[1] > 0.49));
        assert_eq!(points.len(), closed.len());
    }
    let mut g = f.clone();
    let a = g.asset.as_mut().unwrap();
    a.bays[0].front = Front::Right;
    assert_ne!(mesh(&f, Some(0)), mesh(&g, Some(0)));
    let a = g.asset.as_mut().unwrap();
    a.bays[1].divide(5);
    a.bays[1].stops[0] = Stop::Ratio(110);
    a.bays[2].divide(0);
    a.bays[0].handle = 33;
    a.bays[0].weight = 120;
    validate(std::slice::from_ref(&g), None).unwrap();
    assert_ne!(mesh(&g, None), closed);
    assert_eq!(variants(&[g.clone(), f.clone(), f.clone()]).len(), 2);
    for invalid in [vec![790, 420], vec![0], vec![990], vec![u16::MAX]] {
        g.asset.as_mut().unwrap().bays[1].stops = invalid.into_iter().map(Stop::Ratio).collect();
        assert!(validate(std::slice::from_ref(&g), None).is_err());
    }
    for key in ["S05", "A05"] {
        let mut f = sample(key);
        let before = mesh(&f, None);
        f.asset.as_mut().unwrap().reverse ^= true;
        assert_ne!(before, mesh(&f, None), "{key}");
    }
}
#[test]
fn fachteilung_im_projekt() -> Result<(), String> {
    let c = eframe::egui::Context::default();
    let mut p = Box::new(Plan::new(&c));
    p.furniture_demo()?;
    let old = p.book.volumes.furniture.clone();
    let mut items = old.clone();
    let slot = items
        .iter_mut()
        .find(|f| f.family == Family::Wardrobe || f.family == Family::Shelf)
        .unwrap();
    let id = slot.id.clone();
    let asset = slot.asset.as_mut().unwrap();
    asset.bays[0] = Bay::new(Front::Drawers, 5);
    asset.bays[0].stops[0] = Stop::Bottom { mm: 117 };
    asset.bays[1] = Bay::new(Front::Right, 4);
    asset.bays[1].handle = 35;
    asset.bays[1].stack = Some(Stack {
        above: true,
        percent: 31,
        stops: vec![Stop::Ratio(330), Stop::Top { top_mm: 120 }],
    });
    p.set_pieces(items.clone())?;
    let path = std::env::temp_dir().join(format!("{}.kplan", crate::baukoerper::uid()));
    crate::modellkern::save(&path, &p.doc, &p.book, None)?;
    let (_, b, _) = crate::modellkern::load(&path)?;
    std::fs::remove_file(path).unwrap();
    assert_eq!(items, b.volumes.furniture);
    assert!(items.iter().any(|i| i.id == id));
    p.history(false);
    assert_eq!(p.book.volumes.furniture, old);
    p.history(true);
    assert_eq!(p.book.volumes.furniture, items);
    let legacy = Piece::new(Family::Wardrobe, "EG".into());
    let json = serde_json::to_string(&legacy).unwrap();
    assert!(!json.contains("asset"));
    assert_eq!(serde_json::from_str::<Piece>(&json).unwrap(), legacy);
    Ok(())
}
#[test]
fn bibliothek_einstieg() -> Result<(), String> {
    use eframe::egui::*;
    for size in [
        vec2(1440., 900.),
        vec2(1280., 720.),
        vec2(1024., 620.),
        vec2(740., 550.),
    ] {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.asset_demo()?;
        let screen = Rect::from_min_size(Pos2::ZERO, size);
        let mut frame = |events| {
            c.run(
                RawInput {
                    screen_rect: Some(screen),
                    focused: true,
                    events,
                    ..Default::default()
                },
                |ctx| p.ui(ctx),
            )
        };
        for _ in 0..3 {
            let _ = frame(vec![]);
        }
        let mut click = |label: &str| {
            let out = frame(vec![]);
            let pos = out
                .shapes
                .iter()
                .find_map(|s| {
                    let Shape::Text(t) = &s.shape else {
                        return None;
                    };
                    let m = t.pos + t.galley.size() * 0.5;
                    (t.galley.text() == label && s.clip_rect.contains(m) && screen.contains(m))
                        .then_some(m)
                })
                .unwrap_or_else(|| panic!("{label} fehlt bei {size:?}"));
            for pressed in [true, false] {
                let _ = frame(vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Default::default(),
                    },
                ]);
            }
        };
        click("Geöffnet");
        click("Im Plan platzieren");
        let out = frame(vec![]);
        assert!(
            out.shapes
                .iter()
                .any(|s| matches!(&s.shape,Shape::Text(t) if t.galley.text()=="3D konfigurieren")),
            "{size:?}"
        );
    }
    Ok(())
}
#[test]
fn alle_modelle() {
    assert_eq!(ALL.len(), 122);
    let mut keys = std::collections::HashSet::new();
    for s in ALL {
        assert!(keys.insert(s.key));
        let f = Piece::preset(s, "EG".into());
        validate(std::slice::from_ref(&f), None).unwrap_or_else(|e| panic!("{} {e}", s.key));
        let parts = f.solids(None);
        assert!(parts.len() >= 3, "{}", s.key);
        for b in parts {
            for i in 0..3 {
                assert!(
                    b.bounds[i] >= -0.0001 && b.bounds[i + 3] <= s.mm[i] as f64 + 0.001,
                    "{} {:?}",
                    s.key,
                    b.bounds
                );
            }
            b.triangles(|[p, q, r], _| {
                let [x, y, z] = std::array::from_fn(|i| q[i] - p[i]);
                let [a, b, c] = std::array::from_fn(|i| r[i] - p[i]);
                assert!(
                    (x * b - y * a).abs() + (y * c - z * b).abs() + (z * a - x * c).abs() > 1e-10,
                    "{}",
                    s.key
                );
            });
        }
    }
}
