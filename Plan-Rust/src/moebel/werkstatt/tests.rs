use super::*;
use eframe::egui::*;
#[test]
fn werkstatt_hersteller_und_mischformate() -> R<()> {
    let c = Context::default();
    let mut p = Box::new(Plan::new(&c));
    p.furniture_demo()?;
    p.drawer_demo()?;
    let before = p.book.volumes.furniture.clone();
    let get = |v: &[Piece]| {
        v.iter()
            .find(|f| f.family == Family::Kitchen)
            .unwrap()
            .shop
            .as_deref()
            .unwrap()
            .clone()
    };
    let legacy = serde_json::to_string(&get(&before)).unwrap();
    assert!(!legacy.contains("_product"));
    for words in [
        "Boden WISA-Birch Premium 8 mm",
        "Rahmen Garnica Efficiency Poplar 11 mm",
        "Boden WISA-Birch Premium 9 mm und Boden Garnica Efficiency Poplar 8 mm",
        "Boden WISA-Birch Premium 9 mm und Rahmen WISA-Birch Premium 16 mm",
    ] {
        let Some(kueche::Task::Done(r)) = p.kitchen_task(&format!("Und dort {words}"), true) else {
            panic!()
        };
        assert!(r.is_err());
        assert_eq!(before, p.book.volumes.furniture);
    }
    let line = "Und dort Rahmen WISA-Birch Premium 15 mm und Boden Garnica Efficiency Poplar 8 mm";
    let Some(kueche::Task::Done(r)) = p.kitchen_task(line, true) else {
        panic!()
    };
    assert!(r?.contains("Garnica"));
    let model = get(&p.book.volumes.furniture);
    assert_eq!(model.boxes()?[0].inside, [802, 420, 135]);
    let mut manual = get(&before);
    let spec = manual.system.as_mut().unwrap().bays[2]
        .wood
        .as_mut()
        .unwrap();
    spec.frame_product = Ply::WisaPremium;
    spec.bottom_product = Ply::GarnicaPoplar;
    manual.rebuild()?;
    assert_eq!(manual, model);
    let (csv, html) = zuschnitt::Stock::default()
        .layout(&model.boards)?
        .export(&model, "1234567890");
    for (product, count) in [(Ply::WisaPremium, 16), (Ply::GarnicaPoplar, 4)] {
        let [x, y] = product.size().unwrap();
        let lines = csv
            .lines()
            .filter(|l| l.contains(product.name()))
            .collect::<Vec<_>>();
        assert_eq!(lines.len(), count);
        assert!(lines
            .iter()
            .all(|l| l.contains(&format!(";{x};{y};10;3.2"))));
        assert!(html.contains(&format!("viewBox=\"0 0 {} {}\"", x * 10, y * 10)));
    }
    assert!(csv.contains(";2800;2070;10;3.2"));
    let file = std::env::temp_dir().join(format!("{}.kplan", crate::baukoerper::uid()));
    crate::modellkern::save(&file, &p.doc, &p.book, None)?;
    let (_, b, _) = crate::modellkern::load(&file)?;
    std::fs::remove_file(file).unwrap();
    assert_eq!(b.volumes.furniture, p.book.volumes.furniture);
    if let Some(dir) = std::env::var_os("KIONOV_ENT01_DEMO_DIR") {
        let out = model.pack(std::path::Path::new(&dir))?;
        assert_eq!(Design::read(&out.join("Entwurf.kmoebel"))?, model);
        let parts = std::fs::read_to_string(out.join("Teile.csv")).unwrap();
        assert!(Ply::PRODUCTS.iter().all(|p| parts.contains(p.source())));
        println!("H1-Hersteller {}", out.display());
    }
    p.kitchen_local("Küche zurück").unwrap()?;
    assert_eq!(p.book.volumes.furniture, before);
    p.kitchen_local("E nello stesso modulo telaio WISA Birch Premium 15 millimetri e fondo Garnica Efficiency Poplar 8mm").unwrap()?;
    assert_eq!(model, get(&p.book.volumes.furniture));
    Ok(())
}
#[test]
fn werkstatt_schubkasten_h1_freigang_und_projekt() -> R<()> {
    let c = Context::default();
    let mut p = Box::new(Plan::new(&c));
    p.furniture_demo()?;
    let mut list = p.book.volumes.furniture.clone();
    let f = list
        .iter_mut()
        .find(|f| f.family == Family::Kitchen)
        .unwrap();
    let mut m = f.shop.as_deref().unwrap().clone();
    assert!(m.box_list()?.is_none());
    let bay = &mut m.system.as_mut().unwrap().bays[2];
    bay.decor = Some(3);
    bay.count = 4;
    bay.wood = Some(Drawer::new(603));
    m.rebuild()?;
    assert_eq!(m.check()?, [2700, 630, 920]);
    let boxes = m.boxes()?;
    assert_eq!(boxes.len(), 4);
    assert_eq!(boxes[0].origin, [1234, 111, 131]);
    assert_eq!(boxes[0].outside, [832, 500, 143]);
    assert_eq!(boxes[0].inside, [802, 470, 135]);
    assert_eq!(boxes[0].rear, 103);
    assert_eq!(m.boards.len(), 46);
    assert_eq!(
        m.boards
            .iter()
            .filter(|b| b.substrate == "Birkensperrholz")
            .count(),
        20
    );
    assert!(m
        .orders
        .iter()
        .any(|o| o.starts_with("M03 · 4 Holzschubkästen")));
    assert!(!m
        .orders
        .iter()
        .any(|o| o.starts_with("M03") && o.contains("LEGRABOX")));
    assert_eq!(m.box_list()?.unwrap().lines().count(), 5);
    assert_eq!(
        m.boards
            .iter()
            .find(|a| a.name == "M03 S01 Boden")
            .unwrap()
            .uv(),
        [832, 500, 8]
    );
    m.clone().install(f)?;
    assert_eq!(f.mesh(0.).len(), 46 * 12);
    let me = f.clone();
    let spaces = planung::spaces(&p.doc, &p.book);
    let room = spaces.iter().find(|s| s.contains(me.centre)).unwrap();
    assert!(room.fits(&me, &p.doc, &p.book, &list, false));
    let mut block = Piece::new(Family::Chair, me.level.clone());
    block.centre = me.centre + me.axis() * 0.30 + normal(me.axis()) * 0.68;
    block.size = [0.1, 0.1, 0.4];
    assert!(room
        .check(&me, &p.doc, &p.book, &[block.clone()], false)
        .unwrap_err()
        .contains("Auszug"));
    assert!(room
        .check(&block, &p.doc, &p.book, &[me.clone()], false)
        .unwrap_err()
        .contains("Auszug"));
    block.centre = block.centre - me.axis() * 0.8;
    assert!(room.fits(&me, &p.doc, &p.book, &[block], false));
    p.set_pieces(list.clone())?;
    let file = std::env::temp_dir().join(format!("{}.kplan", crate::baukoerper::uid()));
    crate::modellkern::save(&file, &p.doc, &p.book, None)?;
    let (_, b, _) = crate::modellkern::load(&file)?;
    std::fs::remove_file(file).unwrap();
    assert_eq!(b.volumes.furniture, list);
    let mut launch = Box::new(Plan::new(&c));
    launch.furniture_demo()?;
    launch.drawer_demo()?;
    let mut demo = m.clone();
    demo.system.as_mut().unwrap().bays[2]
        .wood
        .as_mut()
        .unwrap()
        .length = 450;
    demo.rebuild()?;
    let entry = launch
        .book
        .volumes
        .furniture
        .iter()
        .find(|f| f.family == Family::Kitchen)
        .unwrap()
        .shop
        .as_deref()
        .unwrap();
    assert_eq!(entry, &demo);
    assert_eq!(entry.boxes()?[0].inside, [802, 420, 135]);
    if let Some(dir) = std::env::var_os("KIONOV_ENT01_DEMO_DIR") {
        let out = entry.pack(std::path::Path::new(&dir))?;
        assert_eq!(&Design::read(&out.join("Entwurf.kmoebel"))?, entry);
        println!("H1-Holz-Mappe {}", out.display());
    }
    let mut short = m.clone();
    short.system.as_mut().unwrap().depth = 527;
    assert!(short.rebuild().is_err());
    let mut invalid = m.clone();
    invalid.system.as_mut().unwrap().bays[2]
        .wood
        .as_mut()
        .unwrap()
        .cap = 300;
    assert!(invalid.rebuild().is_err());
    let bay = &mut m.system.as_mut().unwrap().bays[2];
    bay.width = 800;
    bay.count = 2;
    let spec = bay.wood.as_mut().unwrap();
    spec.side = 12;
    spec.length = 450;
    spec.cap = 120;
    m.rebuild()?;
    assert_eq!(m.boxes()?[0].inside, [708, 426, 112]);
    assert_eq!(m.boards.len(), 34);
    Ok(())
}
#[test]
fn werkstatt_fachboeden() -> R<()> {
    let mut m = Design::library()
        .into_iter()
        .find(|m| m.name == "Unterschrank links")
        .unwrap();
    let s = m.system.as_mut().unwrap();
    s.supports = true;
    s.bays[0].count = 2;
    m.rebuild()?;
    assert_eq!(m.boards[0].holes.len(), 4);
    assert_eq!(m.boards[1].holes.len(), 4);
    assert!(m.boards[0].holes.iter().all(|h| !h.reverse));
    assert!(m.boards[1].holes.iter().all(|h| h.reverse));
    let shelf = m.boards.iter().find(|a| a.name == "M01 Fach 1").unwrap();
    assert_eq!(m.boards[0].holes[0].v + 5, shelf.pos[2] - 100);
    if let Some(dir) = std::env::var_os("KIONOV_ENT01_DEMO_DIR") {
        println!(
            "Schrank-Mappe {}",
            m.pack(std::path::Path::new(&dir))?.display()
        );
    }
    m.system.as_mut().unwrap().drilling[3] = 19;
    assert!(m.rebuild().is_err());
    Ok(())
}
#[test]
fn werkstatt_einzeldekor_nur_fronten() -> R<()> {
    let mut m = Design::line();
    let original = m.clone();
    let idx = DECORS.iter().position(|v| v.2 == "U702_9").unwrap();
    let bay = &mut m.system.as_mut().unwrap().bays[2];
    bay.decor = Some(idx);
    bay.count = 4;
    m.rebuild()?;
    assert_eq!(m.boards.len(), 26);
    assert_eq!(m.boards.iter().filter(|b| b.decor == idx).count(), 4);
    for b in &original.boards {
        if !b.name.starts_with("M03 ") {
            assert!(m.boards.contains(b))
        }
    }
    let saved = serde_json::to_string(&m).unwrap();
    let restored: Design = serde_json::from_str(&saved).unwrap();
    assert_eq!(restored, m);
    if let Some(dir) = std::env::var_os("KIONOV_ENT01_DEMO_DIR") {
        println!(
            "H1-U702-Mappe {}",
            m.pack(std::path::Path::new(&dir))?.display()
        );
    }
    let bay = &mut m.system.as_mut().unwrap().bays[2];
    bay.count = 3;
    bay.decor = None;
    m.rebuild()?;
    assert_eq!(m, original);
    Ok(())
}
#[test]
fn werkstatt_vorlagen_und_hersteller() -> R<()> {
    let models = Design::library();
    assert_eq!(models.len(), 37);
    for m in &models {
        let size = m.check().unwrap_or_else(|e| panic!("{} · {e}", m.name));
        let mut f = Piece::new(Family::Joinery, "EG".into());
        m.clone().install(&mut f)?;
        validate(&[f.clone()], None)?;
        if m.name.starts_with("IKEA") {
            assert_eq!(m.boards.len(), 0);
            assert!(m.orders[0].contains(metod(size[0]).unwrap()));
            assert_eq!(f.mesh(0.).len(), 12);
        } else {
            assert_eq!(f.mesh(0.).len(), 12 * m.boards.len());
        }
        f.size[0] += 0.01;
        assert!(validate(&[f], None).is_err());
    }
    let mut m = models[10].clone();
    m.system.as_mut().unwrap().bays[0].width = 555;
    assert!(m.rebuild().is_err());
    let mut m = Design::line();
    assert_eq!(m.check()?, [2700, 630, 920]);
    let mut a = Piece::new(Family::Kitchen, "EG".into());
    m.clone().install(&mut a)?;
    let mut b = a.clone();
    let mut other = m.clone();
    other.system.as_mut().unwrap().bays.swap(1, 2);
    other.rebuild()?;
    other.install(&mut b)?;
    let rows = variants(&[a.clone(), b, a.clone()]);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].3, 2);
    assert_eq!(rows[0].4, a.shop);
    if let Some(dir) = std::env::var_os("KIONOV_ENT01_DEMO_DIR") {
        println!("H1-Mappe {}", m.pack(std::path::Path::new(&dir))?.display());
    }
    println!(
        "H1 · {} Platten · {} Zukauf- und Prüfpunkte",
        m.boards.len(),
        m.orders.len()
    );
    m.system.as_mut().unwrap().bays.swap(1, 2);
    assert!(m.check().is_err());
    m.rebuild()?;
    let board = &m.boards.iter().find(|a| a.name == "M02 Boden").unwrap();
    assert_eq!(board.uv(), [862, 603, 19]);
    assert_eq!(board.blank(), [8620, 6020]);
    m.system.as_mut().unwrap().bays[1].width = 700;
    m.rebuild()?;
    assert_eq!(m.check()?, [2500, 630, 920]);
    assert_eq!(
        m.boards
            .iter()
            .find(|a| a.name == "M02 Boden")
            .unwrap()
            .uv()[0],
        662
    );
    Ok(())
}
#[test]
fn werkstatt_frei_mappe_und_bohrungen() -> R<()> {
    let mut m = Design::line();
    m.system = None;
    m.boards.clear();
    m.orders.clear();
    for x in [0, 581] {
        m.boards
            .push(Board::new("Seite", [x, 0, 0], [19, 550, 720], 0, 1))
    }
    m.boards
        .push(Board::new("Boden", [19, 0, 0], [562, 550, 19], 2, 2));
    m.boards[0].edge = [10, 20, 5, 5];
    m.boards[0].holes.push(Hole {
        u: 32,
        v: 50,
        diam: 5,
        depth: 12,
        reverse: true,
    });
    assert_eq!(m.check()?, [600, 550, 720]);
    assert_eq!(m.boards[0].blank(), [5470, 7190]);
    m.boards[2].pos[0] = 18;
    assert!(m.check().is_err());
    m.boards[2].pos[0] = 19;
    for h in [
        Hole {
            u: 32,
            v: 50,
            diam: 5,
            depth: 8,
            reverse: false,
        },
        Hole {
            u: 548,
            v: 50,
            diam: 3,
            depth: 8,
            reverse: false,
        },
        Hole {
            u: 4,
            v: 60,
            diam: 10,
            depth: 8,
            reverse: false,
        },
    ] {
        m.boards[0].holes.push(h);
        assert!(m.check().is_err());
        m.boards[0].holes.pop();
    }
    let out = m.pack(&std::env::temp_dir())?;
    let text = |n: &str| std::fs::read_to_string(out.join(n)).unwrap();
    assert!(text("Teile.csv").contains("550;720;19;547.0;719.0;1.0;2.0;0.5;0.5"));
    assert!(text("T001.dxf").contains("BOHR_B_T12\n10\n32\n20\n50\n40\n2.5"));
    assert!(text("Bohrungen.csv").contains("T001;B;32;50;5;12"));
    assert!(text("Material.csv").contains("19;2;"));
    let html = text("Werkstatt.html");
    assert_eq!(html.matches("<svg ").count(), 3);
    assert!(html.contains("547.0 × 719.0") && html.contains("T001.dxf"));
    let mut bad = m.clone();
    bad.boards[0].name = "<script>alert(1)</script>".into();
    assert!(!bad
        .sheets([600, 550, 720], "1234567890")
        .contains("<script>"));
    let file = out.join("Entwurf.kmoebel");
    assert_eq!(Design::read(&file)?, m);
    for line in text("SHA256.txt").lines() {
        let (digest, n) = line.split_once("  ").unwrap();
        assert_eq!(digest, ausgabe::hash(&std::fs::read(out.join(n)).unwrap()));
    }
    std::fs::write(&file, text("Entwurf.kmoebel").replace("Boden", "Test")).unwrap();
    assert!(Design::read(&file).is_err());
    for entry in std::fs::read_dir(&out).unwrap() {
        std::fs::remove_file(entry.unwrap().path()).unwrap()
    }
    std::fs::remove_dir(out).unwrap();
    Ok(())
}
#[test]
fn werkstatt_hanghaus_projekt_undo() -> R<()> {
    let c = Context::default();
    let mut p = Box::new(Plan::new(&c));
    p.furniture_demo()?;
    let mut list = p.book.volumes.furniture.clone();
    let orig = list.clone();
    let f = list
        .iter_mut()
        .find(|v| v.family == Family::Kitchen)
        .unwrap();
    let mut new = f.shop.as_deref().unwrap().clone();
    new.system.as_mut().unwrap().finish[1] = 4;
    new.name = "Küche am Hang".into();
    new.rebuild()?;
    new.install(f)?;
    assert_ne!(
        f.mesh(0.).iter().map(|t| t.color).collect::<Vec<_>>(),
        orig.iter()
            .find(|v| v.family == Family::Kitchen)
            .unwrap()
            .mesh(0.)
            .iter()
            .map(|t| t.color)
            .collect::<Vec<_>>()
    );
    p.set_pieces(list.clone())?;
    let file = std::env::temp_dir().join(format!("{}.kplan", crate::baukoerper::uid()));
    crate::modellkern::save(&file, &p.doc, &p.book, None)?;
    let (_, b, _) = crate::modellkern::load(&file)?;
    std::fs::remove_file(file).unwrap();
    assert_eq!(b.volumes.furniture, list);
    p.history(false);
    assert_eq!(p.book.volumes.furniture, orig);
    p.history(true);
    assert_eq!(p.book.volumes.furniture, list);
    Ok(())
}
#[test]
fn werkstatt_desktop() -> R<()> {
    for size in [
        vec2(1440., 900.),
        vec2(1280., 720.),
        vec2(1024., 620.),
        vec2(720., 620.),
    ] {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.furniture_demo()?;
        p.open_joinery();
        let screen = Rect::from_min_size(Pos2::ZERO, size);
        let mut draw = |events| {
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
        for label in [
            "Übernehmen",
            "Alle",
            "Küche & Tischlerei",
            "Konstruktion",
            "03",
            "Holzschubkästen",
            "Schnitt",
            "Kasten",
            "Front",
            "Innen",
            "In Teile auflösen",
            "Zuschnitt",
            "Rohplatte · mm",
            "Material",
            "Konstruktion",
            "Bibliothek",
            "Von Null beginnen",
            "+ Platte",
            "‹ Möbel",
        ] {
            let _ = draw(vec![]);
            let _ = draw(vec![]);
            let pos = draw(vec![])
                .shapes
                .iter()
                .rev()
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
                let _ = draw(vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Default::default(),
                    },
                ]);
            }
        }
        assert_eq!(p.book.volumes.furniture.len(), 19);
    }
    Ok(())
}
