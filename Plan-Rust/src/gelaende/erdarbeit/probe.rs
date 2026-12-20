use super::*;
use ansicht::Pad;
use eframe::egui::Context;
use serde_json::json;
use std::fs;
fn check(cond: bool, m: &str) -> R<()> {
    if cond {
        Ok(())
    } else {
        Err(m.into())
    }
}
fn house() -> R<Plan> {
    let mut p = Plan::new(&Context::default());
    let (d, b) = crate::wohnhaus::project()?;
    p.show_residence(d, b);
    p.perspective = false;
    Ok(p)
}
fn save(p: &mut Plan, file: &Path, k: u64) -> R<()> {
    p.save_to(file, "kplan")?;
    let (d, b, r) = crate::modellkern::load(file)?;
    check(
        r.number == k && p.doc == d && p.book == b,
        "Projektstand ging beim Speichern verloren.",
    )
}
pub(crate) fn screen(p: &mut Plan, k: usize) -> R<()> {
    let (d, b) = crate::wohnhaus::project()?;
    p.show_residence(d, b);
    p.perspective = false;
    p.open_earthwork("");
    let mut v = p.grading.process.take().ok_or("Gelände fehlt.")?;
    v.example()?;
    match k {
        77 => (),
        78 => {
            v.form.stage = Stage::Stock;
            v.show_edges = true;
            v.recalc();
            v.pinned = Some(Point::new(4.5, 2.4))
        }
        79 => {
            v.partial()?;
            v.show_edges = true
        }
        80 => v.order(auftrag::EXAMPLE)?,
        81 => {
            v.partial()?;
            v.prepare(p, false)?
        }
        82 => {
            let mut ground = Site::sample().land.ok_or("Hofwiese fehlt.")?;
            for n in &mut ground.points {
                n.z += 129.
            }
            v.stock(ground);
            v.form.design_3d = true;
            v.form.plane = ["0", "0", "128,55", "0,7", "-1"].map(String::from);
            v.recalc();
            v.prepare(p, false)?;
            v.apply(p)?;
            p.grading = Default::default();
            p.perspective = true;
            p.bau.cap = true;
            p.note(
                "Planum in 3D. Unter Grundstück die Erdarbeiten und Höhen prüfen.",
                false,
            );
            return Ok(());
        }
        _ => return Err("Unbekannte Ansicht.".into()),
    }
    p.grading.process = Some(v);
    Ok(())
}
pub(crate) fn run() -> R<()> {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/BIM-08");
    let version = env!("CARGO_PKG_VERSION");
    let folder = (1..1000)
        .map(|i| base.join(format!("{version}-Keil-{i:02}")))
        .find(|d| !d.exists())
        .ok_or("Kein Messordner frei.")?;
    let io = |e: std::io::Error| e.to_string();
    fs::create_dir(&folder).map_err(io)?;
    let file = folder.join("Baugrund.kplan");
    let mut p = house()?;
    let saved = p.book.clone();
    let doc = p.doc.clone();
    let mut v = Pad::new(&p);
    v.example()?;
    v.prepare(&p, false)?;
    check(
        p.book == saved && v.valid()?.result.totals.cut == 36.,
        "Keil oder Vorschau fehlerhaft.",
    )?;
    let mut stale = Pad::new(&p);
    stale.example()?;
    stale.prepare(&p, false)?;
    v.apply(&mut p)?;
    check(
        stale.apply(&mut p).is_err(),
        "Geänderter Plan wurde überschrieben.",
    )?;
    datei::proof(&folder.join("Keil"), &p.book.site)?;
    save(&mut p, &file, 1)?;
    let first = p.book.clone();
    p.history(false);
    check(
        p.book == saved && p.doc == doc,
        "Standort nach Rücknahme verändert.",
    )?;
    p.history(true);
    check(
        p.book == first && p.doc == doc,
        "Standort nach Wiederholung verändert.",
    )?;
    p = Plan::new(&Context::default());
    p.request_path(file.clone());
    check(
        p.book == first && p.doc == doc && p.files.project_path() == Some(file.as_path()),
        "Datei nicht normal geöffnet.",
    )?;
    let mut v = Pad::new(&p);
    let path = folder.join("Soll.csv");
    write_local(&path, TEIL)?;
    v.read(true, &path)?;
    v.prepare(&p, false)?;
    let refused = v
        .apply(&mut p)
        .expect_err("Ohne Bestätigung darf bei fehlender Abdeckung keine Übernahme erfolgen.");
    check(p.book == first, "Teilübernahme ohne Freigabe.")?;
    v.accepted_gap = true;
    v.apply(&mut p)?;
    save(&mut p, &file, 2)?;
    datei::proof(&folder.join("Teilflaeche"), &p.book.site)?;
    p.history(false);
    check(p.book == first, "Teilfläche nicht rücknehmbar.")?;
    save(&mut p, &file, 3)?;
    let mut v = Pad::new(&p);
    v.order(auftrag::EXAMPLE)?;
    let suggestion = v.proposal.clone().ok_or("Keine Höhenlösung.")?;
    check(
        (suggestion.request.z - 128.92).abs() < 1e-8,
        "Falscher Ausgleich.",
    )?;
    v.accept()?;
    let mut manual = Pad::new(&p);
    manual.form.plane = ["0", "0", "128,92", "2", "-1"].map(String::from);
    manual.recalc();
    check(
        v.valid()?.design == manual.valid()?.design
            && v.valid()?.result.totals == manual.valid()?.result.totals,
        "Weg von Hand weicht ab.",
    )?;
    v.form.design_3d = true;
    v.recalc();
    v.prepare(&p, false)?;
    v.apply(&mut p)?;
    save(&mut p, &file, 4)?;
    datei::proof(&folder.join("Ausgleich"), &p.book.site)?;
    let balanced = p.book.clone();
    let mut v = Pad::new(&p);
    v.form.plane[2] = "129,045".into();
    v.recalc();
    v.prepare(&p, false)?;
    check(p.book == balanced, "Vorschau nicht getrennt.")?;
    v.apply(&mut p)?;
    save(&mut p, &file, 5)?;
    datei::proof(&folder.join("Korrektur"), &p.book.site)?;
    check(
        (v.valid()?.result.totals.surplus + 12.).abs() < 1e-8,
        "Korrektur um 125 mm stimmt nicht.",
    )?;
    let changed = p.book.clone();
    p.history(false);
    check(p.book == balanced, "Auftrag nicht wiederhergestellt.")?;
    p.history(true);
    check(p.book == changed, "Korrektur fehlt.")?;
    let mut v = Pad::new(&p);
    v.prepare(&p, true)?;
    v.apply(&mut p)?;
    check(
        p.book.site.work.is_none() && p.book.site.land == first.site.land,
        "Bestand entfernt.",
    )?;
    p.history(false);
    check(
        p.book == changed && p.doc == doc,
        "Ausgangsdaten der anderen Modelle verändert.",
    )?;
    let mut survey = Pad::new(&p);
    let mut data = Site::sample().land.ok_or("Messpunkte fehlen.")?;
    for n in &mut data.points {
        n.z += 129.
    }
    survey.stock(data);
    survey.form.plane = ["0", "0", "128,55", "0,7", "-1"].map(String::from);
    survey.recalc();
    survey.prepare(&p, false)?;
    survey.apply(&mut p)?;
    datei::proof(&folder.join("Hofwiese"), &p.book.site)?;
    p.save_to(&folder.join("Hofwiese.kplan"), "kplan")?;
    let answer = json!({"version":version,"teilflaeche":refused,"vorschlag":suggestion,"stand":5,"punkte":p.book.site.land.as_ref().unwrap().points.len()});
    fs::write(
        folder.join("Pruefung.json"),
        serde_json::to_vec_pretty(&answer).map_err(|e| e.to_string())?,
    )
    .map_err(io)?;
    fs::write(
        base.join("Letzter.txt"),
        folder.file_name().unwrap().to_string_lossy().as_bytes(),
    )
    .map_err(io)?;
    Ok(())
}
