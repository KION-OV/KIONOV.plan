//! Lokaler Prüfeinstieg mit unabhängigen, gerasterten Dateiformaten.
use super::*;
use crate::app::Plan;
use eframe::egui::Context;
use std::fs;
use std::path::Path;
use std::sync::atomic::AtomicBool;
pub(crate) fn run() -> Result<()> {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/AUF-05");
    let version = env!("CARGO_PKG_VERSION");
    let dest = (0..1000)
        .map(|i| {
            if i == 0 {
                base.join(version)
            } else {
                base.join(format!("{version}-{i:02}"))
            }
        })
        .find(|p| !p.exists())
        .ok_or("Prüfordner belegt.")?;
    fs::create_dir(&dest).map_err(|e| e.to_string())?;
    let stop = AtomicBool::new(false);
    let mut images = vec![];
    for i in 1..=10 {
        let ext = match i {
            9 => "jpg",
            10 => "heic",
            _ => "png",
        };
        let name = format!("Feld-{i:02}.{ext}");
        let s = bilder::Source::from_file(&base.join("Messfeld").join(&name), &stop)
            .map_err(|e| format!("{name} · {e}"))?;
        if !s.active {
            return Err(format!("{name} · {}", s.error));
        }
        images.push(s.photo)
    }
    let sample = Profile::fit(
        "Prüffeld • 1280 × 960",
        25.,
        Origin::Example,
        &images,
        &stop,
    )?;
    let q = quality(sample.lens, &sample.samples)?;
    let mut p = Plan::new(&Context::default());
    let (d, b) = crate::wohnhaus::project()?;
    p.show_residence(d, b);
    let prev = p.book.clone();
    let drawing = p.doc.clone();
    p.apply_camera(&prev.cameras, sample.clone())?;
    if p.doc != drawing {
        return Err("Die Kalibrierung hat die Zeichnung verändert.".into());
    }
    let path = dest.join("Kalibrierung.kplan");
    p.save_to(&path, "kplan")?;
    let (doc, book, rev) = crate::modellkern::load(&path)?;
    if book != p.book || doc != p.doc {
        return Err("Rückvergleich fehlgeschlagen.".into());
    }
    p.history(false);
    if p.book != prev {
        return Err("Rücknahme des Kameraprofils fehlgeschlagen.".into());
    }
    p.history(true);
    if p.book != book {
        return Err("Wiederherstellung des Kameraprofils fehlgeschlagen.".into());
    }
    let mut rays = vec![];
    for y in 0..=12 {
        for x in 0..=16 {
            let px = [x as f64 * 80., y as f64 * 80.];
            let ray = sample.lens.ray(px).ok_or("Rückrechnung fehlgeschlagen.")?;
            let err = distance(sample.lens.pixel(ray), px);
            rays.push(serde_json::json!({"pixel":px,"strahl":ray,"rueckfehler":err}));
        }
    }
    let report = serde_json::json!({
        "version":version,"profil":sample,"revision":rev.number,"angepasst":q.train,"kontrollen":q.hold,
        "rms_px":q.rms,"kontrolle_p95_px":q.p95,"kontrolle_max_px":q.worst,"raster":rays,
        "massstab_gebaeude":null,"nutzung_am_bestand":sample.usable(sample.lens.size).is_ok()
    });
    fs::write(
        dest.join("Pruefung.json"),
        serde_json::to_vec_pretty(&report).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}
