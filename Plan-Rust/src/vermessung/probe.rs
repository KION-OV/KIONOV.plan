use super::*;
use crate::app::Plan;
use eframe::egui::Context;
use std::fs;
use std::path::Path;
pub(crate) fn run() -> Result<()> {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/KER-08");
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
    let mut p = Plan::new(&Context::default());
    let (d, b) = crate::wohnhaus::project()?;
    p.show_residence(d, b);
    let unchanged = (p.doc.clone(), p.book.clone());
    let mut g = System::example();
    g.recalculate()?;
    p.apply_coordinates(&None, Some(g.clone()))?;
    let path = dest.join("Vermessung.kplan");
    p.save_to(&path, "kplan")?;
    let (doc, book, _) = crate::modellkern::load(&path)?;
    if book != p.book || doc != p.doc || doc != unchanged.0 {
        return Err("Die Geometrie wurde verändert.".into());
    }
    let mut files = g.report()?;
    let (ifc, _) = crate::ifc_check::checked(&doc, &book, &book.meta)?;
    files.push(("Wohnhaus.ifc".into(), ifc.into_bytes()));
    let mut local = book.clone();
    local.coordinates = None;
    let (ifc, _) = crate::ifc_check::checked(&doc, &local, &local.meta)?;
    files.push(("Wohnhaus-lokal.ifc".into(), ifc.into_bytes()));
    let mut cases = Vec::new();
    for a in -12..=12 {
        let t = Placement {
            angle: f64::from(a) * 14.93,
            local: [44., -12.65, 7.92],
            grid: [38_675_893.389, 5_127_637.552, 256.482],
            scale: if a % 2 == 0 { 1. } else { 0.9996 },
        };
        for j in -8..=8 {
            let point = [
                f64::from(j) * 0.001,
                f64::from(j * j) * 2.281,
                f64::from(j) * 0.039,
            ];
            let grid = t.map(point);
            let back = t.inverse(grid);
            cases.push(
                serde_json::json!({"abbildung":t,"lokal":point,"gitter":grid,"rueckweg":back}),
            );
        }
    }
    files.push((
        "Koordinaten.json".into(),
        serde_json::to_vec_pretty(&cases).map_err(|e| e.to_string())?,
    ));
    for (name, data) in files {
        fs::write(dest.join(name), data).map_err(|e| e.to_string())?
    }
    p.history(false);
    if p.book != unchanged.1 {
        return Err("Rücknahme des Bezugs fehlgeschlagen.".into());
    }
    Ok(())
}
