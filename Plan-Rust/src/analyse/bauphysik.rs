//! Read-only projection of a committed Plan revision. No cached results.
// Both formats use identical values and units. Keep named arguments
// visible to the compiler, including implicit captures.
macro_rules! fachtext {
    ($lang:expr, $de:literal, $it:literal $(, $($args:tt)*)?) => {
        if $lang == bp::model::Lang::It {
            format!($it $(, $($args)*)?)
        } else {
            format!($de $(, $($args)*)?)
        }
    };
}
use super::*;
mod auswertung;
mod bauteil;
mod dateien;
mod daten;
mod huelldaten;
mod fenster;
mod gutachten;
mod import;
mod land;
mod rueckimport;
mod schnitt;
pub(crate) use fenster::{fachauftrag, probe};
mod eingabe;
mod ergebnis;
pub(crate) use daten::Stand;
pub(super) use fenster::Arbeitsplatz;
use std::io::Write;
use std::path::Path;

/// PLAN zeichnet Y nach unten. Beim Einlesen spiegelt der Fachkern Y
/// einschließlich Schale, Zonen und Öffnungen (bp::plan::apply). Nur beim
/// Abgleich und für die Koordinatenanzeige in PLAN kehren wir das zurück.
fn planstrecke(l: &bp::library::joints::Line) -> ([f64; 3], [f64; 3], f64) {
    let punkt = |[x, y, z]: [f64; 3]| [x, if y == 0. { 0. } else { -y }, z];
    (punkt(l.a), punkt(l.b), l.metres)
}

/// Die Richtung einer Linie darf sich beim Neuaufbau ändern. Gleiche
/// Länge oder gleicher Mittelpunkt allein trennen zwei Laibungen nicht.
pub(super) fn gleiche_strecke(
    (a, b, l): ([f64; 3], [f64; 3], f64),
    (c, d, m): ([f64; 3], [f64; 3], f64),
) -> bool {
    let gleich = |p: [f64; 3], q: [f64; 3]| {
        p.iter().zip(q).all(|(u, v)| (u - v).abs() <= 1e-6)
    };
    l > 0. && m > 0. && (l - m).abs() <= 1e-6
        && ((gleich(a, c) && gleich(b, d)) || (gleich(a, d) && gleich(b, c)))
}

fn snapshot(path: &Path) -> Result<Vec<u8>, String> {
    let (doc, book, revision) = crate::modellkern::load(path)?;
    projection(&doc, &book, Some(&revision))
}

/// The CLI and live calculations share a single geometry projection. A draft
/// never claims the digest of the last saved revision.
fn projection(
    doc: &Doc,
    book: &Book,
    revision: Option<&crate::modellkern::Revision>,
) -> Result<Vec<u8>, String> {
    Ok(projektion_mit_schaechten(doc, book, revision)?.0)
}

fn projektion_mit_schaechten(
    doc: &Doc,
    book: &Book,
    revision: Option<&crate::modellkern::Revision>,
) -> Result<(Vec<u8>, Vec<huelle::Schachtabschnitt>), String> {
    let mut model = Model::from_plan(doc, book);
    model.teilwaende_zuordnen();
    let mut settings = book.analysis.clone();
    settings.validate()?;
    // Analysis results may predate a geometry edit. Project the saved input
    // fields onto the current model, without reusing the old calculation.
    settings.history.clear();
    settings.model_hash = model.fingerprint.clone();
    settings.inputs_hash = settings.signature();
    let north = settings.groups[3].values.get(2).and_then(|v| v.number);
    let angles: Vec<_> = model
        .faces
        .iter()
        .map(|f| north.map(|n| (f.plan_angle_deg - n).rem_euclid(360.)))
        .collect();
    let mut missing = Vec::new();
    for i in 0..DATA.len() {
        if let Err(e) = model.check_inputs(&settings, i) {
            missing.push(e);
        }
    }
    if settings.date.is_empty() {
        missing.push("Sonnendatum fehlt.".to_string());
    }
    let catalog: std::collections::BTreeMap<_, _> = book
        .walls
        .iter()
        .filter_map(|(id, s)| s.library_entry().map(|e| (*id, e)))
        .collect();
    let mut data = serde_json::json!({"schema":SCHEMA,"method":LIMITS,"model":model,"inputs":settings,"face_azimuth_deg":angles,"open_inputs":missing,"stale":false,"meta":{"uid":book.meta.uid,"code":book.meta.code,"project":book.meta.project},"commit":revision,"approved":false});
    if !model.teilwaende.is_empty() {
        data["model"]["partitions"] = serde_json::json!(&model.teilwaende);
    }
    if let Some(parts) = &book.physics {
        parts.check_geometry(&model.inventory())?;
        data["parts"] = serde_json::json!(parts);
    } else if !catalog.is_empty() {
        data["catalog"] = serde_json::json!(catalog);
    }
    data["junctions"] = serde_json::json!(&model.joints);
    // BIM-22: Modulfelder für PV- und Solarthermieertrag.
    if let Some(solar) = crate::solar::uebergabe(book) {
        data["solar"] = solar;
    }
    Ok((serde_json::to_vec(&data).map_err(|e| e.to_string())?, model.schaechte))
}
pub(crate) fn run() -> Result<(), String> {
    let paths: Vec<_> = std::env::args_os()
        .skip(2)
        .map(std::path::PathBuf::from)
        .collect();
    if paths.len() != 2 {
        return Err("Plan und Ausgabe erforderlich".into());
    }
    let data = snapshot(&paths[0])?;
    let mut file = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&paths[1])
        .map_err(|e| e.to_string())?;
    file.write_all(&data)
        .and_then(|_| file.sync_all())
        .map_err(|e| e.to_string())
}
#[cfg(test)]
#[test]
fn revision_pair() {
    let Some(out) = std::env::var_os("BP_TEST_REVISIONS") else {
        return;
    };
    let folder = Path::new(&out);
    std::fs::create_dir(folder).unwrap();
    let mut p = Plan::new(&Default::default());
    p.sample_house();
    p.sample_rooms();
    p.sample_analysis();
    let file = folder.join("Haus.kplan");
    let first = crate::modellkern::save(&file, &p.doc, &p.book, None).unwrap();
    std::fs::copy(&file, folder.join("A.kplan")).unwrap();
    let mut d = p.doc.clone();
    let item = d.items.iter_mut().find(|i| i.id == 21).unwrap();
    item.a = item.a + (item.a - item.b) * (0.20 / item.a.dist(item.b));
    crate::kern::validate(&d).unwrap();
    p.commit(d);
    crate::modellkern::save(&file, &p.doc, &p.book, Some(&first.revision)).unwrap();
    for name in ["A.kplan", "Haus.kplan"] {
        snapshot(&folder.join(name)).unwrap();
    }
}

/// Offline round-trip fixture for the two applications. Only creates a new directory.
pub(crate) fn library_test() -> Result<(), String> {
    let dir = std::env::args_os()
        .nth(2)
        .map(std::path::PathBuf::from)
        .ok_or("Ziel")?;
    std::fs::create_dir(&dir).map_err(|e| e.to_string())?;
    let mut p = Plan::new(&Default::default());
    p.sample_house();
    p.sample_rooms();
    p.sample_analysis();
    let model = Model::from_plan(&p.doc, &p.book);
    let file = dir.join("Haus.kplan");
    let mut revision = None;
    for i in [1, 2] {
        let mut entry = crate::library::Library::examples().remove(0);
        if i == 2 {
            entry.wall.revision = 2;
            entry.materials[1].lambda = 0.048;
            entry.wall.r_db.as_mut().unwrap()[3] = 39.;
        }
        for face in model.faces.iter().filter(|f| f.to.is_none()) {
            let mut s = crate::detail::Spec::default();
            s.catalogue = Some(Box::new(entry.clone()));
            if s.library_entry().is_none() {
                return Err("Schichten".into());
            }
            p.book.walls.insert(face.wall, s);
        }
        let saved = crate::modellkern::save(&file, &p.doc, &p.book, revision.as_ref())?;
        revision = Some(saved.revision);
        let data = snapshot(&file)?;
        std::fs::write(dir.join(format!("R{i}.bp-plan.json")), data).map_err(|e| e.to_string())?;
        if i == 1 {
            std::fs::copy(&file, dir.join("A.kplan")).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// Synthetic fixture: different wall types on two storeys, two window types,
/// area-sharing slabs and separate roofs. No existing file is touched.
pub(crate) fn assembly_test() -> Result<(), String> {
    use crate::library::components::{Catalogue, Kind};
    let dir = std::env::args_os()
        .nth(2)
        .map(std::path::PathBuf::from)
        .ok_or("Ziel")?;
    std::fs::create_dir(&dir).map_err(|e| e.to_string())?;
    let mut p = Plan::new(&Default::default());
    p.sample_house();
    p.sample_rooms();
    p.sample_analysis();
    let m = Model::from_plan(&p.doc, &p.book);
    let inv = m.inventory();
    let examples = Catalogue::examples();
    let mut revision = None;
    let path = dir.join("Haus.kplan");
    for n in 1..=2 {
        let mut parts = crate::library::components::Bindings::default();
        let mut walls = 0;
        let mut windows = 0;
        for (k, t) in &inv.0 {
            let id = match t.kind {
                Kind::Wall => {
                    walls += 1;
                    if walls == 1 && n == 2 {
                        "AW03"
                    } else if n == 2 && walls == 2 {
                        "AW05"
                    } else if walls % 2 == 0 {
                        "AW02"
                    } else {
                        "AW01"
                    }
                }
                Kind::Partition => {
                    if t.mm.is_some_and(|mm| (mm - 120.).abs() > 0.05) {
                        continue;
                    }
                    "IW01"
                }
                Kind::Slab => {
                    if n == 2 {
                        "GD02"
                    } else {
                        "GD01"
                    }
                }
                Kind::Roof => {
                    if n == 2 {
                        "DA02"
                    } else {
                        "DA01"
                    }
                }
                Kind::Floor => "BP01",
                Kind::Door => {
                    if m.faces.iter().filter(|f| f.to.is_none()).any(|f| {
                        f.openings
                            .iter()
                            .any(|o| crate::library::components::door(o.id) == *k)
                    }) {
                        "TE01"
                    } else {
                        "TI01"
                    }
                }
                Kind::Window => {
                    windows += 1;
                    if windows == 1 && n == 2 {
                        "FE03"
                    } else if windows % 2 == 0 {
                        "FE02"
                    } else {
                        "FE01"
                    }
                }
            };
            let s = examples
                .iter()
                .find(|s| s.part.id == id)
                .ok_or("Beispiel fehlt")?;
            s.u(t)?;
            parts.set(k, s)?;
        }
        parts.check_geometry(&inv)?;
        let mut book = p.book.clone();
        book.physics = Some(parts.clone());
        p.try_commit_all(p.doc.clone(), book, false)?;
        if p.book.physics.as_ref() != Some(&parts) {
            return Err("Bauphysik verloren".into());
        }
        // Exercise the same history entry as the Plan editor, including redo.
        p.history(false);
        if p.book.physics.as_ref() == Some(&parts) {
            return Err("Rücknahme der Bauteile fehlgeschlagen".into());
        }
        p.history(true);
        if p.book.physics.as_ref() != Some(&parts) {
            return Err("Wiederherstellung der Bauteile fehlgeschlagen".into());
        }
        let current = Model::from_plan(&p.doc, &p.book);
        let mut standalone = p.book.analysis.clone();
        standalone.groups[0] = Group::default();
        let independent = thermal(&current, &standalone)?;
        let h = thermal(&current, &p.book.analysis)?;
        if (independent.variants[0].h_w_k - h.variants[0].h_w_k).abs() > 1e-10 {
            return Err("Doppeleingabe erforderlich".into());
        }
        if !h.bound || h.variants[0].h_w_k != h.variants[1].h_w_k {
            return Err("Zuordnung nicht wirksam".into());
        }
        p.book.analysis.mark(&current);
        let manual = report(&current, &p.book.analysis, None)?;
        std::fs::write(dir.join(format!("R{n}-Analyse.json")), manual)
            .map_err(|e| e.to_string())?;
        let saved = crate::modellkern::save(&path, &p.doc, &p.book, revision.as_ref())?;
        revision = Some(saved.revision);
        let data = snapshot(&path)?;
        let loaded: serde_json::Value = serde_json::from_slice(&data).map_err(|e| e.to_string())?;
        if loaded["parts"] != serde_json::json!(parts) {
            return Err("Bibliothek nicht gespeichert".into());
        }
        std::fs::write(dir.join(format!("R{n}.bp-plan.json")), data).map_err(|e| e.to_string())?;
        std::fs::write(
            dir.join(format!("R{n}-Heat.json")),
            serde_json::to_vec_pretty(&h).unwrap(),
        )
        .map_err(|e| e.to_string())?;
        if n == 1 {
            std::fs::copy(&path, dir.join("A.kplan")).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}
