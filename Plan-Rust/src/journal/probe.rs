use super::*;
use crate::{kern::Kind, modellkern::BuildingModel};
use eframe::egui::Context;
use serde_json::{json, Value};
use std::{fs, path::Path, time::Instant};
type R<T> = Result<T, String>;
pub(super) fn windows(p: &mut Plan, second: f64) -> R<()> {
    let mut m = BuildingModel::new(&p.doc, &p.book)?;
    let mut tx = m.begin();
    tx.shift(&m.reference(125)?, 0.125)?;
    tx.shift(&m.reference(57)?, second)?;
    m.commit(tx)?;
    let (d, b) = m.into_parts();
    p.commit_identified(d, b, false)
}
fn save(p: &mut Plan, path: &Path, revision: u64) -> R<()> {
    p.save_to(path, "kplan")?;
    let (d, b, rev) = crate::modellkern::load(path)?;
    if rev.number != revision || d != p.doc || b != p.book {
        return Err(format!("Dateirevision {revision} weicht ab."));
    }
    Ok(())
}
fn check(ok: bool, msg: &str) -> R<()> {
    if ok {
        Ok(())
    } else {
        Err(msg.into())
    }
}
fn house(dir: &Path) -> R<Value> {
    let mut p = Plan::new(&Context::default());
    let (d, b) = crate::wohnhaus::project()?;
    p.show_residence(d.clone(), b.clone());
    let path = dir.join("Zwei-Geschosse.kplan");
    save(&mut p, &path, 1)?;
    let invalid = windows(&mut p, 30.)
        .err()
        .ok_or("Ungültige Verschiebung angenommen.")?;
    check(
        p.doc == d && p.book == b && p.back.is_empty() && p.revision.current() == 0,
        "Fehler hinterließ eine Teiländerung.",
    )?;
    windows(&mut p, 0.175)?;
    let first = p.back.last().ok_or("Schritt fehlt.")?;
    check(
        first.levels.len() == 2 && first.row_count() == 2 && first.stored() == 4,
        "Falscher Umfang der Änderung.",
    )?;
    let report = json!({"revisionen":first.revisions,"aenderungen":first.levels,"zusaetze":first.meta.labels()});
    let (changed, changed_meta) = (p.doc.clone(), p.book.clone());
    save(&mut p, &path, 2)?;
    let stale_revision = first_error(p.back.last().unwrap().check(&p.doc, &p.book, 0, 1))?;
    check(p.switch_floor(2), "Geschosswechsel gesperrt.")?;
    let x = p
        .doc
        .items
        .iter()
        .position(|i| i.id == 57)
        .ok_or("Fenster 57 fehlt.")?;
    let old = p.doc.items[x].clone();
    p.doc.items[x].sill += 0.01;
    let stale_value = first_error(p.apply_step(false).map(|_| ()))?;
    check(
        p.back.len() == 1
            && p.future.is_empty()
            && p.revision.current() == 1
            && p.book.plan(&p.doc, 125) == &changed,
        "Rücknahme trotz Konflikt.",
    )?;
    p.doc.items[x] = old;
    p.history(false);
    check(
        p.doc == d
            && p.book == b
            && p.revision.current() == 0
            && p.back.is_empty()
            && p.future.len() == 1,
        "Rücknahme über Geschosse unvollständig.",
    )?;
    save(&mut p, &path, 3)?;
    p.history(true);
    check(
        p.doc == changed
            && p.book == changed_meta
            && p.revision.current() == 1
            && p.back.len() == 1
            && p.future.is_empty(),
        "Wiederholung unvollständig.",
    )?;
    save(&mut p, &path, 4)?;
    p.history(false);
    windows(&mut p, -0.1)?;
    check(
        p.future.is_empty() && p.back.len() == 1 && p.revision.current() == 2,
        "Wiederverwendete Versionsnummer.",
    )?;
    let next = p.back.last().unwrap();
    let branch = json!({"revisionen":next.revisions,"aenderungen":next.levels,"zusaetze":next.meta.labels()});
    save(&mut p, &path, 5)?;
    Ok(
        json!({"auftrag":report,"anderer_entwurf":branch,"zurueckgewiesen":[invalid,stale_revision,stale_value]}),
    )
}
fn first_error(result: R<()>) -> R<String> {
    result.err().ok_or_else(|| "Konflikt übergangen.".into())
}
fn ms(start: Instant) -> f64 {
    start.elapsed().as_secs_f64() * 1000.
}
fn campus(big: bool) -> R<Value> {
    let mut p = Plan::new(&Context::default());
    let (d, b) = if big {
        crate::messung::campus::complex()?
    } else {
        crate::messung::campus::example_xxl()?
    };
    let n = if big { 500_000 } else { 107_904 };
    let count = d.items.len()
        + b.house
            .as_ref()
            .unwrap()
            .levels
            .iter()
            .map(|f| f.plan.items.len())
            .sum::<usize>();
    check(count == n, "Unvollständiges Großmodell.")?;
    let row = d
        .items
        .iter()
        .rposition(|v| v.kind == Kind::Window)
        .ok_or("Referenzfenster fehlt.")?;
    let id = d.items[row].id;
    let mut moved = d.clone();
    moved.items[row].a.x += 0.125;
    moved.items[row].b.x += 0.125;
    crate::kern::validate(&moved)?;
    p.load_project(d.clone(), b.clone(), "Büropark");
    let mut measures = vec![];
    let repetitions = if big { 12 } else { 102 };
    let mut deltas = vec![];
    for i in 0..repetitions {
        let target = if i % 2 == 0 { &moved } else { &d };
        let now = Instant::now();
        p.commit_identified(target.clone(), b.clone(), false)?;
        measures.push(ms(now));
        let s = p.back.last().ok_or("Journal leer.")?;
        check(
            s.levels.len() == 1 && s.stored() == 2 && s.meta.labels().is_empty(),
            "Mehr als eine Öffnung geändert.",
        )?;
        deltas.push(json!([s.revisions, s.levels[0]]));
    }
    let depth = repetitions.min(100);
    check(
        p.back.len() == depth && p.future.is_empty(),
        "Falsche Anzahl an Schritten.",
    )?;
    let retained = p.back.iter().map(|e| e.stored()).sum::<usize>();
    let mut undo = vec![];
    let mut redo = vec![];
    for backwards in [true, false] {
        for i in 0..depth {
            let now = Instant::now();
            check(p.apply_step(!backwards)?, "Rücknahmeverlauf unvollständig.")?;
            if backwards {
                undo.push(ms(now))
            } else {
                redo.push(ms(now))
            }
            check(
                &p.doc == (if i % 2 == 0 { &moved } else { &d }) && p.book == b,
                "Änderung an einer weiteren Stelle.",
            )?;
        }
    }
    let unit = std::mem::size_of::<Item>();
    Ok(
        json!({"objekte":count,"geschossobjekte":d.items.len(),"fenster":id,"schritte":deltas,
        "gehalten":depth,"werte":retained,"item_bytes":unit,"vorher_geometrie_bytes":depth*d.items.len()*unit,
        "jetzt_geometrie_bytes":retained*unit,"einsetzen_ms":measures,"zurueck_ms":undo,"vor_ms":redo}),
    )
}
pub(crate) fn run() -> R<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/KER-07");
    let version = env!("CARGO_PKG_VERSION");
    let path = (1..1000)
        .map(|i| root.join(format!("{version}-{i:02}")))
        .find(|p| !p.exists())
        .ok_or("Prüfordner belegt.")?;
    fs::create_dir(&path).map_err(|e| e.to_string())?;
    let home = house(&path)?;
    let xxl = campus(false)?;
    let complex = campus(true)?;
    let report = json!({"wohnhaus":home,"buero":[xxl,complex]});
    let buf = serde_json::to_vec_pretty(&report).map_err(|e| e.to_string())?;
    fs::write(path.join("Schritte.json"), buf).map_err(|e| e.to_string())?;
    fs::write(
        root.join("Letzter-Test.txt"),
        path.file_name().unwrap().to_string_lossy().as_bytes(),
    )
    .map_err(|e| e.to_string())
}
