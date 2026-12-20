use super::*;
use super::{
    darstellung::{Mode, Stage},
    dialog::Pad,
};
use eframe::egui::Context;
use serde_json::{json, Value};
use std::{fs, path::Path as File, sync::atomic::AtomicBool, time::Instant};
fn check(v: bool, msg: &str) -> R<()> {
    if v {
        Ok(())
    } else {
        Err(msg.into())
    }
}
fn house(p: &mut Plan) -> R<()> {
    let (d, b) = crate::typen::probe::residence()?;
    p.show_residence(d, b);
    p.perspective = false;
    p.ng.open = false;
    p.ng.auto = false;
    p.select(None);
    Ok(())
}
pub(super) fn edge(v: &ResultSet) -> R<EdgeKey> {
    v.targets[0]
        .result
        .edges
        .iter()
        .filter(|s| {
            s.key
                .pair
                .iter()
                .any(|q| q.tool && q.surface == Surface::Edge { ring: 0, edge: 0 })
                && s.key
                    .pair
                    .iter()
                    .any(|q| !q.tool && q.surface == Surface::Top)
        })
        .map(|q| q.key)
        .next()
        .ok_or_else(|| "Obere Schnittkante fehlt.".into())
}

/// Wie im Dialog eine zusammenhängende Änderung auslösen.
pub(crate) fn house_view(p: &mut Plan, single: bool) -> R<()> {
    house(p)?;
    let mut pad = Pad::new(p, None, true)?;
    pad.draft.delta = ["320".into(), "-80".into(), "0".into()];
    pad.prepare(p, false)?;
    pad.submit(p)?;
    p.view.overview();
    p.view.single = single;
    p.view.yaw = if single { -0.05 } else { -0.46 };
    p.view.pitch = if single { 1.09 } else { 0.65 };
    p.bau.gap = 0.;
    p.bau.cap = !single;
    p.perspective = true;
    p.select(None);
    p.notice = None;
    Ok(())
}
pub(crate) fn screen(p: &mut Plan, k: usize) -> R<()> {
    house(p)?;
    let mut pad = Pad::new(p, None, true)?;
    pad.prompt = true;
    pad.task = eingabe::EXAMPLE.into();
    pad.direct()?;
    if k != 113 {
        pad.accept()?;
        pad.draft.delta[0] = "320".into();
        pad.side = false;
    }
    match k {
        109 => {
            pad.view.trace = true;
        }
        110 => pad.view.mode = Mode::Cross,
        111 => {
            pad.view.mode = Mode::Plan;
            pad.view.index = 1;
        }
        112 => pad.view.stage = Stage::Tool,
        113 => {
            pad.side = true;
            pad.view.mode = Mode::Cross;
        }
        114 | 115 => {
            let link = pad.draft.build()?;
            pad.target_edge(edge(&link.calculate(&pad.book)?)?)?;
            if k == 114 {
                pad.prepare(p, false)?;
                pad.view.mode = Mode::Cross
            }
        }
        116 => {
            pad.view.mode = Mode::Plan;
            pad.view.shift = true
        }
        117 => {
            pad.draft.delta[0] = "12400".into();
            pad.side = true
        }
        _ => return Err("Unbekannte Schachtansicht.".into()),
    }
    p.cutter = Editor {
        open: true,
        voice: false,
        pad: Some(Box::new(pad)),
    };
    Ok(())
}
fn save(p: &mut Plan, path: &File, revision: u64) -> R<()> {
    p.save_to(path, "kplan")?;
    let (d, b, r) = crate::modellkern::load(path)?;
    check(
        d == p.doc && b == p.book && r.number == revision,
        "Dateirevision weicht ab.",
    )
}
fn store(dir: &File, file: &str, data: impl AsRef<[u8]>) -> R<()> {
    fs::write(dir.join(file), data).map_err(|e| e.to_string())
}
fn snapshots(p: &Plan, dir: &File, name: &str, key: &str) -> R<Value> {
    let link = &p.book.cuts.0[key];
    let set = link.calculate(&p.book)?;
    let first = set.targets[0].middle().ok_or("Erste Decke fehlt.")?;
    for ext in ["json", "obj", "csv"] {
        let text = export::data(link, &set, 0, first, ext)?;
        let file = dir.join(format!("{name}.{ext}"));
        super::super::ausgabe::save(&file, &text)?;
        check(
            super::super::ausgabe::save(&file, "Zweite Ausgabe").is_err(),
            "Vorhandene Datei ersetzt.",
        )?;
    }
    store(
        dir,
        &format!("{name}.ifc"),
        crate::ifc::write(&p.doc, &p.book, &p.book.meta)?,
    )?;
    let (tool, form) = link.displaced(&p.book)?;
    let center = tool.measure().map_err(crate::profil::cause)?.center;
    let Motion::Extrude { offset, .. } = form.motion else {
        return Err("Schacht ist keine Extrusion.".into());
    };
    let mut layers = vec![];
    for (i, q) in set.targets.iter().enumerate() {
        let z = q.middle().ok_or("Leeres Ziel.")?;
        let svg = export::data(link, &set, i, z, "svg")?;
        store(dir, &format!("{name}-{}.svg", i + 1), svg)?;
        let section = q.result.vertical(center, offset).map_err(problem)?;
        layers.push(json!({"ziel":q.id,"geschossebene":q.level,"z_m":z,"schnitt":section}));
    }
    Ok(
        json!({"name":name,"profilpunkt":center,"versatz":offset,"schnitte":layers,
        "geschlossene_koerper":set.targets.iter().all(|q|q.result.closed()),"volumen_m3":set.volume()}),
    )
}
fn try_plan(dir: &File, ai: bool) -> R<Value> {
    let mut p = Plan::new(&Context::default());
    house(&mut p)?;
    let path = dir.join("Schacht.kplan");
    save(&mut p, &path, 1)?;
    let (d, b) = (p.doc.clone(), p.book.clone());
    let mut pad = Pad::new(&p, None, true)?;
    pad.prompt = true;
    let start = Instant::now();
    if ai {
        pad.task = eingabe::LIVE.into();
        let (server, o) = eingabe::local(
            p.server.clone(),
            pad.task.clone(),
            [0.; 3],
            &AtomicBool::new(false),
        )?;
        p.server = Some(server);
        pad.receive(o)?
    } else {
        pad.task = eingabe::EXAMPLE.into();
        pad.direct()?;
    }
    let elapsed = start.elapsed().as_secs_f64();
    let offer = pad.offer.clone().ok_or("Angebot fehlt.")?;
    let mut manual = pad.draft.q.clone();
    manual.offset = [0.24, -0.08, 0.];
    let exact = manual.calculate(&pad.book)?;
    check(
        pad.shown()?.calculate(&pad.book)? == exact,
        "Abweichung zur manuellen Lage.",
    )?;
    pad.previous = true;
    check(pad.shown()?.offset == [0.; 3], "Vorheransicht falsch.")?;
    pad.previous = false;
    pad.accept()?;
    pad.draft.delta[0] = "320".into();
    let adjusted = pad.draft.build()?.calculate(&pad.book)?;
    let marked = edge(&adjusted)?;
    pad.target_edge(marked)?;
    pad.prepare(&p, false)?;
    check(p.book == b && p.doc == d, "Entwurf verändert das Modell.")?;
    pad.draft.delta[0] = "340".into();
    let denied = pad.submit(&mut p).expect_err("Freigabe trotz Korrektur.");
    check(p.book == b, "Geänderte Freigabe wurde gespeichert.")?;
    pad.draft.delta[0] = "320".into();
    pad.prepare(&p, false)?;
    let key = pad.key.clone();
    pad.submit(&mut p)?;
    save(&mut p, &path, 2)?;
    fs::copy(&path, dir.join("Durchbruch.kplan")).map_err(|e| e.to_string())?;
    let first = p.book.clone();
    let data1 = snapshots(&p, dir, "Eingesetzt", &key)?;
    check(
        d == p.doc && p.book.solids.0.len() == 3 && p.book.sketches.0.len() == 3,
        "Ausgangskörper fehlen.",
    )?;
    p.history(false);
    check(p.book == b && p.doc == d, "Rücknahme unvollständig.")?;
    save(&mut p, &path, 3)?;
    p.history(true);
    check(p.book == first, "Wiederholen verändert Geometrie.")?;
    save(&mut p, &path, 4)?;
    let link = p.book.cuts.0[&key].clone();
    let mut previous = Pad::new(&p, Some(&key), false)?;
    previous.draft.delta[1] = "155".into();
    previous.prepare(&p, false)?;
    let sketch = p.book.solids.0[&link.tool].sketch.clone();
    let mut source = p.book.sketches.0[&sketch].clone();
    let raw = source.clone();
    source.shape = source
        .shape
        .transform(|v| super::p(21.10 + (v.x - 21.) * 1.25, v.y));
    let change = crate::profil::ProfileChange::preview(&p, Some(&sketch), Some(source))?;
    check(
        change.effects.len() >= 4,
        "Folgen in beiden Geschossen und an der Bezugskante erwartet.",
    )?;
    change.apply(&mut p)?;
    let stale = previous
        .submit(&mut p)
        .expect_err("Veraltete Freigabe angenommen.");
    save(&mut p, &path, 5)?;
    let data2 = snapshots(&p, dir, "Verbreitert", &key)?;
    let changed = p.book.clone();
    let now = link.calculate(&p.book)?;
    let seg = now.tracked.ok_or("Bezug verloren.")?;
    check(
        (length(&seg) - 1.5).abs() < 1e-8 && seg.key == marked,
        "Bezugskante blieb nicht erhalten.",
    )?;
    let mut wrong = raw;
    wrong.shape = wrong.shape.transform(|v| v + super::p(20., 0.));
    let outside = crate::profil::ProfileChange::preview(&p, Some(&sketch), Some(wrong))
        .err()
        .ok_or("Außenliegendes Werkzeug bestätigt.")?;
    let mut pad = Pad::new(&p, Some(&key), false)?;
    pad.prepare(&p, true)?;
    pad.submit(&mut p)?;
    check(
        p.book.cuts.is_empty()
            && p.book.sketches == changed.sketches
            && p.book.solids == changed.solids,
        "Lösen verändert die Quellen.",
    )?;
    save(&mut p, &path, 6)?;
    store(
        dir,
        "Geloest.ifc",
        crate::ifc::write(&p.doc, &p.book, &p.book.meta)?,
    )?;
    p.history(false);
    check(changed == p.book, "Rücknahme nach Lösen.")?;
    save(&mut p, &path, 7)?;
    let (loaded_doc, loaded, r) = crate::modellkern::load(&path)?;
    check(
        loaded.cuts.0[&key].calculate(&loaded)? == now,
        "Ergebnis beim Lesen verändert.",
    )?;
    let mut reopened = Plan::new(&Context::default());
    reopened.show_residence(loaded_doc, loaded);
    let window = crate::raum::check_cut_scene(&reopened)?;
    Ok(
        json!({"fenster3d":window,"schritte":[data1,data2],"kennung":key,"werkzeug":link.tool,"querschnitt":sketch,
        "revisionen":r.number,"direkt_gleich":true,"auftrag":offer,"sekunden":elapsed,
        "korrigiert_m":link.offset,"bezug":seg,"folgen":change.effects,"abgewiesen":[denied,stale,outside]}),
    )
}
pub(crate) fn run() -> R<()> {
    let ai = std::env::args_os().any(|a| a == "--schacht-ki-test");
    let root = File::new(env!("CARGO_MANIFEST_DIR")).join("Test/CAD-09");
    let version = env!("CARGO_PKG_VERSION");
    let label = if ai { "Lokal" } else { "Schacht" };
    let dir = (1..1000)
        .map(|k| root.join(format!("{version}-{label}-{k:02}")))
        .find(|d| !d.exists())
        .ok_or("Kein Messordner.")?;
    fs::create_dir(&dir).map_err(|e| e.to_string())?;
    match try_plan(&dir, ai) {
        Ok(report) => store(
            &dir,
            "Schritte.json",
            serde_json::to_vec_pretty(&report).map_err(|e| e.to_string())?,
        ),
        Err(e) => {
            store(&dir, "Fehler.txt", &e)?;
            Err(e)
        }
    }
}
