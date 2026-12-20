use super::*;
use super::{ausgabe::Output, dialog::Pad, modell::Receipt};
use eframe::egui::Context;
use serde_json::json;
use std::{fs, path::Path as File, sync::atomic::AtomicBool, time::Instant};
fn check(v: bool, msg: &str) -> R<()> {
    if v {
        Ok(())
    } else {
        Err(msg.into())
    }
}
fn initialize(p: &mut Plan) -> R<()> {
    let (d, b) = crate::wohnhaus::project()?;
    p.show_residence(d, b);
    p.perspective = false;
    Ok(())
}
pub(crate) fn terrace_for_edit(plan: &mut Plan) -> R<(String, String)> {
    let mut a = Pad::new(plan, None)?;
    a.example(0);
    a.prepare(plan, false)?;
    let r = a.review.ok_or("Terrasse nicht geprüft.")?;
    r.apply(plan)?;
    Ok((r.key.clone(), plan.book.solids.0[&r.key].sketch.clone()))
}
pub(crate) fn dimensioned_example(
    dir: &File,
    b: &Book,
    key: &str,
    name: &str,
) -> R<serde_json::Value> {
    observe(dir, b, key, name, 0.5)
}
fn examples(p: &mut Plan) -> R<Vec<String>> {
    let mut keys = vec![];
    for i in 0..3 {
        let mut a = Pad::new(p, None)?;
        a.example(i);
        a.prepare(p, false)?;
        let r = a.review.unwrap();
        r.apply(p)?;
        keys.push(r.key)
    }
    Ok(keys)
}
fn correction(p: &Plan, k: &str) -> R<crate::profil::ProfileChange> {
    let mut d = p
        .book
        .sketches
        .0
        .get(k)
        .ok_or("Das Terrassenprofil fehlt.")?
        .clone();
    d.shape.holes[0] = Path::circle(super::p(2.8, 10.5), 0.825).map_err(crate::profil::cause)?;
    crate::profil::ProfileChange::preview(p, Some(k), Some(d))
}
pub(crate) fn screen(p: &mut Plan, k: usize) -> R<()> {
    initialize(p)?;
    if k >= 89 {
        let keys = examples(p)?;
        if k == 90 {
            p.perspective = true;
            p.bau.cap = true;
            p.bau.gap = 0.;
            p.former = Default::default();
            return Ok(());
        }
        let refid = p.book.solids.0[&keys[0]].sketch.clone();
        let r = correction(p, &refid)?;
        p.preview_profile_change(&refid, r)?;
        return Ok(());
    }
    p.open_former("");
    let mut pad = p.former.pad.take().ok_or("Körperwerkzeug fehlt.")?;
    pad.example(match k {
        84 | 86 => 1,
        85 => 2,
        _ => 0,
    });
    match k {
        83 => {}
        84 => {
            pad.view.plane = true;
            pad.view.fraction = 0.625
        }
        85 => {
            pad.view.plane = true;
            pad.view.fraction = 0.625
        }
        86 => {
            pad.view.mode = darstellung::Mode::Slice;
            pad.view.fraction = 0.625
        }
        87 | 88 => {
            pad.task = auftrag::example(pad.draft.base.form.motion).into();
            pad.direct()?;
            if k == 88 {
                pad.accept()?;
                pad.draft.field[1] = "360".into();
                pad.prepare(p, false)?
            }
        }
        _ => return Err("Unbekannte Ansicht.".into()),
    }
    p.former.pad = Some(pad);
    Ok(())
}
fn observe(dir: &File, b: &Book, key: &str, name: &str, fraction: f64) -> R<serde_json::Value> {
    let item = b.solids.0.get(key).ok_or("Körper fehlt.")?;
    let q = Output::new(b, item, &b.sketches, fraction, 0.0002)?;
    let body = item.geometry(&b.sketches)?;
    let coarse = body.skin(0.01, 120000).map_err(explain)?;
    for suffix in ["svg", "obj", "csv", "json"] {
        let path = dir.join(format!("{name}.{suffix}"));
        let text = q.data(suffix)?;
        ausgabe::save(&path, &text)?;
        check(
            ausgabe::save(&path, "Zweitfassung").is_err(),
            "Vorhandene Datei ersetzt.",
        )?;
    }
    Ok(
        json!({"datei":name,"id":key,"querschnitt":&item.sketch,"leitweg":&item.guide,"hoehenanteil":fraction,"volumen_m3":body.quantities.volume,"grob_m3":coarse.signed_volume(),"grob_dreiecke":coarse.faces.len()}),
    )
}
fn save(p: &mut Plan, path: &File, expected: u64) -> R<()> {
    p.save_to(path, "kplan")?;
    let (d, b, r) = crate::modellkern::load(path)?;
    check(
        d == p.doc && b == p.book && r.number == expected,
        "Erneut geöffnetes Projekt weicht ab.",
    )
}
pub(crate) fn run() -> R<()> {
    let ai = std::env::args_os().any(|a| a == "--profilbau-ki-test");
    let name = if ai { "Lokal" } else { "Koerper" };
    let version = env!("CARGO_PKG_VERSION");
    let base = File::new(env!("CARGO_MANIFEST_DIR")).join("Test/CAD-08");
    let dir = (1..1000)
        .map(|k| base.join(format!("{version}-{name}-{k:02}")))
        .find(|d| !d.exists())
        .ok_or("Kein Messordner.")?;
    fs::create_dir(&dir).map_err(|e| e.to_string())?;
    let mut plan = Plan::new(&Context::default());
    initialize(&mut plan)?;
    let start = plan.book.clone();
    let drawing = plan.doc.clone();
    let project = dir.join("Gartenhaus.kplan");
    let mut records = vec![];
    let mut a = Pad::new(&plan, None)?;
    a.example(0);
    let original = a.draft.base.form;
    let begin = Instant::now();
    if ai {
        a.task = auftrag::LIVE.to_owned();
        let (server, v) = auftrag::local(
            original,
            plan.server.clone(),
            a.task.clone(),
            &AtomicBool::new(false),
        )?;
        plan.server = Some(server);
        a.receive(v)?
    } else {
        a.task = auftrag::example(original.motion).to_owned();
        a.direct()?
    }
    let duration = begin.elapsed().as_secs_f64();
    let proposed = a.offer.clone().ok_or("Vorschlag fehlt.")?;
    let mut direct = a.draft.clone();
    direct.field[0] = "-80".into();
    direct.field[1] = "320".into();
    direct.field[2] = "120".into();
    direct.field[3] = "35".into();
    check(
        direct.build()?.form == proposed.request,
        "Vorschlag und Handeingabe weichen ab.",
    )?;
    a.accept()?;
    check(
        a.draft.build()?.form == proposed.request,
        "Vorschlag wurde geändert.",
    )?;
    a.draft.field[1] = "360".into();
    direct.field[1] = "360".into();
    check(
        direct.build()?.form == a.draft.build()?.form,
        "Korrektur weicht ab.",
    )?;
    a.prepare(&plan, false)?;
    let r = a.review.take().ok_or("Terrassenprüfung fehlt.")?;
    check(
        plan.book == start && plan.doc == drawing,
        "Vorschau verändert das Modell.",
    )?;
    let terrace = r.key.clone();
    r.apply(&mut plan)?;
    check(r.apply(&mut plan).is_err(), "Änderung zweimal übernommen.")?;
    save(&mut plan, &project, 1)?;
    let first = plan.book.clone();
    records.push(observe(&dir, &first, &terrace, "Terrasse", 0.5)?);
    plan.history(false);
    check(
        plan.book == start && plan.doc == drawing,
        "Körper samt Quelle nicht rücknehmbar.",
    )?;
    plan.history(true);
    check(plan.book == first, "Wiederholung fehlerhaft.")?;
    let mut a = Pad::new(&plan, None)?;
    a.example(1);
    a.prepare(&plan, false)?;
    let r = a.review.unwrap();
    r.apply(&mut plan)?;
    let ring = r.key;
    records.push(observe(&dir, &plan.book, &ring, "Ring", 0.625)?);
    save(&mut plan, &project, 2)?;
    let mut a = Pad::new(&plan, Some(&ring))?;
    a.draft.field[6] = "-360".into();
    a.prepare(&plan, false)?;
    a.review.unwrap().apply(&mut plan)?;
    records.push(observe(&dir, &plan.book, &ring, "Vollring", 0.625)?);
    save(&mut plan, &project, 3)?;
    plan.history(false);
    let mut a = Pad::new(&plan, None)?;
    a.example(2);
    a.draft.field[7] = "120".into();
    a.prepare(&plan, false)?;
    let r = a.review.unwrap();
    r.apply(&mut plan)?;
    let band = r.key;
    let curve = plan.book.solids.0[&band].guide.as_ref().unwrap().clone();
    records.push(observe(&dir, &plan.book, &band, "Gartenkante", 0.625)?);
    save(&mut plan, &project, 4)?;
    let before = plan.book.clone();
    let sketch = before.solids.0[&terrace].sketch.clone();
    let mut second = before.solids.0[&terrace].clone();
    second.name = "Abdeckung".into();
    second.form = Form {
        base: 0.28,
        motion: Motion::Extrude {
            height: 0.065,
            offset: Point::default(),
        },
    };
    second.origin = None;
    let r = Receipt::prepare(&plan, None, Some(second), &[])?;
    r.apply(&mut plan)?;
    let plate = r.key;
    save(&mut plan, &project, 5)?;
    let linked = plan.book.clone();
    let stale = Receipt::prepare(&plan, Some(&terrace), None, &[])?;
    let deleted = crate::profil::ProfileChange::preview(&plan, Some(&sketch), None)
        .expect_err("Profil noch in Verwendung");
    let mut bad = plan.book.sketches.0[&curve].clone();
    bad.shape.outside.edges[0] = Edge::line(super::p(12., 10.9));
    let corner = crate::profil::ProfileChange::preview(&plan, Some(&curve), Some(bad))
        .expect_err("Knick im Weg");
    let change = correction(&plan, &sketch)?;
    check(
        change.effects.len() == 2 && plan.book == linked,
        "Folgen am gemeinsamen Profil fehlen.",
    )?;
    change.apply(&mut plan)?;
    check(
        stale.apply(&mut plan).is_err(),
        "Veraltete Freigabe am neuen Profil.",
    )?;
    check(
        plan.book.solids == linked.solids,
        "Die Profiländerung hat Bauteilkennungen verändert.",
    )?;
    records.push(observe(&dir, &plan.book, &terrace, "Korrektur", 0.5)?);
    records.push(observe(&dir, &plan.book, &plate, "Abdeckung", 0.5)?);
    save(&mut plan, &project, 6)?;
    let changed = plan.book.clone();
    plan.history(false);
    check(
        plan.book == linked,
        "Abhängige Geometrie nicht wiederhergestellt.",
    )?;
    plan.history(true);
    check(plan.book == changed, "Korrektur nicht wiederholbar.")?;
    let mut reopened = Plan::new(&Context::default());
    reopened.request_path(project.clone());
    check(
        reopened.book == changed
            && reopened.doc == drawing
            && reopened.files.project_path() == Some(project.as_path()),
        "Dateieinstieg nicht gleich.",
    )?;
    let source = SourceCheck::from(&reopened.book)?;
    let values = json!({"version":version,"vorschlag":proposed,"hand_gleich":true,"zeit_s":duration,"modelle":records,"folgen":change.effects,"sperren":[deleted,corner],"projekt":source});
    ausgabe::save(
        &dir.join("Pruefung.json"),
        &serde_json::to_string_pretty(&values).map_err(|e| e.to_string())?,
    )?;
    fs::write(
        base.join(format!("Letzter-{name}.txt")),
        dir.file_name().unwrap().to_string_lossy().as_bytes(),
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}
#[derive(Serialize)]
struct SourceCheck {
    profiles: usize,
    bodies: usize,
    faces: usize,
}
impl SourceCheck {
    fn from(b: &Book) -> R<Self> {
        let all = b.solids.mesh(b, 0., None);
        let own = b.solids.mesh(b, 0., Some(b.index()));
        check(
            all.len() > 40
                && all.len() == own.len()
                && b.solids.mesh(b, 0., Some(b.index() + 1)).is_empty(),
            "Geschossdarstellung nicht getrennt.",
        )?;
        Ok(Self {
            profiles: b.sketches.0.len(),
            bodies: b.solids.0.len(),
            faces: all.len(),
        })
    }
}
