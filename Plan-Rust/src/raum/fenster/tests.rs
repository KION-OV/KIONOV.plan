use super::super::{aenderung::Change, scene_at, storey_scene, V};
use super::*;
use crate::kern::Pt;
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
    assert!(s.scene.decks[0].wells.len() == 1);
    p.select(Some(124));
    p.aim_selection();
    assert!(p.view.target.is_some());
    assert!(p.switch_floor(0));
    assert!(p.view.target.is_none());
    assert!(p.view.single);
    assert!(!src.matches(&p));
    assert!(Source::new(&p).build(None).scene.decks[0].wells.is_empty());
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

/// Haus am Hof mit ausgestattetem Fenster, Fußbodenaufbau, Stütze, Fassade,
/// Luftraum und Solaranlage auf einem Dach.
fn ausgestattet() -> Plan {
    let mut p = crate::teilgeschoss::plattentest::haus_ohne_decken();
    fenster_ausstatten(&mut p);
    fussboden(&mut p);
    stuetze(&mut p);
    fassade(&mut p);
    crate::teilgeschoss::Auftrag::Bereich {
        art: crate::teilgeschoss::Art::Luftraum,
        ebene: 0,
        bis: None,
        kontur: vec![Pt::new(0.5, 0.5), Pt::new(4., 0.5), Pt::new(4., 2.5), Pt::new(0.5, 2.5)],
    }
    .ausfuehren(&mut p)
    .unwrap();
    crate::solar::tests::anlage(&mut p); // BIM-22
    crate::dacheinbau::tests::im_satteldach(&mut p); // BIM-24
    crate::vorbau::tests::vordach_ansetzen(&mut p); // BIM-38
    rinne(&mut p); // BIM-13
    crate::dachsicherheit::tests::anlage(&mut p); // BIM-26
    crate::flachdach::tests::anlage(&mut p); // BIM-25
    crate::erschliessung::tests::schacht_setzen(&mut p, Pt::new(4.6, 0.6), Pt::new(5.4, 1.2)); // BIM-16
    crate::keller::tests::ausstatten(&mut p); // BIM-37
    crate::schornstein::tests::ausstatten(&mut p); // BIM-37
    crate::fussbodenheizung::tests::ausstatten(&mut p); // HEI-03
    crate::fensterprobe::achsenbild::teilraster().ausfuehren(&mut p).unwrap(); // BIM-33
    crate::glaswand::tests::trennwand(&mut p); // BIM-39
    crate::hausgruppe::tests::nachbar(&mut p); // BIM-40
    crate::halle::tests::halle_setzen(&mut p); // BIM-42
    crate::balkon::tests::terrasse_setzen(&mut p, Pt::new(-4., -4.), Pt::new(-2., -2.)); // BIM-32
    crate::aussenleitungen::tests::kanal_setzen(&mut p); // LAND-10
    crate::durchbruch::tests::wand_oeffnen(&mut p); // KOD-06
    p.bau.cap = true;
    p
}
/// BIM-13: Rinne vor der ersten Traufe.
fn rinne(p: &mut Plan) {
    use crate::baukoerper::dach::{daecher, rand, Aenderung};
    let d = daecher(&p.book)[0].clone();
    let a = rand::abschnitte(&d.flaechen().unwrap())[0];
    let masse = crate::regenwasser::Rinnenmass {
        bauform: Some(crate::regenwasser::Bauform::Halbrund),
        breite: Some(150.),
        ..Default::default()
    };
    p.dach_setzen(Aenderung::Rinne { dach: d.id, teil: a.teil, kante: a.kante, masse }).unwrap();
}
fn fenster_ausstatten(p: &mut Plan) {
    let bauart = crate::oeffnung::standard(crate::kern::Kind::Window);
    let a = crate::oeffnung::vorlage(bauart).unwrap().ausstattung();
    p.book.oeffnungen.0.insert(21, a);
    // DET-05: abweichende Fuge am Sturz.
    let freiraum = crate::anschlusskante::Freiraum { fuge_oben: Some(35.), ..Default::default() };
    let setzen = crate::anschlusskante::Befehl::Setzen { teil: 21, freiraum };
    p.book = setzen.anwenden(&p.doc, &p.book).unwrap().0;
}
fn fussboden(p: &mut Plan) {
    crate::ausbau::Auftrag::Anlegen {
        ebene: 0,
        typ: "FB-01".into(),
        ort: crate::ausbau::Ort::Raum { punkt: Pt::new(5., 1.6) },
        waende: vec![],
    }
    .ausfuehren(p)
    .unwrap();
}
fn stuetze(p: &mut Plan) {
    crate::stuetze::Auftrag::Stuetzen {
        ebene: 0,
        typ: crate::stuetze::STANDARD_STUETZE.into(),
        punkte: vec![Pt::new(10., 5.)],
        drehung: 0.,
    }
    .ausfuehren(p)
    .unwrap();
}
/// BIM-15: Bekleidung vor der Wand mit dem ausgestatteten Fenster.
fn fassade(p: &mut Plan) {
    let wand = p.doc.items.iter().find(|i| i.id == 21).unwrap().host;
    crate::fassade::auftrag::Auftrag::Anlegen { wand, typ: "FA-01".into(), seite: None }
        .ausfuehren(p)
        .unwrap();
}
/// Körper, Scheiben, freie Dreiecke, Platten und Bodenflächen als Zahlenfolge.
fn abdruck(s: &Scene) -> Vec<u32> {
    fn punkte(out: &mut Vec<u32>, q: &[V]) {
        out.push(q.len() as u32);
        out.extend(q.iter().flat_map(|v| [v.0, v.1, v.2]).map(f32::to_bits));
    }
    fn farbe(out: &mut Vec<u32>, c: [u8; 3]) {
        out.extend(c.map(u32::from));
    }
    let mut out = vec![
        s.bricks.len() as u32,
        s.panes.len() as u32,
        s.volumes.len() as u32,
        s.decks.len() as u32,
    ];
    for b in &s.bricks {
        punkte(&mut out, &b.floor);
        out.push(b.top.to_bits());
        farbe(&mut out, b.color);
    }
    for g in &s.panes {
        punkte(&mut out, &g.corners);
    }
    for (tri, c) in &s.volumes {
        punkte(&mut out, tri);
        farbe(&mut out, *c);
    }
    for d in &s.decks {
        punkte(&mut out, &d.outline);
        for t in &d.triangles {
            punkte(&mut out, t);
        }
        for (rand, _) in &d.luft {
            punkte(&mut out, rand);
        }
        for f in d.finish.iter().flat_map(|f| f.iter()) {
            punkte(&mut out, &f.triangle);
            farbe(&mut out, f.color([0; 3]));
        }
    }
    out
}
/// Szene des Fensters, gebildet aus dem verkürzten Auftrag.
fn fensterbild(p: &Plan) -> Vec<u32> {
    abdruck(&Source::for_view(p, true).build(None).scene)
}
/// Dieselbe Ansicht aus dem vollständigen Projekt.
fn projektbild(p: &Plan) -> Vec<u32> {
    abdruck(&match &p.book.house {
        Some(h) if p.view.single => {
            storey_scene(&p.doc, h, None, p.bau.gap, false, &p.book, true, scene_at)
        }
        _ => prepare(&p.doc, &p.book, None, p.bau.gap, p.bau.cap),
    })
}

/// Der Auftrag kopiert nur einen Teil des Projekts. Fehlt darin ein Feld, das
/// die Szene liest, weicht das Fenster vom Projekt ab oder bleibt veraltet.
/// Neue Bauteile mit 3D-Körper hier in `ausgestattet` und `felder` ergänzen.
#[test]
fn jedes_feld_der_szene_steht_im_auftrag() {
    let mut p = ausgestattet();
    let voll = p.book.clone();
    let felder: [(&str, fn(&mut Book)); 22] = [
        ("oeffnungen", |b| b.oeffnungen = Default::default()),
        ("freiraeume", |b| b.freiraeume = Default::default()),
        ("ausbau", |b| b.ausbau = Default::default()),
        ("tragwerk", |b| b.tragwerk = Default::default()),
        ("teilebenen", |b| b.teilebenen = Default::default()),
        ("fassaden", |b| b.fassaden = Default::default()),
        ("solar", |b| b.solar = Default::default()), // BIM-22
        ("dacheinbauten", |b| b.dacheinbauten = Default::default()), // BIM-24
        ("vorbauten", |b| b.vorbauten = Default::default()), // BIM-38
        ("dachsicherheit", |b| b.dachsicherheit = Default::default()), // BIM-26
        ("flachdach", |b| b.flachdach = Default::default()), // BIM-25
        ("erschliessung", |b| b.erschliessung = Default::default()), // BIM-16
        ("achsen", |b| b.achsen = Default::default()), // BIM-33
        ("hallenbau", |b| b.hallenbau = Default::default()), // BIM-42
        ("balkone", |b| b.balkone = Default::default()), // BIM-32
        ("aussenleitungen", |b| b.aussenleitungen = Default::default()), // LAND-10
        ("keller", |b| b.keller = Default::default()), // BIM-37
        ("schornsteine", |b| b.schornsteine = Default::default()), // BIM-37
        ("fussbodenheizung", |b| b.fussbodenheizung = Default::default()), // HEI-03
        ("regenwasser", |b| b.regenwasser = Default::default()), // BIM-13
        ("glaswaende", |b| b.glaswaende = Default::default()), // BIM-39
        ("hausgruppe", |b| b.hausgruppe = Default::default()), // BIM-40
        ("durchbrueche", |b| b.durchbrueche = Default::default()), // KOD-06
    ];
    for single in [false, true] {
        p.view.single = single;
        let auftrag = Source::for_view(&p, true);
        let ganz = abdruck(&auftrag.build(None).scene);
        assert!(ganz == projektbild(&p), "Fenster und Projekt, Einzelgeschoss {single}");
        for (name, leeren) in felder {
            leeren(&mut p.book);
            assert!(!auftrag.matches(&p), "{name}: Änderung bleibt unbemerkt");
            let ohne = fensterbild(&p);
            assert!(ohne == projektbild(&p), "{name}: Fenster und Projekt");
            // Der Luftraum öffnet die Platte darüber, die im Einzelgeschoss fehlt.
            if !single {
                assert!(ohne != ganz, "{name}: ohne Wirkung in 3D");
            }
            p.book = voll.clone();
            assert!(auftrag.matches(&p), "{name}");
        }
    }
}

/// Beläge aus dem Raumbuch und das Bodenprofil an der Tür färben die Böden.
#[test]
fn raumbelag_und_bodenprofil_stehen_im_auftrag() -> Result<(), String> {
    let mut p = Box::new(Plan::new(&Context::default()));
    p.kitchen_wall_case()?;
    p.kitchen_door(900)?;
    p.threshold_manual(Some(crate::platte::boden::schwelle::Profile::Cork))?;
    p.view.single = false;
    let auftrag = Source::for_view(&p, true);
    let scene = auftrag.build(None).scene;
    assert!(abdruck(&scene) == projektbild(&p));
    let kork = |s: &Scene| {
        s.decks
            .iter()
            .filter_map(|d| d.finish.as_ref())
            .flat_map(|f| f.iter())
            .any(|f| f.color([0; 3]) == [149, 107, 63])
    };
    assert!(kork(&scene));
    let voll = p.book.clone();
    p.book.thresholds.clear();
    assert!(!auftrag.matches(&p));
    assert!(!kork(&Source::for_view(&p, true).build(None).scene));
    p.book = voll.clone();
    p.book.rooms = Default::default();
    assert!(!auftrag.matches(&p));
    assert!(fensterbild(&p) == projektbild(&p));
    p.book = voll;
    assert!(auftrag.matches(&p));
    Ok(())
}

#[test]
fn stuetze_und_ausbau_erscheinen_auch_ohne_gebaeude() {
    let schritte: [(&str, fn(&mut Plan)); 2] = [("Stütze", stuetze), ("Ausbau", fussboden)];
    for (name, setzen) in schritte {
        let mut p = Plan::new(&Context::default());
        p.replace(crate::beispiel::haus(), "Ohne Gebäude");
        p.book.house = None;
        assert!(Source::for_view(&p, true).build(None).scene.volumes.is_empty());
        setzen(&mut p);
        assert!(!Source::for_view(&p, true).build(None).scene.volumes.is_empty(), "{name}");
        assert!(fensterbild(&p) == projektbild(&p), "{name}");
    }
}

/// Die Teilaktualisierung tauscht nur die Wand. Ausstattung und Innenausbau
/// folgen der versetzten Öffnung nur über den vollen Aufbau.
#[test]
fn versetzte_oeffnung_mit_ausstattung_oder_ausbau_baut_die_szene_neu() {
    let mut p = crate::teilgeschoss::plattentest::haus_ohne_decken();
    let teilweise = |p: &mut Plan, dx: f64| {
        let scene = Source::for_view(p, true).build(None).scene;
        assert!(p.execute(&[crate::kern::Op::Move { id: 21, dx, dy: 0. }]), "{:?}", p.notice);
        let delta = p.back.last().unwrap().scene_delta(true).unwrap();
        Change::build(&scene, &p.doc, &p.book, None, p.bau.gap, &delta).is_some()
    };
    assert!(teilweise(&mut p, 0.1), "ohne Ausstattung genügt die Wand");
    fenster_ausstatten(&mut p);
    assert!(!teilweise(&mut p, -0.1));
    p.book.oeffnungen = Default::default();
    assert!(teilweise(&mut p, 0.1));
    fussboden(&mut p);
    assert!(!teilweise(&mut p, -0.1));
}
