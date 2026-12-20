//! Synthetisches Wohnhaus. Alle Bildmessungen verwenden die sichtbare Architektur.
use super::*;
mod flaechen;
use bildkern::licht::{Plaster, Roof, Trim};
use serde_json::{json, Value};
use std::fs;
use std::sync::atomic::{AtomicBool, AtomicU32};
fn check(ok: bool, msg: &str) -> R<()> {
    if ok {
        Ok(())
    } else {
        Err(msg.into())
    }
}
fn store(dir: &Path, name: &str, q: &Value) -> R<()> {
    fs::write(
        dir.join(name),
        serde_json::to_vec_pretty(q).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())
}
pub(super) fn folder(label: &str) -> R<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join(if label.starts_with("Feld") {
        "Test/REN-04"
    } else {
        "Test/REN-02"
    });
    fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    for n in 1..1000 {
        let dir = root.join(format!("{}-{label}-{n:02}", env!("CARGO_PKG_VERSION")));
        match fs::create_dir(&dir) {
            Ok(()) => return Ok(dir),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.to_string()),
        }
    }
    Err("Kein Messordner.".into())
}
fn house(p: &mut Plan) -> R<()> {
    let (d, b) = crate::baukoerper::giebelprobe::demo()?;
    p.show_residence(d, b);
    p.view.overview();
    p.view.yaw = 0.56;
    p.view.pitch = 0.36;
    p.bau.gap = 0.;
    p.bau.cap = true;
    p.perspective = true;
    p.select(None);
    p.notice = None;
    p.ng.auto = false;
    p.ng.open = false;
    Ok(())
}
pub(crate) fn screen(p: &mut Plan, c: &Context, k: usize) -> R<()> {
    if k == 147 || k == 184 {
        p.studio = Editor::default();
        house(p)?;
        p.open_studio("");
        p.studio.landscape();
    }
    let small = c.screen_rect().width() < 1030.;
    let s = p.studio.session.as_mut().ok_or("Bildfenster fehlt.")?;
    s.side = true;
    match k {
        147 => s.side = false,
        148 => s.panel = Panel::Camera,
        149 => s.panel = Panel::Finish,
        150 => {
            s.task = auftrag::EXAMPLE.into();
            s.panel = Panel::Agent;
        }
        151 => {
            s.receive(auftrag::fixture(&s.task, s.recipe)?)?;
            s.side = false;
        }
        152 => {
            s.panel = Panel::Agent;
            s.compare = Compare::After;
        }
        153 => {
            let b = s.recipe;
            s.recipe.paint.trim = Trim::Bronze;
            s.recipe.paint.window_warmth = 0.48;
            s.edit(b, false);
            s.panel = Panel::Agent
        }
        154 => {
            s.decide(true)?;
            s.panel = Panel::File;
            s.engine = Route::Neural;
            s.side = true;
        }
        155 => {
            s.engine = if s.hardware { Route::Gpu } else { Route::Cpu };
            s.size = if s.hardware { 1280 } else { 512 };
            s.start_final(c, None)?;
            s.side = !small;
        }
        156 => {
            s.final_mode = false;
            s.panel = Panel::Camera;
            s.side = false;
            let old = s.recipe;
            s.recipe.camera.lens = Lens::Aerial;
            s.recipe.camera.pitch = 48.;
            s.recipe.camera.yaw = 152.;
            s.recipe.paint.plaster = Plaster::Chalk;
            s.recipe.paint.roof = Roof::Tile;
            s.recipe.mood(Light::Sunset);
            s.edit(old, false);
        }
        157 => {
            s.panel = Panel::Camera;
            s.side = true;
            let before = s.recipe;
            s.recipe = s.origin;
            let map = standort::Map::from(&s.source, 1);
            map.enter(&mut s.recipe.camera, s.scene.as_ref().map(|a| &a.tree))?;
            s.edit(before, false);
        }
        158 => {
            s.side = false;
            let before = s.recipe;
            let map = standort::Map::from(&s.source, 1);
            map.walk(
                &mut s.recipe.camera,
                0.24,
                0.,
                s.scene.as_ref().map(|a| &a.tree),
            )?;
            s.edit(before, false);
        }
        159 => {
            s.side = false;
            let before = s.recipe;
            let map = standort::Map::from(&s.source, 2);
            map.enter(&mut s.recipe.camera, s.scene.as_ref().map(|a| &a.tree))?;
            s.recipe.mood(Light::Sunset);
            s.edit(before, false);
        }
        184 => {
            s.side = false;
            s.panel = Panel::Finish;
            s.finish.pick = true;
        }
        185 => {
            let ready = s.ready()?;
            let a = Shot::new(&ready.m, s.recipe, 1280, Quality::Still)?;
            let [u, v, _] = a
                .frame
                .project(bildkern::V(14., -8.18, 2.77))
                .ok_or("Anbau fehlt im Bild.")?;
            s.select_at(&a, u, v)?;
            s.side = false;
        }
        186 => {
            let all = s
                .finish
                .info
                .ok_or("Putz als zusammenhängende Fläche erwartet.")?
                .all;
            let b = bildkern::fassade::Band {
                span: [all.span[1] - 4., all.span[1]],
                level: [-0.18, 3.],
                ..all
            };
            s.set_band(Some(b))?;
            s.finish.reverse = true;
            s.side = false;
        }
        187 => s.side = true,
        188 => {
            s.refinish(Some(Plaster::Wood))?;
            s.side = true;
        }
        189 => {
            s.side = false;
            s.finish.hide = true
        }
        190 => {
            s.history(false);
            check(
                s.recipe.paint.surfaces.is_empty(),
                "Nicht zurückgenommener Anstrich.",
            )?;
            s.task = auftrag::PANEL_EXAMPLE.into();
            s.panel = Panel::Agent
        }
        191 => {
            s.receive(auftrag::field_fixture(
                &s.task,
                s.recipe,
                s.finish.field.ok_or("Anbau erwartet.")?,
                s.finish.band,
            )?)?;
            s.side = false;
            s.split = 0.635
        }
        192 => {
            s.panel = Panel::Agent;
            s.compare = Compare::After;
        }
        193 => {
            s.panel = Panel::Finish;
            s.refinish(Some(Plaster::Clay))?;
        }
        194 => {
            s.panel = Panel::Agent;
        }
        195 => {
            s.decide(true)?;
            s.panel = Panel::File;
        }
        196 => {
            s.side = false;
            s.history(false);
            s.refinish(Some(Plaster::Wood))?;
            let ready = s.ready()?;
            let a = Shot::new(&ready.m, s.recipe, 1280, Quality::Still)?;
            let [u, v, _] = a
                .frame
                .project(bildkern::V(16.18, -6.8, 2.7))
                .ok_or("Seite fehlt im Bild.")?;
            s.select_at(&a, u, v)?;
            s.refinish(Some(Plaster::Wood))?;
            check(
                s.recipe.paint.surfaces.iter().count() == 2,
                "Zwei Fassaden nicht erhalten.",
            )?;
        }
        _ => return Err("Unbekannte Bildprobe.".into()),
    }
    Ok(())
}
pub(crate) fn record(p: &Plan, k: usize, dir: &Path) -> R<()> {
    let s = p.studio.session.as_ref().ok_or("Bildarbeit fehlt.")?;
    check(s.error.is_empty(), &s.error)?;
    check(s.preview.fail.is_none(), "Fehler in der Bildvorschau")?;
    let latest = s
        .preview
        .latest
        .as_ref()
        .ok_or("Kein aktuelles Vorschaubild")?;
    check(
        latest.key.recipe == s.recipe,
        "Eine frühere Vorschau ist noch sichtbar.",
    )?;
    let scene = s.ready()?;
    let now = if s.final_mode {
        s.final_view.as_ref()
    } else {
        None
    };
    let d = json!({"field":s.finish.field,"band":s.finish.band,"edges":s.finish.stencil.vertices(),"hide":s.finish.hide,"area":if s.area.is_positive(){Some([s.area.left(),s.area.top(),s.area.width(),s.area.height()])}else{None},"map": if s.map_area.is_positive(){Some([s.map_area.left(),s.map_area.top(),s.map_area.width(),s.map_area.height()])}else{None},"adapter":scene.adapter.as_ref().map(|a|&a.adapter),"hash":scene.hash,
       "faces":scene.m.faces.len(),"recipe":s.recipe,"preview":latest.route,"ms":latest.ms,
       "pins":s.preview.pinned.is_some(),"proposal":s.offer,"accepted":s.accepted,"final":now.map(|v|&v.image.card),"final_ms":now.map(|v|v.ms)});
    store(dir, &format!("Bild-{k}.json"), &d)
}
pub(super) fn proof(scene: &Scene, image: &Image, dir: &Path, ms: f32) -> R<Value> {
    let path = image.save(dir, &AtomicBool::new(false))?;
    let saved = Card::read(&path.join("Ansicht.kbild"))?;
    let bytes = fs::read(path.join("Ansicht.png")).map_err(|e| e.to_string())?;
    saved.verify(&bytes)?;
    check(
        saved == image.card
            && saved.matches(&scene.m)?
            && image.raster.rgba == Raster::decode(&bytes)?.rgba,
        "Das Bild konnte nicht identisch geöffnet werden.",
    )?;
    Ok(json!({"path":path.file_name().unwrap().to_string_lossy(),"ms":ms,"recipe":saved}))
}
fn cpu(scene: &Scene, dir: &Path, r: Recipe, long: u32, q: Quality) -> R<Value> {
    let shot = Shot::new(&scene.m, r, long, q)?;
    let t = Instant::now();
    let (rgba, route) = scene.draw(&shot, false, &AtomicBool::new(false), &AtomicU32::new(0))?;
    let ms = t.elapsed().as_secs_f32() * 1000.;
    let img = Image::from_raster(&scene.m, &shot, route, q, rgba)?;
    proof(scene, &img, dir, ms)
}
fn exercise(label: &str, dir: &Path) -> R<Value> {
    let c = Context::default();
    let mut p = Plan::new(&c);
    house(&mut p)?;
    let b = p.book.clone();
    let doc = p.doc.clone();
    let a = Anchor::read(&p);
    crate::modellkern::save(&dir.join("Haus.kplan"), &doc, &b, None)?;
    let mut s = Session::new(&p, auftrag::LIVE)?;
    if label != "KI" {
        s.landscape();
    }
    check(s.scope == Scope::House, "Hausansicht erwartet")?;
    let stop = AtomicBool::new(false);
    let start = Instant::now();
    let scene = Arc::new(Scene::new(&s.source, s.scope, None, &stop)?);
    let prep = start.elapsed().as_secs_f32() * 1000.;
    s.scene = Some(scene.clone());
    s.retry = false;
    s.engine = Route::Cpu;
    s.hardware = false;
    let r = s.recipe;
    let mut other = r;
    other.mood(Light::Blue);
    other.paint.trim = Trim::Dark;
    other.paint.plaster = Plaster::Wood;
    other.paint.window_warmth = 0.70;
    let frame = scene.m.frame(&r)?;
    check(
        scene.m.frame(&other)? == frame,
        "Wechsel der Materialien verschiebt die Kamera",
    )?;
    let mut report = json!({"version":env!("CARGO_PKG_VERSION"),"model":scene.hash,"faces":scene.m.faces.len(),
        "counts":scene.m.counts,"ignored":scene.m.skipped,"lo":scene.m.lo,"hi":scene.m.hi,
        "prep_ms":prep,"scope":s.scope,"base":r,"camera":frame});
    let mut rows = Vec::new();
    if label == "Cycles" || label == "Galerie" {
        let tasks = if label == "Cycles" {
            vec![(r, 704, 6, false), (r, 704, 6, true), (r, 704, 64, false)]
        } else {
            vec![(r, 1920, 28, true), (other, 1920, 28, true)]
        };
        for (i, (recipe, width, samples, clean)) in tasks.into_iter().enumerate() {
            let opt = bildkern::cycles::Options {
                samples,
                clean,
                threads: 4,
            };
            let shot = Shot::new(&scene.m, recipe, width, Quality::Still)?;
            let t = Instant::now();
            let image = bildkern::cycles::render(
                dir,
                &scene.m,
                &shot,
                Quality::Still,
                opt,
                &stop,
                &AtomicU32::new(0),
            )?;
            rows.push(proof(
                &scene,
                &image,
                dir,
                t.elapsed().as_secs_f32() * 1000.,
            )?);
            store(dir, "Zwischenstand.json", &json!(rows))?;
            if i == 1 {
                let path =
                    bildkern::cycles::studio(dir, &scene.m, &shot, opt, &stop, &AtomicU32::new(0))?;
                report["studio"] = json!(path.file_name().unwrap().to_string_lossy());
            }
        }
    } else {
        let live = label == "KI";
        check(s.packet().is_ok(), "Textanfrage fehlerhaft")?;
        let data = s.packet()?;
        check(
            s.remote.stage(&p.konto, data).is_err(),
            "Kein Test mit echtem Konto zulässig.",
        )?;
        let t = Instant::now();
        let o = if live {
            auftrag::local(None, s.task.clone(), r, true, &stop)?.1
        } else {
            auftrag::fixture(&s.task, r)?
        };
        report["ai_ms"] = json!(t.elapsed().as_secs_f32() * 1000.);
        report["offer"] = json!(o);
        store(dir, "Vorschlag.json", &report)?;
        check(
            o.after.paint.trim == Trim::Dark
                && o.after.paint.plaster == Plaster::Wood
                && o.after.paint.window_warmth >= 0.35
                && o.after.sky == Light::Blue
                && o.after.paint.roof == r.paint.roof
                && o.after.paint.site == r.paint.site
                && scene.m.frame(&o.after)? == frame,
            "Der Vorschlag trifft die vereinbarte Bildaufgabe nicht.",
        )?;
        s.receive(o.clone())?;
        s.decide(false)?;
        check(
            s.recipe == r && s.undo.is_empty(),
            "Nach dem Verwerfen blieben Änderungen zurück.",
        )?;
        let old = s.recipe;
        s.recipe.camera.yaw += 2.;
        s.edit(old, false);
        check(
            s.receive(o.clone()).is_err(),
            "Veraltete Antwort zugelassen.",
        )?;
        s.history(false);
        s.receive(o.clone())?;
        let proposed = s.recipe;
        s.recipe.camera.yaw += 15.;
        s.edit(proposed, false);
        check(
            s.recipe == proposed && !s.error.is_empty(),
            "Kameraschutz fehlt.",
        )?;
        s.recipe.paint.trim = Trim::Bronze;
        s.recipe.paint.window_warmth = 0.48;
        s.edit(proposed, false);
        s.decide(true)?;
        let corrected = s.recipe;
        s.history(false);
        check(s.recipe == r, "Rücknahme unvollständig.")?;
        s.history(true);
        check(
            s.recipe == corrected && s.accepted == Some(o),
            "Freigabe nicht reproduzierbar.",
        )?;
        let mut manual = Session::new(&p, "")?;
        manual.recipe = proposed;
        manual.recipe.paint.trim = Trim::Bronze;
        manual.recipe.paint.window_warmth = 0.48;
        manual.edit(r, false);
        check(manual.recipe == corrected, "Manuelle Eingabe weicht ab.")?;
        let n = if live { 960 } else { 1280 };
        let q = Quality::Still;
        for recipe in [r, proposed, corrected] {
            check(frame == scene.m.frame(&recipe)?, "Kamera verschoben")?;
            rows.push(cpu(&scene, dir, recipe, n, q)?);
            store(dir, "Zwischenstand.json", &json!(rows))?;
        }
        let card = dir.join("Renderbild-001/Ansicht.kbild");
        s.load(&card)?;
        check(s.recipe == r, "Laden des Bildrezepts unterscheidet sich.")?;
        let again = cpu(&scene, dir, manual.recipe, n, q)?;
        check(
            again["recipe"] == rows[2]["recipe"],
            "Manuelle und freigegebene Variante sind nicht pixelgleich.",
        )?;
        rows.push(again);
        let other_scope = Scene::new(&s.source, Scope::Level, None, &stop)?;
        check(
            !Card::read(&card)?.matches(&other_scope.m)?,
            "Geschoss übernahm Hausbild.",
        )?;
        if !live {
            let mut bird = r;
            bird.camera.lens = Lens::Aerial;
            bird.camera.yaw = -136.;
            bird.camera.pitch = 26.;
            bird.mood(Light::Sunset);
            bird.paint.plaster = Plaster::Sand;
            bird.paint.roof = Roof::Tile;
            rows.push(cpu(&scene, dir, bird, 1160, Quality::Still)?);
            let mut level = r;
            s.source.setup(Scope::Level, &mut level);
            level.ratio = [3, 2];
            level.camera.pitch = 67.;
            rows.push(cpu(&other_scope, dir, level, 1024, Quality::Still)?);
        }
        s.stale = true;
        check(
            s.receive(auftrag::fixture(auftrag::LIVE, r)?).is_err()
                && s.start_final(&c, None).is_err(),
            "Veralteter Auftrag wurde möglich.",
        )?;
        let halt = AtomicBool::new(true);
        check(
            Scene::new(&s.source, Scope::House, None, &halt).is_err()
                && scene
                    .draw(
                        &Shot::new(&scene.m, r, 480, q)?,
                        false,
                        &halt,
                        &AtomicU32::new(0),
                    )
                    .is_err(),
            "Abbruch übergangen.",
        )?;
    }
    check(
        b == p.book && doc == p.doc && a == Anchor::read(&p),
        "Projekt verändert",
    )?;
    let (d2, b2, _) = crate::modellkern::load(&dir.join("Haus.kplan"))?;
    check(d2 == doc && b2 == b, "Projekt beim Öffnen verändert")?;
    report["images"] = json!(rows);
    report["unchanged"] = json!(true);
    Ok(report)
}
fn bench(dir: &Path) -> R<Value> {
    let c = Context::default();
    let mut p = Plan::new(&c);
    house(&mut p)?;
    let s = Session::new(&p, "")?;
    let stop = AtomicBool::new(false);
    let rows = AtomicU32::new(0);
    let adapter = gpu::bench()?;
    let name = adapter.adapter.clone();
    let timer = Instant::now();
    let scene = Scene::new(&s.source, s.scope, Some(adapter), &stop)?;
    let bvh = timer.elapsed().as_secs_f32() * 1000.;
    let mut r = s.recipe;
    r.paint.site = bildkern::licht::Site::Park;
    let base = r;
    let hardware = |s: &Shot| -> R<(Raster, f32)> {
        let t = Instant::now();
        let (image, route) = scene.draw(s, true, &stop, &rows)?;
        check(route == Route::Gpu, "GPU-Messung lief ohne Grafikkarte.")?;
        Ok((image, t.elapsed().as_secs_f32() * 1000.))
    };
    let (_, warm) = hardware(&Shot::new(&scene.m, r, 512, Quality::Motion)?)?;
    let mut runs = Vec::<Value>::new();
    for (width, count) in [(512, 60usize), (640, 45), (1024, 10)] {
        let q = if width == 1024 {
            Quality::Preview
        } else {
            Quality::Motion
        };
        let mut times = vec![];
        for i in 0..count {
            r.camera.yaw = -66. + (i as f32) * 132. / count as f32;
            let (im, ms) = hardware(&Shot::new(&scene.m, r, width, q)?)?;
            check(im.w == width, "Breite")?;
            times.push(ms);
        }
        let mut sorted = times.clone();
        sorted.sort_by(|x, y| x.total_cmp(y));
        runs.push(json!({"long":width,"kind":q,"ms":times,"median":sorted[count/2],"p95":sorted[(count*95).div_ceil(100)-1]}));
    }
    let mut report = json!({"adapter":name,"faces":scene.m.faces.len(),"hash":scene.hash,"setup_ms":bvh,"warmup_ms":warm,"runs":runs});
    store(dir, "Zeiten.json", &report)?;
    let mut images = vec![];
    let mut diffs = vec![];
    for (i, (quality, width)) in [
        (Quality::Still, 1280),
        (Quality::Still, 1280),
        (Quality::Detail, 1920),
        (Quality::Detail, 1920),
        (Quality::Detail, 1600),
        (Quality::Still, 3840),
    ]
    .into_iter()
    .enumerate()
    {
        let mut recipe = base;
        if matches!(i, 1 | 3) {
            recipe = auftrag::fixture(auftrag::LIVE, base)?.after
        }
        if i == 4 {
            recipe.mood(Light::Sunset);
            recipe.camera.lens = Lens::Aerial;
            recipe.camera.pitch = 26.;
            recipe.camera.yaw = -136.;
            recipe.paint.plaster = Plaster::Sand;
            recipe.paint.roof = Roof::Tile;
        }
        if i == 5 {
            recipe.ratio = [16, 9];
            recipe.camera.yaw = -31.;
            recipe.camera.eye = 1.7;
            recipe.camera.mm = 56.;
        }
        let shot = Shot::new(&scene.m, recipe, width, quality)?;
        let (pixels, ms) = hardware(&shot)?;
        let image = Image::from_raster(&scene.m, &shot, Route::Gpu, quality, pixels)?;
        images.push(proof(&scene, &image, dir, ms)?);
        if i < 2 {
            let start = Instant::now();
            let (cpu, route) = scene.draw(&shot, false, &stop, &rows)?;
            let seconds = start.elapsed().as_secs_f32();
            let deltas = image
                .raster
                .rgba
                .iter()
                .zip(&cpu.rgba)
                .map(|(&x, &y)| x.abs_diff(y))
                .collect::<Vec<_>>();
            let mae =
                deltas.iter().map(|&x| x as f64).sum::<f64>() / (cpu.w as f64 * cpu.h as f64 * 3.);
            let count = deltas.iter().filter(|&&v| v > 3).count();
            let ref_image = Image::from_raster(&scene.m, &shot, route, quality, cpu)?;
            let check_cpu = proof(&scene, &ref_image, dir, seconds * 1000.)?;
            diffs.push(json!({"mae":mae,"above3":count,"max":deltas.iter().max(),"cpu":check_cpu}));
            store(dir, "Vergleich.json", &json!(diffs))?;
            check(
                mae < 0.7,
                "Die GPU-Ansicht unterscheidet sich zu stark vom CPU-Bild.",
            )?;
        }
        store(dir, "Zwischenstand.json", &json!(images))?;
    }
    report["images"] = json!(images);
    report["comparison"] = json!(diffs);
    report["facades"] = facades(dir, scene.adapter.clone().ok_or("Adapter fehlt.")?)?;
    Ok(report)
}
// Dieselben Wandzüge wie in der interaktiven Windows-Probe. Volumenkörper,
// Schichten und Fenster kommen dabei aus dem normalen Entwurfsmodell.
fn facades(dir: &Path, device: gpu::Device) -> R<Value> {
    let stop = AtomicBool::new(false);
    let rows = AtomicU32::new(0);
    let target = dir.join("Fassaden");
    fs::create_dir(&target).map_err(|e| e.to_string())?;
    let ctx = Context::default();
    let mut p = Plan::new(&ctx);
    let mut shots = vec![];
    for k in 130..=136 {
        crate::raum::fassade::screen(&mut p, k)?;
        let src = Source::new(&p)?;
        let origin = src.origin();
        let scene = Scene::new(&src, Scope::House, Some(device.clone()), &stop)?;
        for (i, (angle, coat, light, quality)) in [
            (0., Plaster::Chalk, Light::Day, Quality::Still),
            (-31., Plaster::Sand, Light::Sunset, Quality::Detail),
            (166., Plaster::Wood, Light::Soft, Quality::Still),
        ]
        .into_iter()
        .enumerate()
        {
            let mut r = Recipe::default();
            r.paint.plaster = coat;
            r.grade = 0.;
            // Auch bei lotrechtem Blick einen klaren Helligkeitsunterschied
            // zwischen der kreideweißen Wand und dem Hintergrund erhalten.
            r.paint.site = if i == 0 {
                bildkern::licht::Site::Grass
            } else {
                bildkern::licht::Site::Studio
            };
            r.camera.yaw = angle;
            r.camera.mm = 53.;
            r.camera.eye = 1.72;
            r.mood(light);
            let shot = Shot::new(&scene.m, r, 960, quality)?;
            let (raster, path) = scene.draw(&shot, true, &stop, &rows)?;
            check(path == Route::Gpu, "Die Fassadenprobe braucht eine GPU.")?;
            let png = raster.png()?;
            let name = format!("Ansicht-{k}-{i}.png");
            fs::write(target.join(&name), &png).map_err(|e| e.to_string())?;
            shots.push(
                json!({"scene":k,"angle":angle,"model":scene.hash,"origin":[origin.x,origin.y],
                "recipe":r,"camera":shot.frame,"file":name,"sha256":bildkern::digest(&png)}),
            );
        }
    }
    store(&target, "Modellvergleich.json", &json!(shots))?;
    Ok(json!(shots.len()))
}

fn interior(dir: &Path) -> R<Value> {
    use super::standort::Map;
    let c = Context::default();
    let mut p = Plan::new(&c);
    house(&mut p)?;
    let before = (&p.doc.clone(), &p.book.clone());
    let mut s = Session::new(&p, "")?;
    s.landscape();
    let stop = AtomicBool::new(false);
    let rows = AtomicU32::new(0);
    let adapter = gpu::bench()?;
    let name = adapter.adapter.clone();
    let scene = Arc::new(Scene::new(&s.source, s.scope, Some(adapter), &stop)?);
    s.scene = Some(scene.clone());
    let mut report = json!({"name":name,"hash":scene.hash,"faces":scene.m.faces.len()});
    let home = s.recipe;
    let mut images = vec![];
    for level in [1, 2, 0] {
        let map = Map::from(&s.source, level);
        let mut r = home;
        map.enter(&mut r.camera, Some(&scene.tree))?;
        let foot = r.camera.foot.ok_or("Kein Standpunkt")?;
        let f = scene.m.frame(&r)?;
        check(
            f.eye == foot + bildkern::V::Z * r.camera.eye,
            "Standpunkt verschoben.",
        )?;
        let px = if level == 1 { 1280 } else { 800 };
        let q = Quality::Still;
        let sample = |r: Recipe| -> R<Value> {
            let shot = Shot::new(&scene.m, r, px, q)?;
            let t = Instant::now();
            let (im, route) = scene.draw(&shot, true, &stop, &rows)?;
            check(route == Route::Gpu, "Grafikkarte nicht erreichbar.")?;
            let ms = t.elapsed().as_secs_f32() * 1000.;
            let image = Image::from_raster(&scene.m, &shot, route, q, im)?;
            proof(&scene, &image, dir, ms)
        };
        images.push(sample(r)?);
        if level == 1 {
            images.push(cpu(&scene, dir, r, px, q)?);
            let mut step = r;
            map.walk(&mut step.camera, 0.24, 0., Some(&scene.tree))?;
            images.push(sample(step)?);
            s.load(&dir.join("Renderbild-001/Ansicht.kbild"))?;
            check(s.recipe == r, "Kamerarezept nicht vollständig.")?;
            let mut inside = r;
            inside.paint.window_warmth = 0.54;
            inside.ev = 0.65;
            let opt = bildkern::cycles::Options {
                samples: 12,
                clean: true,
                threads: 4,
            };
            let shot = Shot::new(&scene.m, inside, 960, q)?;
            let t = Instant::now();
            let image = bildkern::cycles::render(dir, &scene.m, &shot, q, opt, &stop, &rows)?;
            images.push(proof(
                &scene,
                &image,
                dir,
                t.elapsed().as_secs_f32() * 1000.,
            )?);
            bildkern::cycles::studio(dir, &scene.m, &shot, opt, &stop, &rows)?;
        }
        store(dir, "Zwischenstand.json", &json!(images))?;
    }
    check(before == (&p.doc, &p.book), "Änderung am Haus")?;
    report["images"] = json!(images);
    report["unchanged"] = json!(true);
    Ok(report)
}

pub(crate) fn run() -> R<()> {
    let mode = |key: &str| std::env::args_os().any(|t| t == key);
    let label = if mode("--feld-test") {
        "Feld"
    } else if mode("--feld-seite-test") {
        "Feld-Seite"
    } else if mode("--feld-ki-test") {
        "Feld-KI"
    } else if mode("--feld-cycles-test") {
        "Feld-Cycles"
    } else if std::env::args_os().any(|a| a == "--render-standpunkt-test") {
        "Standort"
    } else if std::env::args_os().any(|a| a == "--render-gpu-test") {
        "GPU"
    } else if std::env::args_os().any(|a| a == "--render-ki-test") {
        "KI"
    } else if std::env::args_os().any(|a| a == "--render-cycles-test") {
        "Cycles"
    } else if std::env::args_os().any(|a| a == "--render-galerie-test") {
        "Galerie"
    } else {
        "Haus"
    };
    let dir = folder(label)?;
    let result = if label.starts_with("Feld") {
        flaechen::exercise(&dir, label == "Feld-KI", label == "Feld-Cycles")
    } else if label == "Standort" {
        interior(&dir)
    } else if label == "GPU" {
        bench(&dir)
    } else {
        exercise(label, &dir)
    };
    match result {
        Ok(report) => store(&dir, "Schritte.json", &report),
        Err(e) => {
            store(&dir, "Fehler.json", &json!(e))?;
            Err(e)
        }
    }
}
