use super::dialog::Pad;
use super::*;
use eframe::egui::Context;
use serde_json::{json, Value};
use std::{fs, path::Path, sync::atomic::AtomicBool, time::Instant};
const WING: [u32; 4] = [4, 121, 122, 123];
fn check(v: bool, msg: &str) -> R<()> {
    if v {
        Ok(())
    } else {
        Err(msg.into())
    }
}
pub(super) fn home(p: &mut Plan) -> R<()> {
    let (d, mut b) = crate::typen::probe::residence()?;
    b.meta.scale = 100;
    b.meta.format = 1;
    p.show_residence(d, b);
    p.perspective = false;
    p.ng.open = false;
    p.ng.auto = false;
    p.start_group(&WING);
    Ok(())
}
pub(crate) fn screen(p: &mut Plan, k: usize) -> R<()> {
    home(p)?;
    if matches!(k, 98..=100 | 104) {
        p.select(Some(122))
    }
    if k == 105 {
        p.select(None);
        p.open_reshape("");
        return Ok(());
    }
    p.open_reshape("");
    let mut pad = p.reshape.pad.take().ok_or("Umformen nicht aktiv.")?;
    match k {
        98 => pad.input.set(7, 0.5),
        99 => {
            pad.input.set(7, 0.5);
            pad.prepare(p)?
        }
        100 => {
            pad.input.set(7, 2.4);
            pad.side = true
        }
        101..=102 => {
            pad.task = auftrag::EXAMPLE.into();
            pad.direct()?;
            if k == 102 {
                pad.accept()?;
                pad.input.set(0, 83.5);
                pad.prepare(p)?
            }
        }
        103 => pad.input.adopt(Act::Map {
            op: Change::Stretch {
                a: Point::new(15.7, 1.3),
                b: Point::new(16.6, 8.5),
                delta: Point::new(0.65, 0.),
            },
            copy: false,
        }),
        104 => pad.input.adopt(Act::Extend {
            delta: 0.45,
            start: false,
        }),
        _ => return Err("Ansicht fehlt.".into()),
    }
    p.reshape.pad = Some(pad);
    Ok(())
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
fn output(p: &Plan, dir: &Path, name: &str) -> R<()> {
    let (d, b) = (&p.doc, &p.book);
    store(dir, &format!("{name}.svg"), crate::export::svg_book(d, b))?;
    store(dir, &format!("{name}.dxf"), crate::export::dxf_book(d, b))?;
    store(
        dir,
        &format!("{name}.ifc"),
        crate::ifc::write(d, b, &b.meta)?,
    )?;
    store(
        dir,
        &format!("{name}.pdf"),
        crate::planblatt::pdf(d, b, &b.meta)?,
    )?;
    store(dir, &format!("{name}.json"), crate::detail::encode(d, b))
}
fn step(p: &mut Plan, r: Request) -> R<Receipt> {
    let b = Basis::selected(p)?;
    let receipt = Receipt::prepare(p, &b, r)?;
    receipt.apply(p, &b, r)?;
    Ok(receipt)
}
fn stale(p: &mut Plan) -> R<String> {
    let i = Basis::selected(p)?;
    let r = Request {
        act: Act::Split { at: 0.5 },
        linked: false,
    };
    let proof = Receipt::prepare(p, &i, r)?;
    p.select(Some(121));
    let err = proof
        .apply(p, &i, r)
        .err()
        .ok_or("Trotz neuer Auswahl übernommen.")?;
    p.select(Some(122));
    Ok(err)
}
fn try_plan(dir: &Path, ai: bool) -> R<Value> {
    let mut p = Plan::new(&Context::default());
    home(&mut p)?;
    let path = dir.join("Anbau.kplan");
    let (d, b) = (p.doc.clone(), p.book.clone());
    save(&mut p, &path, 1)?;
    output(&p, dir, "Ausgang")?;
    fs::copy(&path, dir.join("Anbau-Ausgang.kplan")).map_err(|e| e.to_string())?;
    let mut pad = Pad::new(&p, Basis::selected(&p)?);
    let begin = Instant::now();
    if ai {
        pad.task = auftrag::LIVE.into();
        let (server, o) =
            auftrag::local(p.server.clone(), pad.task.clone(), &AtomicBool::new(false))?;
        p.server = Some(server);
        pad.receive(o)?
    } else {
        pad.task = auftrag::EXAMPLE.into();
        pad.direct()?;
    }
    let elapsed = begin.elapsed().as_secs_f64();
    let offer = pad.offer.clone().ok_or("Zuordnung fehlt.")?;
    pad.accept()?;
    let mut manual = Inputs::from(&pad.b, p.linked, 1);
    manual.copy = true;
    manual.set(0, 87.);
    manual.point(1, Pt::new(18., 4.25));
    let nominal = Receipt::prepare(&p, &pad.b, manual.request()?)?;
    let assigned = Receipt::prepare(&p, &pad.b, pad.input.request()?)?;
    check(
        nominal == assigned,
        "Maßauftrag und direkte Eingabe unterscheiden sich.",
    )?;
    pad.input.set(0, 83.5);
    pad.prepare(&p)?;
    let mirror = pad.review.clone().ok_or("Prüfung fehlt.")?;
    let new_door = mirror.preview.copies[&127];
    check(p.doc == d && p.book == b, "Prüfung verändert das Projekt.")?;
    pad.commit(&mut p)?;
    let mut error = 0f64;
    let Act::Map { op, .. } = mirror.request.act else {
        unreachable!()
    };
    for (&id, &new) in &mirror.preview.copies {
        let old = find(&d, id).ok_or("Original fehlt.")?;
        let i = find(&p.doc, new).ok_or("Kopie fehlt.")?;
        if i.kind == Kind::Door {
            error = error.max(i.leaf().dist(pos(op.apply(xy(old.leaf())))));
            check(
                i.back_swing != old.back_swing,
                "Öffnungsrichtung blieb gleich.",
            )?;
        }
        check(
            b.types.label(id) == p.book.types.label(new)
                && b.walls.get(&id) == p.book.walls.get(&new)
                && b.windows.get(&id) == p.book.windows.get(&new),
            "Kopie ohne Typ oder lokalen Aufbau.",
        )?;
    }
    check(error < 1e-8, "Türanschlag nicht gespiegelt.")?;
    let after = (p.doc.clone(), p.book.clone());
    save(&mut p, &path, 2)?;
    output(&p, dir, "Gespiegelt")?;
    p.history(false);
    check(
        p.doc == d && p.book == b,
        "Rücknahme der Kopie ist unvollständig.",
    )?;
    save(&mut p, &path, 3)?;
    p.history(true);
    check(
        p.doc == after.0 && p.book == after.1,
        "Wiederholung änderte Kennungen.",
    )?;
    save(&mut p, &path, 4)?;
    p.start_group(&mirror.preview.chosen.iter().copied().collect::<Vec<_>>());
    let rotate = step(
        &mut p,
        Request {
            act: Act::Map {
                op: Change::Rotate {
                    center: Point::new(22., 4.25),
                    angle: (-16.5f64).to_radians(),
                },
                copy: false,
            },
            linked: true,
        },
    )?;
    save(&mut p, &path, 5)?;
    output(&p, dir, "Gedreht")?;
    p.select(Some(122));
    let bad = step(
        &mut p,
        Request {
            act: Act::Split { at: 2.4 },
            linked: false,
        },
    )
    .err()
    .ok_or("Öffnung durchschnitten.")?;
    let selection = stale(&mut p)?;
    let cut = step(
        &mut p,
        Request {
            act: Act::Split { at: 0.5 },
            linked: false,
        },
    )?;
    let k = cut.preview.copies[&122];
    check(
        find(&p.doc, 125).is_some_and(|o| o.host == k)
            && p.book.types.label(k) == b.types.label(122)
            && p.book.walls.get(&k) == b.walls.get(&122),
        "Fenster, Typ oder Aufbau am Folgestück verloren.",
    )?;
    save(&mut p, &path, 6)?;
    output(&p, dir, "Geteilt")?;
    p.select(Some(k));
    let extension = step(
        &mut p,
        Request {
            act: Act::Extend {
                delta: 0.45,
                start: false,
            },
            linked: true,
        },
    )?;
    check(
        extension.preview.following.contains(&123)
            && find(&p.doc, 125).is_some_and(|q| q.a == Pt::new(16., 2.8)),
        "Anschluss oder Fenster hat die falsche Lage.",
    )?;
    save(&mut p, &path, 7)?;
    p.start_group(&[4, 121, 122, 123, k]);
    let stretch = step(
        &mut p,
        Request {
            act: Act::Map {
                op: Change::Stretch {
                    a: Point::new(15.7, 1.3),
                    b: Point::new(16.6, 8.7),
                    delta: Point::new(0.65, 0.),
                },
                copy: false,
            },
            linked: true,
        },
    )?;
    save(&mut p, &path, 8)?;
    output(&p, dir, "Gestreckt")?;
    let (d, b, r) = crate::modellkern::load(&path)?;
    let mut reopened = crate::modellkern::BuildingModel::new(&d, &b)?;
    let mut tx = reopened.begin();
    tx.shift(&reopened.reference(new_door)?, 0.125)?;
    reopened.commit(tx)?;
    let (dd, bb) = reopened.into_parts();
    check(
        find(&dd, new_door).is_some_and(|i| i.back_swing) && bb.identity == b.identity,
        "Band oder Kennung nach Folgeauftrag verloren.",
    )?;
    Ok(
        json!({"auftrag":offer,"sekunden":elapsed,"direkt_gleich":true,"vorschlag":assigned,"spiegelung":mirror,
     "tuerspitze_fehler_m":error,"drehung":rotate,"teilung":cut,"verlaengerung":extension,"streckung":stretch,"abgewiesen":[bad,selection],"revisionen":r.number,
     "folgeschritt":find(&dd,new_door),"folgekennung":bb.identity.part("item",new_door)}),
    )
}
pub(crate) fn run() -> R<()> {
    let ai = std::env::args_os().any(|a| a == "--umformen-ki-test");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/CAD-07");
    let version = env!("CARGO_PKG_VERSION");
    let label = if ai { "Lokal" } else { "Anbau" };
    let dir = (1..1000)
        .map(|k| root.join(format!("{version}-{label}-{k:02}")))
        .find(|d| !d.exists())
        .ok_or("Kein Messordner.")?;
    fs::create_dir(&dir).map_err(|e| e.to_string())?;
    match try_plan(&dir, ai).and_then(|mut report| {
        report["profil"] = crate::profil::ausformprobe::verify(&dir)?;
        Ok(report)
    }) {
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
