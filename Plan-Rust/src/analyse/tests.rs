use super::*;
use crate::{
    kern::{Item, Kind},
    netze::analyse::Segment,
};
use eframe::egui::{vec2, Context, Pos2, RawInput, Rect, Shape};
#[test]
fn lokale_priorisierung_und_podest_im_synthetischen_modell() {
    if std::env::var("KIONOV_LOKALPROBE").as_deref() != Ok("1") {
        return;
    }
    use std::{
        sync::Arc,
        time::{Duration, Instant},
    };
    let c = Context::default();
    let mut p = crate::app::Plan::new(&c);
    p.sample_house();
    p.sample_rooms();
    p.sample_volumes();
    p.sample_analysis();
    let mut d = p.doc.clone();
    let i = d.items.iter_mut().find(|i| i.id == 21).unwrap();
    i.a = i.a + (i.a - i.b) * (0.20 / i.a.dist(i.b));
    crate::kern::validate(&d).unwrap();
    p.commit(d);
    let initial = p.book.clone();
    let model = Model::from_plan(&p.doc, &p.book);
    let mut review = folgen::Review::default();
    review.refresh(&c, &model, &p.book.analysis);
    assert!(!review.list.current);
    assert!(review.list.rows.iter().any(|r| r.reference == "item/21"));
    let server = Arc::new(crate::lokal::Backend::launch().unwrap());
    p.server = Some(server.clone());
    review.start(&c, &p);
    let start = Instant::now();
    while review.busy() && start.elapsed() < Duration::from_secs(200) {
        std::thread::sleep(Duration::from_millis(100));
        review.refresh(&c, &model, &p.book.analysis);
    }
    assert!(review.ranked, "{}", review.error);
    assert_eq!(review.order.len(), review.list.rows.len());
    let checks = review
        .order
        .iter()
        .map(|pick| {
            let r = &review.list.rows[pick.id - 1];
            format!(
                "{} · {} · zuerst {}",
                r.reference,
                r.changes.join(", "),
                r.checks[pick.first - 1]
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    let t = crate::baukoerper::Turn::new(&p.book.volumes.bodies[0]);
    let task="U-Treppe mit 20 Steigungen, 270 mm Auftritt, 1000 mm Breite, 2100 mm Freiraum und 1150 mm Podest.";
    let rx = crate::stufen::propose_turn(&c, Some(server), &t, 3.33, task);
    let result = rx.recv_timeout(Duration::from_secs(250)).unwrap().unwrap();
    let text=format!("Lokale KI · synthetische Probe\n{checks}\n\n{task}\nVorschlag · {result:?}\nKein Eingriff ins Modell. Variantenmaße und Prüfreihenfolge brauchen eine eigene Freigabe.\n");
    std::fs::write(
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Test/KI-Prueffolge.txt"),
        text,
    )
    .unwrap();
    assert_eq!(
        (
            result.form.as_str(),
            result.steigungen,
            result.auftritt_mm,
            result.breite_mm,
            result.freiraum_mm,
            result.podest_mm
        ),
        ("U", 20, 270, 1000, 2100, 1150)
    );
    assert_eq!(p.book, initial);
}
fn two() -> Doc {
    let mut d = Doc::default();
    for (x, y, u, v) in [
        (0., 0., 6., 0.),
        (6., 0., 6., 4.),
        (6., 4., 0., 4.),
        (0., 4., 0., 0.),
        (3., 4., 3., 0.),
    ] {
        d.items.push(Item {
            id: d.items.len() as u32 + 1,
            kind: Kind::Wall,
            a: Pt::new(x, y),
            b: Pt::new(u, v),
            height: 3.,
            thick: 0.2,
            ..Default::default()
        });
    }
    d.items.push(Item {
        id: 6,
        kind: Kind::Window,
        a: Pt::new(2., 4.),
        b: Pt::new(1., 4.),
        host: 3,
        sill: 1.,
        height: 1.,
        thick: 0.2,
        ..Default::default()
    });
    d
}
fn near(x: f64, y: f64) {
    assert!((x - y).abs() < 1e-7, "{x} ≠ {y}");
}
#[test]
fn interior_partition_does_not_create_exposed_floor_in_upper_room() {
    let d = two();
    let mut b = Book::default();
    let mut h = crate::gebaeude::House::new(&d).unwrap();
    h.add(&d, true).unwrap();
    h.levels[1]
        .plan
        .items
        .retain(|i| i.kind != Kind::Wall || i.a.x != 3.);
    h.check(&d).unwrap();
    b.house = Some(h);
    let m = Model::from_plan(&d, &b);
    let q = thermal(&m, &Settings::example()).unwrap();
    near(q.floor, 21.28);
    near(q.roof, 22.04);
    near(
        m.horizontal
            .iter()
            .filter(|v| v.junction)
            .map(|v| v.area)
            .sum(),
        0.76,
    );
}
#[test]
fn shared_wall_once_per_side_two_zone_export() {
    let m = Model::from_plan(&two(), &Book::default());
    assert!(m.gaps.is_empty());
    assert_eq!(m.zones.len(), 2);
    near(m.zones[0].volume, 2.8 * 3.8 * 3.);
    let inner: Vec<_> = m.faces.iter().filter(|v| v.to.is_some()).collect();
    assert_eq!(inner.len(), 2);
    for f in &inner {
        assert_eq!(f.wall, 5);
        near(f.gross, 12.);
    }
    assert_eq!(inner[0].from, inner[1].to.unwrap());
    near(huelle::dot(inner[0].outward, inner[1].outward), -1.);
    let opening = m.faces.iter().find(|f| !f.openings.is_empty()).unwrap();
    near(opening.plan_angle_deg, 180.);
    near(opening.opaque, 8.);
    let out = report(&m, &Settings::default(), None).unwrap();
    let value: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(value["model"]["zones"].as_array().unwrap().len(), 2);
    assert!(value["open_inputs"].as_array().unwrap().len() >= 5);
    assert!(value["results"].is_null());
}
#[test]
fn locates_open_axis_and_blocks_loss() {
    let mut d = two();
    d.items[0].b.x = 5.8;
    let m = Model::from_plan(&d, &Book::default());
    assert!(m
        .gaps
        .iter()
        .any(|g| g.position == Pt::new(5.8, 0.) && g.wall == Some(1)));
    assert!(thermal(&m, &Settings::example()).is_err());
}
#[test]
fn heat_reference_and_units() {
    let m = Model::from_plan(&two(), &Book::default());
    assert!(thermal(&m, &Settings::default()).is_err());
    let mut s = Settings::example();
    let q = thermal(&m, &s).unwrap();
    near(q.wall, 59.);
    near(q.window, 1.);
    // 20 m Umfang, 3 m hoch, 1 m² Fenster. Zwei lichte Böden à 10,64 m².
    near(
        q.variants[0].energy_kwh,
        (59. / 2.6 + 1.2 + 21.28 * 0.60) * 22.5,
    );
    near(
        q.variants[1].energy_kwh,
        (59. / 4.6 + 1.2 + 21.28 * 0.60) * 22.5,
    );
    s.groups[0].values[3].unit = "m".into();
    assert!(s.validate().is_err());
    assert!(thermal(&m, &s).is_err());
}
#[test]
fn sun_at_45_degrees_and_true_north_rotation() {
    let v = sonne::rotate(0., -1., 0.);
    let p = sonne::shadow(v, 1., 3.);
    near(p.y, -3.);
    near(p.x, 0.);
    let q = sonne::shadow(sonne::rotate(0., -1., 90.), 1., 3.);
    near(q.y, 0.);
    near(q.x, 3.);
    let blocker = [[0., 0., 0.], [0., 0., 3.], [2., 0., 0.]];
    assert!(sonne::hit([0.25, -1., 0.], [0., 1., 1.], &blocker));
    assert!(!sonne::hit([0.25, -4., 0.], [0., 1., 1.], &blocker));
    let b = Book::default();
    let d = two();
    let m = Model::from_plan(&d, &b);
    let mut s = Settings::example();
    let sun = sonne::calculate(&m, &s, &d, &b).unwrap();
    near(sun.site_m2, 1.);
    s.groups[3].values[2].number = Some(90.);
    let rotated = sonne::calculate(&m, &s, &d, &b).unwrap();
    near(rotated.shadow.x, -sun.shadow.y);
    near(rotated.shadow.y, sun.shadow.x);
    s.groups[3].values[3].number = Some(0.);
    assert!(sonne::calculate(&m, &s, &d, &b).is_err());
}
/// BIM-13: Eine Attika wirft Schatten. Sonne im Süden, 30° hoch. Hinter
/// 25 cm Attika reicht er 0,25 m / tan 30° = 43,3 cm weit auf das Dach.
#[test]
fn attika_wirft_schatten() {
    use crate::baukoerper::dach::{daecher, vorgabe, wand, Form};
    let mut p = crate::app::Plan::new(&Context::default());
    p.replace(crate::beispiel::haus(), "Haus");
    let v = vorgabe(&p, Form::Flach);
    p.dach_aus_gebaeude(Pt::new(4., 4.), &v).unwrap();
    let id = daecher(&p.book)[0].id.clone();
    p.dach_attika(&id, Some(0.25)).unwrap();
    let niedrig = p.book.clone();
    let waende = sonne::dachwaende(&p.doc, &p.book);
    let krone = wand::koepfe(&p.doc, &p.book).iter().find(|k| k.wand == 5).unwrap().hoechste();
    let strahl = [0., 1., 30f64.to_radians().tan()];
    // Südwand 5 auf y = 8 m, Innenseite bei 7,82 m.
    let schatten = |ab: f64| waende.iter().any(|t| sonne::hit([4.1, 7.82 - ab, krone - 0.25], strahl, t));
    let (mut von, mut bis) = (0.01, 2.);
    assert!(schatten(von) && !schatten(bis));
    for _ in 0..40 {
        let m = 0.5 * (von + bis);
        if schatten(m) { von = m } else { bis = m }
    }
    assert!((von - 0.4330127).abs() < 1e-4, "Schattenlänge {von} m");
    // Das Fenster 20 in der Ostwand liegt neben dem vorspringenden Anbau. Eine
    // Attika von 1 m nimmt ihm am Mittag mehr Sonne als eine von 25 cm. Beide
    // Dächer haben keinen Überstand.
    p.dach_attika(&id, Some(1.)).unwrap();
    let mut s = Settings::example();
    s.date = "2026-06-21".into();
    s.groups[3].values[2].number = Some(0.);
    s.groups[3].values[3].number = Some(12.);
    let sonne = |b: &Book| {
        let r = sonne::calculate(&Model::from_plan(&p.doc, b), &s, &p.doc, b).unwrap();
        r.windows.iter().find(|w| w.id == 20).unwrap().base_m2
    };
    let (frei, attika) = (sonne(&niedrig), sonne(&p.book));
    assert!(frei > attika + 0.1, "{frei} m² bei 25 cm, {attika} m² bei 1 m Attika");
}
#[test]
fn hydraulic_reference_and_excluded_results() {
    let params = Settings::example().values(4).unwrap();
    let seg = Segment {
        id: 1,
        parent: 1,
        child: 2,
        air: false,
        size_mm: [20., 20.],
        length_m: 10.,
        load: 5.,
        design: 5.,
        unit: "l/h".into(),
    };
    let loss = stroemung::loss(&seg, 1., &params).unwrap();
    // Unabhängig über Hagen-Poiseuille. Toleranz 1e-7 Pa für den synthetischen Testfall.
    let dp = 128. * 0.000998 * 10. * (5. / 3_600_000.) / (std::f64::consts::PI * 0.02_f64.powi(4));
    near(loss.section_pa, dp);
    assert!(stroemung::factor(70000., 0.001, 0).is_err());
    assert!(stroemung::factor(3000., 0.001, 50).is_err());
    let d = crate::beispiel::haus();
    let mut b = Book::default();
    b.network = crate::netze::analyse::example(&b);
    let run = Run::new(&rechenstand::planmodell(&d,&b), &Settings::example(), &d, &b);
    let f = run.flow.unwrap();
    for rows in f.values() {
        let rows = rows.as_ref().unwrap();
        assert_eq!(rows.len(), 3);
        near(
            rows[0].computed[0].section_pa + rows[1].computed[0].section_pa,
            rows[1].computed[0].path_pa,
        );
        assert!(rows[1].computed[1].path_pa < rows[1].computed[0].path_pa);
    }
}
#[test]
fn settings_saved_undo_revisions_and_recompute() {
    let mut p = Plan::new(&Context::default());
    p.sample_house();
    let mut editor = Editor::start(&p.doc, &p.book);
    editor.draft = Settings::example();
    editor.calculate().unwrap();
    editor.apply(&mut p).unwrap();
    let mut m = Model::from_plan(&p.doc, &p.book);
    assert!(p.book.analysis.current(&m));
    assert!(m.gaps.is_empty());
    let h = p.book.house.as_mut().unwrap();
    h.switch(&mut p.doc, 1);
    m = Model::from_plan(&p.doc, &p.book);
    assert!(p.book.analysis.current(&m));
    let s = &p.book.analysis;
    let run = Run::new(&m, s, &p.doc, &p.book);
    assert!(run.heat.is_ok());
    p.doc.items[0].thick += 0.01;
    let changed = Model::from_plan(&p.doc, &p.book);
    assert!(!s.current(&changed));
    let v: serde_json::Value =
        serde_json::from_str(&report(&changed, s, Some(&run)).unwrap()).unwrap();
    assert!(v["results"].is_null());
    assert_eq!(v["stale"], true);
    p.history(false);
    assert!(p.book.analysis.is_empty());
}
#[test]
fn analysis_tabs_fit_two_desktops() {
    for size in [vec2(1024., 620.), vec2(1440., 900.)] {
        let ctx = Context::default();
        let mut p = Plan::new(&ctx);
        p.sample_house();
        p.sample_analysis();
        p.open_analysis();
        let screen = Rect::from_min_size(Pos2::ZERO, size);
        for (tab, label) in [
            "Zonengrenzen",
            "Transmission im Nutzungszeitraum",
            "Sonnenhöhe",
            "Druckverlust je Flussweg",
            "Folgen der Änderungen",
        ]
        .into_iter()
        .enumerate()
        {
            p.analysis.tab = tab;
            let mut result = None;
            for _ in 0..5 {
                result = Some(ctx.run(
                    RawInput {
                        screen_rect: Some(screen),
                        focused: true,
                        ..Default::default()
                    },
                    |ctx| p.analysis_ui(ctx),
                ));
            }
            let shapes = result.unwrap().shapes;
            for text in ["Analyse", "Übernehmen", label] {
                assert!(
                    shapes.iter().any(|s| {
                        let Shape::Text(t) = &s.shape else {
                            return false;
                        };
                        let r = Rect::from_min_size(t.pos, t.galley.size());
                        t.galley.text() == text
                            && screen.contains_rect(r)
                            && s.clip_rect.expand(1.).contains_rect(r)
                    }),
                    "{text} sichtbar bei {size:?}"
                );
            }
        }
    }
}
#[test]
fn larger_window_retains_derived_evidence_after_saving() {
    let b = Book::default();
    let mut d = two();
    let before = Model::from_plan(&d, &b);
    let mut s = Settings::example();
    s.mark(&before);
    let id = s.history[0].id.clone();
    d.items[5].a.x += 0.25;
    crate::kern::validate(&d).unwrap();
    let m = Model::from_plan(&d, &b);
    let change = folgen::delta(&m, &s).unwrap();
    assert!(!change.current);
    assert_eq!(change.baseline, id);
    assert_eq!(change.rows.len(), 1);
    let row = &change.rows[0];
    assert_eq!(row.scope, folgen::Scope::Window);
    assert_eq!(row.reference, "item/6");
    assert!(row.changes.contains(&"Breite · 1 m → 1,25 m".to_owned()));
    assert!(row.changes.contains(&"Fläche · 1 m² → 1,25 m²".to_owned()));
    assert!(row.checks.iter().any(|t| t.contains("Transmission")));
    let out = report(&m, &s, None).unwrap();
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["changes"]["rows"][0]["reference"], "item/6");
    assert!(v["results"].is_null());
    s.mark(&m);
    let saved = serde_json::to_string(&s).unwrap();
    let mut s: Settings = serde_json::from_str(&saved).unwrap();
    let confirmed = folgen::delta(&m, &s).unwrap();
    assert!(confirmed.current && confirmed.historical);
    assert_eq!(confirmed.baseline, id);
    s.groups[0].values[3].number = Some(190.);
    let diff = folgen::delta(&m, &s).unwrap();
    assert!(!diff.current);
    assert_eq!(diff.rows[0].scope, folgen::Scope::Heat);
    assert!(diff.rows[0]
        .changes
        .iter()
        .any(|t| t.contains("160 mm → 190 mm")));
    s.history[0].id.clear();
    assert!(folgen::delta(&m, &s).is_err());
}
#[test]
fn local_priorities_cannot_invent_values_skip_changes_or_approve() {
    use folgen::parse;
    let valid = r#"{"p01":{"priority":3,"first":2},"p02":{"priority":1,"first":1}}"#;
    assert_eq!(parse(valid, 2).unwrap()[0].id, 2);
    assert!(parse(valid, 3).is_err());
    for bad in [
        r#"{"p01":{"priority":1,"first":2,"approved":true}}"#,
        r#"{"p01":{"priority":1,"first":2},"value":42}"#,
        r#"{"p01":{"priority":1,"first":2},"p01":{"priority":1,"first":1}}"#,
        r#"{"p02":{"priority":2,"first":2}}"#,
        r#"{"p01":{"priority":4,"first":2}}"#,
        r#"{"p01":{"priority":1,"first":0}}"#,
        r#"{"p01":{"priority":1,"first":1}} {}"#,
        r#"{"order":[{"id":1,"first":1,"approved":true}]}"#,
        r#"{"order":[{"id":1,"first":1}],"approved":true}"#,
        r#"{"order":[{"id":1,"first":1,"value":12.5}]}"#,
        r#"{"order":[{"id":1,"first":3}]}"#,
        r#"{"order":[{"id":3,"first":1}]}"#,
        r#"{"order":[{"id":1,"first":1},{"id":1,"first":1}]}"#,
    ] {
        assert!(parse(bad, 1).is_err());
    }
}
#[test]
fn feste_prueffelder_bleiben_vollstaendig_und_bei_gleichstand_stabil() {
    for count in [1, 2, 9, 10, 24] {
        let schema = folgen::schema(count);
        let keys = schema["required"].as_array().unwrap();
        assert_eq!(keys.len(), count);
        assert_eq!(schema["properties"].as_object().unwrap().len(), count);
        let fields = keys
            .iter()
            .rev()
            .map(|k| format!(r#"{k}:{{"priority":2,"first":2}}"#))
            .collect::<Vec<_>>()
            .join(",");
        let order = folgen::parse(&format!("{{{fields}}}"), count).unwrap();
        assert!(order
            .iter()
            .enumerate()
            .all(|(i, p)| p.id == i + 1 && p.first == 2));
    }
}

/// BIM-47: Fläche und Volumen der Zonen ohne den Schornstein, siehe
/// `Test/BIM-47/Handrechnung.md`, Abschnitt 7.
#[test]
fn zonen_ohne_schornstein() {
    use crate::fensterprobe::{kellerbild, schornsteinbild};
    let mut p = Box::new(crate::app::Plan::new(&Context::default()));
    let (doc, book) = kellerbild::am_hang();
    p.load_project(doc, book, "BIM-47");
    schornsteinbild::dach(&mut p);
    schornsteinbild::tu(&mut p, &schornsteinbild::zug());
    let m = Model::from_plan(&p.doc, &p.book);
    assert_eq!(m.zones.len(), 2);
    assert!(m.zones.iter().all(|z| (z.area - 69.3664).abs() < 1e-6));
    assert!((m.zones[0].volume - 159.54272).abs() < 1e-6);
}
