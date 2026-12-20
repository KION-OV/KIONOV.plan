//! Synthetisches Haus mit gleicher Kamera in vier verschiedenen Ausgaben.
use super::*;
fn select_position(scene: &Scene, shot: &Shot, dir: &Path) -> R<(f32, f32, u32)> {
    use std::collections::BTreeMap;
    let mut groups = BTreeMap::<u32, (usize, f32, f32)>::new();
    for y in 0..180 {
        for x in 0..288 {
            let u = (x as f32 + 0.5) / 288.;
            let v = (y as f32 + 0.5) / 180.;
            if let Ok(k) = scene.tree.pick_field(shot, u, v) {
                let hit = groups.entry(k).or_default();
                if hit.0 == 0 || hit.0.count_ones() == 1 {
                    hit.1 = u;
                    hit.2 = v
                }
                hit.0 += 1;
            }
        }
    }
    let mut all = vec![];
    let mut candidates = vec![];
    for (field, (n, u, v)) in groups {
        let q = scene.tree.region(field)?;
        let [w, h] = q.span();
        if n > 15 {
            all.push(json!({"field":field,"pixels":n,"size":[w,h],"lo":q.min,"hi":q.max,"probe":[u,v],"faces":q.count}));
        }
        if q.min.0 > 15.99 && q.max.0 > 16. && q.min.1 < -7.7 && q.max.1 > -2. && w > 4. && h > 1.8
        {
            candidates.push((n, u, v, field))
        }
    }
    store(dir, "Felder.json", &json!(all))?;
    let (_, u, v, id) = candidates
        .into_iter()
        .max_by_key(|r| r.0)
        .ok_or("Kein Anbaufeld. Sichtflächen prüfen.")?;
    Ok((u, v, id))
}
pub(super) fn exercise(dir: &Path, ai: bool, cycles: bool) -> R<Value> {
    let c = Context::default();
    let mut p = Plan::new(&c);
    house(&mut p)?;
    let before = (p.doc.clone(), p.book.clone());
    let mut w = Session::new(&p, auftrag::PANEL_EXAMPLE)?;
    w.landscape();
    let adapter = if cycles { None } else { Some(gpu::bench()?) };
    let device = adapter.as_ref().map(|x| x.adapter.clone());
    let stop = AtomicBool::new(false);
    let rows = AtomicU32::new(0);
    let at = Instant::now();
    let scene = Arc::new(Scene::new(&w.source, w.scope, adapter, &stop)?);
    let setup = at.elapsed().as_secs_f32() * 1000.;
    let start = w.recipe;
    let shot = Shot::new(&scene.m, start, 1280, Quality::Still)?;
    let (sx, sy, side) = select_position(&scene, &shot, dir)?;
    let (u, v, field, band) = if std::env::args_os().any(|a| a == "--feld-seite-test") {
        (sx, sy, side, None)
    } else {
        let [u, v, _] = shot
            .frame
            .project(bildkern::V(14., -8.18, 2.77))
            .ok_or("Anbau liegt hinter der Kamera.")?;
        let n = scene.tree.pick_field(&shot, u, v)?;
        let r = scene.tree.region(n)?.all;
        check(
            r.size()[0] > 16. && r.axis[0] > 0.999,
            "Bündige Front nicht zusammengefasst.",
        )?;
        let b = bildkern::fassade::Band {
            span: [r.span[1] - 4., r.span[1]],
            level: [-0.18, 3.],
            ..r
        };
        scene.tree.check_band(n, b)?;
        (u, v, n, Some(b))
    };
    w.scene = Some(scene.clone());
    w.retry = false;
    w.select_at(&shot, u, v)?;
    w.set_band(band)?;
    check(
        w.finish.field == Some(field) && w.recipe == start,
        "Die Auswahl hat einen Belag vorweggenommen.",
    )?;
    w.refinish(Some(Plaster::Wood))?;
    let manual = w.recipe;
    w.history(false);
    check(
        w.recipe == start,
        "Der Anstrich blieb nach Rücknahme erhalten.",
    )?;
    let packet = w.packet()?;
    check(
        w.remote.stage(&p.konto, packet).is_err(),
        "Das Testhaus darf keinen Kontozugang haben.",
    )?;
    let t = Instant::now();
    let o = if ai {
        auftrag::local_at(None, w.task.clone(), start, true, Some(field), band, &stop)?.1
    } else {
        auftrag::field_fixture(&w.task, start, field, band)?
    };
    let seconds = t.elapsed().as_secs_f64();
    store(
        dir,
        "Anstrich.json",
        &json!({"proposal":o,"hand":manual,"seconds":seconds}),
    )?;
    check(
        o.after == manual,
        "KI und manuelle Materialwahl unterscheiden sich.",
    )?;
    w.select_field(None)?;
    let stale = w
        .receive(o.clone())
        .expect_err("Andere Auswahl akzeptiert.");
    w.select_at(&shot, u, v)?;
    if band.is_some() {
        check(
            w.receive(o.clone()).is_err(),
            "Freigabe trotz neuer Materialgrenze.",
        )?
    }
    w.set_band(band)?;
    w.receive(o.clone())?;
    w.decide(false)?;
    check(w.recipe == start, "Abgelehnter Auftrag sichtbar.")?;
    w.receive(o.clone())?;
    let mut forged = w.recipe;
    forged.paint.trim = Trim::White;
    let mut corrupted = o.clone();
    corrupted.after = forged;
    check(
        corrupted.validate().is_err(),
        "Die KI darf keine Rahmen außerhalb der Auswahl ändern.",
    )?;
    let prev = w.recipe;
    w.recipe = forged;
    w.edit(prev, false);
    check(w.recipe == prev, "Rahmenänderung trotz Sperre.")?;
    w.refinish(Some(Plaster::Clay))?;
    let corrected = w.recipe;
    w.decide(true)?;
    w.history(false);
    check(
        w.recipe == start,
        "Kamera und Beläge widersprechen der Ausgangsvariante.",
    )?;
    w.history(true);
    check(
        w.recipe == corrected,
        "Wiederholen hat Zuordnungen verloren.",
    )?;
    let meta = w.area_name();
    let mut both = manual;
    if band.is_some() {
        w.select_field(Some(side))?;
        w.refinish(Some(Plaster::Wood))?;
        both.paint.surfaces.assign(side, Some(Plaster::Wood))?;
        check(
            w.recipe.paint.surfaces.get(side) == Some(Plaster::Wood)
                && w.recipe.paint.surfaces.band(field) == band,
            "Zweite Auswahl hat die erste überschrieben.",
        )?;
    }
    let mut report = json!({"field":field,"side":side,"band":band,"name":meta,"pixel":[u,v],"setup_ms":setup,"hash":scene.hash,
       "objects":w.source.count(w.scope),"camera":shot.frame,"model":scene.m.faces.len(),"device":device,
       "stale":stale,"seconds":seconds,"proposal":o,"corrected":corrected});
    let mut pictures = Vec::new();
    if cycles {
        let opt = bildkern::cycles::Options {
            samples: 18,
            clean: true,
            threads: 4,
        };
        for r in [start, both] {
            let s = Shot::new(&scene.m, r, 1440, Quality::Still)?;
            let begin = Instant::now();
            let image =
                bildkern::cycles::render(dir, &scene.m, &s, Quality::Still, opt, &stop, &rows)?;
            pictures.push(proof(
                &scene,
                &image,
                dir,
                begin.elapsed().as_secs_f32() * 1000.,
            )?);
            if r == both {
                bildkern::cycles::studio(dir, &scene.m, &s, opt, &stop, &rows)?;
            }
            store(dir, "Zwischenstand.json", &json!(pictures))?;
        }
    } else {
        let mut masks = Vec::new();
        for (i, (recipe, quality, long)) in [
            (start, Quality::Motion, 800),
            (manual, Quality::Motion, 800),
            (start, Quality::Still, 1280),
            (manual, Quality::Still, 1280),
            (corrected, Quality::Still, 1280),
            (o.after, Quality::Still, 1280),
            (both, Quality::Still, 1280),
        ]
        .into_iter()
        .enumerate()
        {
            let shot = Shot::new(&scene.m, recipe, long, quality)?;
            let t = Instant::now();
            let (rgb, route) = scene.draw(&shot, true, &stop, &rows)?;
            let ms = t.elapsed().as_secs_f32() * 1000.;
            check(route == Route::Gpu, "GPU im Test nicht verfügbar.")?;
            let img = Image::from_raster(&scene.m, &shot, route, quality, rgb)?;
            let card = proof(&scene, &img, dir, ms)?;
            pictures.push(card);
            if i == 0 || i == 2 {
                let [width, height, _, _] = shot.params.output;
                let mut dst = Vec::with_capacity(width as usize * height as usize);
                let mut visible = vec![];
                for y in 0..height {
                    for x in 0..width {
                        let a = (x as f32 + 0.5) / width as f32;
                        let b = (y as f32 + 0.5) / height as f32;
                        let code = scene
                            .tree
                            .front(&shot, a, b)
                            .map(|t| {
                                if t.field == field {
                                    let (o, d) = shot.frame.ray(a, b);
                                    if band.is_none_or(|clip| {
                                        t.intersection(o, d, 2e6)
                                            .is_some_and(|s| clip.contains(o + d * s))
                                    }) {
                                        255
                                    } else {
                                        254
                                    }
                                } else if t.field == side {
                                    253
                                } else {
                                    t.role as u8 + 1
                                }
                            })
                            .unwrap_or(0);
                        if i == 2 {
                            // Unabhängig vom GPU-Bild die tatsächlich sichtbaren
                            // Teilstrahlen mit derselben Viererabtastung auswerten.
                            let mut n = 0;
                            {
                                for (dx, dy) in [
                                    (0.375, 0.125),
                                    (0.875, 0.375),
                                    (0.125, 0.625),
                                    (0.625, 0.875),
                                ] {
                                    let u = (x as f32 + dx) / width as f32;
                                    let v = (y as f32 + dy) / height as f32;
                                    if scene.tree.front(&shot, u, v).is_some_and(|t| {
                                        t.field == field
                                            && band.is_none_or(|clip| {
                                                let (o, d) = shot.frame.ray(u, v);
                                                t.intersection(o, d, 2e6)
                                                    .is_some_and(|s| clip.contains(o + d * s))
                                            })
                                    }) {
                                        n += 1;
                                    }
                                }
                            }
                            visible.push(n)
                        }
                        dst.push(code)
                    }
                }
                if i == 2 {
                    fs::write(dir.join("Abtastung.bin"), &visible).map_err(|e| e.to_string())?
                }
                let file = format!("Sicht-{long}.bin");
                fs::write(dir.join(&file), &dst).map_err(|e| e.to_string())?;
                masks.push(json!({"file":file,"wh":[width,height],"field":dst.iter().filter(|v|**v==255).count()}));
            }
            if i == 3 || i == 4 {
                pictures.push(cpu(&scene, dir, recipe, long, quality)?)
            }
            store(dir, "Zwischenstand.json", &json!(pictures))?;
        }
        report["masks"] = json!(masks);
    }
    report["images"] = json!(pictures);
    check(
        (p.doc, p.book) == before && scene.hash == scene.m.hash(),
        "Materialauftrag hat das Modell überschrieben.",
    )?;
    Ok(report)
}
