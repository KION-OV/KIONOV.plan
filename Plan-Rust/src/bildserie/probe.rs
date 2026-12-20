use super::*;
use crate::aufnahme::depot::io;
use eframe::egui::Context;
use serde_json::json;
use std::fs;
use std::path::Path;
pub(crate) fn run() -> Result<()> {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/AUF-06");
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
    let path = dir.join("Aufnahme.kplan");
    p.save_to(&path, "kplan")?;
    let mut output = vec![];
    for ext in ["fotos", "mp4", "mov"] {
        let start = std::time::Instant::now();
        let mut batch = if ext == "fotos" {
            Batch::demo(&pr)?
        } else {
            let file = base.join("Eingang").join(format!("Rundgang.{ext}"));
            Batch::make(vec![Input::file(file)?], Clip::default(), false, &pr)?
        };
        let duration = start.elapsed().as_secs_f64() * 1000.;
        let s = &mut batch.choice;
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
        s.links[0].removed.insert(2);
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
        output.push(json!({"art":ext,"dauer_ms":duration,"genutzt":used,"ausgeschlossen":disabled,"entfernt":2,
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
