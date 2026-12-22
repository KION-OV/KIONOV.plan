use super::*;
use crate::moebel::schrank::Task;

fn sample() -> R<(Box<Plan>, Design)> {
    let c = eframe::egui::Context::default();
    let mut p = Box::new(Plan::new(&c));
    p.cabinet_perspective(false)?;
    for line in [
        "In dieser Spalte vier Regalböden und drei Schubladen unten",
        "Den dritten Regalboden Rücksprung 4 cm",
        "Plattenstärken Korpus 22 mm und Rückwand 8 mm und Front 20 mm und Regalböden 25 mm",
    ] {
        let Some(Task::Done(out)) = p.cabinet_task(line, false) else {
            panic!("{line}")
        };
        out?;
    }
    let f = p
        .book
        .volumes
        .furniture
        .iter()
        .find(|f| f.has_bays() && f.board_list().is_ok_and(|r| r.len() == 36))
        .ok_or("Schrank fehlt.")?;
    let m = Design::from_asset(f)?;
    Ok((p, m))
}

fn prepared() -> R<Design> {
    let (_, mut m) = sample()?;
    assert_eq!(m.boards.len(), 36);
    assert_eq!(m.check()?, [1800, 607, 2250]);
    let idx = m
        .boards
        .iter()
        .position(|b| b.name == "Regalboden · Sp. 2 · Nr. 3")
        .unwrap();
    let s = &m.boards[idx];
    assert_eq!(s.origin.as_ref().unwrap().uvt(), [570666, 536160, 25000]);
    assert_eq!(s.uv(), [570, 536, 25]);
    for b in &m.boards {
        let o = b.origin.as_ref().unwrap();
        assert_eq!(o.rounded(), (b.pos, b.dims));
        assert!(o
            .uvt()
            .iter()
            .zip(b.uv())
            .all(|(&x, y)| (x - y * 1000).abs() <= 1000));
    }
    let before = m.clone();
    assert!(m.assign(0, Ply::WisaPremium).is_err());
    assert_eq!(m, before);
    m.assign(0, Ply::GarnicaPoplar)?;
    assert_eq!(
        m.boards
            .iter()
            .filter(|b| !Ply::named(&b.substrate).free())
            .count(),
        7
    );
    m.boards[idx].edge = [0, 0, 0, 18];
    m.edge_proposal()?;
    assert_eq!(m.boards[idx].edge, [0, 0, 0, 18]);
    assert_eq!(m.boards[0].edge, [0, 0, 0, 10]);
    assert_eq!(m.boards[2].edge, [0; 4]);
    assert!(m
        .boards
        .iter()
        .filter(|b| b.name.starts_with("Schubladenfront"))
        .all(|b| b.edge == [10; 4]));
    m.check()?;
    Ok(m)
}

#[test]
fn schrank_werkstattkopie_geometrie_mappe() -> R<()> {
    let mut m = prepared()?;
    let original = m.comparison().unwrap();
    assert_eq!(original.lines().count(), 1 + 3 * m.boards.len());
    assert!(original.contains("536.160;536;-0.160"));
    let idx = m
        .boards
        .iter()
        .position(|b| b.name == "Regalboden · Sp. 2 · Nr. 3")
        .unwrap();
    m.boards[idx].dims[1] -= 10;
    assert!(m.comparison().unwrap().contains("536.160;526;-10.160"));
    let out = m.pack(&std::env::temp_dir())?;
    let read = |s: &str| std::fs::read_to_string(out.join(s)).unwrap();
    assert_eq!(read("Modellvergleich.csv"), m.comparison().unwrap());
    assert_eq!(Design::read(&out.join("Entwurf.kmoebel"))?, m);
    assert!(read("Teile.csv").contains("Garnica Efficiency"));
    assert!(read("Teile.csv").contains("Eiche hell"));
    let html = read("Werkstatt.html");
    assert_eq!(html.matches(".dxf' download").count(), 36);
    assert!(html.contains("Modellvergleich.csv") && html.contains("536,160"));
    assert!(read("Zuschnitt.csv").contains("2500;1220"));
    assert!(!read("Modellvergleich.csv").contains("Schlafen"));
    for line in read("SHA256.txt").lines() {
        let (sha, name) = line.split_once("  ").unwrap();
        assert_eq!(sha, ausgabe::hash(&std::fs::read(out.join(name)).unwrap()));
    }
    for f in std::fs::read_dir(&out).unwrap() {
        std::fs::remove_file(f.unwrap().path()).unwrap();
    }
    std::fs::remove_dir(out).unwrap();
    Ok(())
}
#[test]
fn schrank_rueckwand_werkstatt() -> R<()> {
    let (mut p, _) = sample()?;
    let Some(Task::Done(out)) = p.cabinet_task("Teile die Rückwand für Garnica", false) else {
        panic!()
    };
    out?;
    let f = p
        .book
        .volumes
        .furniture
        .iter()
        .find(|f| f.has_bays() && f.board_list().is_ok_and(|r| r.len() == 37))
        .ok_or("Geteilter Schrank fehlt.")?;
    let mut m = Design::from_asset(f)?;
    let backs = m
        .boards
        .iter()
        .filter(|b| b.name.starts_with("Rückwand"))
        .collect::<Vec<_>>();
    assert_eq!(backs.len(), 2);
    for (b, start, width, col) in [(backs[0], 0, 604, 1), (backs[1], 604, 1196, 2)] {
        assert_eq!(b.name, format!("Rückwand · ab Sp. {col}"));
        assert_eq!((b.pos[0], b.uv()[0], b.uv()[2]), (start, width, 8));
        assert!(b.needs_ply());
    }
    m.assign(0, Ply::GarnicaPoplar)?;
    m.edge_proposal()?;
    assert_eq!(
        m.fill_open(zuschnitt::Stock::default(), Ply::GarnicaPoplar)?,
        30
    );
    assert!(!m.boards.iter().any(Board::needs_ply));
    assert_eq!(m.check()?, [1800, 607, 2250]);
    assert!(m.comparison().unwrap().contains("603.667;604;0.333"));
    assert!(m.orders.iter().any(|s| s.contains("Auflage am Stoß")));
    Ok(())
}
#[test]
fn schrank_vorbereitung_traeger() -> R<()> {
    let mut m = prepared()?;
    let stock = zuschnitt::Stock::default();
    let ply = Ply::GarnicaPoplar;
    let idx = m
        .boards
        .iter()
        .position(|b| b.name.starts_with("Regalboden"))
        .unwrap();
    m.boards[idx].substrate = "MDF".into();
    let previous = m.clone();
    let added = m.fill_open(stock, ply)?;
    let mut changed = 0;
    for (old, new) in previous.boards.iter().zip(&m.boards) {
        let [mut x, mut y] = old.blank();
        if old.grain {
            std::mem::swap(&mut x, &mut y)
        }
        let ok = old.substrate == "Träger offen"
            && x <= 24800
            && y <= 12000
            && ply.gauges().contains(&old.uv()[2]);
        if ok {
            changed += 1;
            assert_eq!(new.substrate, ply.name());
        } else {
            assert_eq!(new, old);
        }
    }
    assert_eq!(changed, added);
    assert!(added > 0);
    assert!(m
        .boards
        .iter()
        .any(|b| b.name == "Rückwand" && b.needs_ply()));
    assert_eq!(m.fill_open(stock, ply)?, 0);
    assert!(m
        .fill_open(zuschnitt::Stock { trim: -1, ..stock }, ply)
        .is_err());
    m.check()?;
    Ok(())
}
#[test]
fn schrank_vorbereitung_konflikt_und_verwerfen() -> R<()> {
    let c = eframe::egui::Context::default();
    let (mut p, _) = sample()?;
    let before = p.book.volumes.furniture.clone();
    let send = |p: &mut Plan, line: &str| {
        let Some(Task::Done(out)) = p.cabinet_task(line, false) else {
            panic!("{line}")
        };
        out
    };
    let wait = |p: &mut Plan| -> R<String> {
        let start = std::time::Instant::now();
        loop {
            if let Some(msg) = p.poll_preparation(&c) {
                return Ok(msg);
            }
            if start.elapsed().as_secs() > 5 {
                return Err("Zeitlimit Zuschnitt".into());
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    };
    let line = "Werkstattkopie mit Korpus Garnica und Sichtkanten 1 mm vorbereiten";
    let Some(Task::Agent(t)) = p.cabinet_task(line, true) else {
        panic!()
    };
    let bad = serde_json::from_str(
        r#"{"werkstattkopie":true,"korpus_traeger":"garnica","sichtkante_mm":1}"#,
    )
    .unwrap();
    assert!(t.apply(&mut p, bad).is_err());
    assert!(!p.has_preparation() && !p.furnishing.open);
    t.apply(&mut p,serde_json::from_str(r#"{"werkstattkopie":true,"nur_vorbereiten":true,"korpus_traeger":"garnica","sichtkante_mm":1}"#).unwrap())?;
    assert!(send(&mut p, line).is_err());
    assert!(!p.furnishing.open);
    let ready = wait(&mut p)?;
    println!("{ready}");
    for token in ["36 Teile", "29 ohne Träger", "Garnica", "Sichtkanten 1 mm"] {
        assert!(ready.contains(token), "{ready}");
    }
    assert!(p.open_preparation(Some("fremd"), false).is_err());
    send(&mut p, "Spiegle diese Spalte")?;
    assert!(send(&mut p, "Vorbereitete Kopie öffnen").is_err());
    assert!(!p.furnishing.open && p.has_preparation());
    p.undo_cabinet(false)?;
    p.open_furniture();
    assert!(send(&mut p, "Werkstattkopie öffnen").is_err());
    assert!(p.has_preparation());
    p.furnishing.open = false;
    assert!(send(&mut p, "Werkstattkopie öffnen")?.contains("36 Teile"));
    assert!(p.furnishing.open && !p.has_preparation());
    p.furnishing.open = false;
    send(&mut p, "Prepara una copia in falegnameria")?;
    send(&mut p, "Scarta copia preparata")?;
    assert!(!p.has_preparation());
    send(&mut p, "Werkstattkopie mit Korpus WISA vorbereiten")?;
    let failed = wait(&mut p)?;
    assert!(!failed.contains("Zuschnitt berechnet"));
    assert!(send(&mut p, "Vorbereitete Kopie öffnen").is_err());
    send(&mut p, "Vorbereitete Kopie verwerfen")?;
    send(
        &mut p,
        "Werkstattkopie mit offenen Trägern Garnica vorbereiten",
    )?;
    let report = wait(&mut p)?;
    println!("{report}");
    assert!(report.contains("ergänzt") && !report.contains("36 ohne Träger"));
    send(&mut p, "Vorbereitete Kopie verwerfen")?;
    assert_eq!(p.book.volumes.furniture, before);
    assert!(!p.furnishing.open && !p.has_preparation());
    Ok(())
}
#[test]
fn schrank_werkstattkopie_auftrag() -> R<()> {
    let (mut p, _) = sample()?;
    let before = p.book.volumes.furniture.clone();
    for s in [
        "Werkstattkopie mit Korpus WISA",
        "Werkstattkopie mit Sichtkanten 2 mm",
        "Werkstattkopie mit Korpus Garnica und ohne Rückwand",
    ] {
        assert!(matches!(p.cabinet_task(s, false), Some(Task::Done(Err(_)))));
        assert!(!p.furnishing.open);
    }
    let Some(Task::Agent(t)) = p.cabinet_task(
        "Copia in falegnameria con scocca Garnica e bordi a vista 1 mm",
        true,
    ) else {
        panic!()
    };
    assert!(t.payload().contains("werkstatt") && !t.payload().contains("Schlafen"));
    let bad =
        serde_json::from_str(r#"{"werkstattkopie":true,"korpus_traeger":"garnica"}"#).unwrap();
    assert!(t.apply(&mut p, bad).is_err() && !p.furnishing.open);
    let ok = serde_json::from_str(
        r#"{"werkstattkopie":true,"korpus_traeger":"garnica","sichtkante_mm":1}"#,
    )
    .unwrap();
    assert!(t.apply(&mut p, ok)?.contains("36 pezzi"));
    assert!(p.furnishing.open);
    assert!(matches!(
        p.cabinet_task("Werkstattkopie öffnen", false),
        Some(Task::Done(Err(_)))
    ));
    assert_eq!(p.book.volumes.furniture, before);
    Ok(())
}
#[test]
#[ignore = "Schreibt eine synthetische Werkstattmappe lokal in den Buildordner"]
fn schrank_werkstattkopie_beispiel() -> R<()> {
    let m = prepared()?;
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join("Werkstattkopien");
    std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    let out = m.pack(&root)?;
    assert_eq!(Design::read(&out.join("Entwurf.kmoebel"))?, m);
    println!("{}", out.display());
    Ok(())
}
