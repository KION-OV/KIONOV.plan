use super::*;
use eframe::egui::{vec2, Color32};

#[test]
fn schrager_schacht_bleibt_in_gesamtansicht_und_eg_nach_speichern() {
    let c = Context::default();
    let mut p = Plan::new(&c);
    crate::profilbau::schnitt::house_view(&mut p, false).unwrap();
    let folder = std::env::temp_dir().join(crate::ausgabe::uid());
    std::fs::create_dir(&folder).unwrap();
    let file = folder.join("Schnitt.kplan");
    p.save_to(&file, "kplan").unwrap();
    let actual = check_cut_scene(&p).unwrap();
    let (d, b, _) = crate::modellkern::load(&file).unwrap();
    let mut loaded = Plan::new(&c);
    loaded.show_residence(d, b);
    let restored = check_cut_scene(&loaded).unwrap();
    assert_eq!(actual, restored);
    assert!(actual["haus"][0].as_u64().unwrap() > actual["geschoss"][0].as_u64().unwrap());
    for first in [false, true] {
        let src = Source::for_view(&loaded, first);
        assert!(src.matches(&loaded));
        let cuts = std::mem::take(&mut loaded.book.cuts);
        assert!(!src.matches(&loaded));
        loaded.book.cuts = cuts;
        let entry = loaded.book.cuts.0.values_mut().next().unwrap();
        entry.offset[0] += 0.12;
        assert!(!src.matches(&loaded));
    }
    p.history(false);
    assert!(p.book.cuts.is_empty());
    p.history(true);
    assert_eq!(check_cut_scene(&p).unwrap(), actual);
    let _ = std::fs::remove_file(file);
    let _ = std::fs::remove_dir(folder);
}

#[test]
fn old_scene_results_never_replace_a_new_model_or_a_finished_image() {
    let c = Context::default();
    let mut p = Plan::new(&c);
    p.sample_house();
    let mut v = Viewport::default();
    let area = vec2(180., 112.);
    let key = Frame::new(&p, 0, area, true);
    let image = || ColorImage::new([2, 2], Color32::BLUE);
    v.desired = Some(key);
    v.accept(&c, key, image(), true);
    assert_eq!(v.shown, Some((key, true)));
    v.invalidate();
    assert!(v.image.is_none());
    let current = Frame::new(&p, v.epoch, area, true);
    v.desired = Some(current);
    v.accept(&c, key, image(), false);
    v.accept(&c, key, image(), true);
    assert!(v.image.is_none());
    let former = Frame {
        yaw: current.yaw + 0.3,
        ..current
    };
    v.accept(&c, former, image(), false);
    assert!(v.image.is_none());
    v.accept(&c, current, image(), false);
    v.accept(&c, former, image(), true);
    v.accept(&c, current, image(), true);
    assert!(v.settled());
    assert_eq!(v.previews, 1);
}

#[test]
fn ziel_in_3d_folgt_der_auswahl_und_nur_das_aktive_geschoss_ist_sichtbar() {
    let c = Context::default();
    let mut p = Plan::new(&c);
    p.sample_house();
    p.select(Some(21));
    let before = (p.doc.clone(), p.book.clone());
    let full = Source::new(&p);
    p.aim_selection();
    let t = p.view.target.unwrap();
    assert!(p.view.single);
    assert!(!full.matches(&p));
    let src = Source::new(&p);
    let sc = src.build(None);
    assert_eq!(sc.scene.decks.len(), 1);
    let [w, h] = [913, 574];
    for yaw in [-3.1, -0.65, -0.04, 0.12, 1.37, 2.1, 3.8] {
        p.view.yaw = yaw;
        for pitch in [0.14, 0.26, 0.59, 1.37] {
            p.view.pitch = pitch;
            let (z, pan) = t.frame(&p, &sc.fast.camera_points, [w, h]);
            let mut camera = Camera::new(&sc.scene, yaw, pitch, w, h);
            camera.adjust(w, h, z, pan);
            let hit = camera.project(t.position(&p));
            assert!((hit.0 - w as f32 * 0.5).abs() < 0.01);
            assert!((hit.1 - h as f32 * 0.5).abs() < 0.01);
        }
    }
    p.view.yaw = 0.;
    p.aim_selection();
    let (z, pan) = t.frame(&p, &sc.fast.camera_points, [w, h]);
    let mut camera = Camera::new(&sc.scene, p.view.yaw, p.view.pitch, w, h);
    camera.adjust(w, h, z, pan);
    let hit = super::super::treffer::pick(&p, &sc.scene, &camera, w as f32 * 0.5, h as f32 * 0.5);
    assert_eq!(hit, Some((0, 21)));
    p.view.home();
    assert!(!p.view.single && p.view.target.is_none() && full.matches(&p));
    assert_eq!((&p.doc, &p.book), (&before.0, &before.1));
}
#[test]
fn lokale_projektion_traegt_das_detail_auch_an_grossen_koordinaten() {
    let mut p = Plan::new(&Context::default());
    let mut d = crate::beispiel::haus();
    let offset = crate::kern::Pt::new(61457.731, 80340.237);
    for o in &mut d.items {
        o.a = o.a + offset;
        o.b = o.b + offset;
    }
    p.replace(d, "Position");
    p.select(Some(21));
    p.aim_selection();
    let sc = Source::new(&p).build(None);
    let t = p.view.target.unwrap();
    let [w, h] = [1223, 891];
    for scale in [0.4, 1., 2., 8.] {
        p.view.zoom = scale;
        p.view.pan = [0.1, -0.04];
        let (zoom, pan) = t.frame(&p, &sc.fast.camera_points, [w, h]);
        let mut cam = Camera::new(&sc.scene, p.view.yaw, p.view.pitch, w, h);
        cam.adjust(w, h, zoom, pan);
        let at = cam.project(t.position(&p));
        assert!((at.0 - 0.60 * w as f32).abs() < 0.02);
        assert!((at.1 - 0.46 * h as f32).abs() < 0.02);
    }
}
#[test]
fn einzelgeschoss_hat_nur_eine_platte_und_zeigt_das_treppenloch() {
    let mut p = Plan::new(&Context::default());
    let (d, b) = crate::wohnhaus::project().unwrap();
    p.show_residence(d, b);
    p.view.single = true;
    let src = Source::new(&p);
    let s = src.build(None);
    // Das Wohnhaus hat im aktiven Geschoss Sanitärstrecken. Ohne Netz
    // darf weiterhin kein freier Körper in die Einzelansicht gelangen.
    let mut expected = 0;
    p.book.network.pipe_faces(&p.book,Some(p.book.index()),0.,None,|_,_|expected+=1);
    assert!(expected>0);
    assert_eq!(s.scene.volumes.len(),expected);
    let mut empty=Source::new(&p);
    empty.book.network=Default::default();
    assert!(!empty.matches(&p));
    assert!(empty.build(None).scene.volumes.is_empty());
    assert_eq!(s.scene.decks.len(), 1);
    assert!(s.scene.decks[0].well.is_some());
    p.select(Some(124));
    p.aim_selection();
    assert!(p.view.target.is_some());
    assert!(p.switch_floor(0));
    assert!(p.view.target.is_none());
    assert!(p.view.single);
    assert!(!src.matches(&p));
    assert!(Source::new(&p).build(None).scene.decks[0].well.is_none());
}

#[test]
fn renderauftrag_hat_exakt_die_hoehen_aller_geschossgebundenen_koerper() {
    let c = Context::default();
    let mut p = Plan::new(&c);
    let (d, b) = crate::wohnhaus::project().unwrap();
    p.show_residence(d, b);
    let src = Source::new(&p);
    for v in &p.book.volumes.bodies {
        assert_eq!(v.ix(&p.book), v.ix(&src.book), "{}", v.label);
        assert_eq!(v.z(&p.book), v.z(&src.book), "{}", v.label);
    }
    let built = src.build(None);
    let peak = built
        .scene
        .volumes
        .iter()
        .flat_map(|(q, _)| q.iter())
        .map(|v| v.2)
        .fold(f32::NEG_INFINITY, f32::max);
    let roof = p.book.volumes.bodies.last().unwrap();
    let z = roof.z(&p.book) + roof.summit();
    assert!((peak as f64 - z).abs() < 0.00001, "{peak} statt {z}");
    assert!(peak > 9.0);
    assert!(src.matches(&p));
    p.book.identity = Default::default();
    assert!(!src.matches(&p));
}

#[test]
fn scene_depends_on_floor_roof_model_and_current_proposal() {
    let c = Context::default();
    let mut p = Plan::new(&c);
    p.sample_house();
    let saved = Source::new(&p);
    p.view.yaw += 0.1;
    p.view.zoom = 2.;
    assert!(saved.matches(&p));
    p.bau.gap += 0.5;
    assert!(!saved.matches(&p));
    p.bau.gap = saved.gap;
    p.bau.cap = !saved.cap;
    assert!(!saved.matches(&p));
    p.bau.cap = saved.cap;
    let h = p.book.house.as_mut().unwrap();
    let old = h.levels[1].clear;
    h.levels[1].clear = old + 0.2;
    assert!(!saved.matches(&p));
    p.book.house.as_mut().unwrap().levels[1].clear = old;
    assert!(saved.matches(&p));
    let old = p.sel;
    p.sel = Some(99999);
    assert!(!saved.matches(&p));
    p.sel = old;
    p.doc.items[0].a.x += 0.35;
    assert!(!saved.matches(&p));
}

#[test]
fn latest_view_survives_rapid_changes_and_stops_repainting() {
    let c = Context::default();
    let mut p = Plan::new(&c);
    p.sample_house();
    let mut v = Viewport::default();
    let a = vec2(165., 112.);
    let mut time = 0.;
    let mut tick = |v: &mut Viewport, p: &Plan| {
        time += 0.02;
        let _ = c.run(
            eframe::egui::RawInput {
                time: Some(time),
                ..Default::default()
            },
            |ctx| {
                v.update(ctx, p, a, true).unwrap();
            },
        );
    };
    tick(&mut v, &p);
    p.bau.cap = false;
    tick(&mut v, &p);
    let epoch = v.epoch;
    for _ in 0..15 {
        p.view.yaw += 0.05;
        tick(&mut v, &p);
        assert!(v.full.is_none());
    }
    let start = std::time::Instant::now();
    while !v.settled() && start.elapsed() < Duration::from_secs(8) {
        std::thread::sleep(Duration::from_millis(5));
        tick(&mut v, &p);
    }
    assert!(v.settled());
    assert_eq!(v.shown, Some((Frame::new(&p, epoch, a, true), false)));
    let id = v.image.as_ref().unwrap().id();
    tick(&mut v, &p);
    assert_eq!(v.image.unwrap().id(), id);
    assert!(v.build.is_none() && v.full.is_none());
}

#[test]
fn hanghaus_rohr_3d_geschoss_und_versatz()->Result<(),String>{
    let c=Context::default();
    let mut p=Box::new(Plan::new(&c));
    p.kitchen_wall_case()?;
    let bounds=|source:&Source|{
        let prepared=source.build(None);
        let mut min=f32::INFINITY;
        let mut max=f32::NEG_INFINITY;
        let mut count=0;
        for (tri,ink) in &prepared.scene.volumes {
            if *ink!=[54,91,157]{continue;}
            count+=1;
            for v in tri {min=min.min(v.0);max=max.max(v.0);}
        }
        (count,min,max)
    };
    p.view.single=false;
    let old=bounds(&Source::new(&p));
    assert_eq!(old.0,128);
    p.view.single=true;
    let first=Source::new(&p);
    assert_eq!(bounds(&first),old);
    assert!(p.execute(&[crate::kern::Op::Move{id:9,dx:0.4,dy:0.}]));
    assert!(!first.matches(&p));
    let moved=bounds(&Source::new(&p));
    assert!((moved.1-old.1-0.4).abs()<1e-5,"{old:?} {moved:?}");
    p.history(false);
    assert_eq!(bounds(&Source::new(&p)),old);
    assert!(p.switch_floor(2));
    assert_eq!(bounds(&Source::new(&p)).0,0);
    Ok(())
}
#[test]
fn moebel_nur_aktives_geschoss() -> Result<(), String> {
    let c = Context::default();
    let mut p = Box::new(Plan::new(&c));
    p.furniture_case()?;
    p.view.single = true;
    let empty = Source::new(&p);
    p.furnish_floor(false)?;
    assert!(!empty.matches(&p));
    let expected: usize = p.book.volumes.furniture.iter().map(|f| f.mesh(0.).len()).sum();
    assert!(expected > 100);
    let scene = Source::new(&p).build(None);
    assert_eq!(scene.scene.volumes.len(), expected);
    assert!(p.switch_floor(2));
    assert!(Source::new(&p).build(None).scene.volumes.is_empty());
    Ok(())
}
