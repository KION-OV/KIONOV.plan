//! Gemeinsamer Einstieg für die Wohnhausvorlage und die Prüfbeispiele.
use super::*;
use eframe::egui::Context;
use serde_json::{json, Value};
use std::fs;
use std::path::Path;
type R<T> = Result<T, String>;
pub(crate) fn demo() -> R<(Doc, Book)> {
    let (d, mut b) = crate::typen::probe::residence()?;
    let v = b
        .volumes
        .bodies
        .iter_mut()
        .find(|r| r.kind == Kind::Roof)
        .ok_or("Das Beispiel hat kein Dach.")?;
    v.gable = Some(0.36);
    b.volumes.validate_levels(&b)?;
    crate::modellkern::BuildingModel::new(&d, &b)?;
    Ok((d, b))
}
pub(crate) fn screen(p: &mut Plan, k: usize) -> R<()> {
    let old = matches!(k, 141 | 146);
    let (d, b) = if old {
        crate::typen::probe::residence()?
    } else {
        demo()?
    };
    p.show_residence(d, b);
    p.view.overview();
    let (yaw, pitch) = match k {
        142 => (-0.64, 0.27),
        143 => (2.82, 0.29),
        144 => (0., 0.075),
        145 => (1.95, 0.32),
        _ => (-0.64, 0.27),
    };
    p.view.yaw = yaw;
    p.view.pitch = pitch;
    p.bau.gap = 0.;
    p.bau.cap = true;
    p.perspective = true;
    p.select(None);
    p.notice = None;
    p.ng.auto = false;
    p.ng.open = false;
    if old {
        p.open_gable();
        if k == 146 {
            p.volumes.draft.bodies[2].gable = Some(0.78);
        }
    }
    Ok(())
}
fn check(v: bool, msg: &str) -> R<()> {
    if v {
        Ok(())
    } else {
        Err(msg.into())
    }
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
fn snapshot(p: &Plan, dir: &Path, name: &str) -> R<Value> {
    let d = &p.doc;
    let b = &p.book;
    let roof = &b.volumes.bodies[2];
    let g = roof.gable(b)?.ok_or("Giebel fehlt.")?;
    store(
        dir,
        &format!("{name}.ifc"),
        crate::ifc::write(d, b, &b.meta)?,
    )?;
    store(dir, &format!("{name}.json"), crate::detail::encode(d, b))?;
    store(
        dir,
        &format!("{name}.pdf"),
        crate::planblatt::pdf(d, b, &b.meta)?,
    )?;
    let q = crate::mengen::tables(d, b, &b.meta);
    store(
        dir,
        &format!("{name}.csv"),
        crate::mengen::csv(&q[1], &b.meta),
    )?;
    let line = b.section.ok_or("Schnitt fehlt.")?;
    let spans = b
        .volumes
        .sections(b, line.a, line.b)
        .into_iter()
        .filter(|s| s.base.is_some())
        .map(|s| [s.x0, s.x1, s.z0, s.z1, s.underside(s.z0)])
        .collect::<Vec<_>>();
    Ok(
        json!({"label":name,"id":roof.id,"angle_deg":roof.angle,"pitch_deg":roof.pitch,"ridge":roof.ridge,
        "outer":g.outer,"inner":g.inner,"section":line,"spans":spans,"low":g.low,"high":g.high,"thickness":g.thickness,
        "volume_m3":g.volume,"area_m2":g.facade,"cap_m2":g.cap,"faces":g.faces.len()}),
    )
}
fn try_plan(dir: &Path) -> R<Value> {
    let mut p = Plan::new(&Context::default());
    let (d, mut b) = crate::typen::probe::residence()?;
    b.section = Some(crate::querschnitt::Axis {
        a: Pt::new(6., -1.),
        b: Pt::new(6., 9.),
    });
    b.meta.scale = 100;
    p.show_residence(d, b);
    let path = dir.join("Wohnhaus.kplan");
    save(&mut p, &path, 1)?;
    let old = p.book.clone();
    store(
        dir,
        "Offen.ifc",
        crate::ifc::write(&p.doc, &p.book, &p.book.meta)?,
    )?;
    store(dir, "Offen.json", crate::detail::encode(&p.doc, &p.book))?;
    p.open_gable();
    let mut draft = std::mem::take(&mut p.volumes);
    check(
        p.book == old && draft.pending(),
        "Entwurf wurde nicht zurückgehalten.",
    )?;
    draft.draft.bodies[2].gable = Some(0.78);
    let conflict = draft.apply(&mut p).expect_err("Dachkante überschritten.");
    check(old == p.book, "Ungültige Übernahme.")?;
    draft.draft.bodies[2].gable = Some(0.36);
    draft.apply(&mut p)?;
    save(&mut p, &path, 2)?;
    let first = p.book.clone();
    let a = snapshot(&p, dir, "Giebel")?;
    let stale = draft
        .apply(&mut p)
        .expect_err("Veraltete Freigabe akzeptiert.");
    p.open_gable();
    let mut changed = std::mem::take(&mut p.volumes);
    changed.draft.bodies[2].ridge = 0.36;
    changed.draft.bodies[2].gable = Some(0.4);
    changed.apply(&mut p)?;
    save(&mut p, &path, 3)?;
    let b = snapshot(&p, dir, "First")?;
    p.history(false);
    check(p.book == first, "Rücknahme des Firsts weicht ab.")?;
    save(&mut p, &path, 4)?;
    p.history(false);
    check(p.book == old, "Rücknahme des Abschlusses weicht ab.")?;
    save(&mut p, &path, 5)?;
    p.history(true);
    check(p.book == first, "Wiederholen des Abschlusses weicht ab.")?;
    save(&mut p, &path, 6)?;
    crate::modellkern::save(&dir.join("Gartenhaus.kplan"), &p.doc, &p.book, None)?;
    let (rd, rb, r) = crate::modellkern::load(&dir.join("Gartenhaus.kplan"))?;
    check(
        rd == p.doc && rb == first && r.number == 1,
        "Unabhängige Übungsdatei weicht ab.",
    )?;
    Ok(
        json!({"version":env!("CARGO_PKG_VERSION"),"revision":6,"snapshots":[a,b],"blocked":[conflict,stale]}),
    )
}
pub(crate) fn run() -> R<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/REN-01");
    let version = env!("CARGO_PKG_VERSION");
    let label = "Giebel";
    let dir = (1..1000)
        .map(|k| root.join(format!("{version}-{label}-{k:02}")))
        .find(|d| !d.exists())
        .ok_or("Kein Messordner.")?;
    fs::create_dir(&dir).map_err(|e| e.to_string())?;
    match try_plan(&dir) {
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
