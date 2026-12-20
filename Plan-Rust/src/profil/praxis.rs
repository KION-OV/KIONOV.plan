//! Handmaße, Lageauftrag, Knoten im Grundriss und Übergabe an einen Körper.
use super::{
    dialog::Pad,
    fang::{Background, Feature, Query},
    mass::Mode,
    skizze::Sketch,
    *,
};
use eframe::egui::Context;
use geometriekern::konstruktion::Frame;
use serde_json::{json, Value};
use std::{fs, time::Instant};
fn ensure(v: bool, msg: &str) -> R<()> {
    v.then_some(()).ok_or_else(|| msg.to_string())
}
fn put(a: &mut Pad, mode: Mode, key: [&str; 2], z: &str) -> R<()> {
    a.start_measure(false);
    let sheet = a.sheet.as_mut().ok_or("Maßleiste fehlt.")?;
    sheet.mode = mode;
    sheet.input = key.map(str::to_string);
    sheet.z = z.into();
    a.finish_measure()
}
fn line(a: &mut Pad, full: bool) -> R<()> {
    a.view.background = false;
    a.view.center = p(1.7, 5.75);
    a.view.scale = 61.;
    a.view.fit = false;
    a.state.title = "Anbau West".into();
    put(a, Mode::Absolute, ["200 mm", "3800 mm"], "112 cm")?;
    put(a, Mode::Polar, ["4,25 m", "17,5 Grad"], "")?;
    let first = a.state.sketch.current().unwrap();
    let axis = first.end() - first.start;
    a.aim.pin = Some(Frame::new(first.end(), axis).map_err(cause)?);
    if full {
        put(a, Mode::Relative, ["0", "280 cm"], "")?;
        let q = a.state.sketch.current().unwrap().end();
        a.aim.pin = Some(a.aim.pin.unwrap().through(q).map_err(cause)?);
        put(a, Mode::Relative, ["−4250 mm", "0"], "")?;
        a.edit(Sketch::close);
    } else {
        a.start_measure(false);
        let s = a.sheet.as_mut().ok_or("Maßleiste fehlt.")?;
        s.mode = Mode::Relative;
        s.input = ["0".into(), "280 cm".into()];
    }
    Ok(())
}
pub(crate) fn screen(plan: &mut Plan, k: usize) -> R<()> {
    let (d, b) = crate::wohnhaus::project()?;
    plan.show_residence(d, b);
    plan.perspective = false;
    plan.open_profiles("");
    let mut a = plan.profiler.pad.take().ok_or("Profilmodus fehlt.")?;
    match k {
        91 => {
            a.view.background = false;
            a.view.fit = false;
            a.view.center = p(2.15, 4.35);
            a.view.scale = 77.;
            put(&mut a, Mode::Absolute, ["20 cm", "3,8 m"], "")?;
            a.start_measure(false);
            let s = a.sheet.as_mut().unwrap();
            s.mode = Mode::Polar;
            s.input = ["4,25 m".into(), "17,5°".into()];
            s.z = "1120 mm".into()
        }
        92 => line(&mut a, false)?,
        93 => {
            a.text = mass::EXAMPLE.into();
            a.offer = Some(auftrag::direct(&a.text)?);
            a.prompt = true;
            a.side = true;
            a.view.background = false;
        }
        94 => {
            line(&mut a, true)?;
            a.aim.reset();
            a.prepare(plan, false)?;
        }
        _ => return Err("Unbekannte Ansicht.".into()),
    }
    plan.profiler.pad = Some(a);
    Ok(())
}
fn near(sk: &Sketch, bg: &Background, at: Point, pin: Option<Frame>, target: Feature) -> R<Value> {
    let pick = Query {
        at: at + p(0.0007, -0.0004),
        scale: 150.,
        snap: true,
        grid: 0.1,
        shift: false,
        detach: false,
        pin,
    }
    .hits(sk, Some(bg));
    let item = pick
        .choices
        .iter()
        .find(|q| q.feature == target && q.at.dist(at) < 1e-8)
        .ok_or_else(|| format!("{} an {at:?} fehlt. {:?}", target.label(), pick.choices))?;
    Ok(
        json!({"gesucht":at,"fang":item.message(),"quelle":item.at,"alternativen":pick.choices.len(),"besucht":pick.visits}),
    )
}
fn profile(g: &Profile) -> R<Vec<Value>> {
    let mut sk = Sketch::default();
    sk.geom = Some(g.clone());
    let plain = Background::default();
    let axis = Frame::new(p(1.5, -1.), p(0., 2.)).map_err(cause)?;
    let cases = vec![
        near(&sk, &plain, p(6., 3.), None, Feature::Center)?,
        near(&sk, &plain, p(0., 0.), None, Feature::End)?,
        near(&sk, &plain, p(3., 0.), None, Feature::Mid)?,
        near(&sk, &plain, p(1.5, 0.), Some(axis), Feature::Foot)?,
    ];
    let mut cross = Sketch::default();
    for q in [p(0., 0.), p(6., 4.), p(6., 0.), p(0., 4.)] {
        cross.append(q)?;
    }
    let mut r = cases;
    r.push(near(
        &cross,
        &plain,
        p(3., 2.),
        None,
        Feature::Intersection,
    )?);
    Ok(r)
}
fn campus(big: bool) -> R<Value> {
    let (d, b) = if big {
        crate::messung::campus::complex()?
    } else {
        crate::messung::campus::example_xxl()?
    };
    let n = d.items.len()
        + b.house
            .as_ref()
            .unwrap()
            .levels
            .iter()
            .map(|f| f.plan.items.len())
            .sum::<usize>();
    let floor = b.identity.part("storey", b.index());
    let start = Instant::now();
    let bg = Background::build(&d, &b.sketches, &floor, None);
    let build = start.elapsed().as_secs_f64() * 1000.;
    let mut times = vec![];
    let mut max_count = 0;
    let mut first = vec![];
    let mut limited = 0;
    let sk = Sketch::default();
    for i in 0..1024 {
        let item = &d.items[(i * 7919 + 71) % d.items.len()];
        let goal = p(item.a.x, item.a.y);
        let look = Query {
            at: goal + p(0.00002, -0.00005),
            scale: [35., 180., 700., 1400.][i % 4],
            snap: true,
            grid: 0.1,
            shift: false,
            detach: false,
            pin: None,
        };
        let start = Instant::now();
        let pick = look.hits(&sk, Some(&bg));
        times.push(start.elapsed().as_secs_f64() * 1e6);
        max_count = max_count.max(pick.visits);
        limited += usize::from(pick.partial);
        let q = pick.choices[0];
        ensure(
            q.at.dist(goal) < 1e-7 && q.feature != Feature::Grid,
            "Falscher Fangpunkt im Büropark.",
        )?;
        if i < 12 {
            first.push(json!([item.id, goal, q.at, q.message(), pick.visits]))
        }
    }
    times.sort_by(f64::total_cmp);
    Ok(
        json!({"objekte":n,"geschoss":d.items.len(),"aufbau_ms":build,"punkte":first,"anzahl":times.len(),"begrenzt":limited,"besucht_max":max_count,"us":times}),
    )
}
pub(crate) fn run() -> R<()> {
    let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/CAD-06");
    let v = env!("CARGO_PKG_VERSION");
    let dir = (1..1000)
        .map(|i| base.join(format!("{v}-Lage-{i:02}")))
        .find(|d| !d.exists())
        .ok_or("Kein Messordner frei.")?;
    let io = |e: std::io::Error| e.to_string();
    fs::create_dir(&dir).map_err(io)?;
    let mut plan = Plan::new(&Context::default());
    let (d, b) = crate::wohnhaus::project()?;
    plan.show_residence(d, b);
    plan.perspective = false;
    let mut hand = Pad::new(&plan, None)?;
    line(&mut hand, true)?;
    let manual = hand.state.candidate()?;
    let mut assigned = Pad::new(&plan, None)?;
    assigned.offer = Some(auftrag::direct(mass::EXAMPLE)?);
    assigned.accept_offer()?;
    assigned.state.title = manual.title.clone();
    let candidate = assigned.state.candidate()?;
    let dist = |a: &Drawing, b: &Drawing| -> f64 {
        let x = &a.shape.outside;
        let y = &b.shape.outside;
        if x.edges.len() != y.edges.len() {
            return f64::INFINITY;
        }
        x.edges
            .iter()
            .zip(&y.edges)
            .map(|(e, f)| e.end().dist(f.end()))
            .fold(x.start.dist(y.start), f64::max)
            .max((a.z - b.z).abs())
    };
    ensure(
        dist(&candidate, &manual) < 1e-9,
        "Hand und Maßauftrag weichen ab.",
    )?;
    assigned.prepare(&plan, false)?;
    let mut r = assigned.check.take().unwrap();
    ensure(
        plan.book.sketches.is_empty(),
        "Vorschau hat das Haus verändert.",
    )?;
    r.apply(&mut plan)?;
    ensure(r.apply(&mut plan).is_err(), "Änderung nicht entwertet.")?;
    let file = dir.join("Anbau.kplan");
    plan.save_to(&file, "kplan")?;
    let body = plan.form_from_profile(&r.key)?;
    plan.former = Default::default();
    ensure(
        body.base == manual.z,
        "Unterkante nicht aus Profil übernommen.",
    )?;
    let key = r.key.clone();
    let mut shift = Pad::new(&plan, Some(&key))?;
    shift.start_measure(true);
    shift.sheet.as_mut().unwrap().z = "1,237 m".into();
    shift.finish_measure()?;
    shift.prepare(&plan, false)?;
    r = shift.check.take().unwrap();
    r.apply(&mut plan)?;
    plan.save_to(&file, "kplan")?;
    ensure(
        plan.book.sketches.0[&key].z == 1.237,
        "Bezugshöhe nicht übernommen.",
    )?;
    plan.history(false);
    plan.save_to(&file, "kplan")?;
    let mut again = Plan::new(&Context::default());
    again.request_path(file.clone());
    ensure(
        again.files.revision().is_some_and(|r| r.number == 3)
            && again.book.sketches.0.get(&key) == Some(&candidate),
        "Projekteinstieg oder Rücknahme fehlerhaft.",
    )?;
    fs::write(dir.join("Anbau.dxf"), export::dxf(&candidate)?).map_err(io)?;
    fs::write(dir.join("Anbau.svg"), export::svg(&candidate)?).map_err(io)?;
    let bg = Background::build(&plan.doc, &plan.book.sketches, &manual.floor, None);
    let a = &plan.doc.items[0];
    let mut cases = profile(&niche())?;
    cases.push(near(
        &Sketch::default(),
        &bg,
        p(a.a.x, a.a.y),
        None,
        Feature::End,
    )?);
    let data = json!({"id":key,"manuell":manual,"massauftrag":candidate,"vorgabe":body,"faelle":cases,"modelle":[campus(false)?,campus(true)?]});
    fs::write(
        dir.join("Messung.json"),
        serde_json::to_vec_pretty(&data).map_err(|e| e.to_string())?,
    )
    .map_err(io)?;
    fs::write(
        base.join("Letzter-Lage.txt"),
        dir.file_name().unwrap().to_string_lossy().as_bytes(),
    )
    .map_err(io)?;
    Ok(())
}
