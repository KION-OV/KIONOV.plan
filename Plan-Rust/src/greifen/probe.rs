use super::ansicht::Mode;
use super::dialog::Pad;
use super::*;
use eframe::egui::Context;
use serde_json::{json, Value};
use std::{fs, path::Path, sync::atomic::AtomicBool, time::Instant};
fn check(v: bool, msg: &str) -> R<()> {
    if v {
        Ok(())
    } else {
        Err(msg.into())
    }
}
pub(super) fn home(p: &mut Plan) -> R<()> {
    let (d, mut b) = crate::typen::probe::residence()?;
    b.meta.scale = 100;
    b.meta.format = 1;
    p.show_residence(d, b);
    p.perspective = false;
    p.ng.open = false;
    p.ng.auto = false;
    p.select(Some(125));
    Ok(())
}
pub(crate) fn screen(p: &mut Plan, k: usize) -> R<()> {
    home(p)?;
    let id = if k == 125 { 126 } else { 125 };
    p.select(Some(id));
    let mut pad = Pad::new(p, id)?;
    if k == 125 {
        pad.draft.station = Station::Start;
        pad.draft.size = pad
            .draft
            .size
            .with(Axis::Width, 2.1, Station::Start, Hold::Height);
        pad.view.mode = Mode::Plan;
    } else {
        pad.prompt = true;
        pad.task = auftrag::EXAMPLE.into();
        pad.direct()?;
        if k != 122 {
            pad.accept()?;
            pad.fill(Axis::Lower, false);
        }
        match k {
            118 => {}
            119 => pad.view.mode = Mode::Front,
            120 => pad.view.mode = Mode::Cut,
            121 => pad.view.mode = Mode::Plan,
            122 => {
                pad.side = true;
                pad.view.mode = Mode::Front
            }
            123 => {
                pad.fill(Axis::Lower, true);
                pad.field = "108 cm".into();
                pad.edit_value()?;
                pad.prepare(p)?;
                pad.view.mode = Mode::Cut;
            }
            124 => {
                pad.fill(Axis::Width, true);
                pad.field = "2,65 m".into();
                pad.view.mode = Mode::Front
            }
            126 => {
                pad.draft.size.sill = 2.2;
                pad.side = true;
                pad.view.mode = Mode::Cut
            }
            127 => {
                pad.view.yaw = 2.54;
                pad.view.pitch = 0.56;
                pad.view.zoom = 1.08;
                pad.side = true;
            }
            _ => return Err("Unbekannte Griffansicht.".into()),
        }
    }
    p.grips = Editor {
        open: true,
        voice: false,
        pad: Some(Box::new(pad)),
    };
    Ok(())
}
fn save(p: &mut Plan, path: &Path, revision: u64) -> R<()> {
    p.save_to(path, "kplan")?;
    let (d, b, r) = crate::modellkern::load(path)?;
    check(
        d == p.doc && b == p.book && r.number == revision,
        "Dateirevision weicht ab.",
    )
}
fn store(dir: &Path, file: &str, data: impl AsRef<[u8]>) -> R<()> {
    fs::write(dir.join(file), data).map_err(|e| e.to_string())
}
fn output(p: &Plan, dir: &Path, name: &str) -> R<()> {
    let (d, b) = (&p.doc, &p.book);
    store(dir, &format!("{name}.svg"), crate::export::svg_book(d, b))?;
    store(dir, &format!("{name}.dxf"), crate::export::dxf_book(d, b))?;
    store(
        dir,
        &format!("{name}.ifc"),
        crate::ifc::write(d, b, &b.meta)?,
    )?;
    store(
        dir,
        &format!("{name}.pdf"),
        crate::planblatt::pdf(d, b, &b.meta)?,
    )?;
    let t = crate::mengen::tables(d, b, &b.meta);
    store(
        dir,
        &format!("{name}-Fenster.csv"),
        crate::mengen::csv(&t[2], &b.meta),
    )?;
    store(
        dir,
        &format!("{name}-Mengen.csv"),
        crate::mengen::csv(&t[1], &b.meta),
    )?;
    let layers = crate::mengen::materialien(d, b, &b.meta);
    store(
        dir,
        &format!("{name}-Schichten.csv"),
        crate::mengen::csv(&layers.0, &b.meta),
    )?;
    store(dir, &format!("{name}.json"), crate::detail::encode(d, b))
}
fn try_plan(dir: &Path, ai: bool) -> R<Value> {
    let mut p = Plan::new(&Context::default());
    home(&mut p)?;
    let path = dir.join("Fenster.kplan");
    save(&mut p, &path, 1)?;
    let (d, b) = (p.doc.clone(), p.book.clone());
    output(&p, dir, "Ausgang")?;
    fs::copy(&path, dir.join("Wand-122.kplan")).map_err(|e| e.to_string())?;
    let mut pad = Pad::new(&p, 125)?;
    pad.prompt = true;
    let before = pad.draft.size;
    let now = Instant::now();
    if ai {
        pad.task = auftrag::LIVE.into();
        let (srv, q) = auftrag::local(
            p.server.clone(),
            pad.task.clone(),
            before,
            pad.draft.station,
            pad.draft.hold,
            &AtomicBool::new(false),
        )?;
        p.server = Some(srv);
        pad.receive(q)?
    } else {
        pad.task = auftrag::EXAMPLE.into();
        pad.direct()?
    }
    let elapsed = now.elapsed().as_secs_f64();
    let offer = pad.offer.clone().ok_or("Kein Angebot.")?;
    pad.previous = true;
    check(
        pad.accept().is_err() && p.doc == d && p.book == b,
        "Ausgangslage darf nichts übernehmen.",
    )?;
    pad.previous = false;
    pad.accept()?;
    let mut manual = Pad::new(&p, 125)?;
    manual.draft.hold = Hold::Head;
    for (a, t) in [(Axis::Lower, "1,05 m"), (Axis::Width, "260 cm")] {
        manual.fill(a, true);
        manual.field = t.into();
        manual.edit_value()?;
    }
    let s = manual.draft.size;
    check(
        s.same(&pad.draft.size)
            && s.same(&Size {
                left: 0.9,
                width: 2.6,
                height: 1.25,
                sill: 1.05,
            }),
        "Manuelle Maße weichen ab.",
    )?;
    manual.prepare(&p)?;
    pad.prepare(&p)?;
    let proposed = pad.review.clone().ok_or("Freigabe fehlt.")?;
    check(
        proposed.change == manual.review.as_ref().unwrap().change,
        "Geometrie und Mengen sind abweichend.",
    )?;
    check(p.doc == d && p.book == b, "Vorschau verändert Haus.")?;
    p.select(Some(124));
    let no_selection = pad.submit(&mut p).expect_err("Falsche Auswahl übernommen.");
    p.select(Some(125));
    let original = pad.draft;
    pad.draft.size.width += 0.1;
    let no_change = pad
        .submit(&mut p)
        .expect_err("Ungesehene Korrektur übernommen.");
    pad.draft = original;
    pad.submit(&mut p)?;
    save(&mut p, &path, 2)?;
    output(&p, dir, "Sturz")?;
    let installed = (p.doc.clone(), p.book.clone());
    p.history(false);
    check(
        p.doc == d && p.book == b,
        "Rücknahme des Fenstermaßes unvollständig.",
    )?;
    save(&mut p, &path, 3)?;
    p.select(Some(125));
    let stale = proposed
        .apply(&mut p, s)
        .expect_err("Frühere Revision wurde verwendet.");
    p.history(true);
    check(
        p.doc == installed.0 && p.book == installed.1,
        "Wiederherstellung unvollständig.",
    )?;
    save(&mut p, &path, 4)?;
    p.select(Some(125));
    let mut pad = Pad::new(&p, 125)?;
    pad.prompt = true;
    pad.task = "Fenster Brüstung 112 cm, Sturz fest".into();
    pad.direct()?;
    pad.accept()?;
    pad.fill(Axis::Lower, true);
    pad.field = "1080".into();
    pad.edit_value()?;
    pad.prepare(&p)?;
    let corrected = pad.review.clone().ok_or("Korrektur fehlt.")?;
    pad.submit(&mut p)?;
    save(&mut p, &path, 5)?;
    output(&p, dir, "Korrektur")?;
    let window_changed = (p.doc.clone(), p.book.clone());
    p.select(Some(126));
    let mut door = Pad::new(&p, 126)?;
    door.draft.station = Station::Start;
    door.fill(Axis::Width, true);
    door.field = "2100 mm".into();
    door.edit_value()?;
    door.prepare(&p)?;
    let reversed = door.review.clone().ok_or("Türfreigabe fehlt.")?;
    door.submit(&mut p)?;
    save(&mut p, &path, 6)?;
    check(
        reversed.change.item.a.dist(reversed.basis.original.a) < 1e-10,
        "Türband am festen Bezugspunkt gewandert.",
    )?;
    output(&p, dir, "Tuer")?;
    p.history(false);
    check(
        p.doc == window_changed.0 && p.book == window_changed.1,
        "Tür nicht zurückgenommen.",
    )?;
    save(&mut p, &path, 7)?;
    let mut invalid = corrected.change.size;
    invalid.sill = 2.2;
    let head_error = corrected
        .basis
        .valid(invalid)
        .expect_err("Sturzkollision übersehen.");
    Ok(
        json!({"version":env!("CARGO_PKG_VERSION"),"seconds":elapsed,"order":offer,
        "proposed":proposed,"corrected":corrected,"reversed":reversed,"manual":s,
        "blocked":[no_selection,no_change,stale,head_error]}),
    )
}
pub(crate) fn run() -> R<()> {
    let ai = std::env::args_os().any(|a| a == "--griff-ki-test");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/CAD-10");
    let version = env!("CARGO_PKG_VERSION");
    let label = if ai { "Lokal" } else { "Fenster" };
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
