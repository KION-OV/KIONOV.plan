//! Wiederholbare Prüfung mit ausschließlich synthetischen Projekten.
use super::*;
use crate::app::Plan;
use eframe::egui::Context;
use serde_json::{json, Value};
use std::fs;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Instant;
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
pub(super) fn house(p: &mut Plan) -> R<()> {
    let (d, mut b) = crate::baukoerper::giebelprobe::demo()?;
    b.meta.scale = 100;
    b.meta.format = 1;
    b.section = Some(crate::querschnitt::Axis {
        a: Pt::new(-1., 4.2),
        b: Pt::new(17., 4.2),
    });
    p.show_residence(d, b);
    p.ng.open = false;
    p.ng.auto = false;
    p.select(None);
    p.notice = None;
    p.perspective = false;
    Ok(())
}
fn snap(p: &Plan, dir: &Path, name: &str) -> R<Value> {
    use crate::raum::studio::{Scope, Source};
    let d = &p.doc;
    let b = &p.book;
    let s = &b.volumes.footings;
    store(
        dir,
        &format!("{name}.ifc"),
        crate::ifc::write(d, b, &b.meta)?,
    )?;
    store(dir, &format!("{name}.json"), crate::detail::encode(d, b))?;
    store(
        dir,
        &format!("{name}-Mengen.csv"),
        crate::mengen::csv(&crate::mengen::tables(d, b, &b.meta)[1], &b.meta),
    )?;
    let actual = Source::new(p)?.geometry(Scope::House, &AtomicBool::new(false))?;
    let direct = Source {
        doc: d.clone(),
        book: b.clone(),
    }
    .geometry(Scope::House, &AtomicBool::new(false))?;
    check(
        actual.hash() == direct.hash(),
        "Das Fenster zeigt andere Gründungskörper als der Plan.",
    )?;
    if s.is_empty() {
        return Ok(json!({"label":name,"triangles":actual.faces.len(),"model":actual.hash()}));
    }
    for lang in 0..4 {
        let mut m = b.meta.clone();
        m.lang = lang;
        let token = ["DE", "IT", "EN", "FR"][lang];
        store(dir, &format!("{name}-{token}.pdf"), s.pdf(b, &m)?)?;
        store(dir, &format!("{name}-{token}.csv"), s.schedule(b, &m)?)?;
    }
    let series = crate::ausgabe::package(d, b)?;
    for (suffix, bytes) in [
        ("-Foundations.pdf", s.pdf(b, &b.meta)?),
        ("-Foundations.csv", s.schedule(b, &b.meta)?),
    ] {
        check(
            series
                .iter()
                .any(|(file, data)| file.ends_with(suffix) && data == &bytes),
            "Gründungsplan fehlt im Übergabepaket.",
        )?;
    }
    let sections = [
        s.axis(b),
        [Pt::new(16., 1.), Pt::new(16., 9.)],
        [Pt::new(13., 4.2), Pt::new(15., 4.2)],
        [Pt::new(15., 4.4), Pt::new(17., 4.4)],
    ];
    let mut rows = vec![];
    for axis in sections {
        let cut = s.section_data(b, axis)?;
        let shell = cut
            .spans
            .iter()
            .map(|(i, f)| json!({"n":i,"x":[f.x0,f.x1],"top":f.z0,"bottom":f.underside(f.z0)}))
            .collect::<Vec<_>>();
        let stacked = b.volumes.sections(b, axis[0], axis[1]);
        for (_, v) in &cut.spans {
            check(
                stacked.iter().any(|r| {
                    r.x0 == v.x0
                        && r.x1 == v.x1
                        && r.z0 == v.z0
                        && r.underside(r.z0) == v.underside(v.z0)
                }),
                "Fundament im gemeinsamen Schnitt fehlt.",
            )?
        }
        rows.push(json!({"axis":axis,"slabs":cut.slabs,"parts":shell}));
    }
    let mut bodies = vec![];
    for v in &s.items {
        let top = v.top(b)?;
        bodies.push(json!({"id":v.id,"top":top,"bottom":top-v.lowest(),"volume":v.volume(),"mesh":v.mesh(top).into_iter().map(|t|t.points.map(|(p,z)|[p.x,p.y,z])).collect::<Vec<_>>() }));
    }
    Ok(
        json!({"label":name,"triangles":actual.faces.len(),"model":actual.hash(),"sections":rows,
              "items":bodies,"sum":s.total(),"plates":s.plates(b)?,"area":s.area()}),
    )
}
fn try_plan(dir: &Path, ai: bool) -> R<Value> {
    let mut p = Plan::new(&Context::default());
    house(&mut p)?;
    let start = (p.doc.clone(), p.book.clone());
    let path = dir.join("Wohnhaus.kplan");
    save(&mut p, &path, 1)?;
    let empty = snap(&p, dir, "Ausgang")?;
    let mut reference = Work::new(&p);
    reference.reference(&p)?;
    let direct = reference.prepare(&p)?;
    let mut attempt = reference.clone();
    let f = &mut attempt.data.items[1];
    f.width = 0.65;
    f.steps.remove(0);
    let time = Instant::now();
    let order = if ai {
        auftrag::local(
            None,
            auftrag::LIVE.into(),
            f.clone(),
            &AtomicBool::new(false),
        )?
        .1
    } else {
        auftrag::Order::direct(auftrag::EXAMPLE, f.clone())?
    };
    let seconds = time.elapsed().as_secs_f64();
    let mut reject = f.clone();
    reject.width += 0.025;
    let stale = order
        .apply(&mut reject)
        .expect_err("Auftrag trotz anderem Fundament übernommen.");
    order.apply(f)?;
    let proposed = attempt.prepare(&p)?;
    check(
        direct == proposed,
        "Direkte und zugeordnete Maße ergeben verschiedene Fundamente.",
    )?;
    check(
        (&p.doc, &p.book) == (&start.0, &start.1),
        "Prüfung hat das Modell geändert.",
    )?;
    let mut conflict = attempt.clone();
    conflict.data.items[2].width += 0.1;
    let denied = proposed
        .apply(&mut p, &conflict)
        .expect_err("Veraltete Abmessungen übernommen.");
    let mut overlap = attempt.clone();
    overlap.data.items[2].oriented(Pt::new(16., 4.2), 1.4, 0.);
    let crossing = overlap.prepare(&p).expect_err("Kollision nicht erkannt.");
    proposed.apply(&mut p, &attempt)?;
    save(&mut p, &path, 2)?;
    let repeated = proposed
        .apply(&mut p, &attempt)
        .expect_err("Doppelübernahme.");
    let first = (p.doc.clone(), p.book.clone());
    let state = snap(&p, dir, "Fundament")?;
    crate::modellkern::save(&dir.join("Gruendung.kplan"), &p.doc, &p.book, None)?;
    let mut edit = Work::new(&p);
    edit.data.items[1].steps[0].depth = 0.78;
    let review = edit.prepare(&p)?;
    review.apply(&mut p, &edit)?;
    save(&mut p, &path, 3)?;
    let changed = snap(&p, dir, "Stufe")?;
    let second = (p.doc.clone(), p.book.clone());
    let mut book = p.book.clone();
    let mut doc = p.doc.clone();
    book.house
        .as_mut()
        .ok_or("Keine Geschosse.")?
        .resize(&mut doc, 0, 2.61)?;
    p.try_commit_all(doc, book, false)?;
    save(&mut p, &path, 4)?;
    let height = snap(&p, dir, "Keller")?;
    check(
        height["model"] != changed["model"],
        "Änderung der Kellerhöhe blieb in 3D unsichtbar.",
    )?;
    p.history(false);
    check(
        (&p.doc, &p.book) == (&second.0, &second.1),
        "Kellerhöhe nicht zurückgenommen.",
    )?;
    save(&mut p, &path, 5)?;
    p.history(false);
    check(
        (&p.doc, &p.book) == (&first.0, &first.1),
        "Stufe nicht zurückgenommen.",
    )?;
    save(&mut p, &path, 6)?;
    p.history(false);
    check(
        (&p.doc, &p.book) == (&start.0, &start.1),
        "Fundamente nicht gemeinsam zurückgenommen.",
    )?;
    save(&mut p, &path, 7)?;
    p.history(true);
    check(
        (&p.doc, &p.book) == (&first.0, &first.1),
        "Fundamente nicht wiederhergestellt.",
    )?;
    save(&mut p, &path, 8)?;
    Ok(
        json!({"version":env!("CARGO_PKG_VERSION"),"revision":8,"order":order,"seconds":seconds,"before":direct,"proposed":proposed,"after":review,
           "cases":[empty,state,changed,height],"blocked":[stale,denied,crossing,repeated]}),
    )
}
pub(crate) fn run() -> R<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/BIM-09");
    let version = env!("CARGO_PKG_VERSION");
    let ai = std::env::args_os().any(|t| t == "--gruendung-ki-test");
    let label = if ai { "Lokal" } else { "Fundament" };
    let dir = (1..1000)
        .map(|k| root.join(format!("{version}-{label}-{k:02}")))
        .find(|d| !d.exists())
        .ok_or("Kein Messordner.")?;
    fs::create_dir(&dir).map_err(|e| e.to_string())?;
    match try_plan(&dir, ai) {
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

pub(crate) fn screen(p: &mut Plan, k: usize) -> R<()> {
    use super::dialog::{Pad, Page, View};
    if k == 172 {
        p.families = Default::default();
    }
    house(p)?;
    let mut pad = Pad::new(p, "")?;
    if k > 172 {
        pad.draft.reference(p)?;
        pad.choose(1);
    }
    if (178..=181).contains(&k) {
        let f = &mut pad.draft.data.items[1];
        f.width = 0.65;
        f.steps.remove(0);
        pad.task = auftrag::EXAMPLE.into();
        pad.page = Page::Agent;
        pad.side = true;
        if k >= 179 {
            pad.receive(auftrag::Order::direct(
                &pad.task,
                pad.draft.data.items[1].clone(),
            )?)?;
            if k >= 180 {
                pad.accept()?;
                pad.draft.data.items[1].steps[0].depth = 0.78;
                pad.review(p)?
            }
        }
    }
    match k {
        172 => {
            pad.side = true;
        }
        173 => (),
        174 => {
            pad.page = Page::Measures;
            pad.side = true;
        }
        175 => {
            pad.page = Page::Measures;
            pad.view = View::Section;
        }
        176 => {
            pad.page = Page::Measures;
            pad.view = View::Long;
        }
        177 => {
            pad.choose(2);
            pad.page = Page::Measures;
            pad.side = true;
        }
        178 | 179 => (),
        180 => {
            pad.view = View::Plan;
        }
        181 => {
            pad.view = View::Sheet;
            pad.side = false;
        }
        182 => {
            pad.draft.data.items[2].oriented(Pt::new(16., 4.2), 1.4, 0.);
            let e = pad.draft.prepare(p).expect_err("Überlappung");
            pad.choose(2);
            pad.error = e;
            pad.page = Page::Measures;
            pad.side = true;
        }
        183 => {
            pad.draft.prepare(p)?.apply(p, &pad.draft)?;
            p.footing = Editor::default();
            p.select(None);
            p.view.overview();
            p.view.yaw = 0.47;
            p.view.pitch = 0.41;
            p.perspective = true;
            p.bau.gap = 1.5;
            p.bau.cap = false;
            p.notice = None;
            return Ok(());
        }
        _ => return Err("Unbekannte Gründungsprobe.".into()),
    }
    p.footing = Editor {
        open: true,
        voice: false,
        pad: Some(Box::new(pad)),
    };
    Ok(())
}
