//! Vollständige lokale Probe aus freigegebenen synthetischen Bildern.
use super::*;
use crate::{aufmass::bildmass::Purpose, aufnahme::depot::io};
use eframe::egui::Context;
use serde_json::json;
use std::{fs, path::Path};
pub(crate) fn run(track: bool) -> Result<()> {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/AUF-08");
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
    let path = dir.join("Ausgleich.kplan");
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
        let step = std::time::Instant::now();
        if track {
            let original = s.depth.as_ref().unwrap().model.clone();
            batch.track(false, &pr)?;
            batch.choice.validate_geometry()?;
            let mut clone = batch.clone();
            clone.track(true, &pr)?;
            if clone.choice.depth.as_ref().unwrap().model != original {
                return Err("Ausgangsdaten der Spuren verloren.".into());
            }
            let mut broken = batch.choice.clone();
            let x = broken.depth.as_mut().unwrap().tracking.as_mut().unwrap();
            x.changes[0].observation.pixel[0] += 0.4;
            if broken.validate_geometry().is_ok() {
                return Err("Bildpunkt passt nicht zur Aufnahme.".into());
            }
            let mut altered = batch.choice.clone();
            let x = altered.depth.as_mut().unwrap().tracking.as_mut().unwrap();
            x.changes[0].point = usize::MAX;
            if altered.validate_geometry().is_ok() {
                return Err("Erfundene Beobachtung wurde akzeptiert.".into());
            }
        }
        let track_ms = step.elapsed().as_secs_f64() * 1000.;
        let s = &mut batch.choice;
        let raw = s.clone();
        let sub = dir.join(ext);
        fs::create_dir(&sub).map_err(io)?;
        if track {
            fs::write(
                sub.join("Vor-Ausgleich.json"),
                serde_json::to_vec(&raw.depth.as_ref().unwrap().model)
                    .map_err(|e| e.to_string())?,
            )
            .map_err(io)?;
        }
        let clock = std::time::Instant::now();
        s.revise(false, &pr)?;
        let time_ms = clock.elapsed().as_secs_f64() * 1000.;
        let mut copy = s.clone();
        copy.revise(true, &pr)?;
        let before = &raw.depth.as_ref().unwrap().model;
        let restored = &copy.depth.as_ref().unwrap().model;
        if before.poses != restored.poses
            || before
                .points
                .iter()
                .zip(&restored.points)
                .any(|(a, b)| a.xyz != b.xyz)
        {
            return Err("Ausgangspunkt ging verloren.".into());
        }
        let current = s.depth.as_mut().unwrap();
        let data = massstab::reference(current, ext)?;
        let flags = current.model.visibility();
        let blank = current.model.clone();
        let pre = raw.depth.as_ref().unwrap();
        let initial = crate::aufmass::bildmass::evaluate(
            &pre.source,
            &pre.model,
            &pre.model.visibility(),
            &data,
        )?;
        let baseline = current
            .replace(&flags, data.clone())
            .map_err(|why| format!("{ext} · {why}"))?;
        let mut control = data.clone();
        control[4].mm += 125.;
        let after = current.replace(&flags, control.clone())?;
        if baseline.scale != after.scale
            || blank != current.model
            || baseline.controls != 60
            || baseline.references != 4
            || (after.rows[4].error.unwrap() - baseline.rows[4].error.unwrap() + 125.).abs() > 1e-7
        {
            return Err("Kontrollmaß beeinflusst den Rechenstand.".into());
        }
        let mut same = data[0].clone();
        same.ends.reverse();
        same.purpose = Purpose::Building;
        same.evidence = "Neue Bezeichnung".into();
        control.push(same);
        if current.replace(&flags, control).is_ok() {
            return Err("Doppelte Skalierungsstrecke.".into());
        }
        let mut duplicate = data.clone();
        duplicate[7].evidence = duplicate[0].evidence.clone();
        if current.replace(&flags, duplicate).is_ok() {
            return Err("Doppelter Beleg.".into());
        }
        let mut conflict = data.clone();
        if let Some(bad) = flags.iter().position(|v| !v.good()) {
            conflict[0].ends[0] = bad + 1;
            if current.replace(&flags, conflict).is_ok() {
                return Err("Punkt mit Warnung wurde zugelassen.".into());
            }
        }
        let no_scale = current.replace(&flags, data[4..].to_vec())?;
        if no_scale.scale.is_some() || no_scale.rows.iter().any(|r| r.mm.is_some()) {
            return Err("Unskalierte Strecke hat eine Längeneinheit.".into());
        }
        let final_data = current.replace(&flags, data)?;
        let log = current.adjustment.as_ref().unwrap();
        if log.rms.len() < 2 || current.model.rms() >= before.rms() {
            return Err("Keine Verbesserung der gemeinsamen Geometrie.".into());
        }
        let r = json!({"name":ext,"spuren_pruefung_ms":track_ms,"dauer_ms":time_ms,"vorher":initial,"nachher":final_data,"geometrie_vorher":before.rms(),"geometrie_nachher":current.model.rms(),"stabilisiert":log.stabilized,"versuche":log.attempts,"schritte":log.costs.len()-1,"drift":log.unconstrained_shift,"kontrolle_plus_125":after.rows[4],"faktor_kontrollversuch":after.scale});
        s.validate_geometry()?;
        let check = s.stages()?;
        if check.len() != if track { 3 } else { 2 } || check.iter().any(|v| v.p95.is_none()) {
            return Err("Vergleich der Maßbelege fehlt.".into());
        }
        for (name, file) in s.documents()? {
            fs::write(sub.join(name), file).map_err(io)?;
        }
        let old = p.book.clone();
        let stage = lokal::prepare(&path, &p.book.media, &batch.originals, "Bildfolge", &pr)?;
        p.commit_images(&old.images, s.clone(), stage)?;
        let new = p.book.clone();
        new.images.check_measures(&new.survey)?;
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
            return Err("Gespeicherter Stand weicht ab.".into());
        }
        let again = Batch::reopen(&path, &book.media, book.images.0.last().unwrap(), &pr)?;
        if again.choice != *s {
            return Err("Rekonstruktion weicht beim Öffnen ab.".into());
        }
        let mut wrong = new.clone();
        let mut duplicate = again.choice;
        duplicate.depth.as_mut().unwrap().measures[4].mm += 0.1;
        wrong.images = wrong.images.next(duplicate);
        if wrong.images.check_measures(&new.survey).is_ok() {
            return Err("Inkonsistentes Feldbuch wurde akzeptiert.".into());
        }
        report.push(r);
    }
    let audit = depot::audit(&path, &p.book.media, &pr)?;
    if !audit.clear() {
        return Err(audit.report());
    }
    fs::write(
        dir.join("Feldbuch.csv"),
        p.book.survey.report_csv(&p.doc, &p.book),
    )
    .map_err(io)?;
    fs::write(
        dir.join("Pruefung.json"),
        serde_json::to_vec_pretty(&report).map_err(|e| e.to_string())?,
    )
    .map_err(io)?;
    Ok(())
}

/// QA-05: Eine vollständige Rekonstruktion aus den sieben freigegebenen
/// Fassadenbildern als Hintergrundlast. Liefert die Zahl der Raumpunkte.
pub(crate) fn rekonstruktion(stop: &std::sync::atomic::AtomicBool) -> Result<usize> {
    let pr = Progress::default();
    let mut batch = Batch::demo(&pr)?;
    let s = &mut batch.choice;
    if s.lens.is_none() {
        let mut lens = Lens::pinhole([800, 540]);
        lens.fx = 700.;
        lens.fy = 700.;
        s.lens = Some(lens);
    }
    if stop.load(std::sync::atomic::Ordering::Acquire) {
        return Ok(0);
    }
    let r = s.compute(&pr)?;
    if r.model.points.is_empty() {
        return Err("Rekonstruktion ohne Raumpunkte.".into());
    }
    Ok(r.model.points.len())
}
