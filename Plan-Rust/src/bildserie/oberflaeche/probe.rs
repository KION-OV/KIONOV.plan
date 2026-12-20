//! Vollständige lokale Probe aus Fotoreihe und zwei Videocontainern.
use super::*;
use crate::{app::Plan, aufnahme::depot::io};
use eframe::egui::Context;
use serde_json::json;
use std::{fs, path::Path, time::Instant};

pub(crate) fn run() -> Result<()> {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/AUF-10");
    let version = env!("CARGO_PKG_VERSION");
    let dir = (0..1000)
        .map(|k| {
            if k == 0 {
                base.join(version)
            } else {
                base.join(format!("{version}-{k:02}"))
            }
        })
        .find(|d| !d.exists())
        .ok_or("Kein freier Prüfordner.")?;
    fs::create_dir(&dir).map_err(io)?;
    let pr = Progress::default();
    let mut p = Plan::new(&Context::default());
    let (d, b) = crate::wohnhaus::project()?;
    p.show_residence(d, b);
    let path = dir.join("Tiefen.kplan");
    p.save_to(&path, "kplan")?;
    let mut report = vec![];
    for ext in ["fotos", "mp4", "mov"] {
        let mut batch = if ext == "fotos" {
            Batch::demo(&pr)?
        } else {
            let file = base
                .parent()
                .unwrap()
                .join("AUF-06/Eingang")
                .join(format!("Rundgang.{ext}"));
            Batch::make(vec![Input::file(file)?], Clip::default(), false, &pr)?
        };
        let s = &mut batch.choice;
        if s.lens.is_none() {
            let mut lens = Lens::pinhole([800, 540]);
            lens.fx = 700.;
            lens.fy = 700.;
            s.lens = Some(lens);
            s.profile = Some("Rundgang · synthetische Kamera".into());
        }
        s.depth = Some(s.compute(&pr)?);
        batch.track(false, &pr)?;
        batch.choice.revise(false, &pr)?;
        // Kein Messwert darf die Auswahl der Bildpunkte oder die Tiefensuche beeinflussen.
        let settings = Settings { pivot: 2, step: 4 };
        let now = Instant::now();
        let initial = batch.surface(settings, false, None, &pr)?;
        let first = now.elapsed().as_secs_f64() * 1000.;
        let first_count = pr.counts();
        if first_count.0 == 0
            || first_count.0 != first_count.1
            || initial.record.points < 1000
            || !batch.attach(&initial)?
        {
            return Err("Tiefensuche unvollständig.".into());
        }
        let stop = Progress::default();
        stop.stop();
        if batch.surface(settings, true, Some(&initial), &stop).is_ok() || batch.attach(&initial)? {
            return Err("Abbruch hat die Karte verändert.".into());
        }
        let now = Instant::now();
        let d = batch.surface(settings, true, Some(&initial), &pr)?;
        let seconds = now.elapsed().as_secs_f64() * 1000.;
        if !Arc::ptr_eq(&d.map, &initial.map)
            || !batch.attach(&d)?
            || d.record.interior < 100
            || d.record.verified.unwrap_or(0) < 1000
        {
            return Err("Die Gegenprobe ist unvollständig.".into());
        }
        if pr.counts().0 != pr.counts().1 {
            return Err("Fortschritt fehlt.".into());
        }
        let files = batch.files_with_map(Some(&d))?;
        if files.iter().any(|(n, _)| n.ends_with(".ply")) {
            return Err("Metrische PLY ohne Passmaß.".into());
        }
        let r = batch.choice.depth.as_mut().unwrap();
        let all = massstab::reference(r, ext)?;
        let measures = r.replace(&r.model.visibility(), all)?;
        if measures.controls != 60 || measures.scale.is_none() {
            return Err("Maßbelege fehlen.".into());
        }
        let mut prior = batch.choice.clone();
        prior.revise(true, &pr)?;
        if prior.depth.as_ref().unwrap().surface.is_some() {
            return Err("Alte Karte nach Änderung der Kamera.".into());
        }
        let mut altered = batch.choice.clone();
        altered
            .depth
            .as_mut()
            .unwrap()
            .surface
            .as_mut()
            .unwrap()
            .total += 1;
        if altered.validate_geometry().is_ok() {
            return Err("Beschädigtes Raster akzeptiert.".into());
        }
        let mut bad = batch.clone();
        let mut image = (*bad.photos[0].image).clone();
        image.get_pixel_mut(1, 1)[0] ^= 1;
        bad.photos[0].image = Arc::new(image);
        if bad.surface(settings, true, Some(&d), &pr).is_ok() {
            return Err("Ersetztes Bild akzeptiert.".into());
        }
        let sub = dir.join(ext);
        fs::create_dir(&sub).map_err(io)?;
        let files = batch.files_with_map(Some(&d))?;
        if !files.iter().any(|(n, _)| n.ends_with(".ply")) {
            return Err("Farbige Flächenpunkte fehlen.".into());
        }
        for (name, bytes) in &files {
            fs::write(sub.join(name), bytes).map_err(io)?;
        }
        let old = p.book.clone();
        let stage = lokal::prepare(&path, &p.book.media, &batch.originals, "Bildfolge", &pr)?;
        p.commit_images(&old.images, batch.choice.clone(), stage)?;
        let new = p.book.clone();
        p.history(false);
        if p.book != old {
            return Err("Rücknahme unvollständig.".into());
        }
        p.history(true);
        if p.book != new {
            return Err("Wiederholung unvollständig.".into());
        }
        p.save_to(&path, "kplan")?;
        let (doc, book, rev) = crate::modellkern::load(&path)?;
        if doc != p.doc || book != new || rev.number != report.len() as u64 + 2 {
            return Err("Gespeicherte Aufnahme weicht ab.".into());
        }
        let mut again = Batch::reopen(&path, &book.media, book.images.0.last().unwrap(), &pr)?;
        let saved = again
            .choice
            .depth
            .as_ref()
            .unwrap()
            .surface
            .as_ref()
            .unwrap();
        let replay = again.surface(saved.settings(), saved.verified.is_some(), None, &pr)?;
        if replay.record != *saved
            || again.attach(&replay)?
            || again.files_with_map(Some(&replay))? != files
        {
            return Err("Nachrechnung weicht ab.".into());
        }
        let mut forged = again.clone();
        forged
            .choice
            .depth
            .as_mut()
            .unwrap()
            .surface
            .as_mut()
            .unwrap()
            .digest = "0".repeat(64);
        if forged.attach(&replay).is_ok() {
            return Err("Abweichende Nachrechnung angenommen.".into());
        }
        report.push(json!({"name":ext,"tiefensuche_ms":first,"gegenprobe_ms":seconds,"rezept":d.record,"wiederholt":true,"kontrollen":measures.controls,"revision":rev.number}));
    }
    fs::write(
        dir.join("Pruefung.json"),
        serde_json::to_vec_pretty(&report).map_err(|e| e.to_string())?,
    )
    .map_err(io)?;
    fs::write(
        base.join("Letzte-Probe.txt"),
        dir.file_name().unwrap().to_string_lossy().as_bytes(),
    )
    .map_err(io)?;
    Ok(())
}
