use super::dialog::Pad;
use super::*;
use eframe::egui::Context;
use serde_json::json;
use std::{fs, sync::atomic::AtomicBool, time::Instant};
fn plan() -> R<Plan> {
    let mut p = Plan::new(&Context::default());
    let (d, b) = crate::wohnhaus::project()?;
    p.show_residence(d, b);
    p.perspective = false;
    Ok(p)
}
fn verify(v: bool, s: &str) -> R<()> {
    if v {
        Ok(())
    } else {
        Err(s.into())
    }
}
fn crossing() -> Profile {
    Profile::new(Path::polygon(&[p(0., 0.), p(6., 4.), p(0., 4.), p(6., 0.)]).unwrap())
}
pub(crate) fn screen(plan: &mut Plan, k: usize) -> R<()> {
    let (d, b) = crate::wohnhaus::project()?;
    plan.show_residence(d, b);
    plan.perspective = false;
    plan.open_profiles("");
    let mut pad = plan.profiler.pad.take().ok_or("Profilwerkzeug fehlt.")?;
    pad.load_example();
    match k {
        71 => {}
        72 => {
            pad.side = true;
            pad.state.sketch.select(Some(Index::new(0, 2)));
            pad.refresh()
        }
        73 => {
            pad.prepare(plan, false)?;
            pad.side = true
        }
        74 => {
            pad.state.sketch = skizze::Sketch::existing(crossing());
            pad.state.title = "Kanten prüfen".into();
            pad.refresh()
        }
        75 => {
            pad.text = auftrag::EXAMPLE.into();
            pad.offer = Some(auftrag::direct(&pad.text)?);
            pad.side = true;
            pad.prompt = true
        }
        76 => {
            pad.state.sketch.geom = Some(niche().transform(|v| v * 0.68 + p(1.35, 1.52)));
            pad.refresh();
            pad.prepare(plan, false)?;
            pad.check.as_ref().unwrap().apply(plan)?;
            plan.profiler = Default::default();
            plan.note(
                "Altbaunische im Grundriss. Profile öffnet die Kanten und Maße.",
                false,
            );
            return Ok(());
        }
        _ => return Err("Unbekannte Ansicht.".into()),
    }
    plan.profiler.pad = Some(pad);
    Ok(())
}
pub(crate) fn run(live: bool) -> R<()> {
    let mode = if live { "Lokal" } else { "Kontur" };
    let version = env!("CARGO_PKG_VERSION");
    let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/CAD-05");
    let dir = (1..1000)
        .map(|k| base.join(format!("{version}-{mode}-{k:02}")))
        .find(|d| !d.exists())
        .ok_or("Kein Messordner frei.")?;
    let io = |e: std::io::Error| e.to_string();
    fs::create_dir(&dir).map_err(io)?;
    let mut plan = plan()?;
    let seed = (plan.doc.clone(), plan.book.clone());
    let mut pad = Pad::new(&plan, None)?;
    pad.load_example();
    let mut open = niche();
    open.outside.edges.pop();
    let first = open.measure().unwrap_err();
    let mut touch = niche();
    touch.holes[0] = Path::circle(p(2., 0.65), 0.65).unwrap();
    let bad = [
        first,
        crossing().measure().unwrap_err(),
        touch.measure().unwrap_err(),
    ];
    verify(
        first.why == Problem::Open && bad[1].why == Problem::Crossing,
        "Fehlerart stimmt nicht.",
    )?;
    pad.prepare(&plan, false)?;
    let r = pad.check.take().ok_or("Keine Veränderung.")?;
    let a = r.after.as_ref().unwrap();
    let metrics = a.shape.measure().map_err(cause)?;
    let file = dir.join("Nische.kplan");
    r.apply(&mut plan)?;
    verify(
        plan.book.sketches.0.get(&r.key) == Some(a),
        "Andere Eingabe als in der Freigabe.",
    )?;
    verify(r.apply(&mut plan).is_err(), "Freigabe zweimal angewandt.")?;
    plan.save_to(&file, "kplan")?;
    let (d, b, rev) = crate::modellkern::load(&file)?;
    verify(
        rev.number == 1 && d == plan.doc && b == plan.book,
        "Profil ging beim Speichern verloren.",
    )?;
    plan.history(false);
    verify(
        plan.doc == seed.0 && plan.book == seed.1,
        "Rücknahme unvollständig.",
    )?;
    plan.history(true);
    verify(
        plan.doc == d && plan.book == b,
        "Wiederholung unvollständig.",
    )?;
    // Beim erneuten Öffnen muss die Dateirevision am normalen Einstieg
    // gebunden werden. Ein reines Einsetzen des Modells wäre eine neue Datei.
    plan = Plan::new(&Context::default());
    plan.request_path(file.clone());
    verify(
        plan.files.project_path() == Some(file.as_path())
            && plan.files.revision().is_some_and(|x| x.number == 1)
            && plan.doc == d
            && plan.book == b,
        "Der Dateieinstieg hat die Revision nicht gebunden.",
    )?;
    let mut edit = Pad::new(&plan, Some(&r.key))?;
    edit.state.sketch.selected = Some(Index::new(0, 2));
    edit.state
        .sketch
        .reposition(Index::new(0, 2), skizze::Handle::Via, p(7.25, 3.))?;
    edit.refresh();
    edit.prepare(&plan, false)?;
    let changed = edit.check.take().unwrap();
    let revised = changed
        .after
        .as_ref()
        .unwrap()
        .shape
        .measure()
        .map_err(cause)?;
    verify(
        changed.key == r.key && revised.area > metrics.area,
        "Kreisbogen nicht geändert.",
    )?;
    changed.apply(&mut plan)?;
    plan.save_to(&file, "kplan")?;
    plan.history(false);
    plan.save_to(&file, "kplan")?;
    let (da, ba, rev) = crate::modellkern::load(&file)?;
    verify(
        da == plan.doc
            && ba == plan.book
            && rev.number == 3
            && ba.sketches.0.get(&r.key) == Some(a),
        "Korrektur oder Rücknahme nicht gespeichert.",
    )?;
    let svg = export::svg(a)?;
    let dxf = export::dxf(a)?;
    fs::write(dir.join("Nische.svg"), svg).map_err(io)?;
    fs::write(dir.join("Nische.dxf"), dxf).map_err(io)?;
    let marks = [0.0005, 0.015, 0.2];
    let mut render = vec![];
    for e in marks {
        let line = a.shape.outside.polyline(e, 65536).map_err(cause)?;
        render.push(
            json!({"sehnenfehler":e,"punkte":line.len(),"werte":a.shape.measure().map_err(cause)?}),
        )
    }
    let start = Instant::now();
    let data = if live {
        auftrag::local(None, auftrag::LIVE.into(), &AtomicBool::new(false))?.1
    } else {
        auftrag::direct(auftrag::EXAMPLE)?
    };
    let wait = start.elapsed().as_millis();
    let actual = data.recipe.profile()?;
    let expected = auftrag::direct(auftrag::EXAMPLE)?.recipe.profile()?;
    if actual != expected {
        fs::write(
            dir.join("Abweichung.json"),
            serde_json::to_vec_pretty(&data).map_err(|e| e.to_string())?,
        )
        .map_err(io)?;
        return Err("Maße des lokalen Vorschlags weichen vom Referenzrechteck ab.".into());
    }
    let mut v = Pad::new(&plan, None)?;
    v.offer = Some(data.clone());
    v.accept_offer()?;
    verify(
        v.state.sketch.geom.as_ref() == Some(&expected) && plan.book == ba,
        "Vorschau verändert Plan.",
    )?;
    v.state
        .sketch
        .reposition(Index::new(0, 0), skizze::Handle::End, p(6.1, 0.))?;
    v.refresh();
    v.prepare(&plan, false)?;
    let r2 = v.check.take().unwrap();
    r2.apply(&mut plan)?;
    let other = dir.join("Mit-Auftrag.kplan");
    plan.save_to(&other, "kplan")?;
    let (_, reopened, _) = crate::modellkern::load(&other)?;
    verify(
        reopened.sketches.0.get(&r2.key) == r2.after.as_ref(),
        "Korrigierter Auftrag fehlt.",
    )?;
    plan.history(false);
    verify(plan.book == ba, "Falscher Stand nach Rücknahme.")?;
    let report = json!({"version":version,"schluessel":r.key,"ausgang":a,"werte":metrics,"schritte":[1,2,3],
        "geaendert":changed.after,"neue_werte":revised,"darstellung":render,"abgelehnt":bad,
        "anweisung":data,"zeit_ms":wait,"kandidaten":actual,"korrigiert":r2.after,"auftrag_id":r2.key});
    fs::write(
        dir.join("Kontrolle.json"),
        serde_json::to_vec_pretty(&report).map_err(|e| e.to_string())?,
    )
    .map_err(io)?;
    fs::write(
        base.join(format!("Letzter-{mode}.txt")),
        dir.file_name().unwrap().to_string_lossy().as_bytes(),
    )
    .map_err(io)?;
    Ok(())
}
