use super::*;
use crate::aufnahme::depot::io;
use eframe::egui::Context;
use serde_json::json;
use std::fs;
use std::path::Path;
pub(crate) fn run() -> Result<()> {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/AUF-07");
    let version = env!("CARGO_PKG_VERSION");
    let dir = (0..1000)
        .map(|i| {
            if i == 0 {
                base.join(version)
            } else {
                base.join(format!("{version}-{i:02}"))
            }
        })
        .find(|p| !p.exists())
        .ok_or("Kein freier Prüfordner.")?;
    fs::create_dir(&dir).map_err(io)?;
    let pr = Progress::default();
    let mut p = Plan::new(&Context::default());
    let (d, b) = crate::wohnhaus::project()?;
    p.show_residence(d, b);
    let path = dir.join("Kamerabahn.kplan");
    p.save_to(&path, "kplan")?;
    let mut output = vec![];
    for ext in ["fotos", "mp4", "mov"] {
        let start = std::time::Instant::now();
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
        let pair_ms = start.elapsed().as_secs_f64() * 1000.;
        let s = &mut batch.choice;
        if s.lens.is_none() {
            if s.compute(&pr).is_ok() {
                return Err("Rekonstruktion ohne Kalibrierung.".into());
            }
            let mut l = Lens::pinhole([800, 540]);
            l.fx = 700.;
            l.fy = 700.;
            s.lens = Some(l);
            s.profile = Some("Rundgang · synthetische Kamera".into());
        }
        let watch = std::time::Instant::now();
        let reconstruction = s.compute(&pr)?;
        let duration = watch.elapsed().as_secs_f64() * 1000.;
        if reconstruction.model.poses.len() != 6
            || reconstruction.model.points.len() < 150
            || reconstruction.model.rms() > 0.6
            || reconstruction.model.confirmed() < 80
        {
            return Err("Kamerabahn oder Punktwolke unvollständig.".into());
        }
        let summary = serde_json::json!({"anzahl":reconstruction.model.points.len(),"mehrfach":reconstruction.model.confirmed(),"rms_px":reconstruction.model.rms(),"quelle":reconstruction.source});
        s.depth = Some(reconstruction);
        s.validate_geometry()?;
        let sub = dir.join(ext);
        fs::create_dir(&sub).map_err(io)?;
        let reasons = s.frames.iter().map(|x| x.reason).collect::<Vec<_>>();
        let mut disabled = BTreeSet::new();
        let mut used = vec![];
        for (i, r) in reasons.iter().enumerate() {
            if r.is_none() {
                used.push(i)
            } else {
                disabled.insert(i);
            }
        }
        if s.links.is_empty() {
            return Err(format!("Keine Verbindung bei {ext}: {reasons:?}"));
        }
        for (name, data) in s.documents()? {
            fs::write(sub.join(name), data).map_err(io)?
        }
        if s.indices().len() != 6
            || s.links.len() != 5
            || s.links.iter().any(|l| l.active() < 40)
            || !reasons.contains(&Some(Rejected::Blur))
            || !reasons.contains(&Some(Rejected::Same))
        {
            return Err(format!("{ext} · Auswahl {used:?}, Verteilung {reasons:?}."));
        }
        let before = p.book.clone();
        let old = s.active();
        let mut stale = s.clone();
        stale.lens.as_mut().unwrap().fx += 1.;
        if stale.validate_geometry().is_ok() {
            return Err("Geänderte Kamera übersehen.".into());
        }
        s.links[0].removed.insert(2);
        if s.validate_geometry().is_ok() {
            return Err("Entferntes Punktpaar übersehen.".into());
        }
        s.depth = None;
        s.depth = Some(s.compute(&pr)?);
        s.validate_geometry()?;
        let corrected = s.depth.as_ref().unwrap();
        fs::write(
            sub.join("Korrigiert.json"),
            serde_json::to_vec_pretty(corrected).map_err(|e| e.to_string())?,
        )
        .map_err(io)?;
        let mut bad = s.clone();
        bad.depth.as_mut().unwrap().model.points[0].xyz[0] += 0.4;
        if bad.validate_geometry().is_ok() {
            return Err("Verfälschter Punkt blieb unerkannt.".into());
        }
        s.validate(None)?;
        let rid = s.digest()?;
        let prep = lokal::prepare(&path, &p.book.media, &batch.originals, "Bildfolge", &pr)?;
        p.commit_images(&before.images, s.clone(), prep)?;
        let saved = p.book.clone();
        p.history(false);
        if p.book != before {
            return Err("Rücknahme unvollständig.".into());
        }
        p.history(true);
        if p.book != saved {
            return Err("Wiederholung unvollständig.".into());
        }
        p.save_to(&path, "kplan")?;
        let (d, b, rev) = crate::modellkern::load(&path)?;
        if d != p.doc || b != p.book {
            return Err("Gespeicherte Aufnahme weicht ab.".into());
        }
        let current = b.images.0.last().ok_or("Bildserie fehlt.")?;
        let again = Batch::reopen(&path, &b.media, current, &pr)?;
        if again.choice.digest()? != rid || again.choice.active() + 1 != old {
            return Err("Abgewählter Punkt ging verloren.".into());
        }
        output.push(json!({"art":ext,"paar_ms":pair_ms,"dauer_ms":duration,"raum":summary,"genutzt":used,"ausgeschlossen":disabled,"entfernt":2,
             "kandidaten":s.links.iter().map(|l|l.pair.candidates).sum::<u32>(),"paare":old,"aktiv":s.active(),"revision":rev.number,"auswahl_sha":rid}));
    }
    let audit = depot::audit(&path, &p.book.media, &pr)?;
    if !audit.clear() {
        return Err(audit.report());
    }
    fs::write(
        dir.join("Pruefung.json"),
        serde_json::to_vec_pretty(&output).map_err(|e| e.to_string())?,
    )
    .map_err(io)?;
    Ok(())
}
